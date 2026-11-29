//! Revision-bound Wikipedia acquisition for an explicitly selected candidate
//! route. Wikitext is an original manifestation, not canonical prose.
use crate::{ProviderError,hex_digest};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::io::Read;
const CAP:usize=16<<20;
fn bad()->ProviderError{ProviderError::InvalidInput("invalid Wikipedia article revision coordinate".into())}
fn route_parts(route:&str)->Result<(String,String),ProviderError>{
    let (host,path)=route.strip_prefix("https://").and_then(|s|s.split_once("/wiki/")).ok_or_else(bad)?;
    let language=host.strip_suffix(".wikipedia.org").ok_or_else(bad)?;
    if language.is_empty()||language.len()>24||
        !language.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'-')||
        path.is_empty()||path.len()>4096||path.contains('?')||path.contains('#'){return Err(bad());}
    let bytes=path.as_bytes();let mut title=Vec::new();let mut i=0;
    while i<bytes.len(){
        if bytes[i]==b'%'{
            if i+2>=bytes.len(){return Err(bad());}
            let h=|b:u8|char::from(b).to_digit(16).ok_or_else(bad);
            title.push((h(bytes[i+1])?*16+h(bytes[i+2])?) as u8);i+=3;
        }else{title.push(bytes[i]);i+=1;}
    }
    let title=String::from_utf8(title).map_err(|_|bad())?;
    if title.trim().is_empty()||title.chars().any(char::is_control){return Err(bad());}
    Ok((host.to_owned(),title.replace('_'," ")))
}
fn response_bytes(request:ureq::Request)->Result<Vec<u8>,ProviderError>{
    let response=request.set("User-Agent","SensibLaw-SLR/0.1 (explicit revision acquisition)")
        .timeout(std::time::Duration::from_secs(30)).call()?;
    let mut bytes=Vec::new();
    response.into_reader().take((CAP+1) as u64).read_to_end(&mut bytes)?;
    if bytes.len()>CAP{return Err(bad());}Ok(bytes)
}
fn page_and_revision(raw:&Value)->Result<(&Value,&Value),ProviderError>{
    if raw.get("error").is_some(){return Err(bad());}
    let pages=raw["query"]["pages"].as_array().ok_or_else(bad)?;
    if pages.len()!=1||pages[0].get("missing").is_some()||pages[0]["ns"]!=0{return Err(bad());}
    let revisions=pages[0]["revisions"].as_array().ok_or_else(bad)?;
    if revisions.len()!=1{return Err(bad());}
    Ok((&pages[0],&revisions[0]))
}
pub fn parse_exact_article_revision(route:&str,page_id:u64,revision_id:u64,bytes:&[u8])
    ->Result<(Value,String),ProviderError>{
    let (host,_)=route_parts(route)?;
    if page_id==0||revision_id==0||bytes.len()>CAP{return Err(bad());}
    let raw:Value=serde_json::from_slice(bytes).map_err(|_|bad())?;
    let (p,r)=page_and_revision(&raw)?;
    if p["pageid"].as_u64()!=Some(page_id)||r["revid"].as_u64()!=Some(revision_id)||
        r["slots"]["main"]["contentmodel"]!="wikitext"{return Err(bad());}
    let text=r["slots"]["main"]["content"].as_str().ok_or_else(bad)?.to_owned();
    let title=p["title"].as_str().filter(|s|!s.is_empty()).ok_or_else(bad)?;
    let timestamp=r["timestamp"].as_str().filter(|s|!s.is_empty()).ok_or_else(bad)?;
    let digest=hex_digest(&Sha256::digest(text.as_bytes()));
    Ok((json!({"schema":"slr.wikipedia-original-revision-acquisition.v1",
        "candidate_route":route,"site":host,"page_id":page_id,"revision_id":revision_id,
        "title":title,"revision_timestamp":timestamp,"content_model":"wikitext",
        "original_revision_ref":format!("mediawiki:{host}:page:{page_id}:revision:{revision_id}"),
        "original_url":format!("https://{host}/w/index.php?oldid={revision_id}"),
        "content_digest_ref":format!("sha256:{digest}"),
        "response_sha256":hex_digest(&Sha256::digest(bytes)),
        "byte_length":text.len(),"candidate_only":true,"identity_paid":false,
        "canonical_prose_paid":false,"source_independence_paid":false,"world_truth_paid":false}),text))
}
pub fn fetch_selected_article_revision(route:&str)->Result<(Value,Vec<u8>,Vec<u8>,String),ProviderError>{
    let (host,title)=route_parts(route)?;
    let api=format!("https://{host}/w/api.php");
    let discovery=response_bytes(ureq::get(&api).query("action","query")
        .query("format","json").query("formatversion","2").query("prop","revisions")
        .query("rvprop","ids").query("titles",&title).query("redirects","1"))?;
    let raw:Value=serde_json::from_slice(&discovery).map_err(|_|bad())?;
    let (p,r)=page_and_revision(&raw)?;
    let page=p["pageid"].as_u64().filter(|x|*x>0).ok_or_else(bad)?;
    let rev=r["revid"].as_u64().filter(|x|*x>0).ok_or_else(bad)?;
    let exact=response_bytes(ureq::get(&api).query("action","query").query("format","json")
        .query("formatversion","2").query("prop","revisions").query("rvprop","ids|timestamp|content")
        .query("rvslots","main").query("revids",&rev.to_string()))?;
    let (mut receipt,content)=parse_exact_article_revision(route,page,rev,&exact)?;
    receipt["discovery_response_sha256"]=json!(hex_digest(&Sha256::digest(&discovery)));
    receipt["discovery_title"]=p["title"].clone();
    receipt["redirects"]=raw["query"]["redirects"].clone();
    Ok((receipt,discovery,exact,content))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn exact_revision_and_utf8_route(){
        let route="https://en.wikipedia.org/wiki/Condoleezza_Rice";
        assert_eq!(route_parts(route).unwrap().1,"Condoleezza Rice");
        assert!(route_parts("https://en.wikipedia.org.evil.test/wiki/X").is_err());
        let b=br#"{"query":{"pages":[{"ns":0,"pageid":10,"title":"Example","revisions":[{"revid":20,"timestamp":"2020-01-01T00:00:00Z","slots":{"main":{"contentmodel":"wikitext","content":"example"}}}]}]}}"#;
        let (r,t)=parse_exact_article_revision(route,10,20,b).unwrap();
        assert_eq!(t,"example");assert_eq!(r["canonical_prose_paid"],false);
        assert!(parse_exact_article_revision(route,10,21,b).is_err());
    }
}
