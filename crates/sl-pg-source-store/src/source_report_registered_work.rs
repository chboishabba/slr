//! Source-publication wake nominations from actual registered formal demands.
//! A candidate incidence edge is NOT a registered dependency. This is a
//! positive source-revision notification, not revision replacement, absence
//! invalidation, proof authentication, or consumer admission.
use postgres::Transaction;
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use crate::DatabaseConfig;
pub(crate) const DDL:&str=r#"
CREATE SCHEMA IF NOT EXISTS execution;
CREATE TABLE IF NOT EXISTS execution.slr_source_report_registered_work(
 consumer_ref text NOT NULL,campaign_ref text NOT NULL,operation_ref text NOT NULL,
 demand_ref text NOT NULL,source_revision_ref text NOT NULL,work_ref text NOT NULL,
 nomination jsonb NOT NULL,
 PRIMARY KEY(consumer_ref,campaign_ref,operation_ref,demand_ref),
 UNIQUE(work_ref),
 CONSTRAINT slr_registered_work_acquisition_fk FOREIGN KEY(consumer_ref,campaign_ref,operation_ref)
 REFERENCES ingest.source_report_acquisition(consumer_ref,campaign_ref,operation_ref));
-- Explicit migration of the old step-only anchor. Old rows were guarded by
-- the same acquisition relation; any orphan fails migration, not silently dropped.
DO $$ DECLARE old_fk text; BEGIN
 FOR old_fk IN SELECT conname FROM pg_constraint
   WHERE conrelid='execution.slr_source_report_registered_work'::regclass
     AND contype='f' AND confrelid='ingest.source_report_campaign_step'::regclass
 LOOP EXECUTE format('ALTER TABLE execution.slr_source_report_registered_work DROP CONSTRAINT %I',old_fk); END LOOP;
 IF NOT EXISTS(SELECT 1 FROM pg_constraint WHERE conrelid='execution.slr_source_report_registered_work'::regclass
   AND conname='slr_registered_work_acquisition_fk') THEN
 ALTER TABLE execution.slr_source_report_registered_work ADD CONSTRAINT slr_registered_work_acquisition_fk
 FOREIGN KEY(consumer_ref,campaign_ref,operation_ref)
 REFERENCES ingest.source_report_acquisition(consumer_ref,campaign_ref,operation_ref);
 END IF;
END; $$;
CREATE INDEX IF NOT EXISTS slr_source_report_registered_work_demand_idx
 ON execution.slr_source_report_registered_work(consumer_ref,demand_ref,operation_ref);
CREATE OR REPLACE FUNCTION execution.guard_slr_source_report_registered_work() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='INSERT' THEN
   IF NEW.nomination->>'representation_delta_ref' IS NOT NULL THEN
     IF EXISTS(SELECT 1 FROM ingest.source_report_source_representation r
       JOIN ingest.source_report_candidate_delta d USING(consumer_ref,delta_ref)
       JOIN ingest.source_report_acquisition a USING(consumer_ref,campaign_ref,operation_ref)
       JOIN ingest.source_report_campaign_head h USING(consumer_ref,campaign_ref)
       WHERE r.consumer_ref=NEW.consumer_ref AND r.campaign_ref=NEW.campaign_ref
         AND r.operation_ref=NEW.operation_ref AND r.delta_ref=NEW.nomination->>'representation_delta_ref'
         AND d.sealed AND ((d.source_revision_ref=NEW.source_revision_ref AND NOT (NEW.nomination ? 'provider_entity_key'))
           OR (NEW.nomination ? 'provider_entity_key' AND EXISTS(
             SELECT 1 FROM ingest.source_report_sealed_entity_provider p
             WHERE p.consumer_ref=NEW.consumer_ref AND p.campaign_ref=NEW.campaign_ref
               AND p.operation_ref=NEW.operation_ref
               AND p.record_key=NEW.nomination->>'provider_entity_key'
               AND p.payload_sha256=NEW.nomination->>'provider_sha256')))
         AND EXISTS(SELECT 1 FROM ingest.source_report_discovery_scope ds
           WHERE ds.consumer_ref=a.consumer_ref AND ds.campaign_ref=a.campaign_ref AND ds.operation_ref=a.operation_ref))
       THEN RETURN NEW; END IF;
     RAISE EXCEPTION 'foreign source representation nomination';
   END IF;
   IF EXISTS(SELECT 1 FROM ingest.source_report_campaign_step s
       JOIN ingest.source_report_campaign_head h USING(consumer_ref,campaign_ref)
       JOIN ingest.source_report_acquisition a USING(consumer_ref,campaign_ref,operation_ref)
       WHERE s.consumer_ref=NEW.consumer_ref AND s.campaign_ref=NEW.campaign_ref
         AND s.operation_ref=NEW.operation_ref AND s.step_ref=h.head_ref
         AND a.published_step_ref IS NULL)
   THEN RETURN NEW; END IF;
 END IF;
 RAISE EXCEPTION 'registered source work is immutable or foreign';
END;
$$;
DO $$
BEGIN
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid='execution.slr_source_report_registered_work'::regclass
   AND tgname='guard_slr_source_report_registered_work') THEN
 CREATE TRIGGER guard_slr_source_report_registered_work BEFORE INSERT OR UPDATE OR DELETE
 ON execution.slr_source_report_registered_work FOR EACH ROW
 EXECUTE FUNCTION execution.guard_slr_source_report_registered_work();
 END IF;
END;
$$;
-- Original step anchors and independent source-local anchors share the
-- immutable registered work owner. No synthetic campaign step is created.
CREATE OR REPLACE VIEW execution.slr_source_report_registered_work_sealed AS
 SELECT w.*,s.step_ref AS published_step_ref,r.delta_ref AS representation_delta_ref
 FROM execution.slr_source_report_registered_work w
 JOIN ingest.source_report_acquisition a USING(consumer_ref,campaign_ref,operation_ref)
 LEFT JOIN ingest.source_report_campaign_step s USING(consumer_ref,campaign_ref,operation_ref)
 LEFT JOIN ingest.source_report_source_representation r USING(consumer_ref,campaign_ref,operation_ref)
 LEFT JOIN ingest.source_report_candidate_delta rd ON rd.consumer_ref=w.consumer_ref AND rd.delta_ref=r.delta_ref
 LEFT JOIN ingest.source_report_candidate_delta sd ON sd.consumer_ref=w.consumer_ref AND sd.delta_ref=s.delta_ref
 WHERE (w.nomination->>'representation_delta_ref' IS NOT NULL
   AND w.nomination->>'representation_delta_ref'=r.delta_ref AND rd.sealed
   AND ((rd.source_revision_ref=w.source_revision_ref AND NOT (w.nomination ? 'provider_entity_key'))
     OR (w.nomination ? 'provider_entity_key' AND EXISTS(
       SELECT 1 FROM ingest.source_report_sealed_entity_provider p
       WHERE p.consumer_ref=w.consumer_ref AND p.campaign_ref=w.campaign_ref
         AND p.operation_ref=w.operation_ref
         AND p.record_key=w.nomination->>'provider_entity_key'
         AND p.payload_sha256=w.nomination->>'provider_sha256'))))
 OR (w.nomination->>'representation_delta_ref' IS NULL
   AND w.nomination->>'step_ref'=s.step_ref AND sd.sealed
   AND sd.source_revision_ref=w.source_revision_ref AND a.published_step_ref=s.step_ref);
"#;
fn pg(e:postgres::Error)->String{format!("{e:?}")}
fn field<'a>(v:&'a Value,k:&str)->Result<&'a str,String>{
    v[k].as_str().filter(|s|!s.is_empty()).ok_or_else(||format!("missing {k}"))
}
fn hash(v:&Value)->Result<String,String>{
    Ok(format!("{:x}",Sha256::digest(serde_json::to_vec(v).map_err(|e|e.to_string())?)))
}
fn reopen_on_tx(tx:&mut Transaction<'_>,c:&str,g:&str,op:&str)->Result<Vec<Value>,String>{
    let rows=tx.query("SELECT work_ref,nomination FROM execution.slr_source_report_registered_work_sealed
        WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 ORDER BY demand_ref COLLATE \"C\" LIMIT 4097",
        &[&c,&g,&op]).map_err(pg)?;
    if rows.len()>4096{return Err("registered source work exceeds bound".into());}
    let mut result=Vec::new();
    for r in rows{
        let id:String=r.get(0);let v:Value=r.get(1);
        if hash(&v)?!=id||v["consumer_ref"]!=c||v["campaign_ref"]!=g||v["operation_ref"]!=op{
            return Err("registered source work inverse mismatch".into());}
        verify_registered_entity_anchor_on_tx(tx,&v)?;
        result.push(json!({"work_ref":id,"nomination":v}));
    }Ok(result)
}
pub(crate) fn nominate_registered_source_work_on_tx(tx:&mut Transaction<'_>,consumer:&str,revision:&str,
    request:&Value,step:&Value)->Result<Value,String>{
    let g=field(request,"campaign_ref")?;let op=field(request,"operation_ref")?;
    if request.get("provider_record_refs").is_none(){
        return Ok(json!({"status":"compatibility_step_not_registered_dispatch","candidate_only":true}));
    }
    if step["head_advanced"]!=true{
        return Ok(json!({"status":"historical_readback","work":reopen_on_tx(tx,consumer,g,op)?,"candidate_only":true}));
    }
    nominate_on_anchor(tx,consumer,revision,g,op,&step["step_ref"],None,None)
}
pub(crate) fn nominate_represented_source_work_on_tx(tx:&mut Transaction<'_>,consumer:&str,
    revision:&str,g:&str,op:&str,delta:&str)->Result<Value,String>{
    nominate_on_anchor(tx,consumer,revision,g,op,&Value::Null,Some(delta),None)
}
fn nominate_on_anchor(tx:&mut Transaction<'_>,consumer:&str,revision:&str,g:&str,op:&str,
    step:&Value,representation:Option<&str>,provider:Option<(&str,&str)>)->Result<Value,String>{
    let present=tx.query_one("SELECT to_regclass('formal_bridge.demand') IS NOT NULL,
      to_regclass('legal_controversy.proof_obligation') IS NOT NULL",&[]).map_err(pg)?;
    if !present.get::<_,bool>(0){
        return Ok(json!({"status":"held_formal_owner_absent","registered_source_work_paid":false,"candidate_only":true}));
    }
    if !present.get::<_,bool>(1){return Err("partial formal owner schema".into());}
    // Single positive publication is a special case of the formal owner's
    // direct registered-source incidence. No replacement is inferred here.
    let demands=sensiblaw_formal_proof_bridge::load_open_source_demands_tx(
        tx,consumer,&[revision.to_owned()]).map_err(|e|e.to_string())?;
    nominate_selected_on_anchor(tx,consumer,revision,g,op,step,representation,provider,demands)
}
fn nominate_selected_on_anchor(tx:&mut Transaction<'_>,consumer:&str,revision:&str,g:&str,op:&str,
    step:&Value,representation:Option<&str>,provider:Option<(&str,&str)>,
    demands:Vec<sensiblaw_formal_proof_bridge::FormalProofDemand>)->Result<Value,String>{
    if demands.len()>4096{return Err("registered source demand bound exceeded".into());}
    let mut payload=Vec::new();
    for d in demands{
        if d.consumer_ref!=consumer||!d.source_revision_refs.iter().any(|r|r==revision){
            return Err("foreign registered source demand".into());}
        let id=d.demand_ref.clone();
        let mut v=json!({"schema":"slr.registered-source-publication-work.v1","consumer_ref":consumer,
            "campaign_ref":g,"operation_ref":op,"step_ref":step,"source_revision_ref":revision,
            "demand_ref":d.demand_ref,"obligation_ref":d.obligation_ref,"pnf_revision_ref":d.pnf_revision_ref,
            "residual_ref":d.residual_ref,"proposition_ref":d.proposition_ref,"statement_digest":d.statement_digest,
            "source_revision_refs":d.source_revision_refs,"dependent_refs":d.dependent_refs,
            "candidate_only":true,"consumer_re_evaluation_required":true,"proof_payment_created":false,
            "revision_invalidation_paid":false,"same_snapshot_consumer_admission_paid":false});
        if let Some(delta)=representation{v["representation_delta_ref"]=json!(delta);}
        if let Some((key,sha))=provider{
            v["provider_entity_key"]=json!(key);
            v["provider_sha256"]=json!(sha);
        }
        payload.push(json!({"demand_ref":id,"work_ref":hash(&v)?,"nomination":v}));
    }
    let count=tx.execute("INSERT INTO execution.slr_source_report_registered_work
        (consumer_ref,campaign_ref,operation_ref,source_revision_ref,demand_ref,work_ref,nomination)
        SELECT $1,$2,$3,$4,x.* FROM jsonb_to_recordset($5::jsonb) AS x(demand_ref text,work_ref text,nomination jsonb)
        WHERE NOT EXISTS(SELECT 1 FROM execution.slr_source_report_registered_work w
          WHERE w.consumer_ref=$1 AND w.campaign_ref=$2 AND w.operation_ref=$3 AND w.demand_ref=x.demand_ref)
        ON CONFLICT(consumer_ref,campaign_ref,operation_ref,demand_ref) DO NOTHING",
        &[&consumer,&g,&op,&revision,&json!(payload)]).map_err(pg)?;
    Ok(json!({"status":"registered_source_work_nominated","count":count,
        "already_nominated":payload.len() as u64-count,"representation_anchor":representation,"candidate_only":true,
        "revision_invalidation_paid":false,"consumer_re_evaluation_paid":false,"proof_payment_created":false}))
}
/// Exact positive physical-source arrival, not a candidate-edge dependency.
    /// Reuse the existing registered formal source index and immutable work owner.
    /// The completed key must already be sealed by the original representation.
pub(crate) fn nominate_completed_entity_work_on_tx(tx:&mut Transaction<'_>,c:&str,g:&str,op:&str,
    key:&str,sha:&str,bytes:&[u8])->Result<Value,String>{
    let Some(row)=tx.query_opt("SELECT r.delta_ref FROM ingest.source_report_source_representation r
      JOIN ingest.source_report_candidate_delta d USING(consumer_ref,delta_ref)
      JOIN ingest.source_report_sealed_entity_provider p USING(consumer_ref,campaign_ref,operation_ref)
      WHERE r.consumer_ref=$1 AND r.campaign_ref=$2 AND r.operation_ref=$3 AND d.sealed
        AND p.record_key=$4 AND p.payload_sha256=$5",&[&c,&g,&op,&key,&sha]).map_err(pg)? else{
        return Ok(json!({"status":"held_missing_representation_anchor","candidate_only":true}));
    };
    let (qid,exact)=crate::source_report_provider_records::entity_key(key)?;
    if format!("{:x}",Sha256::digest(bytes))!=sha{return Err("changed entity payload".into());}
    let wire:Value=serde_json::from_slice(bytes).map_err(|e|e.to_string())?;
    if wire[0]!=qid{return Err("foreign completed entity key".into());}
    if wire[1].get("Err").and_then(Value::as_str).is_some(){
        return Ok(json!({"status":"held_provider_failure","candidate_only":true}));
    }
    let pin=crate::indexed_jmd_checkpoint::decode_entity_pin(bytes,&qid,sha)?;
    if exact.is_some()&&pin["revision"].as_u64()!=exact{return Err("foreign exact acquisition revision".into());}
    let revision=field(&pin,"source_revision_ref")?;
    let delta:String=row.get(0);
    nominate_on_anchor(tx,c,revision,g,op,&Value::Null,Some(&delta),Some((key,sha)))
}

/// The sealed view checks incidence; the existing original typed byte
/// inverse checks the actual revision before an authenticated wake or JMD plan.
pub(crate) fn verify_registered_entity_anchor_on_tx(tx:&mut Transaction<'_>,n:&Value)->Result<(),String>{
    if n.get("provider_entity_key").is_none(){
        if n.get("provider_sha256").is_some(){return Err("incomplete registered provider anchor".into());}
        return Ok(());
    }
    let c=field(n,"consumer_ref")?;let g=field(n,"campaign_ref")?;let op=field(n,"operation_ref")?;
    let key=field(n,"provider_entity_key")?;let sha=field(n,"provider_sha256")?;
    let (qid,exact)=crate::source_report_provider_records::entity_key(key)?;
    let found:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM ingest.source_report_sealed_entity_provider
      WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 AND record_key=$4 AND payload_sha256=$5)",
      &[&c,&g,&op,&key,&sha]).map_err(pg)?.get(0);
    if !found{return Err("registered entity no longer sealed".into());}
    let bytes=crate::source_report_campaign_import::read_bytes(tx,c,sha)?;
    let pin=crate::indexed_jmd_checkpoint::decode_entity_pin(&bytes,&qid,sha)?;
    if (exact.is_some()&&pin["revision"].as_u64()!=exact)||pin["source_revision_ref"]!=n["source_revision_ref"]{return Err("foreign registered entity revision".into());}
    Ok(())
}

/// Explicit catch-up for late registration while this source is active.
pub fn nominate_native_represented_source_work(config:&DatabaseConfig,c:&str,g:&str,op:&str)->Result<Value,String>{
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    let row=tx.query_opt("SELECT r.delta_ref,d.source_revision_ref
      FROM ingest.source_report_source_representation r
      JOIN ingest.source_report_candidate_delta d USING(consumer_ref,delta_ref)
      JOIN ingest.source_report_acquisition a USING(consumer_ref,campaign_ref,operation_ref)
      JOIN ingest.source_report_campaign_head h USING(consumer_ref,campaign_ref)
      WHERE r.consumer_ref=$1 AND r.campaign_ref=$2 AND r.operation_ref=$3 AND d.sealed
        AND EXISTS(SELECT 1 FROM ingest.source_report_discovery_scope ds
          WHERE ds.consumer_ref=a.consumer_ref AND ds.campaign_ref=a.campaign_ref AND ds.operation_ref=a.operation_ref) FOR UPDATE OF h",
      &[&c,&g,&op]).map_err(pg)?.ok_or("no current sealed source representation")?;
    let delta:String=row.get(0);let revision:String=row.get(1);
    let result=nominate_represented_source_work_on_tx(&mut tx,c,&revision,g,op,&delta)?;
    tx.commit().map_err(pg)?;Ok(result)
}
/// Catch up a newly registered exact demand using its actual source refs,
/// not a scan of the operation's discovery inventory. Reuse the same
/// immutable nomination owner. A missing exact product is not a payment.
fn lock_registered_representation(tx:&mut Transaction<'_>,c:&str,g:&str,op:&str)->Result<(String,String),String>{
    let row=tx.query_opt("SELECT r.delta_ref,d.source_revision_ref
      FROM ingest.source_report_source_representation r
      JOIN ingest.source_report_candidate_delta d USING(consumer_ref,delta_ref)
      JOIN ingest.source_report_discovery_scope s USING(consumer_ref,campaign_ref,operation_ref)
      JOIN ingest.source_report_campaign_head h USING(consumer_ref,campaign_ref)
      WHERE r.consumer_ref=$1 AND r.campaign_ref=$2 AND r.operation_ref=$3 AND d.sealed FOR UPDATE OF h",
      &[&c,&g,&op]).map_err(pg)?.ok_or("missing sealed representation scope")?;
    Ok((row.get(0),row.get(1)))
}
fn nominate_one_live_on_anchor(tx:&mut Transaction<'_>,c:&str,g:&str,op:&str,delta:&str,article:&str,
    demands:Vec<sensiblaw_formal_proof_bridge::FormalProofDemand>)->Result<Value,String>{
    let demand=demands.first().ok_or("missing live registered demand")?.demand_ref.clone();
    let d=demands.first().ok_or("missing live registered demand")?;
    if d.consumer_ref!=c{return Err("foreign registered consumer".into());}
    if d.source_revision_refs.len()>128{return Err("registered source reference bound".into());}
    if d.source_revision_refs.iter().any(|s|s==article){
        let result=nominate_selected_on_anchor(tx,c,article,g,op,&Value::Null,Some(delta),None,demands)?;
        return Ok(result);
    }
    let mut matched=None;
    for revision in &d.source_revision_refs{
        let Some((q,rev))=crate::indexed_jmd_checkpoint::wikidata_pin(revision) else{continue;};
        let Some(pin)=crate::indexed_jmd_checkpoint::read_indexed_jmd_entity_tx(tx,c,g,op,q,Some(rev))? else{continue;};
        let sha=field(&pin,"provider_sha256")?;
        let plain=serde_json::to_string(q).map_err(|e|e.to_string())?;
        let exact=serde_json::to_string(&(q,rev)).map_err(|e|e.to_string())?;
        let key:String=tx.query_one("SELECT record_key FROM ingest.source_report_sealed_entity_provider
          WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 AND payload_sha256=$4
            AND record_key IN ($5,$6) ORDER BY record_key COLLATE \"C\" LIMIT 1",
          &[&c,&g,&op,&sha,&plain,&exact]).map_err(pg)?.get(0);
        matched=Some((revision.clone(),key,sha.to_owned()));break;
    }
    let Some((revision,key,sha))=matched else{
        return Ok(json!({"status":"held_no_compatible_sealed_registered_source","demand_ref":demand,"candidate_only":true,"proof_payment_created":false}));
    };
    let result=nominate_selected_on_anchor(tx,c,&revision,g,op,&Value::Null,Some(delta),Some((&key,&sha)),demands)?;
    Ok(result)
}
pub fn nominate_native_registered_demand(config:&DatabaseConfig,c:&str,g:&str,op:&str,demand:&str)->Result<Value,String>{
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    let (delta,article)=lock_registered_representation(&mut tx,c,g,op)?;
    let demands=sensiblaw_formal_proof_bridge::load_open_demands_tx(&mut tx,&[demand.to_owned()]).map_err(|e|e.to_string())?;
    let result=nominate_one_live_on_anchor(&mut tx,c,g,op,&delta,&article,demands)?;
    tx.commit().map_err(pg)?;Ok(result)
}

// Shared nomination candidate predicate: both traversal and the serializable
// receiver use the same source incidence and immutable nomination anti-join.
// Plain provider keys are only candidates; exact RDF revision is checked
// by nominate_one_live_on_anchor before any nomination can be written.
const REGISTERED_CATCHUP_CANDIDATE:&str=r#"
    d.consumer_ref=anchor.consumer_ref AND o.is_open
    AND NOT EXISTS(SELECT 1 FROM execution.slr_source_report_registered_work w
      WHERE w.consumer_ref=anchor.consumer_ref AND w.campaign_ref=anchor.campaign_ref
        AND w.operation_ref=anchor.operation_ref AND w.demand_ref=d.demand_ref)
    AND (anchor.source_revision_ref=ANY(d.source_revision_refs) OR EXISTS(
      SELECT 1 FROM unnest(d.source_revision_refs) v(revision)
      JOIN ingest.source_report_sealed_entity_provider p
        ON p.consumer_ref=anchor.consumer_ref AND p.campaign_ref=anchor.campaign_ref
       AND p.operation_ref=anchor.operation_ref
       AND (p.record_key=to_json(split_part(v.revision,':',2))::text
            OR p.record_key='['||to_json(split_part(v.revision,':',2))::text||','||split_part(v.revision,':',4)||']')
      WHERE v.revision ~ '^wikidata:Q[1-9][0-9]*:oldid:[1-9][0-9]* is the durable
/// catch-up frontier; no second queue or local cursor authority. Query only
/// demands with an original source coordinate that could match this operation.
/// Exact RDF revision still checked by the original selected receiver.
pub fn catchup_native_registered_source_work(config:&DatabaseConfig,c:&str,g:&str,op:&str,after:&str,limit:i64)->Result<Value,String>{
    if !(1..=64).contains(&limit){return Err("registered catch-up bound".into());}
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    let (delta,article)=lock_registered_representation(&mut tx,c,g,op)?;
    let sql=format!(r#"SELECT d.demand_ref FROM formal_bridge.demand d
      JOIN legal_controversy.proof_obligation o USING(obligation_ref)
      CROSS JOIN (SELECT $1::text consumer_ref,$2::text campaign_ref,
        $3::text operation_ref,$4::text source_revision_ref) anchor
      WHERE {} AND d.demand_ref COLLATE "C">$5
      ORDER BY d.demand_ref COLLATE "C" LIMIT $6"#,REGISTERED_CATCHUP_CANDIDATE);
    let rows=tx.query(&sql,&[&c,&g,&op,&article,&after,&(limit+1)]).map_err(pg)?;
    let more=rows.len()>limit as usize;
    let ids=rows.into_iter().take(limit as usize).map(|r|r.get::<_,String>(0)).collect::<Vec<_>>();
    let demands=sensiblaw_formal_proof_bridge::load_open_demands_tx(&mut tx,&ids).map_err(|e|e.to_string())?;
    let mut results=Vec::new();let mut inserted=0u64;
    for demand in demands{
        let id=demand.demand_ref.clone();
        let result=nominate_one_live_on_anchor(&mut tx,c,g,op,&delta,&article,vec![demand])?;
        inserted+=result["count"].as_u64().unwrap_or(0);
        results.push(json!({"demand_ref":id,"result":result}));
    }
    tx.commit().map_err(pg)?;
    Ok(json!({"operation_ref":op,"examined":ids.len(),"new_nominations":inserted,"more_candidates":more,
        "next_after":if more{ids.last().cloned()}else{None},"results":results,
        "live_registry_recheck_required":true,"global_frontier_complete":false,"candidate_only":true,"proof_payment_created":false}))
}

/// Exact historical nomination readback only. Consumers must reopen the
/// original live demand and use the existing authenticated wake/coverage
/// owner; this receipt is never authority or a payment.
pub fn inspect_native_registered_source_work(config:&DatabaseConfig,c:&str,g:&str,op:&str)->Result<Value,String>{
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let work=reopen_on_tx(&mut tx,c,g,op)?;tx.rollback().map_err(pg)?;
    Ok(json!({"work":work,"candidate_only":true,"live_revalidation_required":true}))
}

/// Bind every original live demand coordinate, not merely residual/proposition.
/// A positive publication nomination is not a proof, nor permission to invent
/// an evidence locator or substitute an authenticated receipt from another job.
pub(crate) fn check_nomination_matches_wake(n:&Value,w:&Value)->Result<(),String>{
    if n["schema"]!="slr.registered-source-publication-work.v1"||n["candidate_only"]!=true
        ||n["proof_payment_created"]!=false||n["revision_invalidation_paid"]!=false
        ||n["consumer_re_evaluation_required"]!=true||n["same_snapshot_consumer_admission_paid"]!=false{
        return Err("invalid registered source work boundary".into());}
    for key in ["consumer_ref","demand_ref","obligation_ref","pnf_revision_ref","residual_ref",
        "proposition_ref","statement_digest","source_revision_refs","dependent_refs"]{
        if n.get(key).is_none()||n[key]!=w[key]{return Err(format!("registered work changed live {key}"));}
    }
    if w["formal_premise_observed_authenticated"]!=true
        ||!n["source_revision_refs"].as_array().is_some_and(|a|a.contains(&n["source_revision_ref"])){
        return Err("registered work source or authenticated premise missing".into());
    }
    Ok(())
}

/// Explicit consumer handoff for one original positive source nomination.
/// Reopen its sealed source step and exact authenticated evidence in the same
/// serializable transaction as the existing wake/guarded-licence receiver.
/// General revision invalidation and independent coverage remain unpaid.
/// Repeated invocations retain the original wake attempt history.
pub fn record_native_registered_source_work_wake(config:&DatabaseConfig,c:&str,g:&str,
    work_ref:&str,evidence:&str,locator:&crate::RefereeReceiptLocator,
    checker:Option<&dyn Fn(&Value)->Result<Value,String>>)->Result<Value,String>{
    if [c,g,work_ref,evidence].iter().any(|s|s.trim().is_empty()){
        return Err("missing registered source work/evidence scope".into());
    }
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    let n=reopen_sealed_registered_work_on_tx(&mut tx,c,g,work_ref)?;
    let residual=field(&n,"residual_ref")?;let proposition=field(&n,"proposition_ref")?;
    // The original receiver loads and validates the live open demand from
    // the authenticated evidence; check every nominated coordinate BEFORE
    // it can write any consumer projection, licence, or wake attempt.
    let wake=crate::source_report_routing_store::record_recursive_formal_wake_checked_on_tx(
        &mut tx,c,residual,proposition,evidence,locator,checker,Some(&n))?;
    tx.commit().map_err(pg)?;
    Ok(wake)
}


fn reopen_sealed_registered_work_on_tx(tx:&mut Transaction<'_>,c:&str,g:&str,work_ref:&str)->Result<Value,String>{
    let row=tx.query_opt("SELECT w.nomination,w.demand_ref,w.operation_ref,w.source_revision_ref,
          w.published_step_ref,w.representation_delta_ref
        FROM execution.slr_source_report_registered_work_sealed w
        WHERE w.consumer_ref=$1 AND w.campaign_ref=$2 AND w.work_ref=$3",
        &[&c,&g,&work_ref]).map_err(pg)?.ok_or("unknown sealed registered source work")?;
    let n:Value=row.get(0);
    if hash(&n)?!=work_ref||n["consumer_ref"]!=c||n["campaign_ref"]!=g
        ||n["demand_ref"]!=row.get::<_,String>(1)||n["operation_ref"]!=row.get::<_,String>(2)
        ||n["source_revision_ref"]!=row.get::<_,String>(3)
        ||if n.get("representation_delta_ref").is_some(){n["representation_delta_ref"]!=json!(row.get::<_,Option<String>>(5))}
          else{n["step_ref"]!=json!(row.get::<_,Option<String>>(4))}{
        return Err("registered work inverse mismatch".into());
    }
    verify_registered_entity_anchor_on_tx(tx,&n)?;
    Ok(n)
}

/// Discover and consume the independently issued demand-specific receipt.
/// Does not publish a referee receipt from JMD inventory JSON or grant a
/// consumer the referee role. Same sealed nomination, same serializable
/// payment/wake owner; missing receipt is an explicit hold.
pub fn record_native_registered_jmd_referee(config:&DatabaseConfig,c:&str,g:&str,work_ref:&str)->Result<Value,String>{
    // Historical compatibility only; a modern checked product must use
    // its independently bound application and preparation guard.
    record_native_registered_jmd_referee_inner(config,c,g,work_ref,None,false)
}

/// Retain the previous API shape without a production bypass.
pub fn record_native_registered_jmd_referee_guarded(_config:&DatabaseConfig,_c:&str,_g:&str,work_ref:&str,
    _op:&str,_q:&str,_rev:u64,_head:&str,_expected:&str)->Result<Value,String>{
    Ok(json!({"status":"held_checked_product_binding_required","work_ref":work_ref,"proof_payment_created":false}))
}
fn sha256_coordinate(s:&str)->bool{
    let s=s.strip_prefix("sha256:").unwrap_or(s);
    s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))
}
fn bare_sha256(s:&str)->&str{s.strip_prefix("sha256:").unwrap_or(s)}

/// Trusted issuer login is deliberately different from the runtime reader.
pub(crate) fn require_jmd_issuer(tx:&mut Transaction<'_>)->Result<(),String>{
    let allowed:bool=tx.query_one("SELECT current_user=session_user
      AND has_table_privilege(current_user,'formal.referee_receipt','SELECT')
      AND has_table_privilege(current_user,'formal.referee_receipt','INSERT')
      AND NOT EXISTS(SELECT 1 FROM pg_roles r WHERE pg_has_role(session_user,r.oid,'MEMBER')
        AND (r.rolsuper OR r.rolcreatedb OR r.rolcreaterole OR r.rolreplication OR r.rolbypassrls OR has_table_privilege(r.oid,'formal.referee_receipt','UPDATE,DELETE,TRUNCATE,TRIGGER')
          OR has_any_column_privilege(r.oid,'formal.referee_receipt','UPDATE')
          OR has_schema_privilege(r.oid,'formal','CREATE')
          OR has_table_privilege(r.oid,'formal_bridge.demand','INSERT,UPDATE,DELETE,TRUNCATE,TRIGGER')
          OR has_any_column_privilege(r.oid,'formal_bridge.demand','INSERT,UPDATE')
          OR has_table_privilege(r.oid,'formal_bridge.evidence','INSERT,UPDATE,DELETE,TRUNCATE,TRIGGER')
          OR has_any_column_privilege(r.oid,'formal_bridge.evidence','INSERT,UPDATE')
          OR has_table_privilege(r.oid,'execution.slr_source_report_registered_work','INSERT,UPDATE,DELETE,TRUNCATE,TRIGGER')
          OR has_any_column_privilege(r.oid,'execution.slr_source_report_registered_work','INSERT,UPDATE')
          OR has_schema_privilege(r.oid,'formal_bridge','CREATE')
          OR has_schema_privilege(r.oid,'execution','CREATE')))
      AND NOT EXISTS(SELECT 1 FROM pg_auth_members m JOIN pg_roles r ON r.oid=m.member
        WHERE pg_has_role(session_user,r.oid,'MEMBER') AND m.admin_option)
      AND has_table_privilege(current_user,'corpus.canonical_content','SELECT')
      AND has_table_privilege(current_user,'corpus.canonical_content','INSERT')
      AND NOT EXISTS(
        SELECT 1 FROM pg_roles r CROSS JOIN pg_class t JOIN pg_namespace s ON s.oid=t.relnamespace
        WHERE pg_has_role(session_user,r.oid,'MEMBER') AND s.nspname NOT IN ('pg_catalog','information_schema') AND s.nspname NOT LIKE 'pg_toast%' AND s.nspname NOT LIKE 'pg_temp_%'
          AND t.relkind IN ('r','p','v','m','f') AND (
            has_table_privilege(r.oid,t.oid,'UPDATE,DELETE,TRUNCATE,TRIGGER')
            OR has_any_column_privilege(r.oid,t.oid,'UPDATE')
            OR ((r.rolname<>session_user OR (s.nspname,t.relname) NOT IN (('formal','referee_receipt'),('corpus','canonical_content')))
              AND (has_table_privilege(r.oid,t.oid,'INSERT') OR has_any_column_privilege(r.oid,t.oid,'INSERT')))))
      AND NOT EXISTS(SELECT 1 FROM pg_roles r CROSS JOIN pg_namespace s
         WHERE pg_has_role(session_user,r.oid,'MEMBER') AND s.nspname NOT IN ('pg_catalog','information_schema') AND s.nspname NOT LIKE 'pg_toast%' AND s.nspname NOT LIKE 'pg_temp_%'
           AND has_schema_privilege(r.oid,s.oid,'CREATE'))
      AND NOT EXISTS(SELECT 1 FROM pg_proc p JOIN pg_namespace s ON s.oid=p.pronamespace
        WHERE p.prosecdef AND s.nspname NOT IN ('pg_catalog','information_schema')
          AND EXISTS(SELECT 1 FROM pg_roles r WHERE pg_has_role(session_user,r.oid,'MEMBER')
            AND has_schema_privilege(r.oid,s.oid,'USAGE') AND has_function_privilege(r.oid,p.oid,'EXECUTE')))",
      &[]).map_err(pg)?.get(0);
    if !allowed{return Err("held_independent_issuer_role_required".into());}
    Ok(())
}
pub fn check_native_jmd_issuer(config:&DatabaseConfig)->Result<(),String>{
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
    let mut tx=db.transaction().map_err(pg)?;
    require_jmd_issuer(&mut tx)?;tx.rollback().map_err(pg)
}

/// Coalesce an exact checked mathematical product before any kernel work.
/// The original PG connection owns the lock; process exit releases it.
pub struct NativeJmdIssuerFence{_db:postgres::Client}
impl NativeJmdIssuerFence{
    pub fn try_open(config:&DatabaseConfig,candidate:&Value,environment:&str)->Result<Option<Self>,String>{
        if !sha256_coordinate(environment){return Err("invalid trusted environment".into());}
        let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
        let mut tx=db.transaction().map_err(pg)?;
        require_jmd_issuer(&mut tx)?;tx.rollback().map_err(pg)?;
        let key=format!("slr:independent-jmd:{}:{environment}",hash(candidate)?);
        let locked:bool=db.query_one("SELECT pg_try_advisory_lock(hashtextextended($1,53))",&[&key]).map_err(pg)?.get(0);
        Ok(if locked{Some(Self{_db:db})}else{None})
    }
}

/// Look up a previously issued mathematical product, never a foreign
/// application. The issuer must rebind a current exact preparation.
pub fn read_issuer_compatible_jmd_product(config:&DatabaseConfig,candidate:&Value,environment:&str)->Result<Option<Value>,String>{
    if !sha256_coordinate(environment){return Err("invalid trusted environment".into());}
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    require_jmd_issuer(&mut tx)?;
    let sha=hash(candidate)?;
    let rows=tx.query("SELECT DISTINCT ON (receipt_json->'slr_checked_product_binding'->'product') receipt_json
      FROM formal.referee_receipt WHERE receipt_json @> jsonb_build_object(
        'status','verified','kernel_handoff_eligible',true,'authority_kind','isolated_kernel_check',
        'candidate_only',false,'establishes_proof',true,
        'reference_binding',jsonb_build_object('locator_kind','slr-generated-jmd-v1','authenticated_local_referee',true),
        'slr_checked_product_binding',jsonb_build_object('product',jsonb_build_object(
          'candidate_product_sha256',$1::text,'nix_environment_sha256',$2::text)))
      LIMIT 2",&[&sha,&environment]).map_err(pg)?;
    if rows.len()>1{return Err("conflicting independently issued mathematical products".into());}
    let result=if let Some(row)=rows.first(){
        let raw:Value=row.get(0);let app=&raw["slr_jmd_application_binding"];
        let product=&raw["slr_checked_product_binding"]["product"];
        validate_checked_product(&raw,candidate,field(app,"checked_product_sha256")?,
          field(app,"work_ref")?,field(app,"preparation_readset_sha256")?,field(app,"demand_ref")?,
          field(&candidate["coordinates"],"statement_digest")?,field(product,"artifact_digest")?)?;
        Some(product.clone())
    }else{None};
    tx.rollback().map_err(pg)?;Ok(result)
}

/// Exact existing application replay. The trusted issuer does not reopen or
/// recompile mathematical artifacts merely to issue an identical receipt.
pub fn read_issuer_existing_jmd_application(config:&DatabaseConfig,candidate:&Value,work:&str,expected:&str,demand:&str,environment:&str)->Result<Option<Value>,String>{
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    require_jmd_issuer(&mut tx)?;
    let sha=hash(candidate)?;
    let rows=tx.query("SELECT receipt_json FROM formal.referee_receipt WHERE receipt_json @> jsonb_build_object(
      'status','verified','kernel_handoff_eligible',true,'authority_kind','isolated_kernel_check','candidate_only',false,'establishes_proof',true,
      'reference_binding',jsonb_build_object('locator_kind','slr-generated-jmd-v1','authenticated_local_referee',true),
      'slr_jmd_application_binding',jsonb_build_object('work_ref',$1::text,'demand_ref',$2::text,
        'preparation_readset_sha256',$3::text,'candidate_product_sha256',$4::text),
      'slr_checked_product_binding',jsonb_build_object('product',jsonb_build_object('nix_environment_sha256',$5::text))) LIMIT 2",
      &[&work,&demand,&expected,&sha,&environment]).map_err(pg)?;
    if rows.len()>1{return Err("conflicting exact independent applications".into());}
    let result=if let Some(row)=rows.first(){
        let raw:Value=row.get(0);let app=&raw["slr_jmd_application_binding"];
        let product=&raw["slr_checked_product_binding"]["product"];
        let checked=field(app,"checked_product_sha256")?;
        validate_checked_product(&raw,candidate,checked,work,expected,demand,field(&candidate["coordinates"],"statement_digest")?,field(product,"artifact_digest")?)?;
        compiled_inventory(product)?;
        let mut result=json!({"status":"independent_application_already_issued","work_ref":work,"checked_product_sha256":checked,
          "evidence_ref":raw["slr_premise_binding"]["evidence_ref"],"new_receipt":false,"kernel_invocations":0,
          "consumer_admission_paid":false,"compatible_checked_product_reused":true});
        if candidate["domain"]=="gwb-original-multilingual-office-pair"{
            result["reciprocal_binding"]=raw["slr_reciprocal_query_binding"].clone();
            result["reciprocal_answer"]=raw["slr_reciprocal_query_answer"].clone();
        }
        Some(result)
    }else{None};
    tx.rollback().map_err(pg)?;Ok(result)
}

/// Every generated module part belongs to the protected product, not the
/// application. The original corpus byte owner is the durable payload.
fn compiled_inventory(product:&Value)->Result<std::collections::BTreeMap<String,String>,String>{
    let rows=product["compiled_module_content"].as_object().ok_or("held_missing_compiled_inventory")?;
    let leaf=field(product,"leaf_source_sha256")?;
    if rows.is_empty()||rows.len()>129||rows.get(leaf)!=Some(&product["compiled_artifacts"]){
        return Err("foreign compiled inventory".into());}
    let mut files=std::collections::BTreeMap::new();
    for (module,parts) in rows{
        if module.len()!=64||!sha256_coordinate(module){return Err("invalid compiled module coordinate".into());}
        let parts=parts.as_object().ok_or("invalid compiled module parts")?;
        if !parts.contains_key("olean")||parts.keys().any(|k|!matches!(k.as_str(),"olean"|"olean.private"|"olean.server")){
            return Err("invalid compiled artifact parts".into());}
        for (kind,h) in parts{
            let h=h.as_str().filter(|s|s.len()==64&&sha256_coordinate(s)).ok_or("invalid compiled digest")?;
            files.insert(format!("Jmd_{module}.{kind}"),h.to_owned());
        }
    }
    Ok(files)
}
fn read_compiled_bytes(tx:&mut Transaction<'_>,digest:&str)->Result<Vec<u8>,String>{
    let key=format!("canonical:sha256:{digest}");
    let row=tx.query_opt("SELECT payload,uncompressed_byte_length,encode(content_sha256,'hex'),encoding_ref,normalization_ref,compression_ref
      FROM corpus.canonical_content WHERE canonical_ref=$1",&[&key]).map_err(pg)?.ok_or("held_missing_checked_artifact_bytes")?;
    let size:i64=row.get(1);
    if !(1..=64*1024*1024).contains(&size)||row.get::<_,String>(2)!=digest
        ||row.get::<_,String>(3)!="binary"||row.get::<_,String>(4)!="identity"||row.get::<_,Option<String>>(5).is_some(){
        return Err("foreign checked artifact canonical coordinate".into());}
    let bytes:Vec<u8>=row.get::<_,Option<Vec<u8>>>(0).ok_or("held_evicted_checked_artifact_bytes")?;
    if bytes.len() as i64!=size||format!("{:x}",Sha256::digest(&bytes))!=digest{return Err("changed compiled bytes".into());}
    Ok(bytes)
}
pub fn read_issuer_jmd_artifacts(config:&DatabaseConfig,product:&Value)->Result<std::collections::BTreeMap<String,Vec<u8>>,String>{
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    require_jmd_issuer(&mut tx)?;
    let h=hash(product)?;
    let exists:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM formal.referee_receipt
      WHERE receipt_json->'slr_checked_product_binding'->>'checked_product_sha256'=$1
        AND receipt_json->'slr_checked_product_binding'->'product'=$2)",&[&h,product]).map_err(pg)?.get(0);
    if !exists{return Err("unissued checked product".into());}
    let mut out=std::collections::BTreeMap::new();let mut total=0usize;
    for (name,digest) in compiled_inventory(product)?{
        let bytes=read_compiled_bytes(&mut tx,&digest)?;
        total=total.checked_add(bytes.len()).ok_or("compiled bytes overflow")?;
        if total>256*1024*1024{return Err("compiled bundle bound".into());}
        out.insert(name,bytes);
    }
    tx.rollback().map_err(pg)?;Ok(out)
}
fn retain_compiled_bytes(tx:&mut Transaction<'_>,product:&Value,bytes:Option<&std::collections::BTreeMap<String,Vec<u8>>>)->Result<(),String>{
    let files=compiled_inventory(product)?;
    if let Some(bytes)=bytes{
        if files.len()!=bytes.len(){return Err("compiled bundle membership mismatch".into());}
        let mut total=0usize;
        for (name,digest) in &files{
            let raw=bytes.get(name).ok_or("missing compiled member")?;
            total=total.checked_add(raw.len()).ok_or("compiled bytes overflow")?;
            if raw.is_empty()||raw.len()>64*1024*1024||total>256*1024*1024{return Err("compiled bundle bound".into());}
            let sha=Sha256::digest(raw);
            if format!("{sha:x}")!=*digest{return Err("foreign compiled digest".into());}
            let key=format!("canonical:sha256:{digest}");let size=raw.len() as i64;
            tx.execute("INSERT INTO corpus.canonical_content(canonical_ref,content_sha256,encoding_ref,normalization_ref,compression_ref,payload,uncompressed_byte_length)
              VALUES($1,$2,'binary','identity',NULL,$3,$4) ON CONFLICT(content_sha256,encoding_ref,normalization_ref) DO NOTHING",
              &[&key,&&sha[..],&raw,&size]).map_err(pg)?;
        }
    }
    for (name,digest) in files{
        let raw=read_compiled_bytes(tx,&digest)?;
        if bytes.and_then(|m|m.get(&name)).is_some_and(|b|b!=&raw){return Err("compiled canonical collision".into());}
    }
    Ok(())
}

/// Issue only from the separately deployed trusted native referee. This
/// function is not callable by the normal runtime role. The trusted caller
/// regenerated source and checked the kernel, or reopened a protected exact
/// product; a fresh live preparation is checked again in the write tx.
pub fn issue_native_jmd_application(config:&DatabaseConfig,c:&str,g:&str,op:&str,q:&str,rev:u64,
    head:&str,work:&str,expected:&str,candidate:&Value,product:&Value,
    compiled:Option<&std::collections::BTreeMap<String,Vec<u8>>>)->Result<Value,String>{
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    require_jmd_issuer(&mut tx)?;
    let n=reopen_sealed_registered_work_on_tx(&mut tx,c,g,work)?;
    let d=sensiblaw_formal_proof_bridge::load_open_demand_tx(&mut tx,field(&n,"demand_ref")?).map_err(|e|e.to_string())?;
    if n["operation_ref"]!=op||d.consumer_ref!=c||d.target_prover!="jmd"
        ||d.statement_language!="jmd-recorded-premise-v1"||d.requested_result_kind!="formal-proof"{
        return Err("foreign independent issuance demand".into());}
    let snapshot=crate::indexed_jmd_checkpoint::read_indexed_jmd_preparation_snapshot_tx(
        &mut tx,c,g,op,q,rev,head,&[work.to_owned()])?;
    let coords=&candidate["coordinates"];
    let revision=format!("wikidata:{q}:oldid:{rev}");
    if snapshot.work_readset_sha256(work)?!=expected||coords["golden_head"]!=head
        ||coords["source_revision_ref"]!=revision||coords["statement_digest"]!=d.statement_digest
        ||coords["input_sha256"]!=format!("{:x}",Sha256::digest(&snapshot.raw)){
        return Err("held_changed_independent_preparation".into());}
    let issued=issue_checked_application_on_tx(&mut tx,&d,head,work,expected,candidate,product,compiled,&revision,None)?;
    tx.commit().map_err(pg)?;Ok(issued)
}

/// The shared protected publication owner. Both domain routes must first
/// independently regenerate exact registered work in the serializable tx.
/// No runtime-callable entrypoint bypasses the issuer role gate.
pub(crate) fn issue_checked_application_on_tx(tx:&mut Transaction<'_>,
    d:&sensiblaw_formal_proof_bridge::FormalProofDemand,head:&str,work:&str,expected:&str,
    candidate:&Value,product:&Value,compiled:Option<&std::collections::BTreeMap<String,Vec<u8>>>,
    revision:&str,pair:Option<(&crate::PersistedRelationalFamily,&Value)>)->Result<Value,String>{
    if d.obligation_ref.starts_with(sensiblaw_formal_proof_bridge::SOURCE_PAIR_OBLIGATION_PREFIX)!=pair.is_some(){
        return Err("foreign checked product application domain".into());}
    let candidate_sha=hash(candidate)?;let checked=hash(product)?;
    let leaf=field(product,"leaf_source_sha256")?;let artifact=field(product,"artifact_digest")?;
    if ![leaf,artifact,field(product,"nix_environment_sha256")?].iter().all(|s|s.len()==64&&sha256_coordinate(s))
        ||product["compiled_artifacts"]["olean"]!=artifact
        ||!field(product,"artifact_root")?.starts_with("/nix/store/"){
        return Err("invalid independently retained artifact identity".into());}
    // Versioned generated artifact namespace, NOT a claim that the leaf is
    // a Git blob at this path. The pinned repo/head is the proof-owner import.
    let repo="chboishabba/dashi_lean4";
    let path=format!("generated/slr-jmd/v1/Jmd_{leaf}.lean");
    let app=json!({"schema":"slr.jmd-checked-application.v1","work_ref":work,
        "demand_ref":d.demand_ref,"preparation_readset_sha256":expected,
        "candidate_product_sha256":candidate_sha,"checked_product_sha256":checked});
    let thread=format!("slr-jmd-v1:{}",hash(&app)?);
    let evidence=format!("formal-evidence:slr-jmd-v1:{}",hash(&app)?);
    let artifact_ref=format!("nix-checked-lean:{}",artifact);
    let dependencies=vec![format!("sha256:{}",field(product,"dependency_digest")?),format!("sha256:{}",field(product,"nix_environment_sha256")?)];
    let premise=json!({"demand_ref":d.demand_ref,"obligation_ref":d.obligation_ref,"consumer_ref":d.consumer_ref,
        "pnf_revision_ref":d.pnf_revision_ref,"statement_digest":d.statement_digest,"result_kind":d.requested_result_kind,
        "source_revisions":d.source_revision_refs,"artifact_digest":artifact,"checker_revision":product["nix_environment_sha256"],
        "dependencies":dependencies,"residual_ref":d.residual_ref,"proposition_ref":d.proposition_ref,"da51_address":d.da51_address,
        "artifact_ref":artifact_ref,"source_revision":revision,"evidence_ref":evidence,"producer":"slr-native-jmd",
        "checker":"slr-independent-nix-lean-v1","statement_language":d.statement_language,"target_prover":d.target_prover,
        "dependent_refs":d.dependent_refs});
    let mut receipt=json!({"status":"verified","kernel_handoff_eligible":true,"authority_kind":"isolated_kernel_check",
        "candidate_only":false,"establishes_proof":true,
        "handoff":{"subject_commit":head,"authority_kind":"isolated_kernel_check","candidate_only":false,"establishes_proof":true,
            "source_digest":leaf,"artifact_digest":artifact,"checker_digest":product["checker_digest"],"dependency_digest":product["dependency_digest"]},
        "reference_binding":{"repo":repo,"sha":head,"path":path,"canonical_thread_id":thread,
            "authenticated_local_referee":true,"locator_kind":"slr-generated-jmd-v1","generated_source_sha256":leaf},
        "slr_premise_binding":premise,"slr_checked_product_binding":{"schema":"slr.checked-product-binding.v1",
            "checked_product_sha256":checked,"product":product},"slr_jmd_application_binding":app});
    if let Some((family,p))=pair{
        let l=field(&p["left"],"selector_ref")?;let r=field(&p["right"],"selector_ref")?;
        let query=field(p,"query_ref")?;let answer=&p["candidate_answer"];
        let binding=crate::relational_family::reciprocal_proof_binding(family,l,r,query,
            &d.statement_digest,&evidence,answer).map_err(|e|e.to_string())?;
        if d.target_prover!="lean"||d.statement_language!="lean4"||d.consumer_ref!=family.projection.consumer_ref
            ||d.source_revision_refs!=vec![field(&binding,"left_source_revision_ref")?.to_owned(),
                                           field(&binding,"right_source_revision_ref")?.to_owned()]
            ||binding["forward_comparison_ref"]!=p["forward_comparison_ref"]
            ||binding["backward_comparison_ref"]!=p["backward_comparison_ref"]{
            return Err("foreign exact GWB pair receipt binding".into());}
        receipt["slr_reciprocal_query_binding"]=binding;
        receipt["slr_reciprocal_query_answer"]=answer.clone();
    }
    validate_checked_product(&receipt,candidate,&checked,work,expected,&d.demand_ref,&d.statement_digest,artifact)?;
    retain_compiled_bytes(tx,product,compiled)?;
    let inserted=tx.execute("INSERT INTO formal.referee_receipt(repo,sha,path,canonical_thread_id,receipt_json)
        VALUES($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING",&[&repo,&head,&path,&thread,&receipt]).map_err(pg)?;
    let actual:Value=tx.query_one("SELECT receipt_json FROM formal.referee_receipt WHERE repo=$1 AND sha=$2 AND path=$3 AND canonical_thread_id=$4",
        &[&repo,&head,&path,&thread]).map_err(pg)?.get(0);
    if actual!=receipt{return Err("conflicting independent application receipt".into());}
    Ok(json!({"status":"independent_application_issued","work_ref":work,"checked_product_sha256":checked,
        "new_receipt":inserted==1,"evidence_ref":evidence,"consumer_admission_paid":false,
        "locator":{"repo":repo,"sha":head,"path":path,"canonical_thread_id":thread}}))
}

struct ProductGuard<'a>{
    op:&'a str,q:&'a str,rev:u64,head:&'a str,expected:&'a str,
    candidate:&'a Value,checked:Option<&'a str>,
}

/// Production receiver. A candidate cannot grant itself proof authority:
/// both the independently issued product and its exact application binding
/// must be reopened from the original protected referee store.
pub fn record_native_registered_jmd_checked_product(config:&DatabaseConfig,c:&str,g:&str,work_ref:&str,
    op:&str,q:&str,rev:u64,head:&str,expected:&str,candidate:&Value,checked:&str)->Result<Value,String>{
    if ![expected,checked,work_ref].iter().all(|s|s.len()==64&&sha256_coordinate(s)){
        return Err("invalid checked application coordinate".into());
    }
    record_native_registered_jmd_referee_inner(config,c,g,work_ref,Some(ProductGuard{
        op,q,rev,head,expected,candidate,checked:Some(checked)}),false)
}

/// Discover and admit an already independently issued compatible application
/// without an operator-supplied digest. No issuance privilege is granted.
pub fn record_native_registered_jmd_available_product(config:&DatabaseConfig,c:&str,g:&str,work_ref:&str,
    op:&str,q:&str,rev:u64,head:&str,expected:&str,candidate:&Value)->Result<Value,String>{
    if ![expected,work_ref].iter().all(|s|s.len()==64&&sha256_coordinate(s)){
        return Err("invalid checked application coordinate".into());
    }
    record_native_registered_jmd_referee_inner(config,c,g,work_ref,Some(ProductGuard{
        op,q,rev,head,expected,candidate,checked:None}),false)
}

/// Read-only reopening of the same protected product/application for a
/// pending registered demand. No payment, wake, or proof issuance.
pub fn read_native_registered_jmd_checked_product(config:&DatabaseConfig,c:&str,g:&str,work_ref:&str,
    op:&str,q:&str,rev:u64,head:&str,expected:&str,candidate:&Value,checked:&str)->Result<Value,String>{
    if ![expected,checked,work_ref].iter().all(|s|s.len()==64&&sha256_coordinate(s)){
        return Err("invalid checked application coordinate".into());
    }
    record_native_registered_jmd_referee_inner(config,c,g,work_ref,Some(ProductGuard{
        op,q,rev,head,expected,candidate,checked:Some(checked)}),true)
}

/// Validate only data read from the independent receipt in production.
/// Pure validation alone confers no authority. The policy admits the
/// standard Lean classical axioms, never sorryAx or arbitrary axioms.
pub(crate) fn validate_checked_product(raw:&Value,candidate:&Value,checked:&str,work:&str,
    expected:&str,demand:&str,statement:&str,artifact:&str)->Result<Value,String>{
    if candidate["schema"]!="slr.jmd-mathematical-candidate-product.v1"{
        return Err("foreign mathematical candidate schema".into());
    }
    let candidate_sha=hash(candidate)?;
    let coords=&candidate["coordinates"];
    if coords["statement_digest"]!=statement{return Err("foreign candidate statement".into());}
    let binding=&raw["slr_checked_product_binding"];
    let product=&binding["product"];
    if binding["schema"]!="slr.checked-product-binding.v1"||binding["checked_product_sha256"]!=checked
        ||hash(product)?!=checked||product["schema"]!="slr.checked-lean-product.v1"
        ||product["candidate_product_sha256"]!=candidate_sha
        ||product["statement_digest"]!=statement||product["theorem"]!=coords["theorem"]
        ||product["leaf_source_sha256"]!=coords["lean_source_sha256"]
        ||product["axiom_policy"]!="slr.lean-standard-axioms.v1"
        ||product["artifact_digest"]!=artifact{
        return Err("foreign independently checked product".into());
    }
    for k in ["candidate_product_sha256","leaf_source_sha256","artifact_digest","checker_digest",
        "dependency_digest","toolchain_sha256","elaborated_type_sha256","proof_witness_sha256"]{
        if !sha256_coordinate(field(product,k)?){return Err(format!("invalid checked product {k}"));}
    }
    let axioms=product["axioms"].as_array().ok_or("missing independent axiom observation")?;
    let mut prev=None;
    for a in axioms{
        let a=a.as_str().ok_or("invalid axiom name")?;
        if !matches!(a,"Classical.choice"|"Quot.sound"|"propext")||prev.is_some_and(|p:&str|p>=a){
            return Err("independent axiom policy rejected product".into());
        }
        prev=Some(a);
    }
    let handoff=&raw["handoff"];
    for k in ["artifact_digest","checker_digest","dependency_digest"]{
        if product[k]!=handoff[k]{return Err(format!("foreign referee handoff {k}"));}
    }
    if bare_sha256(field(handoff,"source_digest")?)!=field(product,"leaf_source_sha256")?{
        return Err("foreign independently checked leaf source".into());
    }
    let app=json!({"schema":"slr.jmd-checked-application.v1","work_ref":work,
        "demand_ref":demand,"preparation_readset_sha256":expected,
        "candidate_product_sha256":candidate_sha,"checked_product_sha256":checked});
    if raw["slr_jmd_application_binding"]!=app{return Err("foreign independent preparation/application binding".into());}
    Ok(json!({"checked_product_sha256":checked,"candidate_product_sha256":candidate_sha,
        "application":app,"product":product}))
}
fn record_native_registered_jmd_referee_inner(config:&DatabaseConfig,c:&str,g:&str,work_ref:&str,
    guard:Option<ProductGuard<'_>>,read_only:bool)->Result<Value,String>{
    if [c,g,work_ref].iter().any(|s|s.trim().is_empty()){return Err("missing JMD referee work scope".into());}
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable).read_only(read_only).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    let n=reopen_sealed_registered_work_on_tx(&mut tx,c,g,work_ref)?;
    let d=sensiblaw_formal_proof_bridge::load_open_demand_tx(&mut tx,field(&n,"demand_ref")?).map_err(|e|e.to_string())?;
    if d.target_prover!="jmd"||d.consumer_ref!=c{return Err("foreign JMD referee demand".into());}
    let candidate_sha=guard.as_ref().map(|g|hash(g.candidate)).transpose()?;
    if let Some(guard)=guard.as_ref(){
        let ProductGuard{op,q,rev,head,expected,candidate,..}=*guard;
        if n["operation_ref"]!=op{return Err("foreign guarded preparation operation".into());}
        let snapshot=crate::indexed_jmd_checkpoint::read_indexed_jmd_preparation_snapshot_tx(
            &mut tx,c,g,op,q,rev,head,&[work_ref.to_owned()])?;
        let coords=&candidate["coordinates"];
        if coords["golden_head"]!=head||coords["statement_digest"]!=d.statement_digest
            ||coords["source_revision_ref"]!=format!("wikidata:{q}:oldid:{rev}")
            ||coords["input_sha256"]!=format!("{:x}",Sha256::digest(&snapshot.raw)){
            return Err("candidate does not bind the reopened original source and demand".into());
        }
        let observed=snapshot.work_readset_sha256(work_ref)?;
        if observed!=expected{
            tx.rollback().map_err(pg)?;
            return Ok(json!({"status":"held_changed_preparation","work_ref":work_ref,
                "expected_snapshot_sha256":expected,"observed_snapshot_sha256":observed,
                "proof_payment_created":false}));
        }
    }
    let discovered=if let Some(g)=guard.as_ref(){
        if g.checked.is_none(){
            sensiblaw_formal_proof_bridge::discover_checked_jmd_application_digest_tx(
                &mut tx,&d.demand_ref,candidate_sha.as_deref().ok_or("missing candidate digest")?,work_ref,g.expected)
                .map_err(|e|e.to_string())?
        }else{None}
    }else{None};
    let checked=guard.as_ref().and_then(|g|g.checked).or(discovered.as_deref());
    if guard.is_some()&&checked.is_none(){
        tx.rollback().map_err(pg)?;
        return Ok(json!({"status":"held_missing_independent_referee","work_ref":work_ref,"proof_payment_created":false}));
    }
    let selector=guard.as_ref().zip(candidate_sha.as_deref()).zip(checked)
        .map(|((g,s),checked)|(checked,s,work_ref,g.expected));
    let Some((evidence,locator))=sensiblaw_formal_proof_bridge::discover_authenticated_formal_evidence_selected_tx(
        &mut tx,&d.demand_ref,selector,guard.is_none()).map_err(|e|e.to_string())? else{
        tx.rollback().map_err(pg)?;
        return Ok(json!({"status":"held_missing_independent_referee","work_ref":work_ref,"proof_payment_created":false}));
    };
    let checked_binding=if let Some(g)=guard.as_ref(){
        let raw=sensiblaw_formal_proof_bridge::read_source_bound_referee_receipt(&mut tx,&locator)
            .map_err(|e|e.to_string())?;
        Some(validate_checked_product(&serde_json::from_str(&raw).map_err(|e|e.to_string())?,
            g.candidate,checked.ok_or("missing authenticated checked digest")?,work_ref,g.expected,&d.demand_ref,&d.statement_digest,&evidence.artifact_digest)?)
    }else{None};
    if read_only{
        let binding=checked_binding.ok_or("read-only checked application requires product binding")?;
        tx.rollback().map_err(pg)?;
        return Ok(json!({"status":"independent_checked_application_reopened","work_ref":work_ref,
            "checked_product_binding":binding,
            "referee_locator":{"repo":locator.repo,"sha":locator.sha,"path":locator.path,
                "canonical_thread_id":locator.canonical_thread_id},
            "evidence_ref":evidence.evidence_ref,"proof_payment_created":false,
            "current_at_read_snapshot":true,"current_at_admission_paid":false}));
    }
    // The original receipt is authoritative only for the exact demand.
    // Any changed nomination or wake failure rolls back this entire payment.
    if let Some(selector)=selector{
        sensiblaw_formal_proof_bridge::persist_selected_jmd_application_tx(
            &mut tx,&evidence,&locator,selector).map_err(|e|e.to_string())?;
    }else{
        sensiblaw_formal_proof_bridge::persist_authenticated_formal_evidence_tx(
            &mut tx,&evidence,&locator).map_err(|e|e.to_string())?;
    }
    let wake=crate::source_report_routing_store::record_recursive_formal_wake_product_on_tx(
        &mut tx,c,field(&n,"residual_ref")?,field(&n,"proposition_ref")?,&evidence.evidence_ref,&locator,
        None,Some(&n),None,checked_binding.as_ref())?;
    tx.commit().map_err(pg)?;
    Ok(json!({"status":"authenticated_formal_wake_recorded","work_ref":work_ref,"wake":wake,
       "independent_referee_paid":true,"numeric_closure_inferred":false,
       "preparation_currentness_guard_in_admission_transaction":guard.is_some(),
       "execution_product_binding_paid":checked_binding.is_some(),
       "checked_product_binding":checked_binding}))
}

#[cfg(test)]
mod wake_binding_tests{
    use super::*;
    #[test]
    fn exact_nomination_rejects_foreign_live_coordinates(){
        for c in ["text-consumer","structured-consumer"]{
            let n=json!({"schema":"slr.registered-source-publication-work.v1",
                "consumer_ref":c,"demand_ref":"d","obligation_ref":"o","pnf_revision_ref":"pnf",
                "residual_ref":"r","proposition_ref":"p","statement_digest":"s","source_revision_ref":"src",
                "source_revision_refs":["src"],"dependent_refs":["child"],"candidate_only":true,
                "consumer_re_evaluation_required":true,"proof_payment_created":false,
                "revision_invalidation_paid":false,"same_snapshot_consumer_admission_paid":false});
            let mut wake=n.clone();wake["formal_premise_observed_authenticated"]=json!(true);
            assert!(check_nomination_matches_wake(&n,&wake).is_ok());
            for k in ["consumer_ref","demand_ref","obligation_ref","pnf_revision_ref","residual_ref",
                "proposition_ref","statement_digest","source_revision_refs","dependent_refs"]{
                let mut foreign=wake.clone();foreign[k]=json!("foreign");
                assert!(check_nomination_matches_wake(&n,&foreign).is_err(),"{k}");
            }
            wake["formal_premise_observed_authenticated"]=json!(false);
            assert!(check_nomination_matches_wake(&n,&wake).is_err());
        }
    }
}

#[cfg(test)]
mod checked_product_tests{
    use super::*;
    #[test]
    fn independent_binding_rejects_fresh_readset_and_disallowed_axioms(){
        let h="a".repeat(64);let p="b".repeat(64);
        let candidate=json!({"schema":"slr.jmd-mathematical-candidate-product.v1",
            "coordinates":{"statement_digest":"s","theorem":"T","lean_source_sha256":h}});
        let c=hash(&candidate).unwrap();
        let mut product=json!({"schema":"slr.checked-lean-product.v1","candidate_product_sha256":c,
            "statement_digest":"s","theorem":"T","leaf_source_sha256":h,"artifact_digest":h,
            "checker_digest":h,"dependency_digest":h,"toolchain_sha256":h,
            "elaborated_type_sha256":h,"proof_witness_sha256":h,
            "axiom_policy":"slr.lean-standard-axioms.v1","axioms":["Classical.choice","propext"]});
        let id=hash(&product).unwrap();
        let mut raw=json!({"slr_checked_product_binding":{"schema":"slr.checked-product-binding.v1",
            "checked_product_sha256":id,"product":product},
            "slr_jmd_application_binding":{"schema":"slr.jmd-checked-application.v1","work_ref":"w",
              "demand_ref":"d","preparation_readset_sha256":p,"candidate_product_sha256":c,"checked_product_sha256":id},
            "handoff":{"source_digest":h,"artifact_digest":h,"checker_digest":h,"dependency_digest":h}});
        assert!(validate_checked_product(&raw,&candidate,&id,"w",&p,"d","s",&h).is_ok());
        assert!(validate_checked_product(&raw,&candidate,&id,"w",&h,"d","s",&h).is_err());
        assert!(validate_checked_product(&raw,&candidate,&id,"other",&p,"d","s",&h).is_err());
        assert!(validate_checked_product(&raw,&candidate,&id,"w",&p,"other","s",&h).is_err());
        let mut second=raw.clone();
        second["slr_jmd_application_binding"]["work_ref"]=json!("w2");
        second["slr_jmd_application_binding"]["demand_ref"]=json!("d2");
        second["slr_jmd_application_binding"]["preparation_readset_sha256"]=json!(h);
        // Different application; identical independently issued product.
        assert!(validate_checked_product(&second,&candidate,&id,"w2",&h,"d2","s",&h).is_ok());
        assert_eq!(second["slr_checked_product_binding"],raw["slr_checked_product_binding"]);
        product["axioms"]=json!(["sorryAx"]);
        let bad=hash(&product).unwrap();
        raw["slr_checked_product_binding"]["product"]=product;
        raw["slr_checked_product_binding"]["checked_product_sha256"]=json!(bad);
        raw["slr_jmd_application_binding"]["checked_product_sha256"]=json!(bad);
        assert!(validate_checked_product(&raw,&candidate,&bad,"w",&p,"d","s",&h).is_err());
    }
}

#[cfg(test)]
mod compiled_inventory_tests{
    use super::*;
    #[test]
    fn protected_inventory_binds_all_generated_module_parts(){
        let leaf="a".repeat(64);let digest="b".repeat(64);let common="c".repeat(64);
        let mut rows=serde_json::Map::new();rows.insert(leaf.clone(),json!({"olean":digest}));
        rows.insert(common.clone(),json!({"olean":digest,"olean.private":digest}));
        let mut product=json!({"leaf_source_sha256":leaf,"compiled_artifacts":{"olean":digest},"compiled_module_content":rows});
        assert_eq!(compiled_inventory(&product).unwrap().len(),3);
        product["compiled_module_content"][&common]["unexpected"]=json!(digest);
        assert!(compiled_inventory(&product).is_err());
    }
}
))
"#;

/// Read-only operation projection of the live nomination frontier.
/// Not a proof of pending exact revision, and not a new durable queue.
/// The receiver reopens the same predicate under a serializable transaction.
pub fn next_indexed_registered_catchup_operation(config:&DatabaseConfig,c:&str,g:&str,after:&str)->Result<Option<String>,String>{
    if after.len()>1024{return Err("registered catch-up operation cursor bound".into());}
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let sql=format!(r#"SELECT anchor.operation_ref FROM (
      SELECT w.consumer_ref,w.campaign_ref,w.operation_ref,delta.source_revision_ref
      FROM ingest.source_report_provider_workset w
      JOIN ingest.source_report_discovery_scope s USING(consumer_ref,campaign_ref,operation_ref)
      JOIN ingest.source_report_source_representation r USING(consumer_ref,campaign_ref,operation_ref)
      JOIN ingest.source_report_candidate_delta delta USING(consumer_ref,delta_ref)
      JOIN ingest.source_report_campaign_head h USING(consumer_ref,campaign_ref)
      WHERE w.consumer_ref=$1 AND w.campaign_ref=$2 AND s.source_published AND delta.sealed
        AND w.operation_ref COLLATE "C">$3
    ) anchor WHERE EXISTS(
      SELECT 1 FROM formal_bridge.demand d
      JOIN legal_controversy.proof_obligation o USING(obligation_ref)
      WHERE {}
    ) ORDER BY anchor.operation_ref COLLATE "C" LIMIT 1"#,REGISTERED_CATCHUP_CANDIDATE);
    let row=tx.query_opt(&sql,&[&c,&g,&after]).map_err(pg)?;
    tx.rollback().map_err(pg)?;
    Ok(row.map(|r|r.get(0)))
}

/// The protected live registry minus existing nominations is the durable
/// catch-up frontier; no second queue or local cursor authority. Query only
/// demands with an original source coordinate that could match this operation.
/// Exact RDF revision still checked by the original selected receiver.
pub fn catchup_native_registered_source_work(config:&DatabaseConfig,c:&str,g:&str,op:&str,after:&str,limit:i64)->Result<Value,String>{
    if !(1..=64).contains(&limit){return Err("registered catch-up bound".into());}
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    let (delta,article)=lock_registered_representation(&mut tx,c,g,op)?;
    let sql=format!(r#"SELECT d.demand_ref FROM formal_bridge.demand d
      JOIN legal_controversy.proof_obligation o USING(obligation_ref)
      CROSS JOIN (SELECT $1::text consumer_ref,$2::text campaign_ref,
        $3::text operation_ref,$4::text source_revision_ref) anchor
      WHERE {} AND d.demand_ref COLLATE "C">$5
      ORDER BY d.demand_ref COLLATE "C" LIMIT $6"#,REGISTERED_CATCHUP_CANDIDATE);
    let rows=tx.query(&sql,&[&c,&g,&op,&article,&after,&(limit+1)]).map_err(pg)?;
    let more=rows.len()>limit as usize;
    let ids=rows.into_iter().take(limit as usize).map(|r|r.get::<_,String>(0)).collect::<Vec<_>>();
    let demands=sensiblaw_formal_proof_bridge::load_open_demands_tx(&mut tx,&ids).map_err(|e|e.to_string())?;
    let mut results=Vec::new();let mut inserted=0u64;
    for demand in demands{
        let id=demand.demand_ref.clone();
        let result=nominate_one_live_on_anchor(&mut tx,c,g,op,&delta,&article,vec![demand])?;
        inserted+=result["count"].as_u64().unwrap_or(0);
        results.push(json!({"demand_ref":id,"result":result}));
    }
    tx.commit().map_err(pg)?;
    Ok(json!({"operation_ref":op,"examined":ids.len(),"new_nominations":inserted,"more_candidates":more,
        "next_after":if more{ids.last().cloned()}else{None},"results":results,
        "live_registry_recheck_required":true,"global_frontier_complete":false,"candidate_only":true,"proof_payment_created":false}))
}

/// Exact historical nomination readback only. Consumers must reopen the
/// original live demand and use the existing authenticated wake/coverage
/// owner; this receipt is never authority or a payment.
pub fn inspect_native_registered_source_work(config:&DatabaseConfig,c:&str,g:&str,op:&str)->Result<Value,String>{
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let work=reopen_on_tx(&mut tx,c,g,op)?;tx.rollback().map_err(pg)?;
    Ok(json!({"work":work,"candidate_only":true,"live_revalidation_required":true}))
}

/// Bind every original live demand coordinate, not merely residual/proposition.
/// A positive publication nomination is not a proof, nor permission to invent
/// an evidence locator or substitute an authenticated receipt from another job.
pub(crate) fn check_nomination_matches_wake(n:&Value,w:&Value)->Result<(),String>{
    if n["schema"]!="slr.registered-source-publication-work.v1"||n["candidate_only"]!=true
        ||n["proof_payment_created"]!=false||n["revision_invalidation_paid"]!=false
        ||n["consumer_re_evaluation_required"]!=true||n["same_snapshot_consumer_admission_paid"]!=false{
        return Err("invalid registered source work boundary".into());}
    for key in ["consumer_ref","demand_ref","obligation_ref","pnf_revision_ref","residual_ref",
        "proposition_ref","statement_digest","source_revision_refs","dependent_refs"]{
        if n.get(key).is_none()||n[key]!=w[key]{return Err(format!("registered work changed live {key}"));}
    }
    if w["formal_premise_observed_authenticated"]!=true
        ||!n["source_revision_refs"].as_array().is_some_and(|a|a.contains(&n["source_revision_ref"])){
        return Err("registered work source or authenticated premise missing".into());
    }
    Ok(())
}

/// Explicit consumer handoff for one original positive source nomination.
/// Reopen its sealed source step and exact authenticated evidence in the same
/// serializable transaction as the existing wake/guarded-licence receiver.
/// General revision invalidation and independent coverage remain unpaid.
/// Repeated invocations retain the original wake attempt history.
pub fn record_native_registered_source_work_wake(config:&DatabaseConfig,c:&str,g:&str,
    work_ref:&str,evidence:&str,locator:&crate::RefereeReceiptLocator,
    checker:Option<&dyn Fn(&Value)->Result<Value,String>>)->Result<Value,String>{
    if [c,g,work_ref,evidence].iter().any(|s|s.trim().is_empty()){
        return Err("missing registered source work/evidence scope".into());
    }
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    let n=reopen_sealed_registered_work_on_tx(&mut tx,c,g,work_ref)?;
    let residual=field(&n,"residual_ref")?;let proposition=field(&n,"proposition_ref")?;
    // The original receiver loads and validates the live open demand from
    // the authenticated evidence; check every nominated coordinate BEFORE
    // it can write any consumer projection, licence, or wake attempt.
    let wake=crate::source_report_routing_store::record_recursive_formal_wake_checked_on_tx(
        &mut tx,c,residual,proposition,evidence,locator,checker,Some(&n))?;
    tx.commit().map_err(pg)?;
    Ok(wake)
}


fn reopen_sealed_registered_work_on_tx(tx:&mut Transaction<'_>,c:&str,g:&str,work_ref:&str)->Result<Value,String>{
    let row=tx.query_opt("SELECT w.nomination,w.demand_ref,w.operation_ref,w.source_revision_ref,
          w.published_step_ref,w.representation_delta_ref
        FROM execution.slr_source_report_registered_work_sealed w
        WHERE w.consumer_ref=$1 AND w.campaign_ref=$2 AND w.work_ref=$3",
        &[&c,&g,&work_ref]).map_err(pg)?.ok_or("unknown sealed registered source work")?;
    let n:Value=row.get(0);
    if hash(&n)?!=work_ref||n["consumer_ref"]!=c||n["campaign_ref"]!=g
        ||n["demand_ref"]!=row.get::<_,String>(1)||n["operation_ref"]!=row.get::<_,String>(2)
        ||n["source_revision_ref"]!=row.get::<_,String>(3)
        ||if n.get("representation_delta_ref").is_some(){n["representation_delta_ref"]!=json!(row.get::<_,Option<String>>(5))}
          else{n["step_ref"]!=json!(row.get::<_,Option<String>>(4))}{
        return Err("registered work inverse mismatch".into());
    }
    verify_registered_entity_anchor_on_tx(tx,&n)?;
    Ok(n)
}

/// Discover and consume the independently issued demand-specific receipt.
/// Does not publish a referee receipt from JMD inventory JSON or grant a
/// consumer the referee role. Same sealed nomination, same serializable
/// payment/wake owner; missing receipt is an explicit hold.
pub fn record_native_registered_jmd_referee(config:&DatabaseConfig,c:&str,g:&str,work_ref:&str)->Result<Value,String>{
    // Historical compatibility only; a modern checked product must use
    // its independently bound application and preparation guard.
    record_native_registered_jmd_referee_inner(config,c,g,work_ref,None,false)
}

/// Retain the previous API shape without a production bypass.
pub fn record_native_registered_jmd_referee_guarded(_config:&DatabaseConfig,_c:&str,_g:&str,work_ref:&str,
    _op:&str,_q:&str,_rev:u64,_head:&str,_expected:&str)->Result<Value,String>{
    Ok(json!({"status":"held_checked_product_binding_required","work_ref":work_ref,"proof_payment_created":false}))
}
fn sha256_coordinate(s:&str)->bool{
    let s=s.strip_prefix("sha256:").unwrap_or(s);
    s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))
}
fn bare_sha256(s:&str)->&str{s.strip_prefix("sha256:").unwrap_or(s)}

/// Trusted issuer login is deliberately different from the runtime reader.
pub(crate) fn require_jmd_issuer(tx:&mut Transaction<'_>)->Result<(),String>{
    let allowed:bool=tx.query_one("SELECT current_user=session_user
      AND has_table_privilege(current_user,'formal.referee_receipt','SELECT')
      AND has_table_privilege(current_user,'formal.referee_receipt','INSERT')
      AND NOT EXISTS(SELECT 1 FROM pg_roles r WHERE pg_has_role(session_user,r.oid,'MEMBER')
        AND (r.rolsuper OR r.rolcreatedb OR r.rolcreaterole OR r.rolreplication OR r.rolbypassrls OR has_table_privilege(r.oid,'formal.referee_receipt','UPDATE,DELETE,TRUNCATE,TRIGGER')
          OR has_any_column_privilege(r.oid,'formal.referee_receipt','UPDATE')
          OR has_schema_privilege(r.oid,'formal','CREATE')
          OR has_table_privilege(r.oid,'formal_bridge.demand','INSERT,UPDATE,DELETE,TRUNCATE,TRIGGER')
          OR has_any_column_privilege(r.oid,'formal_bridge.demand','INSERT,UPDATE')
          OR has_table_privilege(r.oid,'formal_bridge.evidence','INSERT,UPDATE,DELETE,TRUNCATE,TRIGGER')
          OR has_any_column_privilege(r.oid,'formal_bridge.evidence','INSERT,UPDATE')
          OR has_table_privilege(r.oid,'execution.slr_source_report_registered_work','INSERT,UPDATE,DELETE,TRUNCATE,TRIGGER')
          OR has_any_column_privilege(r.oid,'execution.slr_source_report_registered_work','INSERT,UPDATE')
          OR has_schema_privilege(r.oid,'formal_bridge','CREATE')
          OR has_schema_privilege(r.oid,'execution','CREATE')))
      AND NOT EXISTS(SELECT 1 FROM pg_auth_members m JOIN pg_roles r ON r.oid=m.member
        WHERE pg_has_role(session_user,r.oid,'MEMBER') AND m.admin_option)
      AND has_table_privilege(current_user,'corpus.canonical_content','SELECT')
      AND has_table_privilege(current_user,'corpus.canonical_content','INSERT')
      AND NOT EXISTS(
        SELECT 1 FROM pg_roles r CROSS JOIN pg_class t JOIN pg_namespace s ON s.oid=t.relnamespace
        WHERE pg_has_role(session_user,r.oid,'MEMBER') AND s.nspname NOT IN ('pg_catalog','information_schema') AND s.nspname NOT LIKE 'pg_toast%' AND s.nspname NOT LIKE 'pg_temp_%'
          AND t.relkind IN ('r','p','v','m','f') AND (
            has_table_privilege(r.oid,t.oid,'UPDATE,DELETE,TRUNCATE,TRIGGER')
            OR has_any_column_privilege(r.oid,t.oid,'UPDATE')
            OR ((r.rolname<>session_user OR (s.nspname,t.relname) NOT IN (('formal','referee_receipt'),('corpus','canonical_content')))
              AND (has_table_privilege(r.oid,t.oid,'INSERT') OR has_any_column_privilege(r.oid,t.oid,'INSERT')))))
      AND NOT EXISTS(SELECT 1 FROM pg_roles r CROSS JOIN pg_namespace s
         WHERE pg_has_role(session_user,r.oid,'MEMBER') AND s.nspname NOT IN ('pg_catalog','information_schema') AND s.nspname NOT LIKE 'pg_toast%' AND s.nspname NOT LIKE 'pg_temp_%'
           AND has_schema_privilege(r.oid,s.oid,'CREATE'))
      AND NOT EXISTS(SELECT 1 FROM pg_proc p JOIN pg_namespace s ON s.oid=p.pronamespace
        WHERE p.prosecdef AND s.nspname NOT IN ('pg_catalog','information_schema')
          AND EXISTS(SELECT 1 FROM pg_roles r WHERE pg_has_role(session_user,r.oid,'MEMBER')
            AND has_schema_privilege(r.oid,s.oid,'USAGE') AND has_function_privilege(r.oid,p.oid,'EXECUTE')))",
      &[]).map_err(pg)?.get(0);
    if !allowed{return Err("held_independent_issuer_role_required".into());}
    Ok(())
}
pub fn check_native_jmd_issuer(config:&DatabaseConfig)->Result<(),String>{
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
    let mut tx=db.transaction().map_err(pg)?;
    require_jmd_issuer(&mut tx)?;tx.rollback().map_err(pg)
}

/// Coalesce an exact checked mathematical product before any kernel work.
/// The original PG connection owns the lock; process exit releases it.
pub struct NativeJmdIssuerFence{_db:postgres::Client}
impl NativeJmdIssuerFence{
    pub fn try_open(config:&DatabaseConfig,candidate:&Value,environment:&str)->Result<Option<Self>,String>{
        if !sha256_coordinate(environment){return Err("invalid trusted environment".into());}
        let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
        let mut tx=db.transaction().map_err(pg)?;
        require_jmd_issuer(&mut tx)?;tx.rollback().map_err(pg)?;
        let key=format!("slr:independent-jmd:{}:{environment}",hash(candidate)?);
        let locked:bool=db.query_one("SELECT pg_try_advisory_lock(hashtextextended($1,53))",&[&key]).map_err(pg)?.get(0);
        Ok(if locked{Some(Self{_db:db})}else{None})
    }
}

/// Look up a previously issued mathematical product, never a foreign
/// application. The issuer must rebind a current exact preparation.
pub fn read_issuer_compatible_jmd_product(config:&DatabaseConfig,candidate:&Value,environment:&str)->Result<Option<Value>,String>{
    if !sha256_coordinate(environment){return Err("invalid trusted environment".into());}
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    require_jmd_issuer(&mut tx)?;
    let sha=hash(candidate)?;
    let rows=tx.query("SELECT DISTINCT ON (receipt_json->'slr_checked_product_binding'->'product') receipt_json
      FROM formal.referee_receipt WHERE receipt_json @> jsonb_build_object(
        'status','verified','kernel_handoff_eligible',true,'authority_kind','isolated_kernel_check',
        'candidate_only',false,'establishes_proof',true,
        'reference_binding',jsonb_build_object('locator_kind','slr-generated-jmd-v1','authenticated_local_referee',true),
        'slr_checked_product_binding',jsonb_build_object('product',jsonb_build_object(
          'candidate_product_sha256',$1::text,'nix_environment_sha256',$2::text)))
      LIMIT 2",&[&sha,&environment]).map_err(pg)?;
    if rows.len()>1{return Err("conflicting independently issued mathematical products".into());}
    let result=if let Some(row)=rows.first(){
        let raw:Value=row.get(0);let app=&raw["slr_jmd_application_binding"];
        let product=&raw["slr_checked_product_binding"]["product"];
        validate_checked_product(&raw,candidate,field(app,"checked_product_sha256")?,
          field(app,"work_ref")?,field(app,"preparation_readset_sha256")?,field(app,"demand_ref")?,
          field(&candidate["coordinates"],"statement_digest")?,field(product,"artifact_digest")?)?;
        Some(product.clone())
    }else{None};
    tx.rollback().map_err(pg)?;Ok(result)
}

/// Exact existing application replay. The trusted issuer does not reopen or
/// recompile mathematical artifacts merely to issue an identical receipt.
pub fn read_issuer_existing_jmd_application(config:&DatabaseConfig,candidate:&Value,work:&str,expected:&str,demand:&str,environment:&str)->Result<Option<Value>,String>{
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    require_jmd_issuer(&mut tx)?;
    let sha=hash(candidate)?;
    let rows=tx.query("SELECT receipt_json FROM formal.referee_receipt WHERE receipt_json @> jsonb_build_object(
      'status','verified','kernel_handoff_eligible',true,'authority_kind','isolated_kernel_check','candidate_only',false,'establishes_proof',true,
      'reference_binding',jsonb_build_object('locator_kind','slr-generated-jmd-v1','authenticated_local_referee',true),
      'slr_jmd_application_binding',jsonb_build_object('work_ref',$1::text,'demand_ref',$2::text,
        'preparation_readset_sha256',$3::text,'candidate_product_sha256',$4::text),
      'slr_checked_product_binding',jsonb_build_object('product',jsonb_build_object('nix_environment_sha256',$5::text))) LIMIT 2",
      &[&work,&demand,&expected,&sha,&environment]).map_err(pg)?;
    if rows.len()>1{return Err("conflicting exact independent applications".into());}
    let result=if let Some(row)=rows.first(){
        let raw:Value=row.get(0);let app=&raw["slr_jmd_application_binding"];
        let product=&raw["slr_checked_product_binding"]["product"];
        let checked=field(app,"checked_product_sha256")?;
        validate_checked_product(&raw,candidate,checked,work,expected,demand,field(&candidate["coordinates"],"statement_digest")?,field(product,"artifact_digest")?)?;
        compiled_inventory(product)?;
        let mut result=json!({"status":"independent_application_already_issued","work_ref":work,"checked_product_sha256":checked,
          "evidence_ref":raw["slr_premise_binding"]["evidence_ref"],"new_receipt":false,"kernel_invocations":0,
          "consumer_admission_paid":false,"compatible_checked_product_reused":true});
        if candidate["domain"]=="gwb-original-multilingual-office-pair"{
            result["reciprocal_binding"]=raw["slr_reciprocal_query_binding"].clone();
            result["reciprocal_answer"]=raw["slr_reciprocal_query_answer"].clone();
        }
        Some(result)
    }else{None};
    tx.rollback().map_err(pg)?;Ok(result)
}

/// Every generated module part belongs to the protected product, not the
/// application. The original corpus byte owner is the durable payload.
fn compiled_inventory(product:&Value)->Result<std::collections::BTreeMap<String,String>,String>{
    let rows=product["compiled_module_content"].as_object().ok_or("held_missing_compiled_inventory")?;
    let leaf=field(product,"leaf_source_sha256")?;
    if rows.is_empty()||rows.len()>129||rows.get(leaf)!=Some(&product["compiled_artifacts"]){
        return Err("foreign compiled inventory".into());}
    let mut files=std::collections::BTreeMap::new();
    for (module,parts) in rows{
        if module.len()!=64||!sha256_coordinate(module){return Err("invalid compiled module coordinate".into());}
        let parts=parts.as_object().ok_or("invalid compiled module parts")?;
        if !parts.contains_key("olean")||parts.keys().any(|k|!matches!(k.as_str(),"olean"|"olean.private"|"olean.server")){
            return Err("invalid compiled artifact parts".into());}
        for (kind,h) in parts{
            let h=h.as_str().filter(|s|s.len()==64&&sha256_coordinate(s)).ok_or("invalid compiled digest")?;
            files.insert(format!("Jmd_{module}.{kind}"),h.to_owned());
        }
    }
    Ok(files)
}
fn read_compiled_bytes(tx:&mut Transaction<'_>,digest:&str)->Result<Vec<u8>,String>{
    let key=format!("canonical:sha256:{digest}");
    let row=tx.query_opt("SELECT payload,uncompressed_byte_length,encode(content_sha256,'hex'),encoding_ref,normalization_ref,compression_ref
      FROM corpus.canonical_content WHERE canonical_ref=$1",&[&key]).map_err(pg)?.ok_or("held_missing_checked_artifact_bytes")?;
    let size:i64=row.get(1);
    if !(1..=64*1024*1024).contains(&size)||row.get::<_,String>(2)!=digest
        ||row.get::<_,String>(3)!="binary"||row.get::<_,String>(4)!="identity"||row.get::<_,Option<String>>(5).is_some(){
        return Err("foreign checked artifact canonical coordinate".into());}
    let bytes:Vec<u8>=row.get::<_,Option<Vec<u8>>>(0).ok_or("held_evicted_checked_artifact_bytes")?;
    if bytes.len() as i64!=size||format!("{:x}",Sha256::digest(&bytes))!=digest{return Err("changed compiled bytes".into());}
    Ok(bytes)
}
pub fn read_issuer_jmd_artifacts(config:&DatabaseConfig,product:&Value)->Result<std::collections::BTreeMap<String,Vec<u8>>,String>{
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    require_jmd_issuer(&mut tx)?;
    let h=hash(product)?;
    let exists:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM formal.referee_receipt
      WHERE receipt_json->'slr_checked_product_binding'->>'checked_product_sha256'=$1
        AND receipt_json->'slr_checked_product_binding'->'product'=$2)",&[&h,product]).map_err(pg)?.get(0);
    if !exists{return Err("unissued checked product".into());}
    let mut out=std::collections::BTreeMap::new();let mut total=0usize;
    for (name,digest) in compiled_inventory(product)?{
        let bytes=read_compiled_bytes(&mut tx,&digest)?;
        total=total.checked_add(bytes.len()).ok_or("compiled bytes overflow")?;
        if total>256*1024*1024{return Err("compiled bundle bound".into());}
        out.insert(name,bytes);
    }
    tx.rollback().map_err(pg)?;Ok(out)
}
fn retain_compiled_bytes(tx:&mut Transaction<'_>,product:&Value,bytes:Option<&std::collections::BTreeMap<String,Vec<u8>>>)->Result<(),String>{
    let files=compiled_inventory(product)?;
    if let Some(bytes)=bytes{
        if files.len()!=bytes.len(){return Err("compiled bundle membership mismatch".into());}
        let mut total=0usize;
        for (name,digest) in &files{
            let raw=bytes.get(name).ok_or("missing compiled member")?;
            total=total.checked_add(raw.len()).ok_or("compiled bytes overflow")?;
            if raw.is_empty()||raw.len()>64*1024*1024||total>256*1024*1024{return Err("compiled bundle bound".into());}
            let sha=Sha256::digest(raw);
            if format!("{sha:x}")!=*digest{return Err("foreign compiled digest".into());}
            let key=format!("canonical:sha256:{digest}");let size=raw.len() as i64;
            tx.execute("INSERT INTO corpus.canonical_content(canonical_ref,content_sha256,encoding_ref,normalization_ref,compression_ref,payload,uncompressed_byte_length)
              VALUES($1,$2,'binary','identity',NULL,$3,$4) ON CONFLICT(content_sha256,encoding_ref,normalization_ref) DO NOTHING",
              &[&key,&&sha[..],&raw,&size]).map_err(pg)?;
        }
    }
    for (name,digest) in files{
        let raw=read_compiled_bytes(tx,&digest)?;
        if bytes.and_then(|m|m.get(&name)).is_some_and(|b|b!=&raw){return Err("compiled canonical collision".into());}
    }
    Ok(())
}

/// Issue only from the separately deployed trusted native referee. This
/// function is not callable by the normal runtime role. The trusted caller
/// regenerated source and checked the kernel, or reopened a protected exact
/// product; a fresh live preparation is checked again in the write tx.
pub fn issue_native_jmd_application(config:&DatabaseConfig,c:&str,g:&str,op:&str,q:&str,rev:u64,
    head:&str,work:&str,expected:&str,candidate:&Value,product:&Value,
    compiled:Option<&std::collections::BTreeMap<String,Vec<u8>>>)->Result<Value,String>{
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    require_jmd_issuer(&mut tx)?;
    let n=reopen_sealed_registered_work_on_tx(&mut tx,c,g,work)?;
    let d=sensiblaw_formal_proof_bridge::load_open_demand_tx(&mut tx,field(&n,"demand_ref")?).map_err(|e|e.to_string())?;
    if n["operation_ref"]!=op||d.consumer_ref!=c||d.target_prover!="jmd"
        ||d.statement_language!="jmd-recorded-premise-v1"||d.requested_result_kind!="formal-proof"{
        return Err("foreign independent issuance demand".into());}
    let snapshot=crate::indexed_jmd_checkpoint::read_indexed_jmd_preparation_snapshot_tx(
        &mut tx,c,g,op,q,rev,head,&[work.to_owned()])?;
    let coords=&candidate["coordinates"];
    let revision=format!("wikidata:{q}:oldid:{rev}");
    if snapshot.work_readset_sha256(work)?!=expected||coords["golden_head"]!=head
        ||coords["source_revision_ref"]!=revision||coords["statement_digest"]!=d.statement_digest
        ||coords["input_sha256"]!=format!("{:x}",Sha256::digest(&snapshot.raw)){
        return Err("held_changed_independent_preparation".into());}
    let issued=issue_checked_application_on_tx(&mut tx,&d,head,work,expected,candidate,product,compiled,&revision,None)?;
    tx.commit().map_err(pg)?;Ok(issued)
}

/// The shared protected publication owner. Both domain routes must first
/// independently regenerate exact registered work in the serializable tx.
/// No runtime-callable entrypoint bypasses the issuer role gate.
pub(crate) fn issue_checked_application_on_tx(tx:&mut Transaction<'_>,
    d:&sensiblaw_formal_proof_bridge::FormalProofDemand,head:&str,work:&str,expected:&str,
    candidate:&Value,product:&Value,compiled:Option<&std::collections::BTreeMap<String,Vec<u8>>>,
    revision:&str,pair:Option<(&crate::PersistedRelationalFamily,&Value)>)->Result<Value,String>{
    if d.obligation_ref.starts_with(sensiblaw_formal_proof_bridge::SOURCE_PAIR_OBLIGATION_PREFIX)!=pair.is_some(){
        return Err("foreign checked product application domain".into());}
    let candidate_sha=hash(candidate)?;let checked=hash(product)?;
    let leaf=field(product,"leaf_source_sha256")?;let artifact=field(product,"artifact_digest")?;
    if ![leaf,artifact,field(product,"nix_environment_sha256")?].iter().all(|s|s.len()==64&&sha256_coordinate(s))
        ||product["compiled_artifacts"]["olean"]!=artifact
        ||!field(product,"artifact_root")?.starts_with("/nix/store/"){
        return Err("invalid independently retained artifact identity".into());}
    // Versioned generated artifact namespace, NOT a claim that the leaf is
    // a Git blob at this path. The pinned repo/head is the proof-owner import.
    let repo="chboishabba/dashi_lean4";
    let path=format!("generated/slr-jmd/v1/Jmd_{leaf}.lean");
    let app=json!({"schema":"slr.jmd-checked-application.v1","work_ref":work,
        "demand_ref":d.demand_ref,"preparation_readset_sha256":expected,
        "candidate_product_sha256":candidate_sha,"checked_product_sha256":checked});
    let thread=format!("slr-jmd-v1:{}",hash(&app)?);
    let evidence=format!("formal-evidence:slr-jmd-v1:{}",hash(&app)?);
    let artifact_ref=format!("nix-checked-lean:{}",artifact);
    let dependencies=vec![format!("sha256:{}",field(product,"dependency_digest")?),format!("sha256:{}",field(product,"nix_environment_sha256")?)];
    let premise=json!({"demand_ref":d.demand_ref,"obligation_ref":d.obligation_ref,"consumer_ref":d.consumer_ref,
        "pnf_revision_ref":d.pnf_revision_ref,"statement_digest":d.statement_digest,"result_kind":d.requested_result_kind,
        "source_revisions":d.source_revision_refs,"artifact_digest":artifact,"checker_revision":product["nix_environment_sha256"],
        "dependencies":dependencies,"residual_ref":d.residual_ref,"proposition_ref":d.proposition_ref,"da51_address":d.da51_address,
        "artifact_ref":artifact_ref,"source_revision":revision,"evidence_ref":evidence,"producer":"slr-native-jmd",
        "checker":"slr-independent-nix-lean-v1","statement_language":d.statement_language,"target_prover":d.target_prover,
        "dependent_refs":d.dependent_refs});
    let mut receipt=json!({"status":"verified","kernel_handoff_eligible":true,"authority_kind":"isolated_kernel_check",
        "candidate_only":false,"establishes_proof":true,
        "handoff":{"subject_commit":head,"authority_kind":"isolated_kernel_check","candidate_only":false,"establishes_proof":true,
            "source_digest":leaf,"artifact_digest":artifact,"checker_digest":product["checker_digest"],"dependency_digest":product["dependency_digest"]},
        "reference_binding":{"repo":repo,"sha":head,"path":path,"canonical_thread_id":thread,
            "authenticated_local_referee":true,"locator_kind":"slr-generated-jmd-v1","generated_source_sha256":leaf},
        "slr_premise_binding":premise,"slr_checked_product_binding":{"schema":"slr.checked-product-binding.v1",
            "checked_product_sha256":checked,"product":product},"slr_jmd_application_binding":app});
    if let Some((family,p))=pair{
        let l=field(&p["left"],"selector_ref")?;let r=field(&p["right"],"selector_ref")?;
        let query=field(p,"query_ref")?;let answer=&p["candidate_answer"];
        let binding=crate::relational_family::reciprocal_proof_binding(family,l,r,query,
            &d.statement_digest,&evidence,answer).map_err(|e|e.to_string())?;
        if d.target_prover!="lean"||d.statement_language!="lean4"||d.consumer_ref!=family.projection.consumer_ref
            ||d.source_revision_refs!=vec![field(&binding,"left_source_revision_ref")?.to_owned(),
                                           field(&binding,"right_source_revision_ref")?.to_owned()]
            ||binding["forward_comparison_ref"]!=p["forward_comparison_ref"]
            ||binding["backward_comparison_ref"]!=p["backward_comparison_ref"]{
            return Err("foreign exact GWB pair receipt binding".into());}
        receipt["slr_reciprocal_query_binding"]=binding;
        receipt["slr_reciprocal_query_answer"]=answer.clone();
    }
    validate_checked_product(&receipt,candidate,&checked,work,expected,&d.demand_ref,&d.statement_digest,artifact)?;
    retain_compiled_bytes(tx,product,compiled)?;
    let inserted=tx.execute("INSERT INTO formal.referee_receipt(repo,sha,path,canonical_thread_id,receipt_json)
        VALUES($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING",&[&repo,&head,&path,&thread,&receipt]).map_err(pg)?;
    let actual:Value=tx.query_one("SELECT receipt_json FROM formal.referee_receipt WHERE repo=$1 AND sha=$2 AND path=$3 AND canonical_thread_id=$4",
        &[&repo,&head,&path,&thread]).map_err(pg)?.get(0);
    if actual!=receipt{return Err("conflicting independent application receipt".into());}
    Ok(json!({"status":"independent_application_issued","work_ref":work,"checked_product_sha256":checked,
        "new_receipt":inserted==1,"evidence_ref":evidence,"consumer_admission_paid":false,
        "locator":{"repo":repo,"sha":head,"path":path,"canonical_thread_id":thread}}))
}

struct ProductGuard<'a>{
    op:&'a str,q:&'a str,rev:u64,head:&'a str,expected:&'a str,
    candidate:&'a Value,checked:Option<&'a str>,
}

/// Production receiver. A candidate cannot grant itself proof authority:
/// both the independently issued product and its exact application binding
/// must be reopened from the original protected referee store.
pub fn record_native_registered_jmd_checked_product(config:&DatabaseConfig,c:&str,g:&str,work_ref:&str,
    op:&str,q:&str,rev:u64,head:&str,expected:&str,candidate:&Value,checked:&str)->Result<Value,String>{
    if ![expected,checked,work_ref].iter().all(|s|s.len()==64&&sha256_coordinate(s)){
        return Err("invalid checked application coordinate".into());
    }
    record_native_registered_jmd_referee_inner(config,c,g,work_ref,Some(ProductGuard{
        op,q,rev,head,expected,candidate,checked:Some(checked)}),false)
}

/// Discover and admit an already independently issued compatible application
/// without an operator-supplied digest. No issuance privilege is granted.
pub fn record_native_registered_jmd_available_product(config:&DatabaseConfig,c:&str,g:&str,work_ref:&str,
    op:&str,q:&str,rev:u64,head:&str,expected:&str,candidate:&Value)->Result<Value,String>{
    if ![expected,work_ref].iter().all(|s|s.len()==64&&sha256_coordinate(s)){
        return Err("invalid checked application coordinate".into());
    }
    record_native_registered_jmd_referee_inner(config,c,g,work_ref,Some(ProductGuard{
        op,q,rev,head,expected,candidate,checked:None}),false)
}

/// Read-only reopening of the same protected product/application for a
/// pending registered demand. No payment, wake, or proof issuance.
pub fn read_native_registered_jmd_checked_product(config:&DatabaseConfig,c:&str,g:&str,work_ref:&str,
    op:&str,q:&str,rev:u64,head:&str,expected:&str,candidate:&Value,checked:&str)->Result<Value,String>{
    if ![expected,checked,work_ref].iter().all(|s|s.len()==64&&sha256_coordinate(s)){
        return Err("invalid checked application coordinate".into());
    }
    record_native_registered_jmd_referee_inner(config,c,g,work_ref,Some(ProductGuard{
        op,q,rev,head,expected,candidate,checked:Some(checked)}),true)
}

/// Validate only data read from the independent receipt in production.
/// Pure validation alone confers no authority. The policy admits the
/// standard Lean classical axioms, never sorryAx or arbitrary axioms.
pub(crate) fn validate_checked_product(raw:&Value,candidate:&Value,checked:&str,work:&str,
    expected:&str,demand:&str,statement:&str,artifact:&str)->Result<Value,String>{
    if candidate["schema"]!="slr.jmd-mathematical-candidate-product.v1"{
        return Err("foreign mathematical candidate schema".into());
    }
    let candidate_sha=hash(candidate)?;
    let coords=&candidate["coordinates"];
    if coords["statement_digest"]!=statement{return Err("foreign candidate statement".into());}
    let binding=&raw["slr_checked_product_binding"];
    let product=&binding["product"];
    if binding["schema"]!="slr.checked-product-binding.v1"||binding["checked_product_sha256"]!=checked
        ||hash(product)?!=checked||product["schema"]!="slr.checked-lean-product.v1"
        ||product["candidate_product_sha256"]!=candidate_sha
        ||product["statement_digest"]!=statement||product["theorem"]!=coords["theorem"]
        ||product["leaf_source_sha256"]!=coords["lean_source_sha256"]
        ||product["axiom_policy"]!="slr.lean-standard-axioms.v1"
        ||product["artifact_digest"]!=artifact{
        return Err("foreign independently checked product".into());
    }
    for k in ["candidate_product_sha256","leaf_source_sha256","artifact_digest","checker_digest",
        "dependency_digest","toolchain_sha256","elaborated_type_sha256","proof_witness_sha256"]{
        if !sha256_coordinate(field(product,k)?){return Err(format!("invalid checked product {k}"));}
    }
    let axioms=product["axioms"].as_array().ok_or("missing independent axiom observation")?;
    let mut prev=None;
    for a in axioms{
        let a=a.as_str().ok_or("invalid axiom name")?;
        if !matches!(a,"Classical.choice"|"Quot.sound"|"propext")||prev.is_some_and(|p:&str|p>=a){
            return Err("independent axiom policy rejected product".into());
        }
        prev=Some(a);
    }
    let handoff=&raw["handoff"];
    for k in ["artifact_digest","checker_digest","dependency_digest"]{
        if product[k]!=handoff[k]{return Err(format!("foreign referee handoff {k}"));}
    }
    if bare_sha256(field(handoff,"source_digest")?)!=field(product,"leaf_source_sha256")?{
        return Err("foreign independently checked leaf source".into());
    }
    let app=json!({"schema":"slr.jmd-checked-application.v1","work_ref":work,
        "demand_ref":demand,"preparation_readset_sha256":expected,
        "candidate_product_sha256":candidate_sha,"checked_product_sha256":checked});
    if raw["slr_jmd_application_binding"]!=app{return Err("foreign independent preparation/application binding".into());}
    Ok(json!({"checked_product_sha256":checked,"candidate_product_sha256":candidate_sha,
        "application":app,"product":product}))
}
fn record_native_registered_jmd_referee_inner(config:&DatabaseConfig,c:&str,g:&str,work_ref:&str,
    guard:Option<ProductGuard<'_>>,read_only:bool)->Result<Value,String>{
    if [c,g,work_ref].iter().any(|s|s.trim().is_empty()){return Err("missing JMD referee work scope".into());}
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable).read_only(read_only).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    let n=reopen_sealed_registered_work_on_tx(&mut tx,c,g,work_ref)?;
    let d=sensiblaw_formal_proof_bridge::load_open_demand_tx(&mut tx,field(&n,"demand_ref")?).map_err(|e|e.to_string())?;
    if d.target_prover!="jmd"||d.consumer_ref!=c{return Err("foreign JMD referee demand".into());}
    let candidate_sha=guard.as_ref().map(|g|hash(g.candidate)).transpose()?;
    if let Some(guard)=guard.as_ref(){
        let ProductGuard{op,q,rev,head,expected,candidate,..}=*guard;
        if n["operation_ref"]!=op{return Err("foreign guarded preparation operation".into());}
        let snapshot=crate::indexed_jmd_checkpoint::read_indexed_jmd_preparation_snapshot_tx(
            &mut tx,c,g,op,q,rev,head,&[work_ref.to_owned()])?;
        let coords=&candidate["coordinates"];
        if coords["golden_head"]!=head||coords["statement_digest"]!=d.statement_digest
            ||coords["source_revision_ref"]!=format!("wikidata:{q}:oldid:{rev}")
            ||coords["input_sha256"]!=format!("{:x}",Sha256::digest(&snapshot.raw)){
            return Err("candidate does not bind the reopened original source and demand".into());
        }
        let observed=snapshot.work_readset_sha256(work_ref)?;
        if observed!=expected{
            tx.rollback().map_err(pg)?;
            return Ok(json!({"status":"held_changed_preparation","work_ref":work_ref,
                "expected_snapshot_sha256":expected,"observed_snapshot_sha256":observed,
                "proof_payment_created":false}));
        }
    }
    let discovered=if let Some(g)=guard.as_ref(){
        if g.checked.is_none(){
            sensiblaw_formal_proof_bridge::discover_checked_jmd_application_digest_tx(
                &mut tx,&d.demand_ref,candidate_sha.as_deref().ok_or("missing candidate digest")?,work_ref,g.expected)
                .map_err(|e|e.to_string())?
        }else{None}
    }else{None};
    let checked=guard.as_ref().and_then(|g|g.checked).or(discovered.as_deref());
    if guard.is_some()&&checked.is_none(){
        tx.rollback().map_err(pg)?;
        return Ok(json!({"status":"held_missing_independent_referee","work_ref":work_ref,"proof_payment_created":false}));
    }
    let selector=guard.as_ref().zip(candidate_sha.as_deref()).zip(checked)
        .map(|((g,s),checked)|(checked,s,work_ref,g.expected));
    let Some((evidence,locator))=sensiblaw_formal_proof_bridge::discover_authenticated_formal_evidence_selected_tx(
        &mut tx,&d.demand_ref,selector,guard.is_none()).map_err(|e|e.to_string())? else{
        tx.rollback().map_err(pg)?;
        return Ok(json!({"status":"held_missing_independent_referee","work_ref":work_ref,"proof_payment_created":false}));
    };
    let checked_binding=if let Some(g)=guard.as_ref(){
        let raw=sensiblaw_formal_proof_bridge::read_source_bound_referee_receipt(&mut tx,&locator)
            .map_err(|e|e.to_string())?;
        Some(validate_checked_product(&serde_json::from_str(&raw).map_err(|e|e.to_string())?,
            g.candidate,checked.ok_or("missing authenticated checked digest")?,work_ref,g.expected,&d.demand_ref,&d.statement_digest,&evidence.artifact_digest)?)
    }else{None};
    if read_only{
        let binding=checked_binding.ok_or("read-only checked application requires product binding")?;
        tx.rollback().map_err(pg)?;
        return Ok(json!({"status":"independent_checked_application_reopened","work_ref":work_ref,
            "checked_product_binding":binding,
            "referee_locator":{"repo":locator.repo,"sha":locator.sha,"path":locator.path,
                "canonical_thread_id":locator.canonical_thread_id},
            "evidence_ref":evidence.evidence_ref,"proof_payment_created":false,
            "current_at_read_snapshot":true,"current_at_admission_paid":false}));
    }
    // The original receipt is authoritative only for the exact demand.
    // Any changed nomination or wake failure rolls back this entire payment.
    if let Some(selector)=selector{
        sensiblaw_formal_proof_bridge::persist_selected_jmd_application_tx(
            &mut tx,&evidence,&locator,selector).map_err(|e|e.to_string())?;
    }else{
        sensiblaw_formal_proof_bridge::persist_authenticated_formal_evidence_tx(
            &mut tx,&evidence,&locator).map_err(|e|e.to_string())?;
    }
    let wake=crate::source_report_routing_store::record_recursive_formal_wake_product_on_tx(
        &mut tx,c,field(&n,"residual_ref")?,field(&n,"proposition_ref")?,&evidence.evidence_ref,&locator,
        None,Some(&n),None,checked_binding.as_ref())?;
    tx.commit().map_err(pg)?;
    Ok(json!({"status":"authenticated_formal_wake_recorded","work_ref":work_ref,"wake":wake,
       "independent_referee_paid":true,"numeric_closure_inferred":false,
       "preparation_currentness_guard_in_admission_transaction":guard.is_some(),
       "execution_product_binding_paid":checked_binding.is_some(),
       "checked_product_binding":checked_binding}))
}

#[cfg(test)]
mod wake_binding_tests{
    use super::*;
    #[test]
    fn exact_nomination_rejects_foreign_live_coordinates(){
        for c in ["text-consumer","structured-consumer"]{
            let n=json!({"schema":"slr.registered-source-publication-work.v1",
                "consumer_ref":c,"demand_ref":"d","obligation_ref":"o","pnf_revision_ref":"pnf",
                "residual_ref":"r","proposition_ref":"p","statement_digest":"s","source_revision_ref":"src",
                "source_revision_refs":["src"],"dependent_refs":["child"],"candidate_only":true,
                "consumer_re_evaluation_required":true,"proof_payment_created":false,
                "revision_invalidation_paid":false,"same_snapshot_consumer_admission_paid":false});
            let mut wake=n.clone();wake["formal_premise_observed_authenticated"]=json!(true);
            assert!(check_nomination_matches_wake(&n,&wake).is_ok());
            for k in ["consumer_ref","demand_ref","obligation_ref","pnf_revision_ref","residual_ref",
                "proposition_ref","statement_digest","source_revision_refs","dependent_refs"]{
                let mut foreign=wake.clone();foreign[k]=json!("foreign");
                assert!(check_nomination_matches_wake(&n,&foreign).is_err(),"{k}");
            }
            wake["formal_premise_observed_authenticated"]=json!(false);
            assert!(check_nomination_matches_wake(&n,&wake).is_err());
        }
    }
}

#[cfg(test)]
mod checked_product_tests{
    use super::*;
    #[test]
    fn independent_binding_rejects_fresh_readset_and_disallowed_axioms(){
        let h="a".repeat(64);let p="b".repeat(64);
        let candidate=json!({"schema":"slr.jmd-mathematical-candidate-product.v1",
            "coordinates":{"statement_digest":"s","theorem":"T","lean_source_sha256":h}});
        let c=hash(&candidate).unwrap();
        let mut product=json!({"schema":"slr.checked-lean-product.v1","candidate_product_sha256":c,
            "statement_digest":"s","theorem":"T","leaf_source_sha256":h,"artifact_digest":h,
            "checker_digest":h,"dependency_digest":h,"toolchain_sha256":h,
            "elaborated_type_sha256":h,"proof_witness_sha256":h,
            "axiom_policy":"slr.lean-standard-axioms.v1","axioms":["Classical.choice","propext"]});
        let id=hash(&product).unwrap();
        let mut raw=json!({"slr_checked_product_binding":{"schema":"slr.checked-product-binding.v1",
            "checked_product_sha256":id,"product":product},
            "slr_jmd_application_binding":{"schema":"slr.jmd-checked-application.v1","work_ref":"w",
              "demand_ref":"d","preparation_readset_sha256":p,"candidate_product_sha256":c,"checked_product_sha256":id},
            "handoff":{"source_digest":h,"artifact_digest":h,"checker_digest":h,"dependency_digest":h}});
        assert!(validate_checked_product(&raw,&candidate,&id,"w",&p,"d","s",&h).is_ok());
        assert!(validate_checked_product(&raw,&candidate,&id,"w",&h,"d","s",&h).is_err());
        assert!(validate_checked_product(&raw,&candidate,&id,"other",&p,"d","s",&h).is_err());
        assert!(validate_checked_product(&raw,&candidate,&id,"w",&p,"other","s",&h).is_err());
        let mut second=raw.clone();
        second["slr_jmd_application_binding"]["work_ref"]=json!("w2");
        second["slr_jmd_application_binding"]["demand_ref"]=json!("d2");
        second["slr_jmd_application_binding"]["preparation_readset_sha256"]=json!(h);
        // Different application; identical independently issued product.
        assert!(validate_checked_product(&second,&candidate,&id,"w2",&h,"d2","s",&h).is_ok());
        assert_eq!(second["slr_checked_product_binding"],raw["slr_checked_product_binding"]);
        product["axioms"]=json!(["sorryAx"]);
        let bad=hash(&product).unwrap();
        raw["slr_checked_product_binding"]["product"]=product;
        raw["slr_checked_product_binding"]["checked_product_sha256"]=json!(bad);
        raw["slr_jmd_application_binding"]["checked_product_sha256"]=json!(bad);
        assert!(validate_checked_product(&raw,&candidate,&bad,"w",&p,"d","s",&h).is_err());
    }
}

#[cfg(test)]
mod compiled_inventory_tests{
    use super::*;
    #[test]
    fn protected_inventory_binds_all_generated_module_parts(){
        let leaf="a".repeat(64);let digest="b".repeat(64);let common="c".repeat(64);
        let mut rows=serde_json::Map::new();rows.insert(leaf.clone(),json!({"olean":digest}));
        rows.insert(common.clone(),json!({"olean":digest,"olean.private":digest}));
        let mut product=json!({"leaf_source_sha256":leaf,"compiled_artifacts":{"olean":digest},"compiled_module_content":rows});
        assert_eq!(compiled_inventory(&product).unwrap().len(),3);
        product["compiled_module_content"][&common]["unexpected"]=json!(digest);
        assert!(compiled_inventory(&product).is_err());
    }
}
