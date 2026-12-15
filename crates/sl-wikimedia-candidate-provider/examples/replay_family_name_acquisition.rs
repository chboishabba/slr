//! Offline replay of a candidate route publication and all raw provider
//! manifestations. This checks byte/coordinate coherence; it is not proof of
//! network origin, actual access authorization, identity, or semantic truth.
use sensiblaw_wikimedia_candidate_provider::{parse_name_search_candidates,entity_revision_receipt_from_rdf,
    emit_multilingual_wikipedia_candidates_from_rdf,parse_exact_article_revision,parse_revision_rendering,
    parse_exact_article_rendering};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{fs,path::Path,io::Read};
type R<T>=Result<T,Box<dyn std::error::Error>>;
fn bytes(p:&Path,cap:u64)->R<Vec<u8>>{
    let mut b=Vec::new();fs::File::open(p)?.take(cap+1).read_to_end(&mut b)?;
    if b.len() as u64>cap{return Err("bounded artifact exceeded".into());}Ok(b)
}
fn read(p:&Path)->R<Value>{Ok(serde_json::from_slice(&bytes(p,16<<20)?)?)}
fn sha(b:&[u8])->String{format!("sha256:{:x}",Sha256::digest(b))}
fn strv(v:&Value)->R<&str>{v.as_str().filter(|s|!s.trim().is_empty()).ok_or("missing string coordinate".into())}
fn require(v:bool,msg:&str)->R<()>{if v{Ok(())}else{Err(msg.to_owned().into())}}
fn main()->R<()>{
    let a=std::env::args().skip(1).collect::<Vec<_>>();
    if a.len()!=4{return Err("usage: replay_family_name_acquisition ROUTE_PUBLICATION ENTITY_DIR ARTICLE_DIR PROJECTION_DIR".into());}
    let route_packet=read(Path::new(&a[0]))?;
    let selected=&route_packet["selected"];let binding=&selected["binding"];let route=&selected["route"];
    let hash=sha(&serde_json::to_vec(binding)?);
    require(route_packet["schema"]=="slr.family-name-route-publication.v1"&&route_packet["candidate_only"]==true&&
        route_packet["world_truth_paid"]==false&&route_packet["identity_paid"]==false&&
        route["route_ref"]==format!("route:gwb-family-name:{hash}")&&
        route["source_locator_ref"]==binding["demand_ref"]&&route["obligation_ref"]==binding["obligation_ref"]&&
        route_packet["queue"]["obligation"]["obligation_ref"]==binding["obligation_ref"]&&
        route_packet["queue"]["routes"].as_array().is_some_and(|a|a.contains(route))&&
        route_packet["family_ref"]==binding["family_ref"]&&
        route_packet["atomic_family_and_queue_snapshot"]==true&&
        route_packet["source_name_inventory_same_transaction"]==true&&
        route["access_disposition"]=="requires_authorization"&&route["authority_receipt_ref"].is_null()&&
        route["creates_acquisition_authority"]==false,"foreign or legacy candidate route publication")?;
    let envelope=&selected["name_demand_envelope"];
    let ds=envelope["demands"].as_array().ok_or("missing name demand")?;
    require(ds.len()==1,"name demand not unique")?;
    let demand=&ds[0];
    let access=strv(&route_packet["queue"]["obligation"]["authority_or_access_constraint_ref"])?;
    require(envelope["schema"]=="slr.original-source-name-demands.v1"&&demand["demand_ref"]==binding["demand_ref"]&&
        demand["original_coordinate"]==binding["original_coordinate"]&&demand["page_search_candidate"]==true&&
        demand["candidate_only"]==true&&demand["identity_paid"]==false,"foreign name demand")?;
    let entity_dir=Path::new(&a[1]);let article_dir=Path::new(&a[2]);let projection_dir=Path::new(&a[3]);
    let entity=read(&entity_dir.join("receipt.json"))?;
    require(entity["schema"]=="slr.source-name-provider-acquisition.v1"&&entity["demand"]==*demand&&
        entity["declared_access_scope"]==access&&entity["candidate_only"]==true&&entity["identity_paid"]==false&&
        entity["access_authority_verified"]==false&&entity["world_truth_paid"]==false,"foreign provider search receipt")?;
    let search_raw=bytes(&entity_dir.join("search-response.json"),1<<20)?;
    let search=parse_name_search_candidates(strv(&demand["candidate_search_literal"])?,strv(&entity["search"]["language"])?,&search_raw)?;
    let qid=strv(&entity["selected_qid_candidate"])?;
    require(search==entity["search"]&&search["candidates"].as_array().is_some_and(|a|a.iter().any(|r|r["qid_candidate"]==qid)),
        "selected QID not a member of the exact replayed search")?;
    let rdf=bytes(&entity_dir.join("entity.rdf"),64<<20)?;
    let revision=entity["entity_revision"]["revision_id"].as_u64().ok_or("missing entity revision")?;
    let reopened=entity_revision_receipt_from_rdf(qid,revision,rdf)?;
    require(entity["entity_revision"]["source_revision_ref"]==reopened.source_revision_ref&&
        entity["entity_revision"]["content_digest_ref"]==reopened.content_digest_ref&&
        entity["entity_revision"]["same_qid_creates_semantic_equivalence"]==false,"entity revision digest mismatch")?;
    let mut wire=Vec::new();
    let projected=emit_multilingual_wikipedia_candidates_from_rdf(qid,reopened.rdf_bytes.as_slice(),&mut wire)?;
    require(entity["entity_revision"]["wikipedia_article_candidates"]==projected.wikipedia_article_candidates,
        "RDF route count mismatch")?;
    require(wire==bytes(&entity_dir.join("wikipedia-candidate-routes.slrg"),64<<20)?,"RDF route wire changed")?;
    let original=read(&article_dir.join("receipt.json"))?;
    let url=strv(&original["candidate_route"])?;
    let mut cursor=std::io::Cursor::new(&wire);
    let mut candidates=Vec::new();let mut matches=0;
    while let Some(r)=sensiblaw_route_selector::decode_route_candidate(&mut cursor)?{
        if r.target_ref==url&&r.source_ref==qid{matches+=1;}
        candidates.push(json!({"candidate_id":r.candidate_id,"source_ref":r.source_ref,"target_ref":r.target_ref,"candidate_only":true}));
    }
    require(matches==1&&entity["wikipedia_candidates"]==json!(candidates)&&
        original["origin_demand"]==*demand&&original["entity_revision"]==entity["entity_revision"]&&
        original["declared_access_scope"]==access&&original["access_authority_verified"]==false,
        "article route not uniquely owned by selected RDF")?;
    let page=original["page_id"].as_u64().ok_or("missing page")?;
    let rev=original["revision_id"].as_u64().ok_or("missing revision")?;
    let discovery=bytes(&article_dir.join("discovery.json"),16<<20)?;
    let d:Value=serde_json::from_slice(&discovery)?;
    let pages=d["query"]["pages"].as_array().ok_or("missing discovery pages")?;
    require(original["discovery_response_sha256"]==format!("{:x}",Sha256::digest(&discovery))&&
        pages.len()==1&&pages[0]["pageid"]==page&&pages[0]["revisions"].as_array().is_some_and(|a|a.len()==1&&a[0]["revid"]==rev),
        "discovery revision mismatch")?;
    let exact=bytes(&article_dir.join("revision-response.json"),16<<20)?;
    let (original_reopened,wikitext)=parse_exact_article_revision(url,page,rev,&exact)?;
    require(original_reopened.as_object().is_some_and(|m|m.iter().all(|(k,v)|original.get(k)==Some(v)))&&
        wikitext.as_bytes()==bytes(&article_dir.join("original.wikitext"),16<<20)?.as_slice(),"exact original wikitext mismatch")?;
    let p=read(&projection_dir.join("receipt.json"))?;
    let render_raw=bytes(&projection_dir.join("render-response.json"),16<<20)?;
    let (render,html)=parse_revision_rendering(&original,&render_raw)?;
    let (projection,canonical)=parse_exact_article_rendering(url,page,rev,&original,html.as_bytes())?;
    require(p["schema"]=="slr.oldid-bound-canonical-projection.v1"&&p["original"]==original&&
        p["rendering"]==render&&p["projection"]==projection&&p["candidate_only"]==true&&
        p["identity_paid"]==false&&p["world_truth_paid"]==false&&
        html.as_bytes()==bytes(&projection_dir.join("rendered.html"),16<<20)?.as_slice()&&
        canonical.as_bytes()==bytes(&projection_dir.join("canonical.txt"),16<<20)?.as_slice(),"canonical projection inverse mismatch")?;
    let body=json!({"schema":"slr.family-name-acquisition-replay.v2","family_ref":binding["family_ref"],
        "obligation_ref":binding["obligation_ref"],"route_ref":route["route_ref"],"demand":demand,
        "original_nomination_binding":binding,
        "declared_access_scope":access,"selected_qid_candidate":qid,"entity_revision":entity["entity_revision"],
        "search":search,"wikipedia_candidates":candidates,"original":original,"rendering":render,"projection":projection,
        "canonical_prose_digest_ref":sha(canonical.as_bytes()),"provider_ref":"provider:wikimedia:wikipedia-api",
        "source_ref":original["original_revision_ref"],"source_family":"wiki","all_recorded_search_alternatives_retained":true,
        "raw_manifestation_replay_checked":true,"network_origin_authenticated":false,"access_authority_verified":false,
        "provider_acquisition_executed":false,"candidate_only":true,"identity_paid":false,"world_truth_paid":false});
    let acquisition_ref=format!("acquisition:gwb-family-name:{}",sha(&serde_json::to_vec(&body)?));
    println!("{}",serde_json::to_string_pretty(&json!({"acquisition_receipt_ref":acquisition_ref,"replay":body,
        "candidate_only":true,"writes_database":false}))?);
    Ok(())
}
