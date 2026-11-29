//! Explicit oldid-bound rendering. Original bytes and canonical prose are
//! separate manifestations. Access remains operator-declared, not verified.
use sensiblaw_wikimedia_candidate_provider::{fetch_revision_rendering,parse_exact_article_rendering};
use serde_json::{json,Value};
use std::{fs,path::Path,io::Read};
fn read(path:&Path,cap:u64)->Result<Vec<u8>,Box<dyn std::error::Error>>{
    let mut b=Vec::new();fs::File::open(path)?.take(cap+1).read_to_end(&mut b)?;
    if b.len() as u64>cap{return Err("artifact exceeded cap".into());}Ok(b)
}
fn main()->Result<(),Box<dyn std::error::Error>>{
    let a=std::env::args().skip(1).collect::<Vec<_>>();
    if a.len()!=3||a[2]!="--acquire"{return Err("usage: project_selected_wikipedia_revision ARTICLE_DIR NEW_DIR --acquire".into());}
    let input=Path::new(&a[0]);
    let original:Value=serde_json::from_slice(&read(&input.join("receipt.json"),4<<20)?)?;
    if original["access_authority_verified"]!=false||original["identity_paid"]!=false||
        original["declared_access_scope"].as_str().is_none_or(|s|s.trim().is_empty()){
        return Err("missing candidate acquisition provenance".into());
    }
    let raw=read(&input.join("revision-response.json"),16<<20)?;
    let wikitext=String::from_utf8(read(&input.join("original.wikitext"),16<<20)?)?;
    let (render,response,html)=fetch_revision_rendering(&original,&raw,&wikitext)?;
    let (projection,canonical)=parse_exact_article_rendering(original["candidate_route"].as_str().ok_or("missing route")?,
        original["page_id"].as_u64().ok_or("missing page")?,original["revision_id"].as_u64().ok_or("missing revision")?,
        &original,html.as_bytes())?;
    let receipt=json!({"schema":"slr.oldid-bound-canonical-projection.v1","original":original,
        "rendering":render,"projection":projection,"candidate_only":true,
        "access_authority_verified":false,"historical_template_state_verified":false,"identity_paid":false,"world_truth_paid":false});
    let out=Path::new(&a[1]);fs::create_dir(out)?;
    fs::write(out.join("render-response.json"),response)?;
    fs::write(out.join("rendered.html"),html)?;
    fs::write(out.join("canonical.txt"),canonical)?;
    fs::write(out.join("receipt.json"),serde_json::to_vec_pretty(&receipt)?)?;
    println!("{}",serde_json::to_string_pretty(&receipt)?);
    Ok(())
}
