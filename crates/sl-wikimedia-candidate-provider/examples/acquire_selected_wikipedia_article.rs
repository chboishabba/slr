//! Reopen original RDF-bound article alternatives, then acquire one explicit
//! route. Original raw bytes only: no hidden canonicalization or identity.
use sensiblaw_wikimedia_candidate_provider::{fetch_selected_article_revision,
    entity_revision_receipt_from_rdf,emit_multilingual_wikipedia_candidates_from_rdf};
use serde_json::{json,Value};
use std::{fs,path::Path};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let args:Vec<String>=std::env::args().skip(1).collect();
    if args.len()!=5||args[4]!="--acquire"||args[2].trim().is_empty(){
        return Err("usage: acquire_selected_wikipedia_article ENTITY_DIR EXACT_ARTICLE_URL ACCESS_REF NEW_OUTPUT_DIR --acquire".into());}
    let entity=Path::new(&args[0]);
    let receipt:Value=serde_json::from_slice(&fs::read(entity.join("receipt.json"))?)?;
    let qid=receipt["selected_qid_candidate"].as_str().ok_or("missing selected QID")?;
    let rev=receipt["entity_revision"]["revision_id"].as_u64().ok_or("missing entity revision")?;
    let rdf=fs::read(entity.join("entity.rdf"))?;
    let reopened=entity_revision_receipt_from_rdf(qid,rev,rdf.clone())?;
    if receipt["entity_revision"]["content_digest_ref"]!=reopened.content_digest_ref||
        receipt["entity_revision"]["source_revision_ref"]!=reopened.source_revision_ref||
        receipt["identity_paid"]!=false||receipt["declared_access_scope"]!=args[2]{
        return Err("entity receipt mismatch".into());}
    let mut routes=Vec::new();
    emit_multilingual_wikipedia_candidates_from_rdf(qid,rdf.as_slice(),&mut routes)?;
    let mut cursor=std::io::Cursor::new(routes);
    let mut matches=0;
    while let Some(route)=sensiblaw_route_selector::decode_route_candidate(&mut cursor)?{
        if route.target_ref==args[1]&&route.source_ref==qid{matches+=1;}
    }
    if matches!=1{return Err("selected route missing or ambiguous".into());}
    let out=Path::new(&args[3]);fs::create_dir(out)?;
    let (mut acquired,discovery,response,text)=fetch_selected_article_revision(&args[1])?;
    acquired["origin_demand"]=receipt["demand"].clone();
    acquired["entity_revision"]=receipt["entity_revision"].clone();
    acquired["declared_access_scope"]=json!(args[2]);
    acquired["access_authority_verified"]=json!(false);
    fs::write(out.join("discovery.json"),discovery)?;
    fs::write(out.join("revision-response.json"),response)?;
    fs::write(out.join("original.wikitext"),text.as_bytes())?;
    fs::write(out.join("receipt.json"),serde_json::to_vec_pretty(&acquired)?)?;
    println!("{}",serde_json::to_string_pretty(&acquired)?);
    Ok(())
}
