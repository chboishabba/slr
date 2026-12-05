//! Indexed JMD transport/checkpoint owner. A replay is not a formal payment.
use crate::DatabaseConfig;
use postgres::{Client,NoTls,Transaction};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};

const DDL:&str=r#"
CREATE TABLE IF NOT EXISTS execution.slr_jmd_indexed_input(
 consumer_ref text NOT NULL,qid text NOT NULL,revision text NOT NULL,input_sha256 text NOT NULL,
 PRIMARY KEY(consumer_ref,qid,revision),
 FOREIGN KEY(consumer_ref,input_sha256) REFERENCES ingest.source_report_campaign_import_bytes(consumer_ref,payload_sha256));
CREATE TABLE IF NOT EXISTS execution.slr_jmd_indexed_replay(
 consumer_ref text NOT NULL,qid text NOT NULL,revision text NOT NULL,golden_head text NOT NULL,
 input_sha256 text NOT NULL,artifact_sha256 text NOT NULL,exit_code integer NOT NULL CHECK(exit_code IN (0,3)),
 PRIMARY KEY(consumer_ref,qid,revision,golden_head,input_sha256),
 FOREIGN KEY(consumer_ref,qid,revision) REFERENCES execution.slr_jmd_indexed_input(consumer_ref,qid,revision),
 FOREIGN KEY(consumer_ref,input_sha256) REFERENCES ingest.source_report_campaign_import_bytes(consumer_ref,payload_sha256),
 FOREIGN KEY(consumer_ref,artifact_sha256) REFERENCES ingest.source_report_campaign_import_bytes(consumer_ref,payload_sha256));
CREATE OR REPLACE FUNCTION execution.guard_slr_jmd_indexed_immutable() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN RAISE EXCEPTION 'indexed JMD checkpoint is immutable'; END;
$$;
DO $$ DECLARE t text; BEGIN
 FOREACH t IN ARRAY ARRAY['slr_jmd_indexed_input','slr_jmd_indexed_replay'] LOOP
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid=('execution.'||t)::regclass AND tgname='guard_slr_jmd_indexed_immutable') THEN
 EXECUTE format('CREATE TRIGGER guard_slr_jmd_indexed_immutable BEFORE UPDATE OR DELETE ON execution.%I FOR EACH ROW EXECUTE FUNCTION execution.guard_slr_jmd_indexed_immutable()',t);
 END IF;
 END LOOP;
END; $$;
"#;
fn pg(e:postgres::Error)->String{format!("{e:?}")}
fn hash(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn hex(s:&str,n:usize)->bool{s.len()==n&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
const CAP:usize=64*1024*1024;
fn connect(db:&DatabaseConfig)->Result<Client,String>{Client::connect(db.database_url(),NoTls).map_err(pg)}
fn bound(tx:&mut Transaction<'_>)->Result<(),String>{tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)}
/// Explicit install, never on the hot path. Existing campaign byte owner required.
pub fn install_indexed_jmd_checkpoint(db:&DatabaseConfig)->Result<(),String>{
 let mut c=connect(db)?;let mut tx=c.transaction().map_err(pg)?;bound(&mut tx)?;
 tx.batch_execute(DDL).map_err(pg)?;tx.commit().map_err(pg)
}
/// Reopen a completed operation-local provider product or the original
/// full publication readset. Both paths retain the same pin digest.
pub fn read_indexed_jmd_entity(db:&DatabaseConfig,c:&str,g:&str,op:&str,qid:&str)->Result<Value,String>{
 read_indexed_jmd_entity_requested(db,c,g,op,qid,None)
}
pub fn read_indexed_jmd_entity_revision(db:&DatabaseConfig,c:&str,g:&str,op:&str,qid:&str,rev:u64)->Result<Value,String>{
 if rev==0{return Err("invalid requested revision".into());}
 read_indexed_jmd_entity_requested(db,c,g,op,qid,Some(rev))
}
fn read_indexed_jmd_entity_requested(db:&DatabaseConfig,c:&str,g:&str,op:&str,qid:&str,rev:Option<u64>)->Result<Value,String>{
 let mut client=connect(db)?;let mut tx=client.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;bound(&mut tx)?;
 let pin=read_indexed_jmd_entity_tx(&mut tx,c,g,op,qid,rev)?.ok_or("no compatible sealed entity provider record")?;
 tx.rollback().map_err(pg)?;Ok(pin)
}
pub(crate) fn read_indexed_jmd_entity_tx(tx:&mut Transaction<'_>,c:&str,g:&str,op:&str,qid:&str,rev:Option<u64>)->Result<Option<Value>,String>{
 let key=serde_json::to_string(qid).map_err(|e|e.to_string())?;
 let exact=rev.map(|r|serde_json::to_string(&(qid,r))).transpose().map_err(|e|e.to_string())?;
 let rows=tx.query("SELECT DISTINCT p.payload_sha256,b.byte_count FROM ingest.source_report_sealed_entity_provider p
 JOIN ingest.source_report_campaign_import_payload b USING(consumer_ref,payload_sha256)
 WHERE p.consumer_ref=$1 AND p.campaign_ref=$2 AND p.operation_ref=$3 AND (p.record_key=$4 OR p.record_key=$5) LIMIT 5",
 &[&c,&g,&op,&key,&exact]).map_err(pg)?;
 if rows.len()>4{return Err("ambiguous sealed entity history".into());}
 let mut pin=None;
 for row in rows{
    let digest:String=row.get(0);let size:i64=row.get(1);
    if size<0||size>CAP as i64{return Err("sealed entity exceeds bound".into());}
    let raw=crate::source_report_campaign_import::read_bytes(tx,c,&digest)?;
    if raw.len() as i64!=size||hash(&raw)!=digest{return Err("sealed entity digest mismatch".into());}
    let v:Value=serde_json::from_slice(&raw).map_err(|e|e.to_string())?;
    if v[0]!=qid{return Err("foreign entity record".into());}
    if v[1].get("Err").and_then(Value::as_str).is_some(){continue;}
    let checked=decode_entity_pin(&raw,qid,&digest)?;
    if rev.is_some_and(|r|checked["revision"].as_u64()!=Some(r)){continue;}
    if pin.as_ref().is_some_and(|p|p!=&checked){return Err("conflicting compatible sealed entity".into());}
    pin=Some(checked);
 }
 Ok(pin)
}
pub(crate) fn decode_entity_pin(raw:&[u8],qid:&str,digest:&str)->Result<Value,String>{
 let v:Value=serde_json::from_slice(raw).map_err(|e|e.to_string())?;
 let a=v.as_array().ok_or("invalid entity record")?;
 if a.len()!=2||a[0]!=qid{return Err("foreign entity record".into());}
 let e=a[1].get("Ok").ok_or("entity retrieval held")?;
 let rev=e["revision_id"].as_u64().filter(|n|*n>0).ok_or("missing positive entity revision")?;
 if e["qid"]!=qid||e["candidate_only"]!=true||e["semantic_promotion"]!=false{return Err("invalid entity candidate scope".into());}
 let rdf:Vec<u8>=serde_json::from_value(e["rdf_bytes"].clone()).map_err(|e|e.to_string())?;
 if e["source_revision_ref"]!=format!("wikidata:{qid}:oldid:{rev}")||
    e["content_digest_ref"]!=format!("sha256:{}",hash(&rdf)){
    return Err("foreign RDF revision or digest".into());
 }
 Ok(json!({"qid":qid,"revision":rev,"provider_sha256":digest,"source_revision_ref":e["source_revision_ref"],"candidate_only":true}))
}
use crate::source_report_campaign_import::{read_bytes,put_bytes};
pub fn read_indexed_jmd_input(db:&DatabaseConfig,c:&str,q:&str,rev:u64)->Result<Option<Vec<u8>>,String>{
 let mut client=connect(db)?;let mut tx=client.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;bound(&mut tx)?;
 let out=read_indexed_jmd_input_tx(&mut tx,c,q,rev)?;
 tx.rollback().map_err(pg)?;Ok(out)
}
fn read_indexed_jmd_input_tx(tx:&mut Transaction<'_>,c:&str,q:&str,rev:u64)->Result<Option<Vec<u8>>,String>{
 let rev=rev.to_string();
 let out=match tx.query_opt("SELECT input_sha256 FROM execution.slr_jmd_indexed_input WHERE consumer_ref=$1 AND qid=$2 AND revision=$3",&[&c,&q,&rev]).map_err(pg)?{
 Some(r)=>Some(read_bytes(tx,c,&r.get::<_,String>(0))?),None=>None};
 Ok(out)
}
/// Caller must first run the original exact EntityData parser. This is storage,
/// not proof authority; the runtime rechecks raw bytes on every reopen.
pub fn record_indexed_jmd_input(db:&DatabaseConfig,c:&str,q:&str,rev:u64,b:&[u8])->Result<(),String>{
 let mut client=connect(db)?;let mut tx=client.transaction().map_err(pg)?;bound(&mut tx)?;
 let h=put_bytes(&mut tx,c,b)?;let rev=rev.to_string();
 tx.execute("INSERT INTO execution.slr_jmd_indexed_input VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING",&[&c,&q,&rev,&h]).map_err(pg)?;
 let actual:String=tx.query_one("SELECT input_sha256 FROM execution.slr_jmd_indexed_input WHERE consumer_ref=$1 AND qid=$2 AND revision=$3",&[&c,&q,&rev]).map_err(pg)?.get(0);
 if actual!=h{return Err("conflicting exact EntityData input".into());}tx.commit().map_err(pg)
}
pub fn read_indexed_jmd_replay(db:&DatabaseConfig,c:&str,q:&str,rev:u64,head:&str,digest:&str)->Result<Option<(i32,Vec<u8>)>,String>{
 let mut client=connect(db)?;let mut tx=client.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;bound(&mut tx)?;
 let out=read_indexed_jmd_replay_tx(&mut tx,c,q,rev,head,digest)?;
 tx.rollback().map_err(pg)?;Ok(out)
}
fn read_indexed_jmd_replay_tx(tx:&mut Transaction<'_>,c:&str,q:&str,rev:u64,head:&str,digest:&str)->Result<Option<(i32,Vec<u8>)>,String>{
 if !hex(head,40)||!hex(digest,64){return Err("invalid replay coordinate".into());}
 let rev=rev.to_string();
 let out=match tx.query_opt("SELECT exit_code,artifact_sha256 FROM execution.slr_jmd_indexed_replay WHERE consumer_ref=$1 AND qid=$2 AND revision=$3 AND golden_head=$4 AND input_sha256=$5",&[&c,&q,&rev,&head,&digest]).map_err(pg)?{
 Some(r)=>Some((r.get(0),read_bytes(tx,c,&r.get::<_,String>(1))?)),None=>None};
 Ok(out)
}
/// No receipt is authenticated here. Only exact 0/3 report artifacts may be cached.
pub fn record_indexed_jmd_replay(db:&DatabaseConfig,c:&str,q:&str,rev:u64,head:&str,digest:&str,status:i32,b:&[u8])->Result<(),String>{
 if !hex(head,40)||!hex(digest,64)||!matches!(status,0|3){return Err("invalid replay coordinate or status".into());}
 let mut client=connect(db)?;let mut tx=client.transaction().map_err(pg)?;bound(&mut tx)?;
 let rev=rev.to_string();
 let input:String=tx.query_one("SELECT input_sha256 FROM execution.slr_jmd_indexed_input WHERE consumer_ref=$1 AND qid=$2 AND revision=$3",&[&c,&q,&rev]).map_err(pg)?.get(0);
 if input!=digest{return Err("foreign replay input".into());}
 let h=put_bytes(&mut tx,c,b)?;
 tx.execute("INSERT INTO execution.slr_jmd_indexed_replay(consumer_ref,qid,revision,golden_head,input_sha256,artifact_sha256,exit_code) VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT DO NOTHING",&[&c,&q,&rev,&head,&digest,&h,&status]).map_err(pg)?;
 let row=tx.query_one("SELECT exit_code,artifact_sha256 FROM execution.slr_jmd_indexed_replay WHERE consumer_ref=$1 AND qid=$2 AND revision=$3 AND golden_head=$4 AND input_sha256=$5",&[&c,&q,&rev,&head,&digest]).map_err(pg)?;
 if row.get::<_,i32>(0)!=status||row.get::<_,String>(1)!=h{return Err("conflicting replay artifact".into());}
 tx.commit().map_err(pg)
}


/// Strict source-coordinate inverse; never infer a revision from a QID or text.
pub(crate) fn wikidata_pin(s:&str)->Option<(&str,u64)>{
 let mut parts=s.split(':');
 if parts.next()? != "wikidata"{return None;}
 let q=parts.next()?;
 if !q.strip_prefix('Q').is_some_and(|d|!d.is_empty()&&d.as_bytes()[0]!=b'0'&&d.bytes().all(|b|b.is_ascii_digit()))||parts.next()? != "oldid"{return None;}
 let raw=parts.next()?;let rev=raw.parse::<u64>().ok()?;
 if rev==0||raw!=rev.to_string()||parts.next().is_some(){return None;}Some((q,rev))
}
type NominationGroups=std::collections::BTreeMap<String,std::collections::BTreeMap<String,Value>>;

/// Share the demand-level lookup, not the source-nomination identity.
fn retain_nomination(groups:&mut NominationGroups,demand:String,work:String,nomination:Value)->Result<(),String>{
 use std::collections::btree_map::Entry;
 match groups.entry(demand).or_default().entry(work){
  Entry::Vacant(e)=>{e.insert(nomination);Ok(())},
  Entry::Occupied(e) if e.get()==&nomination=>Ok(()),
  Entry::Occupied(_)=>Err("conflicting registered nomination".into()),
 }
}

/// Reopen one sealed operation's *actual* registered work, and compare it with
/// the original still-open formal demand before routing. This is a bounded
/// source-local scheduler observation, not a formal payment or global frontier.
pub fn plan_indexed_jmd_registered_work(db:&DatabaseConfig,c:&str,g:&str,op:&str,head:&str)->Result<Value,String>{
 let mut client=connect(db)?;
 let mut tx=client.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
 bound(&mut tx)?;
 let result=plan_indexed_jmd_registered_work_tx(&mut tx,c,g,op,head)?;
 tx.rollback().map_err(pg)?;
 Ok(result)
}
pub(crate) fn plan_indexed_jmd_registered_work_tx(tx:&mut Transaction<'_>,c:&str,g:&str,op:&str,head:&str)->Result<Value,String>{
 use std::collections::{BTreeMap,BTreeSet};
 if !hex(head,40)||[c,g,op].iter().any(|s|s.trim().is_empty()){return Err("invalid JMD scope".into());}
 let rows=tx.query("SELECT w.work_ref,w.nomination,w.demand_ref,w.source_revision_ref,w.published_step_ref,
 COALESCE(o.is_open,false),w.representation_delta_ref FROM execution.slr_source_report_registered_work_sealed w
 LEFT JOIN formal_bridge.demand d ON d.demand_ref=w.demand_ref
 LEFT JOIN legal_controversy.proof_obligation o ON o.obligation_ref=d.obligation_ref
 WHERE w.consumer_ref=$1 AND w.campaign_ref=$2 AND w.operation_ref=$3
 ORDER BY w.demand_ref COLLATE \"C\",w.work_ref COLLATE \"C\" LIMIT 4097",&[&c,&g,&op]).map_err(pg)?;
 if rows.len()>4096{return Err("registered JMD work bound exceeded".into());}
 let mut nominations=NominationGroups::new();let mut held=Vec::new();
 for row in rows{
  let work:String=row.get(0);let n:Value=row.get(1);let id:String=row.get(2);
  let src:String=row.get(3);let step:Option<String>=row.get(4);
  if hash(&serde_json::to_vec(&n).map_err(|e|e.to_string())?)!=work||
     n["consumer_ref"]!=c||n["campaign_ref"]!=g||n["operation_ref"]!=op||
     n["demand_ref"]!=id||n["source_revision_ref"]!=src||
     if n.get("representation_delta_ref").is_some(){n["representation_delta_ref"]!=json!(row.get::<_,Option<String>>(6))}
     else{n["step_ref"]!=json!(step)}{
   return Err("registered JMD nomination inverse mismatch".into());
  }
  if row.get::<_,bool>(5){
    crate::source_report_registered_work::verify_registered_entity_anchor_on_tx(tx,&n)?;
    retain_nomination(&mut nominations,id,work,n)?;
  }
  else{held.push(json!({"work_ref":work,"status":"held_not_open"}));}
 }
 let ids:Vec<String>=nominations.keys().cloned().collect();
 let demands=sensiblaw_formal_proof_bridge::load_open_demands_tx(tx,&ids).map_err(|e|e.to_string())?;
 let mut jobs:BTreeMap<(String,u64),Vec<Value>>=BTreeMap::new();
 let mut incidences=0usize;
 for d in demands{
  let group=nominations.remove(&d.demand_ref).ok_or("missing original nomination")?;
  let live=json!({"consumer_ref":d.consumer_ref,"demand_ref":d.demand_ref,"obligation_ref":d.obligation_ref,
   "pnf_revision_ref":d.pnf_revision_ref,"residual_ref":d.residual_ref,"proposition_ref":d.proposition_ref,
   "statement_digest":d.statement_digest,"source_revision_refs":d.source_revision_refs,"dependent_refs":d.dependent_refs});
  for (work,n) in group{
  // Same coordinate comparison as the wake owner, but no fabricated authentication flag.
  for k in ["consumer_ref","demand_ref","obligation_ref","pnf_revision_ref","residual_ref","proposition_ref","statement_digest","source_revision_refs","dependent_refs"]{
   if n.get(k).is_none()||n[k]!=live[k]{return Err(format!("changed registered JMD {k}"));}
  }
  if n["schema"]!="slr.registered-source-publication-work.v1"||n["candidate_only"]!=true||
     n["proof_payment_created"]!=false||n["consumer_re_evaluation_required"]!=true||
     n["revision_invalidation_paid"]!=false||n["same_snapshot_consumer_admission_paid"]!=false||
     !d.source_revision_refs.iter().any(|s|n["source_revision_ref"]==s.as_str()){
   return Err("invalid registered JMD boundary".into());
  }
  // Explicit opt-in routing coordinate; generic Lean/Agda is not JMD.
  if d.target_prover!="jmd"{held.push(json!({"work_ref":work,"status":"other_prover","target_prover":d.target_prover}));continue;}
  let pins=d.source_revision_refs.iter().filter_map(|s|wikidata_pin(s)).collect::<BTreeSet<_>>();
  if pins.is_empty(){held.push(json!({"work_ref":work,"status":"held_missing_exact_wikidata_revision"}));continue;}
  for (q,rev) in pins{
   incidences+=1;
   if incidences>65536{return Err("JMD retained nomination incidence bound exceeded".into());}
   jobs.entry((q.into(),rev)).or_default().push(json!({"work_ref":work,"demand":live,
       "nomination_source_revision_ref":n["source_revision_ref"],
       "statement_language":d.statement_language,"target_prover":d.target_prover,
       "requested_result_kind":d.requested_result_kind,"da51_address":d.da51_address}));
  }
  }
 }
 if !nominations.is_empty(){return Err("unreopened registered nominations".into());}
 if jobs.len()>4096{return Err("JMD entity work bound exceeded".into());}
 let mut out=Vec::new();
 for ((q,rev),work) in jobs{
  let sealed=read_indexed_jmd_entity_tx(tx,c,g,op,&q,Some(rev))?.is_some();
  let revision=rev.to_string();
  let cached=tx.query_opt("SELECT i.input_sha256,r.artifact_sha256,r.exit_code FROM execution.slr_jmd_indexed_input i
   LEFT JOIN execution.slr_jmd_indexed_replay r ON r.consumer_ref=i.consumer_ref AND r.qid=i.qid AND r.revision=i.revision
     AND r.input_sha256=i.input_sha256 AND r.golden_head=$4
   WHERE i.consumer_ref=$1 AND i.qid=$2 AND i.revision=$3",&[&c,&q,&revision,&head]).map_err(pg)?;
  let (input,artifact,exit)=match cached{Some(r)=>(Some(r.get::<_,String>(0)),r.get::<_,Option<String>>(1),r.get::<_,Option<i32>>(2)),None=>(None,None,None)};
  let phase=if !sealed{"held_missing_sealed_entity"}else if input.is_none(){"acquire"}else if artifact.is_none(){"replay"}else{"reopen"};
  out.push(json!({"qid":q,"revision":rev,"phase":phase,"input_sha256":input,"artifact_sha256":artifact,"exit_code":exit,
    "registered_work":work,"proof_payment_created":false}));
 }
 Ok(json!({"schema":"slr.indexed-jmd-registered-plan.v1","consumer_ref":c,"campaign_ref":g,"operation_ref":op,
   "golden_head":head,"jobs":out,"held":held,"candidate_only":true,"global_frontier_complete":false,
   "independent_referee_paid":false,"proof_payment_created":false}))
}

/// One coherent preparation readset. No transaction survives the return.
/// The report is optional and read only when a selected preimage is absent.
/// Immutable source bytes can be evaluated outside this snapshot.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct IndexedJmdPreparationSnapshot{
 pub job:Value,
 pub pin:Value,
 pub raw:Vec<u8>,
 pub selected:std::collections::BTreeMap<String,Value>,
 pub preimages:std::collections::BTreeMap<String,Option<Vec<u8>>>,
 pub report_observed:bool,
 pub report:Option<(i32,Vec<u8>)>,
}
pub fn read_indexed_jmd_preparation_snapshot(db:&DatabaseConfig,c:&str,g:&str,op:&str,q:&str,rev:u64,head:&str,works:&[String])
 ->Result<IndexedJmdPreparationSnapshot,String>{
 let mut client=connect(db)?;
 let mut tx=client.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
 bound(&mut tx)?;
 let result=read_indexed_jmd_preparation_snapshot_tx(&mut tx,c,g,op,q,rev,head,works)?;
 tx.rollback().map_err(pg)?;
 Ok(result)
}

/// Same observation owner for short read snapshots and serializable admission.
pub(crate) fn read_indexed_jmd_preparation_snapshot_tx(tx:&mut Transaction<'_>,c:&str,g:&str,op:&str,q:&str,rev:u64,head:&str,works:&[String])
 ->Result<IndexedJmdPreparationSnapshot,String>{
 use std::collections::{BTreeMap,BTreeSet};
 if works.is_empty()||works.len()>64||works.iter().collect::<BTreeSet<_>>().len()!=works.len()
    ||works.iter().any(|s|s.trim().is_empty()){return Err("invalid bounded snapshot work set".into());}
 let plan=plan_indexed_jmd_registered_work_tx(tx,c,g,op,head)?;
 let job=plan["jobs"].as_array().ok_or("missing indexed jobs")?.iter()
    .find(|j|j["qid"]==q&&j["revision"].as_u64()==Some(rev)).ok_or("foreign indexed batch entity")?;
 let pin=read_indexed_jmd_entity_tx(tx,c,g,op,q,Some(rev))?.ok_or("missing exact sealed source revision")?;
 let raw=read_indexed_jmd_input_tx(tx,c,q,rev)?.ok_or("missing durable JMD input")?;
 let digest=hash(&raw);
 if job["input_sha256"]!=digest{return Err("changed batch source digest".into());}
 let mut selected=BTreeMap::new();
 let mut demands=BTreeMap::new();
 for work in job["registered_work"].as_array().ok_or("missing registered work")?{
    let id=work["work_ref"].as_str().ok_or("missing work coordinate")?;
    if !works.iter().any(|k|k==id){continue;}
    if work["statement_language"]!="jmd-recorded-premise-v1"||work["target_prover"]!="jmd"||
       work["requested_result_kind"]!="formal-proof"{return Err("foreign snapshot proof route".into());}
    let demand=work["demand"]["demand_ref"].as_str().ok_or("missing demand identity")?;
    let statement=work["demand"]["statement_digest"].as_str().ok_or("missing statement digest")?;
    if demands.insert(demand.to_owned(),statement.to_owned()).is_some_and(|old|old!=statement){
        return Err("conflicting statement coordinate".into());
    }
    if selected.insert(id.to_owned(),work.clone()).is_some_and(|old|old!=*work){
        return Err("conflicting work coordinate".into());
    }
 }
 if selected.len()!=works.len(){return Err("foreign requested batch work".into());}
 let preimages=crate::proposition_rows::load_formal_proposition_preimages_tx(tx,c,"jmd-recorded-premise-v1",
    &demands.into_iter().collect::<Vec<_>>())?;
 let report_observed=preimages.values().any(Option::is_none);
 let report=if report_observed{read_indexed_jmd_replay_tx(tx,c,q,rev,head,&digest)?}else{None};
 if report_observed{
    let artifact=report.as_ref().map(|(_,b)|hash(b));
    let exit=report.as_ref().map(|(status,_)|*status);
    if job["artifact_sha256"]!=json!(artifact)||job["exit_code"]!=json!(exit){
        return Err("snapshot report coordinate mismatch".into());
    }
 }
 Ok(IndexedJmdPreparationSnapshot{job:job.clone(),pin,raw,selected,preimages,report_observed,report})
}

impl IndexedJmdPreparationSnapshot {
 /// Project the actual observations for one nomination. A targeted premise
 /// has no dependency on a comprehensive report used only by another work.
 /// Exactly the same digest is produced by a standalone singleton snapshot.
 pub fn work_readset_sha256(&self,work:&str)->Result<String,String>{
    let selected=self.selected.get(work).ok_or("missing selected work")?;
    let demand=selected["demand"]["demand_ref"].as_str().ok_or("missing selected demand")?;
    let preimage=self.preimages.get(demand).ok_or("missing selected preimage observation")?;
    let preimage_digest=preimage.as_ref().map(|b|hash(b));
    let report=if preimage.is_none(){self.report.as_ref().map(|(status,b)|json!({"exit_code":status,"sha256":hash(b)}))}else{None};
    self.work_digest_from_observations(work,selected,demand,&preimage_digest,&hash(&self.raw),report.as_ref())
 }
 /// All singleton projections share one input hash, one observed report
 /// hash and one hash per distinct present preimage. No per-work byte scan.
 pub fn work_readset_sha256s(&self)->Result<std::collections::BTreeMap<String,String>,String>{
    let input=hash(&self.raw);
    let report=self.report.as_ref().map(|(status,b)|json!({"exit_code":status,"sha256":hash(b)}));
    let preimages:std::collections::BTreeMap<_,_>=self.preimages.iter()
        .map(|(d,p)|(d.as_str(),p.as_ref().map(|b|hash(b)))).collect();
    self.selected.iter().map(|(work,selected)|{
        let demand=selected["demand"]["demand_ref"].as_str().ok_or("missing selected demand")?;
        let preimage=preimages.get(demand).ok_or("missing selected preimage observation")?;
        Ok((work.clone(),self.work_digest_from_observations(work,selected,demand,preimage,&input,report.as_ref())?))
    }).collect()
 }
 fn work_digest_from_observations(&self,work:&str,selected:&Value,demand:&str,preimage:&Option<String>,
    input:&str,report:Option<&Value>)->Result<String,String>{
    let observes_report=preimage.is_none();
    if observes_report&&!self.report_observed{return Err("missing required report observation".into());}
    let preimages=std::collections::BTreeMap::from([(demand,preimage)]);
    let selected=std::collections::BTreeMap::from([(work,selected)]);
    let value=json!({"schema":"slr.indexed-jmd-preparation-digest.v1",
        "pin":self.pin,"input_sha256":input,"selected":selected,
        "preimages":preimages,"report_observed":observes_report,
        "report":if observes_report{report}else{None}});
    Ok(hash(&serde_json::to_vec(&value).map_err(|e|e.to_string())?))
 }
 /// Versioned digest of the same actual observation projection as the
 /// bytewise comparator below. Unused job/report state is not included.
 pub fn readset_sha256(&self)->Result<String,String>{
    let preimages:std::collections::BTreeMap<_,_>=self.preimages.iter()
        .map(|(k,v)|(k,v.as_ref().map(|b|hash(b)))).collect();
    let report=self.report.as_ref().map(|(status,b)|json!({"exit_code":status,"sha256":hash(b)}));
    let value=json!({"schema":"slr.indexed-jmd-preparation-digest.v1",
        "pin":self.pin,"input_sha256":hash(&self.raw),"selected":self.selected,
        "preimages":preimages,"report_observed":self.report_observed,"report":report});
    Ok(hash(&serde_json::to_vec(&value).map_err(|e|e.to_string())?))
 }
}

/// Compare only the actual selected dependencies. Unused report arrival and
/// unrelated work do not change preparation currentness.
pub fn indexed_jmd_preparation_matches(before:&IndexedJmdPreparationSnapshot,after:&IndexedJmdPreparationSnapshot)->bool{
 before.pin==after.pin&&before.raw==after.raw&&before.selected==after.selected&&
 before.preimages==after.preimages&&before.report_observed==after.report_observed&&before.report==after.report
}

#[cfg(test)]
mod tests{
 use super::*;
 #[test]
 fn wikidata_pin_is_exact(){
  assert_eq!(wikidata_pin("wikidata:Q207:oldid:71"),Some(("Q207",71)));
  for invalid in ["Q207","wikidata:Q207","wikidata:Q207:oldid:0","wikidata:Q207:oldid:071","wikidata:Q207:oldid:71:x","wikidata:P1:oldid:71","wikidata:Q0:oldid:71"]{assert!(wikidata_pin(invalid).is_none(),"{invalid}");}
 }
 #[test]
 fn exact_entity_pin_rejects_foreign_revision_and_rdf(){
  let mut v=json!(["Q1",{"Ok":{"qid":"Q1","revision_id":7,
    "source_revision_ref":"wikidata:Q1:oldid:7","rdf_bytes":[97,98],
    "content_digest_ref":format!("sha256:{}",hash(b"ab")),
    "candidate_only":true,"semantic_promotion":false}}]);
  let pin=|v:&Value,q:&str|{let b=serde_json::to_vec(v).unwrap();decode_entity_pin(&b,q,&hash(&b))};
  assert_eq!(pin(&v,"Q1").unwrap()["revision"],7);
  assert!(pin(&v,"Q2").is_err());
  v[1]["Ok"]["revision_id"]=json!(8);assert!(pin(&v,"Q1").is_err());
  v[1]["Ok"]["revision_id"]=json!(7);
  v[1]["Ok"]["rdf_bytes"]=json!([97,99]);assert!(pin(&v,"Q1").is_err());
  v[1]["Ok"]["rdf_bytes"]=json!([97,98]);
  v[1]["Ok"]["semantic_promotion"]=json!(true);assert!(pin(&v,"Q1").is_err());
  assert!(pin(&json!(["Q1",{"Err":"failed"}]),"Q1").is_err());
 }
}

#[cfg(test)]
mod retained_nomination_tests{
 use super::*;
 #[test]
 fn one_demand_can_retain_multiple_source_work_coordinates(){
  let mut groups=NominationGroups::new();
  let a=json!({"source_revision_ref":"wikidata:Q1:oldid:7"});
  let b=json!({"source_revision_ref":"wikidata:Q2:oldid:9"});
  retain_nomination(&mut groups,"d".into(),"w1".into(),a.clone()).unwrap();
  retain_nomination(&mut groups,"d".into(),"w2".into(),b.clone()).unwrap();
  retain_nomination(&mut groups,"d".into(),"w1".into(),a.clone()).unwrap();
  assert_eq!(groups.len(),1);
  assert_eq!(groups["d"].len(),2);
  assert_eq!(groups["d"]["w1"],a);
  assert_eq!(groups["d"]["w2"],b);
  assert!(retain_nomination(&mut groups,"d".into(),"w1".into(),b).is_err());
 }
}


#[cfg(test)]
mod preparation_snapshot_tests{
 use super::*;
 use std::collections::BTreeMap;
 #[test]
 fn actual_observation_projection_excludes_unused_report_and_unrelated_work(){
    let before=IndexedJmdPreparationSnapshot{
        job:json!({"artifact_sha256":null,"registered_work":["selected"]}),
        pin:json!({"revision":7}),raw:vec![1],
        selected:BTreeMap::from([("w".into(),json!({"demand":"d"}))]),
        preimages:BTreeMap::from([("d".into(),Some(vec![2]))]),
        report_observed:false,report:None};
    let mut after=before.clone();
    after.job["artifact_sha256"]=json!("unused-report");
    after.job["registered_work"]=json!(["selected","unrelated"]);
    assert!(indexed_jmd_preparation_matches(&before,&after));
    assert_eq!(before.readset_sha256().unwrap(),after.readset_sha256().unwrap());
    after.preimages.insert("d".into(),None);
    assert!(!indexed_jmd_preparation_matches(&before,&after));
    assert_ne!(before.readset_sha256().unwrap(),after.readset_sha256().unwrap());
    let mut before=before;
    before.preimages.insert("d".into(),None);
    before.report_observed=true;
    after=before.clone();
    after.report=Some((0,vec![3]));
    assert!(!indexed_jmd_preparation_matches(&before,&after));
 }
}

#[cfg(test)]
mod work_projection_tests {
 use super::*;
 use std::collections::BTreeMap;
 #[test]
 fn work_projection_matches_singleton_and_ignores_other_consumer_work(){
    let a=json!({"demand":{"demand_ref":"a"}});
    let b=json!({"demand":{"demand_ref":"b"}});
    let mut batch=IndexedJmdPreparationSnapshot{job:json!({}),pin:json!({"revision":7}),raw:vec![1],
       selected:BTreeMap::from([("wa".into(),a.clone()),("wb".into(),b.clone())]),
       preimages:BTreeMap::from([("a".into(),Some(vec![2])),("b".into(),None)]),
       report_observed:true,report:Some((0,vec![3]))};
    let singleton=IndexedJmdPreparationSnapshot{job:json!({}),pin:batch.pin.clone(),raw:batch.raw.clone(),
       selected:BTreeMap::from([("wa".into(),a)]),preimages:BTreeMap::from([("a".into(),Some(vec![2]))]),
       report_observed:false,report:None};
    let da=batch.work_readset_sha256("wa").unwrap();
    let db=batch.work_readset_sha256("wb").unwrap();
    assert_eq!(batch.work_readset_sha256s().unwrap(),BTreeMap::from([("wa".into(),da.clone()),("wb".into(),db.clone())]));
    assert_eq!(da,singleton.readset_sha256().unwrap());
    batch.report=Some((0,vec![4]));
    assert_eq!(da,batch.work_readset_sha256("wa").unwrap());
    assert_ne!(db,batch.work_readset_sha256("wb").unwrap());
    batch.selected.remove("wb");batch.preimages.remove("b");
    assert_eq!(da,batch.work_readset_sha256("wa").unwrap());
    batch.preimages.insert("a".into(),None);
    assert_ne!(da,batch.work_readset_sha256("wa").unwrap());
    assert!(batch.work_readset_sha256("unknown").is_err());
 }
}
