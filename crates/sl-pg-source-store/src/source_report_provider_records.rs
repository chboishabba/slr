//! Current provider record pointers derived from exact source-local
//! acquisition work. Raw payloads reuse the immutable import byte owner;
//! no separate semantic store. History retains all continuations and failures.
use crate::DatabaseConfig;
use postgres::{Client,NoTls,Transaction,IsolationLevel};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};

pub(crate) const DDL:&str=r#"
CREATE TABLE IF NOT EXISTS ingest.source_report_provider_record(
 consumer_ref text NOT NULL,campaign_ref text NOT NULL,kind text NOT NULL CHECK(kind IN ('search','entity')),
 record_key text NOT NULL,revision bigint NOT NULL CHECK(revision>0),payload_sha256 text NOT NULL,
 PRIMARY KEY(consumer_ref,campaign_ref,kind,record_key),
 FOREIGN KEY(consumer_ref,campaign_ref) REFERENCES ingest.source_report_campaign_adoption(consumer_ref,campaign_ref),
 FOREIGN KEY(consumer_ref,payload_sha256) REFERENCES ingest.source_report_campaign_import_bytes(consumer_ref,payload_sha256));
CREATE TABLE IF NOT EXISTS ingest.source_report_provider_record_history(
 consumer_ref text NOT NULL,campaign_ref text NOT NULL,kind text NOT NULL,record_key text NOT NULL,
 revision bigint NOT NULL CHECK(revision>0),prior_sha256 text,payload_sha256 text NOT NULL,operation_ref text NOT NULL,
 PRIMARY KEY(consumer_ref,campaign_ref,kind,record_key,revision),
 FOREIGN KEY(consumer_ref,campaign_ref,operation_ref) REFERENCES ingest.source_report_acquisition(consumer_ref,campaign_ref,operation_ref),
 FOREIGN KEY(consumer_ref,payload_sha256) REFERENCES ingest.source_report_campaign_import_bytes(consumer_ref,payload_sha256),
 FOREIGN KEY(consumer_ref,prior_sha256) REFERENCES ingest.source_report_campaign_import_bytes(consumer_ref,payload_sha256));
CREATE TABLE IF NOT EXISTS ingest.source_report_campaign_step_provider(
 consumer_ref text NOT NULL,campaign_ref text NOT NULL,operation_ref text NOT NULL,
 kind text NOT NULL,record_key text NOT NULL,payload_sha256 text NOT NULL,
 PRIMARY KEY(consumer_ref,campaign_ref,operation_ref,kind,record_key),
 FOREIGN KEY(consumer_ref,campaign_ref,operation_ref)
 REFERENCES ingest.source_report_campaign_step(consumer_ref,campaign_ref,operation_ref),
 FOREIGN KEY(consumer_ref,payload_sha256) REFERENCES ingest.source_report_campaign_import_bytes(consumer_ref,payload_sha256));
CREATE OR REPLACE FUNCTION ingest.guard_source_report_provider_history() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN RAISE EXCEPTION 'provider record history is immutable'; END;
$$;
CREATE OR REPLACE FUNCTION ingest.guard_source_report_step_provider_insert() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF NOT EXISTS(SELECT 1 FROM ingest.source_report_campaign_step s
     JOIN ingest.source_report_campaign_head h USING(consumer_ref,campaign_ref)
     JOIN ingest.source_report_acquisition a USING(consumer_ref,campaign_ref,operation_ref)
     WHERE s.consumer_ref=NEW.consumer_ref AND s.campaign_ref=NEW.campaign_ref
       AND s.operation_ref=NEW.operation_ref AND s.step_ref=h.head_ref
       AND s.sequence=h.sequence AND a.published_step_ref IS NULL
       AND a.outcome->'result' ? 'Ok') THEN
   RAISE EXCEPTION 'provider readset is sealed or foreign';
 END IF;
 RETURN NEW;
END;
$$;
DO $$
BEGIN
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid='ingest.source_report_campaign_step_provider'::regclass
   AND tgname='guard_source_report_step_provider_insert') THEN
 CREATE TRIGGER guard_source_report_step_provider_insert BEFORE INSERT ON ingest.source_report_campaign_step_provider
 FOR EACH ROW EXECUTE FUNCTION ingest.guard_source_report_step_provider_insert();
 END IF;
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid='ingest.source_report_provider_record_history'::regclass
   AND tgname='guard_source_report_provider_history') THEN
 CREATE TRIGGER guard_source_report_provider_history BEFORE UPDATE OR DELETE ON ingest.source_report_provider_record_history
 FOR EACH ROW EXECUTE FUNCTION ingest.guard_source_report_provider_history();
 END IF;
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid='ingest.source_report_campaign_step_provider'::regclass
   AND tgname='guard_source_report_provider_history') THEN
 CREATE TRIGGER guard_source_report_provider_history BEFORE UPDATE OR DELETE ON ingest.source_report_campaign_step_provider
 FOR EACH ROW EXECUTE FUNCTION ingest.guard_source_report_provider_history();
 END IF;
END; $$;

-- Derived operation-local retrieval scheduling; original provider payloads
-- and immutable history remain in the existing owner above.
CREATE TABLE IF NOT EXISTS ingest.source_report_provider_workset(
 consumer_ref text NOT NULL,campaign_ref text NOT NULL,operation_ref text NOT NULL,
 binding jsonb NOT NULL,seed_sha256 text NOT NULL,total_keys bigint NOT NULL CHECK(total_keys>=0 AND total_keys<=20000),
 completed_keys bigint NOT NULL DEFAULT 0 CHECK(completed_keys>=0 AND completed_keys<=total_keys),
 search_keys bigint NOT NULL CHECK(search_keys>=0 AND search_keys<=10000 AND search_keys<=total_keys AND total_keys-search_keys<=10000),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 PRIMARY KEY(consumer_ref,campaign_ref,operation_ref),
 FOREIGN KEY(consumer_ref,campaign_ref,operation_ref)
 REFERENCES ingest.source_report_acquisition(consumer_ref,campaign_ref,operation_ref));
CREATE TABLE IF NOT EXISTS ingest.source_report_provider_workset_key(
 consumer_ref text NOT NULL,campaign_ref text NOT NULL,operation_ref text NOT NULL,
 kind text NOT NULL CHECK(kind IN ('search','entity')),record_key text NOT NULL,
 payload_sha256 text,
 PRIMARY KEY(consumer_ref,campaign_ref,operation_ref,kind,record_key),
 FOREIGN KEY(consumer_ref,campaign_ref,operation_ref)
 REFERENCES ingest.source_report_provider_workset(consumer_ref,campaign_ref,operation_ref),
 FOREIGN KEY(consumer_ref,payload_sha256)
 REFERENCES ingest.source_report_campaign_import_bytes(consumer_ref,payload_sha256));
CREATE INDEX IF NOT EXISTS source_report_provider_workset_pending_idx
 ON ingest.source_report_provider_workset_key(consumer_ref,campaign_ref,operation_ref,kind DESC,record_key COLLATE "C")
 WHERE payload_sha256 IS NULL;
-- One immutable incidence, not a second source or retrieval store.
CREATE TABLE IF NOT EXISTS ingest.source_report_source_representation(
 consumer_ref text NOT NULL,campaign_ref text NOT NULL,operation_ref text NOT NULL,
 delta_ref text NOT NULL,coverage jsonb NOT NULL,
 PRIMARY KEY(consumer_ref,campaign_ref,operation_ref),
 FOREIGN KEY(consumer_ref,campaign_ref,operation_ref)
 REFERENCES ingest.source_report_provider_workset(consumer_ref,campaign_ref,operation_ref),
 FOREIGN KEY(consumer_ref,delta_ref) REFERENCES ingest.source_report_candidate_delta(consumer_ref,delta_ref));
DO $$ BEGIN
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid='ingest.source_report_source_representation'::regclass
  AND tgname='guard_source_representation') THEN
 CREATE TRIGGER guard_source_representation BEFORE UPDATE OR DELETE ON ingest.source_report_source_representation
 FOR EACH ROW EXECUTE FUNCTION ingest.guard_source_report_provider_history();
 END IF;
END; $$;
CREATE OR REPLACE FUNCTION ingest.guard_source_report_workset_key_completion() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='INSERT' THEN
   IF NEW.payload_sha256 IS NULL THEN RETURN NEW; END IF;
 ELSIF TG_OP='UPDATE' THEN
   IF OLD.payload_sha256 IS NULL AND NEW.payload_sha256 IS NOT NULL
      AND (to_jsonb(OLD)-'payload_sha256')=(to_jsonb(NEW)-'payload_sha256')
      AND EXISTS(SELECT 1 FROM ingest.source_report_campaign_adoption a
        LEFT JOIN ingest.source_report_provider_record p ON p.consumer_ref=a.consumer_ref AND p.campaign_ref=a.campaign_ref
           AND p.kind=NEW.kind AND p.record_key=NEW.record_key
        LEFT JOIN ingest.source_report_campaign_import_record i ON i.consumer_ref=a.consumer_ref AND i.campaign_ref=a.campaign_ref
           AND i.manifest_ref=a.manifest_ref AND i.kind=NEW.kind AND i.record_key=NEW.record_key
        WHERE a.consumer_ref=NEW.consumer_ref AND a.campaign_ref=NEW.campaign_ref
          AND COALESCE(p.payload_sha256,i.payload_sha256)=NEW.payload_sha256)
   THEN RETURN NEW; END IF;
 END IF;
 RAISE EXCEPTION 'workset key membership and completed payload are immutable';
END;
$$;
DO $$ BEGIN
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid='ingest.source_report_provider_workset_key'::regclass
   AND tgname='guard_source_report_workset_key_completion') THEN
 CREATE TRIGGER guard_source_report_workset_key_completion BEFORE INSERT OR UPDATE OR DELETE
 ON ingest.source_report_provider_workset_key FOR EACH ROW EXECUTE FUNCTION ingest.guard_source_report_workset_key_completion();
 END IF;
END; $$;
-- Source publication releases the acquisition slot, not discovery debt.
ALTER TABLE ingest.source_report_provider_workset ADD COLUMN IF NOT EXISTS source_only_step_ref text;
CREATE OR REPLACE FUNCTION ingest.guard_source_only_workset_step() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='INSERT' THEN
   IF NEW.source_only_step_ref IS NULL THEN RETURN NEW; END IF;
   RAISE EXCEPTION 'new workset cannot claim source publication';
 END IF;
 IF NEW.source_only_step_ref IS NOT DISTINCT FROM OLD.source_only_step_ref THEN
   IF (to_jsonb(OLD)-ARRAY['total_keys','completed_keys'])=(to_jsonb(NEW)-ARRAY['total_keys','completed_keys'])
     AND NEW.total_keys>=OLD.total_keys AND NEW.completed_keys>=OLD.completed_keys
     AND NEW.completed_keys<=NEW.total_keys THEN RETURN NEW; END IF;
   RAISE EXCEPTION 'invalid workset identity or count mutation';
 END IF;
 IF OLD.source_only_step_ref IS NULL AND NEW.source_only_step_ref IS NOT NULL
   AND (to_jsonb(OLD)-'source_only_step_ref')=(to_jsonb(NEW)-'source_only_step_ref')
   AND EXISTS(SELECT 1 FROM ingest.source_report_source_representation r
     JOIN ingest.source_report_campaign_step s USING(consumer_ref,campaign_ref,operation_ref)
     JOIN ingest.source_report_acquisition a USING(consumer_ref,campaign_ref,operation_ref)
     JOIN ingest.source_report_candidate_delta d ON d.consumer_ref=r.consumer_ref AND d.delta_ref=r.delta_ref
     WHERE r.consumer_ref=NEW.consumer_ref AND r.campaign_ref=NEW.campaign_ref AND r.operation_ref=NEW.operation_ref
       AND r.delta_ref=s.delta_ref AND d.sealed AND r.coverage->'binding'=NEW.binding
       AND r.coverage->>'seed_sha256'=NEW.seed_sha256 AND a.published_step_ref=s.step_ref
       AND s.step_ref=NEW.source_only_step_ref)
 THEN RETURN NEW; END IF;
 RAISE EXCEPTION 'invalid source-only workset publication transition';
END;
$$;
DO $$ BEGIN
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid='ingest.source_report_provider_workset'::regclass
  AND tgname='guard_source_only_workset_step') THEN
 CREATE TRIGGER guard_source_only_workset_step BEFORE INSERT OR UPDATE ON ingest.source_report_provider_workset
 FOR EACH ROW EXECUTE FUNCTION ingest.guard_source_only_workset_step();
 END IF;
END; $$;
CREATE OR REPLACE VIEW ingest.source_report_discovery_scope AS
 SELECT a.consumer_ref,a.campaign_ref,a.operation_ref,false AS source_published
 FROM ingest.source_report_acquisition a JOIN ingest.source_report_campaign_head h USING(consumer_ref,campaign_ref)
 WHERE a.outcome->'result' ? 'Ok' AND a.published_step_ref IS NULL
   AND h.sequence=a.expected_sequence AND h.head_ref=a.expected_head_ref
 UNION ALL
 SELECT a.consumer_ref,a.campaign_ref,a.operation_ref,true AS source_published
 FROM ingest.source_report_acquisition a
 JOIN ingest.source_report_provider_workset w USING(consumer_ref,campaign_ref,operation_ref)
 JOIN ingest.source_report_source_representation r USING(consumer_ref,campaign_ref,operation_ref)
 JOIN ingest.source_report_campaign_step s USING(consumer_ref,campaign_ref,operation_ref)
 JOIN ingest.source_report_candidate_delta d ON d.consumer_ref=r.consumer_ref AND d.delta_ref=r.delta_ref
 WHERE a.outcome->'result' ? 'Ok' AND a.published_step_ref=s.step_ref AND w.source_only_step_ref=s.step_ref
   AND s.delta_ref=r.delta_ref AND d.sealed AND r.coverage->'binding'=w.binding
   AND r.coverage->>'seed_sha256'=w.seed_sha256
   AND d.source_revision_ref=w.binding->>'source_revision_ref' AND d.parser_run_ref=w.binding->>'parser_run_ref';
-- Immutable incremental observations of a terminal search and the
-- currently completed part of its entity image. Original graph/bytes reused.
CREATE TABLE IF NOT EXISTS ingest.source_report_discovery_enrichment(
 consumer_ref text NOT NULL,campaign_ref text NOT NULL,operation_ref text NOT NULL,
 search_key text NOT NULL,search_payload_sha256 text NOT NULL,entity_readset jsonb NOT NULL,
 delta_ref text NOT NULL,
 PRIMARY KEY(consumer_ref,campaign_ref,operation_ref,search_key),
 FOREIGN KEY(consumer_ref,campaign_ref,operation_ref)
 REFERENCES ingest.source_report_provider_workset(consumer_ref,campaign_ref,operation_ref),
 FOREIGN KEY(consumer_ref,search_payload_sha256)
 REFERENCES ingest.source_report_campaign_import_bytes(consumer_ref,payload_sha256),
 FOREIGN KEY(consumer_ref,delta_ref) REFERENCES ingest.source_report_candidate_delta(consumer_ref,delta_ref));
-- Existing one-row-per-search receipts were terminal and remain immutable.
ALTER TABLE ingest.source_report_discovery_enrichment ADD COLUMN IF NOT EXISTS contribution_ref text NOT NULL DEFAULT '';
ALTER TABLE ingest.source_report_discovery_enrichment ADD COLUMN IF NOT EXISTS terminal_complete boolean NOT NULL DEFAULT true;
ALTER TABLE ingest.source_report_discovery_enrichment ADD COLUMN IF NOT EXISTS missing_entity_keys jsonb NOT NULL DEFAULT '[]'::jsonb;
ALTER TABLE ingest.source_report_discovery_enrichment ADD COLUMN IF NOT EXISTS search_pending boolean NOT NULL DEFAULT false;
ALTER TABLE ingest.source_report_discovery_enrichment ADD COLUMN IF NOT EXISTS search_page_count integer NOT NULL DEFAULT 0;
DO $$ BEGIN
 IF EXISTS(SELECT 1 FROM pg_constraint WHERE conrelid='ingest.source_report_discovery_enrichment'::regclass
    AND contype='p' AND cardinality(conkey)=4) THEN
 ALTER TABLE ingest.source_report_discovery_enrichment DROP CONSTRAINT source_report_discovery_enrichment_pkey;
 ALTER TABLE ingest.source_report_discovery_enrichment ADD PRIMARY KEY(consumer_ref,campaign_ref,operation_ref,search_key,contribution_ref);
 END IF;
END; $$;
CREATE INDEX IF NOT EXISTS source_report_discovery_enrichment_delta_idx
 ON ingest.source_report_discovery_enrichment(consumer_ref,delta_ref,campaign_ref,operation_ref);
DO $$ BEGIN
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid='ingest.source_report_discovery_enrichment'::regclass
   AND tgname='guard_source_discovery_enrichment') THEN
 CREATE TRIGGER guard_source_discovery_enrichment BEFORE UPDATE OR DELETE ON ingest.source_report_discovery_enrichment
 FOR EACH ROW EXECUTE FUNCTION ingest.guard_source_report_provider_history();
 END IF;
END; $$;
-- Existing completed key, not another provider store.
CREATE OR REPLACE VIEW ingest.source_report_sealed_entity_provider AS
 SELECT p.consumer_ref,p.campaign_ref,p.operation_ref,p.record_key,p.payload_sha256
 FROM ingest.source_report_campaign_step_provider p
 JOIN ingest.source_report_campaign_step s USING(consumer_ref,campaign_ref,operation_ref)
 JOIN ingest.source_report_acquisition a USING(consumer_ref,campaign_ref,operation_ref)
 WHERE p.kind='entity' AND a.published_step_ref=s.step_ref
 UNION
 SELECT k.consumer_ref,k.campaign_ref,k.operation_ref,k.record_key,k.payload_sha256
 FROM ingest.source_report_provider_workset_key k
 JOIN ingest.source_report_source_representation r USING(consumer_ref,campaign_ref,operation_ref)
 JOIN ingest.source_report_provider_workset w USING(consumer_ref,campaign_ref,operation_ref)
 JOIN ingest.source_report_candidate_delta d USING(consumer_ref,delta_ref)
 WHERE k.kind='entity' AND k.payload_sha256 IS NOT NULL AND d.sealed
   AND r.coverage->'binding'=w.binding AND r.coverage->>'seed_sha256'=w.seed_sha256
   AND d.source_revision_ref=w.binding->>'source_revision_ref' AND d.parser_run_ref=w.binding->>'parser_run_ref';
"#;
fn pg(e:postgres::Error)->String{format!("{e:?}")}
fn hash(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
/// Original candidate QID keys and explicit exact formal revision keys.
pub(crate) fn entity_key(key:&str)->Result<(String,Option<u64>),String>{
    let value:Value=serde_json::from_str(key).map_err(|e|e.to_string())?;
    let (q,rev)=if let Some(q)=value.as_str(){(q,None)}
        else{let a=value.as_array().filter(|a|a.len()==2).ok_or("invalid exact entity key")?;
            (a[0].as_str().ok_or("missing entity QID")?,Some(a[1].as_u64().filter(|n|*n>0).ok_or("invalid entity revision")?))};
    if !q.strip_prefix('Q').is_some_and(|s|!s.is_empty()&&s.bytes().all(|b|b.is_ascii_digit())){
        return Err("invalid entity coordinate".into());}
    if let Some(r)=rev{
        if serde_json::to_string(&(q,r)).map_err(|e|e.to_string())?!=key{return Err("noncanonical exact entity key".into());}
    }
    Ok((q.to_owned(),rev))
}
fn check_provider_pair(kind:&str,key:&str,pair:&[Value],bytes:&[u8])->Result<(),String>{
    if kind=="entity"{
        let (q,rev)=entity_key(key)?;
        if pair[0]!=q{return Err("foreign provider record QID".into());}
        if let Some(rev)=rev{
            let pin=crate::indexed_jmd_checkpoint::decode_entity_pin(bytes,&q,&hash(bytes))?;
            if pin["revision"].as_u64()!=Some(rev){return Err("foreign exact provider revision".into());}
        }
    }else if pair[0]!=serde_json::from_str::<Value>(key).map_err(|e|e.to_string())?{
        return Err("foreign provider record key".into());}
    Ok(())
}
fn scope(c:&str,g:&str,kind:&str,key:&str)->Result<(),String>{
    if [c,g,key].iter().any(|s|s.trim().is_empty())||!matches!(kind,"search"|"entity"){return Err("invalid provider record scope".into());}
    let v:Value=serde_json::from_str(key).map_err(|e|e.to_string())?;
    if kind=="search"{
        if v["literal"].as_str().map_or(true,|s|s.is_empty())||v["language"].as_str().map_or(true,|s|s.is_empty()){
            return Err("invalid search coordinate".into());}
    }else{entity_key(key)?;}
    Ok(())
}
fn read_on_tx(tx:&mut Transaction<'_>,c:&str,g:&str,kind:&str,key:&str)->Result<Option<(i64,String,Vec<u8>)>,String>{
    if let Some(r)=tx.query_opt("SELECT r.revision,b.payload_sha256,b.bytes FROM ingest.source_report_provider_record r
      JOIN ingest.source_report_campaign_import_payload b USING(consumer_ref,payload_sha256)
      WHERE r.consumer_ref=$1 AND r.campaign_ref=$2 AND r.kind=$3 AND r.record_key=$4",
      &[&c,&g,&kind,&key]).map_err(pg)?{
        let bytes:Vec<u8>=r.try_get(2).map_err(pg)?;let sha:String=r.get(1);
        if hash(&bytes)!=sha{return Err("live provider payload digest mismatch".into());}
        return Ok(Some((r.get(0),sha,bytes)));
    }
    let r=tx.query_opt("SELECT b.payload_sha256,b.bytes FROM ingest.source_report_campaign_adoption a
      JOIN ingest.source_report_campaign_import_record r USING(consumer_ref,campaign_ref,manifest_ref)
      JOIN ingest.source_report_campaign_import_payload b USING(consumer_ref,payload_sha256)
      WHERE a.consumer_ref=$1 AND a.campaign_ref=$2 AND r.kind=$3 AND r.record_key=$4",&[&c,&g,&kind,&key]).map_err(pg)?;
    if let Some(r)=r{
        let bytes:Vec<u8>=r.try_get(1).map_err(pg)?;let sha:String=r.get(0);
        if hash(&bytes)!=sha{return Err("adopted provider payload digest mismatch".into());}
        Ok(Some((0,sha,bytes)))
    }else{Ok(None)}
}
/// Exact current key, falling back to the adopted original manifest only.
pub fn read_native_candidate_provider_record(config:&DatabaseConfig,c:&str,g:&str,kind:&str,key:&str)->Result<Option<Vec<u8>>,String>{
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    read_provider_on_client(&mut db,c,g,kind,key)
}
fn read_provider_on_client(db:&mut Client,c:&str,g:&str,kind:&str,key:&str)->Result<Option<Vec<u8>>,String>{
    scope(c,g,kind,key)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let result=read_on_tx(&mut tx,c,g,kind,key)?.map(|(_,_,b)|b);
    tx.rollback().map_err(pg)?;Ok(result)
}
/// Exact source-local batch. Metadata bounds the byte read before fetching
/// immutable payloads. Two statements in one read-only snapshot, independent
/// of accumulated provider history. Missing keys remain missing.
pub fn read_native_candidate_provider_records(config:&DatabaseConfig,c:&str,g:&str,kind:&str,keys:&[String])
    ->Result<std::collections::BTreeMap<String,Vec<u8>>,String>{
    use std::collections::{BTreeMap,BTreeSet};
    if keys.len()>10000{return Err("provider workset key cap exceeded".into());}
    let distinct:BTreeSet<_>=keys.iter().cloned().collect();
    for k in &distinct{scope(c,g,kind,k)?;}
    if distinct.is_empty(){return Ok(BTreeMap::new());}
    let keys=distinct.into_iter().collect::<Vec<_>>();
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let rows=tx.query("SELECT k.record_key,b.payload_sha256,b.byte_count FROM unnest($4::text[]) AS k(record_key)
       JOIN ingest.source_report_campaign_adoption a ON a.consumer_ref=$1 AND a.campaign_ref=$2
       LEFT JOIN ingest.source_report_provider_record r ON r.consumer_ref=$1 AND r.campaign_ref=$2
         AND r.kind=$3 AND r.record_key=k.record_key
       LEFT JOIN ingest.source_report_campaign_import_record i ON i.consumer_ref=$1 AND i.campaign_ref=$2
         AND i.manifest_ref=a.manifest_ref AND i.kind=$3 AND i.record_key=k.record_key
       JOIN ingest.source_report_campaign_import_payload b ON b.consumer_ref=$1
         AND b.payload_sha256=COALESCE(r.payload_sha256,i.payload_sha256)",
      &[&c,&g,&kind,&keys]).map_err(pg)?;
    let mut total=0usize;let mut pointers=BTreeMap::new();let mut hashes=BTreeSet::new();
    for r in rows{
        let k:String=r.get(0);let h:String=r.get(1);
        let size=usize::try_from(r.get::<_,i64>(2)).map_err(|_|"invalid provider size")?;
        total=total.checked_add(size).ok_or("provider size overflow")?;
        if total>256*1024*1024{return Err("provider source-local byte cap exceeded; hold".into());}
        if pointers.insert(k,h.clone()).is_some(){return Err("duplicate provider pointer".into());}
        hashes.insert(h);
    }
    let hashes=hashes.into_iter().collect::<Vec<_>>();
    let mut payloads=BTreeMap::new();
    for r in tx.query("SELECT payload_sha256,bytes FROM ingest.source_report_campaign_import_payload
       WHERE consumer_ref=$1 AND payload_sha256=ANY($2::text[])",&[&c,&hashes]).map_err(pg)?{
        let h:String=r.get(0);let b:Vec<u8>=r.try_get(1).map_err(pg)?;
        if hash(&b)!=h{return Err("provider payload digest mismatch".into());}
        payloads.insert(h,b);
    }
    let result=pointers.into_iter().map(|(k,h)|Ok((k,payloads.get(&h).ok_or("missing immutable provider payload")?.clone())))
      .collect::<Result<BTreeMap<_,_>,String>>()?;
    tx.rollback().map_err(pg)?;Ok(result)
}

/// Caller is the original typed provider adapter: it must reopen original
/// search/continuation or RDF bytes and preserve prior history before commit.
/// This owner checks key, immutable payload identity, active source and CAS;
/// does not establish truth or validate provider protocol itself.
pub fn record_native_candidate_provider_record(config:&DatabaseConfig,c:&str,g:&str,operation:&str,
    kind:&str,key:&str,prior_sha:Option<&str>,bytes:&[u8])->Result<Value,String>{
    let mut db=workset_tx(config)?;
    record_provider_on_client(&mut db,c,g,operation,kind,key,prior_sha,bytes)
}
fn record_provider_on_client(db:&mut Client,c:&str,g:&str,operation:&str,
    kind:&str,key:&str,prior_sha:Option<&str>,bytes:&[u8])->Result<Value,String>{
    scope(c,g,kind,key)?;
    if operation.is_empty()||bytes.len()>crate::source_report_campaign_import::IMPORT_MAX_BYTES{return Err("invalid provider payload bound".into());}
    let payload:Value=serde_json::from_slice(bytes).map_err(|e|e.to_string())?;
    let pair=payload.as_array().filter(|a|a.len()==2).ok_or("invalid provider key/value pair")?;
    check_provider_pair(kind,key,pair,bytes)?;
    let result=pair[1].as_object().filter(|m|m.len()==1).ok_or("invalid provider outcome")?;
    if !(result.get("Ok").is_some_and(Value::is_object)||result.get("Err").and_then(Value::as_str).is_some_and(|s|!s.is_empty())){
        return Err("invalid provider result".into());}
    let sha=hash(bytes);
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    lock_workset_source(&mut tx,c,g,operation)?;
    if kind=="entity"&&entity_key(key)?.1.is_some(){
        let allowed:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM ingest.source_report_provider_workset_key k
          JOIN ingest.source_report_discovery_scope s USING(consumer_ref,campaign_ref,operation_ref)
          WHERE k.consumer_ref=$1 AND k.campaign_ref=$2 AND k.operation_ref=$3 AND k.kind='entity'
            AND k.record_key=$4 AND s.source_published)",&[&c,&g,&operation,&key]).map_err(pg)?.get(0);
        if !allowed{return Err("exact entity key is not registered in published scope".into());}
    }
    let old=read_on_tx(&mut tx,c,g,kind,key)?;
    if old.as_ref().is_some_and(|(_,h,b)|h==&sha&&b==bytes){
        tx.rollback().map_err(pg)?;
        return Ok(json!({"payload_sha256":sha,"exact_replay":true,"candidate_only":true}));
    }
    if old.as_ref().map(|(_,h,_)|h.as_str())!=prior_sha{return Err("provider record predecessor changed".into());}
    if tx.query_opt("SELECT 1 FROM ingest.source_report_provider_workset WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3",
        &[&c,&g,&operation]).map_err(pg)?.is_some(){
        let row=tx.query_opt("SELECT payload_sha256 FROM ingest.source_report_provider_workset_key
            WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 AND kind=$4 AND record_key=$5",
            &[&c,&g,&operation,&kind,&key]).map_err(pg)?.ok_or("provider key outside registered retrieval workset")?;
        if row.get::<_,Option<String>>(0).is_some(){return Err("completed retrieval key cannot be extended".into());}
    }
    // Entities and final provider failures retain their original outcome;
    // only a checked search continuation may extend a prior search record.
    if let Some((_,_,old_bytes))=&old{
        let p:Value=serde_json::from_slice(old_bytes).map_err(|e|e.to_string())?;
        if kind!="search"||p[1].get("Err").is_some(){return Err("immutable original provider outcome".into());}
        let old_ok=&p[1]["Ok"];let new_ok=&payload[1]["Ok"];
        if old_ok["receipt"]!=new_ok["receipt"]||old_ok["raw"]!=new_ok["raw"]||!old_ok["continuation_error"].is_null(){
            return Err("changed original search prefix".into());}
        let old_pages=old_ok["continuation_pages"].as_array().cloned().unwrap_or_default();
        let new_pages=new_ok["continuation_pages"].as_array().ok_or("missing new continuation pages")?;
        if !new_pages.starts_with(&old_pages)
            ||!((new_pages.len()==old_pages.len()+1&&new_ok["continuation_error"].is_null())
                ||(new_pages.len()==old_pages.len()&&new_ok["continuation_error"].is_string())){
            return Err("search continuation must extend exact original prefix once".into());}
    }
    let rev=old.as_ref().map_or(0,|(n,_,_)|*n).checked_add(1).ok_or("provider revision overflow")?;
    if crate::source_report_campaign_import::put_bytes(&mut tx,c,bytes)?!=sha{return Err("provider payload collision".into());}
    tx.execute("INSERT INTO ingest.source_report_provider_record_history
      (consumer_ref,campaign_ref,kind,record_key,revision,prior_sha256,payload_sha256,operation_ref)
      VALUES($1,$2,$3,$4,$5,$6,$7,$8)",&[&c,&g,&kind,&key,&rev,&prior_sha,&sha,&operation]).map_err(pg)?;
    tx.execute("INSERT INTO ingest.source_report_provider_record(consumer_ref,campaign_ref,kind,record_key,revision,payload_sha256)
      VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT(consumer_ref,campaign_ref,kind,record_key)
      DO UPDATE SET revision=EXCLUDED.revision,payload_sha256=EXCLUDED.payload_sha256",
      &[&c,&g,&kind,&key,&rev,&sha]).map_err(pg)?;
    tx.commit().map_err(pg)?;
    Ok(json!({"payload_sha256":sha,"revision":rev,"exact_replay":false,"candidate_only":true,"proof_payment_created":false}))
}



/// Exact active acquisition fence shared with the provider record writer.
/// A successful source publication and any stale predecessor both hold work.
fn lock_workset_source(tx:&mut Transaction<'_>,c:&str,g:&str,op:&str)->Result<(),String>{
    tx.query_opt("SELECT 1 FROM ingest.source_report_campaign_head WHERE consumer_ref=$1 AND campaign_ref=$2 FOR UPDATE",
       &[&c,&g]).map_err(pg)?.ok_or("missing campaign head")?;
    tx.query_opt("SELECT 1 FROM ingest.source_report_discovery_scope WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3",
       &[&c,&g,&op]).map_err(pg)?.ok_or("no compatible source discovery scope")?;
    Ok(())
}
fn workset_binding(binding:&Value)->Result<(),String>{
    for k in ["source_revision_ref","parser_run_ref","render_sha256","language"]{
        if binding[k].as_str().map_or(true,|s|s.trim().is_empty()){
            return Err(format!("missing retrieval workset {k}"));
        }
    }
    Ok(())
}
fn workset_tx(config:&DatabaseConfig)->Result<Client,String>{
    Client::connect(config.database_url(),NoTls).map_err(pg)
}
/// The original typed adapter derives initial search keys and page subject
/// once from its checked source report. The final publication independently
/// reopens the original producer and checks exact completed readset parity.
pub fn initialize_native_provider_workset(config:&DatabaseConfig,c:&str,g:&str,op:&str,
    binding:&Value,searches:&[String],subjects:&[String])->Result<(),String>{
    workset_binding(binding)?;
    if searches.len()>10000||subjects.len()>10000{return Err("source workset cap".into());}
    let mut keys=std::collections::BTreeSet::new();
    for (kind,items) in [("search",searches),("entity",subjects)]{
        for key in items{scope(c,g,kind,key)?;
            if kind=="entity"&&entity_key(key)?.1.is_some(){return Err("formal exact key outside original seed".into());}
            keys.insert((kind,key.as_str()));}
    }
    let seed=hash(&serde_json::to_vec(&(binding,&keys)).map_err(|e|e.to_string())?);
    let rows=keys.iter().map(|(kind,key)|json!({"kind":kind,"record_key":key})).collect::<Vec<_>>();
    let mut db=workset_tx(config)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    lock_workset_source(&mut tx,c,g,op)?;
    if let Some(r)=tx.query_opt("SELECT binding,seed_sha256 FROM ingest.source_report_provider_workset
        WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3",&[&c,&g,&op]).map_err(pg)?{
        if r.get::<_,Value>(0)!=*binding||r.get::<_,String>(1)!=seed{return Err("changed retrieval workset seed".into());}
        tx.rollback().map_err(pg)?;return Ok(());
    }
    let total=i64::try_from(rows.len()).map_err(|_|"workset size")?;
    let search_count=i64::try_from(keys.iter().filter(|(kind,_)|*kind=="search").count()).map_err(|_|"search count")?;
    tx.execute("INSERT INTO ingest.source_report_provider_workset(consumer_ref,campaign_ref,operation_ref,binding,seed_sha256,total_keys,search_keys)
        VALUES($1,$2,$3,$4,$5,$6,$7)",&[&c,&g,&op,binding,&seed,&total,&search_count]).map_err(pg)?;
    let count=tx.execute("INSERT INTO ingest.source_report_provider_workset_key(consumer_ref,campaign_ref,operation_ref,kind,record_key)
        SELECT $1,$2,$3,x.kind,x.record_key FROM jsonb_to_recordset($4::jsonb) AS x(kind text,record_key text)",
        &[&c,&g,&op,&json!(rows)]).map_err(pg)?;
    if count!=total as u64{return Err("workset seed count mismatch".into());}
    tx.commit().map_err(pg)
}
/// One pending key, not a restored source ledger. Search keys precede entity
/// keys because a checked terminal search can expand the entity workset.
pub fn inspect_native_provider_workset(config:&DatabaseConfig,c:&str,g:&str,op:&str,
    binding:&Value)->Result<Option<Value>,String>{
    let mut db=workset_tx(config)?;
    inspect_workset_on_client(&mut db,c,g,op,binding)
}
fn inspect_workset_on_client(db:&mut Client,c:&str,g:&str,op:&str,binding:&Value)->Result<Option<Value>,String>{
    workset_binding(binding)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let Some(r)=tx.query_opt("SELECT w.binding,w.total_keys,w.completed_keys,
        extract(epoch from clock_timestamp()-w.created_at)::double precision
      FROM ingest.source_report_provider_workset w
      JOIN ingest.source_report_acquisition a USING(consumer_ref,campaign_ref,operation_ref)
      JOIN ingest.source_report_campaign_head h USING(consumer_ref,campaign_ref)
      WHERE w.consumer_ref=$1 AND w.campaign_ref=$2 AND w.operation_ref=$3
        AND EXISTS(SELECT 1 FROM ingest.source_report_discovery_scope ds
              WHERE ds.consumer_ref=a.consumer_ref AND ds.campaign_ref=a.campaign_ref AND ds.operation_ref=a.operation_ref)",
        &[&c,&g,&op]).map_err(pg)? else{tx.rollback().map_err(pg)?;return Ok(None);};
    if r.get::<_,Value>(0)!=*binding{return Err("foreign retrieval workset binding".into());}
    let total:i64=r.get(1);let done:i64=r.get(2);let seconds:f64=r.get(3);
    let next=tx.query_opt("SELECT kind,record_key FROM ingest.source_report_provider_workset_key
      WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 AND payload_sha256 IS NULL
      ORDER BY kind DESC,record_key COLLATE \"C\" LIMIT 1",&[&c,&g,&op]).map_err(pg)?;
    if (done==total)!=next.is_none(){return Err("retrieval workset count mismatch".into());}
    let rate=if seconds>0.0&&done>0{Some(done as f64/seconds)}else{None};
    let result=json!({"next":next.map(|r|json!({"kind":r.get::<_,String>(0),"key":r.get::<_,String>(1)})),
        "completed_keys":done,"total_discovered_keys":total,"remaining_known_keys":total-done,
        "keys_per_second":rate,"eta_known_keys_seconds":rate.map(|v|(total-done) as f64/v),
        "total_may_grow":done!=total,"source_retrieval_exhausted":done==total,"candidate_only":true});
    tx.rollback().map_err(pg)?;Ok(Some(result))
}
/// Advance only after the original typed adapter has validated a terminal
/// provider record. A crash after provider CAS but before this transition
/// simply reopens the committed record, without another provider request.
pub fn complete_native_provider_workset_key(config:&DatabaseConfig,c:&str,g:&str,op:&str,
    binding:&Value,kind:&str,key:&str,sha:&str,entities:&[String])->Result<(),String>{
    let mut db=workset_tx(config)?;
    complete_workset_on_client(&mut db,c,g,op,binding,kind,key,sha,entities)
}
fn complete_workset_on_client(db:&mut Client,c:&str,g:&str,op:&str,binding:&Value,
    kind:&str,key:&str,sha:&str,entities:&[String])->Result<(),String>{
    workset_binding(binding)?;scope(c,g,kind,key)?;
    if (kind!="search"&&!entities.is_empty())||entities.len()>10000{return Err("invalid retrieval expansion".into());}
    let mut distinct=std::collections::BTreeSet::new();
    for e in entities{scope(c,g,"entity",e)?;
        if entity_key(e)?.1.is_some(){return Err("formal exact key outside search expansion".into());}
        distinct.insert(e);}
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    lock_workset_source(&mut tx,c,g,op)?;
    let header=tx.query_one("SELECT binding,total_keys,completed_keys,search_keys FROM ingest.source_report_provider_workset
        WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 FOR UPDATE",&[&c,&g,&op]).map_err(pg)?;
    if header.get::<_,Value>(0)!=*binding{return Err("foreign retrieval workset binding".into());}
    let current=read_on_tx(&mut tx,c,g,kind,key)?.ok_or("missing durable provider result")?;
    if current.1!=sha{return Err("provider result changed before workset advance".into());}
    if kind=="entity"&&entity_key(key)?.1.is_some(){
        let wire:Value=serde_json::from_slice(&current.2).map_err(|e|e.to_string())?;
        check_provider_pair(kind,key,wire.as_array().filter(|a|a.len()==2).ok_or("invalid exact entity result")?,&current.2)?;
    }
    let old:Option<String>=tx.query_one("SELECT payload_sha256 FROM ingest.source_report_provider_workset_key
        WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 AND kind=$4 AND record_key=$5",
        &[&c,&g,&op,&kind,&key]).map_err(pg)?.get(0);
    if let Some(old)=old{
        if old!=sha{return Err("completed retrieval key changed".into());}
        tx.rollback().map_err(pg)?;return Ok(());
    }
    let keys=distinct.into_iter().cloned().collect::<Vec<_>>();
    let added=tx.execute("INSERT INTO ingest.source_report_provider_workset_key(consumer_ref,campaign_ref,operation_ref,kind,record_key)
        SELECT $1,$2,$3,'entity',x FROM unnest($4::text[]) AS t(x) ON CONFLICT DO NOTHING",
        &[&c,&g,&op,&keys]).map_err(pg)?;
    let total=header.get::<_,i64>(1).checked_add(i64::try_from(added).map_err(|_|"workset count")?).ok_or("workset count overflow")?;
    if total>20000||total-header.get::<_,i64>(3)>10000{return Err("expanded source workset cap".into());}
    if tx.execute("UPDATE ingest.source_report_provider_workset_key SET payload_sha256=$6
        WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 AND kind=$4 AND record_key=$5 AND payload_sha256 IS NULL",
        &[&c,&g,&op,&kind,&key,&sha]).map_err(pg)?!=1{return Err("lost retrieval workset advance".into());}
    if tx.execute("UPDATE ingest.source_report_provider_workset SET total_keys=$4,completed_keys=completed_keys+1
        WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3",&[&c,&g,&op,&total]).map_err(pg)?!=1{
        return Err("lost retrieval workset header".into());}
    if kind=="entity"{
        // A successful exact entity product is a real source-arrival atom.
        // Registered formal demand lookup, not graph adjacency, owns wake nomination.
        crate::source_report_registered_work::nominate_completed_entity_work_on_tx(&mut tx,c,g,op,key,sha,&current.2)?;
    }
    tx.commit().map_err(pg)
}
/// Pin the exact provider records used for this source. New publication must
/// still see the same current values. Historical replay checks the immutable
/// original readset rather than present-day provider pointers.
pub(crate) fn seal_step_provider_refs_on_tx(tx:&mut Transaction<'_>,c:&str,request:&Value,step:&Value)->Result<(),String>{
    let Some(refs)=request.get("provider_record_refs") else{
        if step["head_advanced"]==true&&crate::source_report_route_index::adopted(tx,c,
            request["campaign_ref"].as_str().ok_or("missing campaign")?)?{
            return Err("adopted source publication requires exact provider readset".into());
        }
        return Ok(());
    };
    let g=request["campaign_ref"].as_str().ok_or("missing campaign")?;
    let op=request["operation_ref"].as_str().ok_or("missing operation")?;
    let rows=refs.as_array().ok_or("invalid provider readset")?;
    if rows.len()>20000{return Err("provider readset exceeds bound".into());}
    let mut ordered=std::collections::BTreeMap::new();
    for r in rows{
        let kind=r["kind"].as_str().ok_or("missing provider kind")?;
        let key=r["record_key"].as_str().ok_or("missing provider key")?;
        let sha=r["payload_sha256"].as_str().ok_or("missing provider digest")?;
        scope(c,g,kind,key)?;
        if ordered.insert((kind.to_owned(),key.to_owned()),sha.to_owned()).is_some(){return Err("duplicate provider readset key".into());}
    }
    if step["head_advanced"]==true{
        // A new guarded workset is a derived scheduling index, not the
        // source report authority. Require exact independent final parity.
        if let Some(w)=tx.query_opt("SELECT total_keys,completed_keys,binding
            FROM ingest.source_report_provider_workset WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3",
            &[&c,&g,&op]).map_err(pg)?{
            let binding:Value=w.get(2);
            if w.get::<_,i64>(0)!=w.get::<_,i64>(1)||w.get::<_,i64>(0)!=ordered.len() as i64
                ||binding["source_revision_ref"]!=request["source_revision_ref"]
                ||binding["parser_run_ref"]!=request["parser_run_ref"]
                ||request.get("provider_workset_binding").is_some_and(|v|v!=&binding){
                return Err("retrieval workset not exhausted or foreign".into());
            }
            let checked=tx.query("SELECT kind,record_key,payload_sha256 FROM ingest.source_report_provider_workset_key
                WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 LIMIT 20001",&[&c,&g,&op]).map_err(pg)?
                .into_iter().map(|r|((r.get::<_,String>(0),r.get::<_,String>(1)),r.get::<_,Option<String>>(2)))
                .collect::<std::collections::BTreeMap<_,_>>();
            if checked.len()!=ordered.len()||ordered.iter().any(|(k,v)|checked.get(k).and_then(|x|x.as_ref())!=Some(v)){
                return Err("retrieval workset differs from original final readset".into());}
        }else if request.get("provider_workset_binding").is_some(){
            return Err("requested retrieval workset missing at source publication".into());
        }
        // Only compare current immutable byte identities, not every raw
        // search/RDF body again. Missing or changed key rolls back source CAS.
        let matched:i64=tx.query_one("SELECT count(*) FROM jsonb_to_recordset($3::jsonb)
          AS x(kind text,record_key text,payload_sha256 text)
          JOIN ingest.source_report_campaign_adoption a ON a.consumer_ref=$1 AND a.campaign_ref=$2
          LEFT JOIN ingest.source_report_provider_record r ON r.consumer_ref=$1 AND r.campaign_ref=$2
            AND r.kind=x.kind AND r.record_key=x.record_key
          LEFT JOIN ingest.source_report_campaign_import_record i ON i.consumer_ref=$1 AND i.campaign_ref=$2
            AND i.manifest_ref=a.manifest_ref AND i.kind=x.kind AND i.record_key=x.record_key
          WHERE x.payload_sha256=COALESCE(r.payload_sha256,i.payload_sha256)",&[&c,&g,refs]).map_err(pg)?.get(0);
        if matched!=ordered.len() as i64{return Err("provider readset changed before source publication".into());}
        let inserted=tx.execute("INSERT INTO ingest.source_report_campaign_step_provider
          (consumer_ref,campaign_ref,operation_ref,kind,record_key,payload_sha256)
          SELECT $1,$2,$3,x.* FROM jsonb_to_recordset($4::jsonb) AS x(kind text,record_key text,payload_sha256 text)",
          &[&c,&g,&op,refs]).map_err(pg)?;
        if inserted!=ordered.len() as u64{return Err("provider readset count mismatch".into());}
    }
    let actual=tx.query("SELECT kind,record_key,payload_sha256 FROM ingest.source_report_campaign_step_provider
      WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3",&[&c,&g,&op]).map_err(pg)?
      .into_iter().map(|r|((r.get::<_,String>(0),r.get::<_,String>(1)),r.get::<_,String>(2))).collect::<std::collections::BTreeMap<_,_>>();
    if actual!=ordered{return Err("changed original provider readset".into());}Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn exact_provider_keys(){
        assert!(scope("c","g","entity","\"Q12\"").is_ok());
        assert!(scope("c","g","entity","\"P12\"").is_err());
        assert!(scope("c","g","search",r#"{"literal":"Rice","language":"en"}"#).is_ok());
        assert!(scope("c","g","search",r#"{"literal":"Rice","language":""}"#).is_err());
        assert!(scope("c","g","other","\"Q12\"").is_err());
    }
}


/// Metadata inventory, then optional bounded payload classification. This
/// never advances a key or changes its coverage, and does not infer identity
/// from search rank. Completed keys use the exact sealed workset payload.
pub fn audit_native_provider_workset(config:&DatabaseConfig,c:&str,g:&str,op:&str,
    after_kind:&str,after_key:&str,limit:usize)->Result<Value,String>{
    if [c,g,op].iter().any(|s|s.is_empty())||limit>128
        ||!matches!(after_kind,""|"entity"|"search")||after_kind.is_empty()!=after_key.is_empty(){
        return Err("invalid retrieval audit scope/cursor".into());
    }
    let mut db=workset_tx(config)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let header=tx.query_opt("SELECT w.binding,w.total_keys,w.completed_keys,w.search_keys,a.published_step_ref
      FROM ingest.source_report_provider_workset w JOIN ingest.source_report_acquisition a USING(consumer_ref,campaign_ref,operation_ref)
      WHERE w.consumer_ref=$1 AND w.campaign_ref=$2 AND w.operation_ref=$3",&[&c,&g,&op]).map_err(pg)?
        .ok_or("no exact retained retrieval workset")?;
    let binding:Value=header.get(0);let total:i64=header.get(1);let done:i64=header.get(2);
    let inventory_sql="FROM ingest.source_report_provider_workset_key k
      JOIN ingest.source_report_campaign_adoption a USING(consumer_ref,campaign_ref)
      LEFT JOIN ingest.source_report_provider_record p ON p.consumer_ref=k.consumer_ref AND p.campaign_ref=k.campaign_ref
         AND p.kind=k.kind AND p.record_key=k.record_key
      LEFT JOIN ingest.source_report_campaign_import_record i ON i.consumer_ref=k.consumer_ref AND i.campaign_ref=k.campaign_ref
         AND i.manifest_ref=a.manifest_ref AND i.kind=k.kind AND i.record_key=k.record_key
      WHERE k.consumer_ref=$1 AND k.campaign_ref=$2 AND k.operation_ref=$3";
    let counts=tx.query(&format!("SELECT k.kind,CASE WHEN k.payload_sha256 IS NOT NULL THEN 'completed'
        WHEN p.payload_sha256 IS NOT NULL THEN 'pending_live_record'
        WHEN i.payload_sha256 IS NOT NULL THEN 'pending_archived_record'
        ELSE 'pending_missing_record' END AS state,count(*) {inventory_sql}
        GROUP BY 1,2 ORDER BY 1,2"),&[&c,&g,&op]).map_err(pg)?;
    let mut inventory=Vec::new();let mut observed=0i64;let mut completed=0i64;let mut searches=0i64;
    for row in counts{
        let kind:String=row.get(0);let state:String=row.get(1);let n:i64=row.get(2);
        observed+=n;if state=="completed"{completed+=n;}if kind=="search"{searches+=n;}
        inventory.push(json!({"kind":kind,"state":state,"keys":n}));
    }
    if observed!=total||completed!=done||searches!=header.get::<_,i64>(3){return Err("retrieval audit count mismatch".into());}
    let mut typed=Vec::new();let mut consumed=0usize;let mut more=false;let mut cursor=None;
    if limit>0{
        let rows=tx.query(&format!("SELECT k.kind,k.record_key,k.payload_sha256 IS NOT NULL,
          COALESCE(k.payload_sha256,p.payload_sha256,i.payload_sha256) {inventory_sql}
          AND COALESCE(k.payload_sha256,p.payload_sha256,i.payload_sha256) IS NOT NULL
          AND (k.kind COLLATE \"C\",k.record_key COLLATE \"C\")>($4::text COLLATE \"C\",$5::text COLLATE \"C\")
          ORDER BY k.kind COLLATE \"C\",k.record_key COLLATE \"C\" LIMIT $6"),
            &[&c,&g,&op,&after_kind,&after_key,&((limit+1) as i64)]).map_err(pg)?;
        for row in rows{
            if typed.len()==limit{more=true;break;}
            let kind:String=row.get(0);let key:String=row.get(1);let completed:bool=row.get(2);let sha:String=row.get(3);
            let size:i64=tx.query_one("SELECT byte_count FROM ingest.source_report_campaign_import_payload
                WHERE consumer_ref=$1 AND payload_sha256=$2",&[&c,&sha]).map_err(pg)?.get(0);
            let size=usize::try_from(size).map_err(|_|"invalid payload size")?;
            if size>crate::source_report_campaign_import::IMPORT_MAX_BYTES{return Err("oversized audit payload".into());}
            // One valid maximum-sized record is allowed; a later record
            // is left at the prior cursor rather than partially inspected.
            if !typed.is_empty()&&consumed.saturating_add(size)>crate::source_report_campaign_import::IMPORT_MAX_BYTES{more=true;break;}
            let raw=crate::source_report_campaign_import::read_bytes(&mut tx,c,&sha)?;
            let payload:Value=serde_json::from_slice(&raw).map_err(|e|e.to_string())?;
            check_provider_pair(&kind,&key,payload.as_array().filter(|a|a.len()==2).ok_or("invalid audit provider pair")?,&raw)?;
            let state=classify_retrieval_payload(&kind,&payload[1])?;
            if completed&&state=="search_pending_page"{return Err("completed key retains pending page".into());}
            consumed=consumed.checked_add(raw.len()).ok_or("audit byte count overflow")?;
            cursor=Some(json!({"kind":kind,"key":key}));
            typed.push(json!({"kind":kind,"key":key,"completed":completed,"payload_sha256":sha,"state":state}));
        }
    }
    let published:Option<String>=header.get(4);
    tx.rollback().map_err(pg)?;
    Ok(json!({"schema":"slr.native-provider-workset-audit.v1","consumer_ref":c,"campaign_ref":g,
        "operation_ref":op,"binding":binding,"published_step_ref":published,"total_keys":total,"completed_keys":done,
        "inventory":inventory,"typed_page":typed,"typed_page_bytes":consumed,"next_cursor":if more{cursor}else{None},
        "typed_page_requested":limit>0,"typed_classification_is_payload_shape_only":true,
        "cross_campaign_coverage_paid":false,"candidate_only":true,"writes_database":false,"provider_called":false}))
}
fn classify_retrieval_payload(kind:&str,result:&Value)->Result<&'static str,String>{
    let obj=result.as_object().filter(|x|x.len()==1).ok_or("invalid provider result shape")?;
    if obj.get("Err").and_then(Value::as_str).is_some(){return Ok("recorded_failure");}
    let ok=obj.get("Ok").filter(|x|x.is_object()).ok_or("invalid provider success shape")?;
    match kind{
        "entity"=>Ok("revision_record_retained"),
        "search"=>{
            if ok["continuation_error"].is_string(){return Ok("search_partial_failure");}
            let last=ok["continuation_pages"].as_array().and_then(|v|v.last()).map(|v|&v["receipt"]).unwrap_or(&ok["receipt"]);
            if !last.is_object(){return Err("missing search page receipt".into());}
            if last["provider_continuation"].as_u64().is_some(){Ok("search_pending_page")}
            else{Ok("search_terminal_record")}
        },
        _=>Err("unknown provider kind".into())
    }
}
#[cfg(test)]
mod retrieval_audit_tests{
    use super::*;
    #[test]
    fn exact_entity_coordinate_is_distinct_and_canonical(){
        assert_eq!(entity_key("\"Q7\"").unwrap(),("Q7".into(),None));
        assert_eq!(entity_key("[\"Q7\",9]").unwrap(),("Q7".into(),Some(9)));
        assert!(entity_key("[\"Q7\",0]").is_err());
        assert!(entity_key("[\"Q7\", 9]").is_err());
    }
    #[test]
    fn distinguishes_terminal_partial_and_failure(){
        let mut r=json!({"Ok":{"receipt":{"provider_continuation":10},"continuation_pages":[]}});
        assert_eq!(classify_retrieval_payload("search",&r).unwrap(),"search_pending_page");
        r["Ok"]["continuation_pages"]=json!([{"receipt":{"provider_continuation":null}}]);
        assert_eq!(classify_retrieval_payload("search",&r).unwrap(),"search_terminal_record");
        r["Ok"]["continuation_error"]=json!("failed");
        assert_eq!(classify_retrieval_payload("search",&r).unwrap(),"search_partial_failure");
        assert_eq!(classify_retrieval_payload("entity",&json!({"Err":"missing"})).unwrap(),"recorded_failure");
    }
}


/// Reuse one PostgreSQL connection for a bounded retrieval slice. Every
/// method retains its original transaction, snapshot, lock and CAS semantics;
/// the HTTP caller never holds a transaction across an external request.

// SensibLaw m103/m105/m113: original numeric H9 label cache and active
// observer owner. The existing exact English search workset is an
// acquisition source, not a second H9 request queue or an identity proof.
fn scoped_h9_discovery_rows(tx:&mut Transaction<'_>,c:&str,g:&str,op:&str,binding:&Value,
    after:i64,limit:i64)->Result<Vec<postgres::Row>,String>{
    let installed=tx.query_one("SELECT
      to_regclass('execution.slr_native_consumer_source_interval') IS NOT NULL,
      to_regclass('execution.semantic_pnf_external_request_active_member_v1') IS NOT NULL",
      &[]).map_err(pg)?;
    if !installed.get::<_,bool>(0){return Ok(Vec::new());}
    if !installed.get::<_,bool>(1){return Err("partial original H9 schema".into());}
    tx.query("SELECT req.request_id,req.label_symbol_id,req.request_revision,k.record_key,
          k.payload_sha256,jsonb_agg(DISTINCT jsonb_build_array(m.query_ref,m.policy_ref))
        FROM ingest.source_report_provider_workset w
        JOIN ingest.source_report_discovery_scope ds USING(consumer_ref,campaign_ref,operation_ref)
        JOIN ingest.source_report_provider_workset_key k USING(consumer_ref,campaign_ref,operation_ref)
        JOIN execution.slr_native_consumer_source_interval i
          ON i.consumer_ref=w.consumer_ref AND i.source_revision_ref=w.binding->>'source_revision_ref'
          AND i.parser_run_ref=w.binding->>'parser_run_ref'
        JOIN ingest.generic_source_revision gs ON gs.source_revision_ref=i.source_revision_ref
        JOIN execution.semantic_parser_source p ON p.run_ref=i.run_ref AND p.document_ref=i.document_ref
        JOIN execution.semantic_pnf_demand d ON d.demand_id=i.demand_id
        JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id
          AND r.run_ref=i.run_ref AND r.document_ref=i.document_ref
        JOIN execution.semantic_pnf_external_request_active_member_v1 m
          ON m.demand_id=i.demand_id AND m.consumer_ref=i.consumer_ref
          AND m.query_ref=i.query_ref AND m.policy_ref=i.policy_ref
        JOIN execution.semantic_pnf_external_request req USING(request_id)
        JOIN execution.semantic_symbol label ON label.symbol_id=req.label_symbol_id
        JOIN execution.semantic_pnf_consumer_horizon_work_queue h9
          ON h9.demand_id=i.demand_id AND h9.consumer_ref=i.consumer_ref
          AND h9.query_ref=i.query_ref AND h9.policy_ref=i.policy_ref AND h9.horizon=9 AND h9.work_state=1
        WHERE w.consumer_ref=$1 AND w.campaign_ref=$2 AND w.operation_ref=$3 AND w.binding=$4
          AND ds.source_published AND k.kind='search' AND k.record_key::jsonb->>'language'='en'
          AND k.record_key::jsonb->>'literal'=label.symbol_text
          AND gs.document_ref=i.document_ref AND gs.content_digest_ref='sha256:'||i.source_sha256
          AND encode(p.content_sha256,'hex')=i.source_sha256
          AND req.provider_id=1 AND req.request_kind=1 AND req.minimum_source_epoch IS NULL
          AND (req.request_state IN(1,3,6) OR (req.request_state=4 AND req.lease_expires_at<CURRENT_TIMESTAMP))
          AND req.request_id>$5
          AND EXISTS(SELECT 1 FROM execution.semantic_pnf_consumer_horizon_work_queue h6
            WHERE h6.demand_id=i.demand_id AND h6.consumer_ref=i.consumer_ref
              AND h6.query_ref=i.query_ref AND h6.policy_ref=i.policy_ref AND h6.horizon=6 AND h6.work_state=2)
          AND NOT execution.numeric_pnf_consumer_stop_at_horizon(i.demand_id,i.consumer_ref,i.query_ref,i.policy_ref,6::smallint)
          AND EXISTS(SELECT 1 FROM execution.semantic_pnf_consumer_external_need n
            WHERE n.demand_id=m.demand_id AND n.consumer_ref=m.consumer_ref
              AND n.query_ref=m.query_ref AND n.policy_ref=m.policy_ref AND n.need_kind=m.need_kind
              AND n.provider_id=req.provider_id AND n.need_revision=req.request_revision
              AND n.label_symbol_id=req.label_symbol_id AND n.anchor_object_id IS NOT NULL AND n.active
              AND EXISTS(SELECT 1 FROM execution.semantic_pnf_h9_preferred_entity_anchor_v1 a
                WHERE a.demand_id=n.demand_id AND a.source_object_id=n.anchor_object_id
                  AND a.label_symbol_id=n.label_symbol_id))
        GROUP BY req.request_id,req.label_symbol_id,req.request_revision,k.record_key,k.payload_sha256
        ORDER BY req.request_id LIMIT $6",&[&c,&g,&op,binding,&after,&limit]).map_err(pg)
}
fn current_h9_observer(tx:&mut Transaction<'_>,c:&str,binding:&Value,scopes:&Value)->Result<bool,String>{
    let revision=binding["source_revision_ref"].as_str().ok_or("missing H9 source revision")?;
    for pair in scopes.as_array().ok_or("missing H9 observer scopes")?{
        let query=pair[0].as_str().ok_or("missing H9 query")?;
        let policy=pair[1].as_str().ok_or("missing H9 policy")?;
        match crate::generic_source_content_store::check_scoped_source_selection_tx(tx,c,query,policy,revision){
            Ok(())=>return Ok(true),
            Err(reason) if reason=="guarded query source selection no longer current"=>(),
            Err(reason)=>return Err(reason),
        }
    }
    Ok(false)
}

pub struct NativeProviderWorksetSession<'a>{
    db:Client,consumer:&'a str,campaign:&'a str,operation:&'a str,binding:&'a Value,
}
impl<'a> NativeProviderWorksetSession<'a>{
    pub fn open(config:&DatabaseConfig,consumer:&'a str,campaign:&'a str,operation:&'a str,binding:&'a Value)->Result<Self,String>{
        workset_binding(binding)?;
        Ok(Self{db:workset_tx(config)?,consumer,campaign,operation,binding})
    }
    pub fn inspect(&mut self)->Result<Option<Value>,String>{
        inspect_workset_on_client(&mut self.db,self.consumer,self.campaign,self.operation,self.binding)
    }
    pub fn read(&mut self,kind:&str,key:&str)->Result<Option<Vec<u8>>,String>{
        read_provider_on_client(&mut self.db,self.consumer,self.campaign,kind,key)
    }
    /// Bounded exact pending entity keys with no existing campaign record.
    /// The original workset order, coverage and per-key CAS remain authoritative.
    pub fn exact_seed_search_keys(&mut self)->Result<Vec<String>,String>{
        let mut tx=self.db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
        tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
        let row=tx.query_opt("SELECT w.search_keys FROM ingest.source_report_provider_workset w
          JOIN ingest.source_report_acquisition a USING(consumer_ref,campaign_ref,operation_ref)
          JOIN ingest.source_report_campaign_head h USING(consumer_ref,campaign_ref)
          WHERE w.consumer_ref=$1 AND w.campaign_ref=$2 AND w.operation_ref=$3 AND w.binding=$4
            AND EXISTS(SELECT 1 FROM ingest.source_report_discovery_scope ds
              WHERE ds.consumer_ref=a.consumer_ref AND ds.campaign_ref=a.campaign_ref AND ds.operation_ref=a.operation_ref)",
          &[&self.consumer,&self.campaign,&self.operation,self.binding]).map_err(pg)?.ok_or("missing current workset")?;
        let count:i64=row.get(0);
        if !(0..=10000).contains(&count){return Err("invalid search seed bound".into());}
        let rows=tx.query("SELECT record_key FROM ingest.source_report_provider_workset_key
          WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 AND kind='search'
          ORDER BY record_key COLLATE \"C\" LIMIT 10001",
          &[&self.consumer,&self.campaign,&self.operation]).map_err(pg)?;
        if rows.len() as i64!=count{return Err("search seed count mismatch".into());}
        let keys=rows.into_iter().map(|r|r.get::<_,String>(0)).collect::<Vec<_>>();
        tx.rollback().map_err(pg)?;Ok(keys)
    }
    /// Select only exact nominated pending search keys, never mark the
    /// complement completed. Key membership remains in the original owner.

    /// Existing exact acquisition keys required by actual admitted H9
    /// discovery requests. No new key is inferred from a proper noun.
    /// A positive freshness floor cannot consume unknown-age search bytes.
    pub fn h9_discovery_focus(&mut self)->Result<Vec<String>,String>{
        let mut tx=self.db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
        tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
        let rows=scoped_h9_discovery_rows(&mut tx,self.consumer,self.campaign,self.operation,self.binding,0,10001)?;
        if rows.len()>10000{return Err("H9 exact discovery focus bound exceeded".into());}
        let mut keys=std::collections::BTreeSet::new();
        for row in rows{
            if current_h9_observer(&mut tx,self.consumer,self.binding,&row.get(5))?{
                keys.insert(row.get::<_,String>(3));
            }
        }
        tx.rollback().map_err(pg)?;Ok(keys.into_iter().collect())
    }
    /// Project a bounded retained search into the original m105 label
    /// candidate fibre and m113 completion/wake owner atomically. No provider
    /// I/O, new cache, or caller-supplied search payload. A typed inverse
    /// supplied by the existing runtime checks the reopened immutable bytes.
    pub fn project_h9_discovery<F>(&mut self,after:i64,decode:F)->Result<Value,String>
    where F:Fn(&str,&[u8])->Result<Option<Vec<(i64,i32)>>,String>{
        if after<0{return Err("invalid H9 discovery page".into());}
        let mut tx=self.db.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(pg)?;
        tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
        let rows=scoped_h9_discovery_rows(&mut tx,self.consumer,self.campaign,self.operation,self.binding,after,33)?;
        let count=rows.len();
        let mut held=Vec::new();let mut last=None;
        for (position,row) in rows.into_iter().take(32).enumerate(){
            let request:i64=row.get(0);let label:i64=row.get(1);let revision:i64=row.get(2);
            let key:String=row.get(3);let sealed:Option<String>=row.get(4);let scopes:Value=row.get(5);
            last=Some(request);
            if !current_h9_observer(&mut tx,self.consumer,self.binding,&scopes)?{
                held.push(json!({"request_id":request,"status":"held_source_selection"}));continue;
            }
            let payload=if let Some(digest)=sealed{
                let bytes=crate::source_report_campaign_import::read_bytes(&mut tx,self.consumer,&digest)?;
                if hash(&bytes)!=digest{return Err("retained H9 search digest mismatch".into());}
                Some((digest,bytes))
            }else{read_on_tx(&mut tx,self.consumer,self.campaign,"search",&key)?.map(|(_,d,b)|(d,b))};
            let Some((digest,bytes))=payload else{
                held.push(json!({"request_id":request,"status":"held_missing_retained_search"}));continue;
            };
            if bytes.len()>64*1024*1024{return Err("retained H9 search byte bound".into());}
            let Some(candidates)=decode(&key,&bytes)? else{
                held.push(json!({"request_id":request,"status":"held_incomplete_or_empty_retained_search"}));continue;
            };
            let mut seen=std::collections::BTreeSet::new();
            if candidates.is_empty()||candidates.len()>8||candidates.iter().enumerate().any(|(n,(q,rank))|
              *q<=0||*rank!=n as i32||!seen.insert(*q)){
                return Err("invalid bounded H9 candidate image".into());
            }
            // No transaction crosses a transport call. Lock the actual
            // physical request; never complete another worker's live lease.
            let locked=tx.query_opt("SELECT request_id FROM execution.semantic_pnf_external_request
              WHERE request_id=$1 AND request_kind=1 AND provider_id=1 AND label_symbol_id=$2
                AND request_revision=$3 AND minimum_source_epoch IS NULL
                AND (request_state IN(1,3,6) OR (request_state=4 AND lease_expires_at<CURRENT_TIMESTAMP))
              FOR UPDATE SKIP LOCKED",&[&request,&label,&revision]).map_err(pg)?;
            if locked.is_none(){
                held.push(json!({"request_id":request,"status":"held_request_changed_or_leased"}));continue;
            }
            let provenance=format!("slr:retained-wikidata-search:sha256:{digest}");
            let unknown_epoch:Option<i64>=None;
            let (qids,ranks):(Vec<i64>,Vec<i32>)=candidates.iter().copied().unzip();
            tx.execute("INSERT INTO execution.semantic_pnf_world_entity_numeric(provider_id,provider_numeric_id)
                SELECT 1,qid FROM unnest($1::bigint[]) q(qid) ORDER BY qid
                ON CONFLICT(provider_id,provider_numeric_id) DO NOTHING",&[&qids]).map_err(pg)?;
            let projected=tx.query_one("SELECT count(*)::bigint,
                bool_and(execution.upsert_numeric_pnf_label_world_candidate($3,e.world_entity_id,v.rank,$4,$5,$6))
                FROM unnest($1::bigint[],$2::integer[]) v(qid,rank)
                JOIN execution.semantic_pnf_world_entity_numeric e ON e.provider_id=1 AND e.provider_numeric_id=v.qid",
                &[&qids,&ranks,&label,&revision,&unknown_epoch,&provenance]).map_err(pg)?;
            if projected.get::<_,i64>(0)!=candidates.len() as i64||projected.get::<_,Option<bool>>(1)!=Some(true){
                return Err("original H9 candidate projection refused".into());
            }
            if !current_h9_observer(&mut tx,self.consumer,self.binding,&scopes)?{
                return Err("changed H9 source selection".into());
            }
            let completed:bool=tx.query_one("SELECT execution.complete_numeric_pnf_external_request($1,$2)",
                &[&request,&unknown_epoch]).map_err(pg)?.get(0);
            if !completed{return Err("original H9 request completion refused; roll back projection".into());}
            tx.commit().map_err(pg)?;
            return Ok(json!({"status":"retained_h9_discovery_completed","request_id":request,"search_key":key,
                "search_payload_sha256":digest,"candidate_count":candidates.len(),"held_before_step":held,
                "provider_calls":0,"request_completed":true,"identity_paid":false,"h9_processed":false,
                "next_after":if position+1<count{last}else{None}}));
        }
        tx.rollback().map_err(pg)?;
        Ok(json!({"status":"held_or_no_retained_h9_discovery","held":held,"provider_calls":0,
            "request_completed":false,"identity_paid":false,"h9_processed":false,
            "next_after":if count>32{last}else{None}}))
    }

    pub fn pending_focused_search_keys(&mut self,keys:&[String])->Result<Vec<String>,String>{
        self.pending_focused_keys("search",keys)
    }
    pub fn pending_focused_keys(&mut self,kind:&str,keys:&[String])->Result<Vec<String>,String>{
        if keys.len()>10000||!matches!(kind,"search"|"entity"){return Err("focus key bound".into());}
        let mut tx=self.db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
        tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
        let rows=tx.query("SELECT k.record_key,k.payload_sha256 IS NULL
          FROM ingest.source_report_provider_workset_key k
          JOIN ingest.source_report_provider_workset w USING(consumer_ref,campaign_ref,operation_ref)
          JOIN ingest.source_report_acquisition a USING(consumer_ref,campaign_ref,operation_ref)
          JOIN ingest.source_report_campaign_head h USING(consumer_ref,campaign_ref)
          WHERE k.consumer_ref=$1 AND k.campaign_ref=$2 AND k.operation_ref=$3 AND w.binding=$4
            AND k.kind=$6 AND k.record_key=ANY($5) AND EXISTS(SELECT 1 FROM ingest.source_report_discovery_scope ds
              WHERE ds.consumer_ref=a.consumer_ref AND ds.campaign_ref=a.campaign_ref AND ds.operation_ref=a.operation_ref)
          ORDER BY k.record_key COLLATE \"C\"",
          &[&self.consumer,&self.campaign,&self.operation,self.binding,&keys,&kind]).map_err(pg)?;
        if rows.len()!=keys.len(){return Err("focus membership changed or duplicate key".into());}
        let pending=rows.into_iter().filter(|r|r.get::<_,bool>(1)).map(|r|r.get::<_,String>(0)).collect();
        tx.rollback().map_err(pg)?;Ok(pending)
    }
    /// Reopen only the completed focused searches and their pinned payloads.
    /// Current pointer and immutable completion digest must agree.
    pub fn completed_focused_searches(&mut self,keys:&[String])->Result<Vec<(String,Vec<u8>)>,String>{
        self.completed_focused_records("search",keys)
    }
    pub fn completed_focused_records(&mut self,kind:&str,keys:&[String])->Result<Vec<(String,Vec<u8>)>,String>{
        self.focused_records(kind,keys,true)
    }
    pub fn observed_focused_entities(&mut self,keys:&[String])->Result<Vec<(String,Vec<u8>)>,String>{
        self.focused_records("entity",keys,false)
    }
    fn focused_records(&mut self,kind:&str,keys:&[String],require_membership:bool)->Result<Vec<(String,Vec<u8>)>,String>{
        if keys.len()>10000||!matches!(kind,"search"|"entity"){return Err("focus record bound".into());}
        let mut tx=self.db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
        tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
        let rows=tx.query("SELECT k.record_key,k.payload_sha256,b.byte_count FROM ingest.source_report_provider_workset_key k
          JOIN ingest.source_report_provider_workset w USING(consumer_ref,campaign_ref,operation_ref)
          JOIN ingest.source_report_acquisition a USING(consumer_ref,campaign_ref,operation_ref)
          JOIN ingest.source_report_campaign_head h USING(consumer_ref,campaign_ref)
          LEFT JOIN ingest.source_report_campaign_import_payload b ON b.consumer_ref=k.consumer_ref AND b.payload_sha256=k.payload_sha256
          WHERE k.consumer_ref=$1 AND k.campaign_ref=$2 AND k.operation_ref=$3 AND w.binding=$4
            AND k.kind=$6 AND k.record_key=ANY($5) AND EXISTS(SELECT 1 FROM ingest.source_report_discovery_scope ds
              WHERE ds.consumer_ref=a.consumer_ref AND ds.campaign_ref=a.campaign_ref AND ds.operation_ref=a.operation_ref)",
          &[&self.consumer,&self.campaign,&self.operation,self.binding,&keys,&kind]).map_err(pg)?;
        if require_membership&&rows.len()!=keys.len(){return Err("focused search membership changed".into());}
        let mut total=0usize;let mut out=Vec::new();
        for row in rows{
            let key:String=row.get(0);
            let Some(expected)=row.get::<_,Option<String>>(1) else{continue;};
            let size=usize::try_from(row.get::<_,Option<i64>>(2).ok_or("missing completed search bytes")?).map_err(|_|"invalid search size")?;
            total=total.checked_add(size).ok_or("focus size overflow")?;
            if total>64*1024*1024{return Err("focused search payload bound; hold".into());}
            let bytes=crate::source_report_campaign_import::read_bytes(&mut tx,self.consumer,&expected)?;
            if hash(&bytes)!=expected||bytes.len()!=size{return Err("focused completed record changed".into());}
            out.push((key,bytes));
        }
        tx.rollback().map_err(pg)?;Ok(out)
    }
    /// Read the sealed completed digest or the current retained prefix.
    /// Membership and exact digest are rechecked by the publication transaction.
    pub fn observed_focused_searches(&mut self,keys:&[String])->Result<Vec<(String,Vec<u8>)>,String>{
        if keys.len()>32{return Err("observed search batch bound".into());}
        let mut tx=self.db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
        tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
        let rows=tx.query("SELECT k.record_key,k.payload_sha256 FROM ingest.source_report_provider_workset_key k
          JOIN ingest.source_report_provider_workset w USING(consumer_ref,campaign_ref,operation_ref)
          JOIN ingest.source_report_discovery_scope s USING(consumer_ref,campaign_ref,operation_ref)
          WHERE k.consumer_ref=$1 AND k.campaign_ref=$2 AND k.operation_ref=$3 AND w.binding=$4
            AND s.source_published AND k.kind='search' AND k.record_key=ANY($5)",
            &[&self.consumer,&self.campaign,&self.operation,self.binding,&keys]).map_err(pg)?;
        if rows.len()!=keys.len(){return Err("foreign observed search membership".into());}
        let mut result=Vec::new();let mut total=0usize;
        for row in rows{
            let key:String=row.get(0);
            let raw=if let Some(sha)=row.get::<_,Option<String>>(1){
                crate::source_report_campaign_import::read_bytes(&mut tx,self.consumer,&sha)?
            }else{
                let raw=read_on_tx(&mut tx,self.consumer,self.campaign,"search",&key)?.ok_or("missing observed search prefix")?.2;
                // A final provider record may exist before its independent
                // completion checkpoint (e.g. interrupted worker). Do not
                // publish a terminal image before expansion is registered.
                let wire:Value=serde_json::from_slice(&raw).map_err(|e|e.to_string())?;
                if !search_prefix_image(&wire)?.0{continue;}
                raw
            };
            total=total.checked_add(raw.len()).ok_or("observed search byte overflow")?;
            if total>64*1024*1024{return Err("observed search byte bound".into());}
            result.push((key,raw));
        }
        tx.rollback().map_err(pg)?;Ok(result)
    }
    /// Retained search records with no observation yet or an incomplete
    /// observation whose previously missing entity image has progressed.
    /// Original typed validation precedes sealing; unchanged partials do not
    /// occupy the next selection window.
    pub fn unpublished_focused_searches(&mut self,keys:&[String],limit:i64)->Result<Vec<String>,String>{
        if keys.len()>10000||!(1..=32).contains(&limit){return Err("invalid enrichment bound".into());}
        let mut tx=self.db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
        tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
        let sql=format!(r#"SELECT k.record_key FROM ingest.source_report_provider_workset_key k
          JOIN ingest.source_report_provider_workset w USING(consumer_ref,campaign_ref,operation_ref)
          JOIN ingest.source_report_discovery_scope s USING(consumer_ref,campaign_ref,operation_ref)
          LEFT JOIN ingest.source_report_provider_record live ON live.consumer_ref=k.consumer_ref AND live.campaign_ref=k.campaign_ref
            AND live.kind=k.kind AND live.record_key=k.record_key
          WHERE k.consumer_ref=$1 AND k.campaign_ref=$2 AND k.operation_ref=$3 AND w.binding=$4
          AND s.source_published AND k.record_key=ANY($5) AND ({})
          ORDER BY k.record_key COLLATE "C" LIMIT $6"#,UNPUBLISHED_SEARCH_CANDIDATE);
        let rows=tx.query(sql.as_str(),&[&self.consumer,&self.campaign,&self.operation,self.binding,&keys,&limit]).map_err(pg)?;
        let out=rows.into_iter().map(|r|r.get::<_,String>(0)).collect();
        tx.rollback().map_err(pg)?;Ok(out)
    }
    pub fn missing_entity_keys(&mut self,limit:i64)->Result<Vec<String>,String>{
        if !(1..=16).contains(&limit){return Err("invalid entity batch bound".into());}
        let mut tx=self.db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
        tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
        let rows=tx.query("SELECT k.record_key FROM ingest.source_report_provider_workset_key k
          JOIN ingest.source_report_provider_workset w USING(consumer_ref,campaign_ref,operation_ref)
          JOIN ingest.source_report_campaign_adoption d USING(consumer_ref,campaign_ref)
          JOIN ingest.source_report_acquisition a USING(consumer_ref,campaign_ref,operation_ref)
          JOIN ingest.source_report_campaign_head h USING(consumer_ref,campaign_ref)
          LEFT JOIN ingest.source_report_provider_record r ON r.consumer_ref=k.consumer_ref AND r.campaign_ref=k.campaign_ref
            AND r.kind=k.kind AND r.record_key=k.record_key
          LEFT JOIN ingest.source_report_campaign_import_record i ON i.consumer_ref=k.consumer_ref AND i.campaign_ref=k.campaign_ref
            AND i.manifest_ref=d.manifest_ref AND i.kind=k.kind AND i.record_key=k.record_key
          WHERE k.consumer_ref=$1 AND k.campaign_ref=$2 AND k.operation_ref=$3 AND w.binding=$4
            AND EXISTS(SELECT 1 FROM ingest.source_report_discovery_scope ds
              WHERE ds.consumer_ref=a.consumer_ref AND ds.campaign_ref=a.campaign_ref AND ds.operation_ref=a.operation_ref)
            AND k.kind='entity' AND k.payload_sha256 IS NULL AND r.payload_sha256 IS NULL AND i.payload_sha256 IS NULL
          ORDER BY k.record_key COLLATE \"C\" LIMIT $5",
          &[&self.consumer,&self.campaign,&self.operation,self.binding,&limit]).map_err(pg)?;
        let keys=rows.into_iter().map(|r|r.get::<_,String>(0)).collect::<Vec<_>>();
        tx.rollback().map_err(pg)?;Ok(keys)
    }
    /// Candidate-only payloads from other adopted campaigns of the SAME
    /// consumer. No cross-consumer permission inference. The typed receiver
    /// must check exact requested revision, original receipt and bytes.
    /// Bounded cache misses never mean evidence absence.
    /// Insert only a live, explicitly registered missing revision after
    /// source publication. The original discovery seed is immutable.
    pub fn register_exact_jmd_entity(&mut self,q:&str,rev:u64,head:&str)->Result<String,String>{
        let key=serde_json::to_string(&(q,rev)).map_err(|e|e.to_string())?;
        entity_key(&key)?;
        let mut tx=self.db.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(pg)?;
        tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
        lock_workset_source(&mut tx,self.consumer,self.campaign,self.operation)?;
        let row=tx.query_one("SELECT w.binding,w.total_keys,w.search_keys FROM ingest.source_report_provider_workset w
          JOIN ingest.source_report_discovery_scope s USING(consumer_ref,campaign_ref,operation_ref)
          WHERE w.consumer_ref=$1 AND w.campaign_ref=$2 AND w.operation_ref=$3 AND s.source_published FOR UPDATE OF w",
          &[&self.consumer,&self.campaign,&self.operation]).map_err(pg)?;
        if row.get::<_,Value>(0)!=*self.binding{return Err("foreign exact acquisition binding".into());}
        let plan=crate::indexed_jmd_checkpoint::plan_indexed_jmd_registered_work_tx(&mut tx,self.consumer,self.campaign,self.operation,head)?;
        if !plan["jobs"].as_array().is_some_and(|jobs|jobs.iter().any(|j|j["qid"]==q&&j["revision"].as_u64()==Some(rev)&&j["phase"]=="held_missing_sealed_entity")){
            return Err("no live exact missing revision demand".into());}
        let added=tx.execute("INSERT INTO ingest.source_report_provider_workset_key(consumer_ref,campaign_ref,operation_ref,kind,record_key)
            VALUES($1,$2,$3,'entity',$4) ON CONFLICT DO NOTHING",
            &[&self.consumer,&self.campaign,&self.operation,&key]).map_err(pg)?;
        if added==1{
            let total=row.get::<_,i64>(1)+1;
            if total>20000||total-row.get::<_,i64>(2)>10000{return Err("exact acquisition workset cap".into());}
            tx.execute("UPDATE ingest.source_report_provider_workset SET total_keys=$4 WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3",
              &[&self.consumer,&self.campaign,&self.operation,&total]).map_err(pg)?;
        }
        tx.commit().map_err(pg)?;Ok(key)
    }
    pub fn public_wikidata_product<E>(&mut self,kind:crate::PublicWikidataRepresentation,q:&str,rev:u64,
        fetch:impl FnOnce()->Result<Vec<u8>,E>)->Result<crate::PublicWikidataProduct<E>,String>{
        crate::source_report_campaign_import::public_wikidata_product_on_client(&mut self.db,kind,q,rev,fetch)
    }
    pub fn compatible_entity_candidates(&mut self,key:&str)->Result<Vec<Vec<u8>>,String>{
        scope(self.consumer,self.campaign,"entity",key)?;
        let (qid,rev)=entity_key(key)?;
        let plain=serde_json::to_string(&qid).map_err(|e|e.to_string())?;
        let exact=rev.is_some();
        let mut tx=self.db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
        tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
        let rows=tx.query("SELECT DISTINCT x.payload_sha256,b.byte_count FROM (
            SELECT r.payload_sha256 FROM ingest.source_report_provider_record r
              WHERE r.consumer_ref=$1 AND (r.campaign_ref<>$2 OR $5) AND r.kind='entity' AND r.record_key IN ($3,$4)
            UNION
            SELECT i.payload_sha256 FROM ingest.source_report_campaign_import_record i
              JOIN ingest.source_report_campaign_adoption a USING(consumer_ref,campaign_ref,manifest_ref)
              WHERE i.consumer_ref=$1 AND (i.campaign_ref<>$2 OR $5) AND i.kind='entity' AND i.record_key IN ($3,$4)
          ) x JOIN ingest.source_report_campaign_import_payload b ON b.consumer_ref=$1 AND b.payload_sha256=x.payload_sha256
          ORDER BY x.payload_sha256 LIMIT 16",&[&self.consumer,&self.campaign,&key,&plain,&exact]).map_err(pg)?;
        let mut total=0usize;let mut out=Vec::new();
        for row in rows{
            let sha:String=row.get(0);let size=usize::try_from(row.get::<_,i64>(1)).map_err(|_|"invalid retained provider size")?;
            let Some(next)=total.checked_add(size) else{break;};
            if next>64*1024*1024{continue;}
            let bytes:Vec<u8>=tx.query_one("SELECT bytes FROM ingest.source_report_campaign_import_payload
              WHERE consumer_ref=$1 AND payload_sha256=$2",&[&self.consumer,&sha]).map_err(pg)?.try_get(0).map_err(pg)?;
            if bytes.len()!=size||hash(&bytes)!=sha{return Err("retained compatible provider digest mismatch".into());}
            total=next;out.push(bytes);
        }
        tx.rollback().map_err(pg)?;Ok(out)
    }
    pub fn record(&mut self,kind:&str,key:&str,prior_sha:Option<&str>,bytes:&[u8])->Result<Value,String>{
        record_provider_on_client(&mut self.db,self.consumer,self.campaign,self.operation,kind,key,prior_sha,bytes)
    }
    pub fn complete(&mut self,kind:&str,key:&str,sha:&str,entities:&[String])->Result<(),String>{
        complete_workset_on_client(&mut self.db,self.consumer,self.campaign,self.operation,self.binding,kind,key,sha,entities)
    }
}


/// Resume the existing workset through its exact current PG binding. The
/// original producer and final publication still pay full demand coverage.
pub fn reopen_active_provider_workset_binding(config:&DatabaseConfig,c:&str,g:&str)->Result<Option<Value>,String>{
    reopen_provider_workset_binding(config,c,g,None)
}
pub fn reopen_provider_workset_binding(config:&DatabaseConfig,c:&str,g:&str,operation:Option<&str>)->Result<Option<Value>,String>{
    if c.trim().is_empty()||g.trim().is_empty(){return Err("invalid retrieval scope".into());}
    let mut db=workset_tx(config)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let row=tx.query_opt("SELECT w.operation_ref,w.binding,r.payload_sha256,r.receipt,
        s.source_ref,s.provider_ref,s.acquisition_receipt_ref,s.content_digest_ref,s.media_type_ref,
        COALESCE(p.status='complete' AND p.completed_at IS NOT NULL AND p.candidate_only
          AND NOT p.creates_semantic_authority AND NOT p.applicability_promoted AND NOT p.claim_truth_promoted
          AND s.candidate_only AND NOT s.creates_semantic_authority AND NOT s.applicability_promoted AND NOT s.claim_truth_promoted,false),
        a.outcome->'result'->'Ok'->'receipt'->>'original_revision_ref'
      FROM ingest.source_report_provider_workset w
      JOIN ingest.source_report_acquisition a USING(consumer_ref,campaign_ref,operation_ref)
      JOIN ingest.source_report_campaign_head h USING(consumer_ref,campaign_ref)
      LEFT JOIN ingest.source_report_acquisition_render r USING(consumer_ref,campaign_ref,operation_ref)
      LEFT JOIN ingest.generic_source_revision s ON s.source_revision_ref=w.binding->>'source_revision_ref'
      LEFT JOIN ingest.parser_run p ON p.parser_run_ref=w.binding->>'parser_run_ref' AND p.source_revision_ref=s.source_revision_ref
      WHERE w.consumer_ref=$1 AND w.campaign_ref=$2
        AND EXISTS(SELECT 1 FROM ingest.source_report_discovery_scope ds
          WHERE ds.consumer_ref=w.consumer_ref AND ds.campaign_ref=w.campaign_ref AND ds.operation_ref=w.operation_ref
          AND (($3::text IS NULL AND NOT ds.source_published) OR ds.operation_ref=$3))",
        &[&c,&g,&operation]).map_err(pg)?;
    let result=if let Some(row)=row{
        let op:String=row.get(0);let binding:Value=row.get(1);workset_binding(&binding)?;
        let render:String=row.get::<_,Option<String>>(2).ok_or("missing retained render")?;
        let receipt:Value=row.get::<_,Option<Value>>(3).ok_or("missing render receipt")?;
        let source:String=row.get::<_,Option<String>>(4).ok_or("missing retained source")?;
        let provider:String=row.get::<_,Option<String>>(5).ok_or("missing provider")?;
        let acquisition:String=row.get::<_,Option<String>>(6).ok_or("missing source acquisition")?;
        let content:String=row.get::<_,Option<String>>(7).ok_or("missing source digest")?;
        let media:String=row.get::<_,Option<String>>(8).ok_or("missing source media")?;
        let original:Option<String>=row.get(10);
        let prose=content.strip_prefix("sha256:").ok_or("invalid source digest")?;
        let revision=crate::canonical_generic_source_revision_ref(&source,&provider,&acquisition,prose,&media);
        let mut projection=serde_json::Map::new();
        for key in ["schema","candidate_route","site","page_id","revision_id","title","original_revision_ref",
            "original_wikitext_digest_ref","rendered_html_digest_ref","canonical_prose_digest_ref","projection_policy",
            "source_region_mapping","candidate_only","identity_paid","canonical_prose_paid","source_independence_paid","world_truth_paid"]{
            projection.insert(key.to_owned(),receipt.get(key).ok_or("missing original render projection field")?.clone());
        }
        let expected_acquisition=format!("wikipedia-projection:sha256:{}",hash(&serde_json::to_vec(&Value::Object(projection)).map_err(|e|e.to_string())?));
        if !row.get::<_,bool>(9)||original.as_deref()!=Some(source.as_str())||receipt["original_revision_ref"]!=source
            ||provider!="wikimedia"||media!="text/plain"||acquisition!=expected_acquisition
            ||receipt["canonical_prose_digest_ref"]!=content||receipt["rendered_html_digest_ref"]!=format!("sha256:{render}")
            ||binding["render_sha256"]!=render||binding["source_revision_ref"]!=revision
            ||receipt["site"].as_str().and_then(|s|s.strip_suffix(".wikipedia.org"))!=binding["language"].as_str(){
            return Err("active retrieval binding no longer compatible; hold".into());
        }
        Some(json!({"operation_ref":op,"binding":binding,"candidate_only":true}))
    }else{None};
    tx.rollback().map_err(pg)?;Ok(result)
}


/// Publish the source-local candidate incidence without closing discovery.
/// The original producer supplied the exact search quotient; bind it to the
/// immutable initial workset seed, including the directly observed subject.
pub(crate) fn bind_source_representation_on_tx(tx:&mut Transaction<'_>,c:&str,revision:&str,parser:&str,
    delta_ref:&str,request:&Value)->Result<Value,String>{
    let field=|k:&str|request[k].as_str().filter(|s|!s.is_empty()).ok_or_else(||format!("missing source representation {k}"));
    let g=field("campaign_ref")?;let op=field("operation_ref")?;
    let binding=&request["binding"];
    workset_binding(binding)?;
    if request["schema"]!="slr.source-representation-binding.v1"||request["candidate_only"]!=true
        ||request["external_coverage_paid"]!=false||binding["source_revision_ref"]!=revision
        ||binding["parser_run_ref"]!=parser{return Err("foreign source representation".into());}
    lock_workset_source(tx,c,g,op)?;
    let row=tx.query_one("SELECT w.binding,w.seed_sha256,w.search_keys,w.total_keys,w.completed_keys,r.payload_sha256
      FROM ingest.source_report_provider_workset w JOIN ingest.source_report_acquisition_render r USING(consumer_ref,campaign_ref,operation_ref)
      WHERE w.consumer_ref=$1 AND w.campaign_ref=$2 AND w.operation_ref=$3",
      &[&c,&g,&op]).map_err(pg)?;
    if row.get::<_,Value>(0)!=*binding||binding["render_sha256"]!=row.get::<_,String>(5){
        return Err("foreign represented workset binding".into());}
    let mut keys=std::collections::BTreeSet::new();
    for (kind,field) in [("search","search_keys"),("entity","subject_keys")]{
        let a=request[field].as_array().ok_or("missing original representation seed")?;
        if a.len()>10000{return Err("representation seed cap".into());}
        for k in a{
            let key=k.as_str().ok_or("invalid seed key")?;
            scope(c,g,kind,key)?;
            if !keys.insert((kind,key)){return Err("duplicate representation seed".into());}
        }
    }
    let seed=hash(&serde_json::to_vec(&(binding,&keys)).map_err(|e|e.to_string())?);
    let search_count=keys.iter().filter(|(kind,_)|*kind=="search").count() as i64;
    if seed!=row.get::<_,String>(1)||search_count!=row.get::<_,i64>(2){
        return Err("source representation disagrees with original workset seed".into());}
    let actual=tx.query("SELECT record_key FROM ingest.source_report_provider_workset_key
      WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 AND kind='search'",&[&c,&g,&op]).map_err(pg)?;
    let expected=keys.iter().filter(|(kind,_)|*kind=="search").map(|(_,key)|key.to_string()).collect::<std::collections::BTreeSet<_>>();
    if actual.into_iter().map(|r|r.get::<_,String>(0)).collect::<std::collections::BTreeSet<_>>()!=expected{
        return Err("source representation search membership changed".into());}
    for (_,key) in keys.iter().filter(|(kind,_)|*kind=="entity"){
        if tx.query_opt("SELECT 1 FROM ingest.source_report_provider_workset_key WHERE consumer_ref=$1 AND campaign_ref=$2
          AND operation_ref=$3 AND kind='entity' AND record_key=$4",&[&c,&g,&op,key]).map_err(pg)?.is_none(){
            return Err("missing original subject obligation".into());}
    }
    let mention_sha=field("mention_inventory_sha256")?;
    if mention_sha.len()!=64||!mention_sha.bytes().all(|b|b.is_ascii_hexdigit()){
        return Err("invalid original mention inventory digest".into());}
    let demands=request["original_demands"].as_u64().ok_or("missing demand count")?;
    let eligible=request["eligible_occurrences"].as_u64().ok_or("missing eligible count")?;
    if eligible>demands||eligible<search_count as u64{return Err("invalid demand quotient count".into());}
    let coverage=json!({"schema":"slr.source-representation-coverage.v1","binding":binding,"seed_sha256":seed,
        "mention_inventory_sha256":mention_sha,"original_demands":demands,"eligible_occurrences":eligible,
        "distinct_search_keys":search_count,"direct_subject_keys":keys.len() as i64-search_count,
        "source_representation_paid":true,"external_coverage_paid":false,"identity_paid":false,
        "candidate_only":true,"proof_payment_created":false});
    let old=tx.query_opt("SELECT delta_ref,coverage FROM ingest.source_report_source_representation
      WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3",&[&c,&g,&op]).map_err(pg)?;
    if let Some(old)=&old{
        if old.get::<_,String>(0)!=delta_ref||old.get::<_,Value>(1)!=coverage{return Err("changed source representation replay".into());}
    }else{
        tx.execute("INSERT INTO ingest.source_report_source_representation(consumer_ref,campaign_ref,operation_ref,delta_ref,coverage)
          VALUES($1,$2,$3,$4,$5)",&[&c,&g,&op,&delta_ref,&coverage]).map_err(pg)?;
    }
    Ok(json!({"delta_ref":delta_ref,"coverage":coverage,"exact_replay":old.is_some(),
        "total_keys":row.get::<_,i64>(3),"completed_keys":row.get::<_,i64>(4),
        "campaign_checkpoint_advanced":false,"candidate_only":true}))
}

pub fn inspect_native_source_representation(config:&DatabaseConfig,c:&str,g:&str,op:&str)->Result<Option<Value>,String>{
    let mut db=workset_tx(config)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let r=tx.query_opt("SELECT r.delta_ref,r.coverage,w.total_keys,w.completed_keys,a.published_step_ref
      FROM ingest.source_report_source_representation r
      JOIN ingest.source_report_provider_workset w USING(consumer_ref,campaign_ref,operation_ref)
      JOIN ingest.source_report_acquisition a USING(consumer_ref,campaign_ref,operation_ref)
      JOIN ingest.source_report_candidate_delta d USING(consumer_ref,delta_ref)
      WHERE r.consumer_ref=$1 AND r.campaign_ref=$2 AND r.operation_ref=$3 AND d.sealed
        AND r.coverage->'binding'=w.binding AND r.coverage->>'seed_sha256'=w.seed_sha256
        AND d.source_revision_ref=w.binding->>'source_revision_ref' AND d.parser_run_ref=w.binding->>'parser_run_ref'",
        &[&c,&g,&op]).map_err(pg)?;
    let result=r.map(|r|json!({"delta_ref":r.get::<_,String>(0),"coverage":r.get::<_,Value>(1),
      "total_keys":r.get::<_,i64>(2),"completed_keys":r.get::<_,i64>(3),"published_step_ref":r.get::<_,Option<String>>(4),
      "exact_replay":true,"candidate_only":true,"provider_called":false}));
    tx.rollback().map_err(pg)?;Ok(result)
}


/// List independently resumable discovery debt without reading source bytes.
/// Bounded original published-operation traversal; cursor is only a
/// traversal observation, never a durable acknowledgement.
pub fn next_deferred_provider_operation(config:&DatabaseConfig,c:&str,g:&str,after:&str)->Result<Option<String>,String>{
    if after.len()>1024{return Err("operation cursor bound".into());}
    let mut db=workset_tx(config)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let row=tx.query_opt("SELECT w.operation_ref FROM ingest.source_report_provider_workset w
      JOIN ingest.source_report_discovery_scope s USING(consumer_ref,campaign_ref,operation_ref)
      WHERE w.consumer_ref=$1 AND w.campaign_ref=$2 AND s.source_published AND w.operation_ref COLLATE \"C\">$3
      ORDER BY w.operation_ref COLLATE \"C\" LIMIT 1",&[&c,&g,&after]).map_err(pg)?;
    tx.rollback().map_err(pg)?;Ok(row.map(|r|r.get(0)))
}
// Reuse exactly the original numeric queue join and enrichment publication
// anti-join. Selection is a candidate projection, not an authority grant.
const NUMERIC_RECURRENT_CANDIDATE:&str=r#"
EXISTS(
        SELECT 1 FROM execution.slr_native_consumer_source_interval i
        JOIN execution.semantic_pnf_consumer_horizon_work_queue q USING(demand_id,consumer_ref,query_ref,policy_ref)
        JOIN ingest.generic_source_revision gs ON gs.source_revision_ref=i.source_revision_ref
        JOIN execution.semantic_parser_source p ON p.run_ref=i.run_ref AND p.document_ref=i.document_ref
        JOIN execution.semantic_pnf_demand d USING(demand_id)
        JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id
        WHERE i.consumer_ref=w.consumer_ref AND i.source_revision_ref=w.binding->>'source_revision_ref'
          AND i.parser_run_ref=w.binding->>'parser_run_ref' AND q.work_state=1 AND q.horizon IN(3,6,9)
          AND gs.document_ref=i.document_ref AND gs.content_digest_ref='sha256:'||i.source_sha256
          AND encode(p.content_sha256,'hex')=i.source_sha256 AND r.run_ref=i.run_ref AND r.document_ref=i.document_ref
      )
"#;
const UNPUBLISHED_SEARCH_CANDIDATE:&str=r#"
k.kind='search' AND COALESCE(k.payload_sha256,live.payload_sha256) IS NOT NULL
          AND NOT EXISTS(SELECT 1 FROM ingest.source_report_discovery_enrichment e
             WHERE e.consumer_ref=k.consumer_ref AND e.campaign_ref=k.campaign_ref AND e.operation_ref=k.operation_ref
               AND e.search_key=k.record_key AND e.terminal_complete)
          AND (NOT EXISTS(SELECT 1 FROM ingest.source_report_discovery_enrichment e
             WHERE e.consumer_ref=k.consumer_ref AND e.campaign_ref=k.campaign_ref AND e.operation_ref=k.operation_ref
               AND e.search_key=k.record_key AND e.search_payload_sha256=COALESCE(k.payload_sha256,live.payload_sha256))
           OR EXISTS(SELECT 1 FROM LATERAL (
             SELECT e.missing_entity_keys FROM ingest.source_report_discovery_enrichment e
              WHERE e.consumer_ref=k.consumer_ref AND e.campaign_ref=k.campaign_ref AND e.operation_ref=k.operation_ref
                AND e.search_key=k.record_key AND e.search_payload_sha256=COALESCE(k.payload_sha256,live.payload_sha256)
              ORDER BY jsonb_array_length(e.entity_readset) DESC,e.contribution_ref LIMIT 1
             ) last_seen CROSS JOIN LATERAL jsonb_array_elements_text(last_seen.missing_entity_keys) m(record_key)
             JOIN ingest.source_report_provider_workset_key ek
               ON ek.consumer_ref=k.consumer_ref AND ek.campaign_ref=k.campaign_ref AND ek.operation_ref=k.operation_ref
                AND ek.kind='entity' AND ek.record_key=m.record_key AND ek.payload_sha256 IS NOT NULL))
"#;

/// Retain the numeric-only selector for existing explicit callers.
pub fn next_indexed_affected_numeric_operation(config:&DatabaseConfig,c:&str,g:&str,after:&str)->Result<Option<String>,String>{
    next_indexed_recurrent_candidate(config,c,g,after,false)
}

/// One repeatable-read statement over existing numeric, registered
/// nomination and enrichment owners. H9 live discovery is already covered
/// by the pending H9 queue join. Enrichment candidates may be outside live
/// focus; the original receiver must recheck exact focus and retained bytes.
/// Empty selection never certifies global closure.
pub fn next_indexed_affected_recurrent_operation(config:&DatabaseConfig,c:&str,g:&str,after:&str)->Result<Option<String>,String>{
    next_indexed_recurrent_candidate(config,c,g,after,true)
}

fn next_indexed_recurrent_candidate(config:&DatabaseConfig,c:&str,g:&str,after:&str,include_nonnumeric:bool)->Result<Option<String>,String>{
    if after.len()>1024{return Err("affected operation cursor bound".into());}
    let mut db=workset_tx(config)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let condition=if include_nonnumeric{
        format!(r#"({} OR EXISTS(
          SELECT 1 FROM ingest.source_report_source_representation r
          JOIN ingest.source_report_candidate_delta delta USING(consumer_ref,delta_ref)
          JOIN ingest.source_report_campaign_head h ON h.consumer_ref=r.consumer_ref AND h.campaign_ref=r.campaign_ref
          CROSS JOIN LATERAL (SELECT r.consumer_ref,r.campaign_ref,r.operation_ref,delta.source_revision_ref) anchor
          JOIN formal_bridge.demand d ON d.consumer_ref=anchor.consumer_ref
          JOIN legal_controversy.proof_obligation o USING(obligation_ref)
          WHERE r.consumer_ref=w.consumer_ref AND r.campaign_ref=w.campaign_ref AND r.operation_ref=w.operation_ref
            AND delta.sealed AND ({})
        ) OR EXISTS(
          SELECT 1 FROM ingest.source_report_provider_workset_key k
          LEFT JOIN ingest.source_report_provider_record live ON live.consumer_ref=k.consumer_ref AND live.campaign_ref=k.campaign_ref
            AND live.kind=k.kind AND live.record_key=k.record_key
          WHERE k.consumer_ref=w.consumer_ref AND k.campaign_ref=w.campaign_ref AND k.operation_ref=w.operation_ref
            AND ({})
        ))"#,NUMERIC_RECURRENT_CANDIDATE,crate::source_report_registered_work::REGISTERED_CATCHUP_CANDIDATE,UNPUBLISHED_SEARCH_CANDIDATE)
    }else{NUMERIC_RECURRENT_CANDIDATE.to_owned()};
    let sql=format!(r#"SELECT w.operation_ref FROM ingest.source_report_provider_workset w
      JOIN ingest.source_report_discovery_scope s USING(consumer_ref,campaign_ref,operation_ref)
      WHERE w.consumer_ref=$1 AND w.campaign_ref=$2 AND s.source_published AND w.operation_ref COLLATE "C">$3
      AND ({}) ORDER BY w.operation_ref COLLATE "C" LIMIT 1"#,condition);
    let row=tx.query_opt(sql.as_str(),&[&c,&g,&after]).map_err(pg)?;
    tx.rollback().map_err(pg)?;Ok(row.map(|r|r.get(0)))
}

/// Select one sealed published source missing its exact retained MP scope.
 /// Read-only inverse over original owners; not a completeness claim.
pub fn next_indexed_mp_catchup_operation(config:&DatabaseConfig,c:&str,g:&str)->Result<Option<String>,String>{
    let mut db=workset_tx(config)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let head=tx.query_opt("SELECT state_format FROM ingest.slr_source_batch_mp_head WHERE consumer_ref=$1",&[&c]).map_err(pg)?;
    if !head.is_some_and(|r|r.get::<_,String>(0)=="indexed-v2"){return Err("indexed MP consumer migration required".into());}
    let row=tx.query_opt("SELECT w.operation_ref
      FROM ingest.source_report_provider_workset w
      JOIN ingest.source_report_discovery_scope s USING(consumer_ref,campaign_ref,operation_ref)
      JOIN ingest.source_report_source_representation r USING(consumer_ref,campaign_ref,operation_ref)
      JOIN ingest.source_report_candidate_delta d USING(consumer_ref,delta_ref)
      WHERE w.consumer_ref=$1 AND w.campaign_ref=$2 AND s.source_published AND d.sealed
        AND r.coverage->'binding'=w.binding AND r.coverage->>'seed_sha256'=w.seed_sha256
        AND d.source_revision_ref=w.binding->>'source_revision_ref' AND d.parser_run_ref=w.binding->>'parser_run_ref'
        AND NOT EXISTS(SELECT 1 FROM ingest.slr_source_batch_mp_scope m
          WHERE m.consumer_ref=w.consumer_ref AND m.source_revision_ref=d.source_revision_ref
            AND m.parser_run_ref=d.parser_run_ref AND m.source_sha256=d.source_sha256
            AND m.inventory_sha256=d.inventory_sha256 AND m.scope_rows_sha256 IS NOT NULL)
      ORDER BY w.operation_ref COLLATE \"C\" LIMIT 1",&[&c,&g]).map_err(pg)?;
    tx.rollback().map_err(pg)?;
    Ok(row.map(|r|r.get(0)))
}

/// Select an exact sealed source delta from either existing publication
/// owner. Adopted archival route incidence is NOT a native source delta.
pub fn next_indexed_mp_catchup_delta(config:&DatabaseConfig,c:&str,g:&str)->Result<Option<Value>,String>{
    let mut db=workset_tx(config)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let head=tx.query_opt("SELECT state_format FROM ingest.slr_source_batch_mp_head WHERE consumer_ref=$1",&[&c]).map_err(pg)?;
    if !head.is_some_and(|r|r.get::<_,String>(0)=="indexed-v2"){return Err("indexed MP consumer migration required".into());}
    let row=tx.query_opt("WITH published AS (
      SELECT w.operation_ref,d.delta_ref,d.source_revision_ref,d.parser_run_ref,d.source_sha256,d.inventory_sha256
      FROM ingest.source_report_provider_workset w
      JOIN ingest.source_report_discovery_scope s USING(consumer_ref,campaign_ref,operation_ref)
      JOIN ingest.source_report_source_representation r USING(consumer_ref,campaign_ref,operation_ref)
      JOIN ingest.source_report_candidate_delta d USING(consumer_ref,delta_ref)
      WHERE w.consumer_ref=$1 AND w.campaign_ref=$2 AND s.source_published AND d.sealed
        AND r.coverage->'binding'=w.binding AND r.coverage->>'seed_sha256'=w.seed_sha256
        AND d.source_revision_ref=w.binding->>'source_revision_ref' AND d.parser_run_ref=w.binding->>'parser_run_ref'
      UNION
      SELECT s.operation_ref,d.delta_ref,d.source_revision_ref,d.parser_run_ref,d.source_sha256,d.inventory_sha256
      FROM ingest.source_report_campaign_step s
      JOIN ingest.source_report_campaign_head h USING(consumer_ref,campaign_ref)
      JOIN ingest.source_report_candidate_delta d USING(consumer_ref,delta_ref)
      WHERE s.consumer_ref=$1 AND s.campaign_ref=$2 AND d.sealed AND s.sequence<=h.sequence
        AND (s.sequence<h.sequence OR s.step_ref=h.head_ref)
    ) SELECT p.operation_ref,p.delta_ref FROM published p
      WHERE NOT EXISTS(SELECT 1 FROM ingest.slr_source_batch_mp_scope m
        WHERE m.consumer_ref=$1 AND m.source_revision_ref=p.source_revision_ref
          AND m.parser_run_ref=p.parser_run_ref AND m.source_sha256=p.source_sha256
          AND m.inventory_sha256=p.inventory_sha256 AND m.scope_rows_sha256 IS NOT NULL
          AND (EXISTS(SELECT 1 FROM ingest.slr_source_batch_mp_row r
                 WHERE r.consumer_ref=m.consumer_ref AND r.scope_ref=m.scope_ref)
            OR NOT EXISTS(SELECT 1 FROM pnf.statement_candidate_batch b
               JOIN corpus.source_statement st ON st.statement_ref=b.statement_ref
               WHERE st.source_revision_ref=p.source_revision_ref
                 AND b.parser_receipt_ref='db-parser:'||p.parser_run_ref||':'||b.exact_span_ref)))
      ORDER BY p.operation_ref COLLATE \"C\",p.delta_ref COLLATE \"C\" LIMIT 1",&[&c,&g]).map_err(pg)?;
    tx.rollback().map_err(pg)?;
    Ok(row.map(|r|json!({"operation_ref":r.get::<_,String>(0),"delta_ref":r.get::<_,String>(1)})))
}

pub fn inspect_deferred_provider_worksets(config:&DatabaseConfig,c:&str,g:&str)->Result<Value,String>{
    let mut db=workset_tx(config)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let rows=tx.query("SELECT w.operation_ref,w.source_only_step_ref,w.total_keys,w.completed_keys,w.binding
        FROM ingest.source_report_provider_workset w JOIN ingest.source_report_discovery_scope s USING(consumer_ref,campaign_ref,operation_ref)
        WHERE w.consumer_ref=$1 AND w.campaign_ref=$2 AND s.source_published
        ORDER BY w.operation_ref LIMIT 10001",&[&c,&g]).map_err(pg)?;
    if rows.len()>10000{return Err("deferred workset bound".into());}
    let result=rows.into_iter().map(|r|json!({"operation_ref":r.get::<_,String>(0),"source_only_step_ref":r.get::<_,String>(1),
        "total_keys":r.get::<_,i64>(2),"completed_keys":r.get::<_,i64>(3),"binding":r.get::<_,Value>(4)})).collect::<Vec<_>>();
    tx.rollback().map_err(pg)?;
    Ok(json!({"worksets":result,"discovery_coverage_paid":false,"candidate_only":true}))
}


/// Seal one bounded contribution against exact immutable workset completions.
/// Called by the original source-report publisher, within its serializable
/// graph transaction. No missing/failed product becomes semantic evidence.
fn search_prefix_image(wire:&Value)->Result<(bool,i32,std::collections::BTreeSet<String>),String>{
    let result=&wire[1];
    if result["Err"].as_str().is_some(){return Ok((false,0,Default::default()));}
    let ok=result["Ok"].as_object().ok_or("invalid search prefix result")?;
    let first=ok.get("receipt").ok_or("missing first search receipt")?;
    let rest=ok.get("continuation_pages").and_then(Value::as_array).ok_or("missing continuation pages")?;
    let mut image=std::collections::BTreeSet::new();
    for receipt in std::iter::once(first).chain(rest.iter().map(|p|&p["receipt"])){
        for hit in receipt["candidates"].as_array().ok_or("missing checked candidates")?{
            let q=hit["qid_candidate"].as_str().ok_or("missing checked QID")?;
            let key=serde_json::to_string(q).map_err(|e|e.to_string())?;entity_key(&key)?;image.insert(key);
        }
    }
    let last=rest.last().map(|p|&p["receipt"]).unwrap_or(first);
    let pending=ok.get("continuation_error").map_or(true,Value::is_null)&&last["provider_continuation"].as_u64().is_some();
    Ok((pending,i32::try_from(rest.len()+1).map_err(|_|"search pages overflow")?,image))
}
pub(crate) fn bind_source_enrichment_on_tx(tx:&mut Transaction<'_>,c:&str,revision:&str,parser:&str,
    delta_ref:&str,request:&Value,nominations:&Value)->Result<Value,String>{
    let field=|k:&str|request[k].as_str().filter(|s|!s.is_empty()).ok_or_else(||format!("missing enrichment {k}"));
    let g=field("campaign_ref")?;let op=field("operation_ref")?;
    if request["schema"]!="slr.source-discovery-enrichment.v1"||request["candidate_only"]!=true{
        return Err("foreign enrichment contract".into());}
    lock_workset_source(tx,c,g,op)?;
    let row=tx.query_one("SELECT w.binding,r.coverage,a.route FROM ingest.source_report_provider_workset w
      JOIN ingest.source_report_source_representation r USING(consumer_ref,campaign_ref,operation_ref)
      JOIN ingest.source_report_discovery_scope s USING(consumer_ref,campaign_ref,operation_ref)
      JOIN ingest.source_report_acquisition a USING(consumer_ref,campaign_ref,operation_ref)
      WHERE w.consumer_ref=$1 AND w.campaign_ref=$2 AND w.operation_ref=$3 AND s.source_published",
      &[&c,&g,&op]).map_err(pg)?;
    let binding:Value=row.get(0);let coverage:Value=row.get(1);let route:String=row.get(2);
    if binding!=request["binding"]||binding["source_revision_ref"]!=revision||binding["parser_run_ref"]!=parser
        ||coverage["mention_inventory_sha256"]!=request["mention_inventory_sha256"]||request["article_route"]!=route{
        return Err("foreign enrichment source/readset".into());}
    let reads=request["search_readsets"].as_array().ok_or("missing enrichment search readsets")?;
    if reads.is_empty()||reads.len()>32{return Err("enrichment batch bound".into());}
    let mut seen=std::collections::BTreeSet::new();
    let mut expected=std::collections::BTreeMap::<(String,String),String>::new();
    let mut missing_all=std::collections::BTreeSet::new();
    for r in reads{
        let key=r["search_key"].as_str().ok_or("missing enrichment search key")?;
        let sha=r["search_payload_sha256"].as_str().ok_or("missing enrichment search digest")?;
        scope(c,g,"search",key)?;
        if !seen.insert(key){return Err("duplicate enrichment search".into());}
        expected.insert(("search".into(),key.into()),sha.into());
        let entities=r["entities"].as_array().ok_or("missing enrichment entity readset")?;
        if entities.len()>10000{return Err("entity readset bound".into());}
        let missing=r["missing_entity_keys"].as_array().ok_or("missing explicit entity debt")?;
        let pending=r["search_pending"].as_bool().ok_or("missing search continuation state")?;
        if missing.len()+entities.len()>10000||r["terminal_complete"].as_bool()!=Some(!pending&&missing.is_empty()){
            return Err("invalid enrichment completion boundary".into());}
        let mut debt=std::collections::BTreeSet::new();let mut prev_missing=None;
        for m in missing{
            let key=m.as_str().ok_or("invalid missing entity key")?;
            scope(c,g,"entity",key)?;
            if entity_key(key)?.1.is_some()||prev_missing.is_some_and(|p|p>=key)||!debt.insert(key){
                return Err("noncanonical missing entity debt".into());}
            prev_missing=Some(key);if !pending{missing_all.insert(key.to_owned());}
        }
        let mut prev=None;
        for e in entities{
            let key=e["record_key"].as_str().ok_or("missing enrichment entity key")?;
            let sha=e["payload_sha256"].as_str().ok_or("missing enrichment entity digest")?;
            scope(c,g,"entity",key)?;
            if prev.is_some_and(|p|p>=key)||debt.contains(key)||entity_key(key)?.1.is_some(){
                return Err("noncanonical enrichment entity readset".into());}
            prev=Some(key);
            if expected.insert(("entity".into(),key.into()),sha.into()).is_some_and(|old|old!=sha){
                return Err("conflicting enrichment entity digests".into());}
        }
    }
    if expected.len()>10000{return Err("enrichment input bound".into());}
    let refs=expected.iter().map(|((kind,key),sha)|json!({"kind":kind,"record_key":key,"payload_sha256":sha})).collect::<Vec<_>>();
    let matched:i64=tx.query_one("SELECT count(*) FROM jsonb_to_recordset($4::jsonb) AS x(kind text,record_key text,payload_sha256 text)
      JOIN ingest.source_report_provider_workset_key k ON k.consumer_ref=$1 AND k.campaign_ref=$2 AND k.operation_ref=$3
       AND k.kind=x.kind AND k.record_key=x.record_key
       WHERE k.payload_sha256=x.payload_sha256 OR (x.kind='search' AND k.payload_sha256 IS NULL AND EXISTS(
         SELECT 1 FROM ingest.source_report_provider_record live WHERE live.consumer_ref=k.consumer_ref AND live.campaign_ref=k.campaign_ref
           AND live.kind=k.kind AND live.record_key=k.record_key AND live.payload_sha256=x.payload_sha256))",&[&c,&g,&op,&json!(refs)]).map_err(pg)?.get(0);
    if matched!=expected.len() as i64{return Err("enrichment references incomplete or changed key".into());}
    if !missing_all.is_empty(){
        let keys=missing_all.into_iter().collect::<Vec<_>>();
        let count:i64=tx.query_one("SELECT count(*) FROM ingest.source_report_provider_workset_key
          WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 AND kind='entity' AND record_key=ANY($4)",
          &[&c,&g,&op,&keys]).map_err(pg)?.get(0);
        if count!=keys.len() as i64{return Err("foreign enrichment debt membership".into());}
    }
    let mut inserted=0u64;let mut complete=0usize;
    for r in reads{
        let key=r["search_key"].as_str().ok_or("missing search key")?;
        let sha=r["search_payload_sha256"].as_str().ok_or("missing search sha")?;
        let entities=&r["entities"];let missing=&r["missing_entity_keys"];
        let terminal=r["terminal_complete"].as_bool().ok_or("missing terminal flag")?;
        if terminal{complete+=1;}
        let pending=r["search_pending"].as_bool().ok_or("missing search continuation")?;
        let pages=i32::try_from(r["search_page_count"].as_u64().ok_or("missing checked page count")?).map_err(|_|"page count overflow")?;
        // Reopen the exact raw receipt to check the typed prefix shape and
        // candidate image; pending search cannot claim terminal completion.
        let raw=crate::source_report_campaign_import::read_bytes(tx,c,sha)?;
        let wire:Value=serde_json::from_slice(&raw).map_err(|e|e.to_string())?;
        let observed=search_prefix_image(&wire)?;
        let mut image=std::collections::BTreeSet::new();
        for e in entities.as_array().ok_or("invalid entities")?{image.insert(e["record_key"].as_str().ok_or("missing entity key")?.to_owned());}
        for m in missing.as_array().ok_or("invalid debt")?{image.insert(m.as_str().ok_or("missing debt key")?.to_owned());}
        if observed.0!=pending||observed.1!=pages||observed.2!=image{return Err("foreign search prefix image".into());}
        let completed:Option<String>=tx.query_one("SELECT payload_sha256 FROM ingest.source_report_provider_workset_key
          WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 AND kind='search' AND record_key=$4",
          &[&c,&g,&op,&key]).map_err(pg)?.get(0);
        if pending!=completed.is_none()||completed.as_deref().is_some_and(|h|h!=sha){
            return Err("search prefix/completion checkpoint changed".into());}
        let contribution=hash(&serde_json::to_vec(r).map_err(|e|e.to_string())?);
        // Existing complete legacy receipts retain their original identity.
        // The same readset must not be sealed again in a different batch.
        let old=tx.query_opt("SELECT search_payload_sha256,entity_readset,delta_ref,terminal_complete,missing_entity_keys,search_pending
          FROM ingest.source_report_discovery_enrichment
          WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 AND search_key=$4
            AND (contribution_ref=$5 OR (contribution_ref='' AND terminal_complete))",
          &[&c,&g,&op,&key,&contribution]).map_err(pg)?;
        if let Some(old)=old{
            if old.get::<_,String>(0)!=sha||old.get::<_,Value>(1)!=*entities||old.get::<_,String>(2)!=delta_ref
                ||old.get::<_,bool>(3)!=terminal||old.get::<_,Value>(4)!=*missing||old.get::<_,bool>(5)!=pending{
                return Err("changed discovery contribution replay".into());}
        }else{
            // A selected snapshot may be stale after a concurrent publisher;
            // refuse regression rather than duplicate or weaken an observation.
            if let Some(prior)=tx.query_opt("SELECT search_payload_sha256,entity_readset,missing_entity_keys,terminal_complete,search_pending,search_page_count
              FROM ingest.source_report_discovery_enrichment WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 AND search_key=$4
              ORDER BY search_pending ASC,search_page_count DESC,jsonb_array_length(entity_readset) DESC,contribution_ref LIMIT 1",&[&c,&g,&op,&key]).map_err(pg)?{
                let prev:Value=prior.get(1);let prev_missing:Value=prior.get(2);
                let current=entities.as_array().ok_or("invalid entity image")?;
                let debt=missing.as_array().ok_or("invalid entity debt")?;
                let previous_sha:String=prior.get(0);
                let previous_pending:bool=prior.get(4);
                if prior.get::<_,bool>(3)||!prev.as_array().ok_or("invalid prior image")?.iter().all(|e|current.contains(e)){
                    return Err("nonmonotone discovery contribution".into());}
                let old_debt=prev_missing.as_array().ok_or("invalid prior debt")?;
                let old_current=prev.as_array().ok_or("invalid prior image")?;
                if !old_debt.iter().all(|m|debt.contains(m)||current.iter().any(|e|e["record_key"]==*m)){
                    return Err("lost earlier candidate image".into());}
                if previous_sha==sha{
                    if previous_pending!=pending||current.len()<=old_current.len()
                        ||current.len()+debt.len()!=old_current.len()+old_debt.len(){
                        return Err("unchanged or foreign discovery image".into());}
                }else{
                    if !previous_pending{return Err("terminal search digest changed".into());}
                    let old_raw=crate::source_report_campaign_import::read_bytes(tx,c,&previous_sha)?;
                    let old_wire:Value=serde_json::from_slice(&old_raw).map_err(|e|e.to_string())?;
                    let old_ok=&old_wire[1]["Ok"];let new_ok=&wire[1]["Ok"];
                    let old_pages=old_ok["continuation_pages"].as_array().cloned().unwrap_or_default();
                    let new_pages=new_ok["continuation_pages"].as_array().ok_or("missing successor pages")?;
                    if old_wire[0]!=wire[0]||old_ok["receipt"]!=new_ok["receipt"]||old_ok["raw"]!=new_ok["raw"]
                        ||!new_pages.starts_with(&old_pages)||pages<prior.get::<_,i32>(5)
                        ||(new_pages.len()==old_pages.len()&&new_ok["continuation_error"].as_str().is_none()){
                        return Err("foreign search prefix successor".into());}
                }
            }
            inserted+=tx.execute("INSERT INTO ingest.source_report_discovery_enrichment
              (consumer_ref,campaign_ref,operation_ref,search_key,search_payload_sha256,entity_readset,delta_ref,
               contribution_ref,terminal_complete,missing_entity_keys,search_pending,search_page_count)
              VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)",&[&c,&g,&op,&key,&sha,entities,&delta_ref,&contribution,&terminal,missing,&pending,&pages]).map_err(pg)?;
        }
    }
    let mut formal_arrivals=Vec::new();
    if inserted>0{
        crate::source_report_route_index::publish_acquired_route_nominations_on_tx(tx,c,g,&route,nominations)?;
        // Catch up pre-representation completions through the same original
        // registered owner. Scope is the bounded sealed enrichment readset.
        for ((kind,key),sha) in &expected{
            if kind!="entity"{continue;}
            let bytes=crate::source_report_campaign_import::read_bytes(tx,c,sha)?;
            let result=crate::source_report_registered_work::nominate_completed_entity_work_on_tx(tx,c,g,op,key,sha,&bytes)?;
            formal_arrivals.push(result);
        }
    }
    Ok(json!({"operation_ref":op,"delta_ref":delta_ref,"new_search_contributions":inserted,
      "registered_exact_entity_arrivals":formal_arrivals,"terminal_complete_searches_in_batch":complete,
      "partial_search_contributions_in_batch":reads.len()-complete,
      "exact_readset":true,"source_head_advanced":false,"exhaustive_discovery_paid":false,"candidate_only":true,
      "proof_payment_created":false,"changed_output_dispatch_paid":false}))
}

#[cfg(test)]
mod partial_prefix_tests{
 use super::*;
 #[test]
 fn prefix_debt_is_not_terminal(){
    let first=json!({"candidates":[{"qid_candidate":"Q7"}],"provider_continuation":10});
    let mut wire=json!([{"literal":"x","language":"en"},{"Ok":{"receipt":first,"continuation_pages":[],"continuation_error":null}}]);
    let (pending,pages,image)=search_prefix_image(&wire).unwrap();
    assert!(pending);assert_eq!(pages,1);assert_eq!(image.len(),1);
    wire[1]["Ok"]["continuation_pages"]=json!([{"receipt":{"candidates":[{"qid_candidate":"Q8"}],"provider_continuation":null}}]);
    let (pending,pages,image)=search_prefix_image(&wire).unwrap();
    assert!(!pending);assert_eq!(pages,2);assert_eq!(image.len(),2);
 }
}
