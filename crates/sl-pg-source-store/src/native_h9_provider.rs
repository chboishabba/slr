//! Native scoped port of SensibLaw m096/m103/m105/m107/m113/m114 and
//! external_demand_runtime_store.py. Original physical request is the lease
//! and completion authority. No transaction spans provider execution.
use crate::DatabaseConfig;
use postgres::{Client,NoTls,Transaction,IsolationLevel};
use serde::{Serialize,Deserialize};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};

fn pg(e:postgres::Error)->String{format!("{e:?}")}
fn bound(tx:&mut Transaction<'_>)->Result<(),String>{
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)
}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct NativeH9Request{
    pub request_id:i64,pub kind:i16,pub label:Option<String>,pub subject:Option<i64>,
    pub property:Option<i64>,pub axis:Option<i16>,pub revision:i64,pub floor:Option<i64>,
}
#[derive(Clone,Debug,PartialEq,Eq,PartialOrd,Ord,Serialize,Deserialize)]
pub enum NativeH9Value{Entity(i64),Numeric(i64)}
#[derive(Clone,Debug)]
pub struct NativeH9Product{
    pub values:Vec<NativeH9Value>,pub source_ref:String,pub source_epoch:Option<i64>,
    pub provider_revision:Option<i64>,pub raw:Vec<u8>,pub provider_calls:u32,
}
fn current_scope(tx:&mut Transaction<'_>,c:&str,revision:&str,scopes:&Value)->Result<bool,String>{
    for pair in scopes.as_array().ok_or("invalid observer scopes")?{
        let q=pair[0].as_str().ok_or("missing query")?;
        let p=pair[1].as_str().ok_or("missing policy")?;
        match crate::generic_source_content_store::check_scoped_source_selection_tx(tx,c,q,p,revision){
            Ok(())=>return Ok(true),
            Err(e) if e=="guarded query source selection no longer current"=>(),
            Err(e)=>return Err(e),
        }
    }
    Ok(false)
}
// Shared physical requests may serve many consumers. Only nominate a request
// through an actual current registered interval in the selected operation.
// A discovery may serve the first phase of an explicit property need.
fn scoped_rows(tx:&mut Transaction<'_>,c:&str,revision:&str,parser:&str,after:i64,exact:Option<i64>)
    ->Result<Vec<postgres::Row>,String>{
    tx.query("SELECT req.request_id,req.request_kind,label.symbol_text,subject.provider_numeric_id,
        req.provider_property_numeric_id,req.axis_kind,req.request_revision,req.minimum_source_epoch,
        i.source_revision_ref,jsonb_agg(DISTINCT jsonb_build_array(i.query_ref,i.policy_ref)),
        req.request_state
      FROM execution.slr_native_consumer_source_interval i
      JOIN ingest.generic_source_revision gs ON gs.source_revision_ref=i.source_revision_ref
      JOIN execution.semantic_parser_source ps ON ps.run_ref=i.run_ref AND ps.document_ref=i.document_ref
      JOIN execution.semantic_pnf_demand d ON d.demand_id=i.demand_id
      JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id AND r.run_ref=i.run_ref AND r.document_ref=i.document_ref
      JOIN execution.semantic_pnf_external_request_active_member_v1 m ON m.demand_id=i.demand_id
        AND m.consumer_ref=i.consumer_ref AND m.query_ref=i.query_ref AND m.policy_ref=i.policy_ref
      JOIN execution.semantic_pnf_external_request req USING(request_id)
      LEFT JOIN execution.semantic_symbol label ON label.symbol_id=req.label_symbol_id
      LEFT JOIN execution.semantic_pnf_world_entity_numeric subject ON subject.world_entity_id=req.world_entity_id AND subject.provider_id=req.provider_id
      JOIN execution.semantic_pnf_consumer_horizon_work_queue h9 ON h9.demand_id=i.demand_id AND h9.consumer_ref=i.consumer_ref
        AND h9.query_ref=i.query_ref AND h9.policy_ref=i.policy_ref AND h9.horizon=9 AND h9.work_state=1
      WHERE i.consumer_ref=$1 AND i.source_revision_ref=$2 AND i.parser_run_ref=$3
        AND gs.document_ref=i.document_ref AND gs.content_digest_ref='sha256:'||i.source_sha256
        AND encode(ps.content_sha256,'hex')=i.source_sha256
        AND req.provider_id=1 AND req.request_kind IN(1,2)
        AND (($5::bigint IS NOT NULL AND req.request_id=$5) OR ($5 IS NULL AND req.request_id>$4 AND
          (req.request_state IN(1,2,3,6) OR (req.request_state=4 AND req.lease_expires_at<CURRENT_TIMESTAMP))))
        AND EXISTS(SELECT 1 FROM execution.semantic_pnf_consumer_horizon_work_queue h6
          WHERE h6.demand_id=i.demand_id AND h6.consumer_ref=i.consumer_ref AND h6.query_ref=i.query_ref
            AND h6.policy_ref=i.policy_ref AND h6.horizon=6 AND h6.work_state=2)
        AND NOT execution.numeric_pnf_consumer_stop_at_horizon(i.demand_id,i.consumer_ref,i.query_ref,i.policy_ref,6::smallint)
        AND EXISTS(SELECT 1 FROM execution.semantic_pnf_consumer_external_need n WHERE n.demand_id=m.demand_id
          AND n.consumer_ref=m.consumer_ref AND n.query_ref=m.query_ref AND n.policy_ref=m.policy_ref AND n.need_kind=m.need_kind
          AND n.provider_id=req.provider_id AND n.need_revision=req.request_revision AND n.active
          AND n.label_symbol_id=req.label_symbol_id AND n.anchor_object_id IS NOT NULL
          AND EXISTS(SELECT 1 FROM execution.semantic_pnf_h9_preferred_entity_anchor_v1 a
            WHERE a.demand_id=n.demand_id AND a.source_object_id=n.anchor_object_id
              AND a.label_symbol_id=n.label_symbol_id)
          AND (req.request_kind=1 OR (n.need_kind=2 AND n.axis_kind=req.axis_kind
            AND n.provider_property_numeric_id=req.provider_property_numeric_id)))
      GROUP BY req.request_id,label.symbol_text,subject.provider_numeric_id,i.source_revision_ref
      ORDER BY req.request_id LIMIT 33",&[&c,&revision,&parser,&after,&exact]).map_err(pg)
}
fn request(r:&postgres::Row)->NativeH9Request{NativeH9Request{
    request_id:r.get(0),kind:r.get(1),label:r.get(2),subject:r.get(3),
    property:r.get(4),axis:r.get(5),revision:r.get(6),floor:r.get(7)
}}
fn validate(q:&NativeH9Request,p:&NativeH9Product)->Result<(),String>{
    if p.values.is_empty()||p.values.len()>256||p.raw.is_empty()||p.raw.len()>64*1024*1024
       ||p.source_ref.trim().is_empty()||p.source_ref.len()>4096
       ||p.source_epoch.is_some_and(|x|x<=0)||p.provider_revision.is_some_and(|x|x<=0)
       ||q.floor.is_some_and(|x|p.source_epoch.map_or(true,|y|y<x))
       ||p.values.iter().collect::<std::collections::BTreeSet<_>>().len()!=p.values.len()
       ||p.values.iter().any(|v|matches!(v,NativeH9Value::Entity(x) if *x<=0))
       ||(q.kind==1&&(p.values.len()>8||p.values.iter().any(|v|!matches!(v,NativeH9Value::Entity(_)))))
       ||!matches!(q.kind,1|2){
        return Err("held_unsupported_empty_or_stale_provider_image".into());
    }
    Ok(())
}
// Same byte recipe as original WikidataLateProvider._external_evidence,
// including acquisition provenance (not consumer-local ids).
fn fact_digest(q:i64,p:i64,v:&NativeH9Value,rev:Option<i64>,source:&str,epoch:Option<i64>)->Vec<u8>{
    let (kind,entity,numeric)=match v{
        NativeH9Value::Entity(x)=>("1",x.to_string(),String::new()),
        NativeH9Value::Numeric(x)=>("3",String::new(),x.to_string()),
    };
    let parts=["wikidata-fact-v3".into(),q.to_string(),p.to_string(),kind.into(),entity,
        String::new(),numeric,rev.map(|x|x.to_string()).unwrap_or_default(),source.into(),
        epoch.map(|x|x.to_string()).unwrap_or_default()];
    Sha256::digest(parts.join("\0").as_bytes()).to_vec()
}
/// One provider unit. Cursor is only a page coordinate; interrupted lease
/// recovery remains in the original physical request table.
pub fn execute_scoped_native_h9<F>(db:&DatabaseConfig,c:&str,g:&str,op:&str,after:i64,
    worker:&str,fetch:F)->Result<Value,String>
where F:FnOnce(&NativeH9Request)->Result<NativeH9Product,String>{
    execute_native_h9_bound(db,c,g,op,None,after,worker,fetch)
}
pub fn execute_native_h9_source<F>(db:&DatabaseConfig,c:&str,revision:&str,parser:&str,after:i64,
    worker:&str,fetch:F)->Result<Value,String>
where F:FnOnce(&NativeH9Request)->Result<NativeH9Product,String>{
    execute_native_h9_bound(db,c,"","",Some((revision,parser)),after,worker,fetch)
}
fn execute_native_h9_bound<F>(db:&DatabaseConfig,c:&str,g:&str,op:&str,direct:Option<(&str,&str)>,after:i64,
    worker:&str,fetch:F)->Result<Value,String>
where F:FnOnce(&NativeH9Request)->Result<NativeH9Product,String>{
    if after<0||worker.is_empty()||worker.len()>200{return Err("invalid H9 work unit".into());}
    let mut client=Client::connect(db.database_url(),NoTls).map_err(pg)?;
    let mut tx=client.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(pg)?;bound(&mut tx)?;
    let installed:bool=tx.query_one("SELECT to_regclass('execution.slr_native_consumer_source_interval') IS NOT NULL
      AND to_regclass('execution.semantic_pnf_external_request_active_member_v1') IS NOT NULL",&[]).map_err(pg)?.get(0);
    if !installed{return Ok(json!({"status":"held_missing_original_h9_owner","next_after":null}));}
    let (revision,parser)=crate::numeric_pnf_identity_audit::registered_source_scope_tx(&mut tx,c,g,op,direct)?;
    let rows=scoped_rows(&mut tx,c,&revision,&parser,after,None)?;let count=rows.len();
    let mut chosen=None;let mut last=after;
    for (index,row) in rows.into_iter().take(32).enumerate(){
        let q=request(&row);last=q.request_id;
        let source:String=row.get(8);let scopes:Value=row.get(9);
        if !current_scope(&mut tx,c,&source,&scopes)?{continue;}
        let locked=tx.query_opt("SELECT label_symbol_id,world_entity_id FROM execution.semantic_pnf_external_request
          WHERE request_id=$1 AND request_revision=$2 AND minimum_source_epoch IS NOT DISTINCT FROM $3
            AND (request_state IN(1,2,3,6) OR (request_state=4 AND lease_expires_at<CURRENT_TIMESTAMP))
          FOR UPDATE SKIP LOCKED",&[&q.request_id,&q.revision,&q.floor]).map_err(pg)?;
        let Some(locked)=locked else{continue;};
        let label:Option<i64>=locked.get(0);let world:Option<i64>=locked.get(1);
        // Re-probe the original typed cache after taking the request lock.
        let cached:bool=tx.query_one("SELECT CASE WHEN $1::smallint=1 THEN EXISTS(
          SELECT 1 FROM execution.semantic_pnf_label_world_candidate a
          JOIN execution.semantic_pnf_world_entity_numeric e USING(world_entity_id)
          WHERE a.label_symbol_id=$2 AND e.provider_id=1 AND ($5::bigint IS NULL OR a.source_epoch >= $5))
          ELSE EXISTS(SELECT 1 FROM execution.semantic_pnf_external_evidence e
          WHERE e.provider_id=1 AND e.subject_world_entity_id=$3 AND e.provider_property_numeric_id=$4
            AND ($5 IS NULL OR e.source_epoch >= $5)) END",
          &[&q.kind,&label,&world,&q.property,&q.floor]).map_err(pg)?.get(0);
        let next=if index+1<count{Some(q.request_id.to_string())}else{None};
        if cached{
            let done:bool=tx.query_one("SELECT execution.complete_numeric_pnf_external_request($1,$2)",
              &[&q.request_id,&q.floor]).map_err(pg)?.get(0);
            tx.commit().map_err(pg)?;
            return Ok(json!({"status":"h9_cache_reopened","request":q,"request_completed":done,
              "provider_calls":0,"next_after":next,"h9_processed":false}));
        }
        // A stale state-2 marker is not evidence. Reprobe above, then lease
        // exactly the same request if no compatible retained image exists.
        let changed=tx.execute("UPDATE execution.semantic_pnf_external_request SET request_state=4,lease_owner=$2,
          lease_expires_at=CURRENT_TIMESTAMP+interval '120 seconds',attempt_count=attempt_count+1,updated_at=CURRENT_TIMESTAMP
          WHERE request_id=$1",&[&q.request_id,&worker]).map_err(pg)?;
        if changed!=1{return Err("lost H9 lease".into());}
        chosen=Some((q,next));break;
    }
    let Some((q,next))=chosen else{tx.rollback().map_err(pg)?;return Ok(json!({
       "status":"held_or_no_scoped_h9_request","next_after":if count>32{Some(last.to_string())}else{None},
       "h9_processed":false}));};
    tx.commit().map_err(pg)?;
    let product=fetch(&q).and_then(|p|{validate(&q,&p)?;Ok(p)});
    let mut tx=client.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(pg)?;bound(&mut tx)?;
    let lock=tx.query_opt("SELECT label_symbol_id,world_entity_id FROM execution.semantic_pnf_external_request
      WHERE request_id=$1 AND request_state=4 AND lease_owner=$2 AND lease_expires_at>CURRENT_TIMESTAMP
      FOR UPDATE",&[&q.request_id,&worker]).map_err(pg)?;
    let Some(lock)=lock else{tx.rollback().map_err(pg)?;return Ok(json!({"status":"held_stale_h9_lease",
      "request":q,"next_after":next,"h9_processed":false}));};
    let scope=crate::numeric_pnf_identity_audit::registered_source_scope_tx(&mut tx,c,g,op,direct)?;
    if scope!=(revision.clone(),parser.clone()){return Err("changed H9 source scope".into());}
    let rows=scoped_rows(&mut tx,c,&revision,&parser,0,Some(q.request_id))?;
    let still_current=if let Some(row)=rows.first(){
        request(row)==q&&current_scope(&mut tx,c,&row.get::<_,String>(8),&row.get::<_,Value>(9))?
    }else{false};
    if !still_current{
        tx.execute("UPDATE execution.semantic_pnf_external_request SET request_state=CASE WHEN EXISTS(
          SELECT 1 FROM execution.semantic_pnf_external_request_active_member_v1 m WHERE m.request_id=$1)
          THEN 1 ELSE 8 END,lease_owner=NULL,lease_expires_at=NULL,updated_at=CURRENT_TIMESTAMP WHERE request_id=$1",&[&q.request_id]).map_err(pg)?;
        tx.commit().map_err(pg)?;
        return Ok(json!({"status":"held_h9_observer_or_freshness_changed","request":q,"next_after":next,"h9_processed":false}));
    }
    let p=match product{Ok(p)=>p,Err(e)=>{
        let reason:String=e.chars().take(512).collect();
        tx.query_one("SELECT execution.fail_numeric_pnf_external_request($1,$2)",&[&q.request_id,&reason]).map_err(pg)?;
        tx.commit().map_err(pg)?;
        return Ok(json!({"status":"held_h9_provider_result","reason":reason,"request":q,"next_after":next,"h9_processed":false}));
    }};
    let digest=crate::source_report_campaign_import::put_bytes(&mut tx,c,&p.raw)?;
    let source=format!("{}:sha256:{}",p.source_ref,digest);
    let label:Option<i64>=lock.get(0);let subject:Option<i64>=lock.get(1);
    let ids=p.values.iter().filter_map(|v|match v{NativeH9Value::Entity(x)=>Some(*x),_=>None}).collect::<Vec<_>>();
    tx.execute("INSERT INTO execution.semantic_pnf_world_entity_numeric(provider_id,provider_numeric_id)
      SELECT 1,qid FROM unnest($1::bigint[]) a(qid) ORDER BY qid ON CONFLICT(provider_id,provider_numeric_id) DO NOTHING",&[&ids]).map_err(pg)?;
    let rows=tx.query("SELECT provider_numeric_id,world_entity_id FROM execution.semantic_pnf_world_entity_numeric
      WHERE provider_id=1 AND provider_numeric_id=ANY($1::bigint[])",&[&ids]).map_err(pg)?;
    let worlds:std::collections::BTreeMap<i64,i64>=rows.iter().map(|r|(r.get(0),r.get(1))).collect();
    if worlds.len()!=ids.len(){return Err("incomplete H9 world coordinate inverse".into());}
    for (ordinal,value) in p.values.iter().enumerate(){
        let world=match value{NativeH9Value::Entity(x)=>Some(*worlds.get(x).ok_or("missing world coordinate")?),_=>None};
        if q.kind==1{
            let label=label.ok_or("missing discovery label")?;let rank=ordinal as i32;
            let ok:bool=tx.query_one("SELECT execution.upsert_numeric_pnf_label_world_candidate($1,$2,$3,$4,$5,$6)",
              &[&label,&world.ok_or("missing candidate")?,&rank,&q.revision,&p.source_epoch,&source]).map_err(pg)?.get(0);
            if !ok{return Err("original discovery projection refused".into());}
        }else{
            let qid=q.subject.ok_or("missing provider subject")?;let pid=q.property.ok_or("missing provider property")?;
            let kind:i16=if world.is_some(){1}else{3};let number=match value{NativeH9Value::Numeric(x)=>Some(*x),_=>None};
            let no_symbol:Option<i64>=None;
            let digest=fact_digest(qid,pid,value,p.provider_revision,&source,p.source_epoch);
            let id:i64=tx.query_one("SELECT execution.record_numeric_pnf_external_evidence($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
              &[&q.request_id,&digest,&subject.ok_or("missing local subject")?,&pid,&q.axis,&kind,&world,
                &no_symbol,&number,&p.provider_revision,&source]).map_err(pg)?.get(0);
            if let Some(epoch)=p.source_epoch{
                let ok:bool=tx.query_one("SELECT execution.set_numeric_pnf_external_evidence_source_epoch($1,$2)",&[&id,&epoch]).map_err(pg)?.get(0);
                if !ok{return Err("original evidence epoch refused".into());}
            }
        }
    }
    let done:bool=tx.query_one("SELECT execution.complete_numeric_pnf_external_request($1,$2)",
      &[&q.request_id,&q.floor]).map_err(pg)?.get(0);
    if !done{return Err("original H9 completion refused".into());}
    tx.commit().map_err(pg)?;
    Ok(json!({"status":"native_h9_provider_completed","request":q,"request_completed":true,
      "provider_calls":p.provider_calls,"source_ref":source,"value_count":p.values.len(),"next_after":next,
      "identity_paid":false,"h9_processed":false}))
}
#[cfg(test)]
#[test]
fn provider_image_refuses_stale_duplicate_and_nonentity_discovery(){
    let q=NativeH9Request{request_id:1,kind:1,label:Some("label".into()),subject:None,property:None,axis:None,revision:1,floor:Some(10)};
    let mut p=NativeH9Product{values:vec![NativeH9Value::Entity(2)],source_ref:"fixture".into(),source_epoch:Some(9),
        provider_revision:None,raw:vec![1],provider_calls:0};
    assert!(validate(&q,&p).is_err());p.source_epoch=Some(10);assert!(validate(&q,&p).is_ok());
    p.values.push(NativeH9Value::Entity(2));assert!(validate(&q,&p).is_err());
    p.values=vec![NativeH9Value::Numeric(2)];assert!(validate(&q,&p).is_err());
}
