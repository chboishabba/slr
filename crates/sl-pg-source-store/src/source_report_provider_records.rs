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
"#;
fn pg(e:postgres::Error)->String{format!("{e:?}")}
fn hash(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn scope(c:&str,g:&str,kind:&str,key:&str)->Result<(),String>{
    if [c,g,key].iter().any(|s|s.trim().is_empty())||!matches!(kind,"search"|"entity"){return Err("invalid provider record scope".into());}
    let v:Value=serde_json::from_str(key).map_err(|e|e.to_string())?;
    if kind=="search"{
        if v["literal"].as_str().map_or(true,|s|s.is_empty())||v["language"].as_str().map_or(true,|s|s.is_empty()){
            return Err("invalid search coordinate".into());}
    }else if v.as_str().map_or(true,|s|!s.starts_with('Q')||s.len()<2||!s[1..].bytes().all(|b|b.is_ascii_digit())){
        return Err("invalid entity coordinate".into());}
    Ok(())
}
fn read_on_tx(tx:&mut Transaction<'_>,c:&str,g:&str,kind:&str,key:&str)->Result<Option<(i64,String,Vec<u8>)>,String>{
    if let Some(r)=tx.query_opt("SELECT r.revision,b.payload_sha256,b.bytes FROM ingest.source_report_provider_record r
      JOIN ingest.source_report_campaign_import_bytes b USING(consumer_ref,payload_sha256)
      WHERE r.consumer_ref=$1 AND r.campaign_ref=$2 AND r.kind=$3 AND r.record_key=$4",
      &[&c,&g,&kind,&key]).map_err(pg)?{
        let bytes:Vec<u8>=r.get(2);let sha:String=r.get(1);
        if hash(&bytes)!=sha{return Err("live provider payload digest mismatch".into());}
        return Ok(Some((r.get(0),sha,bytes)));
    }
    let r=tx.query_opt("SELECT b.payload_sha256,b.bytes FROM ingest.source_report_campaign_adoption a
      JOIN ingest.source_report_campaign_import_record r USING(consumer_ref,campaign_ref,manifest_ref)
      JOIN ingest.source_report_campaign_import_bytes b USING(consumer_ref,payload_sha256)
      WHERE a.consumer_ref=$1 AND a.campaign_ref=$2 AND r.kind=$3 AND r.record_key=$4",&[&c,&g,&kind,&key]).map_err(pg)?;
    if let Some(r)=r{
        let bytes:Vec<u8>=r.get(1);let sha:String=r.get(0);
        if hash(&bytes)!=sha{return Err("adopted provider payload digest mismatch".into());}
        Ok(Some((0,sha,bytes)))
    }else{Ok(None)}
}
/// Exact current key, falling back to the adopted original manifest only.
pub fn read_native_candidate_provider_record(config:&DatabaseConfig,c:&str,g:&str,kind:&str,key:&str)->Result<Option<Vec<u8>>,String>{
    scope(c,g,kind,key)?;
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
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
       JOIN ingest.source_report_campaign_import_bytes b ON b.consumer_ref=$1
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
    for r in tx.query("SELECT payload_sha256,bytes FROM ingest.source_report_campaign_import_bytes
       WHERE consumer_ref=$1 AND payload_sha256=ANY($2::text[])",&[&c,&hashes]).map_err(pg)?{
        let h:String=r.get(0);let b:Vec<u8>=r.get(1);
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
    scope(c,g,kind,key)?;
    if operation.is_empty()||bytes.len()>crate::source_report_campaign_import::IMPORT_MAX_BYTES{return Err("invalid provider payload bound".into());}
    let payload:Value=serde_json::from_slice(bytes).map_err(|e|e.to_string())?;
    let pair=payload.as_array().filter(|a|a.len()==2).ok_or("invalid provider key/value pair")?;
    if pair[0]!=serde_json::from_str::<Value>(key).map_err(|e|e.to_string())?{
        return Err("foreign provider record key".into());}
    let result=pair[1].as_object().filter(|m|m.len()==1).ok_or("invalid provider outcome")?;
    if !(result.get("Ok").is_some_and(Value::is_object)||result.get("Err").and_then(Value::as_str).is_some_and(|s|!s.is_empty())){
        return Err("invalid provider result".into());}
    let sha=hash(bytes);let size=i64::try_from(bytes.len()).map_err(|_|"provider byte count overflow")?;
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    let active=tx.query_opt("SELECT h.sequence,h.head_ref,a.expected_sequence,a.expected_head_ref
      FROM ingest.source_report_campaign_head h JOIN ingest.source_report_acquisition a USING(consumer_ref,campaign_ref)
      JOIN ingest.source_report_campaign_adoption d USING(consumer_ref,campaign_ref)
      WHERE h.consumer_ref=$1 AND h.campaign_ref=$2 AND a.operation_ref=$3
        AND a.outcome->'result' ? 'Ok' AND a.published_step_ref IS NULL FOR UPDATE OF h",
      &[&c,&g,&operation]).map_err(pg)?.ok_or("no active acquired source for provider work")?;
    if active.get::<_,i64>(0)!=active.get::<_,i64>(2)||active.get::<_,String>(1)!=active.get::<_,String>(3){
        return Err("stale source provider operation".into());}
    let old=read_on_tx(&mut tx,c,g,kind,key)?;
    if old.as_ref().is_some_and(|(_,h,b)|h==&sha&&b==bytes){
        tx.rollback().map_err(pg)?;
        return Ok(json!({"payload_sha256":sha,"exact_replay":true,"candidate_only":true}));
    }
    if old.as_ref().map(|(_,h,_)|h.as_str())!=prior_sha{return Err("provider record predecessor changed".into());}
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
    tx.execute("INSERT INTO ingest.source_report_campaign_import_bytes(consumer_ref,payload_sha256,bytes,byte_count)
      VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING",&[&c,&sha,&bytes,&size]).map_err(pg)?;
    let raw:Vec<u8>=tx.query_one("SELECT bytes FROM ingest.source_report_campaign_import_bytes WHERE consumer_ref=$1 AND payload_sha256=$2",
      &[&c,&sha]).map_err(pg)?.get(0);
    if raw!=bytes{return Err("provider payload collision".into());}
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
