//! Explicit operator-scoped lookup, then optional selected candidate RDF.
//! No autonomous selection, database mutation, identity review or payment.
use sensiblaw_wikimedia_candidate_provider::{fetch_name_search_candidates,
    fetch_latest_entity_rdf_revision_receipt,emit_multilingual_wikipedia_candidates_from_rdf};
use serde_json::{Value,json};
use std::{fs,path::Path};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let args:Vec<String>=std::env::args().skip(1).collect();
    if !(args.len()==6||args.len()==7)||args[5]!="--acquire"{
        return Err("usage: resolve_source_name DEMAND_JSON DEMAND_REF LANGUAGE ACCESS_REF NEW_OUTPUT_DIR --acquire [EXPLICIT_QID_CANDIDATE]".into());
    }
    let input:Value=serde_json::from_slice(&fs::read(&args[0])?)?;
    if input["schema"]!="slr.original-source-name-demands.v1"||input["candidate_only"]!=true||
        input["identity_paid"]!=false||args[3].trim().is_empty(){return Err("invalid candidate demand/access declaration".into());}
    let matches:Vec<_>=input["demands"].as_array().ok_or("missing demands")?.iter()
        .filter(|d|d["demand_ref"]==args[1]).collect();
    if matches.len()!=1{return Err("demand not unique".into());}
    let d=matches[0];
    if d["candidate_only"]!=true||d["identity_paid"]!=false||d["page_search_candidate"]!=true||
        d["original_coordinate"]["source_revision_ref"]!=input["source_revision_ref"]||
        d["original_coordinate"]["source_sha256"]!=input["source_sha256"]||
        d["original_coordinate"]["parser_run_ref"]!=input["parser_run_ref"]||
        d["original_coordinate"]["literal"]!=d["candidate_search_literal"]{
        return Err("foreign demand coordinate".into());
    }
    let literal=d["candidate_search_literal"].as_str().ok_or("missing literal")?;
    let out=Path::new(&args[4]);fs::create_dir(out)?;
    let (search,raw)=fetch_name_search_candidates(literal,&args[2])?;
    fs::write(out.join("search-response.json"),raw)?;
    fs::write(out.join("search-candidates.json"),serde_json::to_vec_pretty(&search)?)?;
    let mut report=json!({"schema":"slr.source-name-provider-acquisition.v1",
        "demand":d,"declared_access_scope":args[3],"access_authority_verified":false,
        "search":search,"selected_qid_candidate":null,"candidate_only":true,
        "identity_paid":false,"creates_acquisition_authority":false,"world_truth_paid":false});
    if let Some(qid)=args.get(6){
        if !report["search"]["candidates"].as_array().ok_or("missing candidates")?.iter()
            .any(|v|v["qid_candidate"]==qid.as_str()){return Err("selected QID not in current search candidates".into());}
        let entity=fetch_latest_entity_rdf_revision_receipt(qid)?;
        fs::write(out.join("entity.rdf"),&entity.rdf_bytes)?;
        let mut routes=Vec::new();
        let projected=emit_multilingual_wikipedia_candidates_from_rdf(qid,entity.rdf_bytes.as_slice(),&mut routes)?;
        // The existing provider emits binary SLRG frames, not JSONL.
        fs::write(out.join("wikipedia-candidate-routes.slrg"),&routes)?;
        let mut cursor=std::io::Cursor::new(&routes);
        let mut candidates=Vec::new();
        while let Some(route)=sensiblaw_route_selector::decode_route_candidate(&mut cursor)?{
            candidates.push(json!({"candidate_id":route.candidate_id,"source_ref":route.source_ref,
                "target_ref":route.target_ref,"candidate_only":true}));
        }
        fs::write(out.join("wikipedia-candidate-routes.json"),serde_json::to_vec_pretty(&candidates)?)?;
        report["wikipedia_candidates"]=json!(candidates);
        report["selected_qid_candidate"]=json!(qid);
        report["entity_revision"]=json!({"source_revision_ref":entity.source_revision_ref,
            "revision_id":entity.revision_id,"content_digest_ref":entity.content_digest_ref,
            "wikipedia_article_candidates":projected.wikipedia_article_candidates,
            "same_qid_creates_semantic_equivalence":false});
    }
    fs::write(out.join("receipt.json"),serde_json::to_vec_pretty(&report)?)?;
    println!("{}",serde_json::to_string_pretty(&report)?);
    Ok(())
}
