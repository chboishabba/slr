//! Derived native routing projection of a pinned v2 report index. Only
//! restart blocks, shared supports and window coordinates/counts persist;
//! no report/mention/PNF payload is copied. Source owner remains original PG.
use crate::{DatabaseConfig,numeric_pnf_source_bridge::PreparedOriginalParserSnapshot,
    numeric_pnf_identity_audit::native_source_report_window_on_tx};
use crate::numeric_pnf_source_bridge::OriginalNumericSentenceFibre;
use postgres::{Client,NoTls,Transaction};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use sensiblaw_core::shared_posting_codec::{SharedPostingCodec,Block,AxisMultiplicities,decode_restart,RESTART};
use std::collections::{BTreeMap,BTreeSet};
use sensiblaw_core::shared_incidence::{SharedIncidence,CheckedRowDelta};
use sensiblaw_core::balanced_ternary::{Trit,TritFibre,pack_rank5,unpack_rank5,CenteredBigintFibre,finite_valuation3,FiniteValuation,BIGINT_TRITS};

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

// SLR-US-06 / ITIR-US-23: a bounded, candidate-only, reproducible
// projection from existing owner relations. No capsule persistence table,
// copied source bytes or alternate proof/payment authority.
const CAPSULE_MAX_ROWS:usize=4096;
fn capsule_rows(tx:&mut Transaction<'_>,sql:&str,params:&[&(dyn postgres::types::ToSql+Sync)])->Result<Vec<Value>,String>{
    let rows=tx.query(sql,params).map_err(pg)?;
    if rows.len()>CAPSULE_MAX_ROWS{return Err("capsule frontier exceeds bounded inventory; refine consumer scope".into());}
    Ok(rows.into_iter().map(|r|r.get::<_,Value>(0)).collect())
}
fn candidate_only_row(v:&Value)->bool{
    v["candidate_only"]==true&&v["creates_semantic_authority"]==false&&v["creates_legal_authority"]==false
        &&v["applicability_promoted"]==false&&v["claim_truth_promoted"]==false
}
fn observed_formal_frontier(tx:&mut Transaction<'_>,revision:&str,consumer:&str)->Result<Value,String>{
    observed_formal_frontier_scope(tx,Some(revision),consumer)
}

/// Consumer-wide protection, including other source revisions and unbound
/// open obligations. No source-filter shortcut in a publication guard.
pub(crate) fn observed_consumer_formal_frontier(tx:&mut Transaction<'_>,consumer:&str)->Result<Value,String>{
    observed_formal_frontier_scope(tx,None,consumer)
}
/// Reuse the consumer-wide original inventory in a consistent read-only
/// transaction. Pointer readback alone does not authenticate a payment.
pub fn inspect_consumer_formal_frontier(config:&DatabaseConfig,consumer:&str)->Result<Value,String>{
    if consumer.trim().is_empty(){return Err("missing consumer".into());}
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead)
        .read_only(true).start().map_err(pg)?;
    let result=observed_consumer_formal_frontier(&mut tx,consumer)?;
    tx.commit().map_err(pg)?;
    Ok(result)
}

/// One repeatable-read cut of the original registered numeric, authority,
/// formal and article acquisition owners. No lease, admission, or queue
/// acknowledgement is inferred from this observation.
pub fn inspect_joint_registered_frontier(config:&DatabaseConfig,article:&str,campaign:&str,book:&str)
    ->Result<Value,String>{
    if [article,campaign,book].iter().any(|s|s.trim().is_empty())||article==book{
        return Err("invalid distinct joint frontier scope".into());}
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead)
        .read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let snapshot:String=tx.query_one("SELECT pg_current_snapshot()::text",&[]).map_err(pg)?.get(0);
    let mut lanes=Vec::new();
    for c in [article,book]{
        let numeric=tx.query("SELECT horizon,work_state,count(*)::bigint
          FROM execution.semantic_pnf_consumer_horizon_work_queue WHERE consumer_ref=$1
          GROUP BY horizon,work_state ORDER BY horizon,work_state",&[&c]).map_err(pg)?
          .into_iter().map(|r|json!({"horizon":r.get::<_,i16>(0),"work_state":r.get::<_,i16>(1),"count":r.get::<_,i64>(2)}))
          .collect::<Vec<_>>();
        let debt=tx.query("SELECT d.demand_id,d.first_observed_at::text,
          execution.slr_native_candidate_only_authority_absent(d.demand_id),
          EXISTS(SELECT 1 FROM execution.semantic_pnf_candidate_latest_admissibility a WHERE a.demand_id=d.demand_id),
          EXISTS(SELECT 1 FROM execution.semantic_pnf_frontier_resolution r WHERE r.demand_id=d.demand_id AND r.outcome_state=2),
          EXISTS(SELECT 1 FROM execution.semantic_pnf_consumer_sufficiency_current_v1 s WHERE s.demand_id=d.demand_id AND s.certificate_state=1),
          EXISTS(SELECT 1 FROM execution.slr_native_blocked_identity_fibre_v1 b WHERE b.demand_id=d.demand_id)
          FROM execution.slr_native_h3_authority_debt d WHERE EXISTS(
            SELECT 1 FROM execution.semantic_pnf_consumer_horizon_work_queue q WHERE q.consumer_ref=$1 AND q.demand_id=d.demand_id
            UNION ALL SELECT 1 FROM execution.slr_native_consumer_source_interval i WHERE i.consumer_ref=$1 AND i.demand_id=d.demand_id)
          ORDER BY d.demand_id LIMIT 4097",&[&c]).map_err(pg)?;
        if debt.len()>4096{return Err("joint authority debt inventory bound".into());}
        let authority=debt.into_iter().map(|r|json!({"demand_id":r.get::<_,i64>(0),"first_observed_at":r.get::<_,String>(1),
            "candidate_only_authority_absent":r.get::<_,bool>(2),"original_admissibility_present":r.get::<_,bool>(3),
            "original_frontier_proof_present":r.get::<_,bool>(4),"original_sufficiency_present":r.get::<_,bool>(5),
            "blocked_identity_fibre_present":r.get::<_,bool>(6),
            "original_authority_revalidation_paid":false})).collect::<Vec<_>>();
        let formal=observed_consumer_formal_frontier(&mut tx,c)?;
        let pending=numeric.iter().filter(|r|r["work_state"]==1).map(|r|r["count"].as_i64().unwrap_or(0)).sum::<i64>();
        lanes.push(json!({"consumer_ref":c,"numeric_queue_counts":numeric,"pending_numeric":pending,
            "authority_debt":authority,"formal_frontier":formal}));
    }
    let acquisition=tx.query_one("SELECT count(*)::bigint,
        count(*) FILTER(WHERE s.source_published)::bigint,
        COALESCE(sum(w.total_keys),0)::bigint,COALESCE(sum(w.completed_keys),0)::bigint
        FROM ingest.source_report_provider_workset w
        JOIN ingest.source_report_discovery_scope s USING(consumer_ref,campaign_ref,operation_ref)
        WHERE w.consumer_ref=$1 AND w.campaign_ref=$2",&[&article,&campaign]).map_err(pg)?;
    let registered:i64=tx.query_one("SELECT count(*)::bigint FROM execution.slr_source_report_registered_work
        WHERE consumer_ref=$1 AND campaign_ref=$2",&[&article,&campaign]).map_err(pg)?.get(0);
    let numeric_empty=lanes.iter().all(|l|l["pending_numeric"]==0);
    tx.commit().map_err(pg)?;
    Ok(json!({"schema":"slr.joint-registered-frontier-observation.v1","article_consumer_ref":article,
        "book_consumer_ref":book,"campaign_ref":campaign,"postgres_snapshot":snapshot,"lanes":lanes,
        "article_provider":{"operation_count":acquisition.get::<_,i64>(0),"published_operation_count":acquisition.get::<_,i64>(1),
            "total_keys":acquisition.get::<_,i64>(2),"completed_keys":acquisition.get::<_,i64>(3)},
        "registered_article_formal_work_count":registered,"numeric_queue_empty_at_cut":numeric_empty,
        "shared_read_only_transaction":true,"observed_owner_cut_consistent":true,
        "all_producer_frontiers_observed":false,"global_frontier_complete":false,
        "independent_revalidation_paid":false,"writes_database":false}))
}

/// Reopen the actual historical authority rows of a suspended demand.
 /// A caller cannot choose an unregistered demand or infer new authority
 /// from an unchanged signed projection. This is an independent-owner
 /// handoff, not an authorization to clear debt.
pub fn inspect_native_authority_debt(config:&DatabaseConfig,consumer:&str,demand:i64)->Result<Value,String>{
    if consumer.trim().is_empty()||demand<=0{return Err("invalid authority debt scope".into());}
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead)
        .read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let debt=tx.query_opt("SELECT to_jsonb(d) FROM execution.slr_native_h3_authority_debt d
        WHERE d.demand_id=$1 AND EXISTS(SELECT 1 FROM execution.semantic_pnf_consumer_horizon_work_queue q
            WHERE q.demand_id=d.demand_id AND q.consumer_ref=$2
            UNION ALL SELECT 1 FROM execution.slr_native_consumer_source_interval i
            WHERE i.demand_id=d.demand_id AND i.consumer_ref=$2)",&[&demand,&consumer]).map_err(pg)?
        .ok_or("no registered authority debt for this demand")?.get::<_,Value>(0);
    let read=|tx:&mut Transaction<'_>,sql:&str|capsule_rows(tx,sql,&[&demand]);
    let registered=read(&mut tx,"SELECT to_jsonb(i) FROM execution.slr_native_consumer_source_interval i
        WHERE demand_id=$1 ORDER BY consumer_ref,query_ref,policy_ref,source_revision_ref,parser_run_ref LIMIT 4097")?;
    let events=read(&mut tx,"SELECT to_jsonb(a) FROM execution.semantic_pnf_candidate_admissibility_event a
        WHERE demand_id=$1 ORDER BY event_id LIMIT 4097")?;
    let current_admissibility=read(&mut tx,"SELECT to_jsonb(a) FROM execution.semantic_pnf_candidate_latest_admissibility a
        WHERE demand_id=$1 ORDER BY target_kind,target_id LIMIT 4097")?;
    let proofs=read(&mut tx,"SELECT to_jsonb(r) FROM execution.semantic_pnf_frontier_resolution r
        WHERE demand_id=$1 ORDER BY interface_id LIMIT 4097")?;
    let certificates=read(&mut tx,"SELECT to_jsonb(s) FROM execution.semantic_pnf_consumer_sufficiency_certificate s
        WHERE demand_id=$1 ORDER BY consumer_ref,query_ref,policy_ref,certificate_kind,revision LIMIT 4097")?;
    let open=read(&mut tx,"SELECT to_jsonb(o) FROM execution.semantic_pnf_demand_open_world_state o
        WHERE demand_id=$1 LIMIT 4097")?;
    let blocked_identity=read(&mut tx,"SELECT to_jsonb(b) FROM execution.slr_native_blocked_identity_fibre_v1 b
        WHERE demand_id=$1 ORDER BY source_object_id,authority_class LIMIT 4097")?;
    let invalid_h3=read(&mut tx,"SELECT to_jsonb(v) FROM execution.slr_native_h3_validity_current v
        WHERE demand_id=$1 AND NOT supported ORDER BY evidence_id LIMIT 4097")?;
    let invalid_h6=read(&mut tx,"SELECT to_jsonb(v) FROM execution.slr_native_h6_validity_current v
        WHERE demand_id=$1 AND NOT supported ORDER BY evidence_id LIMIT 4097")?;
    let candidate_absent:bool=tx.query_one("SELECT execution.slr_native_candidate_only_authority_absent($1)",&[&demand]).map_err(pg)?.get(0);
    let licence_installed:bool=tx.query_one("SELECT to_regclass('execution.slr_recursive_query_licence') IS NOT NULL",&[]).map_err(pg)?.get(0);
    let licences=if licence_installed{capsule_rows(&mut tx,"SELECT to_jsonb(l) FROM execution.slr_recursive_query_licence l
        WHERE consumer_ref=$1 AND binding->'numeric_binding'->'demand_id'=to_jsonb($2::bigint)
        ORDER BY licence_ref LIMIT 4097",&[&consumer,&demand])?}else{Vec::new()};
    let payload=json!({"consumer_ref":consumer,"demand_id":demand,"debt":debt,"registered_source_intervals":registered,
        "original_admissibility_history":events,"current_admissibility":current_admissibility,
        "original_frontier_resolutions":proofs,"original_sufficiency_history":certificates,
        "original_open_world_state":open,"blocked_identity_fibres":blocked_identity,
        "unsupported_h3_atoms":invalid_h3,"unsupported_h6_atoms":invalid_h6,
        "guarded_query_licences":licences,"candidate_only_authority_absent":candidate_absent});
    let binding=digest(&payload)?;
    tx.commit().map_err(pg)?;
    Ok(json!({"schema":"slr.native-authority-debt-handoff.v1","owner_readset_digest":binding,
        "owner_readset":payload,"status":if candidate_absent{"requires_original_candidate_reconciliation"}else{"held_original_authority_owner_revalidation_required"},
        "shared_read_only_transaction":true,"independent_revalidation_paid":false,
        "debt_retired":false,"writes_database":false,"world_truth_paid":false}))
}

/// Routing-only receiver for exact supplied live residual/proposition pairs.
/// This is NOT the consumer-wide protection inventory used by publication,
/// and does not authenticate or read route/evidence/payment pointers.
pub fn inspect_consumer_formal_route_demands(config:&DatabaseConfig,consumer:&str,pairs:&[(String,String)])
    ->Result<Value,String>{
    if consumer.trim().is_empty()||pairs.len()>CAPSULE_MAX_ROWS||
        pairs.iter().any(|(r,p)|r.trim().is_empty()||p.trim().is_empty()){
        return Err("invalid exact formal route demand scope".into());
    }
    let keys:BTreeSet<_>=pairs.iter().cloned().collect();
    let residuals=keys.iter().map(|(r,_)|r.clone()).collect::<Vec<_>>();
    let propositions=keys.iter().map(|(_,p)|p.clone()).collect::<Vec<_>>();
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead)
        .read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    let schema=tx.query_one("SELECT to_regclass('legal_controversy.proof_obligation') IS NOT NULL,
        to_regclass('formal_bridge.demand') IS NOT NULL,to_regclass('formal_bridge.route_receipt') IS NOT NULL,
        to_regclass('formal_bridge.evidence') IS NOT NULL,to_regclass('formal_bridge.payment') IS NOT NULL",&[]).map_err(pg)?;
    let obligations:bool=schema.get(0);
    let present=(1..5).map(|i|schema.get::<_,bool>(i)).collect::<Vec<_>>();
    let formal_store=present.iter().all(|x|*x);
    if (present.iter().any(|x|*x)&&!formal_store)||(formal_store&&!obligations){return Err("partial formal owner schema".into());}
    let demands=if formal_store&&!keys.is_empty(){
        capsule_rows(&mut tx,"SELECT to_jsonb(d) FROM unnest($2::text[],$3::text[]) AS k(residual_ref,proposition_ref)
          JOIN formal_bridge.demand d ON d.consumer_ref=$1 AND d.residual_ref=k.residual_ref AND d.proposition_ref=k.proposition_ref
          JOIN legal_controversy.proof_obligation o ON o.obligation_ref=d.obligation_ref AND o.is_open
          ORDER BY d.demand_ref LIMIT 4097",&[&consumer,&residuals,&propositions])?
    }else{vec![]};
    let ids=demands.iter().map(|d|field(d,"demand_ref").map(str::to_owned)).collect::<Result<Vec<_>,_>>()?;
    let checked_demands=sensiblaw_formal_proof_bridge::load_open_demands_tx(&mut tx,&ids)
        .map_err(|e|e.to_string())?;
    let mut protected=BTreeSet::new();
    for (d,checked) in demands.iter().zip(checked_demands){
        let key=(field(d,"residual_ref")?.to_owned(),field(d,"proposition_ref")?.to_owned());
        if !keys.contains(&key)||!candidate_only_row(d){return Err("foreign or promotion-bearing route demand".into());}
        if checked.consumer_ref!=consumer||checked.residual_ref!=key.0||checked.proposition_ref.as_deref()!=Some(key.1.as_str()){
            return Err("changed exact route demand".into());
        }
        protected.insert(field(d,"obligation_ref")?.to_owned());
    }
    tx.rollback().map_err(pg)?;
    Ok(json!({"schema":"slr.source-report-observed-formal-frontier.v1","source_revision_ref":null,
        "consumer_ref":consumer,"scope":"routing_only_exact_open_residual_proposition_pairs",
        "formal_store_present":formal_store,"obligation_store_present":obligations,"demands":demands,
        "protected_open_obligation_refs":protected,"requested_pairs":keys,
        "formal_pointer_authentication_paid":false,"global_protection_inventory_complete":false,
        "route_evidence_payment_pointers_read":false,"actual_examined_rows_measured":false}))
}

/// Reopen a genuinely independent formal-premise payment in the original
/// database, bind it to the exact live consumer/residual/proposition and emit
/// explicit wake nominations. No whole-fibre closure or persistent admission.
pub fn inspect_authenticated_consumer_formal_payment(config:&DatabaseConfig,consumer:&str,
    residual:&str,proposition:&str,evidence:&str,locator:&crate::RefereeReceiptLocator)
    ->Result<Value,String>{
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable)
        .read_only(true).start().map_err(pg)?;
    let receipt=authenticated_consumer_formal_payment_tx(&mut tx,consumer,residual,proposition,evidence,locator)?;
    tx.commit().map_err(pg)?;
    Ok(receipt)
}

fn authenticated_consumer_formal_payment_tx(tx:&mut Transaction<'_>,consumer:&str,
    residual:&str,proposition:&str,evidence:&str,locator:&crate::RefereeReceiptLocator)
    ->Result<Value,String>{
    authenticated_consumer_formal_payment_selected_tx(tx,consumer,residual,proposition,evidence,locator,None)
        .map(|(wake,_)|wake)
}

/// Selected reopening consumes the original application coordinates.
fn authenticated_consumer_formal_payment_selected_tx(tx:&mut Transaction<'_>,consumer:&str,
    residual:&str,proposition:&str,evidence:&str,locator:&crate::RefereeReceiptLocator,
    selector:Option<(&str,&str,&str,&str)>)
    ->Result<(Value,String),String>{
    let (checked,raw)=match selector{
        Some(s)=>sensiblaw_formal_proof_bridge::reopen_selected_jmd_application_tx_with_receipt(tx,evidence,locator,s),
        None=>sensiblaw_formal_proof_bridge::reopen_authenticated_formal_evidence_tx_with_receipt(tx,evidence,locator),
    }.map_err(|e|e.to_string())?;
    let paid=checked.payment();
    let demand=sensiblaw_formal_proof_bridge::load_open_demand_tx(tx,&paid.demand_ref)
        .map_err(|e|e.to_string())?;
    if demand.consumer_ref!=consumer||demand.residual_ref!=residual||
        demand.proposition_ref.as_deref()!=Some(proposition)||!paid.formal_premise_paid||
        paid.statement_digest!=demand.statement_digest||paid.obligation_ref!=demand.obligation_ref||
        paid.creates_legal_authority||paid.applicability_promoted||paid.claim_truth_promoted{
        return Err("foreign formal consumer premise".into());
    }
    let receipt=json!({"schema":"slr.recursive-authenticated-formal-wake.v1",
        "consumer_ref":consumer,"residual_ref":residual,"proposition_ref":proposition,
        "demand_ref":demand.demand_ref,"obligation_ref":demand.obligation_ref,
        "pnf_revision_ref":demand.pnf_revision_ref,"statement_digest":demand.statement_digest,
        "source_revision_refs":demand.source_revision_refs,"dependent_refs":demand.dependent_refs,
        "evidence_ref":paid.evidence_ref,"reopen_refs":paid.reopen_refs,
        "referee_locator":{"repo":locator.repo,"sha":locator.sha,"path":locator.path,
            "canonical_thread_id":locator.canonical_thread_id},
        "formal_premise_observed_authenticated":true,"consumer_re_evaluation_required":true,
        "same_snapshot_consumer_admission_paid":false,"coverage_paid":false,
        "world_truth_paid":false,"semantic_identity_paid":false});
    Ok((receipt,raw))
}

/// Durable candidate wake history. No source payload is copied, no residual
/// is closed, and no authority is issued by this table. A prior observation
/// is never accepted as a current authenticated premise on retry.
const RECURSIVE_FORMAL_WAKE_SQL:&str=r#"
CREATE TABLE IF NOT EXISTS execution.slr_recursive_formal_wake (
    wake_ref text NOT NULL,
    attempt_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    consumer_ref text NOT NULL,
    residual_ref text NOT NULL,
    evidence_ref text NOT NULL,
    observation jsonb NOT NULL,
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    CHECK (observation @> '{"same_snapshot_consumer_admission_paid":false,"coverage_paid":false,"durable_admission_paid":false}'::jsonb),
    CHECK ((observation->>'consumer_ref' = consumer_ref AND observation->>'residual_ref' = residual_ref
        AND observation->>'evidence_ref' = evidence_ref AND observation->>'wake_ref' = wake_ref) IS TRUE)
);
CREATE INDEX IF NOT EXISTS slr_recursive_formal_wake_consumer_idx
    ON execution.slr_recursive_formal_wake(consumer_ref,wake_ref,attempt_id DESC);
"#;

/// Select only an independently issued numeric domain binding. A missing
/// binding is an explicit hold, not a reason to infer a numeric demand ID
/// from an article or a human-readable proposition.
fn numeric_probe_coordinates(binding:&Value,wake:&Value)
    ->Result<(String,String,String,i64,String,i16),String>{
    if binding["schema"]!="slr-native-query-sufficiency-binding-v1"
        ||binding["consumer_ref"]!=wake["consumer_ref"]
        ||binding["formal_demand_ref"]!=wake["demand_ref"]
        ||binding["obligation_ref"]!=wake["obligation_ref"]
        ||binding["evidence_ref"]!=wake["evidence_ref"]
        ||binding["statement_digest"]!=wake["statement_digest"]
        ||binding["policy_ref"]!=""
        ||!wake["source_revision_refs"].as_array().is_some_and(|xs|xs.contains(&binding["source_revision_ref"])){
        return Err("foreign numeric query binding".into());
    }
    let id=binding["demand_id"].as_i64().filter(|n|*n>0).ok_or("invalid numeric demand")?;
    let horizon=binding["horizon"].as_i64().filter(|n|matches!(*n,3|6|9)).ok_or("invalid horizon")? as i16;
    let sha=field(binding,"source_sha256")?;
    if sha.len()!=64||!sha.bytes().all(|b|b.is_ascii_hexdigit()){return Err("invalid source digest".into());}
    Ok((field(binding,"numeric_run_ref")?.into(),field(binding,"document_ref")?.into(),
        sha.into(),id,field(binding,"query_ref")?.into(),horizon))
}

// A durable handle to an independently authenticated proof, not an
// unguarded m095 sufficiency certificate. The original packet includes
// sufficiency records; publishing a permanent SQL stop would change the
// exact proof input and must not happen without a new currentness contract.
const RECURSIVE_QUERY_LICENCE_SQL:&str=r#"
CREATE TABLE IF NOT EXISTS execution.slr_recursive_query_licence(
    licence_ref text PRIMARY KEY, consumer_ref text NOT NULL,
    scope_ref text NOT NULL, projection_revision bigint NOT NULL CHECK(projection_revision>0),
    binding jsonb NOT NULL,
    withdrawn_at timestamptz, withdrawal_reason text,
    CHECK ((withdrawn_at IS NULL)=(withdrawal_reason IS NULL))
);
CREATE INDEX IF NOT EXISTS slr_recursive_query_licence_scope_idx
    ON execution.slr_recursive_query_licence(scope_ref,projection_revision) WHERE withdrawn_at IS NULL;
CREATE TABLE IF NOT EXISTS execution.slr_recursive_query_licence_history(
    event_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    licence_ref text NOT NULL REFERENCES execution.slr_recursive_query_licence(licence_ref),
    event_kind text NOT NULL CHECK(event_kind IN ('issued','revalidated','withdrawn')),
    reason text NOT NULL, recorded_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
"#;

fn ensure_recursive_licence_schema(tx:&mut Transaction<'_>)->Result<(),String>{
    let exists:bool=tx.query_one("SELECT to_regclass('execution.slr_recursive_query_licence') IS NOT NULL",&[]).map_err(pg)?.get(0);
    if !exists{
        tx.query_one("SELECT pg_advisory_xact_lock(hashtext('slr-recursive-query-licence-schema-v1'))",&[]).map_err(pg)?;
        tx.batch_execute(RECURSIVE_QUERY_LICENCE_SQL).map_err(pg)?;
    }
    Ok(())
}

/// Reopen the original registered numeric slice when a previously live
/// guarded application is withdrawn. The historical mathematical product is
/// not invalidated. Unlike issuance, a withdrawal may refer to a now
/// nonselected source; do not demand current selection or readmit it.
fn withdrawn_licence_coordinate(licence:&str,consumer:&str,binding:&Value)->Result<Value,String>{
    if binding["schema"]!="slr.guarded-native-query-licence.v1"||binding["consumer_ref"]!=consumer
        ||licence!=format!("sha256:{}",crate::numeric_pnf_identity_audit::recorded_factor_cache_digest(binding).map_err(|e|e.to_string())?){
        return Err("foreign withdrawn licence inverse".into());}
    let n=&binding["numeric_binding"];
    if n["schema"]!="slr-native-query-sufficiency-binding-v1"||n["consumer_ref"]!=consumer
        ||n["policy_ref"]!=""||n["evidence_ref"]!=binding["evidence_ref"]{
        return Err("foreign withdrawn numeric binding".into());}
    let id=n["demand_id"].as_i64().filter(|v|*v>0).ok_or("invalid withdrawn demand")?;
    let h=n["horizon"].as_i64().filter(|v|matches!(*v,3|6|9)).ok_or("invalid withdrawn horizon")?;
    let sha=field(n,"source_sha256")?;
    if sha.len()!=64||!sha.bytes().all(|b|b.is_ascii_hexdigit()){return Err("invalid withdrawn source digest".into());}
    Ok(json!({"run_ref":field(n,"numeric_run_ref")?,"document_ref":field(n,"document_ref")?,
        "source_revision_ref":field(n,"source_revision_ref")?,"source_sha256":sha,
        "demand_id":id,"consumer_ref":consumer,"query_ref":field(n,"query_ref")?,
        "policy_ref":n["policy_ref"],"minimum_horizon":h}))
}
fn nominate_withdrawn_licence_work_tx(tx:&mut Transaction<'_>,rows:&[postgres::Row])->Result<u64,String>{
    if rows.is_empty(){return Ok(0);}
    if rows.len()>4096{return Err("withdrawal batch exceeds bound".into());}
    let mut coords=Vec::with_capacity(rows.len());
    for r in rows{
        coords.push(withdrawn_licence_coordinate(&r.get::<_,String>(0),&r.get::<_,String>(1),&r.get::<_,Value>(2))?);
    }
    let owners=tx.query_one("SELECT to_regclass('execution.slr_native_consumer_source_interval') IS NOT NULL,
        to_regclass('execution.semantic_pnf_consumer_horizon_work_queue') IS NOT NULL",&[]).map_err(pg)?;
    if !owners.get::<_,bool>(0)&&!owners.get::<_,bool>(1){return Ok(0);}
    if !owners.get::<_,bool>(0)||!owners.get::<_,bool>(1){return Err("partial native withdrawal owner schema".into());}
    // Set-wise exact dependency join. No fabricated demand or queue key; a
    // later horizon is affected only if it was actually registered.
    tx.execute("WITH retired AS MATERIALIZED (
        SELECT DISTINCT * FROM jsonb_to_recordset($1::jsonb) AS x(run_ref text,document_ref text,
          source_revision_ref text,source_sha256 text,demand_id bigint,consumer_ref text,
          query_ref text,policy_ref text,minimum_horizon smallint)
      ), affected AS MATERIALIZED (
        SELECT DISTINCT w.demand_id,w.consumer_ref,w.query_ref,w.policy_ref,w.horizon
        FROM retired x JOIN execution.slr_native_consumer_source_interval i
          ON i.run_ref=x.run_ref AND i.document_ref=x.document_ref AND i.source_revision_ref=x.source_revision_ref
          AND i.source_sha256=x.source_sha256 AND i.demand_id=x.demand_id AND i.consumer_ref=x.consumer_ref
          AND i.query_ref=x.query_ref AND i.policy_ref=x.policy_ref
        JOIN execution.semantic_pnf_consumer_horizon_work_queue w
          ON w.demand_id=i.demand_id AND w.consumer_ref=i.consumer_ref AND w.query_ref=i.query_ref
          AND w.policy_ref=i.policy_ref AND w.horizon>=x.minimum_horizon
      ) UPDATE execution.semantic_pnf_consumer_horizon_work_queue w SET work_state=1,completed_at=NULL
        FROM affected a WHERE (w.demand_id,w.consumer_ref,w.query_ref,w.policy_ref,w.horizon)
          =(a.demand_id,a.consumer_ref,a.query_ref,a.policy_ref,a.horizon)
          AND (w.work_state<>1 OR w.completed_at IS NOT NULL)",&[&json!(coords)]).map_err(pg)
}

/// A producer revision change retires old proof handles atomically. Later
/// restoration never resurrects a withdrawn proof.
pub(crate) fn withdraw_stale_identity_licences_tx(tx:&mut Transaction<'_>,
    scope:&str,revision:i64)->Result<(),String>{
    let installed:bool=tx.query_one("SELECT to_regclass('execution.slr_recursive_query_licence') IS NOT NULL",&[]).map_err(pg)?.get(0);
    if !installed{return Ok(());}
    let rows=tx.query("WITH retired AS (
        UPDATE execution.slr_recursive_query_licence
        SET withdrawn_at=clock_timestamp(),withdrawal_reason='original_projection_revision_changed'
        WHERE scope_ref=$1 AND projection_revision<>$2 AND withdrawn_at IS NULL RETURNING licence_ref,consumer_ref,binding
      ), logged AS (INSERT INTO execution.slr_recursive_query_licence_history(licence_ref,event_kind,reason)
        SELECT licence_ref,'withdrawn','original_projection_revision_changed' FROM retired RETURNING licence_ref)
      SELECT r.licence_ref,r.consumer_ref,r.binding FROM retired r JOIN logged USING(licence_ref)",
        &[&scope,&revision]).map_err(pg)?;
    nominate_withdrawn_licence_work_tx(tx,&rows)?;
    Ok(())
}

/// Retire only guarded handles for the same explicit query/policy/source
/// scope, never all historical consumers of a revision. Initial selection
/// also retires previously issued nonselected generic revision handles.
pub(crate) fn withdraw_nonselected_source_licences_tx(tx:&mut Transaction<'_>,
    consumer:&str,query:&str,policy:&str,source:&str,provider:&str,selected:&str)->Result<u64,String>{
    let installed:bool=tx.query_one("SELECT to_regclass('execution.slr_recursive_query_licence') IS NOT NULL",&[])
        .map_err(pg)?.get(0);
    if !installed{return Ok(0);}
    let rows=tx.query("WITH retired AS (
        UPDATE execution.slr_recursive_query_licence l
        SET withdrawn_at=clock_timestamp(),withdrawal_reason='scoped_source_selection_changed'
        WHERE l.consumer_ref=$1 AND l.withdrawn_at IS NULL
          AND l.binding->'numeric_binding'->>'query_ref'=$2
          AND l.binding->'numeric_binding'->>'policy_ref'=$3
          AND EXISTS(SELECT 1 FROM ingest.generic_source_revision r
            WHERE r.source_revision_ref=l.binding->'numeric_binding'->>'source_revision_ref'
              AND r.source_ref=$4 AND r.provider_ref=$5 AND r.source_revision_ref<>$6)
        RETURNING licence_ref,consumer_ref,binding
      ), logged AS (INSERT INTO execution.slr_recursive_query_licence_history(licence_ref,event_kind,reason)
        SELECT licence_ref,'withdrawn','scoped_source_selection_changed' FROM retired RETURNING licence_ref)
      SELECT r.licence_ref,r.consumer_ref,r.binding FROM retired r JOIN logged USING(licence_ref)",
        &[&consumer,&query,&policy,&source,&provider,&selected]).map_err(pg)?;
    nominate_withdrawn_licence_work_tx(tx,&rows)?;
    Ok(rows.len() as u64)
}

fn withdraw_recursive_query_licence_tx(tx:&mut Transaction<'_>,consumer:&str,licence:&str,reason:&str)->Result<bool,String>{
    if reason.trim().is_empty(){return Err("missing withdrawal reason".into());}
    let rows=tx.query("WITH retired AS (
        UPDATE execution.slr_recursive_query_licence SET withdrawn_at=clock_timestamp(),withdrawal_reason=$3
        WHERE consumer_ref=$1 AND licence_ref=$2 AND withdrawn_at IS NULL RETURNING licence_ref,consumer_ref,binding
      ), logged AS (INSERT INTO execution.slr_recursive_query_licence_history(licence_ref,event_kind,reason)
      SELECT licence_ref,'withdrawn',$3 FROM retired RETURNING licence_ref)
      SELECT r.licence_ref,r.consumer_ref,r.binding FROM retired r JOIN logged USING(licence_ref)",
      &[&consumer,&licence,&reason]).map_err(pg)?;
    nominate_withdrawn_licence_work_tx(tx,&rows)?;
    Ok(rows.len()==1)
}

/// An authenticated new licence is an input change for the existing numeric
/// scheduler, not a proof of its downstream result. Require the original
/// persisted source interval and exact already registered horizon key.
fn nominate_guarded_licence_work_tx(tx:&mut Transaction<'_>,numeric:&Value,wake:&Value)->Result<Value,String>{
    let (run,doc,sha,id,query,horizon)=numeric_probe_coordinates(numeric,wake)?;
    let consumer=field(wake,"consumer_ref")?;
    let policy=numeric["policy_ref"].as_str().ok_or("missing policy")?;
    let revision=field(numeric,"source_revision_ref")?;
    let owners=tx.query_one("SELECT to_regclass('execution.slr_native_consumer_source_interval') IS NOT NULL,
        to_regclass('execution.semantic_pnf_consumer_horizon_work_queue') IS NOT NULL",&[]).map_err(pg)?;
    if !owners.get::<_,bool>(0)||!owners.get::<_,bool>(1){
        return Ok(json!({"status":"held_numeric_registration_owner_absent","rows_written":0}));
    }
    crate::generic_source_content_store::check_scoped_source_selection_tx(tx,consumer,&query,policy,revision)?;
    let row=tx.query_one("WITH eligible AS MATERIALIZED (
        SELECT w.demand_id,w.consumer_ref,w.query_ref,w.policy_ref,w.horizon
        FROM execution.semantic_pnf_consumer_horizon_work_queue w
        WHERE w.demand_id=$5 AND w.consumer_ref=$6 AND w.query_ref=$7 AND w.policy_ref=$8 AND w.horizon=$9
          AND EXISTS(SELECT 1 FROM execution.slr_native_consumer_source_interval i
            WHERE i.run_ref=$1 AND i.document_ref=$2 AND i.source_revision_ref=$3 AND i.source_sha256=$4
              AND i.demand_id=w.demand_id AND i.consumer_ref=w.consumer_ref
              AND i.query_ref=w.query_ref AND i.policy_ref=w.policy_ref)
        FOR UPDATE OF w
    ), changed AS (
        UPDATE execution.semantic_pnf_consumer_horizon_work_queue w SET work_state=1,completed_at=NULL
        FROM eligible e WHERE w.demand_id=e.demand_id AND w.consumer_ref=e.consumer_ref
          AND w.query_ref=e.query_ref AND w.policy_ref=e.policy_ref AND w.horizon=e.horizon
          AND (w.work_state<>1 OR w.completed_at IS NOT NULL)
        RETURNING w.demand_id
    ) SELECT (SELECT count(*) FROM eligible),(SELECT count(*) FROM changed)",
        &[&run,&doc,&revision,&sha,&id,&consumer,&query,&policy,&horizon]).map_err(pg)?;
    let matched:i64=row.get(0);let written:i64=row.get(1);
    Ok(json!({"status":if matched==1{"registered_numeric_work_pending"}else{"held_missing_exact_numeric_registration"},
        "demand_id":id,"consumer_ref":consumer,"query_ref":query,"policy_ref":policy,
        "horizon":horizon,"source_revision_ref":revision,"matched":matched,"rows_written":written,
        "numerical_result_paid":false}))
}

fn record_guarded_query_licence_tx(tx:&mut Transaction<'_>,wake:&Value,outcome:&Value,referee:&Value)
    ->Result<Value,String>{
    let delta=&outcome["identity_delta"];
    if delta["envelope_recomposition"]["signed_recomposition_checked"]!=true{
        return Ok(json!({"status":"held_recorded_envelope","durable_admission_paid":false}));
    }
    let transport=crate::numeric_pnf_identity_audit::native_identity_transport_binding_tx(tx,delta)
        .map_err(|e|e.to_string())?;
    if referee.get("slr_identity_transport_binding")!=Some(&transport){
        return Ok(json!({"status":"held_independent_transport","expected_transport_binding":transport,
            "independent_transport_authenticated":false,"durable_admission_paid":false}));
    }
    if outcome["status"]!="domain_rollback_probe_observed"||
        outcome["probe"]["formal_premise_authenticated"]!=true||
        outcome["probe"]["original_sql_stop_observed"]!=true||
        outcome["probe"]["original_sql_withdrawal_observed"]!=true{
        return Ok(json!({"status":"held_original_domain_binding","expected_transport_binding":transport,
            "independent_transport_authenticated":true,"durable_admission_paid":false}));
    }
    let mut binding=json!({"schema":"slr.guarded-native-query-licence.v1",
        "wake_ref":wake["wake_ref"],"consumer_ref":wake["consumer_ref"],"residual_ref":wake["residual_ref"],
        "proposition_ref":wake["proposition_ref"],"evidence_ref":wake["evidence_ref"],
        "referee_locator":wake["referee_locator"],"numeric_binding":outcome["probe"]["binding"],
        "transport_binding":transport});
    if let Some(app)=wake.get("checked_product_application"){
        let prep=wake.get("registered_jmd_preparation").ok_or("missing modern licence preparation")?;
        binding["checked_product_application"]=app.clone();
        binding["registered_jmd_preparation"]=prep.clone();
    }
    let licence=format!("sha256:{}",crate::numeric_pnf_identity_audit::recorded_factor_cache_digest(&binding).map_err(|e|e.to_string())?);
    let consumer=field(wake,"consumer_ref")?;
    let scope=field(&transport,"scope_ref")?;
    let revision=transport["after_revision"].as_i64().ok_or("invalid projection revision")?;
    let numeric=&binding["numeric_binding"];
    crate::generic_source_content_store::check_scoped_source_selection_tx(tx,consumer,
        field(numeric,"query_ref")?,numeric["policy_ref"].as_str().ok_or("missing policy")?,
        field(numeric,"source_revision_ref")?)?;
    ensure_recursive_licence_schema(tx)?;
    let inserted=tx.execute("INSERT INTO execution.slr_recursive_query_licence
        (licence_ref,consumer_ref,scope_ref,projection_revision,binding) VALUES($1,$2,$3,$4,$5)
        ON CONFLICT DO NOTHING",&[&licence,&consumer,&scope,&revision,&binding]).map_err(pg)?;
    let row=tx.query_one("SELECT binding,withdrawn_at IS NOT NULL FROM execution.slr_recursive_query_licence
        WHERE licence_ref=$1",&[&licence]).map_err(pg)?;
    if row.get::<_,Value>(0)!=binding{return Err("conflicting guarded licence binding".into());}
    if row.get::<_,bool>(1){
        return Ok(json!({"status":"held_withdrawn_licence","licence_ref":licence,"durable_admission_paid":false}));
    }
    let nomination=if inserted==1{
        tx.execute("INSERT INTO execution.slr_recursive_query_licence_history(licence_ref,event_kind,reason)
            VALUES($1,'issued','independent_transport_and_original_domain_probe')",&[&licence]).map_err(pg)?;
        nominate_guarded_licence_work_tx(tx,numeric,wake)?
    }else{json!({"status":"historical_licence_replay","rows_written":0})};
    Ok(json!({"status":"guarded_licence_recorded","licence_ref":licence,
        "numeric_work_nomination":nomination,
        "independent_transport_authenticated":true,"current_in_checked_snapshot":true,
        "requires_fresh_revalidation":true,"permanent_sql_stop_published":false,
        "durable_admission_paid":false}))
}

/// Revalidation is a fresh original domain check, not use of historical
/// JSON. A failed check withdraws the guarded handle. All trial certificates
/// roll back; no proof or identity row is permanently published.
pub fn revalidate_recursive_query_licence(config:&DatabaseConfig,consumer:&str,licence:&str,
    checker:&dyn Fn(&Value)->Result<Value,String>)->Result<Value,String>{
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='10000ms'").map_err(pg)?;
    // Same lock order as the original journal producer: scope before
    // licence row. A concurrent changed snapshot must serialize or refuse.
    let scope:String=tx.query_opt("SELECT scope_ref FROM execution.slr_recursive_query_licence
        WHERE consumer_ref=$1 AND licence_ref=$2",&[&consumer,&licence]).map_err(pg)?
        .ok_or("unknown consumer licence")?.get(0);
    tx.query_one("SELECT pg_advisory_xact_lock(hashtext($1))",&[&scope]).map_err(pg)?;
    let row=tx.query_opt("SELECT binding,withdrawn_at IS NOT NULL FROM execution.slr_recursive_query_licence
        WHERE consumer_ref=$1 AND licence_ref=$2 FOR UPDATE",&[&consumer,&licence]).map_err(pg)?
        .ok_or("unknown consumer licence")?;
    let binding:Value=row.get(0);
    if row.get::<_,bool>(1){tx.commit().map_err(pg)?;
        return Ok(json!({"status":"withdrawn","licence_ref":licence,"current_in_checked_snapshot":false,"durable_admission_paid":false}));}
    if format!("sha256:{}",crate::numeric_pnf_identity_audit::recorded_factor_cache_digest(&binding).map_err(|e|e.to_string())?)!=licence{return Err("corrupt guarded licence".into());}
    let result:Result<(),String>={
        let mut local=tx.transaction().map_err(pg)?;
        let checked=(||->Result<(),String>{
            let loc=&binding["referee_locator"];
            let locator=crate::RefereeReceiptLocator{repo:field(loc,"repo")?.into(),sha:field(loc,"sha")?.into(),
                path:field(loc,"path")?.into(),canonical_thread_id:field(loc,"canonical_thread_id")?.into()};
            let evidence=field(&binding,"evidence_ref")?;
            let selector=binding.get("checked_product_application").map(selected_application_coordinates).transpose()?;
            let (wake,raw)=authenticated_consumer_formal_payment_selected_tx(&mut local,consumer,
                field(&binding,"residual_ref")?,field(&binding,"proposition_ref")?,evidence,&locator,selector)?;
            let referee:Value=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
            if selector.is_some(){
                crate::source_report_registered_work::validate_registered_jmd_licence_preparation_tx(
                    &mut local,consumer,&binding["registered_jmd_preparation"],
                    &binding["checked_product_application"],&referee,&locator,evidence)?;
            }
            let numeric=&binding["numeric_binding"];
            let (run,doc,sha,id,query,horizon)=numeric_probe_coordinates(numeric,&wake)?;
            crate::generic_source_content_store::check_scoped_source_selection_tx(&mut local,consumer,&query,
                numeric["policy_ref"].as_str().ok_or("missing policy")?,field(numeric,"source_revision_ref")?)?;
            let delta=crate::numeric_pnf_identity_audit::record_native_identity_projection_checked_tx(
                &mut local,&run,&doc,&sha,id,consumer,&query,"",Some(checker)).map_err(|e|e.to_string())?;
            let transport=crate::numeric_pnf_identity_audit::native_identity_transport_binding_tx(&mut local,&delta)
                .map_err(|e|e.to_string())?;
            if transport!=binding["transport_binding"]||referee.get("slr_identity_transport_binding")!=Some(&transport){
                return Err("independent transport no longer current".into());
            }
            let probe=crate::numeric_pnf_identity_audit::probe_authenticated_native_query_admission_selected_tx(
                &mut local,&run,&doc,&sha,id,consumer,&query,horizon,evidence,&locator,selector).map_err(|e|e.to_string())?;
            if probe["binding"]!=*numeric||probe["original_sql_stop_observed"]!=true||
                probe["original_sql_withdrawal_observed"]!=true{return Err("original domain licence no longer current".into());}
            Ok(())
        })();
        match checked{Ok(())=>{local.commit().map_err(pg)?;Ok(())},
            Err(e)=>{local.rollback().map_err(pg)?;Err(e)}}
    };
    let answer=match result{
        Ok(())=>{
            // A separate producer may have retired the handle; serializable
            // currentness and the locked row make this check fail closed.
            let current:bool=tx.query_one("SELECT withdrawn_at IS NULL FROM execution.slr_recursive_query_licence
                WHERE licence_ref=$1",&[&licence]).map_err(pg)?.get(0);
            if !current{return Err("licence retired during revalidation".into());}
            tx.execute("INSERT INTO execution.slr_recursive_query_licence_history(licence_ref,event_kind,reason)
                VALUES($1,'revalidated','fresh_original_proof_and_domain_check')",&[&licence]).map_err(pg)?;
            json!({"status":"current_in_checked_snapshot","licence_ref":licence,"current_in_checked_snapshot":true,
                "requires_fresh_revalidation":true,"permanent_sql_stop_published":false,"durable_admission_paid":false})
        },
        Err(reason)=>{
            withdraw_recursive_query_licence_tx(&mut tx,consumer,licence,&reason)?;
            json!({"status":"withdrawn","licence_ref":licence,"reason":reason,
                "current_in_checked_snapshot":false,"durable_admission_paid":false})
        }
    };
    tx.commit().map_err(pg)?;
    Ok(answer)
}

pub fn withdraw_recursive_query_licence(config:&DatabaseConfig,consumer:&str,licence:&str,reason:&str)->Result<Value,String>{
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable).start().map_err(pg)?;
    let exists:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM execution.slr_recursive_query_licence
        WHERE consumer_ref=$1 AND licence_ref=$2)",&[&consumer,&licence]).map_err(pg)?.get(0);
    if !exists{return Err("unknown consumer licence".into());}
    let retired=withdraw_recursive_query_licence_tx(&mut tx,consumer,licence,reason)?;
    tx.commit().map_err(pg)?;
    Ok(json!({"status":"withdrawn","licence_ref":licence,"new_withdrawal":retired,
        "current_in_checked_snapshot":false,"durable_admission_paid":false}))
}

/// Reopen the actual original formal premise and, where the independent
/// referee supplied the exact numeric consumer binding, execute the existing
/// domain stop/withdrawal rollback probe. Persist the wake and its outcome in
/// the same serializable transaction. The domain probe never publishes a
/// persistent certificate; withdrawal/currentness is still an open weld.
pub fn record_recursive_formal_wake(config:&DatabaseConfig,consumer:&str,
    residual:&str,proposition:&str,evidence:&str,locator:&crate::RefereeReceiptLocator)
    ->Result<Value,String>{
    record_recursive_formal_wake_checked(config,consumer,residual,proposition,evidence,locator,None)
}

pub fn record_recursive_formal_wake_checked(config:&DatabaseConfig,consumer:&str,
    residual:&str,proposition:&str,evidence:&str,locator:&crate::RefereeReceiptLocator,
    checker:Option<&dyn Fn(&Value)->Result<Value,String>>)
    ->Result<Value,String>{
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable)
        .start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='10000ms'").map_err(pg)?;
    let result=record_recursive_formal_wake_checked_on_tx(&mut tx,consumer,residual,proposition,evidence,locator,checker,None)?;
    tx.commit().map_err(pg)?;
    Ok(result)
}

/// Same authenticated consumer receiver, with an optional exact source-work
/// binding. The caller owns the serializable transaction; an old nomination
/// cannot pay a different live demand even with the same proposition label.
pub(crate) fn record_recursive_formal_wake_checked_on_tx(tx:&mut Transaction<'_>,consumer:&str,
    residual:&str,proposition:&str,evidence:&str,locator:&crate::RefereeReceiptLocator,
    checker:Option<&dyn Fn(&Value)->Result<Value,String>>,nomination:Option<&Value>)
    ->Result<Value,String>{
    record_recursive_formal_wake_context_on_tx(tx,consumer,residual,proposition,evidence,locator,checker,nomination,None)
}

/// The existing wake owner records the reviewed selection as causal context
/// before hashing the attempt. This does not turn the selection into proof.
pub(crate) fn record_recursive_formal_wake_context_on_tx(tx:&mut Transaction<'_>,consumer:&str,
    residual:&str,proposition:&str,evidence:&str,locator:&crate::RefereeReceiptLocator,
    checker:Option<&dyn Fn(&Value)->Result<Value,String>>,nomination:Option<&Value>,
    selection:Option<&Value>)->Result<Value,String>{
    record_recursive_formal_wake_product_on_tx(tx,consumer,residual,proposition,evidence,locator,
        checker,nomination,selection,None)
}

fn selected_application_coordinates(app:&Value)->Result<(&str,&str,&str,&str),String>{
    if app["schema"]!="slr.jmd-checked-application.v1"{return Err("invalid checked application schema".into());}
    Ok((field(app,"checked_product_sha256")?,field(app,"candidate_product_sha256")?,
        field(app,"work_ref")?,field(app,"preparation_readset_sha256")?))
}

/// A checked-product application is a compact causal coordinate in the
/// existing wake owner. The independent receipt remains the product store.
pub(crate) fn record_recursive_formal_wake_product_on_tx(tx:&mut Transaction<'_>,consumer:&str,
    residual:&str,proposition:&str,evidence:&str,locator:&crate::RefereeReceiptLocator,
    checker:Option<&dyn Fn(&Value)->Result<Value,String>>,nomination:Option<&Value>,
    selection:Option<&Value>,checked_binding:Option<&Value>)->Result<Value,String>{
    let selector=checked_binding.map(|binding|->Result<(&str,&str,&str,&str),String>{
        let app=&binding["application"];
        if binding["checked_product_sha256"]!=app["checked_product_sha256"] ||
            binding["candidate_product_sha256"]!=app["candidate_product_sha256"] {
            return Err("foreign checked product application coordinates".into());
        }
        selected_application_coordinates(app)
    }).transpose()?;
    let (mut wake,raw)=authenticated_consumer_formal_payment_selected_tx(
        tx,consumer,residual,proposition,evidence,locator,selector)?;
    if let Some(nomination)=nomination{
        crate::source_report_registered_work::check_nomination_matches_wake(nomination,&wake)?;
        // Causal context is bound before hashing/recording the same wake.
        wake["registered_source_work"]=nomination.clone();
    }
    if let Some(selection)=selection{
        if selection["consumer_ref"]!=consumer||selection["demand_ref"]!=wake["demand_ref"]
            ||!wake["source_revision_refs"].as_array().is_some_and(|a|a.contains(&selection["source_revision_ref"])){
            return Err("foreign selected consumer wake".into());
        }
        wake["scoped_source_selection"]=selection.clone();
    }
    let referee:Value=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
    let modern=referee.get("slr_checked_product_binding").is_some()||referee.get("slr_jmd_application_binding").is_some();
    if modern!=checked_binding.is_some(){return Err("checked product requires original guarded application receiver".into());}
    if let Some(binding)=checked_binding{
        if referee["slr_jmd_application_binding"]!=binding["application"]||
            referee["slr_checked_product_binding"]["product"]!=binding["product"]||
            referee["slr_checked_product_binding"]["checked_product_sha256"]!=binding["checked_product_sha256"]||
            binding["application"]["demand_ref"]!=wake["demand_ref"]{
            return Err("foreign checked product wake binding".into());
        }
        // Do not duplicate the proof artifact or full independent product.
        wake["checked_product_application"]=binding["application"].clone();
        let prep=binding.get("registered_preparation").ok_or("missing checked application preparation")?;
        if prep["work_ref"]!=binding["application"]["work_ref"]||
            prep["preparation_readset_sha256"]!=binding["application"]["preparation_readset_sha256"]{
            return Err("foreign checked application preparation".into());
        }
        wake["registered_jmd_preparation"]=prep.clone();
        // Query/policy is a separate, independently nominated application
        // coordinate. Missing/invalid numeric scope stays explicitly absent.
        if let Some(b)=referee.get("slr_numeric_query_binding"){
            if numeric_probe_coordinates(b,&wake).is_ok(){
                wake["checked_product_numeric_scope"]=json!({"query_ref":b["query_ref"],
                    "policy_ref":b["policy_ref"],"source_revision_ref":b["source_revision_ref"]});
            }
        }
    }
    let wake_ref=digest(&wake)?;
    if modern{
        let installed:bool=tx.query_one("SELECT to_regclass('execution.slr_recursive_formal_wake') IS NOT NULL",&[]).map_err(pg)?.get(0);
        if installed{
            // This is replay of the immutable notification only, not a
            // declaration that the earlier domain probe remains current.
            if let Some(row)=tx.query_opt("SELECT observation,attempt_id FROM execution.slr_recursive_formal_wake
                WHERE consumer_ref=$1 AND wake_ref=$2 ORDER BY attempt_id DESC LIMIT 1",&[&consumer,&wake_ref]).map_err(pg)?{
                let mut previous:Value=row.get(0);
                if previous["checked_product_application"]!=wake["checked_product_application"]||
                    previous["referee_locator"]!=wake["referee_locator"]||previous["evidence_ref"]!=evidence{
                    return Err("conflicting checked product wake replay".into());
                }
                previous["attempt_id"]=json!(row.get::<_,i64>(1));
                previous["historical_notification_replay"]=json!(true);
                previous["consumer_re_evaluation_required"]=json!(true);
                previous["domain_observation_currentness_paid"]=json!(false);
                return Ok(previous);
            }
        }
    }
    let outcome=match referee.get("slr_numeric_query_binding"){
        None=>json!({"status":"held_missing_numeric_domain_binding"}),
        Some(binding) if selection.is_some_and(|s|binding["query_ref"]!=s["query_ref"]
            ||binding["policy_ref"]!=s["policy_ref"]||binding["source_revision_ref"]!=s["source_revision_ref"])=>{
            json!({"status":"held_foreign_selected_numeric_scope"})
        },
        Some(binding)=>match numeric_probe_coordinates(binding,&wake){
            Err(reason)=>json!({"status":"held_invalid_numeric_domain_binding","reason":reason}),
            Ok((run,doc,sha,id,query,horizon))=>{
                crate::generic_source_content_store::check_scoped_source_selection_tx(tx,consumer,&query,
                    "",field(binding,"source_revision_ref")?)?;
                // Reuse the actual producer-side identity projection. Its
                // journal and envelope check are in the same transaction as
                // the wake, independently of whether the premise suffices.
                let identity_delta={
                    let mut local=tx.transaction().map_err(pg)?;
                    match crate::numeric_pnf_identity_audit::record_native_identity_projection_checked_tx(
                        &mut local,&run,&doc,&sha,id,consumer,&query,"",checker){
                        Ok(delta)=>{local.commit().map_err(pg)?;delta},
                        Err(e)=>{local.rollback().map_err(pg)?;
                            json!({"status":"held_identity_projection","reason":e.to_string(),
                                "candidate_only":true,"durable_admission_paid":false})}
                    }
                };
                // Savepoint rolls back trial writes even if the native probe
                // errors. The parent transaction keeps the authenticated wake.
                match crate::numeric_pnf_identity_audit::probe_authenticated_native_query_admission_selected_tx(
                    tx,&run,&doc,&sha,id,consumer,&query,horizon,evidence,locator,selector){
                    Ok(probe)=>json!({"status":"domain_rollback_probe_observed","probe":probe,"identity_delta":identity_delta}),
                    Err(e)=>json!({"status":"held_domain_probe","reason":e.to_string(),"identity_delta":identity_delta}),
                }
            }
        }
    };
    wake["wake_ref"]=json!(wake_ref);
    let licence={
        let mut local=tx.transaction().map_err(pg)?;
        match record_guarded_query_licence_tx(&mut local,&wake,&outcome,&referee){
            Ok(v)=>{local.commit().map_err(pg)?;v},
            Err(e)=>{local.rollback().map_err(pg)?;json!({"status":"held_guarded_licence","reason":e,"durable_admission_paid":false})}
        }
    };
    wake["domain_evaluation"]=outcome;
    wake["guarded_licence"]=licence;
    wake["consumer_re_evaluation_required"]=json!(true);
    wake["durable_admission_paid"]=json!(false);
    tx.batch_execute(RECURSIVE_FORMAL_WAKE_SQL).map_err(pg)?;
    let attempt:i64=tx.query_one("INSERT INTO execution.slr_recursive_formal_wake
        (wake_ref,consumer_ref,residual_ref,evidence_ref,observation) VALUES ($1,$2,$3,$4,$5)
        RETURNING attempt_id",&[&wake_ref,&consumer,&residual,&evidence,&wake]).map_err(pg)?.get(0);
    wake["attempt_id"]=json!(attempt);
    Ok(wake)
}

/// Exact retry lookup. Returned coordinates are historical nominations only;
/// record_recursive_formal_wake must reopen them against the current referee
/// and original domain owner before any new attempt can be recorded.
pub fn inspect_recursive_formal_wake(config:&DatabaseConfig,consumer:&str,wake_ref:&str)->Result<Value,String>{
    if consumer.trim().is_empty()||wake_ref.trim().is_empty(){return Err("missing wake coordinate".into());}
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead)
        .read_only(true).start().map_err(pg)?;
    let row=tx.query_opt("SELECT observation,attempt_id FROM execution.slr_recursive_formal_wake
        WHERE consumer_ref=$1 AND wake_ref=$2 ORDER BY attempt_id DESC LIMIT 1",&[&consumer,&wake_ref])
        .map_err(pg)?.ok_or("unknown consumer wake")?;
    let mut v:Value=row.get(0);let attempt:i64=row.get(1);v["attempt_id"]=json!(attempt);
    tx.commit().map_err(pg)?;
    Ok(v)
}

/// Bounded readback of latest observations; history is retained in the
/// original table. All entries remain pending until a durable domain owner
/// implements independently checked completion and withdrawal.
pub fn inspect_recursive_formal_wakes(config:&DatabaseConfig,consumer:&str)->Result<Value,String>{
    if consumer.trim().is_empty(){return Err("missing consumer".into());}
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead)
        .read_only(true).start().map_err(pg)?;
    let installed:bool=tx.query_one("SELECT to_regclass('execution.slr_recursive_formal_wake') IS NOT NULL",&[]).map_err(pg)?.get(0);
    let rows=if installed{tx.query("SELECT DISTINCT ON (wake_ref) observation,attempt_id
        FROM execution.slr_recursive_formal_wake WHERE consumer_ref=$1
        ORDER BY wake_ref,attempt_id DESC LIMIT 4097",&[&consumer]).map_err(pg)?}else{Vec::new()};
    if rows.len()>4096{return Err("wake inventory exceeds bounded scope".into());}
    let pending=rows.into_iter().map(|r|{
        let mut v:Value=r.get(0);let attempt:i64=r.get(1);v["attempt_id"]=json!(attempt);v
    }).collect::<Vec<_>>();
    tx.commit().map_err(pg)?;
    Ok(json!({"consumer_ref":consumer,"store_installed":installed,"pending_count":pending.len(),
        "pending":pending,"durable_admission_paid":false}))
}

#[cfg(test)]
mod recursive_formal_wake_tests{
    use super::*;
    #[test]
    fn numeric_binding_requires_exact_original_scope(){
        let wake=json!({"consumer_ref":"c","demand_ref":"d","obligation_ref":"o","evidence_ref":"e",
            "statement_digest":"s","source_revision_refs":["r"]});
        let binding=json!({"schema":"slr-native-query-sufficiency-binding-v1","consumer_ref":"c",
            "formal_demand_ref":"d","obligation_ref":"o","evidence_ref":"e","statement_digest":"s",
            "source_revision_ref":"r","policy_ref":"","demand_id":1,"horizon":6,
            "source_sha256":"a".repeat(64),"numeric_run_ref":"run","document_ref":"doc","query_ref":"q"});
        assert!(numeric_probe_coordinates(&binding,&wake).is_ok());
        for (k,v) in [("consumer_ref",json!("other")),("source_revision_ref",json!("foreign")),
            ("formal_demand_ref",json!("foreign")),("evidence_ref",json!("other")),
            ("statement_digest",json!("other")),("policy_ref",json!("other")),
            ("demand_id",json!(0)),("horizon",json!(4))]{
            let mut bad=binding.clone();bad[k]=v;
            assert!(numeric_probe_coordinates(&bad,&wake).is_err());
        }
        assert!(numeric_probe_coordinates(&Value::Null,&wake).is_err());
    }
}

fn observed_formal_frontier_scope(tx:&mut Transaction<'_>,revision:Option<&str>,consumer:&str)->Result<Value,String>{
    let row=tx.query_one("SELECT to_regclass('legal_controversy.proof_obligation') IS NOT NULL,
        to_regclass('formal_bridge.demand') IS NOT NULL,to_regclass('formal_bridge.route_receipt') IS NOT NULL,
        to_regclass('formal_bridge.evidence') IS NOT NULL,to_regclass('formal_bridge.payment') IS NOT NULL",&[]).map_err(pg)?;
    let obligation_store:bool=row.get(0);
    let present=(1..5).map(|i|row.get::<_,bool>(i)).collect::<Vec<_>>();
    let formal_store=present.iter().all(|b|*b);
    if present.iter().any(|b|*b)&&!formal_store||formal_store&&!obligation_store{return Err("partial formal owner schema".into());}
    let demands=if formal_store{
        capsule_rows(tx,"SELECT to_jsonb(d) FROM formal_bridge.demand d
            WHERE d.consumer_ref=$1 AND ($2::text IS NULL OR $2=ANY(d.source_revision_refs))
            ORDER BY d.demand_ref LIMIT 4097",&[&consumer,&revision])?
    }else{Vec::new()};
    if demands.iter().any(|d|!candidate_only_row(d)){return Err("promotion-bearing formal demand".into());}
    let demand_refs=demands.iter().map(|d|field(d,"demand_ref").map(str::to_owned)).collect::<Result<Vec<_>,_>>()?;
    let obligation_refs=demands.iter().map(|d|field(d,"obligation_ref").map(str::to_owned)).collect::<Result<Vec<_>,_>>()?;
    // Unbound open obligations directly required by this consumer stay
    // protected even if no formal demand or source posting exists yet.
    let obligations=if obligation_store{
        capsule_rows(tx,"SELECT to_jsonb(o) FROM legal_controversy.proof_obligation o
            WHERE o.obligation_ref=ANY($1::text[]) OR (o.required_by=$2 AND o.is_open)
            ORDER BY o.obligation_ref LIMIT 4097",&[&obligation_refs,&consumer])?
    }else{Vec::new()};
    if obligations.iter().any(|o|!candidate_only_row(o)){return Err("promotion-bearing obligation".into());}
    let mut by_obligation=BTreeMap::new();
    for o in &obligations{
        if by_obligation.insert(field(o,"obligation_ref")?,o).is_some(){return Err("duplicate obligation".into());}
    }
    // Reuse exact demand validation and original open-obligation/PNF
    // owner checks. Historical closed obligations are not re-admitted.
    let mut pair_obligations=Vec::new();
    for d in &demands{
        if !d["source_pair_family_ref"].is_null(){
            let family=field(d,"source_pair_family_ref")?;
            let superseded:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM semantic.itir_relational_family_successor WHERE old_family_ref=$1)",&[&family]).map_err(pg)?.get(0);
            if !superseded{
                sensiblaw_formal_proof_bridge::load_open_demand_tx(tx,field(d,"demand_ref")?).map_err(|e|e.to_string())?;
            }
            pair_obligations.push(json!({"obligation_ref":d["obligation_ref"],"demand_ref":d["demand_ref"],
                "family_ref":family,"query_ref":d["source_pair_query_ref"],
                "is_open":!superseded,"candidate_only":true,"creates_semantic_authority":false,
                "creates_legal_authority":false,"applicability_promoted":false,"claim_truth_promoted":false}));
            continue;
        }
        let o=by_obligation.get(field(d,"obligation_ref")?).ok_or("missing original obligation")?;
        if o["is_open"]==true{
            sensiblaw_formal_proof_bridge::load_open_demand_tx(tx,field(d,"demand_ref")?).map_err(|e|e.to_string())?;
        }
    }
    let routes=if formal_store{capsule_rows(tx,"SELECT to_jsonb(r) FROM formal_bridge.route_receipt r
        WHERE r.demand_ref=ANY($1::text[]) ORDER BY r.route_ref LIMIT 4097",&[&demand_refs])?}else{Vec::new()};
    let evidence=if formal_store{capsule_rows(tx,"SELECT to_jsonb(e) FROM formal_bridge.evidence e
        WHERE e.demand_ref=ANY($1::text[]) ORDER BY e.evidence_ref LIMIT 4097",&[&demand_refs])?}else{Vec::new()};
    let payments=if formal_store{capsule_rows(tx,"SELECT to_jsonb(p) FROM formal_bridge.payment p
        WHERE p.demand_ref=ANY($1::text[]) ORDER BY p.evidence_ref LIMIT 4097",&[&demand_refs])?}else{Vec::new()};
    let by_demand=demands.iter().map(|d|Ok((field(d,"demand_ref")?,d))).collect::<Result<BTreeMap<_,_>,String>>()?;
    for r in routes.iter().chain(&evidence).chain(&payments){
        let d=by_demand.get(field(r,"demand_ref")?).ok_or("foreign formal dependency")?;
        if r["obligation_ref"]!=d["obligation_ref"]||r["statement_digest"]!=d["statement_digest"]{
            return Err("foreign formal statement binding".into());}
    }
    if routes.iter().any(|r|r["establishes_proof"]!=false)
        ||evidence.iter().chain(&payments).any(|r|r["creates_legal_authority"]!=false||r["applicability_promoted"]!=false||r["claim_truth_promoted"]!=false){
        return Err("promotion-bearing formal pointer".into());
    }
    let evidence_ids=evidence.iter().map(|r|field(r,"evidence_ref")).collect::<Result<BTreeSet<_>,_>>()?;
    if payments.iter().any(|r|r["evidence_ref"].as_str().is_none_or(|s|!evidence_ids.contains(s))){
        return Err("formal payment missing evidence pointer".into());
    }
    let protected=obligations.iter().chain(&pair_obligations).filter(|o|o["is_open"]==true).map(|o|field(o,"obligation_ref")).collect::<Result<BTreeSet<_>,_>>()?;
    Ok(json!({"schema":"slr.source-report-observed-formal-frontier.v1","source_revision_ref":revision,
        "consumer_ref":consumer,"formal_store_present":formal_store,"obligation_store_present":obligation_store,
        "scope":if revision.is_some(){"consumer_and_explicit_source_revision_demands_plus_consumer_required_open_obligations"}else{"all_consumer_demands_plus_consumer_required_open_obligations"},
        "demands":demands,"obligations":obligations,"source_pair_obligations":pair_obligations,"route_pointers":routes,"evidence_pointers":evidence,
        "payment_pointers":payments,"protected_open_obligation_refs":protected,
        "formal_pointer_authentication_paid":false,"global_protection_inventory_complete":false}))
}

fn add_refs(v:&Value,scalar:&[&str],arrays:&[&str],out:&mut BTreeSet<String>)->Result<(),String>{
    for k in scalar{
        if !v[*k].is_null(){out.insert(field(v,k)?.to_owned());}
    }
    for k in arrays{
        for r in array(v,k)?{out.insert(r.as_str().filter(|s|!s.is_empty()).ok_or("invalid exact reference")?.to_owned());}
    }
    Ok(())
}
fn capsule_refs(review:&Value,formal:&Value)->Result<BTreeSet<String>,String>{
    let mut refs=BTreeSet::new();
    for item in array(review,"items")?{
        add_refs(item,&["semantic_ref"],&["source_refs","provenance_refs"],&mut refs)?;
    }
    for d in array(formal,"demands")?{
        add_refs(d,&["demand_ref","obligation_ref","pnf_revision_ref","residual_ref","proposition_ref"],&["source_revision_refs","dependent_refs"],&mut refs)?;
    }
    for o in array(formal,"obligations")?{
        add_refs(o,&["obligation_ref","proposition_fibre_ref"],&[],&mut refs)?;
    }
    for r in array(formal,"route_pointers")?{
        add_refs(r,&["route_ref"],&[],&mut refs)?;
    }
    for e in array(formal,"evidence_pointers")?{
        add_refs(e,&["evidence_ref","artifact_ref","source_revision"],&["dependencies"],&mut refs)?;
    }
    for p in array(formal,"payment_pointers")?{
        add_refs(p,&["evidence_ref"],&["reopen_refs"],&mut refs)?;
    }
    Ok(refs)
}

// Reuse the family/query capsule's existing canonical length-framed
// digest owner. Different domains distinguish the two scoped projections.
fn capsule_digest(domain:&str,v:&Value)->Result<String,String>{
    crate::relational_family::context_digest(domain,v).map_err(|e|e.to_string())
}

fn assemble_state_capsule(packet:&Value,review:&Value,formal:&Value,refs:&BTreeSet<String>,obligation:&str)->Result<Value,String>{
    let h=&packet["header"];
    let protected=array(formal,"protected_open_obligation_refs")?;
    if !protected.iter().any(|r|r.as_str()==Some(obligation)){
        return Err("trigger obligation is not open in the scoped original frontier".into());
    }
    let mut routed=BTreeMap::new();let mut unresolved=BTreeSet::new();
    let mut retained=BTreeSet::new();
    let windows=array(packet,"windows")?;
    for r in refs{
        let support=packet["postings"]["exact_reference_postings"].get(r);
        if let Some(s)=support{
            let ids:Vec<usize>=serde_json::from_value(s.clone()).map_err(|e|e.to_string())?;
            if ids.is_empty()||ids.iter().any(|i|*i>=windows.len())||ids.windows(2).any(|w|w[0]>=w[1]){return Err("foreign capsule support".into());}
            retained.extend(ids.iter().copied());routed.insert(r.clone(),ids);
        }else{unresolved.insert(r.clone());}
    }
    let expansion=retained.into_iter().map(|i|json!({"ordinal":i,"window":windows[i]})).collect::<Vec<_>>();
    let body=json!({"protocol_version":"slr.scoped-state-capsule.v1","routing_sha256":packet["routing_sha256"],
        "header":h,"review_frontier":review,"formal_frontier":formal,
        "exact_reference_supports":routed,"unresolved_exact_references":unresolved,
        "original_window_expansion_pointers":expansion,
        "source_expansion_owner":"native_original_source_report",
        "transcript_bodies_copied":false,"all_original_windows_retained":true,
        "scoped_open_obligations_retained":true,"global_protection_inventory_complete":false,
        "semantic_omission_authorized":false,"world_truth_paid":false});
    let frontier_revision=capsule_digest("slr.scoped-frontier.v1",&body)?;
    let pin=capsule_digest("slr.scoped-state-capsule.v1",&body)?;
    let trigger=json!({"protocol_version":"slr.scoped-state-capsule.v1","capsule_sha256":pin,
            "frontier_revision":frontier_revision,"obligation_ref":obligation});
    Ok(json!({"schema":"slr.scoped-state-capsule-envelope.v1","capsule_sha256":pin,
        "active_scoped_frontier_revision":frontier_revision,
        "capsule_json_bytes":serde_json::to_vec(&body).map_err(|e|e.to_string())?.len(),
        "trigger_json_bytes":serde_json::to_vec(&trigger).map_err(|e|e.to_string())?.len(),
        "capsule":body,"trigger":trigger,
        "single_read_only_transaction":true,"global_frontier_revision_paid":false,
        "promotion_authorized":false,"writes_database":false}))
}

/// Deterministic scoped handoff and optional optimistic stale check.
/// The local referee must STILL enforce current active frontier and
/// authenticate evidence in its existing promotion transaction.
pub fn inspect_native_report_state_capsule(config:&DatabaseConfig,routing:&str,revision:&str,parser:&str,consumer:&str,
    obligation:&str,expected_capsule:Option<&str>,expected_frontier:Option<&str>)->Result<Value,String>{
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;let mut tx=db.transaction().map_err(pg)?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'").map_err(pg)?;
    let result=state_capsule_on_tx(&mut tx,routing,revision,parser,consumer,obligation,expected_capsule,expected_frontier)?;
    tx.commit().map_err(pg)?;Ok(result)
}

fn state_capsule_on_tx(tx:&mut Transaction<'_>,routing:&str,revision:&str,parser:&str,consumer:&str,
    obligation:&str,expected_capsule:Option<&str>,expected_frontier:Option<&str>)->Result<Value,String>{
    if obligation.trim().is_empty()||expected_capsule.is_some()!=expected_frontier.is_some(){return Err("invalid scoped capsule request".into());}
    let review=crate::review_workstation_store::inspect_source_report_review_frontier_on_tx(tx,revision,consumer).map_err(|e|e.to_string())?;
    if array(&review,"items")?.len()>CAPSULE_MAX_ROWS{return Err("review frontier exceeds capsule budget".into());}
    let formal=observed_formal_frontier(tx,revision,consumer)?;
    let refs=capsule_refs(&review,&formal)?;
    let keys=refs.iter().map(|r|("exact_reference_postings".to_owned(),r.clone())).collect();
    let packet=restrict_report_routing_on_tx(tx,routing,revision,parser,consumer,&keys)?;
    let mut result=assemble_state_capsule(&packet,&review,&formal,&refs,obligation)?;
    if let (Some(pin),Some(frontier))=(expected_capsule,expected_frontier){
        if result["capsule_sha256"]!=pin||result["active_scoped_frontier_revision"]!=frontier{
            return Err("stale scoped capsule/frontier; reproject before proposing".into());
        }
        result["expected_scoped_frontier_matches"]=json!(true);
    }else{result["expected_scoped_frontier_matches"]=json!(null);}
    Ok(result)
}

/// Exact current replay plus one original window evidence expansion, in
/// the same transaction. An unlocated obligation remains held; no caller
/// may invent a window pointer or use stale capsule state to obtain proof.
pub fn expand_native_report_state_capsule(config:&DatabaseConfig,routing:&str,revision:&str,parser:&str,consumer:&str,
    obligation:&str,pin:&str,frontier:&str,ordinal:usize)->Result<Value,String>{
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;let mut tx=db.transaction().map_err(pg)?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'").map_err(pg)?;
    let cap=state_capsule_on_tx(&mut tx,routing,revision,parser,consumer,obligation,Some(pin),Some(frontier))?;
    let body=&cap["capsule"];let h=&body["header"];
    let pointer=array(body,"original_window_expansion_pointers")?.iter().find(|p|p["ordinal"].as_u64()==u64::try_from(ordinal).ok())
        .ok_or("window not present in scoped capsule evidence pointers")?;
    let w=&pointer["window"];
    let snapshot=PreparedOriginalParserSnapshot::load(&mut tx,revision,parser,"slr-strict-numeric-pnf-v1").map_err(|e|e.to_string())?;
    if snapshot.manifest.canonical_content_sha256!=field(h,"source_sha256")?||snapshot.inventory.len()!=number(h,"total_parser_job_regions")?{
        return Err("native source/job universe mismatch".into());}
    let input=native_source_report_window_on_tx(&mut tx,revision,parser,consumer,&snapshot,
        number(w,"first_region")?,number(h,"requested_window_regions")?).map_err(|e|e.to_string())?;
    if input["schema"]!="slr.native-source-report-inputs.v1"||input["shared_transaction_snapshot"]!=true
        ||input["candidate_only"]!=true||input["world_truth_paid"]!=false
        ||input["relations"]["source_revision_ref"]!=revision||input["relations"]["parser_run_ref"]!=parser
        ||input["relations"]["source_sha256"]!=h["source_sha256"]||input["names"]["consumer_ref"]!=consumer
        ||input["relations"]["window_scope"]["first_region"]!=w["first_region"]
        ||input["relations"]["window_scope"]["selected_regions"]!=w["selected_regions"]
        ||input["relations"]["window_scope"]["total_parser_job_regions"]!=h["total_parser_job_regions"]
        ||digest(&input)?!=field(w,"original_input_sha256")?{
        return Err("original capsule expansion digest or scope mismatch".into());
    }
    tx.commit().map_err(pg)?;
    Ok(json!({"schema":"slr.scoped-state-capsule-expanded-window.v1","routing_sha256":routing,
        "capsule_sha256":pin,"active_scoped_frontier_revision":frontier,"obligation_ref":obligation,
        "source_revision_ref":revision,"parser_run_ref":parser,"consumer_ref":consumer,
        "window_ordinal":ordinal,"original_input_sha256":w["original_input_sha256"],"original_input":input,
        "exact_current_scoped_replay":true,"original_window_digest_verified":true,
        "single_read_only_transaction":true,"global_frontier_revision_paid":false,
        "promotion_authorized":false,"world_truth_paid":false,"writes_database":false}))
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
    // Exact ternary delta on the declared union of the two support fibres.
    // Zero retains an unchanged membership; outside the union is not observed.
    // Old support is necessary to decode the zero pole, not inferred from it.
    let mut ternary_cells=0usize;let mut support_sign_bytes=0usize;let mut dense_bytes=0usize;
    let mut centered_bytes=0usize;
    let mut changed_supports=Vec::new();
    for c in &changed{
        let old=original.owners_for(c).cloned().unwrap_or_default();
        let new=expected.owners_for(c).cloned().unwrap_or_default();
        let owners=old.union(&new).copied().collect::<Vec<_>>();
        let word=owners.iter().map(|o|Trit::membership_delta(old.contains(o),new.contains(o))).collect::<Vec<_>>();
        let chart=TritFibre::encode(&word);let dense=pack_rank5(&word);
        let centered=CenteredBigintFibre::encode(&word);
        let before_word=owners.iter().map(|o|if old.contains(o){Trit::Pos}else{Trit::Zero}).collect::<Vec<_>>();
        let after_word=owners.iter().map(|o|if new.contains(o){Trit::Pos}else{Trit::Zero}).collect::<Vec<_>>();
        let before_integer=CenteredBigintFibre::encode(&before_word);
        let after_integer=CenteredBigintFibre::encode(&after_word);
        let first_change=word.iter().position(|t|*t!=Trit::Zero).ok_or("changed support has no separating witness")?;
        let valuation=FiniteValuation::Exact(first_change);
        // The common owner chart is mandatory. The valuation is not a
        // distance between unaligned source IDs or a semantic similarity.
        if centered.decode().as_ref()!=Some(&word)
            ||before_integer.difference_valuation(&after_integer)!=Some(valuation)
            ||after_integer.difference_valuation(&before_integer)!=Some(valuation)
            ||finite_valuation3(&before_word,&after_word)!=Some(valuation){
            return Err("centered support separation mismatch".into());
        }
        // Validate signed arithmetic per limb against actual old/new owners,
        // not just a self-roundtrip of the new delta codec.
        if !before_integer.limbs.iter().zip(&after_integer.limbs).zip(&centered.limbs)
            .all(|((&a,&b),&d)|i128::from(b)-i128::from(a)==i128::from(d)){
            return Err("centered support signed arithmetic mismatch".into());
        }
        let ledger=chart.positional_weight_ledger().ok_or("invalid packed positional ledger")?;
        if ledger.checked_net_value().as_ref()!=Some(&centered)
            ||ledger.reopen().as_ref()!=Some(&word){
            return Err("positional signed weight ledger mismatch".into());
        }
        let mass=chart.mass().ok_or("invalid packed signed mass")?;
        if mass.positive!=new.difference(&old).count()
            ||mass.negative!=old.difference(&new).count()
            ||mass.zero!=old.intersection(&new).count(){
            return Err("signed support mass differs from original owner inventory".into());
        }
        let rebuilt=before_integer.checked_add_value(&centered).and_then(|x|x.normalized_value());
        if rebuilt!=after_integer.normalized_value(){
            return Err("whole centered support arithmetic mismatch".into());
        }
        centered_bytes=centered_bytes.checked_add(centered.limbs.len().checked_mul(8).ok_or("centered bytes overflow")?).ok_or("centered bytes overflow")?;
        if chart.decode().as_ref()!=Some(&word)||unpack_rank5(word.len(),&dense).as_ref()!=Some(&word){
            return Err("ternary physical chart inverse mismatch".into());
        }
        for (o,t) in owners.iter().zip(&word){
            if t.apply_membership(old.contains(o))!=Some(new.contains(o))
                ||t.inv().apply_membership(new.contains(o))!=Some(old.contains(o)){
                return Err("signed membership transport inverse mismatch".into());
            }
        }
        ternary_cells=ternary_cells.checked_add(word.len()).ok_or("ternary cell overflow")?;
        support_sign_bytes=support_sign_bytes.checked_add(chart.support.len()).and_then(|n|n.checked_add(chart.negative.len())).ok_or("ternary bytes overflow")?;
        dense_bytes=dense_bytes.checked_add(dense.len()).ok_or("ternary bytes overflow")?;
        changed_supports.push(json!({"axis":c.0,"key":c.1,"multiplicity":c.2,"before":old,"after":new,
            "ternary_delta":{"coordinate_order":owners,"support_bits":chart.support,"negative_bits":chart.negative,
                "rank5_bytes":dense,"coordinate_count":chart.len,
                "centered_decimal_limbs":centered.decimal_limbs(),
                "signed_mass":{"positive":mass.positive,"negative":mass.negative,"zero":mass.zero},
                "positional_positive_decimal_limbs":ledger.positive.decimal_limbs(),
                "positional_negative_decimal_limbs":ledger.negative.decimal_limbs(),
                "first_changed_owner_ordinal_in_order":first_change,
                "finite_difference_valuation3":first_change}}));
    }
    let unchanged_input_pairs=pairs.iter().filter(|(a,b)|before["windows"][*a]["original_input_sha256"]==after["windows"][*b]["original_input_sha256"]).count();
    Ok(json!({"schema":"slr.native-report-routing-delta-audit.v1","declared_window_pairs":pairs,
        "removed_before_windows":(0..old_n).filter(|i|!map.contains_key(i)).collect::<Vec<_>>(),
        "added_after_windows":(0..new_n).filter(|i|!targets.contains(i)).collect::<Vec<_>>(),
        "changed_owner_rows":delta.keys().collect::<Vec<_>>(),"affected_key_count":keys.len(),
        "changed_weighted_supports":changed_supports,"changed_key_consumers":keys,
        "ternary_delta_chart":{"schema":"slr.ordered-membership-trit-delta.v1",
            "minus":"removed","zero":"unchanged","plus":"added","outside_coordinate_universe":"unobserved",
            "cells":ternary_cells,"support_sign_payload_bytes":support_sign_bytes,"rank5_payload_bytes":dense_bytes,
            "centered_bigint_payload_bytes":centered_bytes,
            "centered_signed_difference_checked":true,"whole_centered_addition_checked":true,"signed_mass_checked":true,"positional_weight_ledger_checked":true,"finite_separating_valuation_checked":true,
            "both_chart_inverses_checked":true,"forward_reverse_membership_checked":true,
            "physical_pg_budget_paid":false},
        "exact_input_digest_equal_declared_pairs":unchanged_input_pairs,
        "owner_chart":"0=unmatched_before_ordinal;1=after_ordinal_or_declared_transport_target",
        "full_rebuild_parity":true,"signed_delta_reverse_parity":true,
        "exact_changed_support_on_declared_chart":true,"unique_original_occurrence_transport_paid":false,
        "full_source_dependency_closure_paid":false,"incremental_publication_authorized":false,
        "protected_omission_authorized":false,"world_truth_paid":false}))
}

/// Exercise the actual PG binary parameter/readback charts on a bounded
/// prefix of the real ordered delta fibres. The nullable Boolean array is
/// interpreted ONLY in the declared coordinate universe. No NULL=unknown
/// collapse and no physical persistence or table-size claim.
fn verify_pg_delta_charts(tx:&mut Transaction<'_>,receipt:&Value)->Result<Value,String>{
    const CAP:usize=65536;
    let total=number(&receipt["ternary_delta_chart"],"cells")?;
    let mut word=Vec::new();
    for row in array(receipt,"changed_weighted_supports")?{
        if word.len()==CAP{break;}
        let chart=&row["ternary_delta"];
        let len=number(chart,"coordinate_count")?;
        let dense:Vec<u8>=serde_json::from_value(chart["rank5_bytes"].clone()).map_err(|e|e.to_string())?;
        let decoded=unpack_rank5(len,&dense).ok_or("invalid PG chart input")?;
        let decimal:Vec<String>=serde_json::from_value(chart["centered_decimal_limbs"].clone()).map_err(|e|e.to_string())?;
        let numeric=CenteredBigintFibre::from_decimal_limbs(len,&decimal).ok_or("invalid centered PG chart input")?;
        if numeric.decode().as_ref()!=Some(&decoded){return Err("PG chart cross-inverse mismatch".into());}
        word.extend(decoded.into_iter().take(CAP-word.len()));
    }
    if word.len()!=total.min(CAP){return Err("incomplete PG delta sample".into());}
    let scalar=word.iter().map(|t|i16::from(t.value())).collect::<Vec<_>>();
    let bools=word.iter().map(|t|t.to_nullable_bool()).collect::<Vec<_>>();
    let fibre=TritFibre::encode(&word);let rank=pack_rank5(&word);
    let r=tx.query_one("SELECT $1::smallint[], $2::boolean[], $3::bytea, $4::bytea, $5::bytea,
        pg_column_size($1::smallint[]),pg_column_size($2::boolean[]),
        pg_column_size($3::bytea),pg_column_size($4::bytea),pg_column_size($5::bytea),
        ARRAY(SELECT CASE WHEN b IS TRUE THEN 1::smallint WHEN b IS FALSE THEN -1::smallint ELSE 0::smallint END
          FROM unnest($2::boolean[]) WITH ORDINALITY AS t(b,i) ORDER BY i),
        cardinality($2::boolean[]),
        (SELECT count(*) FROM unnest($2::boolean[]) AS t(b) WHERE b IS NULL)",
        &[&scalar,&bools,&fibre.support,&fibre.negative,&rank]).map_err(pg)?;
    let s:Vec<i16>=r.get(0);let b:Vec<Option<bool>>=r.get(1);
    let recovered=TritFibre{len:word.len(),support:r.get(2),negative:r.get(3)};
    let dense:Vec<u8>=r.get(4);let sql_inverse:Vec<i16>=r.get(10);
    if s!=scalar||b!=bools||sql_inverse!=scalar||recovered.decode().as_ref()!=Some(&word)
        ||unpack_rank5(word.len(),&dense).as_ref()!=Some(&word)
        ||usize::try_from(r.get::<_,i32>(11)).ok()!=Some(word.len())
        ||usize::try_from(r.get::<_,i64>(12)).ok()!=Some(word.iter().filter(|t|**t==Trit::Zero).count()){
        return Err("PostgreSQL ternary chart inverse mismatch".into());
    }
    // Same original sampled coordinate word; numeric display and valuation
    // are independent charts. PostgreSQL NUMERIC is evaluated from each
    // centered signed BIGINT limb, not from floating point or JSON numbers.
    let centered=CenteredBigintFibre::encode(&word);
    let nr=tx.query_one("SELECT $1::bigint[], pg_column_size($1::bigint[]),
        ARRAY(SELECT v::numeric::text FROM unnest($1::bigint[]) WITH ORDINALITY AS t(v,i) ORDER BY i),
        pg_column_size(ARRAY(SELECT v::numeric FROM unnest($1::bigint[]) WITH ORDINALITY AS t(v,i) ORDER BY i))",
        &[&centered.limbs]).map_err(pg)?;
    let returned=CenteredBigintFibre{len:word.len(),limbs:nr.get(0)};
    let decimal:Vec<String>=nr.get(2);
    if returned!=centered||returned.decode().as_ref()!=Some(&word)
        ||CenteredBigintFibre::from_decimal_limbs(word.len(),&decimal).as_ref()!=Some(&centered){
        return Err("PostgreSQL centered bigint/decimal chart inverse mismatch".into());
    }
    // Bound whole-decimal base conversion separately from the array sample.
    // NUMERIC has finite implementation limits: do not claim unbounded SQL.
    const WHOLE_CAP:usize=1024;
    let whole_word=&word[..word.len().min(WHOLE_CAP)];
    let whole=CenteredBigintFibre::encode(whole_word);
    let whole_decimal=whole.decimal_integer(1024).ok_or("whole decimal conversion failed")?;
    let whole_pg=tx.query_one("SELECT ($1::text)::numeric::text, pg_column_size(($1::text)::numeric)", &[&whole_decimal]).map_err(pg)?;
    let whole_text:String=whole_pg.get(0);
    if whole_text!=whole_decimal
        ||CenteredBigintFibre::from_decimal_integer(&whole_text,1024)!=whole.normalized_value(){
        return Err("whole PostgreSQL numeric inverse mismatch".into());
    }
    for depth in [0,word.len()/2,word.len()]{
        let restricted=returned.restrict(depth).ok_or("invalid cylinder restriction")?;
        if restricted.decode().as_deref()!=Some(&word[..depth])
            ||finite_valuation3(&word[..depth],&word[..depth])!=Some(FiniteValuation::AtLeast(depth)){
            return Err("finite cylinder restriction mismatch".into());
        }
    }
    Ok(json!({"schema":"slr.pg-ternary-delta-chart-readback.v1",
        "coordinate_count":word.len(),"total_delta_coordinates":total,"prefix_cap":CAP,
        "all_delta_coordinates_checked":word.len()==total,"nonvacuous":!word.is_empty(),
        "zero_count":word.iter().filter(|t|**t==Trit::Zero).count(),
        "pg_column_size_smallint_array":r.get::<_,i32>(5),
        "pg_column_size_nullable_boolean_array":r.get::<_,i32>(6),
        "pg_column_size_support_bytea":r.get::<_,i32>(7),
        "pg_column_size_negative_bytea":r.get::<_,i32>(8),
        "pg_column_size_rank5_bytea":r.get::<_,i32>(9),
        "centered_integer_chart":{"trits_per_bigint":BIGINT_TRITS,"limb_count":centered.limbs.len(),
            "pg_column_size_bigint_array":nr.get::<_,i32>(1),"pg_column_size_numeric_array":nr.get::<_,i32>(3),
            "decimal_integer_limbs_roundtrip_checked":true,
            "whole_numeric_sample_coordinates":whole_word.len(),"whole_numeric_sample_cap":WHOLE_CAP,
            "whole_numeric_datum_bytes":whole_pg.get::<_,i32>(1),"whole_numeric_roundtrip_checked":true,"finite_low_order_cylinder_checked":true,
            "single_unbounded_integer_storage_claimed":false,"analytic_padic_claimed":false},
        "native_parameter_and_sql_case_inverse_checked":true,
        "measurement_scope":"PG datum size of sampled transient arrays/bytea, excludes owner coordinate/order, rows, index, TOAST and persistent allocation",
        "persistent_physical_budget_paid":false,"writes_database":false}))
}

fn load_sealed_weighted_route(tx:&mut Transaction<'_>,pin:&str)->Result<Value,String>{
    let (h,sealed)=read_header(tx,pin)?;
    if !sealed||h["projection_version"]!=2{return Err("delta requires sealed weighted projection".into());}
    let body=reopen_all(tx,pin)?;
    if digest(&body)?!=pin{return Err("routing delta digest mismatch".into());}
    Ok(body)
}

/// Read both sealed, digest-pinned projections within one read-only snapshot.
/// This is an audit endpoint, not a writer or a semantic identity resolver.
pub fn inspect_native_report_routing_delta(config:&DatabaseConfig,before:&str,after:&str,pairs:&[(usize,usize)])->Result<Value,String>{
    if pairs.len()>100000{return Err("transport chart exceeds audit budget".into());}
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.transaction().map_err(pg)?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'").map_err(pg)?;
    let a=load_sealed_weighted_route(&mut tx,before)?;let b=load_sealed_weighted_route(&mut tx,after)?;
    let mut receipt=audit_weighted_route_delta(&a,&b,pairs)?;
    receipt["pg_ternary_chart_readback"]=verify_pg_delta_charts(&mut tx,&receipt)?;
    receipt["before_routing_sha256"]=json!(before);receipt["after_routing_sha256"]=json!(after);
    receipt["before_source_revision_ref"]=a["header"]["source_revision_ref"].clone();
    receipt["after_source_revision_ref"]=b["header"]["source_revision_ref"].clone();
    tx.commit().map_err(pg)?;
    Ok(receipt)
}

// Coordinate transport is independent of parser values. A supplied splice
// is verified against the two original canonical byte owners; it is NOT
// claimed to be the unique historical edit script.
#[derive(Debug,Clone,Copy)]
pub(crate) struct CheckedSplice{start:usize,old_end:usize,new_end:usize}
impl CheckedSplice{
    fn verify(old:&str,old_bounds:&[usize],new:&str,new_bounds:&[usize],
        start:usize,old_end:usize,new_end:usize)->Result<Self,String>{
        if start>old_end||start>new_end{return Err("invalid edit interval".into());}
        let old_a=*old_bounds.get(start).ok_or("old edit start outside source")?;
        let old_b=*old_bounds.get(old_end).ok_or("old edit end outside source")?;
        let new_a=*new_bounds.get(start).ok_or("new edit start outside source")?;
        let new_b=*new_bounds.get(new_end).ok_or("new edit end outside source")?;
        if old.get(..old_a)!=new.get(..new_a)||old.get(old_b..)!=new.get(new_b..){
            return Err("declared splice fails exact canonical prefix/suffix inverse".into());
        }
        Ok(Self{start,old_end,new_end})
    }
    pub(crate) fn transport(&self,span:(i64,i64))->Option<(i64,i64)>{
        let a=usize::try_from(span.0).ok()?;let b=usize::try_from(span.1).ok()?;
        if a>=b{return None;}
        if b<=self.start{return Some(span);}
        if a<self.old_end{return None;}
        let shift=|x:usize|i64::try_from(x.checked_sub(self.old_end)?.checked_add(self.new_end)?).ok();
        Some((shift(a)?,shift(b)?))
    }
}

/// Reuse the sealed-edit chart for original numeric demand anchors.
/// A changed anchor stays unresolved; matching coordinates are nominations,
/// not transported evidence or a semantic identity theorem.
pub(crate) fn checked_source_splice(old:&str,new:&str,edit:[usize;3])->Result<(CheckedSplice,usize),String>{
    let bounds=|s:&str|s.char_indices().map(|(i,_)|i).chain(std::iter::once(s.len())).collect::<Vec<_>>();
    let ob=bounds(old);let nb=bounds(new);
    Ok((CheckedSplice::verify(old,&ob,new,&nb,edit[0],edit[1],edit[2])?,ob.len()-1))
}

/// Non-overlapping job coordinates admit at most one exact target span.
/// If the partition changes (split/merge), preserve unmatched residuals.
/// For a same-revision comparison require original region ref as well.
fn transported_region_pairs(old:&[(i64,i64)],old_refs:&[String],new:&[(i64,i64)],new_refs:&[String],
    splice:CheckedSplice,same_revision:bool)->Result<Vec<(usize,usize)>,String>{
    if old.len()!=old_refs.len()||new.len()!=new_refs.len(){return Err("foreign region inventory".into());}
    let index=|spans:&[(i64,i64)]|->Result<BTreeMap<(i64,i64),usize>,String>{
        let mut map=BTreeMap::new();let mut end=0;
        for (i,&(a,b)) in spans.iter().enumerate(){
            if a<end||a>=b||map.insert((a,b),i).is_some(){return Err("ambiguous original region coordinates".into());}
            end=b;
        }Ok(map)
    };
    index(old)?;let target=index(new)?;
    let mut used=BTreeSet::new();let mut pairs=Vec::new();
    for (i,&span) in old.iter().enumerate(){
        let Some(j)=splice.transport(span).and_then(|s|target.get(&s).copied())else{continue;};
        if same_revision&&old_refs[i]!=new_refs[j]{continue;}
        if !used.insert(j){return Err("noninjective region transport".into());}
        pairs.push((i,j));
    }
    Ok(pairs)
}

/// Verify that the sealed region support exactly partitions the current
/// original parser-job occurrence inventory. This is a metadata binding,
/// not a recheck of every original window payload digest.
fn bound_region_windows(body:&Value,refs:&[String])->Result<Vec<usize>,String>{
    let codec=decode_body(body)?;
    let n=number(&body["header"],"window_count")?;
    if refs.len()!=number(&body["header"],"total_parser_job_regions")?{return Err("foreign original job count".into());}
    let mut expected=BTreeMap::new();let mut owners=Vec::new();
    for (i,w) in array(body,"windows")?.iter().enumerate(){
        let first=number(w,"first_region")?;let count=number(w,"selected_regions")?;
        let stop=first.checked_add(count).ok_or("region range overflow")?;
        if first!=owners.len(){return Err("noncontiguous original region chart".into());}
        for r in refs.get(first..stop).ok_or("foreign original region range")?{
            if expected.insert(r.clone(),vec![i]).is_some(){return Err("ambiguous original region ref".into());}
            owners.push(i);
        }
    }
    let decoded=codec.decode(n).ok_or("invalid region posting inverse")?;
    if owners.len()!=refs.len()||decoded.get("region_postings")!=Some(&expected){
        return Err("sealed region posting differs from original job coordinates".into());
    }
    Ok(owners)
}

fn whole_window_pairs(old_owners:&[usize],new_owners:&[usize],pairs:&[(usize,usize)])->Result<Vec<(usize,usize)>,String>{
    let old_windows=old_owners.iter().enumerate().fold(BTreeMap::<usize,Vec<usize>>::new(),|mut m,(i,w)|{m.entry(*w).or_default().push(i);m});
    let new_windows=new_owners.iter().enumerate().fold(BTreeMap::<usize,Vec<usize>>::new(),|mut m,(i,w)|{m.entry(*w).or_default().push(i);m});
    let map=pairs.iter().copied().collect::<BTreeMap<_,_>>();
    if map.len()!=pairs.len()||pairs.iter().any(|(a,b)|*a>=old_owners.len()||*b>=new_owners.len())
        ||pairs.iter().map(|p|p.1).collect::<BTreeSet<_>>().len()!=pairs.len(){return Err("invalid region chart".into());}
    let mut out=Vec::new();
    for (w,regions) in old_windows{
        let Some(targets)=regions.iter().map(|r|map.get(r).copied()).collect::<Option<Vec<_>>>()else{continue;};
        let Some(first)=targets.first()else{continue;};
        let target=new_owners[*first];
        if new_windows.get(&target)==Some(&targets){out.push((w,target));}
    }
    Ok(out)
}

/// Original-source transport audit: no user-supplied window pairs. Bind
/// both sealed routing digests to exact canonical source/job owners, verify
/// a declared splice, derive unique region coordinates and whole-window
/// correspondence, then run the existing signed incidence oracle.
/// Repartitioned or changed evidence remains dirty even if counts agree.
pub fn inspect_native_report_source_edit(config:&DatabaseConfig,before:&str,after:&str,
    start:usize,old_end:usize,new_end:usize)->Result<Value,String>{
    inspect_native_report_source_edit_impl(config,before,after,start,old_end,new_end,None)
}

/// Bounded relative-product verification of the selected transported
/// original region pairs. Offsets are in original transport-pair order.
pub fn inspect_native_report_source_edit_payload(config:&DatabaseConfig,before:&str,after:&str,
    start:usize,old_end:usize,new_end:usize,offset:usize,limit:usize)->Result<Value,String>{
    if !(1..=64).contains(&limit){return Err("invalid relative payload page limit".into());}
    inspect_native_report_source_edit_impl(config,before,after,start,old_end,new_end,Some((offset,limit)))
}

fn inspect_native_report_source_edit_impl(config:&DatabaseConfig,before:&str,after:&str,
    start:usize,old_end:usize,new_end:usize,payload_page:Option<(usize,usize)>)->Result<Value,String>{
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.transaction().map_err(pg)?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'").map_err(pg)?;
    let a=load_sealed_weighted_route(&mut tx,before)?;let b=load_sealed_weighted_route(&mut tx,after)?;
    let ah=&a["header"];let bh=&b["header"];
    let load=|tx:&mut Transaction<'_>,h:&Value|->Result<PreparedOriginalParserSnapshot,String>{
        let s=PreparedOriginalParserSnapshot::load(tx,field(h,"source_revision_ref")?,field(h,"parser_run_ref")?,
            "slr-strict-numeric-pnf-v1").map_err(|e|e.to_string())?;
        if s.manifest.canonical_content_sha256!=field(h,"source_sha256")?||s.inventory.len()!=number(h,"total_parser_job_regions")?{
            return Err("foreign source/job universe".into());
        }Ok(s)
    };
    let old=load(&mut tx,ah)?;let new=load(&mut tx,bh)?;
    if old.source_origin_ref()!=new.source_origin_ref(){return Err("different original source origins; independent lineage required".into());}
    let same_revision=ah["source_revision_ref"]==bh["source_revision_ref"];
    let splice=CheckedSplice::verify(&old.text,&old.bounds,&new.text,&new.bounds,start,old_end,new_end)?;
    let old_refs=old.region_occurrence_refs();let new_refs=new.region_occurrence_refs();
    let old_owners=bound_region_windows(&a,&old_refs)?;let new_owners=bound_region_windows(&b,&new_refs)?;
    let regions=transported_region_pairs(&old.inventory,&old_refs,&new.inventory,&new_refs,splice,same_revision)?;
    let windows=whole_window_pairs(&old_owners,&new_owners,&regions)?;
    let mut receipt=audit_weighted_route_delta(&a,&b,&windows)?;
    receipt["pg_ternary_chart_readback"]=verify_pg_delta_charts(&mut tx,&receipt)?;
    let old_matched=windows.iter().map(|p|p.0).collect::<BTreeSet<_>>();
    let new_matched=windows.iter().map(|p|p.1).collect::<BTreeSet<_>>();
    let producer_same=old.parser_producer_matches(&new);
    let before_rows=weighted_window_rows(&a,&(0..array(&a,"windows")?.len()).map(|i|(1,i)).collect::<Vec<_>>())?;
    let after_rows=weighted_window_rows(&b,&(0..array(&b,"windows")?.len()).map(|i|(1,i)).collect::<Vec<_>>())?;
    let mut dirty_old=(0..array(&a,"windows")?.len()).filter(|i|!old_matched.contains(i)).collect::<BTreeSet<_>>();
    let mut dirty_new=(0..array(&b,"windows")?.len()).filter(|i|!new_matched.contains(i)).collect::<BTreeSet<_>>();
    for &(i,j) in &windows{
        if !producer_same||a["windows"][i]["original_input_sha256"]!=b["windows"][j]["original_input_sha256"]
            ||a["windows"][i]["predicates"]!=b["windows"][j]["predicates"]
            ||before_rows.get(&(1,i))!=after_rows.get(&(1,j)){
            dirty_old.insert(i);dirty_new.insert(j);
        }
    }
    // Value changes inside an otherwise identical routing support must not
    // disappear. Reopen all exact reference/key consumers of dirty windows;
    // this is a conservative routing closure, not the formal proof cone.
    let mut affected=BTreeSet::new();
    let mut refs=BTreeSet::new();
    for (body,dirty) in [(&a,&dirty_old),(&b,&dirty_new)]{
        let n=number(&body["header"],"window_count")?;
        let codec=decode_body(body)?;
        for (axis,postings) in codec.decode(n).ok_or("invalid dirty route inverse")?{
            for (key,support) in postings{
                if support.iter().any(|i|dirty.contains(i)){
                    if axis=="exact_reference_postings"{refs.insert(key.clone());}
                    affected.insert((axis.clone(),key));
                }
            }
        }
    }
    let old_region_set=regions.iter().map(|p|p.0).collect::<BTreeSet<_>>();
    let new_region_set=regions.iter().map(|p|p.1).collect::<BTreeSet<_>>();
    receipt["schema"]=json!("slr.native-report-source-edit-audit.v1");
    receipt["before_routing_sha256"]=json!(before);receipt["after_routing_sha256"]=json!(after);
    receipt["before_source_revision_ref"]=ah["source_revision_ref"].clone();receipt["after_source_revision_ref"]=bh["source_revision_ref"].clone();
    receipt["source_origin_ref"]=json!(old.source_origin_ref());
    receipt["declared_splice"]=json!({"start_codepoint":start,"old_end_codepoint":old_end,"new_end_codepoint":new_end});
    receipt["canonical_prefix_suffix_verified"]=json!(true);
    receipt["same_original_parser_producer"]=json!(producer_same);
    receipt["original_region_coordinate_pairs"]=json!(regions.iter().map(|&(i,j)|json!({
        "before_region_ref":old_refs[i],"after_region_ref":new_refs[j],"before_span":old.inventory[i],"after_span":new.inventory[j],
        "before_window":old_owners[i],"after_window":new_owners[j]})).collect::<Vec<_>>());
    receipt["unmatched_before_region_refs"]=json!(old_refs.iter().enumerate().filter(|(i,_)|!old_region_set.contains(i)).map(|(_,r)|r).collect::<Vec<_>>());
    receipt["unmatched_after_region_refs"]=json!(new_refs.iter().enumerate().filter(|(i,_)|!new_region_set.contains(i)).map(|(_,r)|r).collect::<Vec<_>>());
    receipt["dirty_before_windows"]=json!(dirty_old);receipt["dirty_after_windows"]=json!(dirty_new);
    receipt["conservative_dirty_key_consumers"]=json!(affected);receipt["affected_exact_reference_candidates"]=json!(refs);
    receipt["unique_region_coordinate_transport_under_declared_splice"]=json!(true);
    receipt["unique_historical_edit_script_paid"]=json!(false);
    receipt["original_payload_reuse_authorized"]=json!(false);
    receipt["all_original_window_digests_reverified"]=json!(false);
    receipt["formal_dependency_closure_paid"]=json!(false);
    // Full dirty geometry includes unmatched regions and zero-width insertion
    // boundaries. Do not derive the wake frontier from matched pages only.
    use crate::numeric_pnf_identity_audit::{edit_numeric_binding,edit_dependency_frontier};
    let (ob,ob_receipt)=edit_numeric_binding(&mut tx,&old.manifest.document_ref,&old.manifest.canonical_content_sha256,
        old.text.as_bytes(),field(ah,"source_revision_ref")?,field(ah,"parser_run_ref")?).map_err(|e|e.to_string())?;
    let (nb,nb_receipt)=edit_numeric_binding(&mut tx,&new.manifest.document_ref,&new.manifest.canonical_content_sha256,
        new.text.as_bytes(),field(bh,"source_revision_ref")?,field(bh,"parser_run_ref")?).map_err(|e|e.to_string())?;
    let dirty_spans=|inventory:&[(i64,i64)],owners:&[usize],dirty:&BTreeSet<usize>,end:usize|->Result<Vec<(i64,i64)>,String>{
        let mut spans=inventory.iter().zip(owners).filter_map(|(&span,w)|dirty.contains(w).then_some(span)).collect::<BTreeSet<_>>();
        spans.insert((i64::try_from(start).map_err(|_|"edit coordinate overflow")?,i64::try_from(end).map_err(|_|"edit coordinate overflow")?));
        Ok(spans.into_iter().collect())
    };
    let old_spans=dirty_spans(&old.inventory,&old_owners,&dirty_old,old_end)?;
    let new_spans=dirty_spans(&new.inventory,&new_owners,&dirty_new,new_end)?;
    let before_frontier=ob.as_ref().map(|b|edit_dependency_frontier(&mut tx,b,&old_spans)).transpose().map_err(|e|e.to_string())?;
    let after_frontier=nb.as_ref().map(|b|edit_dependency_frontier(&mut tx,b,&new_spans)).transpose().map_err(|e|e.to_string())?;
    receipt["original_dependency_frontier"]=json!({"before_binding":ob_receipt,"after_binding":nb_receipt,
        "before":before_frontier,"after":after_frontier,"before_dirty_spans":old_spans,"after_dirty_spans":new_spans,
        "consumer_reuse_authorized":false,"publication_authorized":false});
    // The sealed edit comparator can reopen direct registered incidence in
    // the SAME snapshot as the original source/PNF geometry. Do not repeat
    // this inventory on every relative-payload audit page. A declared splice
    // proves neither historical supersession nor review authorisation.
    if payload_page.is_none(){
        let consumer=field(ah,"consumer_ref")?;
        if field(bh,"consumer_ref")?!=consumer{return Err("foreign edit consumer".into());}
        let before_revision=field(ah,"source_revision_ref")?;
        let after_revision=field(bh,"source_revision_ref")?;
        let present=tx.query_one("SELECT to_regclass('formal_bridge.demand') IS NOT NULL,
            to_regclass('legal_controversy.proof_obligation') IS NOT NULL",&[]).map_err(pg)?;
        let formal:bool=present.get(0);let obligations:bool=present.get(1);
        let direct=if same_revision{
            json!({"status":"same_source_revision","demands":[]})
        }else if !formal{
            json!({"status":"held_formal_owner_absent","demands":null})
        }else{
            if !obligations{return Err("partial formal owner schema".into());}
            let demands=sensiblaw_formal_proof_bridge::load_open_source_demands_tx(
                &mut tx,consumer,&[before_revision.to_owned(),after_revision.to_owned()])
                .map_err(|e|e.to_string())?;
            json!({"status":"observed_direct_open_source_incidence","demands":
                demands.into_iter().map(|d|json!({
                    "before_member":d.source_revision_refs.iter().any(|r|r==before_revision),
                    "after_member":d.source_revision_refs.iter().any(|r|r==after_revision),
                    "demand_ref":d.demand_ref,"obligation_ref":d.obligation_ref,
                    "consumer_ref":d.consumer_ref,"pnf_revision_ref":d.pnf_revision_ref,
                    "residual_ref":d.residual_ref,"proposition_ref":d.proposition_ref,
                    "statement_digest":d.statement_digest,"source_revision_refs":d.source_revision_refs,
                    "dependent_refs":d.dependent_refs})).collect::<Vec<_>>()})
        };
        receipt["registered_source_edit_incidence"]=json!({
            "consumer_ref":consumer,"before_source_revision_ref":before_revision,
            "after_source_revision_ref":after_revision,"direct":direct,
            "same_read_snapshot":true,"candidate_only":true,
            "historical_supersession_authorized":false,"absence_discovery_coverage_paid":false,
            "transitive_dependency_closure_paid":false,"automatic_dispatch_paid":false,
            "licence_withdrawal_paid":false});
    }
    if let Some((offset,limit))=payload_page{
        receipt["relative_parser_payload_page"]=verify_transported_payload_page(&mut tx,&old,&new,&regions,offset,limit,
            ob.as_ref(),nb.as_ref())?;
    }
    tx.commit().map_err(pg)?;
    Ok(receipt)
}

/// Relative value inverse uses the already validated effective original
/// parser observations, including exact annotation strings, ordered head
/// references, original TAG absence and canonical morphology JSON.
fn relative_payload(mut fibre:OriginalNumericSentenceFibre)->Result<OriginalNumericSentenceFibre,String>{
    let start=fibre.start_char;
    let relative=|x:i64|x.checked_sub(start).filter(|n|*n>=0).ok_or("foreign relative span");
    fibre.end_char=relative(fibre.end_char)?;
    fibre.start_char=0;
    fibre.compilation_key.clear();fibre.region_ref.clear();
    for t in &mut fibre.tokens{
        t.compilation_key.clear();
        t.start_char=relative(t.start_char)?;t.end_char=relative(t.end_char)?;
    }
    for e in &mut fibre.entities{
        e.start_char=relative(e.start_char)?;e.end_char=relative(e.end_char)?;
    }
    Ok(fibre)
}

fn contiguous_pair_runs(pairs:&[(usize,usize)])->Vec<(usize,usize,usize)>{
    let mut runs=Vec::<(usize,usize,usize)>::new();
    for &(a,b) in pairs{
        if let Some((old,new,len))=runs.last_mut(){
            if old.checked_add(*len)==Some(a)&&new.checked_add(*len)==Some(b){
                *len+=1;continue;
            }
        }
        runs.push((a,b,1));
    }
    runs
}

fn verify_transported_payload_page(tx:&mut Transaction<'_>,old:&PreparedOriginalParserSnapshot,new:&PreparedOriginalParserSnapshot,
    pairs:&[(usize,usize)],offset:usize,limit:usize,
    old_binding:Option<&crate::numeric_pnf_identity_audit::EditNumericBinding>,
    new_binding:Option<&crate::numeric_pnf_identity_audit::EditNumericBinding>)->Result<Value,String>{
    use crate::numeric_pnf_identity_audit::edit_numeric_region;
    let page=pairs.iter().skip(offset).take(limit).copied().collect::<Vec<_>>();
    let runs=contiguous_pair_runs(&page);
    let mut out=Vec::new();
    let producer_same=old.parser_producer_matches(new);
    for &(a,b,n) in &runs{
        let left=old.restrict(tx,None,Some((a,n))).map_err(|e|e.to_string())?;
        let right=new.restrict(tx,None,Some((b,n))).map_err(|e|e.to_string())?;
        if left.parser_regions.len()!=n||right.parser_regions.len()!=n{return Err("foreign relative payload page".into());}
        for (k,(l,r)) in left.parser_regions.into_iter().zip(right.parser_regions).enumerate(){
            let old_ref=l.region_ref.clone();let new_ref=r.region_ref.clone();
            let old_key=l.compilation_key.clone();let new_key=r.compilation_key.clone();
            if (l.start_char,l.end_char)!=old.inventory[a+k]||(r.start_char,r.end_char)!=new.inventory[b+k]{
                return Err("relative payload region coordinate mismatch".into());
            }
            let old_numeric=old_binding.map(|b|edit_numeric_region(tx,b,&l)).transpose().map_err(|e|e.to_string())?;
            let new_numeric=new_binding.map(|b|edit_numeric_region(tx,b,&r)).transpose().map_err(|e|e.to_string())?;
            let l=relative_payload(l)?;let r=relative_payload(r)?;
            // Coordinate comparison does not inspect lemma, label, POS or
            // other semantic value. Heads are compared as support values.
            let token_chart=l.tokens.iter().map(|t|(t.original_token_ordinal,t.start_char,t.end_char))
                .eq(r.tokens.iter().map(|t|(t.original_token_ordinal,t.start_char,t.end_char)));
            let entity_chart=l.entities.iter().map(|e|(e.original_entity_ordinal,e.start_char,e.end_char))
                .eq(r.entities.iter().map(|e|(e.original_entity_ordinal,e.start_char,e.end_char)));
            let equal=l==r;
            out.push(json!({"before_region_ref":old_ref,"after_region_ref":new_ref,
                "before_compilation_key":old_key,"after_compilation_key":new_key,
                "before_region_ordinal":a+k,"after_region_ordinal":b+k,
                "ordered_token_coordinate_chart_equal":token_chart,"ordered_entity_coordinate_chart_equal":entity_chart,
                "exact_relative_parser_payload_equal":equal,"same_parser_producer":producer_same,
                "relative_product_reuse_candidate":equal&&producer_same,
                "before_numeric_occurrences":old_numeric,"after_numeric_occurrences":new_numeric,
                "numeric_occurrence_pairing_candidate":token_chart&&producer_same,
                "cross_revision_numeric_identity_paid":false,
                "original_factor_or_proof_reuse_authorized":false,
                "before_token_count":l.tokens.len(),"after_token_count":r.tokens.len(),
                "before_entity_count":l.entities.len(),"after_entity_count":r.entities.len()}));
        }
    }
    let whole_factor_correspondence=match (old_binding,new_binding){
        (Some(a),Some(b))=>crate::numeric_pnf_identity_audit::edit_whole_factor_correspondence(tx,a,b,&out).map_err(|e|e.to_string())?,
        _=>json!({"status":"numeric_packet_binding_unresolved","consumer_reuse_authorized":false}),
    };
    let next=offset.saturating_add(out.len());
    Ok(json!({"schema":"slr.native-source-edit-relative-parser-page.v1","offset":offset,"limit":limit,
        "total_transported_region_pairs":pairs.len(),"next_offset":if next<pairs.len(){Some(next)}else{None},
        "paired_contiguous_read_groups":runs.len(),"original_region_payloads_reopened":out.len()*2,
        "exact_relative_payload_equal_count":out.iter().filter(|v|v["exact_relative_parser_payload_equal"]==true).count(),
        "items":out,"all_transported_payloads_checked":offset==0&&next==pairs.len(),
        "before_numeric_binding_available":old_binding.is_some(),"after_numeric_binding_available":new_binding.is_some(),
        "cross_revision_factor_correspondence_paid":false,
        "whole_factor_correspondence":whole_factor_correspondence,
        "typed_identity_paid":false,"semantic_omission_authorized":false,"world_truth_paid":false}))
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
    fn original_demand_anchor_chart_uses_codepoints_and_holds_changed_tokens(){
        let (chart,old_len)=checked_source_splice("α cat β","α dogs β",[2,5,6]).unwrap();
        assert_eq!(old_len,7);
        assert_eq!(chart.transport((0,1)),Some((0,1)));
        assert_eq!(chart.transport((2,5)),None);
        assert_eq!(chart.transport((6,7)),Some((7,8)));
        assert!(checked_source_splice("α cat β","α dogs γ",[2,5,6]).is_err());
        let (insert,_)=checked_source_splice("ab","aXXb",[1,1,3]).unwrap();
        assert_eq!(insert.transport((0,1)),Some((0,1)));
        assert_eq!(insert.transport((1,2)),Some((3,4)));
        assert_eq!(insert.transport((0,2)),None);
    }

    #[test]
    fn source_splice_and_partition_transport_retains_unmatched_coordinates(){
        use crate::numeric_pnf_source_bridge::byte_boundaries;
        let old="é abc xyz";let new="é LONG abc xyz";
        let s=CheckedSplice::verify(old,&byte_boundaries(old),new,&byte_boundaries(new),2,2,7).unwrap();
        assert_eq!(s.transport((0,1)),Some((0,1)));
        assert_eq!(s.transport((2,5)),Some((7,10)));
        assert_eq!(s.transport((1,4)),None);
        // Repeated whitespace admits another exact declared splice; do
        // not promote a valid declaration into unique historical edit.
        assert!(CheckedSplice::verify(old,&byte_boundaries(old),new,&byte_boundaries(new),1,1,6).is_ok());
        assert!(CheckedSplice::verify(old,&byte_boundaries(old),new,&byte_boundaries(new),1,1,5).is_err());
        let a=vec![(0,1),(2,5),(6,9)];let b=vec![(0,1),(2,6),(7,10),(11,14)];
        let ar=["a","b","c"].map(str::to_owned);let br=["a","x","b2","c2"].map(str::to_owned);
        let pairs=transported_region_pairs(&a,&ar,&b,&br,s,false).unwrap();
        assert_eq!(pairs,vec![(0,0),(1,2),(2,3)]);
        assert_eq!(transported_region_pairs(&a,&ar,&b,&br,s,true).unwrap(),vec![(0,0)]);
        assert_eq!(whole_window_pairs(&[0,0,1],&[0,0,1,2],&pairs).unwrap(),vec![(1,2)]);
        assert!(whole_window_pairs(&[0,0,1],&[0,0,1,2],&[(0,0),(1,0)]).is_err());
    }
    #[test]
    fn relative_payload_retains_annotation_value_separately_from_coordinates(){
        use crate::numeric_pnf_source_bridge::{OriginalNumericRawToken,OriginalNumericRawEntity};
        let make=|start:i64,key:&str,lemma:&str|OriginalNumericSentenceFibre{
            compilation_key:key.into(),region_ref:key.into(),start_char:start,end_char:start+2,
            tokens:vec![OriginalNumericRawToken{compilation_key:key.into(),original_token_ordinal:0,
                start_char:start,end_char:start+2,surface:"éa".into(),lemma:lemma.into(),pos:"NOUN".into(),
                morph_json:None,head_ordinal:Some(0),dependency_ref:"ROOT".into(),original_tag:None,
                original_tag_unavailable:true,semantic_admission_paid:false}],
            entities:vec![OriginalNumericRawEntity{original_entity_ordinal:0,start_char:start,end_char:start+2,
                surface:"éa".into(),label_ref:"PERSON".into(),candidate_only:true}],
            full_numeric_tag_capability_available:false,
        };
        let a=relative_payload(make(1,"old","éa")).unwrap();
        let b=relative_payload(make(7,"new","éa")).unwrap();
        let c=relative_payload(make(7,"new","different")).unwrap();
        assert_eq!(a,b);assert_ne!(a,c);
        assert_eq!(a.tokens[0].start_char,c.tokens[0].start_char);
        assert_eq!(a.tokens[0].end_char,c.tokens[0].end_char);
        assert_eq!(contiguous_pair_runs(&[(0,1),(1,2),(2,4),(5,5)]),vec![(0,1,2),(2,4,1),(5,5,1)]);
    }
    #[test]
    fn capsule_digest_retains_unlocated_protected_and_negative_pointers(){
        let packet=json!({"routing_sha256":"r","header":{"source_revision_ref":"s","consumer_ref":"c"},
            "windows":[{"first_region":0,"selected_regions":1,"original_input_sha256":"w"}],
            "postings":{"exact_reference_postings":{"negative":[0]}}});
        let review=json!({"items":[]});
        let mut formal=json!({"demands":[],"obligations":[{"obligation_ref":"open","proposition_fibre_ref":"p"}],
            "evidence_pointers":[{"evidence_ref":"negative","artifact_ref":"a","source_revision":"s","dependencies":["d"]}],
            "route_pointers":[],"payment_pointers":[],"protected_open_obligation_refs":["open"]});
        let refs=capsule_refs(&review,&formal).unwrap();
        let a=assemble_state_capsule(&packet,&review,&formal,&refs,"open").unwrap();
        assert_eq!(a,assemble_state_capsule(&packet,&review,&formal,&refs,"open").unwrap());
        assert!(a["capsule"]["unresolved_exact_references"].as_array().unwrap().contains(&json!("open")));
        assert_eq!(a["capsule"]["original_window_expansion_pointers"][0]["ordinal"],0);
        assert_eq!(a["promotion_authorized"],false);
        formal["evidence_pointers"][0]["artifact_ref"]=json!("changed");
        let b=assemble_state_capsule(&packet,&review,&formal,&capsule_refs(&review,&formal).unwrap(),"open").unwrap();
        assert_ne!(a["capsule_sha256"],b["capsule_sha256"]);
        assert_ne!(a["active_scoped_frontier_revision"],b["active_scoped_frontier_revision"]);
        assert!(assemble_state_capsule(&packet,&review,&formal,&refs,"missing").is_err());
        assert_ne!(capsule_digest("a",&json!("bc")).unwrap(),capsule_digest("ab",&json!("c")).unwrap());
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

/// Direct signed incidence for independently bound, historically retained
/// checked-product notifications, including notifications of closed demands.
/// No unscoped proof is guessed to apply to a reviewed query/policy.
pub(crate) fn checked_product_selection_incidence_tx(tx:&mut Transaction<'_>,
    consumer:&str,query:&str,policy:&str,before:Option<&str>,after:&str)->Result<Value,String>{
    let installed:bool=tx.query_one("SELECT to_regclass('execution.slr_recursive_formal_wake') IS NOT NULL",&[])
        .map_err(pg)?.get(0);
    if !installed{return Ok(json!({"status":"held_checked_wake_owner_absent","applications":[]}));}
    let rows=tx.query("SELECT DISTINCT ON (wake_ref) wake_ref,observation
        FROM execution.slr_recursive_formal_wake WHERE consumer_ref=$1
          AND observation ? 'checked_product_application'
          AND observation->'checked_product_numeric_scope'->>'query_ref'=$2
          AND observation->'checked_product_numeric_scope'->>'policy_ref'=$3
          AND (observation->'checked_product_numeric_scope'->>'source_revision_ref'=$4
            OR observation->'checked_product_numeric_scope'->>'source_revision_ref'=$5)
        ORDER BY wake_ref,attempt_id DESC LIMIT 4097",
        &[&consumer,&query,&policy,&before,&after]).map_err(pg)?;
    if rows.len()>4096{return Err("checked application incidence exceeds bound".into());}
    let mut applications=Vec::new();
    for row in rows{
        let wake_ref:String=row.get(0);let v:Value=row.get(1);
        let source=field(&v["checked_product_numeric_scope"],"source_revision_ref")?;
        let old=before==Some(source);let new=after==source;
        if !old&&!new{return Err("foreign checked application incidence".into());}
        applications.push(json!({"wake_ref":wake_ref,"application":v["checked_product_application"],
            "source_revision_ref":source,"before_member":old,"after_member":new,
            "dependent_refs":v["dependent_refs"],"reopen_refs":v["reopen_refs"],
            "withdrawal_nominated":old&&!new,"successor_reentry_nominated":new,
            "historical_product_retained":true,"consumer_re_evaluation_required":true}));
    }
    Ok(json!({"status":"direct_checked_application_incidence","applications":applications,
        "transitive_affected_closure_paid":false,"consumer_convergence_paid":false}))
}

#[cfg(test)]
mod withdrawn_licence_coordinate_tests {
    use super::*;
    #[test]
    fn withdrawn_coordinate_requires_original_digest_and_consumer(){
        let b=json!({"schema":"slr.guarded-native-query-licence.v1","consumer_ref":"c","evidence_ref":"e",
          "numeric_binding":{"schema":"slr-native-query-sufficiency-binding-v1","consumer_ref":"c",
            "evidence_ref":"e","policy_ref":"","numeric_run_ref":"run","document_ref":"doc",
            "source_revision_ref":"rev","source_sha256":"a".repeat(64),"demand_id":7,"query_ref":"q","horizon":6}});
        let licence=format!("sha256:{}",crate::numeric_pnf_identity_audit::recorded_factor_cache_digest(&b).unwrap());
        let c=withdrawn_licence_coordinate(&licence,"c",&b).unwrap();
        assert_eq!(c["demand_id"],7);assert_eq!(c["minimum_horizon"],6);
        assert!(withdrawn_licence_coordinate(&licence,"foreign",&b).is_err());
        let mut changed=b;changed["numeric_binding"]["horizon"]=json!(3);
        assert!(withdrawn_licence_coordinate(&licence,"c",&changed).is_err());
    }
}
