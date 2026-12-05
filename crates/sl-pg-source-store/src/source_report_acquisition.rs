//! Fenced candidate acquisition lifecycle in the existing source-report owner.
//! Provider I/O is outside the transaction; exactly-once network execution is
//! not claimed. A committed outcome can be recovered without a provider call.
use crate::DatabaseConfig;
use postgres::{Client,NoTls,IsolationLevel,Transaction};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};

pub(crate) const DDL:&str=r#"
CREATE TABLE IF NOT EXISTS ingest.source_report_acquisition(
 consumer_ref text NOT NULL,campaign_ref text NOT NULL,operation_ref text NOT NULL,
 expected_sequence bigint NOT NULL CHECK(expected_sequence>=0),expected_head_ref text NOT NULL,
 route text NOT NULL,selection_ref text NOT NULL,selection_bytes bytea NOT NULL,
 fence bigint NOT NULL CHECK(fence>0),lease_until timestamptz NOT NULL,
 outcome jsonb,outcome_ref text,published_step_ref text,
 PRIMARY KEY(consumer_ref,campaign_ref,operation_ref),
 FOREIGN KEY(consumer_ref,campaign_ref) REFERENCES ingest.source_report_campaign_head(consumer_ref,campaign_ref),
 CHECK((outcome IS NULL)=(outcome_ref IS NULL)));
ALTER TABLE ingest.source_report_acquisition ADD COLUMN IF NOT EXISTS published_step_ref text;
CREATE UNIQUE INDEX IF NOT EXISTS source_report_acquisition_one_unfinished
 ON ingest.source_report_acquisition(consumer_ref,campaign_ref)
 WHERE outcome IS NULL OR (outcome->'result' ? 'Ok' AND published_step_ref IS NULL);
CREATE UNIQUE INDEX IF NOT EXISTS source_report_acquisition_one_pending
 ON ingest.source_report_acquisition(consumer_ref,campaign_ref) WHERE outcome IS NULL;
CREATE INDEX IF NOT EXISTS source_report_acquisition_route_idx
 ON ingest.source_report_acquisition(consumer_ref,campaign_ref,route);
CREATE OR REPLACE FUNCTION ingest.guard_source_report_acquisition() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='UPDATE' THEN
  IF OLD.outcome IS NOT NULL AND OLD.outcome->'result' ? 'Ok'
     AND OLD.published_step_ref IS NULL AND NEW.published_step_ref IS NOT NULL
     AND (to_jsonb(OLD)-'published_step_ref')=(to_jsonb(NEW)-'published_step_ref')
     AND EXISTS(SELECT 1 FROM ingest.source_report_campaign_step s
       WHERE s.consumer_ref=OLD.consumer_ref AND s.campaign_ref=OLD.campaign_ref
       AND s.operation_ref=OLD.operation_ref AND s.step_ref=NEW.published_step_ref
       AND s.active_route=OLD.route AND s.selection_ref=OLD.selection_ref
       AND s.sequence=OLD.expected_sequence+1 AND s.prior_ref=OLD.expected_head_ref)
  THEN RETURN NEW; END IF;
  IF OLD.outcome IS NULL AND
    (to_jsonb(OLD)-ARRAY['fence','lease_until','outcome','outcome_ref'])=
    (to_jsonb(NEW)-ARRAY['fence','lease_until','outcome','outcome_ref']) AND
    ((NEW.outcome IS NULL AND NEW.fence=OLD.fence+1 AND OLD.lease_until<=clock_timestamp() AND NEW.lease_until>clock_timestamp())
     OR (NEW.outcome IS NOT NULL AND NEW.fence=OLD.fence AND NEW.lease_until=OLD.lease_until AND OLD.lease_until>clock_timestamp()))
  THEN RETURN NEW; END IF;
 END IF;
 RAISE EXCEPTION 'invalid acquisition lifecycle mutation';
END;
$$;
DO $$
BEGIN
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid='ingest.source_report_acquisition'::regclass AND tgname='guard_source_report_acquisition') THEN
 CREATE TRIGGER guard_source_report_acquisition BEFORE UPDATE OR DELETE ON ingest.source_report_acquisition
 FOR EACH ROW EXECUTE FUNCTION ingest.guard_source_report_acquisition();
 END IF;
END;
$$;
"#;
fn pg(e:postgres::Error)->String{format!("{e:?}")}
fn hash(bytes:&[u8])->String{format!("{:x}",Sha256::digest(bytes))}
fn digest(v:&Value)->Result<String,String>{Ok(hash(&serde_json::to_vec(v).map_err(|e|e.to_string())?))}
fn field<'a>(v:&'a Value,k:&str)->Result<&'a str,String>{
    v[k].as_str().filter(|s|!s.trim().is_empty()).ok_or_else(||format!("missing {k}"))
}
fn check_selection(consumer:&str,bytes:&[u8])->Result<(String,String),String>{
    let v:Value=serde_json::from_slice(bytes).map_err(|e|e.to_string())?;
    if v["schema"]!="slr.recursive-route-selection.v2"||v["consumer_ref"]!=consumer
        ||v["candidate_only"]!=true||v["proof_payment_created"]!=false{
        return Err("foreign original candidate selection".into());}
    let route=field(&v["selection"],"route")?.to_owned();
    let depth=v["selection"]["depth"].as_u64().ok_or("missing selection depth")?;
    if v["bounds"]["article_depth"].as_u64().map_or(true,|n|depth>n)
        ||!v["origin_witnesses"].as_array().is_some_and(|a|!a.is_empty()){
        return Err("selection outside original breadth contract".into());}
    Ok((route,hash(bytes)))
}
fn lock_head(tx:&mut Transaction<'_>,consumer:&str,campaign:&str)->Result<(i64,String),String>{
    let row=tx.query_opt("SELECT sequence,head_ref FROM ingest.source_report_campaign_head
        WHERE consumer_ref=$1 AND campaign_ref=$2 FOR UPDATE",&[&consumer,&campaign]).map_err(pg)?
        .ok_or("unknown campaign publication scope")?;
    Ok((row.get(0),row.get(1)))
}
/// Called only from the sealed baseline adoption transaction, after exact
/// historical outcome and packet membership have been checked. No new attempt.
pub(crate) fn adopt_acquired_on_tx(tx:&mut Transaction<'_>,c:&str,g:&str,head:&str,
    selection:&Value,packet:&Value)->Result<Value,String>{
    let bytes=serde_json::to_vec(selection).map_err(|e|e.to_string())?;
    let (route,sel)=check_selection(c,&bytes)?;
    if selection["historical_continuation"]["manifest_ref"].as_str().is_none()
        ||packet["receipt"]["candidate_route"]!=route{return Err("foreign historical continuation".into());}
    let op=digest(&json!(["slr.candidate-acquisition.v1",c,g,0,head,sel]))?;
    let outcome=json!({"schema":"slr.native-candidate-acquisition-outcome.v1","route":route,
        "selection_ref":sel,"result":{"Ok":packet},"candidate_only":true,"proof_payment_created":false});
    let outcome_ref=digest(&outcome)?;
    tx.execute("INSERT INTO ingest.source_report_acquisition
        (consumer_ref,campaign_ref,operation_ref,expected_sequence,expected_head_ref,route,selection_ref,
         selection_bytes,fence,lease_until,outcome,outcome_ref)
         VALUES($1,$2,$3,0,$4,$5,$6,$7,1,clock_timestamp(),$8,$9)",
        &[&c,&g,&op,&head,&route,&sel,&bytes,&outcome,&outcome_ref]).map_err(pg)?;
    Ok(json!({"operation_ref":op,"route":route,"selection_ref":sel,"outcome_ref":outcome_ref,
        "provider_called":false,"additional_attempts":0,"source_publication_paid":false}))
}

/// Inspect the original historical operation without moving its current
/// head, fence or publication. The sealed manifest pins its identity.
pub(crate) fn inspect_adopted_acquisition_on_tx(tx:&mut Transaction<'_>,c:&str,g:&str,manifest:&str,route:&str,state:&str)
    ->Result<Value,String>{
    let row=tx.query_one("SELECT operation_ref,expected_sequence,expected_head_ref,selection_ref,selection_bytes,
        outcome,outcome_ref,published_step_ref FROM ingest.source_report_acquisition
        WHERE consumer_ref=$1 AND campaign_ref=$2 AND expected_sequence=0 AND route=$3",
        &[&c,&g,&route]).map_err(pg)?;
    let op:String=row.get(0);let seq:i64=row.get(1);let head:String=row.get(2);let sel:String=row.get(3);
    let bytes:Vec<u8>=row.try_get(4).map_err(pg)?;
    let v:Value=serde_json::from_slice(&bytes).map_err(|e|e.to_string())?;
    let outcome:Value=row.get::<_,Option<Value>>(5).ok_or("missing historical outcome")?;
    let sha:String=row.get::<_,Option<String>>(6).ok_or("missing historical outcome digest")?;
    if check_selection(c,&bytes)?!=(route.to_owned(),sel.clone())
        ||digest(&json!(["slr.candidate-acquisition.v1",c,g,seq,head,sel]))?!=op
        ||digest(&outcome)?!=sha||outcome["route"]!=route||outcome["selection_ref"]!=sel
        ||v["historical_continuation"]["manifest_ref"]!=manifest
        ||v["historical_continuation"]["original_state_sha256"]!=state
        ||outcome["result"]["Ok"]["receipt"]["candidate_route"]!=route{
        return Err("historical acquisition replay mismatch".into());
    }
    let packet_sha=field(&v["historical_continuation"],"packet_sha256")?;
    let archived=crate::source_report_campaign_import::read_bytes(tx,c,packet_sha)?;
    let packet:Value=serde_json::from_slice(&archived).map_err(|e|e.to_string())?;
    if outcome["result"]["Ok"]!=packet{return Err("changed historical acquisition packet".into());}
    let published:Option<String>=row.get(7);
    Ok(json!({"operation_ref":op,"route":route,"selection_ref":sel,"outcome_ref":sha,
        "published_step_ref":published,"provider_called":false,"additional_attempts":0,"source_publication_paid":published.is_some()}))
}

/// Same selection + head identifies the operation. A live lease is not stolen.
/// Expired leases can resume with a new fence. A committed result is returned
/// before checking the live head, and never replaced.
pub fn reserve_native_candidate_acquisition(config:&DatabaseConfig,consumer:&str,campaign:&str,
    sequence:i64,head:&str,selection_bytes:&[u8],lease_seconds:i64)->Result<Value,String>{
    if sequence<0||[consumer,campaign,head].iter().any(|s|s.trim().is_empty())
      ||!(1..=90).contains(&lease_seconds){return Err("invalid acquisition scope/lease".into());}
    let (route,selection)=check_selection(consumer,selection_bytes)?;
    let op=digest(&json!(["slr.candidate-acquisition.v1",consumer,campaign,sequence,head,selection]))?;
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    let current=lock_head(&mut tx,consumer,campaign)?;
    let old=tx.query_opt("SELECT expected_sequence,expected_head_ref,route,selection_ref,selection_bytes,fence,
      lease_until>clock_timestamp(),outcome,outcome_ref FROM ingest.source_report_acquisition
      WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3",&[&consumer,&campaign,&op]).map_err(pg)?;
    let mut fence=1_i64;
    let mut replay=None;
    if let Some(r)=old{
        if r.get::<_,i64>(0)!=sequence||r.get::<_,String>(1)!=head||r.get::<_,String>(2)!=route
           ||r.get::<_,String>(3)!=selection||r.get::<_,Vec<u8>>(4)!=selection_bytes{
            return Err("changed original acquisition operation".into());}
        fence=r.get(5);
        let outcome:Option<Value>=r.get(7);
        if let Some(v)=outcome{
            if r.get::<_,Option<String>>(8).as_deref()!=Some(digest(&v)?.as_str()){
                return Err("acquisition outcome digest mismatch".into());}
            replay=Some(v);
        }else{
            if current!=(sequence,head.to_owned()){return Err("stale acquisition checkpoint".into());}
            if r.get::<_,bool>(6){return Err("acquisition lease still live".into());}
            fence=fence.checked_add(1).ok_or("acquisition fence overflow")?;
            if tx.execute("UPDATE ingest.source_report_acquisition SET fence=$4,
              lease_until=clock_timestamp()+$5::bigint*interval '1 second'
              WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 AND outcome IS NULL",
              &[&consumer,&campaign,&op,&fence,&lease_seconds]).map_err(pg)?!=1{return Err("lost acquisition lease".into());}
        }
    }else{
        if current!=(sequence,head.to_owned()){return Err("stale acquisition checkpoint".into());}
        let selection_value:Value=serde_json::from_slice(selection_bytes).map_err(|e|e.to_string())?;
        if selection_value.get("historical_continuation").is_some(){
            return Err("historical continuation must originate in sealed adoption".into());
        }
        crate::source_report_route_index::verify_route_reservation_on_tx(&mut tx,consumer,campaign,&route,&selection_value)?;
        // Unique pending slot also prevents a different selection from
        // bypassing the original operation after timeout.
        tx.execute("INSERT INTO ingest.source_report_acquisition
          (consumer_ref,campaign_ref,operation_ref,expected_sequence,expected_head_ref,route,selection_ref,selection_bytes,fence,lease_until)
          VALUES($1,$2,$3,$4,$5,$6,$7,$8,1,clock_timestamp()+$9::bigint*interval '1 second')",
          &[&consumer,&campaign,&op,&sequence,&head,&route,&selection,&selection_bytes,&lease_seconds]).map_err(pg)?;
    }
    let result=json!({"schema":"slr.native-candidate-acquisition-reservation.v1","consumer_ref":consumer,"campaign_ref":campaign,
        "operation_ref":op,"route":route,"selection_ref":selection,"expected_sequence":sequence,"expected_head_ref":head,
        "fence":fence,"committed_outcome":replay,"provider_call_required":replay.is_none(),"candidate_only":true,
        "proof_payment_created":false});
    tx.commit().map_err(pg)?;Ok(result)
}

/// Optional strict lifecycle binding used by source publication. The original
/// source owner already checked parser/PNF; this only checks the acquired
/// original article identity and pinned predecessor/selection, not truth.
pub(crate) fn verify_acquisition_on_tx(tx:&mut Transaction<'_>,consumer:&str,revision:&str,request:&Value)->Result<(),String>{
    let campaign=field(request,"campaign_ref")?;
    let operation=field(request,"acquisition_operation_ref")?;
    if request["operation_ref"]!=operation{return Err("source step must retain acquisition operation identity".into());}
    let r=tx.query_opt("SELECT a.expected_sequence,a.expected_head_ref,a.route,a.selection_ref,a.outcome,a.outcome_ref,g.source_ref
        FROM ingest.source_report_acquisition a JOIN ingest.generic_source_revision g ON g.source_revision_ref=$4
        WHERE a.consumer_ref=$1 AND a.campaign_ref=$2 AND a.operation_ref=$3",
        &[&consumer,&campaign,&operation,&revision]).map_err(pg)?.ok_or("unknown acquired source operation")?;
    let outcome:Value=r.get::<_,Option<Value>>(4).ok_or("acquisition outcome not committed")?;
    if request["expected_sequence"]!=r.get::<_,i64>(0)||request["expected_head_ref"]!=r.get::<_,String>(1)
        ||request["active_route"]!=r.get::<_,String>(2)||request["selection_ref"]!=r.get::<_,String>(3)
        ||r.get::<_,Option<String>>(5).as_deref()!=Some(digest(&outcome)?.as_str())
        ||outcome["result"]["Ok"]["receipt"]["original_revision_ref"]!=r.get::<_,String>(6){
        return Err("foreign acquisition/source publication binding".into());
    }
    Ok(())
}

pub(crate) fn mark_acquisition_published_on_tx(tx:&mut Transaction<'_>,consumer:&str,request:&Value,step:&Value)
    ->Result<(),String>{
    let campaign=field(request,"campaign_ref")?;
    let op=field(request,"acquisition_operation_ref")?;
    let step_ref=field(step,"step_ref")?;
    let row=tx.query_one("SELECT published_step_ref FROM ingest.source_report_acquisition
      WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 FOR UPDATE",&[&consumer,&campaign,&op]).map_err(pg)?;
    if let Some(old)=row.get::<_,Option<String>>(0){
        if old!=step_ref{return Err("changed acquisition publication receipt".into());}
    }else if tx.execute("UPDATE ingest.source_report_acquisition SET published_step_ref=$4
        WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 AND published_step_ref IS NULL",
        &[&consumer,&campaign,&op,&step_ref]).map_err(pg)?!=1{
        return Err("lost acquisition publication slot".into());
    }
    Ok(())
}

/// A compatibility step cannot skip an outstanding native reservation or
/// acquired-but-unpublished packet.
pub(crate) fn guard_legacy_campaign_step(tx:&mut Transaction<'_>,consumer:&str,request:&Value)->Result<(),String>{
    let campaign=field(request,"campaign_ref")?;
    // Same lock order as reservation, and same head lock as source CAS.
    lock_head(tx,consumer,campaign)?;
    if tx.query_opt("SELECT operation_ref FROM ingest.source_report_acquisition
        WHERE consumer_ref=$1 AND campaign_ref=$2
        AND (outcome IS NULL OR (outcome->'result' ? 'Ok' AND published_step_ref IS NULL)) LIMIT 1",
        &[&consumer,&campaign]).map_err(pg)?.is_some(){
        return Err("native acquisition must be bound to source publication".into());
    }
    Ok(())
}

/// Exact read-only recovery, including historical local outcomes. No lease
/// creation or provider call when an already-attempted local route is inspected.
pub fn reopen_native_candidate_acquisition(config:&DatabaseConfig,consumer:&str,campaign:&str,
    sequence:i64,head:&str,selection_bytes:&[u8])->Result<Value,String>{
    let (route,selection)=check_selection(consumer,selection_bytes)?;
    let op=digest(&json!(["slr.candidate-acquisition.v1",consumer,campaign,sequence,head,selection]))?;
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let r=tx.query_opt("SELECT expected_sequence,expected_head_ref,route,selection_ref,selection_bytes,fence,
        outcome,outcome_ref,published_step_ref FROM ingest.source_report_acquisition
        WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3",&[&consumer,&campaign,&op]).map_err(pg)?
        .ok_or("unknown original acquisition operation")?;
    if r.get::<_,i64>(0)!=sequence||r.get::<_,String>(1)!=head||r.get::<_,String>(2)!=route
        ||r.get::<_,String>(3)!=selection||r.get::<_,Vec<u8>>(4)!=selection_bytes{
        return Err("changed original acquisition operation".into());
    }
    let outcome:Value=r.get::<_,Option<Value>>(6).ok_or("acquisition outcome not committed")?;
    if r.get::<_,Option<String>>(7).as_deref()!=Some(digest(&outcome)?.as_str()){
        return Err("acquisition outcome digest mismatch".into());
    }
    let result=json!({"operation_ref":op,"fence":r.get::<_,i64>(5),"committed_outcome":outcome,
        "provider_call_required":false,"published_step_ref":r.get::<_,Option<String>>(8),"candidate_only":true});
    tx.rollback().map_err(pg)?;Ok(result)
}

/// Reopen an exact original acquisition without local selection files.
/// The sealed selection and outcome are immutable, including after the
/// source slot is released. Reuse the original full coordinate inverse.
pub fn reopen_native_candidate_acquisition_operation(config:&DatabaseConfig,c:&str,g:&str,op:&str)->Result<Value,String>{
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let row=tx.query_opt("SELECT expected_sequence,expected_head_ref,selection_bytes
       FROM ingest.source_report_acquisition WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3",
       &[&c,&g,&op]).map_err(pg)?.ok_or("unknown original acquisition operation")?;
    let sequence:i64=row.get(0);let head:String=row.get(1);let bytes:Vec<u8>=row.try_get(2).map_err(pg)?;
    tx.rollback().map_err(pg)?;
    let result=reopen_native_candidate_acquisition(config,c,g,sequence,&head,&bytes)?;
    if result["operation_ref"]!=op{return Err("foreign operation inverse".into());}
    Ok(result)
}

/// Outcome is a candidate-only typed Result<ArticlePacket,String> encoded by
/// the existing Rust campaign caller, after ArticlePacket::reopen + stage.
/// This store checks envelope/route/digest, not the original provider parser.
pub fn record_native_candidate_acquisition(config:&DatabaseConfig,consumer:&str,campaign:&str,operation:&str,
    fence:i64,outcome:&Value)->Result<Value,String>{
    if fence<=0||outcome["schema"]!="slr.native-candidate-acquisition-outcome.v1"
        ||outcome["candidate_only"]!=true||outcome["proof_payment_created"]!=false{
        return Err("invalid candidate acquisition outcome".into());}
    let result=outcome["result"].as_object().ok_or("missing typed acquisition result")?;
    if result.len()!=1||!(result.get("Ok").is_some_and(Value::is_object)
        ||result.get("Err").and_then(Value::as_str).is_some_and(|s|!s.is_empty())){
        return Err("invalid typed acquisition result".into());}
    let sha=digest(outcome)?;
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    let current=lock_head(&mut tx,consumer,campaign)?;
    let r=tx.query_opt("SELECT expected_sequence,expected_head_ref,route,selection_ref,fence,lease_until>clock_timestamp(),
        outcome,outcome_ref FROM ingest.source_report_acquisition WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 FOR UPDATE",
        &[&consumer,&campaign,&operation]).map_err(pg)?.ok_or("unknown acquisition operation")?;
    let route:String=r.get(2);let selection:String=r.get(3);
    if outcome["route"]!=route||outcome["selection_ref"]!=selection{return Err("foreign acquisition outcome".into());}
    if let Some(p)=result.get("Ok"){
        if p["receipt"]["candidate_route"]!=route{return Err("foreign article packet route".into());}
    }
    let prior:Option<Value>=r.get(6);let replay=prior.is_some();
    if let Some(p)=prior{
        if p!=*outcome||r.get::<_,Option<String>>(7).as_deref()!=Some(sha.as_str()){
            return Err("changed committed acquisition outcome".into());}
    }else{
        if current!=(r.get::<_,i64>(0),r.get::<_,String>(1))||r.get::<_,i64>(4)!=fence||!r.get::<_,bool>(5){
            return Err("stale acquisition fence or head".into());}
        crate::source_report_route_index::record_route_outcome_on_tx(&mut tx,consumer,campaign,&route,outcome)?;
        if tx.execute("UPDATE ingest.source_report_acquisition SET outcome=$4,outcome_ref=$5
          WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 AND fence=$6 AND outcome IS NULL",
          &[&consumer,&campaign,&operation,outcome,&sha,&fence]).map_err(pg)?!=1{return Err("lost acquisition result fence".into());}
    }
    tx.commit().map_err(pg)?;
    Ok(json!({"operation_ref":operation,"outcome_ref":sha,"exact_replay":replay,"candidate_only":true,
      "proof_payment_created":false,"source_publication_paid":false}))
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn selection_scope_and_digest(){
        let v=json!({"schema":"slr.recursive-route-selection.v2","consumer_ref":"c","candidate_only":true,
            "proof_payment_created":false,"selection":{"route":"r","depth":1},"bounds":{"article_depth":1},
            "origin_witnesses":[{"depth":1}]});
        let bytes=serde_json::to_vec(&v).unwrap();
        assert_eq!(check_selection("c",&bytes).unwrap(),("r".into(),hash(&bytes)));
        assert!(check_selection("foreign",&bytes).is_err());
        let mut bad=v;bad["selection"]["depth"]=json!(2);
        assert!(check_selection("c",&serde_json::to_vec(&bad).unwrap()).is_err());
    }

    #[test]
    #[ignore = "requires installed source-report schema and SLR_GRAPH_TEST_SOURCE_REVISION"]
    fn pg_unfinished_slot_fence_and_source_cas_rollback(){
        let config=crate::load_database_config(None).unwrap();
        let revision=std::env::var("SLR_GRAPH_TEST_SOURCE_REVISION").unwrap();
        let mut db=Client::connect(config.database_url(),NoTls).unwrap();
        let mut tx=db.build_transaction().isolation_level(IsolationLevel::Serializable).start().unwrap();
        tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").unwrap();
        let (source,_)=crate::generic_source_content_store::load_generic_text_source_on_client(&mut tx,&revision).unwrap();
        let c=format!("test:acquisition-slot:{}:{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        tx.execute("INSERT INTO ingest.source_report_campaign_head(consumer_ref,campaign_ref,genesis_ref,head_ref)
            VALUES($1,'g','genesis','h0')",&[&c]).unwrap();
        let selection=json!({"schema":"slr.recursive-route-selection.v2","consumer_ref":c,"candidate_only":true,
            "proof_payment_created":false,"selection":{"route":"r","depth":1},"bounds":{"article_depth":1},
            "origin_witnesses":[{"depth":1}]});
        let bytes=serde_json::to_vec(&selection).unwrap();let sel=hash(&bytes);
        let op=digest(&json!(["slr.candidate-acquisition.v1",c,"g",0,"h0",sel])).unwrap();
        tx.execute("INSERT INTO ingest.source_report_acquisition
            (consumer_ref,campaign_ref,operation_ref,expected_sequence,expected_head_ref,route,selection_ref,selection_bytes,fence,lease_until)
            VALUES($1,'g',$2,0,'h0','r',$3,$4,1,clock_timestamp()-interval '1 second')",&[&c,&op,&sel,&bytes]).unwrap();
        tx.execute("UPDATE ingest.source_report_acquisition SET fence=2,lease_until=clock_timestamp()+interval '90 seconds'
            WHERE consumer_ref=$1 AND campaign_ref='g' AND operation_ref=$2",&[&c,&op]).unwrap();
        let outcome=json!({"schema":"slr.native-candidate-acquisition-outcome.v1","route":"r","selection_ref":sel,
            "result":{"Ok":{"receipt":{"candidate_route":"r","original_revision_ref":source.source_ref}}},
            "candidate_only":true,"proof_payment_created":false});
        let outcome_ref=digest(&outcome).unwrap();
        assert_eq!(tx.execute("UPDATE ingest.source_report_acquisition SET outcome=$3,outcome_ref=$4
            WHERE consumer_ref=$1 AND campaign_ref='g' AND operation_ref=$2 AND fence=1",&[&c,&op,&outcome,&outcome_ref]).unwrap(),0);
        assert_eq!(tx.execute("UPDATE ingest.source_report_acquisition SET outcome=$3,outcome_ref=$4
            WHERE consumer_ref=$1 AND campaign_ref='g' AND operation_ref=$2 AND fence=2",&[&c,&op,&outcome,&outcome_ref]).unwrap(),1);
        let other="INSERT INTO ingest.source_report_acquisition
            (consumer_ref,campaign_ref,operation_ref,expected_sequence,expected_head_ref,route,selection_ref,selection_bytes,fence,lease_until)
            VALUES($1,'g','other',0,'h0','other','other',$2,1,clock_timestamp()+interval '90 seconds')";
        tx.batch_execute("SAVEPOINT blocked").unwrap();
        assert!(tx.execute(other,&[&c,&bytes]).is_err());
        tx.batch_execute("ROLLBACK TO SAVEPOINT blocked").unwrap();
        let d=json!({"schema":"slr.source-candidate-delta.v1","article_route":"r","associations":[],"nominations":[],
            "candidate_only":true,"proof_payment_created":false,"world_truth_paid":false,
            "campaign_step":{"schema":"slr.candidate-campaign-step.v1","consumer_ref":c,"campaign_ref":"g",
                "source_revision_ref":revision,"parser_run_ref":"test:parser","operation_ref":op,
                "acquisition_operation_ref":op,"expected_sequence":0,"expected_head_ref":"h0",
                "active_route":"r","selection_ref":sel}});
        let result=crate::source_report_candidate_delta::publish_on_tx(&mut tx,&c,&revision,"test:parser",
            &source.content_digest_ref,"test:inventory",&d).unwrap();
        assert_eq!(result["campaign_checkpoint_advanced"],true);
        let released:String=tx.query_one("SELECT published_step_ref FROM ingest.source_report_acquisition
            WHERE consumer_ref=$1 AND campaign_ref='g' AND operation_ref=$2",&[&c,&op]).unwrap().get(0);
        assert_eq!(result["candidate_campaign_step"]["step_ref"],released);
        let replay=crate::source_report_candidate_delta::publish_on_tx(&mut tx,&c,&revision,"test:parser",
            &source.content_digest_ref,"test:inventory",&d).unwrap();
        assert_eq!(replay["campaign_checkpoint_advanced"],false);
        tx.rollback().unwrap();
        let count:i64=db.query_one("SELECT count(*) FROM ingest.source_report_acquisition WHERE consumer_ref=$1",&[&c]).unwrap().get(0);
        assert_eq!(count,0);
    }
}


/// Recover the sole unfinished native operation directly from its original
/// PG selection bytes. No provider call, lease mutation or local mirror.
pub fn inspect_unfinished_native_candidate_acquisition(config:&DatabaseConfig,c:&str,g:&str)->Result<Option<Value>,String>{
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let row=tx.query_opt("SELECT a.operation_ref,a.expected_sequence,a.expected_head_ref,a.route,a.selection_ref,a.selection_bytes,
      h.sequence,h.head_ref FROM ingest.source_report_acquisition a JOIN ingest.source_report_campaign_head h USING(consumer_ref,campaign_ref)
      WHERE a.consumer_ref=$1 AND a.campaign_ref=$2 AND
      (a.outcome IS NULL OR (a.outcome->'result' ? 'Ok' AND a.published_step_ref IS NULL))",
      &[&c,&g]).map_err(pg)?;
    let result=if let Some(r)=row{
        let op:String=r.get(0);let seq:i64=r.get(1);let head:String=r.get(2);
        let route:String=r.get(3);let selection:String=r.get(4);let bytes:Vec<u8>=r.try_get(5).map_err(pg)?;
        if seq!=r.get::<_,i64>(6)||head!=r.get::<_,String>(7)
          ||check_selection(c,&bytes)?!=(route,selection.clone())
          ||digest(&json!(["slr.candidate-acquisition.v1",c,g,seq,head,selection]))?!=op{
            return Err("unfinished acquisition inverse mismatch".into());}
        Some(json!({"schema":"slr.native-candidate-acquisition-pin.v1","consumer_ref":c,"campaign_ref":g,
            "expected_sequence":seq,"expected_head_ref":head,"selection_ref":selection,"operation_ref":op,
            "selection_bytes":bytes}))
    }else{None};
    tx.rollback().map_err(pg)?;Ok(result)
}


// An immutable operation incidence into the existing shared byte owner.
pub(crate) const RENDER_DDL:&str=r#"
CREATE TABLE IF NOT EXISTS ingest.source_report_acquisition_render(
 consumer_ref text NOT NULL,campaign_ref text NOT NULL,operation_ref text NOT NULL,
 payload_sha256 text NOT NULL,receipt jsonb NOT NULL,
 PRIMARY KEY(consumer_ref,campaign_ref,operation_ref),
 FOREIGN KEY(consumer_ref,campaign_ref,operation_ref)
 REFERENCES ingest.source_report_acquisition(consumer_ref,campaign_ref,operation_ref),
 FOREIGN KEY(consumer_ref,payload_sha256)
 REFERENCES ingest.source_report_campaign_import_bytes(consumer_ref,payload_sha256));
DO $$ BEGIN
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid='ingest.source_report_acquisition_render'::regclass
   AND tgname='guard_source_report_acquisition_render') THEN
 CREATE TRIGGER guard_source_report_acquisition_render BEFORE UPDATE OR DELETE ON ingest.source_report_acquisition_render
 FOR EACH ROW EXECUTE FUNCTION ingest.guard_source_report_campaign_import();
 END IF;
END; $$;
"#;
fn check_render_binding(receipt:&Value,original:&Value,sha:&str)->Result<(),String>{
    if receipt["schema"]!="slr.wikipedia-canonical-prose-projection.v1"
       ||receipt["candidate_only"]!=true||receipt["world_truth_paid"]!=false
       ||receipt["rendered_html_digest_ref"]!=format!("sha256:{sha}")
       ||receipt["render_response_sha256"]!=format!("sha256:{sha}")
       ||!matches!(receipt["render_transport"].as_str(),Some("rest-html-v1"|"mediawiki-parse-v2"))
       ||!["original_revision_ref","candidate_route","site"].iter().all(|k|
          original[*k].as_str().is_some_and(|v|!v.is_empty())&&receipt[*k]==original[*k])
       ||!["page_id","revision_id"].iter().all(|k|
          original[*k].as_u64().is_some_and(|v|v>0)&&receipt[*k]==original[*k])
       ||original["content_digest_ref"].as_str().is_none()
       ||receipt["original_wikitext_digest_ref"]!=original["content_digest_ref"]{
        return Err("foreign acquired rendering".into());
    }
    Ok(())
}
fn read_render_tx(tx:&mut Transaction<'_>,c:&str,g:&str,op:&str)->Result<Option<(Value,Vec<u8>)>,String>{
    let installed:bool=tx.query_one("SELECT to_regclass('ingest.source_report_acquisition_render') IS NOT NULL",&[])
        .map_err(pg)?.get(0);
    if !installed{return Ok(None);}
    let row=tx.query_opt("SELECT r.receipt,r.payload_sha256,b.bytes,a.outcome->'result'->'Ok'->'receipt'
      FROM ingest.source_report_acquisition_render r
      JOIN ingest.source_report_campaign_import_payload b USING(consumer_ref,payload_sha256)
      JOIN ingest.source_report_acquisition a USING(consumer_ref,campaign_ref,operation_ref)
      WHERE r.consumer_ref=$1 AND r.campaign_ref=$2 AND r.operation_ref=$3",
      &[&c,&g,&op]).map_err(pg)?;
    if let Some(r)=row{
        let receipt:Value=r.get(0);let sha:String=r.get(1);let bytes:Vec<u8>=r.try_get(2).map_err(pg)?;
        let original:Value=r.get(3);
        if bytes.len()>crate::source_report_campaign_import::IMPORT_MAX_BYTES||hash(&bytes)!=sha{return Err("render byte digest or bound mismatch".into());}
        check_render_binding(&receipt,&original,&sha)?;
        Ok(Some((receipt,bytes)))
    }else{Ok(None)}
}
pub fn read_native_acquisition_render(config:&DatabaseConfig,c:&str,g:&str,op:&str)
 ->Result<Option<(Value,Vec<u8>)>,String>{
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let result=read_render_tx(&mut tx,c,g,op)?;
    tx.rollback().map_err(pg)?;Ok(result)
}
/// The original typed adapter validates HTML before commit. No historical
/// template equivalence or semantic authority is conferred by this store.
pub fn record_native_acquisition_render(config:&DatabaseConfig,c:&str,g:&str,op:&str,
 receipt:&Value,bytes:&[u8])->Result<(),String>{
    if bytes.is_empty()||bytes.len()>crate::source_report_campaign_import::IMPORT_MAX_BYTES{return Err("invalid rendering byte bound".into());}
    let sha=hash(bytes);let size=bytes.len() as i64;
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    let (seq,head)=lock_head(&mut tx,c,g)?;
    let row=tx.query_opt("SELECT expected_sequence,expected_head_ref,outcome->'result'->'Ok'->'receipt'
      FROM ingest.source_report_acquisition WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3
        AND published_step_ref IS NULL AND outcome->'result' ? 'Ok'",&[&c,&g,&op]).map_err(pg)?
        .ok_or("no active rendering acquisition")?;
    if row.get::<_,i64>(0)!=seq||row.get::<_,String>(1)!=head{return Err("stale rendering acquisition".into());}
    let original:Value=row.get(2);
    check_render_binding(receipt,&original,&sha)?;
    if let Some((prior,raw))=read_render_tx(&mut tx,c,g,op)?{
        if prior!=*receipt||raw!=bytes{return Err("conflicting retained rendering; reopen PG product".into());}
        tx.rollback().map_err(pg)?;return Ok(());
    }
    let installed:bool=tx.query_one("SELECT to_regclass('ingest.source_report_acquisition_render') IS NOT NULL",&[])
        .map_err(pg)?.get(0);
    if !installed{
        tx.query_one("SELECT pg_advisory_xact_lock(hashtext('slr-acquisition-render-schema-v1'))",&[]).map_err(pg)?;
        tx.batch_execute(RENDER_DDL).map_err(pg)?;
    }
    tx.execute("INSERT INTO ingest.source_report_campaign_import_bytes(consumer_ref,payload_sha256,bytes,byte_count)
      VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING",&[&c,&sha,&bytes,&size]).map_err(pg)?;
    let raw:Vec<u8>=tx.query_one("SELECT bytes FROM ingest.source_report_campaign_import_payload
        WHERE consumer_ref=$1 AND payload_sha256=$2",&[&c,&sha]).map_err(pg)?.try_get(0).map_err(pg)?;
    if raw!=bytes{return Err("render content collision".into());}
    tx.execute("INSERT INTO ingest.source_report_acquisition_render
      (consumer_ref,campaign_ref,operation_ref,payload_sha256,receipt) VALUES($1,$2,$3,$4,$5)",
      &[&c,&g,&op,&sha,&receipt]).map_err(pg)?;
    tx.commit().map_err(pg)?;Ok(())
}
#[cfg(test)]
mod render_binding_tests{
    use super::*;
    #[test]
    fn exact_rendering_revision_and_bytes_are_bound(){
        let original=json!({"original_revision_ref":"r","content_digest_ref":"w","candidate_route":"route",
            "site":"site","page_id":1,"revision_id":2});
        let sha=hash(b"html");
        let mut r=json!({"schema":"slr.wikipedia-canonical-prose-projection.v1","candidate_only":true,
            "world_truth_paid":false,"rendered_html_digest_ref":format!("sha256:{sha}"),
            "render_response_sha256":format!("sha256:{sha}"),"original_revision_ref":"r",
            "original_wikitext_digest_ref":"w","candidate_route":"route","site":"site","page_id":1,
            "revision_id":2,"render_transport":"rest-html-v1"});
        assert!(check_render_binding(&r,&original,&sha).is_ok());
        assert!(check_render_binding(&r,&original,&hash(b"changed")).is_err());
        r["revision_id"]=json!(3);
        assert!(check_render_binding(&r,&original,&sha).is_err());
    }
}


/** Diagnostic membership only: a sealed publication or an exact retained
 * retrieval binding at the current acquisition head. No semantic authority,
 * parser start, lease, migration or write. A preparation which has not yet
 * persisted its retrieval binding is deliberately not asserted as a member. */
pub fn inspect_native_campaign_parser_membership(config:&DatabaseConfig,c:&str,g:&str,revision:&str,parser:&str)->Result<Value,String>{
    if [c,g,revision,parser].iter().any(|x|x.trim().is_empty()){return Err("empty diagnostic scope".into());}
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let rows=tx.query("SELECT s.operation_ref,s.step_ref
      FROM ingest.source_report_candidate_delta d
      JOIN ingest.source_report_campaign_step s USING(consumer_ref,delta_ref)
      JOIN ingest.source_report_campaign_head h USING(consumer_ref,campaign_ref)
      WHERE d.consumer_ref=$1 AND s.campaign_ref=$2 AND d.source_revision_ref=$3
        AND d.parser_run_ref=$4 AND d.sealed AND s.sequence<=h.sequence
        AND (s.sequence<h.sequence OR s.step_ref=h.head_ref)
      ORDER BY s.sequence LIMIT 2",&[&c,&g,&revision,&parser]).map_err(pg)?;
    let pending=tx.query_opt("SELECT w.operation_ref,w.binding->>'render_sha256'
      FROM ingest.source_report_provider_workset w
      JOIN ingest.source_report_acquisition a USING(consumer_ref,campaign_ref,operation_ref)
      JOIN ingest.source_report_campaign_head h USING(consumer_ref,campaign_ref)
      JOIN ingest.source_report_acquisition_render r USING(consumer_ref,campaign_ref,operation_ref)
      WHERE w.consumer_ref=$1 AND w.campaign_ref=$2 AND w.binding->>'source_revision_ref'=$3
        AND w.binding->>'parser_run_ref'=$4 AND w.binding->>'render_sha256'=r.payload_sha256
        AND a.published_step_ref IS NULL AND a.outcome->'result' ? 'Ok'
        AND a.expected_sequence=h.sequence AND a.expected_head_ref=h.head_ref",
      &[&c,&g,&revision,&parser]).map_err(pg)?;
    let published=rows.iter().map(|r|json!({"operation_ref":r.get::<_,String>(0),"step_ref":r.get::<_,String>(1)})).collect::<Vec<_>>();
    let pending=pending.map(|r|json!({"operation_ref":r.get::<_,String>(0),"render_sha256":r.get::<_,String>(1)}));
    let member=!published.is_empty()||pending.is_some();
    tx.rollback().map_err(pg)?;
    Ok(json!({"schema":"slr.indexed-parser-membership.v1","consumer_ref":c,"campaign_ref":g,
      "source_revision_ref":revision,"parser_run_ref":parser,"member":member,
      "published_witnesses":published,"pending_witness":pending,"candidate_only":true,"creates_semantic_authority":false}))
}

/** Observations of the exact runtime connection, not per-worker write
 * attribution. PG statistics may lag and include concurrent sessions.
 * Do not install schemas or grant privileges from a diagnostic. */
pub fn inspect_native_indexed_pg_preflight(config:&DatabaseConfig)->Result<Value,String>{
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let names=["ingest.source_report_campaign_head","ingest.source_report_campaign_step",
      "ingest.source_report_candidate_delta","ingest.source_report_campaign_adoption",
      "ingest.source_report_campaign_route","ingest.source_report_acquisition",
      "ingest.source_report_acquisition_render","ingest.source_report_campaign_import_bytes",
      "ingest.source_report_campaign_import_payload","ingest.source_report_public_wikidata_product",
      "ingest.source_report_provider_workset","ingest.source_report_provider_workset_key",
      "ingest.source_report_source_representation","ingest.source_report_discovery_scope",
      "ingest.source_report_discovery_enrichment","ingest.source_report_sealed_entity_provider",
      "execution.slr_source_report_registered_work_sealed","ingest.parser_run","ingest.parser_job",
      "ingest.parser_token_effective","ingest.long_document_region","ingest.long_document_partition_head",
      "ingest.region_compilation_assignment","ingest.lossless_compilation_receipt",
      "ingest.partition_region_compilation_assignment","ingest.partition_lossless_compilation_receipt",
      "ingest.generic_source_revision","corpus.document","corpus.canonical_content","corpus.source_statement",
      "pnf.candidate_persistence_stage_receipt","pnf.statement_candidate_batch","pnf.statement_candidate_factor",
      "pnf.candidate_semantic_product","pnf.candidate_semantic_product_factor",
      "semantic.corpus_reconciliation_stage_receipt","semantic.reconciliation_review_projection_stage_receipt_v2",
      "semantic.scale1_auto_event_stage_receipt","semantic.event_join_proposal","semantic.review_item"];
    let mut relations=Vec::new();
    let mut readable=true;
    for name in names{
        let row=tx.query_one("SELECT to_regclass($1) IS NOT NULL,
          COALESCE(has_table_privilege(current_user,to_regclass($1),'SELECT'),false),
          COALESCE(has_table_privilege(current_user,to_regclass($1),'INSERT'),false),
          COALESCE(has_table_privilege(current_user,to_regclass($1),'UPDATE'),false)",
          &[&name]).map_err(pg)?;
        let (exists,select,insert,update):(bool,bool,bool,bool)=(row.get(0),row.get(1),row.get(2),row.get(3));
        readable &= exists && select;
        relations.push(json!({"relation":name,"exists":exists,"select":select,"insert":insert,"update":update}));
    }
    let row=tx.query_one("SELECT current_database()::text,current_user::text,datid::bigint,
      stats_reset::text,tup_inserted,tup_updated,tup_deleted,xact_commit,xact_rollback
      FROM pg_stat_database WHERE datname=current_database()",&[]).map_err(pg)?;
    let result=json!({"schema":"slr.indexed-pg-preflight.v1","database":row.get::<_,String>(0),
      "runtime_role":row.get::<_,String>(1),"database_oid":row.get::<_,i64>(2),
      "stats_reset":row.get::<_,Option<String>>(3),"database_tuples_inserted":row.get::<_,i64>(4),
      "database_tuples_updated":row.get::<_,i64>(5),"database_tuples_deleted":row.get::<_,i64>(6),
      "database_transactions_committed":row.get::<_,i64>(7),"database_transactions_rolled_back":row.get::<_,i64>(8),
      "required_relations_readable":readable,"relations":relations,
      "statistics_scope":"database_global_cumulative_may_lag","worker_write_attribution":false,
      "creates_semantic_authority":false});
    tx.rollback().map_err(pg)?;Ok(result)
}
