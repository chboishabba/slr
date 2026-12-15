//! Candidate source generation only. Original JMD constructors own the
//! mathematics; the independent referee owns verification and publication.
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use serde_json::{json,Value};

pub const LANGUAGE:&str="jmd-recorded-premise-v1";
pub const GOLDEN_MINIMUM:&str="3fd59cb6536490370b36e669236a90f1417755c4";
pub const GOLDEN_SHARED_IMPORT:&str="a475ce57cab069f624d07d9f6cf4ef07bfd71d2b";
fn supported_head(head:&str)->bool{head==GOLDEN_MINIMUM||head==GOLDEN_SHARED_IMPORT}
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
 if !supported_head(head){return Err("unreviewed JMD proof-owner head; explicit repin required".into());}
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
    let requested=std::collections::HashSet::from([digest.to_owned()]);
    Ok(recover_report_batch(report,q,rev,&requested)?.remove(digest))
}

/// One traversal of the original candidate factors for a retained set of
/// requested exact digests. This does not invent propositions or pay proofs.
fn recover_report_batch(report:&Value,q:&str,rev:u64,requested:&std::collections::HashSet<String>)
    ->Result<std::collections::HashMap<String,Premise>,String>{
    let rows=report["statements"].as_array().ok_or("missing original report rows")?;
    if rows.len()>16384{return Err("held_jmd_inverse_row_bound".into());}
    let mut found=std::collections::HashMap::new();
    let mut consider=|p:Premise|->Result<(),String>{
        let digest=p.digest()?;
        if requested.contains(&digest){
            if found.get(&digest).is_some_and(|previous|previous!=&p){
                return Err("ambiguous canonical JMD preimage".into());
            }
            found.insert(digest,p);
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
    use sensiblaw_pg_source_store::{read_indexed_jmd_entity_revision,read_indexed_jmd_input};
    let pin=read_indexed_jmd_entity_revision(db,c,g,op,q,rev)?;
    if pin["revision"].as_u64()!=Some(rev){return Err("foreign sealed source revision".into());}
    let raw=read_indexed_jmd_input(db,c,q,rev)?.ok_or("missing durable JMD input")?;
    sensiblaw_wikimedia_candidate_provider::parse_exact_entity_json(q,rev,&raw).map_err(|e|format!("{e:?}"))?;
    Ok(ExactIndexedInput{pin,raw})
}
fn load_checked_indexed_input(db:&sensiblaw_pg_source_store::DatabaseConfig,c:&str,g:&str,op:&str,q:&str,rev:u64,head:&str)->Result<CheckedIndexedInput,String>{
    let input=load_exact_indexed_input(db,c,g,op,q,rev)?;
    let (report,report_digest)=reopen_checked_report(db,c,q,rev,head,&input)?
        .ok_or("missing original all-property replay")?;
    Ok(CheckedIndexedInput{input,report,report_digest})
}

fn reopen_checked_report(db:&sensiblaw_pg_source_store::DatabaseConfig,c:&str,q:&str,rev:u64,head:&str,input:&ExactIndexedInput)
    ->Result<Option<(Value,String)>,String>{
    use sensiblaw_pg_source_store::read_indexed_jmd_replay;
    let input_digest=hash(&input.raw);
    let Some((status,report_bytes))=read_indexed_jmd_replay(db,c,q,rev,head,&input_digest)? else{return Ok(None);};
    let raw_json:Value=serde_json::from_slice(&input.raw).map_err(|e|e.to_string())?;
    let report:Value=serde_json::from_slice(&report_bytes).map_err(|e|e.to_string())?;
    let result=crate::recursive_jmd_replay::validate_report(&raw_json,&report,q,rev,&input_digest)?;
    if !matches!(status,0|3)||(status==0)!=(result["status"]=="checked"){return Err("golden runner status mismatch".into());}
    Ok(Some((report,hash(&report_bytes))))
}

/// The inverse searches every compatible ready entity, including absence of a
/// report. Reopen exactly this projection, not unrelated work or the whole plan.
/// A newly ready entity can change uniqueness even if the chosen report did not.
fn inverse_discovery_readset(plan:&Value,registered:&Value)->Result<Value,String>{
    let mut rows=std::collections::BTreeMap::new();
    for job in plan["jobs"].as_array().ok_or("missing indexed jobs")?{
        if !job["registered_work"].as_array().ok_or("missing registered work")?
            .iter().any(|w|w==registered){continue;}
        let q=job["qid"].as_str().ok_or("missing discovery qid")?;
        let rev=job["revision"].as_u64().ok_or("missing discovery revision")?;
        let row=json!({"qid":q,"revision":rev,"phase":job["phase"],
            "input_sha256":job["input_sha256"],"artifact_sha256":job["artifact_sha256"],
            "exit_code":job["exit_code"]});
        if rows.insert((q.to_owned(),rev),row).is_some(){return Err("duplicate discovery entity".into());}
    }
    Ok(json!(rows.into_values().collect::<Vec<_>>()))
}

/// Mathematical candidate identity excludes consumer scope and preparation
/// strategy. Exact source bytes and the actual emitted module are mandatory;
/// theorem identity is fine-grained inside a shared module. This is not an
/// execution cache key: toolchain, transitive imports and referee remain unpaid.
fn bind_candidate_product(receipt:&mut Value)->Result<(),String>{
    let mut fields=serde_json::Map::new();
    for k in ["golden_head","source_revision_ref","input_sha256","lean_source_sha256","statement_digest","theorem"]{
        let value=receipt[k].as_str().filter(|s|!s.is_empty()).ok_or("missing candidate product coordinate")?;
        fields.insert(k.into(),json!(value));
    }
    let preimage=json!({"schema":"slr.jmd-mathematical-candidate-product.v1","coordinates":fields});
    receipt["mathematical_candidate_product_sha256"]=json!(hash(&serde_json::to_vec(&preimage).map_err(|e|e.to_string())?));
    receipt["mathematical_candidate_product_preimage"]=preimage;
    Ok(())
}

/// Prepare from the original registered plan, not an externally nominated
/// entity. Exact stored preimages, compatibility hydration and bounded
/// source-derived reconstruction all feed the SAME original compiler.
pub fn prepare_indexed_candidate(db:&sensiblaw_pg_source_store::DatabaseConfig,c:&str,g:&str,op:&str,work:&str,head:&str,legacy:Option<&[u8]>)->Result<(String,Value),String>{
    use sensiblaw_pg_source_store::{plan_indexed_jmd_registered_work,load_formal_proposition_preimage,retain_formal_proposition_preimage};
    if !supported_head(head){return Err("unreviewed JMD proof-owner head; explicit repin required".into());}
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
    let discovery=if stored.is_none()&&legacy.is_none(){Some(inverse_discovery_readset(&plan,registered)?)}else{None};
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
    // Presence and absence are preparation dependencies, not theorem inputs.
    // Compatibility deliberately hydrated the cache; other paths retain the
    // observation made before generation.
    let expected_live=if origin=="stored"||origin=="compatibility"{Some(bytes.as_slice())}else{None};
    if live.as_deref()!=expected_live{return Err("changed registered preimage".into());}
    // Reopen the exact registered nomination after generating the candidate.
    // This is preparation currentness only, never an execution/admission licence.
    let latest=plan_indexed_jmd_registered_work(db,c,g,op,head)?;
    if !latest["jobs"].as_array().is_some_and(|js|js.iter().any(|j|
        j["qid"]==q&&j["revision"].as_u64()==Some(rev)&&
        j["input_sha256"]==hash(&input.raw)&&
        j["phase"]!="held_missing_sealed_entity"&&
        report_digest.as_ref().map_or(true,|h|j["artifact_sha256"]==h.as_str())&&
        j["registered_work"].as_array().is_some_and(|ws|ws.iter().any(|w|w==registered)))){
        return Err("registered candidate readset changed during preparation".into());
    }
    if let Some(before)=&discovery{
        if &inverse_discovery_readset(&latest,registered)?!=before{return Err("registered inverse discovery readset changed".into());}
    }
    if sensiblaw_pg_source_store::read_indexed_jmd_entity_revision(db,c,g,op,q,rev)?!=input.pin{
        return Err("registered provider pin changed".into());
    }
    receipt["preparation_dependency_readset"]=json!({
        "schema":"slr.jmd-preparation-readset.v1",
        "stored_preimage_present":expected_live.is_some(),
        "inverse_discovery":discovery,
        "scope_and_nomination_retained_in_registered_work":true,
        "atomic_snapshot":false,"execution_dependency_completeness_paid":false
    });
    bind_candidate_product(&mut receipt)?;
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

/// One candidate module for one exact entity. Original JMD checks remain
/// proof-relevant; the shared importer binding is definitional, not a
/// claim that the kernel memoizes reductions. No authority is granted here.
const SHARED_OPEN:&str="open Lean Wikidata Wikidata.Slr.GwbWorldGraph\nnamespace SlrGeneratedJmd\nset_option maxRecDepth 10000\nset_option maxHeartbeats 2000000\n";
const SHARED_END:&str="end SlrGeneratedJmd\n";
const ORIGINAL_IMPORT:&str="import RequestProject.Slr.GwbWorldGraphProof\n";

fn shared_base_body(q:&str,rev:u64,raw:&[u8])->Result<String,String>{
    if !identifier(q,'Q')||rev==0||raw.len()>16*1024*1024{
        return Err("invalid shared module input".into());
    }
    let data=literal(std::str::from_utf8(raw).map_err(|e|e.to_string())?)?;
    let subject=literal(q)?;
    Ok(format!("def entity : Json := (Json.parse {data}).toOption.getD Json.null\ndef sharedQidGuard : Bool := jsonEntityMatchesQid {subject} entity\ndef sharedKb := pkbFromImportedEntities (Cli.entitiesOfJson entity)\ntheorem sharedRevision : exactEntityRevision entity {subject} {rev} = true := by decide\n"))
}

struct SharedDeclaration{
    property_id:String,
    property_body:String,
    theorem_name:String,
    theorem_body:String,
    theorem_type:String,
}
fn shared_declaration(q:&str,rev:u64,digest:&str,p:&Premise)->Result<SharedDeclaration,String>{
    let (pq,pr,prop,target)=p.coordinates();
    if pq!=q||pr!=rev||p.digest()?!=digest{return Err("foreign shared module premise".into());}
    let property_id=format!("propertyCheck_{prop}_{target}");
    let subject=literal(q)?;let prop=literal(prop)?;let target=literal(target)?;
    let property_body=format!("theorem {property_id} : (importedEntityPropertyProof? sharedQidGuard sharedKb {subject} {prop} {target}).isSome = true := by decide\n");
    let name=format!("demand_{}",digest.strip_prefix("sha256:").ok_or("foreign digest")?);
    let (ty,proof)=match p{
        Premise::ItemProperty{..}=>(format!("RecordedItemPremise entity {subject} {prop} {target} {rev}"),
            format!("recordedItemPremiseOfSharedChecks entity {subject} {prop} {target} {rev} sharedQidGuard sharedKb rfl rfl sharedRevision {property_id}")),
        Premise::QualifiedYear{start_year,end_year,..}=>(format!("RecordedQualifiedYearPremise entity {subject} {prop} {target} {rev} {start_year} {end_year}"),
            format!("recordedQualifiedYearPremiseOfSharedChecks entity {subject} {prop} {target} {rev} {start_year} {end_year} sharedQidGuard sharedKb rfl rfl sharedRevision {property_id} (by decide)")),
    };
    Ok(SharedDeclaration{property_id,property_body,theorem_name:format!("SlrGeneratedJmd.{name}"),
        theorem_body:format!("theorem {name} : {ty} :=\n  {proof}\n#print axioms {name}\n"),theorem_type:ty})
}

/// Historical v2 artifact, unchanged theorem bodies and names.
fn compile_shared_module(q:&str,rev:u64,raw:&[u8],
    premises:&std::collections::BTreeMap<String,(Premise,Value)>)
    ->Result<String,String>{
    use std::collections::BTreeSet;
    if premises.is_empty(){return Err("empty shared module".into());}
    let mut out=format!("{ORIGINAL_IMPORT}{SHARED_OPEN}{}",shared_base_body(q,rev,raw)?);
    let mut properties=BTreeSet::new();
    for (digest,(p,_)) in premises{
        let part=shared_declaration(q,rev,digest,p)?;
        if properties.insert(part.property_id){out.push_str(&part.property_body);}
        out.push_str(&part.theorem_body);
    }
    out.push_str(SHARED_END);
    if out.len()>64*1024*1024{return Err("held_shared_module_bound".into());}
    Ok(out)
}

type SourceProducts=std::collections::BTreeMap<String,String>;

/// Exact source-unit DAG, not checked declaration identity. Import names
/// include the complete source digest of their parent. All modules live in
/// one exact entity closure; never import unrelated entity closures together
/// (they deliberately preserve the original namespace and theorem names).
fn compile_factored_modules(q:&str,rev:u64,raw:&[u8],head:&str,
    premises:&std::collections::BTreeMap<String,(Premise,Value)>)
    ->Result<(SourceProducts,Value),String>{
    use std::collections::BTreeMap;
    if head!=GOLDEN_SHARED_IMPORT||premises.is_empty(){return Err("unsupported factored module owner".into());}
    let mut sources=SourceProducts::new();
    let mut nodes=BTreeMap::<String,Value>::new();
    let mut order=Vec::<String>::new();
    let mut total=0usize;
    let mut add=|source:String,kind:&str,requires:Vec<String>,theorem:Option<&str>|->Result<String,String>{
        let h=hash(source.as_bytes());
        let node=json!({"module":format!("Jmd_{h}"),"source_sha256":h,"kind":kind,
            "requires":requires,"theorem":theorem,"kernel_checked":false});
        if let Some(old)=sources.get(&h){
            if old!=&source||nodes.get(&h)!=Some(&node){return Err("conflicting source unit".into());}
        }else{
            total=total.checked_add(source.len()).ok_or("source unit byte overflow")?;
            if total>64*1024*1024{return Err("held_factored_module_bound".into());}
            sources.insert(h.clone(),source);
            nodes.insert(h.clone(),node);
            order.push(h.clone());
        }
        Ok(h)
    };
    // Bind exact owner pin in the source, including when the body is unchanged.
    let base=add(format!("{ORIGINAL_IMPORT}-- original owner {head}\n{SHARED_OPEN}{}{SHARED_END}",
        shared_base_body(q,rev,raw)?),"shared_import",vec![],Some("SlrGeneratedJmd.sharedRevision"))?;
    let mut leaves=BTreeMap::new();
    for (digest,(p,_)) in premises{
        let part=shared_declaration(q,rev,digest,p)?;
        let property_name=format!("SlrGeneratedJmd.{}",part.property_id);
        let prop=add(format!("import Jmd_{base}\n{SHARED_OPEN}{}#print axioms {} \n{SHARED_END}",
            part.property_body,part.property_id),"property",vec![base.clone()],Some(&property_name))?;
        let leaf=add(format!("import Jmd_{prop}\n{SHARED_OPEN}{}{SHARED_END}",part.theorem_body),
            "premise",vec![prop],Some(&part.theorem_name))?;
        leaves.insert(digest.clone(),json!({"source_sha256":leaf,"theorem":part.theorem_name}));
    }
    Ok((sources,json!({"schema":"slr.jmd-factored-source-dag.v1","base":base,"nodes":nodes,
        "topological_order":order,"statement_leaves":leaves,
        "generated_source_bytes":total,"checked_declaration_identity_paid":false,
        "execution_environment_bound":false,"kernel_checked":false})))
}

#[cfg(test)]
#[test]
fn shared_module_keeps_distinct_theorems_and_one_property_check(){
    use std::collections::BTreeMap;
    let p=Premise::ItemProperty{qid:"Q1".into(),revision:7,property:"P31".into(),target:"Q5".into()};
    let y=Premise::QualifiedYear{qid:"Q1".into(),revision:7,property:"P31".into(),target:"Q5".into(),start_year:2000,end_year:2001};
    let ps=BTreeMap::from([(p.digest().unwrap(),(p,Value::Null)),(y.digest().unwrap(),(y,Value::Null))]);
    let source=compile_shared_module("Q1",7,br#"{"entities":{"Q1":{"id":"Q1","lastrevid":7}}}"#,&ps).unwrap();
    assert_eq!(source.matches("Json.parse").count(),1);
    assert_eq!(source.matches("theorem propertyCheck_").count(),1);
    assert_eq!(source.matches("theorem demand_").count(),2);
    assert!(source.contains("recordedQualifiedYearPremiseOfSharedChecks"));
    assert!(!source.contains("native_decide"));
}

/// Prepare an explicitly bounded fibre of registered work on one sealed
/// entity. Common input, optional report traversal and identical generated
/// source products are factored; per-work receipts are not merged.
/// A held missing preimage remains a residual. No acquisition or proof payment.
pub fn prepare_indexed_entity_batch(db:&sensiblaw_pg_source_store::DatabaseConfig,
    c:&str,g:&str,op:&str,q:&str,rev:u64,head:&str,works:&[String])
    ->Result<(std::collections::BTreeMap<String,String>,Value),String>{
    prepare_indexed_entity_batch_mode(db,c,g,op,q,rev,head,works,false)
}

/// Same registered producer and readset, opt-in module-granular artifacts.
pub fn prepare_indexed_entity_batch_factored(db:&sensiblaw_pg_source_store::DatabaseConfig,
    c:&str,g:&str,op:&str,q:&str,rev:u64,head:&str,works:&[String])
    ->Result<(std::collections::BTreeMap<String,String>,Value),String>{
    prepare_indexed_entity_batch_mode(db,c,g,op,q,rev,head,works,true)
}
fn prepare_indexed_entity_batch_mode(db:&sensiblaw_pg_source_store::DatabaseConfig,
    c:&str,g:&str,op:&str,q:&str,rev:u64,head:&str,works:&[String],factored:bool)
    ->Result<(std::collections::BTreeMap<String,String>,Value),String>{
    use std::collections::{BTreeMap,HashSet};
    use sensiblaw_pg_source_store::{read_indexed_jmd_preparation_snapshot,indexed_jmd_preparation_matches};
    if !supported_head(head)||!identifier(q,'Q')||rev==0||(factored&&head!=GOLDEN_SHARED_IMPORT){
        return Err("invalid exact entity batch".into());
    }
    let snapshot=read_indexed_jmd_preparation_snapshot(db,c,g,op,q,rev,head,works)?;
    sensiblaw_wikimedia_candidate_provider::parse_exact_entity_json(q,rev,&snapshot.raw).map_err(|e|format!("{e:?}"))?;
    let input=ExactIndexedInput{pin:snapshot.pin.clone(),raw:snapshot.raw.clone()};
    let input_digest=hash(&input.raw);
    let selected=&snapshot.selected;
    let mut preimages=BTreeMap::<String,Option<Premise>>::new();
    let mut missing=HashSet::new();
    for w in selected.values(){
        let d=&w["demand"];
        let id=d["demand_ref"].as_str().ok_or("missing demand identity")?;
        let digest=d["statement_digest"].as_str().ok_or("missing statement digest")?;
        if preimages.contains_key(id){continue;}
        let p=snapshot.preimages.get(id).ok_or("missing snapshot preimage")?.as_deref()
            .map(decode_canonical_premise).transpose()?;
        if p.is_none(){missing.insert(digest.to_owned());}
        preimages.insert(id.to_owned(),p);
    }
    let demand_reads=preimages.len();
    let report_observed=snapshot.report_observed;
    let mut recovered=std::collections::HashMap::new();
    let mut report_digest=None;
    let mut report_rows=0usize;
    if let Some((status,report_bytes))=&snapshot.report{
        let raw_json:Value=serde_json::from_slice(&input.raw).map_err(|e|e.to_string())?;
        let report:Value=serde_json::from_slice(report_bytes).map_err(|e|e.to_string())?;
        let result=crate::recursive_jmd_replay::validate_report(&raw_json,&report,q,rev,&input_digest)?;
        if !matches!(*status,0|3)||(*status==0)!=(result["status"]=="checked"){return Err("golden runner status mismatch".into());}
        report_rows=report["statements"].as_array().ok_or("missing original rows")?.len();
        recovered=recover_report_batch(&report,q,rev,&missing)?;
        report_digest=Some(hash(report_bytes));
    }
    let shared_import=head==GOLDEN_SHARED_IMPORT;
    let mut sources=BTreeMap::<String,String>::new();
    let mut compiled=BTreeMap::<String,(Premise,Value)>::new();
    let mut receipts=BTreeMap::<String,Value>::new();
    let mut total_bytes=0usize;
    for (id,w) in selected{
        let d=&w["demand"];
        let demand=d["demand_ref"].as_str().ok_or("missing demand identity")?;
        let digest=d["statement_digest"].as_str().ok_or("missing statement digest")?;
        let stored=preimages.get(demand).ok_or("missing batch preimage lookup")?.as_ref();
        let (p,origin)=match stored{
            Some(p)=>(p,"stored"),
            None=>match recovered.get(digest){
                Some(p)=>(p,"original_report"),
                None=>{
                    receipts.insert(id.clone(),json!({"status":"held_missing_registered_statement_preimage",
                        "registered_work":w,"proof_payment_created":false}));continue;
                }
            }
        };
        if p.digest()?!=digest{return Err("foreign batch statement digest".into());}
        let (pq,pr,_,_)=p.coordinates();
        if pq!=q||pr!=rev{
            receipts.insert(id.clone(),json!({"status":"held_other_exact_source_coordinate",
                "registered_work":w,"proof_payment_created":false}));continue;
        }
        let source_ref=format!("wikidata:{q}:oldid:{rev}");
        if !d["source_revision_refs"].as_array().is_some_and(|a|a.iter().any(|x|x==&source_ref)){
            return Err("batch demand lacks exact source revision".into());
        }
        let mut receipt=if let Some((prior,r))=compiled.get(digest){
            if prior!=p{return Err("conflicting canonical premise for shared product".into());}
            r.clone()
        }else{
            let (source,r)=compile_candidate(p,w,&input.raw,head)?;
            let h=hash(source.as_bytes());
            if shared_import {
                // Per-premise candidate validation above retains the original digest/route checks.
                // Do not retain its repeated source; the common module is emitted below.
            }else if let Some(old)=sources.get(&h){
                if old!=&source{return Err("conflicting generated source product".into());}
            }else{
                total_bytes=total_bytes.checked_add(source.len()).ok_or("candidate byte overflow")?;
                if total_bytes>64*1024*1024{return Err("held_batch_generated_source_bound".into());}
                sources.insert(h,source);
            }
            compiled.insert(digest.to_owned(),(p.clone(),r.clone()));
            r
        };
        receipt["registered_work"]=w.clone();
        receipt["provider_pin"]=input.pin.clone();
        receipt["all_property_artifact_sha256"]=if origin=="original_report"{json!(report_digest)}else{Value::Null};
        receipt["statement_preimage_origin"]=json!(origin);
        receipt["statement_preimage_reopened"]=json!(true);
        receipt["preparation_strategy"]=json!(if origin=="original_report"{"comprehensive_inverse"}else{"targeted_exact_input"});
        receipt["comprehensive_replay_required"]=json!(origin=="original_report");
        receipt["consumer_independent_candidate_source_sha256"]=receipt["lean_source_sha256"].clone();
        receipt["execution_dependency_completeness_paid"]=json!(false);
        receipts.insert(id.clone(),json!({"status":"candidate_source_prepared","receipt":receipt}));
    }
    let mut source_dag=Value::Null;
    if factored&&!compiled.is_empty(){
        let (units,dag)=compile_factored_modules(q,rev,&input.raw,head,&compiled)?;
        total_bytes=units.values().map(String::len).sum();
        for w in receipts.values_mut(){
            if w["status"]!="candidate_source_prepared"{continue;}
            let r=&mut w["receipt"];
            let digest=r["statement_digest"].as_str().ok_or("missing factored statement digest")?;
            let leaf=&dag["statement_leaves"][digest];
            let h=leaf["source_sha256"].as_str().ok_or("missing factored leaf")?;
            r["schema"]=json!("slr.jmd-demand-source-candidate.v3");
            r["theorem"]=leaf["theorem"].clone();
            r["lean_source_sha256"]=json!(h);
            r["consumer_independent_candidate_source_sha256"]=json!(h);
            r["shared_import_candidate"]=json!(true);
            r["source_dependency_dag_required"]=json!(true);
        }
        sources=units;source_dag=dag;
    }else if shared_import&&!compiled.is_empty(){
        let source=compile_shared_module(q,rev,&input.raw,&compiled)?;
        let h=hash(source.as_bytes());
        total_bytes=source.len();
        for w in receipts.values_mut(){
            if w["status"]!="candidate_source_prepared"{continue;}
            let r=&mut w["receipt"];
            let digest=r["statement_digest"].as_str().ok_or("missing shared statement digest")?;
            let name=format!("SlrGeneratedJmd.demand_{}",digest.strip_prefix("sha256:").ok_or("foreign statement digest")?);
            r["schema"]=json!("slr.jmd-demand-source-candidate.v2");
            r["theorem"]=json!(name);
            r["lean_source_sha256"]=json!(h);
            r["consumer_independent_candidate_source_sha256"]=json!(h);
            r["shared_import_candidate"]=json!(true);
        }
        sources.insert(h,source);
    }
    for work in receipts.values_mut(){
        if work["status"]=="candidate_source_prepared"{bind_candidate_product(&mut work["receipt"])?;}
    }
    // Reopen in a second coherent snapshot after generation. No transaction
    // spans source generation or a later external kernel invocation.
    let latest=read_indexed_jmd_preparation_snapshot(db,c,g,op,q,rev,head,works)?;
    if !indexed_jmd_preparation_matches(&snapshot,&latest){
        return Err("batch registered preparation readset changed".into());
    }
    let recheck_reads=latest.preimages.len();
    let preimage_presence: BTreeMap<_,_>=preimages.iter().map(|(id,p)|(id,p.is_some())).collect();
    let work_readsets=snapshot.work_readset_sha256s()?;
    let preparation_readset=json!({"schema":"slr.jmd-preparation-readset.v1",
        "work_snapshot_sha256":work_readsets,
        "snapshot_sha256":snapshot.readset_sha256()?,
        "stored_preimage_presence_by_demand":preimage_presence,
        "report_observed":report_observed,"report_sha256":report_digest,
        "scope_and_nominations_retained_in_work_receipts":true,
        "atomic_snapshot":true,"atomic_publication":false,"execution_dependency_completeness_paid":false});
    let manifest=json!({"schema":if factored{"slr.jmd-entity-candidate-batch.v3"}else if shared_import{"slr.jmd-entity-candidate-batch.v2"}else{"slr.jmd-entity-candidate-batch.v1"},"shared_import_candidate":shared_import,
        "factored_source_dag":source_dag,"consumer_ref":c,
        "campaign_ref":g,"operation_ref":op,"qid":q,"revision":rev,"golden_head":head,
        "input_sha256":input_digest,"provider_pin":input.pin,
        "all_property_artifact_sha256":report_digest,"report_rows_traversed_for_inverse":report_rows,
        "distinct_demand_preimage_lookups":demand_reads,"distinct_demand_preimage_rechecks":recheck_reads,
        "preparation_dependency_readset":preparation_readset,"requested_work_count":works.len(),
        "generated_source_product_count":sources.len(),"generated_source_bytes":total_bytes,
        "source_product_sha256":sources.keys().collect::<Vec<_>>(),"work_receipts":receipts,
        "candidate_only":true,"kernel_checked":false,"proof_payment_created":false,
        "execution_dependency_completeness_paid":false,"formal_frontier_closed":false});
    Ok((sources,manifest))
}

/// Reopen the selected preparation projection after external execution.
/// Observation only: no admission or historical theorem invalidation.
pub fn reopen_factored_preparation(db:&sensiblaw_pg_source_store::DatabaseConfig,
    manifest:&Value)->Result<Value,String>{
    let field=|k:&str|manifest[k].as_str().filter(|v|!v.is_empty()).ok_or("missing preparation coordinate");
    if manifest["schema"]!="slr.jmd-entity-candidate-batch.v3"{
        return Err("unsupported preparation manifest".into());
    }
    let works=manifest["work_receipts"].as_object().ok_or("missing work receipts")?
        .keys().cloned().collect::<Vec<_>>();
    let expected=manifest["preparation_dependency_readset"]["snapshot_sha256"].as_str()
        .ok_or("missing sealed preparation digest")?;
    let rev=manifest["revision"].as_u64().ok_or("missing revision")?;
    let snapshot=sensiblaw_pg_source_store::read_indexed_jmd_preparation_snapshot(
        db,field("consumer_ref")?,field("campaign_ref")?,field("operation_ref")?,
        field("qid")?,rev,field("golden_head")?,&works)?;
    let observed=snapshot.readset_sha256()?;
    Ok(json!({"schema":"slr.jmd-post-execution-currentness.v1",
        "status":if expected==observed{"preparation_current_at_reopen"}else{"held_changed_preparation"},
        "expected_snapshot_sha256":expected,"observed_snapshot_sha256":observed,
        "atomic_observation":true,"atomic_with_admission":false,
        "execution_dependency_completeness_paid":false,"proof_payment_created":false}))
}

fn declaration_observer_source(h:&str,name:&str,ty:&str,opens:&str)->String{
    format!("import Jmd_{h}\nimport Lean.Util.CollectAxioms\nimport Lean.Util.Path\nopen Lean {opens}\nexample : {ty} := {name}\nrun_cmd do\n  let env ← getEnv\n  let name := `{name}\n  match env.checked.get.find? name with\n  | some (.thmInfo info) =>\n    let axioms ← Lean.collectAxioms name\n    let imported ← env.header.moduleNames.mapM fun moduleName => do\n      let path ← Lean.findOLean moduleName\n      let canonical ← IO.FS.realPath path\n      pure (Json.mkObj [(\"module\", toJson moduleName.toString), (\"path\", toJson canonical.toString)])\n    let result := Json.mkObj [\n      (\"schema\", toJson (\"slr.jmd-elaborated-theorem.v2\" : String)),\n      (\"declaration\", toJson name.toString),\n      (\"level_params\", toJson (info.levelParams.map Name.toString)),\n      (\"type_expr_repr\", toJson (reprStr info.type)),\n      (\"proof_expr_repr\", toJson (reprStr info.value)),\n      (\"axioms\", toJson (axioms.map Name.toString)),\n      (\"imported_modules\", toJson (env.header.moduleNames.map Name.toString)),\n      (\"resolved_imports\", toJson imported)]\n    logInfo m!\"SLR_JMD_ELABORATED_THEOREM {{result.compress}}\"\n  | _ => throwError \"expected theorem not found\"\n#print axioms {name}\n")
}

/// Instantiate the original GwbGoldenStatement environment-observation
/// pattern for exact registered premise leaves. Type ascription elaborates
/// the expected original proposition in the imported environment.
/// This producer-side observer is NOT independent referee authority.
pub fn factored_declaration_observers(manifest:&Value)
    ->Result<std::collections::BTreeMap<String,(String,String)>,String>{
    use std::collections::BTreeMap;
    if manifest["schema"]=="slr.jmd-gwb-office-candidate-batch.v1"{
        let dag=&manifest["factored_source_dag"];
        let mut result=BTreeMap::new();
        for (h,leaf) in manifest["pair_leaves"].as_object().ok_or("missing GWB declaration leaves")?{
            let name=leaf["theorem"].as_str().ok_or("missing GWB declaration")?;
            let ty=leaf["expected_lean_type"].as_str().ok_or("missing GWB proposition")?;
            if h.len()!=64||!h.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))
                ||dag["nodes"][h]["kind"]!="premise"||dag["nodes"][h]["theorem"]!=name{
                return Err("foreign GWB observer coordinate".into());}
            let source=declaration_observer_source(h,name,ty,"Wikidata.Slr.GwbMultilingualOffice Wikidata.Slr.WorldSemanticFibre SlrGeneratedGwbOffice");
            result.insert(h.clone(),(source,name.to_owned()));
        }
        let expected=if manifest["gwb_execution_cut"]==true{
            dag["nodes"].as_object().ok_or("missing GWB source DAG")?.values().filter(|n|n["kind"]=="premise").count()
        }else{6};
        if expected==0||expected>6||result.len()!=expected{return Err("incomplete GWB declaration observers".into());}
        return Ok(result);
    }
    if manifest["schema"]!="slr.jmd-entity-candidate-batch.v3"{
        return Err("foreign declaration observation manifest".into());
    }
    let q=manifest["qid"].as_str().ok_or("missing entity")?;
    let rev=manifest["revision"].as_u64().ok_or("missing revision")?;
    let dag=&manifest["factored_source_dag"];
    let mut result=BTreeMap::new();
    for work in manifest["work_receipts"].as_object().ok_or("missing work receipts")?.values(){
        if work["status"]!="candidate_source_prepared"{continue;}
        let r=&work["receipt"];
        let p:Premise=serde_json::from_value(r["statement"].clone()).map_err(|e|e.to_string())?;
        let digest=p.digest()?;
        let part=shared_declaration(q,rev,&digest,&p)?;
        let h=r["lean_source_sha256"].as_str().ok_or("missing premise leaf")?;
        if h.len()!=64||!h.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))
            ||r["statement_digest"]!=digest||r["theorem"]!=part.theorem_name
            ||dag["statement_leaves"][digest.as_str()]["source_sha256"]!=h
            ||dag["nodes"][h]["kind"]!="premise"||dag["nodes"][h]["theorem"]!=part.theorem_name{
            return Err("foreign declaration observation coordinates".into());
        }
        let mut expected=r.clone();bind_candidate_product(&mut expected)?;
        if expected["mathematical_candidate_product_sha256"]!=r["mathematical_candidate_product_sha256"]{
            return Err("changed candidate product identity".into());
        }
        let name=part.theorem_name;
        let ty=part.theorem_type;
        let source=declaration_observer_source(h,&name,&ty,"Wikidata Wikidata.Slr.GwbWorldGraph SlrGeneratedJmd");
        if let Some(old)=result.insert(h.to_owned(),(source.clone(),name.clone())){
            if old!=(source,name){return Err("conflicting declaration observer".into());}
        }
    }
    Ok(result)
}

pub fn decode_factored_declaration_observation(log:&[u8],name:&str)->Result<Value,String>{
    let text=std::str::from_utf8(log).map_err(|e|e.to_string())?;
    let mut records=text.lines().filter_map(|l|l.split_once("SLR_JMD_ELABORATED_THEOREM ").map(|(_,v)|v));
    let mut value:Value=serde_json::from_str(records.next().ok_or("missing declaration observation")?)
        .map_err(|e|e.to_string())?;
    if records.next().is_some()||value["schema"]!="slr.jmd-elaborated-theorem.v2"
        ||value["declaration"]!=name
        ||!value["level_params"].as_array().is_some_and(|a|a.iter().all(Value::is_string))
        ||!value["type_expr_repr"].as_str().is_some_and(|s|!s.is_empty())
        ||!value["proof_expr_repr"].as_str().is_some_and(|s|!s.is_empty())
        ||!value["axioms"].as_array().is_some_and(|a|a.iter().all(|v|v.as_str().is_some_and(|s|!s.is_empty())))
        ||!value["imported_modules"].as_array().is_some_and(|a|!a.is_empty()&&a.iter().all(|v|v.as_str().is_some_and(|s|!s.is_empty()))){
        return Err("invalid exact declaration observation".into());
    }
    let mut axioms=value["axioms"].as_array().unwrap().iter().map(|v|v.as_str().unwrap().to_owned()).collect::<Vec<_>>();
    axioms.sort();axioms.dedup();
    let type_observation=json!({"schema":"slr.lean-elaborated-type-repr.v1",
        "level_params":value["level_params"],"type_expr_repr":value["type_expr_repr"]});
    let proof_observation=json!({"schema":"slr.lean-proof-witness-repr.v1",
        "level_params":value["level_params"],"proof_expr_repr":value["proof_expr_repr"]});
    value["elaborated_type_sha256"]=json!(hash(&serde_json::to_vec(&type_observation).map_err(|e|e.to_string())?));
    value["proof_witness_sha256"]=json!(hash(&serde_json::to_vec(&proof_observation).map_err(|e|e.to_string())?));
    value["axioms"]=json!(axioms);
    // Full proof representation stays in the hashed original observer log,
    // not in every compact application/observation receipt.
    value.as_object_mut().ok_or("missing theorem observation object")?.remove("proof_expr_repr");
    Ok(value)
}

/// Exact byte observations of the paths resolved by Lean itself. Only
/// paths under the operator-supplied local search roots may be read.
/// This runs after an observation; it does NOT prove the same bytes were
/// loaded during execution or that the environment is isolated.
pub fn observe_resolved_import_bytes(observation:&Value,roots:&[std::path::PathBuf],
    max_total:u64)->Result<Value,String>{
    use std::{collections::{BTreeMap,BTreeSet},fs,io::Read,path::{Path,PathBuf}};
    let allowed=roots.iter().map(|r|fs::canonicalize(r).map_err(|e|e.to_string()))
        .collect::<Result<Vec<_>,_>>()?;
    let names=observation["imported_modules"].as_array().ok_or("missing imported modules")?;
    let expected=names.iter().map(|v|v.as_str().ok_or("invalid imported module"))
        .collect::<Result<BTreeSet<_>,_>>()?;
    let imports=observation["resolved_imports"].as_array().ok_or("missing Lean-resolved paths")?;
    if expected.len()!=names.len()||imports.len()!=expected.len()||imports.len()>16384{
        return Err("invalid bounded import inventory".into());
    }
    let mut total=0u64;
    let mut rows=BTreeMap::<String,Value>::new();
    let mut physical=BTreeMap::<PathBuf,Value>::new();
    let mut read=|path:&Path|->Result<Value,String>{
        let canonical=fs::canonicalize(path).map_err(|e|e.to_string())?;
        if !allowed.iter().any(|root|canonical.starts_with(root)){
            return Err("import outside observed search roots".into());
        }
        if let Some(v)=physical.get(&canonical){return Ok(v.clone());}
        let mut file=fs::File::open(&canonical).map_err(|e|e.to_string())?;
        let before=file.metadata().map_err(|e|e.to_string())?;
        if !before.is_file()||before.len()>max_total.saturating_sub(total){
            return Err("import byte observation bound".into());
        }
        let mut h=Sha256::new();let mut buffer=[0u8;65536];let mut size=0u64;
        loop{
            let n=file.read(&mut buffer).map_err(|e|e.to_string())?;
            if n==0{break;}
            size=size.checked_add(n as u64).ok_or("import byte overflow")?;
            if size>max_total.saturating_sub(total){return Err("import byte observation bound".into());}
            h.update(&buffer[..n]);
        }
        let after=file.metadata().map_err(|e|e.to_string())?;
        if size!=before.len()||before.len()!=after.len()||before.modified().ok()!=after.modified().ok(){
            return Err("import changed during byte observation".into());
        }
        total=total.checked_add(size).ok_or("import byte overflow")?;
        let result=json!({"sha256":format!("{:x}",h.finalize()),"bytes":size});
        physical.insert(canonical,result.clone());
        Ok(result)
    };
    for item in imports{
        let name=item["module"].as_str().ok_or("missing resolved module")?;
        let path=PathBuf::from(item["path"].as_str().ok_or("missing resolved path")?);
        if !expected.contains(name)||!path.is_absolute()||path.extension().and_then(|s|s.to_str())!=Some("olean"){
            return Err("foreign Lean-resolved module".into());
        }
        let mut parts=BTreeMap::<String,Value>::new();
        parts.insert("olean".into(),read(&path)?);
        // Optional split artifacts, if present, have separate byte identities.
        for kind in ["olean.private","olean.server"]{
            let companion=path.with_extension(kind);
            if companion.try_exists().map_err(|e|e.to_string())?{
                parts.insert(kind.into(),read(&companion)?);
            }
        }
        if rows.insert(name.to_owned(),json!(parts)).is_some(){return Err("duplicate resolved module".into());}
    }
    let value=json!({"schema":"slr.lean-resolved-import-bytes.v1","modules":rows});
    Ok(json!({"inventory":value,"inventory_sha256":hash(&serde_json::to_vec(&value).map_err(|e|e.to_string())?),
        "distinct_files":physical.len(),"bytes_observed":total,
        "same_bytes_loaded_paid":false,"independent_referee_paid":false}))
}

#[cfg(test)]
#[test]
fn resolved_import_inventory_rejects_missing_duplicate_and_escape(){
    let root=std::env::temp_dir().join(format!("slr-jmd-import-observation-{}",std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let path=root.join("Test.olean");std::fs::write(&path,b"test").unwrap();
    let observation=json!({"imported_modules":["Test"],"resolved_imports":[{"module":"Test","path":path}]});
    let a=observe_resolved_import_bytes(&observation,&[root.clone()],1024).unwrap();
    assert_eq!(a["distinct_files"],1);
    assert!(observe_resolved_import_bytes(&observation,&[],1024).is_err());
    assert!(observe_resolved_import_bytes(&observation,&[root.clone()],1).is_err());
    let mut bad=observation.clone();
    bad["resolved_imports"]=json!([]);
    assert!(observe_resolved_import_bytes(&bad,&[root.clone()],1024).is_err());
    std::fs::remove_dir_all(&root).unwrap();
}

#[cfg(test)]
#[test]
fn declaration_observation_requires_one_named_theorem(){
    let log=br#"info: SLR_JMD_ELABORATED_THEOREM {"schema":"slr.jmd-elaborated-theorem.v2","declaration":"a","level_params":[],"type_expr_repr":"expr","proof_expr_repr":"proof","axioms":["propext","Classical.choice"],"imported_modules":["Init"]}"#;
    let value=decode_factored_declaration_observation(log,"a").unwrap();
    assert_eq!(value["axioms"],json!(["Classical.choice","propext"]));
    assert_eq!(value["proof_witness_sha256"].as_str().unwrap().len(),64);
    assert_eq!(value["elaborated_type_sha256"].as_str().unwrap().len(),64);
    assert!(value.get("proof_expr_repr").is_none());
    assert!(decode_factored_declaration_observation(log,"b").is_err());
    let twice=[log.as_slice(),b"\n",log.as_slice()].concat();
    assert!(decode_factored_declaration_observation(&twice,"a").is_err());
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
    fn batch_inverse_matches_individual_selection(){
        let p=Premise::ItemProperty{qid:"Q1".into(),revision:7,property:"P31".into(),target:"Q5".into()};
        let q=Premise::QualifiedYear{qid:"Q1".into(),revision:7,property:"P39".into(),target:"Q6".into(),start_year:2000,end_year:2001};
        let report=json!({"statements":[row("P31","Q5",None,None),row("P39","Q6",Some(2000),Some(2001)),
            row("P31","Q5",None,None),row("P31","Q7",None,None)]});
        let ids=std::collections::HashSet::from([p.digest().unwrap(),q.digest().unwrap(),"missing".into()]);
        let result=recover_report_batch(&report,"Q1",7,&ids).unwrap();
        assert_eq!(result.len(),2);
        for id in ids{assert_eq!(result.get(&id).cloned(),recover_from_report(&report,"Q1",7,&id).unwrap());}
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

#[cfg(test)]
mod product_currentness_tests {
    use super::*;
    #[test]
    fn discovery_readset_tracks_absence_and_ignores_unrelated_work() {
        let work=json!({"work_ref":"w"});
        let mut plan=json!({"jobs":[
            {"qid":"Q1","revision":7,"phase":"reopen","input_sha256":"input","artifact_sha256":"report","exit_code":0,"registered_work":[work.clone()]},
            {"qid":"Q2","revision":8,"phase":"replay","input_sha256":"input2","artifact_sha256":null,"exit_code":null,"registered_work":[work.clone()]},
            {"qid":"Q3","revision":9,"phase":"acquire","registered_work":[{"work_ref":"other"}]}
        ]});
        let before=inverse_discovery_readset(&plan,&work).unwrap();
        plan["jobs"][2]["phase"]=json!("reopen");
        assert_eq!(before,inverse_discovery_readset(&plan,&work).unwrap());
        plan["jobs"][1]["phase"]=json!("reopen");
        plan["jobs"][1]["artifact_sha256"]=json!("new-report");
        assert_ne!(before,inverse_discovery_readset(&plan,&work).unwrap());
    }
    #[test]
    fn mathematical_identity_is_separate_from_consumer_and_preparation() {
        let mut a=json!({"golden_head":"head","source_revision_ref":"rev","input_sha256":"input",
            "lean_source_sha256":"module","statement_digest":"statement","theorem":"T",
            "registered_work":{"consumer":"a"},"preparation_strategy":"targeted_exact_input"});
        let mut b=a.clone();
        b["registered_work"]["consumer"]=json!("b");
        b["preparation_strategy"]=json!("comprehensive_inverse");
        bind_candidate_product(&mut a).unwrap();
        bind_candidate_product(&mut b).unwrap();
        assert_eq!(a["mathematical_candidate_product_sha256"],b["mathematical_candidate_product_sha256"]);
        b["theorem"]=json!("Other");
        bind_candidate_product(&mut b).unwrap();
        assert_ne!(a["mathematical_candidate_product_sha256"],b["mathematical_candidate_product_sha256"]);
        b["input_sha256"]=Value::Null;
        assert!(bind_candidate_product(&mut b).is_err());
    }
}


#[cfg(test)]
mod factored_source_tests{
    use super::*;
    use std::collections::BTreeMap;
    #[test]
    fn expansion_preserves_all_original_units_and_fine_theorems(){
        let p=Premise::ItemProperty{qid:"Q1".into(),revision:7,property:"P31".into(),target:"Q5".into()};
        let y=Premise::QualifiedYear{qid:"Q1".into(),revision:7,property:"P31".into(),target:"Q5".into(),start_year:2000,end_year:2001};
        let other=Premise::ItemProperty{qid:"Q1".into(),revision:7,property:"P39".into(),target:"Q6".into()};
        let raw=br#"{"entities":{"Q1":{"id":"Q1","lastrevid":7}}}"#;
        let mut ps=BTreeMap::from([(p.digest().unwrap(),(p,Value::Null)),(y.digest().unwrap(),(y,Value::Null))]);
        let (old,old_dag)=compile_factored_modules("Q1",7,raw,GOLDEN_SHARED_IMPORT,&ps).unwrap();
        assert_eq!(old.len(),4);
        assert_eq!(old.values().map(|s|s.matches("Json.parse").count()).sum::<usize>(),1);
        ps.insert(other.digest().unwrap(),(other,Value::Null));
        let (new,new_dag)=compile_factored_modules("Q1",7,raw,GOLDEN_SHARED_IMPORT,&ps).unwrap();
        assert_eq!(new.len(),6);
        for (h,s) in old{assert_eq!(new.get(&h),Some(&s));assert_eq!(old_dag["nodes"][&h],new_dag["nodes"][&h]);}
        for (statement,leaf) in old_dag["statement_leaves"].as_object().unwrap(){
            assert_eq!(leaf,&new_dag["statement_leaves"][statement]);
        }
        let order=new_dag["topological_order"].as_array().unwrap();
        for (i,h) in order.iter().enumerate(){
            for dep in new_dag["nodes"][h.as_str().unwrap()]["requires"].as_array().unwrap(){
                assert!(order[..i].contains(dep));
            }
        }
    }
}
