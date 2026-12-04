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


/// Existing statement-language owner: the exact inverse must round-trip the
/// canonical typed encoding, not accept merely equivalent JSON.
pub fn decode_canonical_premise(bytes:&[u8])->Result<Premise,String>{
    let p:Premise=serde_json::from_slice(bytes).map_err(|e|e.to_string())?;
    p.validate()?;
    if serde_json::to_vec(&p).map_err(|e|e.to_string())?!=bytes{
        return Err("noncanonical JMD premise preimage".into());
    }
    Ok(p)
}

/// Bounded typed candidate inverse over an already validated original report.
/// This is selection against an EXISTING registered digest, not a new demand,
/// a SHA preimage attack, or a Rust implementation of JMD theorem semantics.
/// Lean remains the proof owner; only direct recorded rows are considered.
fn recover_from_report(report:&Value,q:&str,rev:u64,digest:&str)->Result<Option<Premise>,String>{
    let rows=report["statements"].as_array().ok_or("missing original report rows")?;
    if rows.len()>16384{return Err("held_jmd_inverse_row_bound".into());}
    let mut found:Option<Premise>=None;
    let mut consider=|p:Premise|->Result<(),String>{
        if p.digest()?==digest{
            if found.as_ref().is_some_and(|previous|previous!=&p){
                return Err("ambiguous canonical JMD preimage".into());
            }
            found=Some(p);
        }
        Ok(())
    };
    for r in rows{
        if r["jmd_item_property_supported"]!=true{continue;}
        let property=r["property"].as_str().ok_or("missing original property")?;
        let target=r["item_target"].as_str().ok_or("missing original item target")?;
        if !identifier(property,'P')||!identifier(target,'Q'){continue;}
        consider(Premise::ItemProperty{qid:q.into(),revision:rev,property:property.into(),target:target.into()})?;
        // Only extract candidate year coordinates from the SAME original
        // statement. Gregorian precision/rank/calendar/property validity is
        // decided by the existing Lean constructor, never paid here.
        let row=&r["statement"];
        if let (Some(start_year),Some(end_year))=(single_year(row,"P580"),single_year(row,"P582")){
            if start_year<=end_year{
                consider(Premise::QualifiedYear{qid:q.into(),revision:rev,property:property.into(),
                    target:target.into(),start_year,end_year})?;
            }
        }
    }
    Ok(found)
}

fn single_year(row:&Value,property:&str)->Option<u64>{
    let values=row["qualifiers"][property].as_array()?;
    if values.len()!=1{return None;}
    let text=values[0]["datavalue"]["value"]["time"].as_str()?;
    let rest=text.strip_prefix('+')?;
    let (year,_)=rest.split_once('-')?;
    if year.len()!=4||!year.bytes().all(|b|b.is_ascii_digit()){return None;}
    let y=year.parse::<u64>().ok()?;
    (1000..=9999).contains(&y).then_some(y)
}

struct ExactIndexedInput{
    pin:Value,
    raw:Vec<u8>,
}
struct CheckedIndexedInput{
    input:ExactIndexedInput,
    report:Value,
    report_digest:String,
}
/// Targeted generation needs the sealed original input, not the comprehensive
/// all-properties observation. The original Lean constructor still pays every
/// semantic obligation. No Rust property-check substitute.
fn load_exact_indexed_input(db:&sensiblaw_pg_source_store::DatabaseConfig,c:&str,g:&str,op:&str,q:&str,rev:u64)->Result<ExactIndexedInput,String>{
    use sensiblaw_pg_source_store::{read_indexed_jmd_entity,read_indexed_jmd_input};
    let pin=read_indexed_jmd_entity(db,c,g,op,q)?;
    if pin["revision"].as_u64()!=Some(rev){return Err("foreign sealed source revision".into());}
    let raw=read_indexed_jmd_input(db,c,q,rev)?.ok_or("missing durable JMD input")?;
    sensiblaw_wikimedia_candidate_provider::parse_exact_entity_json(q,rev,&raw).map_err(|e|format!("{e:?}"))?;
    Ok(ExactIndexedInput{pin,raw})
}
fn load_checked_indexed_input(db:&sensiblaw_pg_source_store::DatabaseConfig,c:&str,g:&str,op:&str,q:&str,rev:u64,head:&str)->Result<CheckedIndexedInput,String>{
    use sensiblaw_pg_source_store::read_indexed_jmd_replay;
    let input=load_exact_indexed_input(db,c,g,op,q,rev)?;
    let input_digest=hash(&input.raw);
    let (status,report_bytes)=read_indexed_jmd_replay(db,c,q,rev,head,&input_digest)?.ok_or("missing original all-property replay")?;
    let raw_json:Value=serde_json::from_slice(&input.raw).map_err(|e|e.to_string())?;
    let report:Value=serde_json::from_slice(&report_bytes).map_err(|e|e.to_string())?;
    let result=crate::recursive_jmd_replay::validate_report(&raw_json,&report,q,rev,&input_digest)?;
    if !matches!(status,0|3)||(status==0)!=(result["status"]=="checked"){return Err("golden runner status mismatch".into());}
    Ok(CheckedIndexedInput{input,report,report_digest:hash(&report_bytes)})
}

/// Prepare from the original registered plan, not an externally nominated
/// entity. Exact stored preimages, compatibility hydration and bounded
/// source-derived reconstruction all feed the SAME original compiler.
pub fn prepare_indexed_candidate(db:&sensiblaw_pg_source_store::DatabaseConfig,c:&str,g:&str,op:&str,work:&str,head:&str,legacy:Option<&[u8]>)->Result<(String,Value),String>{
    use sensiblaw_pg_source_store::{plan_indexed_jmd_registered_work,load_formal_proposition_preimage,retain_formal_proposition_preimage};
    if head!=GOLDEN_MINIMUM{return Err("unreviewed JMD proof-owner head; explicit repin required".into());}
    let plan=plan_indexed_jmd_registered_work(db,c,g,op,head)?;
    let jobs=plan["jobs"].as_array().ok_or("missing JMD jobs")?;
    let mut registered:Option<&Value>=None;
    for job in jobs{
        for w in job["registered_work"].as_array().ok_or("missing registered work")?{
            if w["work_ref"]==work{
                if registered.is_some_and(|previous|previous!=w){return Err("ambiguous registered work".into());}
                registered=Some(w);
            }
        }
    }
    let registered=registered.ok_or("foreign registered work")?;
    let d=&registered["demand"];
    let demand_ref=d["demand_ref"].as_str().ok_or("missing demand identity")?;
    let digest=d["statement_digest"].as_str().ok_or("missing statement digest")?;
    if registered["statement_language"]!=LANGUAGE||registered["target_prover"]!="jmd"||registered["requested_result_kind"]!="formal-proof"{
        return Err("foreign statement language or route".into());
    }
    let stored=load_formal_proposition_preimage(db,c,demand_ref,LANGUAGE,digest)?;
    let matching_jobs:Vec<&Value>=jobs.iter().filter(|j|j["registered_work"].as_array().is_some_and(|ws|ws.iter().any(|w|w==registered))).collect();
    let mut recovered_input=None;
    let (bytes,origin)=match (stored,legacy){
        (Some(b),None)=>(b,"stored"),
        (Some(b),Some(raw))=>{
            let p:Premise=serde_json::from_slice(raw).map_err(|e|e.to_string())?;
            if serde_json::to_vec(&p).map_err(|e|e.to_string())?!=b{return Err("supplied premise differs from registered preimage".into());}
            (b,"stored")
        },
        (None,Some(raw))=>{
            let p:Premise=serde_json::from_slice(raw).map_err(|e|e.to_string())?;
            let b=serde_json::to_vec(&p).map_err(|e|e.to_string())?;
            if p.digest()?!=digest{return Err("foreign supplied statement".into());}
            (b,"compatibility")
        },
        (None,None)=>{
            let ready:Vec<_>=matching_jobs.iter().filter(|j|j["phase"]=="reopen").collect();
            if ready.len()>16{return Err("held_jmd_inverse_entity_bound".into());}
            let mut found:Option<Premise>=None;
            let mut total_rows=0usize;
            for job in ready{
                let q=job["qid"].as_str().ok_or("missing original entity")?;
                let rev=job["revision"].as_u64().ok_or("missing original revision")?;
                let input=load_checked_indexed_input(db,c,g,op,q,rev,head)?;
                total_rows=total_rows.checked_add(input.report["statements"].as_array().ok_or("missing report rows")?.len()).ok_or("inverse row overflow")?;
                if total_rows>16384{return Err("held_jmd_inverse_row_bound".into());}
                if let Some(p)=recover_from_report(&input.report,q,rev,digest)?{
                    if found.as_ref().is_some_and(|previous|previous!=&p){return Err("ambiguous source-derived preimage".into());}
                    found=Some(p);
                    recovered_input=Some(input);
                }
            }
            let p=found.ok_or("held_missing_registered_statement_preimage")?;
            (serde_json::to_vec(&p).map_err(|e|e.to_string())?,"original_report")
        },
    };
    let spec=decode_canonical_premise(&bytes)?;
    if spec.digest()?!=digest{return Err("foreign registered statement".into());}
    let (q,rev,_,_)=spec.coordinates();
    if !matching_jobs.iter().any(|j|j["qid"]==q&&j["revision"].as_u64()==Some(rev)){
        return Err("no exact registered entity job".into());
    }
    let (input,report_digest)=match recovered_input{
        Some(checked)=>(checked.input,Some(checked.report_digest)),
        None=>(load_exact_indexed_input(db,c,g,op,q,rev)?,None),
    };
    let (source,mut receipt)=compile_candidate(&spec,registered,&input.raw,head)?;
    // Only compatibility hydration requires another stored byte payload.
    // A source-derived preimage is reconstructed from the retained report.
    if origin=="compatibility"{retain_formal_proposition_preimage(db,c,demand_ref,LANGUAGE,digest,&bytes)?;}
    // Revalidate the same live demand even when no preimage write is needed.
    // An absent raw-byte cache is allowed on the source-derived path.
    let live=load_formal_proposition_preimage(db,c,demand_ref,LANGUAGE,digest)?;
    if live.as_ref().is_some_and(|b|b!=&bytes){return Err("changed registered preimage".into());}
    // Reopen the exact registered nomination after generating the candidate.
    // This is preparation currentness only, never an execution/admission licence.
    let latest=plan_indexed_jmd_registered_work(db,c,g,op,head)?;
    if !latest["jobs"].as_array().is_some_and(|js|js.iter().any(|j|
        j["qid"]==q&&j["revision"].as_u64()==Some(rev)&&
        j["input_sha256"]==hash(&input.raw)&&
        j["registered_work"].as_array().is_some_and(|ws|ws.iter().any(|w|w==registered)))){
        return Err("registered candidate readset changed during preparation".into());
    }
    receipt["provider_pin"]=input.pin;
    receipt["all_property_artifact_sha256"]=json!(report_digest);
    receipt["preparation_strategy"]=json!(if origin=="original_report"{"comprehensive_inverse"}else{"targeted_exact_input"});
    receipt["comprehensive_replay_required"]=json!(origin=="original_report");
    receipt["consumer_independent_candidate_source_sha256"]=json!(hash(source.as_bytes()));
    receipt["execution_dependency_completeness_paid"]=json!(false);
    receipt["statement_preimage_reopened"]=json!(true);
    receipt["statement_preimage_origin"]=json!(origin);
    Ok((source,receipt))
}

#[cfg(test)]
mod source_derived_inverse_tests{
    use super::*;
    fn row(property:&str,target:&str,start:Option<u64>,end:Option<u64>)->Value{
        let mut qualifiers=serde_json::Map::new();
        for (p,y) in [("P580",start),("P582",end)]{
            if let Some(y)=y{qualifiers.insert(p.into(),json!([{"datavalue":{"value":{"time":format!("+{y}-01-01T00:00:00Z")}}}]));}
        }
        json!({"property":property,"item_target":target,"jmd_item_property_supported":true,
            "statement":{"qualifiers":qualifiers}})
    }
    #[test]
    fn selects_exact_existing_digest_only(){
        let p=Premise::ItemProperty{qid:"Q1".into(),revision:7,property:"P31".into(),target:"Q5".into()};
        let report=json!({"statements":[row("P31","Q6",None,None),row("P31","Q5",None,None),row("P31","Q5",None,None)]});
        assert_eq!(recover_from_report(&report,"Q1",7,&p.digest().unwrap()).unwrap(),Some(p.clone()));
        assert_eq!(recover_from_report(&report,"Q1",8,&p.digest().unwrap()).unwrap(),None);
    }
    #[test]
    fn qualified_inverse_never_crosses_rows(){
        let p=Premise::QualifiedYear{qid:"Q1".into(),revision:7,property:"P39".into(),target:"Q5".into(),start_year:2000,end_year:2001};
        let mut report=json!({"statements":[row("P39","Q5",Some(2000),None),row("P39","Q5",None,Some(2001))]});
        assert_eq!(recover_from_report(&report,"Q1",7,&p.digest().unwrap()).unwrap(),None);
        report["statements"].as_array_mut().unwrap().push(row("P39","Q5",Some(2000),Some(2001)));
        assert_eq!(recover_from_report(&report,"Q1",7,&p.digest().unwrap()).unwrap(),Some(p));
    }
}

#[cfg(test)]
mod canonical_inverse_tests{
    use super::*;
    #[test]fn exact_roundtrip_both_premise_families(){
        for p in [
            Premise::ItemProperty{qid:"Q1".into(),revision:7,property:"P31".into(),target:"Q5".into()},
            Premise::QualifiedYear{qid:"Q1".into(),revision:7,property:"P39".into(),target:"Q5".into(),start_year:2000,end_year:2001},
        ]{
            let b=serde_json::to_vec(&p).unwrap();
            assert_eq!(decode_canonical_premise(&b).unwrap(),p);
            let mut extra=b.clone();extra.push(b' ');
            assert!(decode_canonical_premise(&extra).is_err());
        }
    }
}
