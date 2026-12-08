//! Typed adoption and monotone acquisition-depth projection of the existing
//! source-report campaign. Historical incidence uses the SAME incidence table;
//! manifest membership is not a fabricated native source receipt.
use crate::DatabaseConfig;
use postgres::{Client,NoTls,Transaction,IsolationLevel};
use serde_json::{json,Value};
use std::collections::{BTreeMap,BTreeSet,VecDeque};

pub(crate) const DDL:&str=r#"
CREATE INDEX IF NOT EXISTS source_report_campaign_import_state_key_idx
 ON ingest.source_report_campaign_import_record(consumer_ref,campaign_ref,manifest_ref,record_key text_pattern_ops)
 WHERE kind='state';
CREATE TABLE IF NOT EXISTS ingest.source_report_campaign_adoption(
 consumer_ref text NOT NULL,campaign_ref text NOT NULL,manifest_ref text NOT NULL,
 bounds jsonb NOT NULL,attempted bigint NOT NULL CHECK(attempted>=0),
 route_epoch bigint NOT NULL DEFAULT 0 CHECK(route_epoch>=0),
 PRIMARY KEY(consumer_ref,campaign_ref),
 UNIQUE(consumer_ref,campaign_ref,manifest_ref),
 FOREIGN KEY(consumer_ref,campaign_ref,manifest_ref)
 REFERENCES ingest.source_report_campaign_import(consumer_ref,campaign_ref,manifest_ref));
CREATE TABLE IF NOT EXISTS ingest.source_report_campaign_baseline_edge(
 consumer_ref text NOT NULL,campaign_ref text NOT NULL,manifest_ref text NOT NULL,request_ref text NOT NULL,
 PRIMARY KEY(consumer_ref,campaign_ref,request_ref),
 FOREIGN KEY(consumer_ref,campaign_ref,manifest_ref)
 REFERENCES ingest.source_report_campaign_adoption(consumer_ref,campaign_ref,manifest_ref),
 FOREIGN KEY(consumer_ref,request_ref) REFERENCES ingest.source_report_candidate_incidence(consumer_ref,request_ref));
CREATE TABLE IF NOT EXISTS ingest.source_report_campaign_route(
 consumer_ref text NOT NULL,campaign_ref text NOT NULL,route text NOT NULL,
 depth bigint NOT NULL CHECK(depth>=0),outcome jsonb,article_key text,
 PRIMARY KEY(consumer_ref,campaign_ref,route),
 FOREIGN KEY(consumer_ref,campaign_ref) REFERENCES ingest.source_report_campaign_adoption(consumer_ref,campaign_ref),
 CHECK((article_key IS NOT NULL)=(COALESCE(outcome ? 'Acquired',false))));
CREATE INDEX IF NOT EXISTS source_report_campaign_route_pending_idx
 ON ingest.source_report_campaign_route(consumer_ref,campaign_ref,depth,route) WHERE outcome IS NULL;
CREATE INDEX IF NOT EXISTS source_report_campaign_route_alias_idx
 ON ingest.source_report_campaign_route(consumer_ref,campaign_ref,article_key,depth) WHERE article_key IS NOT NULL;
CREATE TABLE IF NOT EXISTS ingest.source_report_campaign_origin(
 consumer_ref text NOT NULL,campaign_ref text NOT NULL,route text NOT NULL,
 parent_key text NOT NULL,witness_ref text NOT NULL,
 PRIMARY KEY(consumer_ref,campaign_ref,route,parent_key,witness_ref),
 FOREIGN KEY(consumer_ref,campaign_ref,route) REFERENCES ingest.source_report_campaign_route(consumer_ref,campaign_ref,route));
CREATE INDEX IF NOT EXISTS source_report_campaign_origin_parent_idx
 ON ingest.source_report_campaign_origin(consumer_ref,campaign_ref,parent_key,route);
CREATE TABLE IF NOT EXISTS ingest.source_report_campaign_article_depth(
 consumer_ref text NOT NULL,campaign_ref text NOT NULL,article_key text NOT NULL,depth bigint NOT NULL CHECK(depth>=0),
 PRIMARY KEY(consumer_ref,campaign_ref,article_key),
 FOREIGN KEY(consumer_ref,campaign_ref) REFERENCES ingest.source_report_campaign_adoption(consumer_ref,campaign_ref));
"#;
fn pg(e:postgres::Error)->String{format!("{e:?}")}
fn field<'a>(v:&'a Value,k:&str)->Result<&'a str,String>{
    v[k].as_str().filter(|s|!s.trim().is_empty()).ok_or_else(||format!("missing {k}"))
}
fn nat(v:&Value)->Result<i64,String>{v.as_i64().filter(|x|*x>=0).ok_or("invalid depth/count".into())}
fn article_key(v:&Value)->Result<String,String>{
    let site=field(v,"site")?;
    let page=v["page"].as_u64().filter(|n|*n>0).ok_or("bad article page")?;
    let rev=v["revision"].as_u64().filter(|n|*n>0).ok_or("bad article revision")?;
    Ok(json!([site,page,rev]).to_string())
}
fn packet_key(v:&Value)->Result<Value,String>{
    let r=&v["receipt"];
    let k=json!({"site":r["site"],"page":r["page_id"],"revision":r["revision_id"]});
    article_key(&k)?;Ok(k)
}
fn checked_bounds(v:&Value)->Result<(i64,i64),String>{
    let depth=nat(&v["article_depth"])?;let attempts=nat(&v["max_attempts"])?;
    nat(&v["graph_hops"])?;
    if attempts==0{return Err("zero attempt budget".into());}Ok((depth,attempts))
}
#[derive(Default)]
struct Baseline{
    routes:BTreeMap<String,(i64,Option<Value>,Option<String>)>,
    origins:Vec<Value>,article_depths:BTreeMap<String,i64>,edges:Vec<Value>,
    bounds:Value,attempted:i64,active:Option<String>,
}
/// Cold reference boundary: original stored shortest depths are validated
/// against all acquired aliases and every parent witness, including seeds.
/// Strictly decreasing positive-depth predecessors ensure reachability.
fn compile_baseline(records:Vec<(Value,Value)>)->Result<Baseline,String>{
    let mut b=Baseline::default();
    let mut origins=BTreeMap::<String,Value>::new();let mut outcomes=BTreeMap::<String,Value>::new();
    let mut packet_keys=BTreeSet::new();let mut completed=BTreeSet::new();let mut upgraded=BTreeSet::new();
    let mut active_seen=false;
    for (key,v) in records{
        let k=key.as_array().filter(|a|a.len()==2).ok_or("invalid archived state key")?;
        match k[0].as_str().ok_or("missing state field")?{
            "bounds"=>b.bounds=v,
            "active"=>{
                if active_seen||!k[1].is_null(){return Err("duplicate or foreign active coordinate".into());}
                active_seen=true;
                if !v.is_null(){b.active=Some(v.as_str().filter(|s|!s.trim().is_empty()).ok_or("invalid active route")?.to_owned());}
            },
            "origins"=>{let r=k[1].as_str().ok_or("invalid route")?.to_owned();if origins.insert(r,v).is_some(){return Err("duplicate route".into());}},
            "outcomes"=>{let r=k[1].as_str().ok_or("invalid outcome route")?.to_owned();if outcomes.insert(r,v).is_some(){return Err("duplicate outcome".into());}},
            "packets"=>{if !packet_keys.insert(article_key(&k[1])?){return Err("duplicate packet key".into());}},
            "completed"=>{if k[1]!=v{return Err("changed completion key".into());}completed.insert(v.as_str().ok_or("invalid completion")?.to_owned());},
            "discovery_v2_completed"=>{if k[1]!=v{return Err("changed upgrade key".into());}upgraded.insert(v.as_str().ok_or("invalid upgrade")?.to_owned());},
            "associations"=>{
                if k[1]!=v["observation"]["request_ref"]{return Err("foreign association key".into());}
                b.edges.push(v);
            },
            _=>{},
        }
    }
    if !active_seen||completed!=upgraded{return Err("unresolved historical discovery upgrade".into());}
    let (_,attempt_budget)=checked_bounds(&b.bounds)?;
    b.attempted=i64::try_from(outcomes.len()).map_err(|_|"attempt count overflow")?;
    if b.attempted>attempt_budget{return Err("historical attempt budget exceeded".into());}
    for (route,os) in &origins{
        if route.trim().is_empty(){return Err("empty route".into());}
        let rows=os.as_array().filter(|xs|!xs.is_empty()).ok_or("empty origin set")?;
        let depth=rows.iter().map(|o|nat(&o["depth"])).collect::<Result<Vec<_>,_>>()?.into_iter().min().ok_or("no depth")?;
        let outcome=outcomes.remove(route);
        let mut key=None;
        if let Some(v)=&outcome{
            let obj=v.as_object().filter(|x|x.len()==1).ok_or("invalid typed outcome")?;
            if let Some(a)=obj.get("Acquired"){
                let k=article_key(a)?;
                if !packet_keys.contains(&k)||(!completed.contains(route)&&b.active.as_ref()!=Some(route)){
                    return Err("uncompleted non-active original acquired route".into());
                }
                b.article_depths.entry(k.clone()).and_modify(|d|*d=(*d).min(depth)).or_insert(depth);
                key=Some(k);
            }else if obj.get("Failed").and_then(Value::as_str).map_or(true,|s|s.is_empty()){
                return Err("invalid historical failure".into());
            }
        }
        b.routes.insert(route.clone(),(depth,outcome,key));
    }
    if !outcomes.is_empty()||b.article_depths.keys().cloned().collect::<BTreeSet<_>>()!=packet_keys
      ||completed.iter().any(|r|b.routes.get(r).and_then(|x|x.2.as_ref()).is_none()){
        return Err("unbound original outcome/packet/completion".into());}
    if let Some(route)=&b.active{
        // A completed route being explicitly reopened/upgraded is a
        // different migration case; do not relabel its historical state.
        if completed.contains(route)||b.routes.get(route).and_then(|x|x.2.as_ref()).is_none(){
            return Err("active continuation must be acquired and not completed".into());
        }
        if b.routes[route].0>checked_bounds(&b.bounds)?.0{return Err("active route outside historical breadth".into());}
    }
    for (route,os) in origins{
        let mut seen=BTreeSet::new();
        for o in os.as_array().ok_or("invalid origins")?{
            let w=field(o,"witness_ref")?;
            let (key,depth)=if o["parent"].is_null(){
                if w!="campaign:seed"{return Err("invalid original seed witness".into());}
                (String::new(),0)
            }else{
                let key=article_key(&o["parent"])?;
                let depth=b.article_depths.get(&key).ok_or("unbound parent")?.checked_add(1).ok_or("depth overflow")?;
                (key,depth)
            };
            if nat(&o["depth"])?!=depth||!seen.insert((key.clone(),w.to_owned())){
                return Err("original depth/origin mismatch; normalize original reference first".into());
            }
            b.origins.push(json!({"route":route,"parent_key":key,"witness_ref":w}));
        }
    }
    Ok(b)
}

/// Explicit cold adoption of a sealed genesis manifest, including one exact
/// acquired but unfinished historical route. No parser
/// execution or new provider calls. One serializable transaction; if the
/// bounded cold import is too large it rolls back rather than half activating.
pub fn adopt_native_candidate_campaign(config:&DatabaseConfig,c:&str,g:&str,manifest:&str,original_state_sha256:&str)->Result<Value,String>{
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    let h=tx.query_opt("SELECT h.sequence,h.head_ref,h.genesis_ref,m.header,m.sealed
      FROM ingest.source_report_campaign_head h JOIN ingest.source_report_campaign_import m USING(consumer_ref,campaign_ref)
      WHERE h.consumer_ref=$1 AND h.campaign_ref=$2 AND m.manifest_ref=$3 FOR UPDATE OF h",
      &[&c,&g,&manifest]).map_err(pg)?.ok_or("unknown sealed campaign manifest")?;
    let header:Value=h.get(3);
    if !h.get::<_,bool>(4)||header["original_state_sha256"]!=original_state_sha256{
        return Err("unsealed or changed original legacy state".into());}
    if let Some(row)=tx.query_opt("SELECT manifest_ref FROM ingest.source_report_campaign_adoption WHERE consumer_ref=$1 AND campaign_ref=$2",
        &[&c,&g]).map_err(pg)?{
        if row.get::<_,String>(0)!=manifest{return Err("different adopted baseline".into());}
        // Replay checks the immutable original continuation, even after
        // publication. Never require or restore the old live route head.
        let active_key=json!(["active",null]).to_string();
        let active:Value=tx.query_one("SELECT convert_from(b.bytes,'UTF8')::jsonb
          FROM ingest.source_report_campaign_import_record r JOIN ingest.source_report_campaign_import_payload b USING(consumer_ref,payload_sha256)
          WHERE r.consumer_ref=$1 AND r.campaign_ref=$2 AND r.manifest_ref=$3 AND r.kind='state' AND r.record_key=$4",
          &[&c,&g,&manifest,&active_key]).map_err(pg)?.get(0);
        let continuation=if let Some(route)=active.as_str(){
            Some(crate::source_report_acquisition::inspect_adopted_acquisition_on_tx(&mut tx,c,g,manifest,route,original_state_sha256)?)
        }else if active.is_null(){None}else{return Err("invalid retained active coordinate".into());};
        let attempted:i64=tx.query_one("SELECT attempted FROM ingest.source_report_campaign_adoption
            WHERE consumer_ref=$1 AND campaign_ref=$2",&[&c,&g]).map_err(pg)?.get(0);
        tx.rollback().map_err(pg)?;
        return Ok(json!({"manifest_ref":manifest,"already_adopted":true,"active_continuation":continuation,
            "attempted":attempted,"additional_attempts":0,"legacy_runtime_retired":false}));
    }
    if h.get::<_,i64>(0)!=0||header["expected_sequence"]!=0||header["expected_head_ref"]!=h.get::<_,String>(1)
        ||header["genesis_ref"]!=h.get::<_,String>(2){return Err("adoption requires exact quiescent genesis head".into());}
    if tx.query_opt("SELECT operation_ref FROM ingest.source_report_acquisition WHERE consumer_ref=$1 AND campaign_ref=$2 LIMIT 1",&[&c,&g]).map_err(pg)?.is_some(){
        return Err("adoption scope already has native acquisitions".into());}
    // Packet bodies already sealed and checked by the original export adapter.
    // Only their keys enter the depth universe; no giant packet reopen here.
    let rows=tx.query("SELECT r.record_key,CASE WHEN (r.record_key::jsonb->>0)='packets' THEN NULL
        ELSE convert_from(b.bytes,'UTF8')::jsonb END
      FROM ingest.source_report_campaign_import_record r JOIN ingest.source_report_campaign_import_payload b USING(consumer_ref,payload_sha256)
      WHERE r.consumer_ref=$1 AND r.campaign_ref=$2 AND r.manifest_ref=$3 AND r.kind='state'
        AND (r.record_key::jsonb->>0) IN ('bounds','active','origins','outcomes','packets','completed','discovery_v2_completed','associations')
      LIMIT 200001",&[&c,&g,&manifest]).map_err(pg)?;
    if rows.len()>200000{return Err("cold adoption row cap exceeded; no activation".into());}
    let mut records=Vec::new();
    for row in rows{
        let k:Value=serde_json::from_str(&row.get::<_,String>(0)).map_err(|e|e.to_string())?;
        records.push((k,row.get::<_,Option<Value>>(1).unwrap_or(Value::Null)));
    }
    let b=compile_baseline(records)?;
    let delta=json!({"schema":"slr.source-candidate-delta.v1","article_route":"historical-adoption",
        "associations":b.edges,"nominations":[],"candidate_only":true,"proof_payment_created":false,"world_truth_paid":false});
    validate_event_coordinates(&delta)?;
    let edges=crate::source_report_candidate_delta::checked_rows(&delta)?;
    tx.execute("INSERT INTO ingest.source_report_campaign_adoption(consumer_ref,campaign_ref,manifest_ref,bounds,attempted)
      VALUES($1,$2,$3,$4,$5)",&[&c,&g,&manifest,&b.bounds,&b.attempted]).map_err(pg)?;
    let route_rows=b.routes.iter().map(|(r,(depth,outcome,key))|json!({"route":r,"depth":depth,"outcome":outcome,"article_key":key})).collect::<Vec<_>>();
    // JSON null needs explicit SQL NULL for pending outcomes.
    let n=tx.execute("INSERT INTO ingest.source_report_campaign_route(consumer_ref,campaign_ref,route,depth,outcome,article_key)
      SELECT $1,$2,x.route,x.depth,NULLIF(x.outcome,'null'::jsonb),x.article_key FROM jsonb_to_recordset($3::jsonb)
      AS x(route text,depth bigint,outcome jsonb,article_key text)",&[&c,&g,&json!(route_rows)]).map_err(pg)?;
    if n!=b.routes.len() as u64{return Err("route adoption count mismatch".into());}
    let n=tx.execute("INSERT INTO ingest.source_report_campaign_origin(consumer_ref,campaign_ref,route,parent_key,witness_ref)
      SELECT $1,$2,x.* FROM jsonb_to_recordset($3::jsonb) AS x(route text,parent_key text,witness_ref text)",
      &[&c,&g,&json!(b.origins)]).map_err(pg)?;
    if n!=b.origins.len() as u64{return Err("origin adoption count mismatch".into());}
    let depths=b.article_depths.iter().map(|(k,d)|json!({"article_key":k,"depth":d})).collect::<Vec<_>>();
    tx.execute("INSERT INTO ingest.source_report_campaign_article_depth(consumer_ref,campaign_ref,article_key,depth)
      SELECT $1,$2,x.* FROM jsonb_to_recordset($3::jsonb) AS x(article_key text,depth bigint)",
      &[&c,&g,&json!(depths)]).map_err(pg)?;
    // Bounded set-wise writes and exact original incidence readback. No
    // source receipt is manufactured for the historical mixed-source rows.
    let edge_rows=edges.values().collect::<Vec<_>>();
    for chunk in edge_rows.chunks(256){
        tx.execute("INSERT INTO ingest.source_report_candidate_incidence(consumer_ref,request_ref,left_coordinate,right_coordinate,association)
          SELECT $1,x.* FROM jsonb_to_recordset($2::jsonb) AS x(request_ref text,left_coordinate text,right_coordinate text,association jsonb)
          ON CONFLICT(consumer_ref,request_ref) DO NOTHING",&[&c,&json!(chunk)]).map_err(pg)?;
        let good:i64=tx.query_one("SELECT count(*) FROM jsonb_to_recordset($2::jsonb)
          AS x(request_ref text,left_coordinate text,right_coordinate text,association jsonb)
          JOIN ingest.source_report_candidate_incidence i ON i.consumer_ref=$1 AND i.request_ref=x.request_ref
          AND i.left_coordinate=x.left_coordinate AND i.right_coordinate=x.right_coordinate AND i.association=x.association",
          &[&c,&json!(chunk)]).map_err(pg)?.get(0);
        if good!=chunk.len() as i64{return Err("conflicting historical incidence".into());}
        let refs=chunk.iter().map(|r|field(r,"request_ref").map(str::to_owned)).collect::<Result<Vec<_>,_>>()?;
        tx.execute("INSERT INTO ingest.source_report_campaign_baseline_edge(consumer_ref,campaign_ref,manifest_ref,request_ref)
          SELECT $1,$2,$3,unnest($4::text[])",&[&c,&g,&manifest,&refs]).map_err(pg)?;
    }
    // The baseline has already counted the historical outcome. Install the
    // existing acquired/unpublished slot directly, without invoking the
    // fresh reservation/outcome accounting or inventing a provider call.
    let continuation=if let Some(route)=&b.active{
        let (depth,outcome,_)=b.routes.get(route).ok_or("missing active route")?;
        let article=&outcome.as_ref().ok_or("missing active outcome")?["Acquired"];
        let key=json!(["packets",article]).to_string();
        let row=tx.query_one("SELECT r.payload_sha256 FROM ingest.source_report_campaign_import_record r
            WHERE consumer_ref=$1 AND campaign_ref=$2 AND manifest_ref=$3 AND kind='state' AND record_key=$4",
            &[&c,&g,&manifest,&key]).map_err(pg)?;
        let packet_sha:String=row.get(0);
        let packet:Value=serde_json::from_slice(&crate::source_report_campaign_import::read_bytes(&mut tx,c,&packet_sha)?)
            .map_err(|e|e.to_string())?;
        if packet_key(&packet)?!=*article||packet["receipt"]["candidate_route"]!=*route{
            return Err("active alias lacks exact route-specific retained packet".into());
        }
        let origins=read_origins_on_tx(&mut tx,c,g,route)?;
        let selection=json!({"schema":"slr.recursive-route-selection.v2","consumer_ref":c,
            "bounds":b.bounds,"selection":{"route":route,"depth":depth,"gap_refs":[],"gap_witnesses":[]},
            "origin_witnesses":origins,"native_route_epoch":0,"candidate_only":true,"proof_payment_created":false,
            "historical_continuation":{"manifest_ref":manifest,"original_state_sha256":original_state_sha256,
                "packet_sha256":packet_sha,"original_ranking_recertified":false}});
        Some(crate::source_report_acquisition::adopt_acquired_on_tx(&mut tx,c,g,&h.get::<_,String>(1),&selection,&packet)?)
    }else{None};
    tx.commit().map_err(pg)?;
    Ok(json!({"manifest_ref":manifest,"active_continuation":continuation,"typed_baseline_adopted":true,"routes":b.routes.len(),
        "origins":b.origins.len(),"edges":edges.len(),"attempted":b.attempted,"candidate_only":true,
        "legacy_runtime_retired":false,"registered_dependency_dispatch_paid":false}))
}

/// The reference binder fails closed on malformed event nodes anywhere.
//// Adopted graphs therefore refuse malformed event coordinates on every
/// baseline/new append; a local neighbourhood cannot conceal one.
pub(crate) fn validate_event_coordinates(delta:&Value)->Result<(),String>{
    for a in delta["associations"].as_array().ok_or("invalid incidence inventory")?{
        for side in ["left","right"]{
            let n=&a[side];
            if n["kind"]=="Event"{
                let pair:Vec<String>=serde_json::from_str(field(n,"reference")?).map_err(|_|"malformed event coordinate")?;
                if pair.len()!=2{return Err("malformed event coordinate".into());}
            }
        }
    }
    Ok(())
}
pub(crate) fn adopted(tx:&mut Transaction<'_>,c:&str,g:&str)->Result<bool,String>{
    Ok(tx.query_opt("SELECT 1 FROM ingest.source_report_campaign_adoption WHERE consumer_ref=$1 AND campaign_ref=$2",&[&c,&g]).map_err(pg)?.is_some())
}
/// Check the live indexed breadth and original attempt budget at reservation.
pub(crate) fn verify_route_reservation_on_tx(tx:&mut Transaction<'_>,c:&str,g:&str,route:&str,selection:&Value)->Result<(),String>{
    if !adopted(tx,c,g)?{return Ok(());}
    let row=tx.query_one("SELECT bounds,attempted,route_epoch FROM ingest.source_report_campaign_adoption WHERE consumer_ref=$1 AND campaign_ref=$2",
        &[&c,&g]).map_err(pg)?;
    let bounds:Value=row.get(0);let (limit,budget)=checked_bounds(&bounds)?;
    if selection["bounds"]!=bounds||row.get::<_,i64>(1)>=budget
        ||selection["native_route_epoch"]!=row.get::<_,i64>(2){return Err("stale indexed route bounds/budget/epoch".into());}
    let original=read_origins_on_tx(tx,c,g,route)?;
    // Origin is a sorted set; compare canonical JSON rows independent of
    // transport field order, retaining every original witness.
    let mut supplied=selection["origin_witnesses"].as_array().ok_or("missing exact origin witnesses")?.clone();
    supplied.sort_by_key(|v|v.to_string());
    let mut actual=original;actual.sort_by_key(|v|v.to_string());
    if supplied!=actual{return Err("changed indexed route witnesses".into());}
    let depth=nat(&selection["selection"]["depth"])?;
    let min=tx.query_opt("SELECT depth FROM ingest.source_report_campaign_route WHERE consumer_ref=$1 AND campaign_ref=$2
        AND outcome IS NULL AND depth<=$3 ORDER BY depth,route LIMIT 1",&[&c,&g,&limit]).map_err(pg)?.ok_or("no indexed pending route")?;
    let actual=tx.query_opt("SELECT depth FROM ingest.source_report_campaign_route WHERE consumer_ref=$1 AND campaign_ref=$2 AND route=$3 AND outcome IS NULL",
        &[&c,&g,&route]).map_err(pg)?.ok_or("route already attempted or absent")?;
    if min.get::<_,i64>(0)!=depth||actual.get::<_,i64>(0)!=depth{return Err("stale indexed route depth".into());}
    Ok(())
}
/// Lower only touched article aliases and their descendant routes. Every
/// decrease is strict; positive edge lengths preclude cyclic nontermination.
fn propagate(tx:&mut Transaction<'_>,c:&str,g:&str,initial:Vec<(String,i64)>)->Result<(),String>{
    let mut q:VecDeque<_>=initial.into();
    let mut work=0usize;
    while let Some((key,depth))=q.pop_front(){
        work+=1;if work>100000{return Err("affected depth cone exceeds bounded transaction".into());}
        let changed=tx.execute("INSERT INTO ingest.source_report_campaign_article_depth(consumer_ref,campaign_ref,article_key,depth)
            VALUES($1,$2,$3,$4) ON CONFLICT(consumer_ref,campaign_ref,article_key) DO UPDATE SET depth=EXCLUDED.depth
            WHERE ingest.source_report_campaign_article_depth.depth>EXCLUDED.depth",&[&c,&g,&key,&depth]).map_err(pg)?;
        if changed==0{continue;}
        let next=depth.checked_add(1).ok_or("depth overflow")?;
        let rows=tx.query("UPDATE ingest.source_report_campaign_route r SET depth=$4
            WHERE r.consumer_ref=$1 AND r.campaign_ref=$2 AND r.depth>$4 AND EXISTS(
              SELECT 1 FROM ingest.source_report_campaign_origin o WHERE o.consumer_ref=r.consumer_ref AND o.campaign_ref=r.campaign_ref
                AND o.route=r.route AND o.parent_key=$3) RETURNING r.article_key,r.depth",
            &[&c,&g,&key,&next]).map_err(pg)?;
        for row in rows{if let Some(k)=row.get::<_,Option<String>>(0){q.push_back((k,row.get(1)));}}
    }
    Ok(())
}

/// Match the retained immutable manifestation, not the alias route's
/// transport receipt. Existing packet bytes are reopened by one exact key.
/// This retains the original Campaign::stage alias conflict rule.
fn verify_retained_packet_on_tx(tx:&mut Transaction<'_>,c:&str,g:&str,article:&Value,key:&str,packet:&Value)->Result<(),String>{
    let manifest_key=json!(["packets",article]).to_string();
    let archived=tx.query_opt("SELECT b.bytes,b.payload_sha256
      FROM ingest.source_report_campaign_adoption a
      JOIN ingest.source_report_campaign_import_record r USING(consumer_ref,campaign_ref,manifest_ref)
      JOIN ingest.source_report_campaign_import_payload b USING(consumer_ref,payload_sha256)
      WHERE a.consumer_ref=$1 AND a.campaign_ref=$2 AND r.kind='state' AND r.record_key=$3",
      &[&c,&g,&manifest_key]).map_err(pg)?;
    let old=if let Some(row)=archived{
        use sha2::{Digest,Sha256};
        let bytes:Vec<u8>=row.try_get(0).map_err(pg)?;
        if format!("{:x}",Sha256::digest(&bytes))!=row.get::<_,String>(1){return Err("archived packet digest mismatch".into());}
        Some(serde_json::from_slice::<Value>(&bytes).map_err(|e|e.to_string())?)
    }else{
        let row=tx.query_opt("SELECT a.outcome->'result'->'Ok' FROM ingest.source_report_campaign_route r
          JOIN ingest.source_report_acquisition a USING(consumer_ref,campaign_ref,route)
          WHERE r.consumer_ref=$1 AND r.campaign_ref=$2 AND r.article_key=$3
          AND a.outcome->'result' ? 'Ok' ORDER BY a.expected_sequence,a.operation_ref LIMIT 1",
          &[&c,&g,&key]).map_err(pg)?;
        row.map(|r|r.get::<_,Value>(0))
    };
    if let Some(old)=old{
        if old["wikitext"]!=packet["wikitext"]||old["links"]["rows"]!=packet["links"]["rows"]{
            return Err("conflicting exact article revision or link manifestation".into());
        }
    }else if tx.query_opt("SELECT 1 FROM ingest.source_report_campaign_article_depth
        WHERE consumer_ref=$1 AND campaign_ref=$2 AND article_key=$3",&[&c,&g,&key]).map_err(pg)?.is_some(){
        return Err("known article missing retained packet inverse".into());
    }
    Ok(())
}

/// Reopen one exact adopted archival key, without reading a manifest or
/// campaign inventory. Missing keys remain missing; no latest inference.
pub fn read_native_candidate_adopted_record(config:&DatabaseConfig,c:&str,g:&str,kind:&str,key:&str)->Result<Option<Vec<u8>>,String>{
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let row=tx.query_opt("SELECT b.bytes,b.payload_sha256 FROM ingest.source_report_campaign_adoption a
      JOIN ingest.source_report_campaign_import_record r USING(consumer_ref,campaign_ref,manifest_ref)
      JOIN ingest.source_report_campaign_import_payload b USING(consumer_ref,payload_sha256)
      WHERE a.consumer_ref=$1 AND a.campaign_ref=$2 AND r.kind=$3 AND r.record_key=$4",&[&c,&g,&kind,&key]).map_err(pg)?;
    let result=if let Some(row)=row{
        use sha2::{Digest,Sha256};
        let bytes:Vec<u8>=row.try_get(0).map_err(pg)?;
        if format!("{:x}",Sha256::digest(&bytes))!=row.get::<_,String>(1){return Err("adopted record digest mismatch".into());}
        Some(bytes)
    }else{None};
    tx.rollback().map_err(pg)?;Ok(result)
}

/// A committed acquisition changes only one route and its affected alias cone.
pub(crate) fn record_route_outcome_on_tx(tx:&mut Transaction<'_>,c:&str,g:&str,route:&str,outcome:&Value)->Result<(),String>{
    if !adopted(tx,c,g)?{return Ok(());}
    let (typed,key)=if let Some(packet)=outcome["result"].get("Ok"){
        let a=packet_key(packet)?;let key=article_key(&a)?;
        verify_retained_packet_on_tx(tx,c,g,&a,&key,packet)?;
        (json!({"Acquired":a}),Some(key))
    }else{(json!({"Failed":field(&outcome["result"],"Err")?}),None)};
    let row=tx.query_opt("UPDATE ingest.source_report_campaign_route SET outcome=$4,article_key=$5
       WHERE consumer_ref=$1 AND campaign_ref=$2 AND route=$3 AND outcome IS NULL RETURNING depth",
       &[&c,&g,&route,&typed,&key]).map_err(pg)?.ok_or("indexed route outcome conflict")?;
    tx.execute("UPDATE ingest.source_report_campaign_adoption SET attempted=attempted+1,route_epoch=route_epoch+1
       WHERE consumer_ref=$1 AND campaign_ref=$2",&[&c,&g]).map_err(pg)?;
    if let Some(k)=key{propagate(tx,c,g,vec![(k,row.get(0))])?;}
    Ok(())
}
/// The original source CAS adds the checked source-local nomination set.
pub(crate) fn publish_route_nominations_on_tx(tx:&mut Transaction<'_>,c:&str,request:&Value,nominations:&Value,step:&Value)->Result<(),String>{
    let g=field(request,"campaign_ref")?;
    if !adopted(tx,c,g)?{return Ok(());}
    if request.get("acquisition_operation_ref").is_none(){return Err("adopted scope requires strict native acquisition".into());}
    if step["head_advanced"]!=true{return Ok(());}
    let route=field(request,"active_route")?;
    publish_acquired_route_nominations_on_tx(tx,c,g,route,nominations)
}

/// Original route-depth and origin incidence update; source CAS and
/// independently sealed enrichment both call this under the campaign lock.
pub(crate) fn publish_acquired_route_nominations_on_tx(tx:&mut Transaction<'_>,c:&str,g:&str,route:&str,nominations:&Value)->Result<(),String>{
    if !adopted(tx,c,g)?{return Ok(());}
    let row=tx.query_opt("SELECT article_key FROM ingest.source_report_campaign_route WHERE consumer_ref=$1 AND campaign_ref=$2 AND route=$3 AND article_key IS NOT NULL",
       &[&c,&g,&route]).map_err(pg)?.ok_or("missing acquired parent in route index")?;
    let key:String=row.get(0);
    let depth:i64=tx.query_one("SELECT depth FROM ingest.source_report_campaign_article_depth WHERE consumer_ref=$1 AND campaign_ref=$2 AND article_key=$3",
       &[&c,&g,&key]).map_err(pg)?.get(0);
    let next=depth.checked_add(1).ok_or("depth overflow")?;
    let changed=tx.query("INSERT INTO ingest.source_report_campaign_route(consumer_ref,campaign_ref,route,depth)
       SELECT $1,$2,x.route,$4 FROM (SELECT DISTINCT route FROM jsonb_to_recordset($3::jsonb) AS n(route text,witness_ref text)) x
       ON CONFLICT(consumer_ref,campaign_ref,route) DO UPDATE SET depth=EXCLUDED.depth
       WHERE ingest.source_report_campaign_route.depth>EXCLUDED.depth RETURNING article_key,depth",
       &[&c,&g,nominations,&next]).map_err(pg)?;
    tx.execute("INSERT INTO ingest.source_report_campaign_origin(consumer_ref,campaign_ref,route,parent_key,witness_ref)
      SELECT $1,$2,x.route,$4,x.witness_ref FROM jsonb_to_recordset($3::jsonb) AS x(route text,witness_ref text)
      ON CONFLICT DO NOTHING",&[&c,&g,nominations,&key]).map_err(pg)?;
    let affected=changed.into_iter().filter_map(|r|r.get::<_,Option<String>>(0).map(|k|(k,r.get::<_,i64>(1)))).collect();
    propagate(tx,c,g,affected)?;
    tx.execute("UPDATE ingest.source_report_campaign_adoption SET route_epoch=route_epoch+1 WHERE consumer_ref=$1 AND campaign_ref=$2",
       &[&c,&g]).map_err(pg)?;
    Ok(())
}


fn read_origins_on_tx(tx:&mut Transaction<'_>,c:&str,g:&str,route:&str)->Result<Vec<Value>,String>{
    let rows=tx.query("SELECT o.parent_key,o.witness_ref,d.depth FROM ingest.source_report_campaign_origin o
        LEFT JOIN ingest.source_report_campaign_article_depth d ON d.consumer_ref=o.consumer_ref
          AND d.campaign_ref=o.campaign_ref AND d.article_key=o.parent_key
        WHERE o.consumer_ref=$1 AND o.campaign_ref=$2 AND o.route=$3
        ORDER BY o.parent_key COLLATE \"C\",o.witness_ref COLLATE \"C\"",&[&c,&g,&route]).map_err(pg)?;
    // Direct parent-key join (including a single NULL seed row).
    let mut result=Vec::new();let mut seen=BTreeSet::new();
    for row in rows{
        let key:String=row.get(0);let witness:String=row.get(1);
        if !seen.insert((key.clone(),witness.clone())){continue;}
        let (parent,depth)=if key.is_empty(){(Value::Null,0)}else{
            let k:Vec<Value>=serde_json::from_str(&key).map_err(|e|e.to_string())?;
            if k.len()!=3{return Err("invalid typed article key".into());}
            let depth=row.get::<_,Option<i64>>(2).ok_or("missing parent depth")?.checked_add(1).ok_or("depth overflow")?;
            (json!({"site":k[0],"page":k[1],"revision":k[2]}),depth)
        };
        result.push(json!({"parent":parent,"depth":depth,"witness_ref":witness}));
    }
    if result.is_empty(){return Err("missing route origins".into());}
    Ok(result)
}

/// Selectively reopen exact origins against the same route epoch and head.
pub fn read_native_candidate_route_origins(config:&DatabaseConfig,c:&str,g:&str,route:&str,
    epoch:i64,sequence:i64,head:&str)->Result<Vec<Value>,String>{
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let r=tx.query_opt("SELECT a.route_epoch,h.sequence,h.head_ref FROM ingest.source_report_campaign_adoption a
        JOIN ingest.source_report_campaign_head h USING(consumer_ref,campaign_ref)
        WHERE a.consumer_ref=$1 AND a.campaign_ref=$2",&[&c,&g]).map_err(pg)?.ok_or("unknown adopted scope")?;
    if r.get::<_,i64>(0)!=epoch||r.get::<_,i64>(1)!=sequence||r.get::<_,String>(2)!=head{return Err("stale route snapshot".into());}
    let result=read_origins_on_tx(&mut tx,c,g,route)?;
    tx.rollback().map_err(pg)?;Ok(result)
}

/// Exact archived residual inventory. This is a transitional immutable
/// frontier pin; registered native residual changes must be welded before
/// permitting changes. No arbitrary omission or promotion from routing.
pub fn read_native_candidate_adopted_residuals(config:&DatabaseConfig,c:&str,g:&str)->Result<Vec<Value>,String>{
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let scope=tx.query_opt("SELECT manifest_ref FROM ingest.source_report_campaign_adoption
        WHERE consumer_ref=$1 AND campaign_ref=$2",&[&c,&g]).map_err(pg)?.ok_or("unknown adopted scope")?;
    let manifest:String=scope.get(0);
    let prefix="[\"residuals\",%";
    let rows=tx.query("SELECT r.record_key,b.bytes,b.payload_sha256 FROM ingest.source_report_campaign_import_record r
        JOIN ingest.source_report_campaign_import_payload b USING(consumer_ref,payload_sha256)
        WHERE r.consumer_ref=$1 AND r.campaign_ref=$2 AND r.manifest_ref=$3 AND r.kind='state'
        AND r.record_key LIKE $4 ORDER BY r.record_key COLLATE \"C\" LIMIT 10001",
        &[&c,&g,&manifest,&prefix]).map_err(pg)?;
    if rows.len()>10000{return Err("archived residual scope exceeds bound".into());}
    let mut result=Vec::new();
    for row in rows{
        use sha2::{Digest,Sha256};
        let key:Value=serde_json::from_str(&row.get::<_,String>(0)).map_err(|e|e.to_string())?;
        let bytes:Vec<u8>=row.try_get(1).map_err(pg)?;
        if format!("{:x}",Sha256::digest(&bytes))!=row.get::<_,String>(2){return Err("archived residual digest mismatch".into());}
        let residual:Value=serde_json::from_slice(&bytes).map_err(|e|e.to_string())?;
        if key[1]!=residual["residual_ref"]{return Err("foreign archived residual key".into());}
        result.push(residual);
    }
    tx.rollback().map_err(pg)?;Ok(result)
}

/// Bounded minimum-depth workset, not a full campaign rank/export. All
/// equal-depth routes must fit the cap before proof-gap tie ranking is paid.
pub fn read_native_candidate_route_workset(config:&DatabaseConfig,c:&str,g:&str,limit:usize)->Result<Value,String>{
    if !(1..=10000).contains(&limit){return Err("invalid route workset cap".into());}
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let r=tx.query_opt("SELECT a.bounds,a.attempted,a.route_epoch,h.sequence,h.head_ref FROM ingest.source_report_campaign_adoption a
       JOIN ingest.source_report_campaign_head h USING(consumer_ref,campaign_ref)
       WHERE a.consumer_ref=$1 AND a.campaign_ref=$2",&[&c,&g]).map_err(pg)?.ok_or("no adopted typed baseline")?;
    let bounds:Value=r.get(0);let attempted:i64=r.get(1);let epoch:i64=r.get(2);
    let (max_depth,budget)=checked_bounds(&bounds)?;
    let unfinished=tx.query_opt("SELECT operation_ref FROM ingest.source_report_acquisition WHERE consumer_ref=$1 AND campaign_ref=$2
      AND (outcome IS NULL OR (outcome->'result' ? 'Ok' AND published_step_ref IS NULL)) LIMIT 1",&[&c,&g]).map_err(pg)?.is_some();
    let mut routes=Vec::new();let mut truncated=false;
    if !unfinished&&attempted<budget{
        let cap=(limit+1) as i64;
        let rows=tx.query("SELECT route,depth FROM ingest.source_report_campaign_route WHERE consumer_ref=$1 AND campaign_ref=$2
          AND outcome IS NULL AND depth=(SELECT min(depth) FROM ingest.source_report_campaign_route
            WHERE consumer_ref=$1 AND campaign_ref=$2 AND outcome IS NULL AND depth<=$3)
          ORDER BY route COLLATE \"C\" LIMIT $4",&[&c,&g,&max_depth,&cap]).map_err(pg)?;
        truncated=rows.len()>limit;
        for row in rows.into_iter().take(limit){routes.push(json!({"route":row.get::<_,String>(0),"depth":row.get::<_,i64>(1)}));}
    }
    let result=json!({"schema":"slr.candidate-route-workset.v1","consumer_ref":c,"campaign_ref":g,
        "sequence":r.get::<_,i64>(3),"head_ref":r.get::<_,String>(4),"route_epoch":epoch,"bounds":bounds,
        "attempted":attempted,"unfinished_acquisition":unfinished,"routes":routes,"truncated":truncated,
        "candidate_only":true,"proof_gap_ranking_paid":false,"actual_examined_rows_measured":false});
    tx.rollback().map_err(pg)?;Ok(result)
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn exact_alias_depth_and_nonpromotion(){
        let key=json!({"site":"en.wikipedia.org","page":1,"revision":2});
        let rows=vec![(json!(["bounds",null]),json!({"article_depth":3,"max_attempts":5,"graph_hops":4})),
          (json!(["active",null]),Value::Null),(json!(["packets",key]),Value::Null),
          (json!(["origins","a"]),json!([{"parent":null,"depth":0,"witness_ref":"campaign:seed"}])),
          (json!(["origins","b"]),json!([{"parent":key,"depth":1,"witness_ref":"link"}])),
          (json!(["outcomes","a"]),json!({"Acquired":key})),
          (json!(["completed","a"]),json!("a")),(json!(["discovery_v2_completed","a"]),json!("a"))];
        assert_eq!(compile_baseline(rows.clone()).unwrap().routes["b"].0,1);
        let mut active=rows.clone();
        active[1].1=json!("a");active.truncate(6);
        let b=compile_baseline(active.clone()).unwrap();
        assert_eq!(b.active.as_deref(),Some("a"));assert_eq!(b.attempted,1);
        active[1].1=json!("b");assert!(compile_baseline(active).is_err());
        let mut bad=rows;bad[4].1[0]["depth"]=json!(2);assert!(compile_baseline(bad).is_err());
    }
}

/// Monotone native bounds and seed additions share the same head lock as
/// reservation/publication. A pending operation pins its original selection;
/// changing the scope while it is unfinished is refused.
pub fn extend_native_candidate_scope(config:&DatabaseConfig,c:&str,g:&str,epoch:i64,
    bounds:Option<&Value>,seed:Option<&str>)->Result<Value,String>{
    if bounds.is_none()&&seed.is_none(){return Err("empty scope extension".into());}
    if seed.is_some_and(|s|s.trim().is_empty()){return Err("empty seed".into());}
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    tx.query_one("SELECT sequence FROM ingest.source_report_campaign_head WHERE consumer_ref=$1 AND campaign_ref=$2 FOR UPDATE",&[&c,&g]).map_err(pg)?;
    let row=tx.query_one("SELECT bounds,route_epoch FROM ingest.source_report_campaign_adoption WHERE consumer_ref=$1 AND campaign_ref=$2 FOR UPDATE",&[&c,&g]).map_err(pg)?;
    if row.get::<_,i64>(1)!=epoch{return Err("stale route epoch".into());}
    if tx.query_opt("SELECT operation_ref FROM ingest.source_report_acquisition WHERE consumer_ref=$1 AND campaign_ref=$2
       AND (outcome IS NULL OR (outcome->'result' ? 'Ok' AND published_step_ref IS NULL)) LIMIT 1",
       &[&c,&g]).map_err(pg)?.is_some(){return Err("unfinished native acquisition pins scope".into());}
    let old:Value=row.get(0);let mut changed=false;
    if let Some(b)=bounds{
        checked_bounds(b)?;
        for k in ["article_depth","max_attempts","graph_hops"]{
            if nat(&b[k])?<nat(&old[k])?{return Err("cannot shrink original bounds".into());}
        }
        if b!=&old{
            tx.execute("UPDATE ingest.source_report_campaign_adoption SET bounds=$3 WHERE consumer_ref=$1 AND campaign_ref=$2",
                &[&c,&g,b]).map_err(pg)?;
            changed=true;
        }
    }
    if let Some(seed)=seed{
        let r=tx.query_opt("INSERT INTO ingest.source_report_campaign_route(consumer_ref,campaign_ref,route,depth)
            VALUES($1,$2,$3,0) ON CONFLICT(consumer_ref,campaign_ref,route) DO UPDATE SET depth=0
            WHERE ingest.source_report_campaign_route.depth>0 RETURNING article_key",&[&c,&g,&seed]).map_err(pg)?;
        let n=tx.execute("INSERT INTO ingest.source_report_campaign_origin(consumer_ref,campaign_ref,route,parent_key,witness_ref)
            VALUES($1,$2,$3,'','campaign:seed') ON CONFLICT DO NOTHING",&[&c,&g,&seed]).map_err(pg)?;
        changed|=r.is_some()||n>0;
        if let Some(r)=r{if let Some(k)=r.get::<_,Option<String>>(0){propagate(&mut tx,c,g,vec![(k,0)])?;}}
    }
    let next=if changed{
        tx.query_one("UPDATE ingest.source_report_campaign_adoption SET route_epoch=route_epoch+1
           WHERE consumer_ref=$1 AND campaign_ref=$2 RETURNING route_epoch",&[&c,&g]).map_err(pg)?.get::<_,i64>(0)
    }else{epoch};
    tx.commit().map_err(pg)?;
    Ok(json!({"route_epoch":next,"changed":changed,"candidate_only":true,"proof_payment_created":false}))
}
