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
 FOREIGN KEY(consumer_ref,campaign_ref,operation_ref)
 REFERENCES ingest.source_report_campaign_step(consumer_ref,campaign_ref,operation_ref));
CREATE INDEX IF NOT EXISTS slr_source_report_registered_work_demand_idx
 ON execution.slr_source_report_registered_work(consumer_ref,demand_ref,operation_ref);
CREATE OR REPLACE FUNCTION execution.guard_slr_source_report_registered_work() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='INSERT' THEN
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
"#;
fn pg(e:postgres::Error)->String{format!("{e:?}")}
fn field<'a>(v:&'a Value,k:&str)->Result<&'a str,String>{
    v[k].as_str().filter(|s|!s.is_empty()).ok_or_else(||format!("missing {k}"))
}
fn hash(v:&Value)->Result<String,String>{
    Ok(format!("{:x}",Sha256::digest(serde_json::to_vec(v).map_err(|e|e.to_string())?)))
}
fn reopen_on_tx(tx:&mut Transaction<'_>,c:&str,g:&str,op:&str)->Result<Vec<Value>,String>{
    let rows=tx.query("SELECT work_ref,nomination FROM execution.slr_source_report_registered_work
        WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 ORDER BY demand_ref COLLATE \"C\" LIMIT 4097",
        &[&c,&g,&op]).map_err(pg)?;
    if rows.len()>4096{return Err("registered source work exceeds bound".into());}
    let mut result=Vec::new();
    for r in rows{
        let id:String=r.get(0);let v:Value=r.get(1);
        if hash(&v)?!=id||v["consumer_ref"]!=c||v["campaign_ref"]!=g||v["operation_ref"]!=op{
            return Err("registered source work inverse mismatch".into());}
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
    let present=tx.query_one("SELECT to_regclass('formal_bridge.demand') IS NOT NULL,
      to_regclass('legal_controversy.proof_obligation') IS NOT NULL",&[]).map_err(pg)?;
    if !present.get::<_,bool>(0){
        return Ok(json!({"status":"held_formal_owner_absent","registered_source_work_paid":false,"candidate_only":true}));
    }
    if !present.get::<_,bool>(1){return Err("partial formal owner schema".into());}
    let rows=tx.query("SELECT d.demand_ref FROM formal_bridge.demand d
        JOIN legal_controversy.proof_obligation o USING(obligation_ref)
        WHERE d.consumer_ref=$1 AND d.source_revision_refs @> ARRAY[$2::text] AND o.is_open
        ORDER BY d.demand_ref COLLATE \"C\" LIMIT 4097",&[&consumer,&revision]).map_err(pg)?;
    if rows.len()>4096{return Err("registered source work exceeds bound; publication held".into());}
    let mut payload=Vec::new();
    for row in rows{
        let id:String=row.get(0);
        let d=sensiblaw_formal_proof_bridge::load_open_demand_tx(tx,&id).map_err(|e|e.to_string())?;
        if d.consumer_ref!=consumer||!d.source_revision_refs.iter().any(|s|s==revision){
            return Err("foreign registered source dependency".into());
        }
        let v=json!({"schema":"slr.registered-source-publication-work.v1","consumer_ref":consumer,
            "campaign_ref":g,"operation_ref":op,"step_ref":step["step_ref"],"source_revision_ref":revision,
            "demand_ref":d.demand_ref,"obligation_ref":d.obligation_ref,"pnf_revision_ref":d.pnf_revision_ref,
            "residual_ref":d.residual_ref,"proposition_ref":d.proposition_ref,"statement_digest":d.statement_digest,
            "source_revision_refs":d.source_revision_refs,"dependent_refs":d.dependent_refs,
            "candidate_only":true,"consumer_re_evaluation_required":true,"proof_payment_created":false,
            "revision_invalidation_paid":false,"same_snapshot_consumer_admission_paid":false});
        payload.push(json!({"demand_ref":id,"work_ref":hash(&v)?,"nomination":v}));
    }
    let count=tx.execute("INSERT INTO execution.slr_source_report_registered_work
        (consumer_ref,campaign_ref,operation_ref,source_revision_ref,demand_ref,work_ref,nomination)
        SELECT $1,$2,$3,$4,x.* FROM jsonb_to_recordset($5::jsonb) AS x(demand_ref text,work_ref text,nomination jsonb)",
        &[&consumer,&g,&op,&revision,&json!(payload)]).map_err(pg)?;
    if count!=payload.len() as u64{return Err("registered work count mismatch".into());}
    Ok(json!({"status":"registered_source_work_nominated","count":count,"candidate_only":true,
        "revision_invalidation_paid":false,"consumer_re_evaluation_paid":false,"proof_payment_created":false}))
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
