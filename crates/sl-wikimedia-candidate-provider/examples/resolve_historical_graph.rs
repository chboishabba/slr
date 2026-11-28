use sensiblaw_wikimedia_candidate_provider::{resolve_historical_graph_with_language,evaluate_composition_with_language,inspect_composition_envelope,inspect_historical_tester_contracts,inspect_abstract_call_types,inspect_execution_demands,inspect_root_tester_runs,inspect_root_validator_runs,inspect_person_lookup_requests,inspect_person_lookup_envelope,inspect_root_tester_envelopes,inspect_branch_execution_demands};
use std::{env,fs,path::Path};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let args:Vec<_>=env::args().skip(1).collect();
    let [repo,manifest,cache,new_limit,rest @ ..]=args.as_slice() else{return Err("usage: resolve_historical_graph REPO MANIFEST CACHE NEW_LIMIT(0|1) [TARGET_OR_-] [LANGUAGE_ZID]".into())};
    if rest.len()>2{return Err("too many arguments".into());}
    let target=rest.first().filter(|z|z.as_str()!="-").map(String::as_str);
    let language=rest.get(1).map(String::as_str);
    let graph=resolve_historical_graph_with_language(Path::new(repo),Path::new(manifest),Path::new(cache),new_limit.parse()?,12,512,target,language)?;
    let ast_bytes=fs::read(Path::new(repo).join("artifacts/gwb/multiview-native/acquired/Q207-abstract-constructor.json"))?;
    use sha2::{Digest,Sha256};
    if format!("{:x}",Sha256::digest(&ast_bytes))!="7cf3c6bbe5a0a90dd13a067e5c99ed276d50d75fdc3ade2532a5e5d0b599f1e2"{return Err("original AST digest mismatch".into());}
    let ast:serde_json::Value=serde_json::from_slice(&ast_bytes)?;
    let calls=ast["sections"]["Q8776414"]["fragments"].as_array().ok_or("invalid original fragments")?;
    let evaluations:Vec<_>=calls.iter().filter(|v|v["Z1K1"]=="Z7").map(|v|evaluate_composition_with_language(&graph,v,language)).collect();
    let envelopes=calls.iter().filter(|v|v["Z1K1"]=="Z7").map(|v|inspect_composition_envelope(&graph,v,language,32)).collect::<Result<Vec<_>,_>>()?;
    let root_type_shapes=calls.iter().filter(|v|v["Z1K1"]=="Z7").map(|v|inspect_abstract_call_types(&graph,v,language)).collect::<Result<Vec<_>,_>>()?;
    let execution_demands=inspect_execution_demands(&graph,&evaluations)?;
    let root_validator_runs=inspect_root_validator_runs(&graph,&root_type_shapes,16)?;
    let person_lookup_requests=calls.iter().filter(|v|v["Z7K1"]=="Z38757").map(|v|inspect_person_lookup_requests(&graph,v)).collect::<Result<Vec<_>,_>>()?;
    let person_lookup_envelopes=person_lookup_requests.iter().map(|r|inspect_person_lookup_envelope(&graph,r,32)).collect::<Result<Vec<_>,_>>()?;
    let root_tester_envelopes=inspect_root_tester_envelopes(&graph,16)?;
    let branch_execution_demands=inspect_branch_execution_demands(&graph,&envelopes,&root_tester_envelopes,&person_lookup_envelopes)?;
    println!("{}",serde_json::to_string_pretty(&serde_json::json!({"graph":graph,"composition_candidates":evaluations,"composition_envelopes":envelopes,"tester_contracts":inspect_historical_tester_contracts(&graph)?,"root_type_shapes":root_type_shapes,"execution_demands":execution_demands,"root_tester_runs":inspect_root_tester_runs(&graph,16)?,"root_validator_runs":root_validator_runs,"person_lookup_requests":person_lookup_requests,"person_lookup_envelopes":person_lookup_envelopes,"root_tester_envelopes":root_tester_envelopes,"branch_execution_demands":branch_execution_demands}))?);
    Ok(())
}
