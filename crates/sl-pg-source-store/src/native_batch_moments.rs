//! Persistent candidate-only MP moments of original checked PNF batches.
//! Original batch/region occurrences remain authoritative in their producer.
//! This table stores derived binary feature supports, not parser payloads.
use crate::numeric_pnf_identity_audit::NativeNumericAuditError as Error;
use postgres::Transaction;
use sensiblaw_core::shared_incidence::{
    BinaryPanelCheckpoint,CheckedRowDelta,IncrementalBinaryMoments,SharedIncidence,
};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::collections::{BTreeMap,BTreeSet};

pub type NativeBatchMomentIndex=IncrementalBinaryMoments<(String,String),String>;
type Owner=(String,String);
type Rows=BTreeMap<Owner,BTreeSet<String>>;

const DDL:&str=r#"
CREATE TABLE IF NOT EXISTS ingest.slr_source_batch_mp_head(
    consumer_ref text PRIMARY KEY, revision bigint NOT NULL CHECK(revision>0),
    rows_sha256 text NOT NULL, panel_sha256 text NOT NULL, panel jsonb NOT NULL
);
CREATE TABLE IF NOT EXISTS ingest.slr_source_batch_mp_scope(
    consumer_ref text NOT NULL, scope_ref text NOT NULL,
    source_revision_ref text NOT NULL, parser_run_ref text NOT NULL,
    source_sha256 text NOT NULL, inventory_sha256 text NOT NULL,
    PRIMARY KEY(consumer_ref,scope_ref)
);
CREATE TABLE IF NOT EXISTS ingest.slr_source_batch_mp_row(
    consumer_ref text NOT NULL, scope_ref text NOT NULL, batch_ref text NOT NULL,
    features text[] NOT NULL,
    PRIMARY KEY(consumer_ref,scope_ref,batch_ref),
    FOREIGN KEY(consumer_ref,scope_ref) REFERENCES ingest.slr_source_batch_mp_scope(consumer_ref,scope_ref)
);
"#;

fn digest<T:serde::Serialize>(v:&T)->Result<String,Error>{
    Ok(format!("{:x}",Sha256::digest(serde_json::to_vec(v).map_err(|_|Error::ForeignSource)?)))
}
fn required<'a>(v:&'a Value,k:&str)->Result<&'a str,Error>{
    v[k].as_str().filter(|s|!s.trim().is_empty()).ok_or(Error::ForeignSource)
}
fn rows_digest(rows:&Rows)->Result<String,Error>{
    digest(&rows.iter().collect::<Vec<_>>())
}
fn panel_value(p:&BinaryPanelCheckpoint<String>)->Value{
    json!({"n":p.n,"eligible":p.eligible,"columns":p.columns,"pairs":p.pairs})
}
fn read_panel(v:&Value)->Result<BinaryPanelCheckpoint<String>,Error>{
    let integer=|k:&str|v[k].as_u64().and_then(|n|usize::try_from(n).ok()).ok_or(Error::ForeignSource);
    Ok(BinaryPanelCheckpoint{n:integer("n")?,eligible:integer("eligible")?,
        columns:serde_json::from_value(v["columns"].clone()).map_err(|_|Error::ForeignSource)?,
        pairs:serde_json::from_value(v["pairs"].clone()).map_err(|_|Error::ForeignSource)?})
}
fn panel_digest(p:&BinaryPanelCheckpoint<String>)->Result<String,Error>{
    digest(&(p.n,p.eligible,&p.columns,&p.pairs))
}

pub(crate) fn apply_native_batch_moments_tx(
    tx:&mut Transaction<'_>,consumer:&str,packet:&Value,
    feature:&dyn Fn(&Value)->Option<BTreeSet<String>>,
    diagnostic:&dyn Fn(&NativeBatchMomentIndex)->Value,
    verify_full:bool,
)->Result<Value,Error>{
    apply_checked_batch_moments_tx(tx,consumer,packet,feature,diagnostic,verify_full,true)
}

/// Only original PG source-report producer may call the unanchored branch.
/// Historical packet readback remains mandatory for the legacy entrypoint.
pub(crate) fn apply_checked_batch_moments_tx(
    tx:&mut Transaction<'_>,consumer:&str,packet:&Value,
    feature:&dyn Fn(&Value)->Option<BTreeSet<String>>,
    diagnostic:&dyn Fn(&NativeBatchMomentIndex)->Value,
    verify_full:bool,require_historical_anchor:bool,
)->Result<Value,Error>{
    if consumer.trim().is_empty()||packet["schema"]!="slr.original-relation-query.v1"
        ||packet["scope"]!="complete_recorded_checked_pnf_batches"
        ||packet["complete_recorded_query"]!=true
        ||(require_historical_anchor && packet["exact_persisted_packet_readback"]!=true)
        ||(!require_historical_anchor && (packet["historical_packet_anchor_reopened"]!=false
            ||packet["exact_persisted_packet_readback"]!=false
            ||!packet["numeric_run_ref"].is_null()||!packet["snapshot_ref"].is_null()
            ||!packet["packet_sha256"].is_null()
            ||packet["full_document_parser_coverage"]!=true
            ||packet["complete_recorded_parser_region_batch_coverage"]!=true))
        ||packet["world_truth_paid"]!=false||packet["governed_identity_paid"]!=false{
        return Err(Error::ForeignSource);
    }
    let isolation:String=tx.query_one("SHOW transaction_isolation",&[])?.get(0);
    if isolation!="serializable"{return Err(Error::AdmissionProbeInvariant);}
    let revision=required(packet,"source_revision_ref")?;
    let parser=required(packet,"parser_run_ref")?;
    let sha=required(packet,"source_sha256")?;
    let inventory=required(packet,"recorded_inventory_sha256")?;
    let scope=digest(&(revision,parser,sha))?;
    let mut successor=Rows::new();
    for batch in packet["original_factor_batches"].as_array().ok_or(Error::ForeignSource)?{
        let key=(scope.clone(),required(batch,"batch_ref")?.to_owned());
        if successor.insert(key,feature(batch).ok_or(Error::ForeignSource)?).is_some(){
            return Err(Error::ForeignSource);
        }
    }
    // Preserve a recorded empty batch. No feature or row is pruned by MP.
    let installed:bool=tx.query_one("SELECT to_regclass('ingest.slr_source_batch_mp_head') IS NOT NULL",&[])?.get(0);
    if !installed{
        tx.query_one("SELECT pg_advisory_xact_lock(hashtext('slr-source-batch-mp-schema-v1'))",&[])?;
        tx.batch_execute(DDL)?;
    }
    tx.query_one("SELECT pg_advisory_xact_lock(hashtext('slr-source-batch-mp-v1'),hashtext($1))",&[&consumer])?;
    let head=tx.query_opt("SELECT revision,rows_sha256,panel_sha256,panel FROM ingest.slr_source_batch_mp_head
        WHERE consumer_ref=$1 FOR UPDATE",&[&consumer])?;
    let mut prior=Rows::new();
    for row in tx.query("SELECT scope_ref,batch_ref,features FROM ingest.slr_source_batch_mp_row
        WHERE consumer_ref=$1 ORDER BY scope_ref,batch_ref LIMIT 1000001",&[&consumer])?{
        let key=(row.get::<_,String>(0),row.get::<_,String>(1));
        let values:Vec<String>=row.get(2);
        let unique=values.iter().cloned().collect::<BTreeSet<_>>();
        if unique.len()!=values.len()||prior.insert(key,unique).is_some(){return Err(Error::ForeignSource);}
    }
    if prior.len()>1000000||successor.len()>1000000{return Err(Error::AdmissionProbeInvariant);}
    let incidence=SharedIncidence::from_rows(prior.iter().map(|(k,v)|(k.clone(),v.clone())))
        .ok_or(Error::ForeignSource)?;
    let (mut index,previous_revision)=if let Some(h)=head{
        let rev:i64=h.get(0);let row_hash:String=h.get(1);let panel_hash:String=h.get(2);let v:Value=h.get(3);
        let p=read_panel(&v)?;
        if row_hash!=rows_digest(&prior)?||panel_hash!=panel_digest(&p)?{
            return Err(Error::AdmissionProbeInvariant);
        }
        (NativeBatchMomentIndex::restore_recorded(incidence,32,p).ok_or(Error::AdmissionProbeInvariant)?,rev)
    }else{
        if !prior.is_empty(){return Err(Error::AdmissionProbeInvariant);}
        (NativeBatchMomentIndex::new(incidence,32),0)
    };
    let old_columns=index.panel().columns().iter().map(|x|x.0.clone()).collect::<BTreeSet<_>>();
    let mut delta=CheckedRowDelta::new();
    for k in prior.keys().filter(|k|k.0==scope).chain(successor.keys()).collect::<BTreeSet<_>>(){
        let before=prior.get(k);let after=successor.get(k);
        if before!=after{delta.insert(k.clone(),(before.cloned(),after.cloned()));}
    }
    let rank_changed=index.apply_checked_row_delta(&delta).ok_or(Error::AdmissionProbeInvariant)?;
    let mut next=prior;
    for (k,(_,after)) in &delta{
        match after{Some(row)=>{next.insert(k.clone(),row.clone());},None=>{next.remove(k);}}
    }
    if next.len()>1000000{return Err(Error::AdmissionProbeInvariant);}
    if verify_full{
        let full=SharedIncidence::from_rows(next.iter().map(|(k,v)|(k.clone(),v.clone())))
            .ok_or(Error::AdmissionProbeInvariant)?;
        if index!=NativeBatchMomentIndex::new(full,32){return Err(Error::AdmissionProbeInvariant);}
    }
    let existing=tx.query_opt("SELECT source_revision_ref,parser_run_ref,source_sha256,inventory_sha256
        FROM ingest.slr_source_batch_mp_scope WHERE consumer_ref=$1 AND scope_ref=$2",&[&consumer,&scope])?;
    let inventory_changed=if let Some(row)=existing{
        if row.get::<_,String>(0)!=revision||row.get::<_,String>(1)!=parser||row.get::<_,String>(2)!=sha{
            return Err(Error::ForeignSource);
        }
        row.get::<_,String>(3)!=inventory
    }else{true};
    if inventory_changed{
        tx.execute("INSERT INTO ingest.slr_source_batch_mp_scope(consumer_ref,scope_ref,source_revision_ref,parser_run_ref,source_sha256,inventory_sha256)
            VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT(consumer_ref,scope_ref) DO UPDATE SET inventory_sha256=EXCLUDED.inventory_sha256",
            &[&consumer,&scope,&revision,&parser,&sha,&inventory])?;
    }
    // All changed keys are in this checked source scope. Keep one serializable
    // transaction and the original row cardinality invariant, not per-row I/O.
    let mut upserts=Vec::new();
    let mut deletes=Vec::new();
    for (k,(_,after)) in &delta{
        if k.0!=scope{return Err(Error::AdmissionProbeInvariant);}
        match after{
            Some(features)=>upserts.push(json!({"batch_ref":k.1,"features":features})),
            None=>deletes.push(k.1.clone()),
        }
    }
    let mut row_write_statements=0;
    if !upserts.is_empty(){
        let payload=Value::Array(upserts);
        let expected=payload.as_array().ok_or(Error::AdmissionProbeInvariant)?.len() as u64;
        let changed=tx.execute("INSERT INTO ingest.slr_source_batch_mp_row(consumer_ref,scope_ref,batch_ref,features)
            SELECT $1,$2,r.batch_ref,r.features
            FROM jsonb_to_recordset($3::jsonb) AS r(batch_ref text,features text[])
            ON CONFLICT(consumer_ref,scope_ref,batch_ref) DO UPDATE SET features=EXCLUDED.features",
            &[&consumer,&scope,&payload])?;
        if changed!=expected{return Err(Error::AdmissionProbeInvariant);}
        row_write_statements+=1;
    }
    if !deletes.is_empty(){
        let changed=tx.execute("DELETE FROM ingest.slr_source_batch_mp_row
            WHERE consumer_ref=$1 AND scope_ref=$2 AND batch_ref=ANY($3::text[])",
            &[&consumer,&scope,&deletes])?;
        if changed!=deletes.len() as u64{return Err(Error::AdmissionProbeInvariant);}
        row_write_statements+=1;
    }
    let p=index.panel().checkpoint();
    let revision_now=if previous_revision==0||inventory_changed||!delta.is_empty(){
        let rev=previous_revision.checked_add(1).ok_or(Error::AdmissionProbeInvariant)?;
        let row_hash=rows_digest(&next)?;let panel_hash=panel_digest(&p)?;let value=panel_value(&p);
        tx.execute("INSERT INTO ingest.slr_source_batch_mp_head(consumer_ref,revision,rows_sha256,panel_sha256,panel)
            VALUES($1,$2,$3,$4,$5) ON CONFLICT(consumer_ref) DO UPDATE
            SET revision=EXCLUDED.revision,rows_sha256=EXCLUDED.rows_sha256,panel_sha256=EXCLUDED.panel_sha256,panel=EXCLUDED.panel",
            &[&consumer,&rev,&row_hash,&panel_hash,&value])?;
        rev
    }else{previous_revision};
    let common=p.columns.iter().filter(|(c,_)|old_columns.contains(c)).count();
    let triangle=|n:usize|n*(n+1)/2;
    let diagnostic=diagnostic(&index);
    Ok(json!({"schema":"slr.native-persistent-batch-moments.v1","consumer_ref":consumer,
        "scope_ref":scope,"original_inventory_sha256":inventory,"revision":revision_now,
        "prior_revision":previous_revision,"source_batch_rows":successor.len(),"world_batch_rows":next.len(),
        "changed_rows":delta.len(),"rank_changed":rank_changed,
        "row_write_statements":row_write_statements,"full_world_inventory_reopened":true,
        "retained_pair_coordinates":triangle(common),"new_pair_joins":triangle(p.columns.len())-triangle(common),
        "owner_order":next.keys().collect::<Vec<_>>(),"integer_panel":panel_value(&p),
        "diagnostic":diagnostic,"full_rebuild_reference_checked":verify_full,
        "source_scope":"all retained pinned source/parser snapshots for this consumer",
        "candidate_only":true,"omission_authorized":false,"world_truth_paid":false}))
}
