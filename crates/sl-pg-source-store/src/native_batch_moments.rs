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
    // Old full writer must not mutate the explicitly migrated indexed owner.
    let indexed:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM pg_attribute WHERE attrelid='ingest.slr_source_batch_mp_head'::regclass AND attname='state_format' AND NOT attisdropped)",&[])?.get(0);
    if indexed&&tx.query_opt("SELECT 1 FROM ingest.slr_source_batch_mp_head WHERE consumer_ref=$1 AND state_format<>'full-v1'",&[&consumer])?.is_some(){
        return Err(Error::AdmissionProbeInvariant);
    }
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

// V2 is an explicitly migrated mode of the SAME row/scope/head owner.
// The legacy writer refuses V2, rather than maintaining two live inventories.
const INDEX_DDL:&str=r#"
ALTER TABLE ingest.slr_source_batch_mp_head ADD COLUMN IF NOT EXISTS state_format text NOT NULL DEFAULT 'full-v1';
ALTER TABLE ingest.slr_source_batch_mp_scope ADD COLUMN IF NOT EXISTS scope_rows_sha256 text;
CREATE TABLE IF NOT EXISTS ingest.slr_source_batch_mp_support(
 consumer_ref text NOT NULL,feature text NOT NULL,support bigint NOT NULL CHECK(support>0),
 PRIMARY KEY(consumer_ref,feature));
CREATE INDEX IF NOT EXISTS slr_mp_support_rank_idx
 ON ingest.slr_source_batch_mp_support(consumer_ref,support DESC,feature COLLATE "C");
CREATE TABLE IF NOT EXISTS ingest.slr_source_batch_mp_frequency(
 consumer_ref text NOT NULL,support bigint NOT NULL CHECK(support>=0),feature_count bigint NOT NULL CHECK(feature_count>0),
 PRIMARY KEY(consumer_ref,support));
CREATE TABLE IF NOT EXISTS ingest.slr_source_batch_mp_posting(
 consumer_ref text NOT NULL,feature text NOT NULL,scope_ref text NOT NULL,batch_ref text NOT NULL,
 PRIMARY KEY(consumer_ref,feature,scope_ref,batch_ref),
 FOREIGN KEY(consumer_ref,scope_ref,batch_ref) REFERENCES ingest.slr_source_batch_mp_row(consumer_ref,scope_ref,batch_ref));
CREATE INDEX IF NOT EXISTS slr_mp_posting_owner_idx ON ingest.slr_source_batch_mp_posting(consumer_ref,scope_ref,batch_ref,feature);
"#;
fn invariant()->Error{Error::AdmissionProbeInvariant}
fn i64n(n:usize)->Result<i64,Error>{i64::try_from(n).map_err(|_|invariant())}
fn usize_n(n:i64)->Result<usize,Error>{usize::try_from(n).map_err(|_|invariant())}
fn change_count(n:usize,delta:i64)->Result<usize,Error>{
    usize_n(i64n(n)?.checked_add(delta).ok_or_else(invariant)?)
}
fn read_rows(tx:&mut Transaction<'_>,consumer:&str,scope:Option<&str>)->Result<Rows,Error>{
    let rows=if let Some(scope)=scope{
        tx.query("SELECT scope_ref,batch_ref,features FROM ingest.slr_source_batch_mp_row
            WHERE consumer_ref=$1 AND scope_ref=$2 ORDER BY batch_ref LIMIT 1000001",&[&consumer,&scope])?
    }else{
        tx.query("SELECT scope_ref,batch_ref,features FROM ingest.slr_source_batch_mp_row
            WHERE consumer_ref=$1 ORDER BY scope_ref,batch_ref LIMIT 1000001",&[&consumer])?
    };
    if rows.len()>1000000{return Err(invariant());}
    let mut out=Rows::new();
    for r in rows{
        let features:Vec<String>=r.get(2);let n=features.len();let set=features.into_iter().collect::<BTreeSet<_>>();
        if n!=set.len()||out.insert((r.get(0),r.get(1)),set).is_some(){return Err(invariant());}
    }
    Ok(out)
}
fn lock_mp(tx:&mut Transaction<'_>,consumer:&str)->Result<(),Error>{
    if consumer.trim().is_empty(){return Err(Error::ForeignSource);}
    let isolation:String=tx.query_one("SHOW transaction_isolation",&[])?.get(0);
    if isolation!="serializable"{return Err(invariant());}
    tx.query_one("SELECT pg_advisory_xact_lock(hashtext('slr-source-batch-mp-v1'),hashtext($1))",&[&consumer])?;
    Ok(())
}
/// Cold migration verifies the entire old owner independently once. Existing
/// rows remain authoritative; no duplicate world or synthetic source scope.
pub fn migrate_native_batch_moment_index(config:&crate::DatabaseConfig,consumer:&str)->Result<Value,Error>{
    use postgres::{Client,NoTls,IsolationLevel};
    let mut db=Client::connect(config.database_url(),NoTls)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::Serializable).start()?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'")?;
    tx.query_one("SELECT pg_advisory_xact_lock(hashtext('slr-source-batch-mp-schema-v1'))",&[])?;
    tx.batch_execute(DDL)?;tx.batch_execute(INDEX_DDL)?;lock_mp(&mut tx,consumer)?;
    let h=tx.query_opt("SELECT revision,rows_sha256,panel_sha256,panel,state_format FROM ingest.slr_source_batch_mp_head
        WHERE consumer_ref=$1 FOR UPDATE",&[&consumer])?;
    if let Some(h)=&h{
        if h.get::<_,String>(4)=="indexed-v2"{tx.rollback()?;return Ok(json!({"already_migrated":true,"candidate_only":true}));}
        if h.get::<_,String>(4)!="full-v1"{return Err(invariant());}
    }
    let rows=read_rows(&mut tx,consumer,None)?;
    let incidence=SharedIncidence::from_rows(rows.clone()).ok_or_else(invariant)?;
    let full=NativeBatchMomentIndex::new(incidence,32);
    let panel=full.panel().checkpoint();
    let rev=if let Some(h)=h{
        if h.get::<_,String>(1)!=rows_digest(&rows)?||h.get::<_,String>(2)!=panel_digest(&panel)?
            ||read_panel(&h.get::<_,Value>(3))?!=panel{return Err(invariant());}
        h.get::<_,i64>(0)
    }else{if !rows.is_empty(){return Err(invariant());}1};
    for table in ["slr_source_batch_mp_support","slr_source_batch_mp_frequency","slr_source_batch_mp_posting"]{
        let n:i64=tx.query_one(&format!("SELECT count(*) FROM ingest.{table} WHERE consumer_ref=$1"),&[&consumer])?.get(0);
        if n!=0{return Err(invariant());}
    }
    tx.execute("INSERT INTO ingest.slr_source_batch_mp_posting(consumer_ref,feature,scope_ref,batch_ref)
      SELECT consumer_ref,unnest(features),scope_ref,batch_ref FROM ingest.slr_source_batch_mp_row WHERE consumer_ref=$1",&[&consumer])?;
    tx.execute("INSERT INTO ingest.slr_source_batch_mp_support(consumer_ref,feature,support)
      SELECT consumer_ref,feature,count(*) FROM ingest.slr_source_batch_mp_posting WHERE consumer_ref=$1 GROUP BY consumer_ref,feature",&[&consumer])?;
    tx.execute("INSERT INTO ingest.slr_source_batch_mp_frequency(consumer_ref,support,feature_count)
      SELECT consumer_ref,support,count(*) FROM ingest.slr_source_batch_mp_support WHERE consumer_ref=$1 GROUP BY consumer_ref,support",&[&consumer])?;
    let mut by_scope=BTreeMap::<String,Rows>::new();
    for (k,v) in &rows{by_scope.entry(k.0.clone()).or_default().insert(k.clone(),v.clone());}
    let scopes=tx.query("SELECT scope_ref FROM ingest.slr_source_batch_mp_scope WHERE consumer_ref=$1",&[&consumer])?;
    let mut roots=Vec::new();
    for r in scopes{
        let k:String=r.get(0);let hash=rows_digest(&by_scope.remove(&k).unwrap_or_default())?;
        tx.execute("UPDATE ingest.slr_source_batch_mp_scope SET scope_rows_sha256=$3 WHERE consumer_ref=$1 AND scope_ref=$2",&[&consumer,&k,&hash])?;
        roots.push((k,hash));
    }
    if !by_scope.is_empty(){return Err(invariant());}
    roots.sort();let root=digest(&("indexed-v2-genesis",roots))?;
    let ph=panel_digest(&panel)?;let pv=panel_value(&panel);
    tx.execute("INSERT INTO ingest.slr_source_batch_mp_head(consumer_ref,revision,rows_sha256,panel_sha256,panel,state_format)
      VALUES($1,$2,$3,$4,$5,'indexed-v2') ON CONFLICT(consumer_ref) DO UPDATE SET
      rows_sha256=EXCLUDED.rows_sha256,panel_sha256=EXCLUDED.panel_sha256,panel=EXCLUDED.panel,state_format=EXCLUDED.state_format",
      &[&consumer,&rev,&root,&ph,&pv])?;
    // Count distinct features from the existing incidence once at migration.
    // Support bucket zero is reserved for total distinct positive features.
    let distinct=i64n(full.incidence().coordinates().len())?;
    if distinct>0{tx.execute("INSERT INTO ingest.slr_source_batch_mp_frequency VALUES($1,0,$2)",&[&consumer,&distinct])?;}
    tx.commit()?;
    Ok(json!({"schema":"slr.native-mp-index-migration.v1","rows":rows.len(),"revision":rev,
      "full_reference_checked":true,"candidate_only":true,"proof_payment_created":false}))
}

fn add_count<K:Ord>(m:&mut BTreeMap<K,i64>,k:K,n:i64)->Result<(),Error>{
    let x=m.entry(k).or_default();*x=x.checked_add(n).ok_or_else(invariant)?;Ok(())
}
fn validate_panel(p:&BinaryPanelCheckpoint<String>)->Result<(),Error>{
    let k=p.columns.len();
    if k!=p.eligible.min(32)||p.pairs.len()!=k||p.pairs.iter().any(|r|r.len()!=k){return Err(invariant());}
    for i in 0..k{
        let a=p.columns[i].1;
        if a==0||a>=p.n{return Err(invariant());}
        if i>0&&(p.columns[i-1].1<a||(p.columns[i-1].1==a&&p.columns[i-1].0>=p.columns[i].0)){return Err(invariant());}
        for j in 0..k{
            let b=p.columns[j].1;let v=p.pairs[i][j];
            if b>p.n||v!=p.pairs[j][i]||v>a.min(b)||v<a.saturating_sub(p.n-b)||(i==j&&v!=a){return Err(invariant());}
        }
    }
    Ok(())
}
fn apply_frequency(tx:&mut Transaction<'_>,c:&str,changes:BTreeMap<i64,i64>)->Result<(),Error>{
    let keys=changes.keys().copied().collect::<Vec<_>>();
    let old=tx.query("SELECT support,feature_count FROM ingest.slr_source_batch_mp_frequency
      WHERE consumer_ref=$1 AND support=ANY($2::bigint[])",&[&c,&keys])?
      .into_iter().map(|r|(r.get::<_,i64>(0),r.get::<_,i64>(1))).collect::<BTreeMap<_,_>>();
    let mut put=Vec::new();let mut del=Vec::new();
    for (k,d) in changes{if d==0{continue;}
        let v=old.get(&k).copied().unwrap_or(0).checked_add(d).ok_or_else(invariant)?;
        if v<0{return Err(invariant());}
        if v==0{del.push(k);}else{put.push(json!({"support":k,"feature_count":v}));}
    }
    tx.execute("DELETE FROM ingest.slr_source_batch_mp_frequency WHERE consumer_ref=$1 AND support=ANY($2::bigint[])",&[&c,&del])?;
    tx.execute("INSERT INTO ingest.slr_source_batch_mp_frequency(consumer_ref,support,feature_count)
      SELECT $1,x.* FROM jsonb_to_recordset($2::jsonb) AS x(support bigint,feature_count bigint)
      ON CONFLICT(consumer_ref,support) DO UPDATE SET feature_count=EXCLUDED.feature_count",&[&c,&json!(put)])?;
    Ok(())
}
/// Source-local signed update on the migrated owner. No full row read, owner
/// order export, score vector, or global feature enumeration on this path.
pub(crate) fn apply_indexed_batch_moments_tx(tx:&mut Transaction<'_>,consumer:&str,packet:&Value,
    feature:&dyn Fn(&Value)->Option<BTreeSet<String>>)->Result<Value,Error>{
    if packet["schema"]!="slr.original-relation-query.v1"||packet["scope"]!="complete_recorded_checked_pnf_batches"
      ||packet["complete_recorded_query"]!=true||packet["historical_packet_anchor_reopened"]!=false
      ||packet["exact_persisted_packet_readback"]!=false||!packet["numeric_run_ref"].is_null()
      ||!packet["snapshot_ref"].is_null()||!packet["packet_sha256"].is_null()
      ||packet["full_document_parser_coverage"]!=true||packet["complete_recorded_parser_region_batch_coverage"]!=true
      ||packet["world_truth_paid"]!=false||packet["governed_identity_paid"]!=false{return Err(Error::ForeignSource);}
    lock_mp(tx,consumer)?;
    let h=tx.query_opt("SELECT revision,rows_sha256,panel_sha256,panel,state_format FROM ingest.slr_source_batch_mp_head
      WHERE consumer_ref=$1 FOR UPDATE",&[&consumer])?.ok_or_else(invariant)?;
    if h.get::<_,String>(4)!="indexed-v2"{return Err(invariant());}
    let rev:i64=h.get(0);let root:String=h.get(1);let p=read_panel(&h.get::<_,Value>(3))?;
    validate_panel(&p)?;if h.get::<_,String>(2)!=panel_digest(&p)?{return Err(invariant());}
    let revision=required(packet,"source_revision_ref")?;let parser=required(packet,"parser_run_ref")?;
    let sha=required(packet,"source_sha256")?;let inventory=required(packet,"recorded_inventory_sha256")?;
    let scope=digest(&(revision,parser,sha))?;
    let prior=read_rows(tx,consumer,Some(&scope))?;
    let old=tx.query_opt("SELECT source_revision_ref,parser_run_ref,source_sha256,inventory_sha256,scope_rows_sha256
      FROM ingest.slr_source_batch_mp_scope WHERE consumer_ref=$1 AND scope_ref=$2",&[&consumer,&scope])?;
    let prior_hash=rows_digest(&prior)?;
    let inventory_changed=if let Some(r)=old{
        if r.get::<_,String>(0)!=revision||r.get::<_,String>(1)!=parser||r.get::<_,String>(2)!=sha
          ||r.get::<_,Option<String>>(4).as_deref()!=Some(prior_hash.as_str()){return Err(invariant());}
        r.get::<_,String>(3)!=inventory
    }else{if !prior.is_empty(){return Err(invariant());}true};
    let mut next=Rows::new();
    for batch in packet["original_factor_batches"].as_array().ok_or(Error::ForeignSource)?{
        let k=(scope.clone(),required(batch,"batch_ref")?.to_owned());
        if next.insert(k,feature(batch).ok_or(Error::ForeignSource)?).is_some(){return Err(invariant());}
    }
    if next.len()>1000000{return Err(invariant());}
    let delta=prior.keys().chain(next.keys()).collect::<BTreeSet<_>>().into_iter()
      .filter_map(|k|{let a=prior.get(k);let b=next.get(k);(a!=b).then(|| (k.clone(),(a.cloned(),b.cloned())))})
      .collect::<CheckedRowDelta<Owner,String>>();
    if delta.is_empty()&&!inventory_changed{
        return Ok(json!({"schema":"slr.native-indexed-batch-panel.v2","revision":rev,"scope_ref":scope,"changed_rows":0,
          "integer_panel":panel_value(&p),"exact_replay":true,"full_world_inventory_reopened":false,
          "scores_materialized":false,"candidate_only":true,"whole_campaign_mp_coverage_paid":false}));
    }
    let n=change_count(p.n,i64n(next.len())?-i64n(prior.len())?)?;
    if n>1000000{return Err(invariant());}
    let mut supports=BTreeMap::new();let mut touched=Vec::new();let mut put=Vec::new();let mut del=Vec::new();
    for (k,(a,b)) in &delta{
        touched.push(k.1.clone());
        if let Some(a)=a{for f in a{add_count(&mut supports,f.clone(),-1)?;}}
        if let Some(b)=b{for f in b{add_count(&mut supports,f.clone(),1)?;}put.push(json!({"batch_ref":k.1,"features":b}));}
        else{del.push(k.1.clone());}
    }
    let features=supports.keys().cloned().collect::<Vec<_>>();
    let counts=tx.query("SELECT feature,support FROM ingest.slr_source_batch_mp_support
      WHERE consumer_ref=$1 AND feature=ANY($2::text[])",&[&consumer,&features])?.into_iter()
      .map(|r|(r.get::<_,String>(0),r.get::<_,i64>(1))).collect::<BTreeMap<_,_>>();
    let mut freq=BTreeMap::new();let mut support_put=Vec::new();let mut support_del=Vec::new();
    for (f,d) in supports{if d==0{continue;}
        let a=counts.get(&f).copied().unwrap_or(0);let b=a.checked_add(d).ok_or_else(invariant)?;
        if b<0||b>i64n(n)?{return Err(invariant());}
        if a>0{add_count(&mut freq,a,-1)?;}else if b>0{add_count(&mut freq,0,1)?;}
        if b>0{add_count(&mut freq,b,1)?;support_put.push(json!({"feature":f,"support":b}));}
        else{support_del.push(f);add_count(&mut freq,0,-1)?;}
    }
    let next_hash=rows_digest(&next)?;
    tx.execute("INSERT INTO ingest.slr_source_batch_mp_scope(consumer_ref,scope_ref,source_revision_ref,parser_run_ref,source_sha256,inventory_sha256,scope_rows_sha256)
      VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT(consumer_ref,scope_ref) DO UPDATE SET inventory_sha256=EXCLUDED.inventory_sha256,scope_rows_sha256=EXCLUDED.scope_rows_sha256",
      &[&consumer,&scope,&revision,&parser,&sha,&inventory,&next_hash])?;
    tx.execute("DELETE FROM ingest.slr_source_batch_mp_posting WHERE consumer_ref=$1 AND scope_ref=$2 AND batch_ref=ANY($3::text[])",&[&consumer,&scope,&touched])?;
    tx.execute("DELETE FROM ingest.slr_source_batch_mp_row WHERE consumer_ref=$1 AND scope_ref=$2 AND batch_ref=ANY($3::text[])",&[&consumer,&scope,&del])?;
    tx.execute("INSERT INTO ingest.slr_source_batch_mp_row(consumer_ref,scope_ref,batch_ref,features)
      SELECT $1,$2,x.* FROM jsonb_to_recordset($3::jsonb) AS x(batch_ref text,features text[])
      ON CONFLICT(consumer_ref,scope_ref,batch_ref) DO UPDATE SET features=EXCLUDED.features",&[&consumer,&scope,&json!(put)])?;
    tx.execute("INSERT INTO ingest.slr_source_batch_mp_posting(consumer_ref,feature,scope_ref,batch_ref)
      SELECT consumer_ref,unnest(features),scope_ref,batch_ref FROM ingest.slr_source_batch_mp_row
      WHERE consumer_ref=$1 AND scope_ref=$2 AND batch_ref=ANY($3::text[])",&[&consumer,&scope,&touched])?;
    tx.execute("DELETE FROM ingest.slr_source_batch_mp_support WHERE consumer_ref=$1 AND feature=ANY($2::text[])",&[&consumer,&support_del])?;
    tx.execute("INSERT INTO ingest.slr_source_batch_mp_support(consumer_ref,feature,support)
      SELECT $1,x.* FROM jsonb_to_recordset($2::jsonb) AS x(feature text,support bigint)
      ON CONFLICT(consumer_ref,feature) DO UPDATE SET support=EXCLUDED.support",&[&consumer,&json!(support_put)])?;
    apply_frequency(tx,consumer,freq)?;
    let ni=i64n(n)?;
    let distinct:i64=tx.query_one("SELECT COALESCE((SELECT feature_count FROM ingest.slr_source_batch_mp_frequency WHERE consumer_ref=$1 AND support=0),0)",&[&consumer])?.get(0);
    let universal:i64=if n==0{0}else{tx.query_one("SELECT COALESCE((SELECT feature_count FROM ingest.slr_source_batch_mp_frequency WHERE consumer_ref=$1 AND support=$2),0)",&[&consumer,&ni])?.get(0)};
    let eligible=usize_n(distinct.checked_sub(universal).ok_or_else(invariant)?)?;
    let columns=tx.query("SELECT feature,support FROM ingest.slr_source_batch_mp_support WHERE consumer_ref=$1 AND support<$2
      ORDER BY support DESC,feature COLLATE \"C\" LIMIT 32",&[&consumer,&ni])?.into_iter()
      .map(|r|Ok((r.get::<_,String>(0),usize_n(r.get(1))?))).collect::<Result<Vec<_>,Error>>()?;
    let old_cols=p.columns.iter().map(|(f,_)|f).collect::<BTreeSet<_>>();
    let k=columns.len();
    let mut joins=Vec::new();
    let mut requested=BTreeSet::new();
    for i in 0..k{for j in i..k{
        let a=&columns[i].0;let b=&columns[j].0;
        if !old_cols.contains(a)||!old_cols.contains(b){
            joins.push(json!({"i":i,"j":j,"a":a,"b":b}));
            requested.insert((i,j));
        }
    }}
    // Retain the set-wise SQL receiver. Verify every requested coordinate
    // exactly once before the common transport operator consumes it.
    let mut intersections=BTreeMap::new();
    if !joins.is_empty(){
        for r in tx.query("SELECT x.i,x.j,(SELECT count(*) FROM ingest.slr_source_batch_mp_posting a
          JOIN ingest.slr_source_batch_mp_posting b USING(consumer_ref,scope_ref,batch_ref)
          WHERE a.consumer_ref=$1 AND a.feature=x.a AND b.feature=x.b)
          FROM jsonb_to_recordset($2::jsonb) AS x(i bigint,j bigint,a text,b text)",&[&consumer,&json!(joins)])?{
            let i=usize_n(r.get(0))?;let j=usize_n(r.get(1))?;let v=usize_n(r.get(2))?;
            if !requested.remove(&(i,j))||intersections.insert((columns[i].0.clone(),columns[j].0.clone()),v).is_some(){
                return Err(invariant());
            }
        }
    }
    if !requested.is_empty(){return Err(invariant());}
    let (panel,_rank_changed)=sensiblaw_core::shared_incidence::transport_binary_panel(
        &p,n,eligible,columns,32,&delta,|a,b|intersections.remove(&(a.clone(),b.clone())))
        .ok_or_else(invariant)?;
    if !intersections.is_empty(){return Err(invariant());}
    validate_panel(&panel)?;
    let new_rev=rev.checked_add(1).ok_or_else(invariant)?;
    let ph=panel_digest(&panel)?;let pv=panel_value(&panel);
    let next_root=digest(&("indexed-v2-step",root,new_rev,&scope,prior_hash,next_hash,inventory,&ph))?;
    tx.execute("UPDATE ingest.slr_source_batch_mp_head SET revision=$2,rows_sha256=$3,panel_sha256=$4,panel=$5
      WHERE consumer_ref=$1 AND state_format='indexed-v2'",&[&consumer,&new_rev,&next_root,&ph,&pv])?;
    Ok(json!({"schema":"slr.native-indexed-batch-panel.v2","revision":new_rev,"scope_ref":scope,
      "changed_rows":delta.len(),"prior_source_rows":prior.len(),"source_batch_rows":next.len(),
      "integer_panel":pv,"new_pair_joins":joins.len(),"exact_replay":false,"full_world_inventory_reopened":false,
      "scores_materialized":false,"candidate_only":true,"whole_campaign_mp_coverage_paid":false,
      "actual_examined_rows_measured":false}))
}

/// Explicit cold reference/score receiver, never used for an ordinary update.
pub fn inspect_native_indexed_batch_moments(config:&crate::DatabaseConfig,consumer:&str,
    diagnostic:&dyn Fn(&NativeBatchMomentIndex)->Value)->Result<Value,Error>{
    use postgres::{Client,NoTls,IsolationLevel};
    let mut db=Client::connect(config.database_url(),NoTls)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start()?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'")?;
    let h=tx.query_one("SELECT revision,panel_sha256,panel,state_format FROM ingest.slr_source_batch_mp_head WHERE consumer_ref=$1",&[&consumer])?;
    if h.get::<_,String>(3)!="indexed-v2"{return Err(invariant());}
    let rows=read_rows(&mut tx,consumer,None)?;
    let index=NativeBatchMomentIndex::new(SharedIncidence::from_rows(rows.clone()).ok_or_else(invariant)?,32);
    let p=index.panel().checkpoint();
    if read_panel(&h.get::<_,Value>(2))?!=p||h.get::<_,String>(1)!=panel_digest(&p)?{return Err(invariant());}
    // Verify every materialized inverse in the explicit audit, never in
    // ordinary source-local updates. EXCEPT is symmetric.
    let bad:bool=tx.query_one("WITH expected AS (
        SELECT consumer_ref,unnest(features) AS feature,scope_ref,batch_ref
        FROM ingest.slr_source_batch_mp_row WHERE consumer_ref=$1),
      actual AS (SELECT consumer_ref,feature,scope_ref,batch_ref FROM ingest.slr_source_batch_mp_posting WHERE consumer_ref=$1)
      SELECT EXISTS((SELECT * FROM expected EXCEPT SELECT * FROM actual)
         UNION ALL (SELECT * FROM actual EXCEPT SELECT * FROM expected))",&[&consumer])?.get(0);
    if bad{return Err(invariant());}
    let mut counts=BTreeMap::new();let mut freq=BTreeMap::<i64,i64>::new();
    for (f,owners) in index.incidence().coordinates(){
        let c=i64n(owners.len())?;counts.insert(f.clone(),c);add_count(&mut freq,c,1)?;
    }
    if !counts.is_empty(){freq.insert(0,i64n(counts.len())?);}
    let actual=tx.query("SELECT feature,support FROM ingest.slr_source_batch_mp_support WHERE consumer_ref=$1",&[&consumer])?
        .into_iter().map(|r|(r.get::<_,String>(0),r.get::<_,i64>(1))).collect::<BTreeMap<_,_>>();
    let actual_freq=tx.query("SELECT support,feature_count FROM ingest.slr_source_batch_mp_frequency WHERE consumer_ref=$1",&[&consumer])?
        .into_iter().map(|r|(r.get::<_,i64>(0),r.get::<_,i64>(1))).collect::<BTreeMap<_,_>>();
    if actual!=counts||actual_freq!=freq{return Err(invariant());}
    let mut by_scope=BTreeMap::<String,Rows>::new();
    for (k,v) in &rows{by_scope.entry(k.0.clone()).or_default().insert(k.clone(),v.clone());}
    for r in tx.query("SELECT scope_ref,scope_rows_sha256 FROM ingest.slr_source_batch_mp_scope WHERE consumer_ref=$1",&[&consumer])?{
        let scope:String=r.get(0);let expected=rows_digest(&by_scope.remove(&scope).unwrap_or_default())?;
        if r.get::<_,Option<String>>(1).as_deref()!=Some(expected.as_str()){return Err(invariant());}
    }
    if !by_scope.is_empty(){return Err(invariant());}
    let out=json!({"schema":"slr.native-indexed-mp-explicit-audit.v2","revision":h.get::<_,i64>(0),
      "integer_panel":panel_value(&p),"owner_order":rows.keys().collect::<Vec<_>>(),
      "diagnostic":diagnostic(&index),"full_rebuild_reference_checked":true,
      "transpose_support_frequency_scope_hashes_checked":true,"candidate_only":true,
      "whole_campaign_mp_coverage_paid":false});
    tx.rollback()?;Ok(out)
}

/// Read the existing indexed owner and an immutable source-inventory pin.
/// A warm pin observation is not an independent full-row rebuild.
pub(crate) fn inspect_indexed_source_panel(config:&crate::DatabaseConfig,consumer:&str,
    revision:&str,parser:&str,sha:&str,inventory:Option<&str>)->Result<Value,Error>{
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead).read_only(true).start()?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'")?;
    let installed:bool=tx.query_one("SELECT to_regclass('ingest.slr_source_batch_mp_head') IS NOT NULL
        AND to_regclass('ingest.slr_source_batch_mp_support') IS NOT NULL",&[])?.get(0);
    if !installed{return Ok(json!({"status":"held_missing_indexed_mp_owner"}));}
    let head=tx.query_opt("SELECT revision,state_format,panel_sha256,panel FROM ingest.slr_source_batch_mp_head
        WHERE consumer_ref=$1",&[&consumer])?;
    let Some(head)=head else{return Ok(json!({"status":"held_missing_indexed_mp_owner"}));};
    if head.get::<_,String>(1)!="indexed-v2"{return Ok(json!({"status":"held_missing_indexed_mp_owner"}));}
    let panel=read_panel(&head.get::<_,Value>(3))?;
    validate_panel(&panel)?;
    if head.get::<_,String>(2)!=panel_digest(&panel)?{return Err(invariant());}
    let key=digest(&(revision,parser,sha))?;
    let row=tx.query_opt("SELECT source_revision_ref,parser_run_ref,source_sha256,inventory_sha256,scope_rows_sha256
        FROM ingest.slr_source_batch_mp_scope WHERE consumer_ref=$1 AND scope_ref=$2",&[&consumer,&key])?;
    let present=if let Some(row)=row{
        if row.get::<_,String>(0)!=revision||row.get::<_,String>(1)!=parser||row.get::<_,String>(2)!=sha
          ||row.get::<_,Option<String>>(4).is_none(){return Err(invariant());}
        let same=inventory.is_some_and(|i|row.get::<_,String>(3)==i);
        // An empty indexed image must not suppress a nonempty original
        // source producer. This is only a cheap inverse existence test,
        // not the explicit full feature audit below.
        same&&tx.query_one("SELECT EXISTS(SELECT 1 FROM ingest.slr_source_batch_mp_row
            WHERE consumer_ref=$1 AND scope_ref=$2) OR NOT EXISTS(
            SELECT 1 FROM pnf.statement_candidate_batch b JOIN corpus.source_statement s ON s.statement_ref=b.statement_ref
            WHERE s.source_revision_ref=$3 AND b.parser_receipt_ref='db-parser:'||$4||':'||b.exact_span_ref)",
            &[&consumer,&key,&revision,&parser])?.get::<_,bool>(0)
    }else{false};
    tx.rollback()?;
    Ok(json!({"status":if present{"retained_indexed_mp_scope_matches"}else{"indexed_mp_scope_requires_observation"},
       "scope_ref":key,"revision":head.get::<_,i64>(0),"integer_panel":panel_value(&panel),
       "full_reference_rebuilt":false,"writes_database":false,"candidate_only":true}))
}

/// Independent recorded batch-key coverage for one exact retained source.
/// This is deliberately not a semantic or whole-campaign MP assertion.
pub fn inspect_native_mp_source_coverage(config:&crate::DatabaseConfig,consumer:&str,
    revision:&str,parser:&str)->Result<Value,Error>{
    if [consumer,revision,parser].iter().any(|x|x.trim().is_empty()){return Err(Error::ForeignSource);}
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead).read_only(true).start()?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'")?;
    let source=tx.query_one("SELECT s.content_digest_ref FROM ingest.generic_source_revision s
        JOIN ingest.parser_run p USING(source_revision_ref)
        WHERE s.source_revision_ref=$1 AND p.parser_run_ref=$2 AND p.status='complete'
          AND s.candidate_only AND NOT s.creates_semantic_authority AND NOT s.applicability_promoted AND NOT s.claim_truth_promoted
          AND p.candidate_only AND NOT p.creates_semantic_authority AND NOT p.applicability_promoted AND NOT p.claim_truth_promoted",
        &[&revision,&parser])?;
    let digest_ref:String=source.get(0);
    let sha=digest_ref.strip_prefix("sha256:").ok_or(Error::ForeignSource)?;
    let scope=digest(&(revision,parser,sha))?;
    let h=tx.query_opt("SELECT revision,panel_sha256,panel,state_format FROM ingest.slr_source_batch_mp_head WHERE consumer_ref=$1",&[&consumer])?.ok_or_else(invariant)?;
    if h.get::<_,String>(3)!="indexed-v2"{return Err(invariant());}
    let panel=read_panel(&h.get::<_,Value>(2))?;validate_panel(&panel)?;
    if h.get::<_,String>(1)!=panel_digest(&panel)?{return Err(invariant());}
    let registered=tx.query_opt("SELECT source_revision_ref,parser_run_ref,source_sha256,scope_rows_sha256
        FROM ingest.slr_source_batch_mp_scope WHERE consumer_ref=$1 AND scope_ref=$2",&[&consumer,&scope])?;
    if let Some(r)=&registered{
        if r.get::<_,String>(0)!=revision||r.get::<_,String>(1)!=parser||r.get::<_,String>(2)!=sha
          ||r.get::<_,Option<String>>(3).is_none(){return Err(invariant());}
    }
    let row=tx.query_one("WITH expected AS MATERIALIZED(
        SELECT b.batch_ref FROM pnf.statement_candidate_batch b JOIN corpus.source_statement s ON s.statement_ref=b.statement_ref
        WHERE s.source_revision_ref=$3 AND b.parser_receipt_ref='db-parser:'||$4||':'||b.exact_span_ref
          AND s.candidate_only AND NOT s.creates_semantic_authority AND NOT s.applicability_promoted AND NOT s.claim_truth_promoted
      ), actual AS MATERIALIZED(
        SELECT batch_ref FROM ingest.slr_source_batch_mp_row WHERE consumer_ref=$1 AND scope_ref=$2
      ) SELECT (SELECT count(*) FROM expected),(SELECT count(*) FROM actual),
        (SELECT count(*) FROM (SELECT * FROM expected EXCEPT SELECT * FROM actual) missing),
        (SELECT count(*) FROM (SELECT * FROM actual EXCEPT SELECT * FROM expected) extra)",
        &[&consumer,&scope,&revision,&parser])?;
    let (expected,actual,missing,extra):(i64,i64,i64,i64)=(row.get(0),row.get(1),row.get(2),row.get(3));
    let exact=registered.is_some()&&expected>0&&missing==0&&extra==0&&expected==actual;
    let status=if expected==0{"held_empty_original_batch_inventory"}
        else if registered.is_none(){"held_missing_mp_source_scope"}
        else if !exact{"held_mp_batch_key_difference"}else{"recorded_mp_batch_keys_equal"};
    let out=json!({"schema":"slr.native-mp-source-coverage.v1","status":status,
        "consumer_ref":consumer,"source_revision_ref":revision,"parser_run_ref":parser,
        "source_sha256":sha,"scope_ref":scope,"panel_revision":h.get::<_,i64>(0),"panel_n":panel.n,
        "scope_present":registered.is_some(),"expected_batch_rows":expected,"actual_batch_rows":actual,
        "missing_batch_rows":missing,"extra_batch_rows":extra,"exact_nonempty_recorded_batch_keys":exact,
        "shared_read_only_transaction":true,"feature_values_independently_verified":false,
        "whole_campaign_mp_coverage_paid":false,"candidate_only":true,"writes_database":false});
    tx.rollback()?;Ok(out)
}

/// Compare the original checked producer feature rows with the actual
/// persisted MP rows, not a reconstruction from the MP owner itself.
pub(crate) fn compare_source_features_on_tx(tx:&mut Transaction<'_>,consumer:&str,packet:&Value,
    feature:&dyn Fn(&Value)->Option<BTreeSet<String>>)->Result<Value,Error>{
    if consumer.trim().is_empty(){return Err(Error::ForeignSource);}
    let revision=required(packet,"source_revision_ref")?;let parser=required(packet,"parser_run_ref")?;
    let sha=required(packet,"source_sha256")?;let inventory=required(packet,"recorded_inventory_sha256")?;
    let scope=digest(&(revision,parser,sha))?;
    let mut expected=Rows::new();
    for batch in packet["original_factor_batches"].as_array().ok_or(Error::ForeignSource)?{
        let key=(scope.clone(),required(batch,"batch_ref")?.to_owned());
        if expected.insert(key,feature(batch).ok_or(Error::ForeignSource)?).is_some(){return Err(invariant());}
    }
    if expected.is_empty()||expected.len()>1000000{return Err(invariant());}
    let actual=read_rows(tx,consumer,Some(&scope))?;
    let head=tx.query_opt("SELECT revision,panel_sha256,panel,state_format FROM ingest.slr_source_batch_mp_head WHERE consumer_ref=$1",&[&consumer])?.ok_or_else(invariant)?;
    if head.get::<_,String>(3)!="indexed-v2"{return Err(invariant());}
    let panel=read_panel(&head.get::<_,Value>(2))?;validate_panel(&panel)?;
    if head.get::<_,String>(1)!=panel_digest(&panel)?{return Err(invariant());}
    let retained=tx.query_opt("SELECT source_revision_ref,parser_run_ref,source_sha256,inventory_sha256,scope_rows_sha256
        FROM ingest.slr_source_batch_mp_scope WHERE consumer_ref=$1 AND scope_ref=$2",&[&consumer,&scope])?;
    let actual_digest=rows_digest(&actual)?;let expected_digest=rows_digest(&expected)?;
    let inventory_matches=if let Some(row)=retained{
        if row.get::<_,String>(0)!=revision||row.get::<_,String>(1)!=parser||row.get::<_,String>(2)!=sha
          ||row.get::<_,Option<String>>(4).as_deref()!=Some(actual_digest.as_str()){return Err(invariant());}
        row.get::<_,String>(3)==inventory
    }else{if !actual.is_empty(){return Err(invariant());}false};
    let missing=expected.keys().filter(|k|!actual.contains_key(*k)).count();
    let extra=actual.keys().filter(|k|!expected.contains_key(*k)).count();
    let changed=expected.iter().filter(|(k,v)|actual.get(*k).is_some_and(|a|a!=*v)).count();
    let exact=inventory_matches&&missing==0&&extra==0&&changed==0&&expected_digest==actual_digest;
    Ok(json!({"schema":"slr.native-mp-source-feature-audit.v1","consumer_ref":consumer,
      "source_revision_ref":revision,"parser_run_ref":parser,"source_sha256":sha,"scope_ref":scope,
      "original_inventory_sha256":inventory,"retained_inventory_matches":inventory_matches,
      "expected_rows":expected.len(),"actual_rows":actual.len(),"missing_rows":missing,"extra_rows":extra,
      "changed_feature_rows":changed,"expected_rows_sha256":expected_digest,"actual_rows_sha256":actual_digest,
      "exact_nonempty_original_features_equal":exact,"panel_revision":head.get::<_,i64>(0),"integer_panel":panel_value(&panel),
      "nondegenerate_consumer_panel":panel.n>=2&&!panel.columns.is_empty(),"shared_read_only_transaction":true,
      "whole_campaign_mp_coverage_paid":false,"candidate_only":true,"writes_database":false}))
}
