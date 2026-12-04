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
/// Only a published, immutable provider readset can nominate an entity.
pub fn read_indexed_jmd_entity(db:&DatabaseConfig,c:&str,g:&str,op:&str,qid:&str)->Result<Value,String>{
 let key=serde_json::to_string(qid).map_err(|e|e.to_string())?;
 let mut client=connect(db)?;let mut tx=client.build_transaction().read_only(true).start().map_err(pg)?;bound(&mut tx)?;
 let row=tx.query_opt("SELECT p.payload_sha256,b.bytes FROM ingest.source_report_campaign_step_provider p
 JOIN ingest.source_report_campaign_step s USING(consumer_ref,campaign_ref,operation_ref)
 JOIN ingest.source_report_acquisition a USING(consumer_ref,campaign_ref,operation_ref)
 JOIN ingest.source_report_campaign_import_bytes b USING(consumer_ref,payload_sha256)
 WHERE p.consumer_ref=$1 AND p.campaign_ref=$2 AND p.operation_ref=$3 AND p.kind='entity'
 AND p.record_key=$4 AND a.published_step_ref=s.step_ref AND b.byte_count<=$5",
 &[&c,&g,&op,&key,&(CAP as i64)]).map_err(pg)?.ok_or("no sealed entity provider record")?;
 let digest:String=row.get(0);let raw:Vec<u8>=row.get(1);
 if hash(&raw)!=digest{return Err("sealed entity digest mismatch".into());}
 let pin=decode_entity_pin(&raw,qid,&digest)?;
 tx.rollback().map_err(pg)?;Ok(pin)
}
fn decode_entity_pin(raw:&[u8],qid:&str,digest:&str)->Result<Value,String>{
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
fn read_bytes(tx:&mut Transaction<'_>,c:&str,h:&str)->Result<Vec<u8>,String>{
 if !hex(h,64){return Err("invalid checkpoint digest".into());}
 let b:Vec<u8>=tx.query_one("SELECT bytes FROM ingest.source_report_campaign_import_bytes WHERE consumer_ref=$1 AND payload_sha256=$2 AND byte_count<=$3",&[&c,&h,&(CAP as i64)]).map_err(pg)?.get(0);
 if hash(&b)!=h{return Err("checkpoint digest mismatch".into());}Ok(b)
}
fn put_bytes(tx:&mut Transaction<'_>,c:&str,b:&[u8])->Result<String,String>{
 if b.len()>CAP{return Err("JMD byte cap exceeded".into());}
 let h=hash(b);tx.execute("INSERT INTO ingest.source_report_campaign_import_bytes(consumer_ref,payload_sha256,bytes,byte_count) VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING",&[&c,&h,&b,&(b.len() as i64)]).map_err(pg)?;
 if read_bytes(tx,c,&h)?!=b{return Err("checkpoint byte collision".into());}Ok(h)
}
pub fn read_indexed_jmd_input(db:&DatabaseConfig,c:&str,q:&str,rev:u64)->Result<Option<Vec<u8>>,String>{
 let mut client=connect(db)?;let mut tx=client.build_transaction().read_only(true).start().map_err(pg)?;bound(&mut tx)?;
 let rev=rev.to_string();
 let out=match tx.query_opt("SELECT input_sha256 FROM execution.slr_jmd_indexed_input WHERE consumer_ref=$1 AND qid=$2 AND revision=$3",&[&c,&q,&rev]).map_err(pg)?{
 Some(r)=>Some(read_bytes(&mut tx,c,&r.get::<_,String>(0))?),None=>None};
 tx.rollback().map_err(pg)?;Ok(out)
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
 if !hex(head,40)||!hex(digest,64){return Err("invalid replay coordinate".into());}
 let mut client=connect(db)?;let mut tx=client.build_transaction().read_only(true).start().map_err(pg)?;bound(&mut tx)?;
 let rev=rev.to_string();
 let out=match tx.query_opt("SELECT exit_code,artifact_sha256 FROM execution.slr_jmd_indexed_replay WHERE consumer_ref=$1 AND qid=$2 AND revision=$3 AND golden_head=$4 AND input_sha256=$5",&[&c,&q,&rev,&head,&digest]).map_err(pg)?{
 Some(r)=>Some((r.get(0),read_bytes(&mut tx,c,&r.get::<_,String>(1))?)),None=>None};
 tx.rollback().map_err(pg)?;Ok(out)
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

#[cfg(test)]
mod tests{
 use super::*;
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
