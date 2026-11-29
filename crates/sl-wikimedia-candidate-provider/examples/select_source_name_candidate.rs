//! Explicit candidate choice from a preserved search, without re-querying names.
use sensiblaw_wikimedia_candidate_provider::{parse_name_search_candidates,
    fetch_latest_entity_rdf_revision_receipt,emit_multilingual_wikipedia_candidates_from_rdf};
use serde_json::{Value,json};
use std::{fs,path::Path};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let a:Vec<String>=std::env::args().skip(1).collect();
    if a.len()!=5||a[4]!="--acquire"||a[2].trim().is_empty(){
        return Err("usage: select_source_name_candidate SEARCH_DIR QID_CANDIDATE ACCESS_REF NEW_OUTPUT_DIR --acquire".into());
    }
    let input=Path::new(&a[0]);
    let mut receipt:Value=serde_json::from_slice(&fs::read(input.join("receipt.json"))?)?;
    if receipt["schema"]!="slr.source-name-provider-acquisition.v1"||
        receipt["candidate_only"]!=true||receipt["identity_paid"]!=false||
        receipt["declared_access_scope"]!=a[2]||receipt["demand"]["page_search_candidate"]!=true{
        return Err("invalid search receipt or access declaration".into());
    }
    let raw=fs::read(input.join("search-response.json"))?;
    let literal=receipt["demand"]["candidate_search_literal"].as_str().ok_or("missing literal")?;
    let lang=receipt["search"]["language"].as_str().ok_or("missing language")?;
    let search=parse_name_search_candidates(literal,lang,&raw)?;
    if search!=receipt["search"]||
        !search["candidates"].as_array().ok_or("missing candidate array")?.iter().any(|r|r["qid_candidate"]==a[1]){
        return Err("foreign search or unlisted candidate".into());
    }
    let out=Path::new(&a[3]);fs::create_dir(out)?;
    let entity=fetch_latest_entity_rdf_revision_receipt(&a[1])?;
    let mut wire=Vec::new();
    let projected=emit_multilingual_wikipedia_candidates_from_rdf(&a[1],entity.rdf_bytes.as_slice(),&mut wire)?;
    let mut cursor=std::io::Cursor::new(&wire);
    let mut candidates=Vec::new();
    while let Some(r)=sensiblaw_route_selector::decode_route_candidate(&mut cursor)?{
        candidates.push(json!({"candidate_id":r.candidate_id,"source_ref":r.source_ref,
            "target_ref":r.target_ref,"candidate_only":true}));
    }
    receipt["selected_qid_candidate"]=json!(a[1]);
    receipt["entity_revision"]=json!({"source_revision_ref":entity.source_revision_ref,
        "revision_id":entity.revision_id,"content_digest_ref":entity.content_digest_ref,
        "wikipedia_article_candidates":projected.wikipedia_article_candidates,
        "same_qid_creates_semantic_equivalence":false});
    receipt["wikipedia_candidates"]=json!(candidates);
    fs::write(out.join("search-response.json"),raw)?;
    fs::write(out.join("search-candidates.json"),serde_json::to_vec_pretty(&search)?)?;
    fs::write(out.join("entity.rdf"),&entity.rdf_bytes)?;
    fs::write(out.join("wikipedia-candidate-routes.slrg"),wire)?;
    fs::write(out.join("wikipedia-candidate-routes.json"),serde_json::to_vec_pretty(&candidates)?)?;
    fs::write(out.join("receipt.json"),serde_json::to_vec_pretty(&receipt)?)?;
    println!("{}",serde_json::to_string_pretty(&receipt)?);
    Ok(())
}
