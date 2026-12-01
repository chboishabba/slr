//! Derived native routing projection of a pinned v2 report index. Only
//! restart blocks, shared supports and window coordinates/counts persist;
//! no report/mention/PNF payload is copied. Source owner remains original PG.
use crate::{DatabaseConfig,numeric_pnf_source_bridge::PreparedOriginalParserSnapshot,
    numeric_pnf_identity_audit::native_source_report_window_on_tx};
use postgres::{Client,NoTls,Transaction};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use sensiblaw_core::shared_posting_codec::{SharedPostingCodec,Block,AxisMultiplicities,decode_restart,RESTART};
use std::collections::{BTreeMap,BTreeSet};
use sensiblaw_core::shared_incidence::{SharedIncidence,CheckedRowDelta};

const AXES:[&str;4]=["exact_reference_postings","name_postings","predicate_postings","region_postings"];
const DDL:&str=r#"
CREATE TABLE IF NOT EXISTS ingest.source_report_route_scope(
 routing_digest TEXT PRIMARY KEY,manifest_sha256 TEXT NOT NULL,index_sha256 TEXT NOT NULL,
 source_revision_ref TEXT NOT NULL,source_sha256 TEXT NOT NULL,parser_run_ref TEXT NOT NULL,
 consumer_ref TEXT NOT NULL,requested_window_regions INTEGER NOT NULL CHECK(requested_window_regions BETWEEN 1 AND 64),
 total_parser_job_regions BIGINT NOT NULL CHECK(total_parser_job_regions>0),
 window_count INTEGER NOT NULL CHECK(window_count>0),ordering_ref TEXT NOT NULL,
 sealed BOOLEAN NOT NULL DEFAULT FALSE);
CREATE TABLE IF NOT EXISTS ingest.source_report_route_window(
 routing_digest TEXT NOT NULL REFERENCES ingest.source_report_route_scope(routing_digest),
 ordinal INTEGER NOT NULL,first_region BIGINT NOT NULL,selected_regions INTEGER NOT NULL,
 original_input_sha256 TEXT NOT NULL,predicates BIGINT NOT NULL,
 PRIMARY KEY(routing_digest,ordinal));
CREATE TABLE IF NOT EXISTS ingest.source_report_route_support(
 routing_digest TEXT NOT NULL REFERENCES ingest.source_report_route_scope(routing_digest),
 support_id INTEGER NOT NULL,window_ordinals INTEGER[] NOT NULL,
 PRIMARY KEY(routing_digest,support_id));
CREATE TABLE IF NOT EXISTS ingest.source_report_route_block(
 routing_digest TEXT NOT NULL REFERENCES ingest.source_report_route_scope(routing_digest),
 axis TEXT NOT NULL,first_key TEXT COLLATE "C" NOT NULL,first_support_id INTEGER NOT NULL,
 prefixes INTEGER[] NOT NULL,suffixes TEXT[] NOT NULL,support_ids INTEGER[] NOT NULL,
 PRIMARY KEY(routing_digest,axis,first_key),
 FOREIGN KEY(routing_digest,first_support_id) REFERENCES ingest.source_report_route_support(routing_digest,support_id),
 CHECK(cardinality(prefixes)=cardinality(suffixes) AND cardinality(prefixes)=cardinality(support_ids)
   AND cardinality(prefixes)<32));
ALTER TABLE ingest.source_report_route_scope ADD COLUMN IF NOT EXISTS projection_version INTEGER NOT NULL DEFAULT 1 CHECK(projection_version IN(1,2));
ALTER TABLE ingest.source_report_route_block ADD COLUMN IF NOT EXISTS mention_counts JSONB;
CREATE OR REPLACE FUNCTION ingest.guard_report_route_scope() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'routing projection retirement requires explicit migration'; END IF;
 IF OLD.sealed OR NOT NEW.sealed OR
    ROW(OLD.routing_digest,OLD.manifest_sha256,OLD.index_sha256,OLD.source_revision_ref,OLD.source_sha256,OLD.parser_run_ref,
        OLD.consumer_ref,OLD.requested_window_regions,OLD.total_parser_job_regions,OLD.window_count,OLD.ordering_ref,OLD.projection_version)
    IS DISTINCT FROM ROW(NEW.routing_digest,NEW.manifest_sha256,NEW.index_sha256,NEW.source_revision_ref,NEW.source_sha256,NEW.parser_run_ref,
        NEW.consumer_ref,NEW.requested_window_regions,NEW.total_parser_job_regions,NEW.window_count,NEW.ordering_ref,NEW.projection_version)
 THEN RAISE EXCEPTION 'routing projection immutable'; END IF;
 RETURN NEW;
END;
$$;
CREATE OR REPLACE FUNCTION ingest.guard_report_route_child() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE bad BOOLEAN;
BEGIN
 IF TG_OP<>'INSERT' THEN RAISE EXCEPTION 'routing projection child immutable'; END IF;
 WITH locked AS MATERIALIZED(
  SELECT s.sealed FROM ingest.source_report_route_scope s
  WHERE s.routing_digest IN(SELECT DISTINCT routing_digest FROM inserted_rows)
  ORDER BY s.routing_digest FOR UPDATE OF s)
 SELECT COALESCE(bool_or(sealed),FALSE) INTO bad FROM locked;
 IF bad THEN RAISE EXCEPTION 'sealed routing projection'; END IF;
 RETURN NULL;
END;
$$;
DO $$
DECLARE t TEXT;
BEGIN
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid='ingest.source_report_route_scope'::regclass AND tgname='guard_report_route_scope') THEN
 CREATE TRIGGER guard_report_route_scope BEFORE UPDATE OR DELETE ON ingest.source_report_route_scope
 FOR EACH ROW EXECUTE FUNCTION ingest.guard_report_route_scope();
 END IF;
 FOREACH t IN ARRAY ARRAY['source_report_route_window','source_report_route_support','source_report_route_block'] LOOP
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid=to_regclass('ingest.'||t) AND tgname='guard_report_route_insert') THEN
 EXECUTE format('CREATE TRIGGER guard_report_route_insert AFTER INSERT ON ingest.%I REFERENCING NEW TABLE AS inserted_rows
 FOR EACH STATEMENT EXECUTE FUNCTION ingest.guard_report_route_child()',t);
 END IF;
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid=to_regclass('ingest.'||t) AND tgname='guard_report_route_mutation') THEN
 EXECUTE format('CREATE TRIGGER guard_report_route_mutation BEFORE UPDATE OR DELETE ON ingest.%I
 FOR EACH STATEMENT EXECUTE FUNCTION ingest.guard_report_route_child()',t);
 END IF;
 END LOOP;
END;
$$;
"#;
fn pg(e:postgres::Error)->String{e.to_string()}
fn field<'a>(v:&'a Value,k:&str)->Result<&'a str,String>{v[k].as_str().filter(|s|!s.is_empty()).ok_or_else(||format!("missing {k}"))}
fn number(v:&Value,k:&str)->Result<usize,String>{v[k].as_u64().and_then(|n|usize::try_from(n).ok()).ok_or_else(||format!("invalid {k}"))}
fn digest(v:&Value)->Result<String,String>{Ok(format!("sha256:{:x}",Sha256::digest(serde_json::to_vec(v).map_err(|e|e.to_string())?)))}
fn array<'a>(v:&'a Value,k:&str)->Result<&'a Vec<Value>,String>{v[k].as_array().ok_or_else(||format!("invalid {k}"))}
fn i32v(n:usize)->Result<i32,String>{i32::try_from(n).map_err(|_|"routing coordinate overflow".into())}
fn i64v(n:usize)->Result<i64,String>{i64::try_from(n).map_err(|_|"routing coordinate overflow".into())}

fn decode_body(body:&Value)->Result<SharedPostingCodec,String>{
    let h=&body["header"];let n=number(h,"window_count")?;
    match body["schema"].as_str(){
        Some("slr.native-report-routing-projection.v1") if h.get("projection_version").is_none()&&body.get("mention_multiplicities").is_none()=>{},
        Some("slr.native-report-routing-projection.v2") if h["projection_version"]==2=>{},
        _=>return Err("foreign routing schema".into()),
    }
    let count=number(h,"requested_window_regions")?;
    if n==0||!(1..=64).contains(&count)||array(body,"windows")?.len()!=n{return Err("invalid window universe".into());}
    for k in ["manifest_sha256","index_sha256","source_revision_ref","source_sha256","parser_run_ref","consumer_ref","ordering"]{field(h,k)?;}
    let mut first=0usize;
    for w in array(body,"windows")?{
        let len=number(w,"selected_regions")?;
        if number(w,"first_region")?!=first||len==0||len>count{return Err("invalid window partition".into());}
        field(w,"original_input_sha256")?;number(w,"predicates")?;
        first=first.checked_add(len).ok_or("window overflow")?;
    }
    if first!=number(h,"total_parser_job_regions")?{return Err("incomplete window partition".into());}
    let codec=SharedPostingCodec{
        supports:serde_json::from_value(body["supports"].clone()).map_err(|e|e.to_string())?,
        axes:serde_json::from_value(body["axes"].clone()).map_err(|e|e.to_string())?,
    };
    if codec.axes.keys().map(String::as_str).collect::<Vec<_>>()!=AXES.to_vec()||codec.decode(n).is_none(){
        return Err("noncanonical posting projection".into());
    }
    if h["projection_version"]==2{
        let weights:AxisMultiplicities=serde_json::from_value(body["mention_multiplicities"].clone()).map_err(|e|e.to_string())?;
        if codec.validate_axis_multiplicities("name_postings",&weights,n).is_none(){return Err("invalid weighted name axis".into());}
    }
    Ok(codec)
}
fn read_header(tx:&mut Transaction<'_>,expected:&str)->Result<(Value,bool),String>{
    let r=tx.query_opt("SELECT manifest_sha256,index_sha256,source_revision_ref,source_sha256,parser_run_ref,
      consumer_ref,requested_window_regions,total_parser_job_regions,window_count,ordering_ref,sealed,
      COALESCE((to_jsonb(s)->>'projection_version')::integer,1)
      FROM ingest.source_report_route_scope s WHERE routing_digest=$1",&[&expected]).map_err(pg)?.ok_or("unknown routing projection")?;
    let mut h=json!({"manifest_sha256":r.get::<_,String>(0),"index_sha256":r.get::<_,String>(1),
      "source_revision_ref":r.get::<_,String>(2),"source_sha256":r.get::<_,String>(3),"parser_run_ref":r.get::<_,String>(4),
      "consumer_ref":r.get::<_,String>(5),"requested_window_regions":r.get::<_,i32>(6),
      "total_parser_job_regions":r.get::<_,i64>(7),"window_count":r.get::<_,i32>(8),"ordering":r.get::<_,String>(9)});
    match r.get::<_,i32>(11){1=>{},2=>h["projection_version"]=json!(2),_=>return Err("foreign stored projection version".into())}
    Ok((h,r.get(10)))
}
fn read_windows(tx:&mut Transaction<'_>,expected:&str,n:usize)->Result<Vec<Value>,String>{
    let mut windows=Vec::new();
    for r in tx.query("SELECT ordinal,first_region,selected_regions,original_input_sha256,predicates
      FROM ingest.source_report_route_window WHERE routing_digest=$1 ORDER BY ordinal",&[&expected]).map_err(pg)?{
        if r.get::<_,i32>(0)!=i32v(windows.len())?{return Err("foreign window ordinal".into());}
        windows.push(json!({"first_region":r.get::<_,i64>(1),"selected_regions":r.get::<_,i32>(2),
            "original_input_sha256":r.get::<_,String>(3),"predicates":r.get::<_,i64>(4)}));
    }
    if windows.len()!=n{return Err("routing window count mismatch".into());}
    Ok(windows)
}
fn to_usizes(xs:Vec<i32>)->Result<Vec<usize>,String>{
    xs.into_iter().map(|i|usize::try_from(i).map_err(|_|"negative routing coordinate".into())).collect()
}
fn decode_block(first:String,id:i32,prefixes:Vec<i32>,suffixes:Vec<String>,ids:Vec<i32>)->Result<Block,String>{
    if prefixes.len()!=suffixes.len()||prefixes.len()!=ids.len()||prefixes.len()>=RESTART{return Err("invalid restart block".into());}
    let p=to_usizes(prefixes)?;let ids=to_usizes(ids)?;
    Ok((first,usize::try_from(id).map_err(|_|"negative support id")?,p.into_iter().zip(suffixes).zip(ids).map(|((n,s),id)|(n,s,id)).collect()))
}
fn reopen_all(tx:&mut Transaction<'_>,expected:&str)->Result<Value,String>{
    let (h,_)=read_header(tx,expected)?;let windows=read_windows(tx,expected,number(&h,"window_count")?)?;
    let mut supports=Vec::new();
    for r in tx.query("SELECT support_id,window_ordinals FROM ingest.source_report_route_support
      WHERE routing_digest=$1 ORDER BY support_id",&[&expected]).map_err(pg)?{
        if r.get::<_,i32>(0)!=i32v(supports.len())?{return Err("foreign support ordinal".into());}
        supports.push(to_usizes(r.get(1))?);
    }
    let mut axes=AXES.into_iter().map(|a|(a.to_owned(),Vec::<Block>::new())).collect::<BTreeMap<_,_>>();
    let mut mention_counts=Vec::<Vec<Vec<usize>>>::new();
    for r in tx.query("SELECT axis,first_key,first_support_id,prefixes,suffixes,support_ids,mention_counts
      FROM ingest.source_report_route_block WHERE routing_digest=$1 ORDER BY axis,first_key COLLATE \"C\"",&[&expected]).map_err(pg)?{
        let axis:String=r.get(0);
        let counts:Option<Value>=r.get(6);
        if h["projection_version"]==2&&axis=="name_postings"{
            mention_counts.push(serde_json::from_value(counts.ok_or("missing name block cardinality")?).map_err(|e|e.to_string())?);
        }else if counts.is_some(){return Err("foreign cardinality block".into());}
        axes.get_mut(&axis).ok_or("unknown axis")?.push(decode_block(r.get(1),r.get(2),r.get(3),r.get(4),r.get(5))?);
    }
    let mut body=json!({"schema":"slr.native-report-routing-projection.v1","header":h,"windows":windows,"supports":supports,"axes":axes});
    if h["projection_version"]==2{
        body["schema"]=json!("slr.native-report-routing-projection.v2");
        body["mention_multiplicities"]=json!(mention_counts);
    }
    Ok(body)
}

/// Publication reads the full compact projection once, verifies its inverse,
/// inserts set-wise, reopens exact ordered rows and seals in one transaction.
/// A digest pin is an external caller contract, not proof of provider truth.
pub fn persist_native_report_routing(config:&DatabaseConfig,packet:&Value,expected:&str)->Result<Value,String>{
    let body=&packet["projection"];
    if packet["routing_sha256"]!=expected||digest(body)?!=expected{return Err("routing projection digest mismatch".into());}
    let codec=decode_body(body)?;let h=&body["header"];
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;let mut tx=db.transaction().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    tx.batch_execute(DDL).map_err(pg)?;
    tx.query_one("SELECT pg_advisory_xact_lock(hashtextextended($1,0))",&[&expected]).map_err(pg)?;
    let inserted=tx.execute("INSERT INTO ingest.source_report_route_scope(routing_digest,manifest_sha256,index_sha256,
      source_revision_ref,source_sha256,parser_run_ref,consumer_ref,requested_window_regions,total_parser_job_regions,window_count,ordering_ref,projection_version)
      VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12) ON CONFLICT DO NOTHING",
      &[&expected,&field(h,"manifest_sha256")?,&field(h,"index_sha256")?,&field(h,"source_revision_ref")?,
        &field(h,"source_sha256")?,&field(h,"parser_run_ref")?,&field(h,"consumer_ref")?,
        &i32v(number(h,"requested_window_regions")?)?,&i64v(number(h,"total_parser_job_regions")?)?,
        &i32v(number(h,"window_count")?)?,&field(h,"ordering")?,&if h["projection_version"]==2{2i32}else{1i32}]).map_err(pg)?;
    if inserted==1{
        let mut windows=Vec::new();for (i,w) in array(body,"windows")?.iter().enumerate(){
            windows.push(json!({"ordinal":i,"first_region":w["first_region"],"selected_regions":w["selected_regions"],
                "original_input_sha256":w["original_input_sha256"],"predicates":w["predicates"]}));
        }
        tx.execute("INSERT INTO ingest.source_report_route_window SELECT $1,x.* FROM jsonb_to_recordset($2::jsonb)
          AS x(ordinal int,first_region bigint,selected_regions int,original_input_sha256 text,predicates bigint)",&[&expected,&json!(windows)]).map_err(pg)?;
        let supports=codec.supports.iter().enumerate().map(|(i,v)|json!({"support_id":i,"window_ordinals":v})).collect::<Vec<_>>();
        tx.execute("INSERT INTO ingest.source_report_route_support SELECT $1,x.* FROM jsonb_to_recordset($2::jsonb)
          AS x(support_id int,window_ordinals int[])",&[&expected,&json!(supports)]).map_err(pg)?;
        let mut blocks=Vec::new();
        for (axis,bs) in &codec.axes{
            for (ordinal,(first,id,entries)) in bs.iter().enumerate(){
                let counts=if h["projection_version"]==2&&axis=="name_postings"{body["mention_multiplicities"][ordinal].clone()}else{Value::Null};
                blocks.push(json!({"axis":axis,"first_key":first,"first_support_id":id,"mention_counts":counts,
                    "prefixes":entries.iter().map(|x|x.0).collect::<Vec<_>>(),
                    "suffixes":entries.iter().map(|x|&x.1).collect::<Vec<_>>(),
                    "support_ids":entries.iter().map(|x|x.2).collect::<Vec<_>>()}));
            }
        }
        tx.execute("INSERT INTO ingest.source_report_route_block(routing_digest,axis,first_key,first_support_id, prefixes,suffixes,support_ids,mention_counts)
          SELECT $1,x.* FROM jsonb_to_recordset($2::jsonb)
          AS x(axis text,first_key text,first_support_id int,prefixes int[],suffixes text[],support_ids int[],mention_counts jsonb)",
          &[&expected,&json!(blocks)]).map_err(pg)?;
    }
    let actual=reopen_all(&mut tx,expected)?;
    if &actual!=body||digest(&actual)?!=expected{return Err("persisted routing inverse mismatch".into());}
    if inserted==1{
        tx.execute("UPDATE ingest.source_report_route_scope SET sealed=true WHERE routing_digest=$1",&[&expected]).map_err(pg)?;
    }else if !read_header(&mut tx,expected)?.1{return Err("unsealed routing projection".into());}
    tx.commit().map_err(pg)?;
    Ok(json!({"schema":"slr.native-report-routing-publication.v1","routing_sha256":expected,
        "manifest_sha256":h["manifest_sha256"],"index_sha256":h["index_sha256"],"window_count":h["window_count"],
        "shared_support_count":codec.supports.len(),"restart_block_count":codec.axes.values().map(Vec::len).sum::<usize>(),
        "new_projection":inserted==1,"exact_projection_readback":true,"sealed":true,
        "semantic_omission_authorized":false,"world_truth_paid":false}))
}

/// Same read-only snapshot for sealed route restriction and original evidence.
/// Only requested restart blocks/supports are read, no full index or report.
fn restrict_report_routing_on_tx(tx:&mut Transaction<'_>,expected:&str,revision:&str,parser:&str,consumer:&str,
    keys:&BTreeSet<(String,String)>)->Result<Value,String>{
    if keys.len()>4096||keys.iter().any(|(a,_)|!AXES.contains(&a.as_str())){return Err("invalid or over-budget routing keys".into());}
    let (h,sealed)=read_header(tx,expected)?;
    if !sealed||h["source_revision_ref"]!=revision||h["parser_run_ref"]!=parser||h["consumer_ref"]!=consumer{return Err("foreign or unsealed route".into());}
    let n=number(&h,"window_count")?;let windows=read_windows(tx,expected,n)?;
    let axes=keys.iter().map(|(a,_)|a.clone()).collect::<Vec<_>>();
    let literals=keys.iter().map(|(_,k)|k.clone()).collect::<Vec<_>>();
    let mut matches=BTreeMap::<(String,String),Option<usize>>::new();
    let mut support_ids=BTreeSet::new();
    // First locate predecessor coordinates, then transpose request incidence
    // into distinct physical blocks. Payloads cross the DB boundary once.
    let weighted=h["projection_version"]==2;
    let count_column=if weighted{"b.mention_counts"}else{"NULL::jsonb"};
    let sql=format!("WITH q AS (SELECT * FROM unnest($2::text[],$3::text[]) AS k(axis,key)),
      located AS (SELECT q.axis,q.key,b.first_key FROM q
        LEFT JOIN LATERAL (SELECT first_key FROM ingest.source_report_route_block b
          WHERE b.routing_digest=$1 AND b.axis=q.axis AND b.first_key<=q.key COLLATE \"C\"
          ORDER BY b.first_key DESC LIMIT 1) b ON true),
      grouped AS (SELECT axis,first_key,array_agg(key ORDER BY key COLLATE \"C\") AS keys
        FROM located GROUP BY axis,first_key)
      SELECT g.axis,g.keys,g.first_key,b.first_support_id,b.prefixes,b.suffixes,b.support_ids,{count_column}
      FROM grouped g LEFT JOIN ingest.source_report_route_block b
        ON b.routing_digest=$1 AND b.axis=g.axis AND b.first_key=g.first_key");
    let rows=tx.query(sql.as_str(),&[&expected,&axes,&literals]).map_err(pg)?;
    let mut blocks_read=0usize;
    let mut mention_weights=BTreeMap::<String,Vec<usize>>::new();
    for r in rows{
        let axis:String=r.get(0);let requested:Vec<String>=r.get(1);
        let decoded=if let Some(first)=r.get::<_,Option<String>>(2){
            blocks_read+=1;
            let id=r.get::<_,Option<i32>>(3).ok_or("missing routed restart block")?;
            let b=decode_block(first,id,r.get(4),r.get(5),r.get(6))?;
            Some(decode_restart(&b.0,b.1,&b.2).ok_or("invalid restart inverse")?)
        }else{None};
        let counts:Option<Value>=r.get(7);
        let weighted_block=if weighted&&axis=="name_postings"&&decoded.is_some(){
            let weights:Vec<Vec<usize>>=serde_json::from_value(counts.ok_or("missing routed name cardinality")?).map_err(|e|e.to_string())?;
            let block=decoded.as_ref().ok_or("missing name block")?;
            if block.len()!=weights.len()||weights.iter().any(|v|v.is_empty()||v.contains(&0)){return Err("invalid name cardinality block".into());}
            Some(block.keys().cloned().zip(weights).collect::<BTreeMap<_,_>>())
        }else{
            if counts.is_some(){return Err("foreign weighted block".into());}None
        };
        for key in requested{
            let id=decoded.as_ref().and_then(|block|block.get(&key)).copied();
            if let Some(weight)=weighted_block.as_ref().and_then(|block|block.get(&key)){
                mention_weights.insert(key.clone(),weight.clone());
            }
            if let Some(id)=id{support_ids.insert(id);}
            if matches.insert((axis.clone(),key),id).is_some(){return Err("duplicate routing key".into());}
        }
    }
    if matches.keys().cloned().collect::<BTreeSet<_>>()!=*keys{return Err("incomplete routing restriction".into());}
    let ids=support_ids.iter().map(|i|i32v(*i)).collect::<Result<Vec<_>,_>>()?;
    let mut supports=BTreeMap::new();
    for r in tx.query("SELECT support_id,window_ordinals FROM ingest.source_report_route_support
      WHERE routing_digest=$1 AND support_id=ANY($2::int[])",&[&expected,&ids]).map_err(pg)?{
        let id=usize::try_from(r.get::<_,i32>(0)).map_err(|_|"negative support")?;
        let list=to_usizes(r.get(1))?;
        if list.is_empty()||list.iter().any(|i|*i>=n)||list.windows(2).any(|w|w[0]>=w[1]){return Err("invalid routing support".into());}
        supports.insert(id,list);
    }
    if supports.len()!=ids.len(){return Err("missing routing support".into());}
    let mut posting_maps=AXES.into_iter().map(|a|(a.to_owned(),BTreeMap::<String,Vec<usize>>::new())).collect::<BTreeMap<_,_>>();
    for ((axis,key),id) in matches{
        if let Some(id)=id{
            let support=supports.get(&id).ok_or("missing support")?;
            if weighted&&axis=="name_postings"&&mention_weights.get(&key).map(Vec::len)!=Some(support.len()){
                return Err("weighted restriction support mismatch".into());
            }
            posting_maps.get_mut(&axis).ok_or("foreign axis")?.insert(key,support.clone());
        }
    }
    Ok(json!({"schema":"slr.native-report-routing-restriction.v1","routing_sha256":expected,"header":h,"windows":windows,
        "mention_multiplicities":mention_weights,
        "requested_keys":keys,"postings":posting_maps,"restart_block_reads":blocks_read,"routing_key_lookups":keys.len(),"shared_support_reads":supports.len(),
        "sealed_projection_restricted":true}))
}

pub fn with_persisted_report_routing_reader<T>(config:&DatabaseConfig,expected:&str,revision:&str,parser:&str,consumer:&str,
    keys:&BTreeSet<(String,String)>,
    consume:impl FnOnce(&Value,&mut dyn FnMut(usize,usize)->Result<Value,String>)->Result<T,String>)->Result<T,String>{
    if keys.len()>64{return Err("invalid routing keys".into());}
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;let mut tx=db.transaction().map_err(pg)?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'").map_err(pg)?;
    let packet=restrict_report_routing_on_tx(&mut tx,expected,revision,parser,consumer,keys)?;
    let h=&packet["header"];
    // V1 retains its original eager universe check. V2 count-only and
    // empty pages are explicitly historical observations: prepare original
    // evidence on first demand, once, in this same read-only snapshot.
    let load=|tx:&mut Transaction<'_>|->Result<PreparedOriginalParserSnapshot,String>{
        let snapshot=PreparedOriginalParserSnapshot::load(tx,revision,parser,"slr-strict-numeric-pnf-v1").map_err(|e|e.to_string())?;
        if snapshot.manifest.canonical_content_sha256!=field(h,"source_sha256")?||snapshot.inventory.len()!=number(h,"total_parser_job_regions")?{
            return Err("native source/job universe mismatch".into());}
        Ok(snapshot)
    };
    let mut snapshot=if h["projection_version"]==2{None}else{Some(load(&mut tx)?)};
    let result={
        let mut reader=|first,count|{
            if snapshot.is_none(){snapshot=Some(load(&mut tx)?);}
            native_source_report_window_on_tx(&mut tx,revision,parser,consumer,snapshot.as_ref().ok_or("missing source snapshot")?,first,count).map_err(|e|e.to_string())
        };
        consume(&packet,&mut reader)?
    };
    tx.commit().map_err(pg)?;Ok(result)
}

/// Review and pinned historical coordinate restriction share one read-only
/// snapshot. No original source payload is needed for reference-only routing.
pub fn with_persisted_report_review_routing<T>(config:&DatabaseConfig,expected:&str,revision:&str,parser:&str,consumer:&str,
    keys_for:impl FnOnce(&Value)->Result<BTreeSet<(String,String)>,String>,
    consume:impl FnOnce(&Value,&Value)->Result<T,String>)->Result<T,String>{
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;let mut tx=db.transaction().map_err(pg)?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'").map_err(pg)?;
    let review=crate::review_workstation_store::inspect_source_report_review_frontier_on_tx(&mut tx,revision,consumer)
        .map_err(|e|e.to_string())?;
    let keys=keys_for(&review)?;
    if keys.iter().any(|(axis,_)|axis!="exact_reference_postings"){return Err("foreign review routing axis".into());}
    let packet=restrict_report_routing_on_tx(&mut tx,expected,revision,parser,consumer,&keys)?;
    let result=consume(&packet,&review)?;
    tx.commit().map_err(pg)?;
    Ok(result)
}

// Audit coordinates carry the observed weight as value, not identity.
// Before-only owners remain distinct from every target window.
type DeltaOwner=(u8,usize);
type DeltaCoordinate=(String,String,usize);
type DeltaRows=BTreeMap<DeltaOwner,BTreeSet<DeltaCoordinate>>;

fn weighted_window_rows(body:&Value,owners:&[DeltaOwner])->Result<DeltaRows,String>{
    if body["schema"]!="slr.native-report-routing-projection.v2"{return Err("delta audit requires weighted routing v2".into());}
    let codec=decode_body(body)?;
    let n=number(&body["header"],"window_count")?;
    if owners.len()!=n{return Err("foreign owner universe".into());}
    let mut rows=owners.iter().copied().map(|o|(o,BTreeSet::new())).collect::<DeltaRows>();
    if rows.len()!=n{return Err("noninjective owner chart".into());}
    let counts:AxisMultiplicities=serde_json::from_value(body["mention_multiplicities"].clone()).map_err(|e|e.to_string())?;
    for (axis,blocks) in &codec.axes{
        for (bi,(first,id,entries)) in blocks.iter().enumerate(){
            for (ki,(key,support_id)) in decode_restart(first,*id,entries).ok_or("invalid delta block")?.into_iter().enumerate(){
                let support=codec.supports.get(support_id).ok_or("missing delta support")?;
                for (si,w) in support.iter().enumerate(){
                    let weight=if axis=="name_postings"{counts[bi][ki][si]}else{1};
                    let row=rows.get_mut(owners.get(*w).ok_or("foreign delta window")?).ok_or("missing delta owner")?;
                    if !row.insert((axis.clone(),key.clone(),weight)){return Err("duplicate delta coordinate".into());}
                }
            }
        }
    }
    Ok(rows)
}

/// Exact differential audit under an explicit, injective partial window
/// chart. The supplied chart is a hypothesis, not a source-edit witness.
/// Full rebuild is the oracle here; no production incremental publication
/// or protected omission is admitted by this audit.
fn audit_weighted_route_delta(before:&Value,after:&Value,pairs:&[(usize,usize)])->Result<Value,String>{
    let old_n=number(&before["header"],"window_count")?;
    let new_n=number(&after["header"],"window_count")?;
    if before["header"]["consumer_ref"]!=after["header"]["consumer_ref"]||before["header"]["ordering"]!=after["header"]["ordering"]{
        return Err("foreign delta consumer or ordering".into());
    }
    let mut map=BTreeMap::new();let mut targets=BTreeSet::new();
    for &(a,b) in pairs{
        if a>=old_n||b>=new_n||map.insert(a,b).is_some()||!targets.insert(b){return Err("ambiguous or foreign declared window correspondence".into());}
    }
    let old_owners=(0..old_n).map(|i|map.get(&i).map_or((0,i),|j|(1,*j))).collect::<Vec<_>>();
    let new_owners=(0..new_n).map(|i|(1,i)).collect::<Vec<_>>();
    let a=weighted_window_rows(before,&old_owners)?;
    let b=weighted_window_rows(after,&new_owners)?;
    let all=a.keys().chain(b.keys()).copied().collect::<BTreeSet<_>>();
    let delta=all.iter().filter_map(|o|{
        let left=a.get(o);let right=b.get(o);
        (left!=right).then(||(*o,(left.cloned(),right.cloned())))
    }).collect::<CheckedRowDelta<_,_>>();
    let original=SharedIncidence::from_rows(a.clone()).ok_or("invalid original delta incidence")?;
    let expected=SharedIncidence::from_rows(b).ok_or("invalid rebuilt delta incidence")?;
    let mut incremental=original.clone();
    let changed=incremental.apply_checked_row_delta(&delta).ok_or("invalid original row inverse")?;
    if incremental!=expected{return Err("incremental support differs from full rebuild".into());}
    let oracle=original.coordinates().keys().chain(expected.coordinates().keys()).filter(|k|
        original.owners_for(*k)!=expected.owners_for(*k)).cloned().collect::<BTreeSet<_>>();
    if oracle!=changed{return Err("nonexact changed-support closure".into());}
    let reverse=delta.iter().map(|(o,(a,b))|(*o,(b.clone(),a.clone()))).collect::<CheckedRowDelta<_,_>>();
    if incremental.apply_checked_row_delta(&reverse).as_ref()!=Some(&changed)||incremental!=original{
        return Err("signed delta inverse mismatch".into());
    }
    // Coarsen changed weighted coordinates to key consumers, retaining both
    // signs/weights in the exact support receipt.
    let keys=changed.iter().map(|(axis,key,_)|(axis.clone(),key.clone())).collect::<BTreeSet<_>>();
    let changed_supports=changed.iter().map(|c|json!({"axis":c.0,"key":c.1,"multiplicity":c.2,
        "before":original.owners_for(c).cloned().unwrap_or_default(),
        "after":expected.owners_for(c).cloned().unwrap_or_default()})).collect::<Vec<_>>();
    let unchanged_input_pairs=pairs.iter().filter(|(a,b)|before["windows"][*a]["original_input_sha256"]==after["windows"][*b]["original_input_sha256"]).count();
    Ok(json!({"schema":"slr.native-report-routing-delta-audit.v1","declared_window_pairs":pairs,
        "removed_before_windows":(0..old_n).filter(|i|!map.contains_key(i)).collect::<Vec<_>>(),
        "added_after_windows":(0..new_n).filter(|i|!targets.contains(i)).collect::<Vec<_>>(),
        "changed_owner_rows":delta.keys().collect::<Vec<_>>(),"affected_key_count":keys.len(),
        "changed_weighted_supports":changed_supports,"changed_key_consumers":keys,
        "exact_input_digest_equal_declared_pairs":unchanged_input_pairs,
        "owner_chart":"0=unmatched_before_ordinal;1=after_ordinal_or_declared_transport_target",
        "full_rebuild_parity":true,"signed_delta_reverse_parity":true,
        "exact_changed_support_on_declared_chart":true,"unique_original_occurrence_transport_paid":false,
        "full_source_dependency_closure_paid":false,"incremental_publication_authorized":false,
        "protected_omission_authorized":false,"world_truth_paid":false}))
}

/// Read both sealed, digest-pinned projections within one read-only snapshot.
/// This is an audit endpoint, not a writer or a semantic identity resolver.
pub fn inspect_native_report_routing_delta(config:&DatabaseConfig,before:&str,after:&str,pairs:&[(usize,usize)])->Result<Value,String>{
    if pairs.len()>100000{return Err("transport chart exceeds audit budget".into());}
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.transaction().map_err(pg)?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'").map_err(pg)?;
    let load=|tx:&mut Transaction<'_>,pin:&str|->Result<Value,String>{
        let (h,sealed)=read_header(tx,pin)?;
        if !sealed||h["projection_version"]!=2{return Err("delta requires sealed weighted projection".into());}
        let body=reopen_all(tx,pin)?;
        if digest(&body)?!=pin{return Err("routing delta digest mismatch".into());}
        Ok(body)
    };
    let a=load(&mut tx,before)?;let b=load(&mut tx,after)?;
    let mut receipt=audit_weighted_route_delta(&a,&b,pairs)?;
    receipt["before_routing_sha256"]=json!(before);receipt["after_routing_sha256"]=json!(after);
    receipt["before_source_revision_ref"]=a["header"]["source_revision_ref"].clone();
    receipt["after_source_revision_ref"]=b["header"]["source_revision_ref"].clone();
    tx.commit().map_err(pg)?;
    Ok(receipt)
}

#[cfg(test)]
mod weighted_delta_tests{
    use super::*;
    fn fixture(weights:Vec<usize>)->Value{
        let n=weights.len();
        let axes=AXES.into_iter().map(|axis|(axis.to_owned(),if axis=="name_postings"{
            BTreeMap::from([("alice".to_owned(),(0..n).collect::<Vec<_>>())])
        }else{BTreeMap::new()})).collect();
        let codec=SharedPostingCodec::encode(axes,n).unwrap();
        json!({"schema":"slr.native-report-routing-projection.v2",
            "header":{"projection_version":2,"manifest_sha256":"m","index_sha256":"i","source_revision_ref":"rev",
                "source_sha256":"sha","parser_run_ref":"parser","consumer_ref":"consumer","ordering":"original",
                "requested_window_regions":1,"total_parser_job_regions":n,"window_count":n},
            "windows":(0..n).map(|i|json!({"first_region":i,"selected_regions":1,"original_input_sha256":format!("w{i}"),"predicates":0})).collect::<Vec<_>>(),
            "supports":codec.supports,"axes":codec.axes,"mention_multiplicities":[[weights]]})
    }
    #[test]
    fn weighted_delta_retains_count_change_and_unmatched_windows(){
        let a=fixture(vec![1,2]);let b=fixture(vec![2,3,1]);
        let result=audit_weighted_route_delta(&a,&b,&[(0,2),(1,0)]).unwrap();
        assert_eq!(result["added_after_windows"],json!([1]));
        assert_eq!(result["removed_before_windows"],json!([]));
        assert_eq!(result["changed_owner_rows"],json!([[1,1]]));
        assert_eq!(result["affected_key_count"],1);
        assert_eq!(result["full_rebuild_parity"],true);
        assert_eq!(result["unique_original_occurrence_transport_paid"],false);
        let changed=audit_weighted_route_delta(&a,&b,&[(0,0),(1,2)]).unwrap();
        assert_eq!(changed["changed_owner_rows"],json!([[1,0],[1,1],[1,2]]));
        assert!(audit_weighted_route_delta(&a,&b,&[(0,0),(1,0)]).is_err());
        assert!(audit_weighted_route_delta(&a,&b,&[(2,0)]).is_err());
    }
}
