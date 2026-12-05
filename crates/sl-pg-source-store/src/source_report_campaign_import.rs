//! Explicit, resumable legacy evidence migration into the existing
//! source-report campaign owner. This is archival import, NOT a second
//! live graph, semantic store, or campaign activation. Original bytes and
//! exact keys are preserved; a seal certifies only the pinned manifest.
use crate::DatabaseConfig;
use postgres::{Client,NoTls,Transaction,IsolationLevel};
use serde::{Serialize,Deserialize};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::collections::BTreeSet;

pub const IMPORT_MAX_RECORDS:usize=64;
pub const IMPORT_MAX_BYTES:usize=64*1024*1024;
pub(crate) const DDL:&str=r#"
CREATE TABLE IF NOT EXISTS ingest.source_report_campaign_import(
 consumer_ref text NOT NULL,campaign_ref text NOT NULL,manifest_ref text NOT NULL,
 header jsonb NOT NULL,entry_count bigint NOT NULL CHECK(entry_count>=0),sealed boolean NOT NULL DEFAULT false,
 PRIMARY KEY(consumer_ref,campaign_ref,manifest_ref),
 FOREIGN KEY(consumer_ref,campaign_ref) REFERENCES ingest.source_report_campaign_head(consumer_ref,campaign_ref));
CREATE TABLE IF NOT EXISTS ingest.source_report_campaign_import_bytes(
 consumer_ref text NOT NULL,payload_sha256 text NOT NULL,bytes bytea NOT NULL,
 byte_count bigint NOT NULL CHECK(byte_count=octet_length(bytes)),
 PRIMARY KEY(consumer_ref,payload_sha256));
DO $$ BEGIN
 IF to_regclass('ingest.source_report_campaign_import_payload') IS NULL THEN
 CREATE VIEW ingest.source_report_campaign_import_payload AS
 SELECT consumer_ref,payload_sha256,bytes,byte_count FROM ingest.source_report_campaign_import_bytes;
 END IF;
END; $$;
CREATE TABLE IF NOT EXISTS ingest.source_report_campaign_import_record(
 consumer_ref text NOT NULL,campaign_ref text NOT NULL,manifest_ref text NOT NULL,
 kind text NOT NULL,record_key text NOT NULL,payload_sha256 text NOT NULL,
 PRIMARY KEY(consumer_ref,campaign_ref,manifest_ref,kind,record_key),
 FOREIGN KEY(consumer_ref,campaign_ref,manifest_ref)
 REFERENCES ingest.source_report_campaign_import(consumer_ref,campaign_ref,manifest_ref),
 FOREIGN KEY(consumer_ref,payload_sha256) REFERENCES ingest.source_report_campaign_import_bytes(consumer_ref,payload_sha256));
CREATE OR REPLACE FUNCTION ingest.guard_source_report_campaign_import() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_TABLE_NAME='source_report_campaign_import' AND TG_OP='UPDATE' THEN
  IF NOT OLD.sealed AND NEW.sealed AND (to_jsonb(OLD)-'sealed')=(to_jsonb(NEW)-'sealed') THEN RETURN NEW; END IF;
 END IF;
 RAISE EXCEPTION 'legacy import history immutable';
END;
$$;
CREATE OR REPLACE FUNCTION ingest.guard_source_report_campaign_import_record() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE closed boolean;
BEGIN
 SELECT sealed INTO closed FROM ingest.source_report_campaign_import WHERE consumer_ref=NEW.consumer_ref
  AND campaign_ref=NEW.campaign_ref AND manifest_ref=NEW.manifest_ref FOR UPDATE;
 IF closed IS DISTINCT FROM false THEN RAISE EXCEPTION 'sealed legacy import'; END IF;
 RETURN NEW;
END;
$$;
DO $$
DECLARE t text;
BEGIN
 FOREACH t IN ARRAY ARRAY['source_report_campaign_import','source_report_campaign_import_bytes','source_report_campaign_import_record'] LOOP
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid=('ingest.'||t)::regclass AND tgname='guard_source_report_campaign_import') THEN
 EXECUTE format('CREATE TRIGGER guard_source_report_campaign_import BEFORE UPDATE OR DELETE ON ingest.%I FOR EACH ROW EXECUTE FUNCTION ingest.guard_source_report_campaign_import()',t);
 END IF;
 END LOOP;
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid='ingest.source_report_campaign_import_record'::regclass AND tgname='guard_source_report_campaign_import_record') THEN
 CREATE TRIGGER guard_source_report_campaign_import_record BEFORE INSERT ON ingest.source_report_campaign_import_record
 FOR EACH ROW EXECUTE FUNCTION ingest.guard_source_report_campaign_import_record();
 END IF;
END;
$$;
"#;
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
pub struct CandidateImportEntry{
    pub kind:String,pub key:String,pub sha256:String,pub byte_count:u64,
}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
pub struct CandidateImportManifest{
    pub header:Value,pub entries:Vec<CandidateImportEntry>,
}
#[derive(Debug,Clone)]
pub struct CandidateImportRecord{
    pub kind:String,pub key:String,pub bytes:Vec<u8>,
}
fn pg(e:postgres::Error)->String{format!("{e:?}")}
fn hash(bytes:&[u8])->String{format!("{:x}",Sha256::digest(bytes))}
fn field<'a>(v:&'a Value,k:&str)->Result<&'a str,String>{
    v[k].as_str().filter(|s|!s.trim().is_empty()).ok_or_else(||format!("missing {k}"))
}
fn hex(v:&str)->bool{v.len()==64&&v.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
fn kind_ok(v:&str)->bool{matches!(v,"state"|"search"|"entity"|"input"|"replay"|"artifact")}
impl CandidateImportRecord{
    pub fn entry(&self)->CandidateImportEntry{CandidateImportEntry{kind:self.kind.clone(),key:self.key.clone(),
        sha256:hash(&self.bytes),byte_count:self.bytes.len() as u64}}
}
impl CandidateImportManifest{
    pub fn identity(&self)->Result<String,String>{
        let h=&self.header;
        if h["schema"]!="slr.candidate-campaign-import.v1"||h["candidate_only"]!=true
            ||h["activation_paid"]!=false||!hex(field(h,"original_state_sha256")?)
            ||h["expected_sequence"].as_i64().map_or(true,|n|n<0){
            return Err("invalid legacy import scope".into());}
        for k in ["consumer_ref","campaign_ref","expected_head_ref","genesis_ref","state_schema"]{field(h,k)?;}
        let mut last:Option<(&str,&str)>=None;
        for e in &self.entries{
            if !kind_ok(&e.kind)||e.key.is_empty()||!hex(&e.sha256)||e.byte_count>IMPORT_MAX_BYTES as u64
                ||last.is_some_and(|p|p>=(e.kind.as_str(),e.key.as_str())){return Err("invalid or unordered manifest entry".into());}
            last=Some((&e.kind,&e.key));
        }
        Ok(hash(&serde_json::to_vec(self).map_err(|e|e.to_string())?))
    }
}
fn lock_scope(tx:&mut Transaction<'_>,h:&Value)->Result<(),String>{
    let c=field(h,"consumer_ref")?;let g=field(h,"campaign_ref")?;
    let row=tx.query_opt("SELECT sequence,head_ref,genesis_ref FROM ingest.source_report_campaign_head
        WHERE consumer_ref=$1 AND campaign_ref=$2 FOR UPDATE",&[&c,&g]).map_err(pg)?.ok_or("unknown campaign")?;
    if h["expected_sequence"]!=row.get::<_,i64>(0)||h["expected_head_ref"]!=row.get::<_,String>(1)
        ||h["genesis_ref"]!=row.get::<_,String>(2){return Err("campaign changed during legacy import".into());}
    Ok(())
}
pub fn begin_native_candidate_import(config:&DatabaseConfig,m:&CandidateImportManifest)->Result<Value,String>{
    let manifest=m.identity()?;let h=&m.header;let c=field(h,"consumer_ref")?;let g=field(h,"campaign_ref")?;
    let count=i64::try_from(m.entries.len()).map_err(|_|"manifest count overflow")?;
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    lock_scope(&mut tx,h)?;
    tx.execute("INSERT INTO ingest.source_report_campaign_import(consumer_ref,campaign_ref,manifest_ref,header,entry_count)
        VALUES($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING",&[&c,&g,&manifest,h,&count]).map_err(pg)?;
    let row=tx.query_one("SELECT header,entry_count,sealed FROM ingest.source_report_campaign_import
        WHERE consumer_ref=$1 AND campaign_ref=$2 AND manifest_ref=$3",&[&c,&g,&manifest]).map_err(pg)?;
    if row.get::<_,Value>(0)!=*h||row.get::<_,i64>(1)!=count{return Err("legacy manifest conflict".into());}
    let sealed:bool=row.get(2);
    tx.commit().map_err(pg)?;
    Ok(json!({"manifest_ref":manifest,"entry_count":count,"sealed":sealed,"activation_paid":false}))
}

/// Only the bounded requested batch is reopened. No full payload inventory,
/// no parser/source regeneration. Existing bytes are compared exactly.
pub fn put_native_candidate_import_records(config:&DatabaseConfig,m:&CandidateImportManifest,
    records:&[CandidateImportRecord])->Result<Value,String>{
    if records.is_empty()||records.len()>IMPORT_MAX_RECORDS{return Err("invalid import batch size".into());}
    let total=records.iter().try_fold(0usize,|n,r|n.checked_add(r.bytes.len())).ok_or("import bytes overflow")?;
    if total>IMPORT_MAX_BYTES{return Err("import batch exceeds byte cap".into());}
    let manifest=m.identity()?;let h=&m.header;let c=field(h,"consumer_ref")?;let g=field(h,"campaign_ref")?;
    let mut keys=BTreeSet::new();
    for r in records{
        let e=r.entry();
        let i=m.entries.binary_search_by(|p|(&p.kind,&p.key).cmp(&(&e.kind,&e.key))).map_err(|_|"record not in pinned manifest")?;
        if m.entries[i]!=e||!keys.insert((&r.kind,&r.key)){return Err("changed or duplicate import record".into());}
    }
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    lock_scope(&mut tx,h)?;
    let root=tx.query_opt("SELECT header,entry_count,sealed FROM ingest.source_report_campaign_import
        WHERE consumer_ref=$1 AND campaign_ref=$2 AND manifest_ref=$3 FOR UPDATE",&[&c,&g,&manifest]).map_err(pg)?
        .ok_or("begin pinned import first")?;
    if root.get::<_,Value>(0)!=*h||root.get::<_,i64>(1)!=m.entries.len() as i64{return Err("foreign import manifest".into());}
    let sealed:bool=root.get(2);let mut inserted=0_u64;let mut new_bytes=0_u64;
    for r in records{
        let e=r.entry();let size=i64::try_from(e.byte_count).map_err(|_|"payload size overflow")?;
        let old=tx.query_opt("SELECT payload_sha256 FROM ingest.source_report_campaign_import_record
            WHERE consumer_ref=$1 AND campaign_ref=$2 AND manifest_ref=$3 AND kind=$4 AND record_key=$5",
            &[&c,&g,&manifest,&r.kind,&r.key]).map_err(pg)?;
        if let Some(row)=old{
            if row.get::<_,String>(0)!=e.sha256{return Err("import key conflict".into());}
        }else{
            if sealed{return Err("missing sealed import member".into());}
            new_bytes+=tx.execute("INSERT INTO ingest.source_report_campaign_import_bytes(consumer_ref,payload_sha256,bytes,byte_count)
                VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING",&[&c,&e.sha256,&r.bytes,&size]).map_err(pg)?;
            inserted+=tx.execute("INSERT INTO ingest.source_report_campaign_import_record
                (consumer_ref,campaign_ref,manifest_ref,kind,record_key,payload_sha256) VALUES($1,$2,$3,$4,$5,$6)",
                &[&c,&g,&manifest,&r.kind,&r.key,&e.sha256]).map_err(pg)?;
        }
        let actual:Vec<u8>=tx.query_one("SELECT bytes FROM ingest.source_report_campaign_import_payload
            WHERE consumer_ref=$1 AND payload_sha256=$2",&[&c,&e.sha256]).map_err(pg)?.try_get(0).map_err(pg)?;
        if actual!=r.bytes{return Err("import exact byte readback mismatch".into());}
    }
    tx.commit().map_err(pg)?;
    Ok(json!({"manifest_ref":manifest,"batch_records":records.len(),"batch_bytes":total,
      "new_members":inserted,"new_payload_rows":new_bytes,"exact_batch_readback":true,"activation_paid":false}))
}

/// Explicit cold manifest audit: metadata only, not original payload bytes.
/// All inserted payloads were individually compared before commit.
pub fn seal_native_candidate_import(config:&DatabaseConfig,m:&CandidateImportManifest)->Result<Value,String>{
    let manifest=m.identity()?;let h=&m.header;let c=field(h,"consumer_ref")?;let g=field(h,"campaign_ref")?;
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    lock_scope(&mut tx,h)?;
    let root=tx.query_opt("SELECT header,entry_count,sealed FROM ingest.source_report_campaign_import
        WHERE consumer_ref=$1 AND campaign_ref=$2 AND manifest_ref=$3 FOR UPDATE",&[&c,&g,&manifest]).map_err(pg)?
        .ok_or("unknown import manifest")?;
    if root.get::<_,Value>(0)!=*h||root.get::<_,i64>(1)!=m.entries.len() as i64{return Err("foreign import manifest".into());}
    let rows=tx.query("SELECT r.kind,r.record_key,r.payload_sha256,b.byte_count FROM ingest.source_report_campaign_import_record r
        JOIN ingest.source_report_campaign_import_payload b USING(consumer_ref,payload_sha256)
        WHERE r.consumer_ref=$1 AND r.campaign_ref=$2 AND r.manifest_ref=$3
        ORDER BY r.kind COLLATE \"C\",r.record_key COLLATE \"C\"",&[&c,&g,&manifest]).map_err(pg)?;
    let actual=rows.iter().map(|r|CandidateImportEntry{kind:r.get(0),key:r.get(1),sha256:r.get(2),
        byte_count:r.get::<_,i64>(3) as u64}).collect::<Vec<_>>();
    if actual!=m.entries{return Err("legacy import incomplete or changed".into());}
    let already:bool=root.get(2);
    if !already&&tx.execute("UPDATE ingest.source_report_campaign_import SET sealed=true
      WHERE consumer_ref=$1 AND campaign_ref=$2 AND manifest_ref=$3 AND NOT sealed",
      &[&c,&g,&manifest]).map_err(pg)?!=1{return Err("lost manifest seal".into());}
    tx.commit().map_err(pg)?;
    Ok(json!({"manifest_ref":manifest,"entry_count":actual.len(),"sealed":true,"exact_manifest_readback":true,
      "already_sealed":already,"activation_paid":false,"legacy_runtime_retired":false}))
}

/// Selective archival recovery. No full manifest or global graph reads.
pub fn read_native_candidate_import_record(config:&DatabaseConfig,c:&str,g:&str,manifest:&str,
    kind:&str,key:&str)->Result<Option<Vec<u8>>,String>{
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let row=tx.query_opt("SELECT b.bytes,b.payload_sha256 FROM ingest.source_report_campaign_import_record r
       JOIN ingest.source_report_campaign_import_payload b USING(consumer_ref,payload_sha256)
       JOIN ingest.source_report_campaign_import h USING(consumer_ref,campaign_ref,manifest_ref)
       WHERE r.consumer_ref=$1 AND r.campaign_ref=$2 AND r.manifest_ref=$3 AND r.kind=$4 AND r.record_key=$5 AND h.sealed",
       &[&c,&g,&manifest,&kind,&key]).map_err(pg)?;
    let result=if let Some(row)=row{
        let bytes:Vec<u8>=row.try_get(0).map_err(pg)?;
        if hash(&bytes)!=row.get::<_,String>(1){return Err("import payload digest changed".into());}Some(bytes)
    }else{None};
    tx.rollback().map_err(pg)?;Ok(result)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn manifest_identity_and_order(){
        let r=CandidateImportRecord{kind:"state".into(),key:"x".into(),bytes:vec![0,1,255]};
        let m=CandidateImportManifest{header:json!({"schema":"slr.candidate-campaign-import.v1","candidate_only":true,
            "activation_paid":false,"original_state_sha256":hash(b"original"),"expected_sequence":0,
            "consumer_ref":"c","campaign_ref":"g","expected_head_ref":"h","genesis_ref":"genesis","state_schema":"v2"}),
            entries:vec![r.entry()]};
        assert!(m.identity().is_ok());
        let mut changed=m.clone();changed.entries[0].sha256=hash(b"changed");
        assert_ne!(m.identity().unwrap(),changed.identity().unwrap());
        changed.entries.push(changed.entries[0].clone());assert!(changed.identity().is_err());
    }
}

// Common immutable byte inverse, shared by indexed execution and proposition
// registration. Scope remains consumer-relative until access-aware reuse is paid.
pub(crate) fn read_bytes(tx:&mut Transaction<'_>,c:&str,h:&str)->Result<Vec<u8>,String>{
 if !hex(h){return Err("invalid checkpoint digest".into());}
 let b:Vec<u8>=tx.query_one("SELECT bytes FROM ingest.source_report_campaign_import_payload WHERE consumer_ref=$1 AND payload_sha256=$2 AND byte_count<=$3",&[&c,&h,&(IMPORT_MAX_BYTES as i64)]).map_err(pg)?.try_get(0).map_err(pg)?;
 if hash(&b)!=h{return Err("checkpoint digest mismatch".into());}Ok(b)
}
pub(crate) fn put_bytes(tx:&mut Transaction<'_>,c:&str,b:&[u8])->Result<String,String>{
 if b.len()>IMPORT_MAX_BYTES{return Err("JMD byte cap exceeded".into());}
 let h=hash(b);let size=b.len() as i64;
 let installed:bool=tx.query_one("SELECT to_regclass('ingest.source_report_public_wikidata_product') IS NOT NULL",&[]).map_err(pg)?.get(0);
 let shared=if installed{
     tx.query_opt("SELECT canonical_ref FROM ingest.source_report_public_wikidata_product
       WHERE payload_sha256=$1 AND byte_count=$2 ORDER BY canonical_ref LIMIT 1",&[&h,&size]).map_err(pg)?
       .map(|r|r.get::<_,String>(0))
 }else{None};
 if let Some(canonical)=shared{
     tx.execute("INSERT INTO ingest.source_report_campaign_import_bytes
       (consumer_ref,payload_sha256,bytes,byte_count,shared_canonical_ref)
       VALUES($1,$2,NULL,$3,$4) ON CONFLICT DO NOTHING",&[&c,&h,&size,&canonical]).map_err(pg)?;
 }else{
     tx.execute("INSERT INTO ingest.source_report_campaign_import_bytes(consumer_ref,payload_sha256,bytes,byte_count)
       VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING",&[&c,&h,&b,&size]).map_err(pg)?;
 }
 if read_bytes(tx,c,&h)?!=b{return Err("checkpoint byte collision".into());}Ok(h)
}


/// Reuse the established corpus canonical byte owner for public provider
/// products only. Old raw rows are never rewritten by this installation.
pub(crate) fn install_public_wikidata_products_on_tx(tx:&mut Transaction<'_>)->Result<(),String>{
 let installed:bool=tx.query_one("SELECT to_regclass('corpus.canonical_content') IS NOT NULL",&[]).map_err(pg)?.get(0);
 if !installed{return Ok(());}
 tx.batch_execute(r#"
 ALTER TABLE ingest.source_report_campaign_import_bytes
   ADD COLUMN IF NOT EXISTS shared_canonical_ref text REFERENCES corpus.canonical_content(canonical_ref);
 ALTER TABLE ingest.source_report_campaign_import_bytes ALTER COLUMN bytes DROP NOT NULL;
 DO $$ BEGIN
  IF NOT EXISTS(SELECT 1 FROM pg_constraint WHERE conrelid='ingest.source_report_campaign_import_bytes'::regclass
       AND conname='source_report_scoped_payload_one_owner') THEN
   ALTER TABLE ingest.source_report_campaign_import_bytes ADD CONSTRAINT source_report_scoped_payload_one_owner
    CHECK(num_nonnulls(bytes,shared_canonical_ref)=1 AND byte_count>=0) NOT VALID;
  END IF;
 END; $$;
 CREATE TABLE IF NOT EXISTS ingest.source_report_public_wikidata_product(
   representation text NOT NULL CHECK(representation IN ('rdf-wire-v1','entity-data-json-v1')),
   qid text NOT NULL CHECK(qid ~ '^Q[1-9][0-9]*$'),
   revision text NOT NULL CHECK(revision ~ '^[1-9][0-9]*$'),
   payload_sha256 text NOT NULL CHECK(payload_sha256 ~ '^[0-9a-f]{64}$'),
   canonical_ref text NOT NULL REFERENCES corpus.canonical_content(canonical_ref),
   byte_count bigint NOT NULL CHECK(byte_count>0 AND byte_count<=67108864),
   PRIMARY KEY(representation,qid,revision));
 CREATE INDEX IF NOT EXISTS source_report_public_wikidata_digest_idx
   ON ingest.source_report_public_wikidata_product(payload_sha256);
 DO $$ BEGIN
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid='ingest.source_report_public_wikidata_product'::regclass
   AND tgname='guard_public_wikidata_product') THEN
 CREATE TRIGGER guard_public_wikidata_product BEFORE UPDATE OR DELETE
   ON ingest.source_report_public_wikidata_product FOR EACH ROW
   EXECUTE FUNCTION ingest.guard_source_report_campaign_import();
 END IF;
 END; $$;
 CREATE OR REPLACE VIEW ingest.source_report_campaign_import_payload AS
 SELECT b.consumer_ref,b.payload_sha256,COALESCE(b.bytes,c.payload) AS bytes,b.byte_count
 FROM ingest.source_report_campaign_import_bytes b
 LEFT JOIN corpus.canonical_content c ON c.canonical_ref=b.shared_canonical_ref
  AND encode(c.content_sha256,'hex')=b.payload_sha256
  AND c.encoding_ref='utf-8' AND c.normalization_ref='identity'
  AND c.compression_ref IS NULL AND c.uncompressed_byte_length=b.byte_count;
 "#).map_err(pg)?;
 Ok(())
}

#[derive(Clone,Copy,Debug)]
pub enum PublicWikidataRepresentation{RdfWire,EntityDataJson}
impl PublicWikidataRepresentation{
 fn label(self)->&'static str{match self{Self::RdfWire=>"rdf-wire-v1",Self::EntityDataJson=>"entity-data-json-v1"}}
}
pub enum PublicWikidataProduct<E>{Busy,Reused(Vec<u8>),Acquired(Vec<u8>),ProviderError(E)}
fn validate_public_wikidata_bytes(kind:PublicWikidataRepresentation,q:&str,rev:u64,b:&[u8])->Result<(),String>{
 if rev==0||!q.strip_prefix('Q').is_some_and(|d|!d.is_empty()&&d.as_bytes()[0]!=b'0'&&d.bytes().all(|b|b.is_ascii_digit()))
     ||b.is_empty()||b.len()>IMPORT_MAX_BYTES{return Err("invalid public Wikidata coordinate or byte bound".into());}
 match kind{
  PublicWikidataRepresentation::RdfWire=>{
   let pin=crate::indexed_jmd_checkpoint::decode_entity_pin(b,q,&hash(b))?;
   if pin["revision"].as_u64()!=Some(rev){return Err("wrong public RDF revision".into());}
  },
  PublicWikidataRepresentation::EntityDataJson=>{
   let raw:Value=serde_json::from_slice(b).map_err(|e|e.to_string())?;
   let entity=raw["entities"].as_object().filter(|m|m.len()==1).and_then(|m|m.get(q)).ok_or("foreign public EntityData")?;
   if entity["id"]!=q||entity["lastrevid"].as_u64()!=Some(rev)||!entity["claims"].is_object(){
     return Err("wrong public EntityData revision".into());}
  }
 }
 Ok(())
}

/// Exact public product coalescing. Callers must be the native adapters
/// fetching the public revision endpoint; no private campaign enumeration,
/// search literals, failure, imported payload or consumer metadata enters
/// this catalog. No semantic or independent proof authority is conferred.
pub(crate) fn public_wikidata_product_on_client<E>(db:&mut Client,kind:PublicWikidataRepresentation,q:&str,rev:u64,
    fetch:impl FnOnce()->Result<Vec<u8>,E>)->Result<PublicWikidataProduct<E>,String>{
 if rev==0||!q.strip_prefix('Q').is_some_and(|d|!d.is_empty()&&d.as_bytes()[0]!=b'0'&&d.bytes().all(|b|b.is_ascii_digit())){
     return Err("invalid public Wikidata coordinate".into());}
 let representation=kind.label();let revision=rev.to_string();
 let coordinate=format!("slr:public-wikidata:{representation}:{q}:{rev}");
 // No transaction during provider I/O. Disconnect releases the fence.
 let locked:bool=db.query_one("SELECT pg_try_advisory_lock(hashtextextended($1,37))",&[&coordinate]).map_err(pg)?.get(0);
 if !locked{return Ok(PublicWikidataProduct::Busy);}
 let result=(||->Result<PublicWikidataProduct<E>,String>{
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let row=tx.query_opt("SELECT p.payload_sha256,p.byte_count,c.payload,encode(c.content_sha256,'hex'),
      c.encoding_ref,c.normalization_ref,c.compression_ref,c.uncompressed_byte_length
      FROM ingest.source_report_public_wikidata_product p JOIN corpus.canonical_content c USING(canonical_ref)
      WHERE p.representation=$1 AND p.qid=$2 AND p.revision=$3",
      &[&representation,&q,&revision]).map_err(pg)?;
    if let Some(row)=row{
        let sha:String=row.get(0);let size:i64=row.get(1);
        if size<=0||size>IMPORT_MAX_BYTES as i64||row.get::<_,String>(3)!=sha||row.get::<_,String>(4)!="utf-8"
            ||row.get::<_,String>(5)!="identity"||row.get::<_,Option<String>>(6).is_some()||row.get::<_,i64>(7)!=size{
            return Err("public provider canonical coordinate mismatch".into());}
        let bytes:Vec<u8>=row.get::<_,Option<Vec<u8>>>(2).ok_or("held_evicted_public_provider_payload")?;
        if bytes.len() as i64!=size||hash(&bytes)!=sha{return Err("public provider digest mismatch".into());}
        validate_public_wikidata_bytes(kind,q,rev,&bytes)?;
        tx.rollback().map_err(pg)?;
        return Ok(PublicWikidataProduct::Reused(bytes));
    }
    tx.rollback().map_err(pg)?;
    let bytes=match fetch(){Ok(b)=>b,Err(e)=>return Ok(PublicWikidataProduct::ProviderError(e))};
    validate_public_wikidata_bytes(kind,q,rev,&bytes)?;
    let digest=Sha256::digest(&bytes);let sha=hash(&bytes);let size=bytes.len() as i64;
    let canonical=format!("canonical:sha256:{sha}");
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    tx.execute("INSERT INTO corpus.canonical_content(canonical_ref,content_sha256,encoding_ref,normalization_ref,compression_ref,payload,uncompressed_byte_length)
      VALUES($1,$2,'utf-8','identity',NULL,$3,$4)
      ON CONFLICT(content_sha256,encoding_ref,normalization_ref) DO NOTHING",&[&canonical,&&digest[..],&bytes,&size]).map_err(pg)?;
    let row=tx.query_one("SELECT canonical_ref,payload,uncompressed_byte_length,compression_ref
      FROM corpus.canonical_content WHERE content_sha256=$1 AND encoding_ref='utf-8' AND normalization_ref='identity'",
      &[&&digest[..]]).map_err(pg)?;
    let retained:String=row.get(0);
    if row.get::<_,Option<Vec<u8>>>(1).as_deref()!=Some(bytes.as_slice())||row.get::<_,i64>(2)!=size||
        row.get::<_,Option<String>>(3).is_some(){return Err("canonical public payload collision or eviction".into());}
    tx.execute("INSERT INTO ingest.source_report_public_wikidata_product(representation,qid,revision,payload_sha256,canonical_ref,byte_count)
      VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT DO NOTHING",&[&representation,&q,&revision,&sha,&retained,&size]).map_err(pg)?;
    let actual=tx.query_one("SELECT payload_sha256,canonical_ref,byte_count FROM ingest.source_report_public_wikidata_product
      WHERE representation=$1 AND qid=$2 AND revision=$3",&[&representation,&q,&revision]).map_err(pg)?;
    if actual.get::<_,String>(0)!=sha||actual.get::<_,String>(1)!=retained||actual.get::<_,i64>(2)!=size{
       return Err("conflicting exact public provider product".into());}
    tx.commit().map_err(pg)?;
    Ok(PublicWikidataProduct::Acquired(bytes))
 })();
 let unlocked:bool=db.query_one("SELECT pg_advisory_unlock(hashtextextended($1,37))",&[&coordinate]).map_err(pg)?.get(0);
 if !unlocked{return Err("lost public physical product fence".into());}
 result
}
pub fn acquire_public_wikidata_product<E>(config:&DatabaseConfig,kind:PublicWikidataRepresentation,q:&str,rev:u64,
    fetch:impl FnOnce()->Result<Vec<u8>,E>)->Result<PublicWikidataProduct<E>,String>{
 let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
 public_wikidata_product_on_client(&mut db,kind,q,rev,fetch)
}
#[cfg(test)]
mod shared_public_product_tests{
 use super::*;
 #[test]fn exact_public_json_not_wrong_revision(){
    let raw=br#"{"entities":{"Q1":{"id":"Q1","lastrevid":7,"claims":{}}}}"#;
    assert!(validate_public_wikidata_bytes(PublicWikidataRepresentation::EntityDataJson,"Q1",7,raw).is_ok());
    assert!(validate_public_wikidata_bytes(PublicWikidataRepresentation::EntityDataJson,"Q1",8,raw).is_err());
    assert!(validate_public_wikidata_bytes(PublicWikidataRepresentation::EntityDataJson,"Q2",7,raw).is_err());
    assert!(validate_public_wikidata_bytes(PublicWikidataRepresentation::RdfWire,"Q1",7,raw).is_err());
 }
}
