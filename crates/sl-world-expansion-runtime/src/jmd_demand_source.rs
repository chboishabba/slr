//! Candidate source generation only. Original JMD constructors own the
//! mathematics; the independent referee owns verification and publication.
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use serde_json::{json,Value};

pub const LANGUAGE:&str="jmd-recorded-premise-v1";
pub const GOLDEN_MINIMUM:&str="3fd59cb6536490370b36e669236a90f1417755c4";
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub enum Premise {
 ItemProperty { qid:String,revision:u64,property:String,target:String },
 QualifiedYear { qid:String,revision:u64,property:String,target:String,start_year:u64,end_year:u64 },
}
fn identifier(s:&str,prefix:char)->bool{
 s.strip_prefix(prefix).is_some_and(|d|!d.is_empty()&&d.as_bytes()[0]!=b'0'&&d.bytes().all(|b|b.is_ascii_digit()))
}
fn hash(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
impl Premise {
 pub fn coordinates(&self)->(&str,u64,&str,&str){
  match self{
    Self::ItemProperty{qid,revision,property,target}|
    Self::QualifiedYear{qid,revision,property,target,..}=>(qid,*revision,property,target)
  }
 }
 pub fn validate(&self)->Result<(),String>{
  let(q,r,p,t)=self.coordinates();
  if !identifier(q,'Q')||!identifier(t,'Q')||!identifier(p,'P')||r==0{return Err("invalid JMD source coordinate".into());}
  if let Self::QualifiedYear{start_year,end_year,..}=self{
   if *start_year<1000||*end_year>9999||start_year>end_year{return Err("invalid exact year interval".into());}
  }
  Ok(())
 }
 pub fn digest(&self)->Result<String,String>{
  self.validate()?;
  Ok(format!("sha256:{}",hash(&serde_json::to_vec(self).map_err(|e|e.to_string())?)))
 }
}
/// Escape every quotation/backslash; reject unusual raw controls instead of
/// allowing generated syntax injection or silent source normalization.
fn literal(s:&str)->Result<String,String>{
 let mut out=String::from("\"");
 for c in s.chars(){match c{
  '"'=>out.push_str("\\\""),'\\'=>out.push_str("\\\\"),
  '\n'=>out.push_str("\\n"),'\r'=>out.push_str("\\r"),'\t'=>out.push_str("\\t"),
  c if c.is_control()=>return Err("unsupported raw control in Lean string".into()),
  c=>out.push(c)
 }}
 out.push('"');Ok(out)
}
/// Bind registered demand, input bytes, and the typed statement preimage.
pub fn compile_candidate(p:&Premise,registered:&Value,raw:&[u8],head:&str)->Result<(String,Value),String>{
 p.validate()?;let(q,r,prop,target)=p.coordinates();
 let statement=p.digest()?;
 let demand=&registered["demand"];
 if registered["target_prover"]!="jmd"||registered["statement_language"]!=LANGUAGE||
    registered["requested_result_kind"]!="formal-proof"||demand["statement_digest"]!=statement{
    return Err("registered JMD statement preimage mismatch".into());
 }
 let src=format!("wikidata:{q}:oldid:{r}");
 if !demand["source_revision_refs"].as_array().is_some_and(|a|a.iter().any(|v|v==&src)){
  return Err("registered demand lacks exact JMD source revision".into());
 }
 if head!=GOLDEN_MINIMUM{return Err("unreviewed JMD proof-owner head; explicit repin required".into());}
 if raw.len()>16*1024*1024{return Err("JMD proof source exceeds generation bound".into());}
 let raw_text=std::str::from_utf8(raw).map_err(|e|e.to_string())?;
 let parsed:Value=serde_json::from_slice(raw).map_err(|e|e.to_string())?;
 if parsed["entities"].as_object().map(|x|x.len())!=Some(1)||
    parsed["entities"][q]["id"]!=q||parsed["entities"][q]["lastrevid"].as_u64()!=Some(r){
  return Err("foreign EntityData bytes".into());
 }
 let source_sha=hash(raw);
 let q=literal(q)?;let prop=literal(prop)?;let target=literal(target)?;
 let data=literal(raw_text)?;
 let (ty,proof)=match p {
  Premise::ItemProperty{..}=>(format!("RecordedItemPremise entity {q} {prop} {target} {r}"),
    format!("recordedItemPremiseOfChecks entity {q} {prop} {target} {r} (by decide) (by decide)")),
  Premise::QualifiedYear{start_year,end_year,..}=>(format!("RecordedQualifiedYearPremise entity {q} {prop} {target} {r} {start_year} {end_year}"),
    format!("recordedQualifiedYearPremiseOfChecks entity {q} {prop} {target} {r} {start_year} {end_year} (by decide) (by decide)")),
 };
 // No native_decide, sorry, external axiom or arbitrary caller source.
 // Kernel reduction may be too expensive or unavailable; that is a hold,
 // not permission to weaken the theorem or substitute a Boolean report.
 let source=format!("import RequestProject.Slr.GwbWorldGraphProof\nopen Lean Wikidata Wikidata.Slr.GwbWorldGraph\nnamespace SlrGeneratedJmd\nset_option maxRecDepth 10000\nset_option maxHeartbeats 2000000\ndef entity : Json := (Json.parse {data}).toOption.getD Json.null\ntheorem demandPremise : {ty} :=\n  {proof}\n#print axioms demandPremise\nend SlrGeneratedJmd\n");
 let receipt=json!({"schema":"slr.jmd-demand-source-candidate.v1","registered_work":registered,
    "statement":p,"statement_digest":statement,"source_revision_ref":src,"input_sha256":source_sha,
    "golden_head":head,"lean_source_sha256":hash(source.as_bytes()),"theorem":"SlrGeneratedJmd.demandPremise",
    "candidate_only":true,"kernel_checked":false,"independent_referee_paid":false,
    "proof_payment_created":false,"article_alignment_paid":false,"world_truth_paid":false});
 Ok((source,receipt))
}

#[cfg(test)]
mod tests{
 use super::*;
 fn spec()->Premise{Premise::ItemProperty{qid:"Q1".into(),revision:7,property:"P31".into(),target:"Q5".into()}}
 #[test]fn statement_binding_and_escaping(){
  let p=spec();
  let mut registered=json!({"target_prover":"jmd","statement_language":LANGUAGE,"requested_result_kind":"formal-proof",
    "demand":{"statement_digest":p.digest().unwrap(),"source_revision_refs":["wikidata:Q1:oldid:7"]}});
  let raw=br#"{"entities":{"Q1":{"id":"Q1","lastrevid":7,"claims":{},"text":"\"\\\n"}}}"#;
  let (source,receipt)=compile_candidate(&p,&registered,raw,GOLDEN_MINIMUM).unwrap();
  assert!(source.contains("recordedItemPremiseOfChecks"));
  assert!(source.contains("by decide"));assert!(!source.contains("by native_decide"));
  assert_eq!(receipt["kernel_checked"],false);
  registered["demand"]["statement_digest"]=json!("foreign");
  assert!(compile_candidate(&p,&registered,raw,GOLDEN_MINIMUM).is_err());
 }
 #[test]fn typed_preimage_changes_digest(){
  let p=spec();let q=Premise::QualifiedYear{qid:"Q1".into(),revision:7,property:"P31".into(),target:"Q5".into(),start_year:2000,end_year:2001};
  assert_ne!(p.digest().unwrap(),q.digest().unwrap());
  assert!(serde_json::from_str::<Premise>(r#"{"kind":"item_property","qid":"Q1","revision":7,"property":"P31","target":"Q5","extra":true}"#).is_err());
 }
}
