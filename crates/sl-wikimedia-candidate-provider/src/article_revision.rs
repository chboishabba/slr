//! Revision-bound Wikipedia acquisition for an explicitly selected candidate
//! route. Wikitext is an original manifestation, not canonical prose.
use crate::{ProviderError,hex_digest};
use sensiblaw_route_executor::project_wikipedia_html;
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
fn path_segment(value:&str)->String{value.bytes().map(|b|match b{
    b'A'..=b'Z'|b'a'..=b'z'|b'0'..=b'9'|b'-'|b'_'|b'.'|b'~'=>char::from(b).to_string(),
    _=>format!("%{b:02X}"),}).collect()}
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
        .query("format","json").query("formatversion","2").query("prop","revisions|pageprops")
        .query("ppprop","wikibase_item").query("rvprop","ids").query("titles",&title).query("redirects","1"))?;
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
    receipt["discovery_page_subject_qid"]=p["pageprops"]["wikibase_item"].clone();
    reopen_discovery_page_subject(&receipt,&discovery)?;
    Ok((receipt,discovery,exact,content))
}

/// The acquisition-time pageprops observation is a candidate subject only;
/// it is not a historical assertion about the original article revision.
pub fn reopen_discovery_page_subject(receipt:&Value,bytes:&[u8])->Result<Option<String>,ProviderError>{
    let Some(expected)=receipt["discovery_response_sha256"].as_str() else{return Ok(None);};
    if hex_digest(&Sha256::digest(bytes))!=expected{return Err(bad());}
    let raw:Value=serde_json::from_slice(bytes).map_err(|_|bad())?;
    let (page,rev)=page_and_revision(&raw)?;
    if page["pageid"]!=receipt["page_id"]||rev["revid"]!=receipt["revision_id"]||
       page["title"]!=receipt["discovery_title"]||raw["query"]["redirects"]!=receipt["redirects"]{
        return Err(bad());
    }
    // Legacy discovery packets have no pageprops request; keep the hold.
    let subject=&page["pageprops"]["wikibase_item"];
    if subject!=&receipt["discovery_page_subject_qid"]{return Err(bad());}
    if subject.is_null(){return Ok(None);}
    let q=subject.as_str().ok_or_else(bad)?;
    let digits=q.strip_prefix('Q').ok_or_else(bad)?;
    if digits.is_empty()||digits.starts_with('0')||!digits.bytes().all(|b|b.is_ascii_digit()){return Err(bad());}
    Ok(Some(q.into()))
}

pub fn parse_exact_article_rendering(route:&str,page_id:u64,revision_id:u64,
    original_receipt:&Value,html:&[u8])->Result<(Value,String),ProviderError>{
    let (host,title)=route_parts(route)?;
    if page_id==0||revision_id==0||html.is_empty(){return Err(bad());}
    if original_receipt["page_id"].as_u64()!=Some(page_id)||
       original_receipt["revision_id"].as_u64()!=Some(revision_id)||
       original_receipt["site"]!=host{return Err(bad());}
    let prose=project_wikipedia_html(html)
        .map_err(|e|ProviderError::InvalidInput(format!("invalid Wikipedia rendering: {e}")))?;
    let html_digest=hex_digest(&Sha256::digest(html));
    let prose_digest=hex_digest(&Sha256::digest(prose.as_bytes()));
    let receipt=json!({"schema":"slr.wikipedia-canonical-prose-projection.v1",
        "candidate_route":route,"site":host,"page_id":page_id,"revision_id":revision_id,
        "title":title,"original_revision_ref":original_receipt["original_revision_ref"],
        "original_wikitext_digest_ref":original_receipt["content_digest_ref"],
        "rendered_html_digest_ref":format!("sha256:{html_digest}"),
        "canonical_prose_digest_ref":format!("sha256:{prose_digest}"),
        "projection_policy":"slr-route-executor:wikipedia-main-blocks-v1",
        "source_region_mapping":"html-node-order-within-main",
        "candidate_only":true,"identity_paid":false,"canonical_prose_paid":true,
        "source_independence_paid":false,"world_truth_paid":false});
    Ok((receipt,prose))
}

pub fn fetch_selected_article_rendering(route:&str,original_receipt:&Value)
    ->Result<(Value,Vec<u8>,String),ProviderError>{
    let (host,title)=route_parts(route)?;
    let page=original_receipt["page_id"].as_u64().filter(|v|*v>0).ok_or_else(bad)?;
    let revision=original_receipt["revision_id"].as_u64().filter(|v|*v>0).ok_or_else(bad)?;
    if original_receipt["site"]!=host{return Err(bad());}
    let url=format!("https://{host}/w/rest.php/v1/page/{}/html/{revision}",path_segment(&title));
    // Wikimedia's REST HTML route is not available for every valid historical
    // revision.  Keep the production path revision-bound, but fall back to
    // the equally revision-bound MediaWiki parse API instead of turning a
    // renderer 404 into a false source-missing result.  The receipt records
    // which transport supplied the HTML; neither route claims historical
    // template equivalence.
            let (html, render_url, render_transport) = match response_bytes(ureq::get(&url)) {
        Ok(bytes) => (bytes, url.clone(), "rest-html-v1"),
        Err(_) => {
            let api=format!("https://{host}/w/api.php");
            let bytes=response_bytes(ureq::get(&api).query("action","parse")
                .query("format","json").query("formatversion","2")
                .query("oldid",&revision.to_string())
                .query("prop","text|revid"))?;
            let raw:Value=serde_json::from_slice(&bytes).map_err(|_|bad())?;
            let parse=&raw["parse"];
            if raw.get("error").is_some() || parse["pageid"].as_u64()!=Some(page)
                || parse["revid"].as_u64()!=Some(revision) { return Err(bad()); }
            let html=parse["text"].as_str().filter(|s|!s.trim().is_empty())
                .ok_or_else(bad)?.as_bytes().to_vec();
            (html, format!("{api}?action=parse&format=json&formatversion=2&oldid={revision}&prop=text%7Crevid"), "mediawiki-parse-v2")
        }
    };
    let (mut receipt,prose)=parse_exact_article_rendering(route,page,revision,original_receipt,&html)?;
    receipt["render_url"]=json!(render_url);
    receipt["render_transport"]=json!(render_transport);
    receipt["render_response_sha256"]=json!(format!("sha256:{}",hex_digest(&Sha256::digest(&html))));
    Ok((receipt,html,prose))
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

    #[test]
    fn exact_rendering_reuses_revision_and_projects_main_blocks(){
        let route="https://en.wikipedia.org/wiki/Example";
        let original=json!({"site":"en.wikipedia.org","page_id":10,"revision_id":20,
            "original_revision_ref":"mediawiki:en.wikipedia.org:page:10:revision:20",
            "content_digest_ref":"sha256:original"});
        let html=br#"<html><body><main><h1>Example</h1><p>First fact.</p><ul><li>Second fact.</li></ul></main><footer>ignore</footer></body></html>"#;
        let (receipt,prose)=parse_exact_article_rendering(route,10,20,&original,html).unwrap();
        assert!(prose.contains("First fact."));assert!(prose.contains("Second fact."));
        assert!(!prose.contains("ignore"));
        assert_eq!(receipt["projection_policy"],"slr-route-executor:wikipedia-main-blocks-v1");
        assert!(parse_exact_article_rendering(route,10,21,&original,html).is_err());
    }
}

/// Validate a separately acquired MediaWiki parse manifestation against the
/// original revision. Rendering may depend on current templates; never claim
/// historical rendering, full prose coverage, or semantic authority.
pub fn parse_revision_rendering(original:&Value,bytes:&[u8])->Result<(Value,String),ProviderError>{
    if bytes.len()>CAP||original["schema"]!="slr.wikipedia-original-revision-acquisition.v1"||
        original["candidate_only"]!=true{return Err(bad());}
    let route=original["candidate_route"].as_str().ok_or_else(bad)?;
    let (host,_)=route_parts(route)?;
    let page=original["page_id"].as_u64().filter(|x|*x>0).ok_or_else(bad)?;
    let rev=original["revision_id"].as_u64().filter(|x|*x>0).ok_or_else(bad)?;
    if original["site"]!=host||original["original_revision_ref"]!=format!("mediawiki:{host}:page:{page}:revision:{rev}"){return Err(bad());}
    let raw:Value=serde_json::from_slice(bytes).map_err(|_|bad())?;
    let p=&raw["parse"];
    if raw.get("error").is_some()||p["pageid"].as_u64()!=Some(page)||p["revid"].as_u64()!=Some(rev){return Err(bad());}
    let html=p["text"].as_str().filter(|s|!s.trim().is_empty()).ok_or_else(bad)?.to_owned();
    Ok((json!({"schema":"slr.wikipedia-revision-rendering.v1",
        "original_revision_ref":original["original_revision_ref"],
        "original_content_digest_ref":original["content_digest_ref"],
        "origin_demand":original["origin_demand"],
        "entity_revision":original["entity_revision"],
        "declared_access_scope":original["declared_access_scope"],
        "access_authority_verified":false,
        "response_sha256":hex_digest(&Sha256::digest(bytes)),
        "rendered_html_sha256":hex_digest(&Sha256::digest(html.as_bytes())),
        "byte_length":html.len(),"candidate_only":true,
        "historical_template_state_verified":false,"canonical_prose_paid":false,
        "identity_paid":false,"source_independence_paid":false,"world_truth_paid":false}),html))
}
pub fn fetch_revision_rendering(original:&Value,original_response:&[u8],wikitext:&str)
    ->Result<(Value,Vec<u8>,String),ProviderError>{
    let route=original["candidate_route"].as_str().ok_or_else(bad)?;
    let page=original["page_id"].as_u64().ok_or_else(bad)?;
    let rev=original["revision_id"].as_u64().ok_or_else(bad)?;
    let (reopened,text)=parse_exact_article_revision(route,page,rev,original_response)?;
    if text!=wikitext||["original_revision_ref","content_digest_ref","response_sha256","site","page_id","revision_id","candidate_only","identity_paid"].iter().any(|key|original[*key]!=reopened[*key]){
        return Err(bad());
    }
    let (host,_)=route_parts(route)?;
    let api=format!("https://{host}/w/api.php");
    let bytes=response_bytes(ureq::get(&api).query("action","parse")
        .query("format","json").query("formatversion","2")
        .query("oldid",&rev.to_string()).query("prop","text|revid"))?;
    let (receipt,html)=parse_revision_rendering(original,&bytes)?;
    Ok((receipt,bytes,html))
}
#[cfg(test)]
mod rendering_tests{
    use super::*;
    #[test]
    fn rendering_is_revision_bound_and_candidate_only(){
        let route="https://en.wikipedia.org/wiki/Example";
        let raw=br#"{"query":{"pages":[{"ns":0,"pageid":10,"title":"Example","revisions":[{"revid":20,"timestamp":"2020-01-01T00:00:00Z","slots":{"main":{"contentmodel":"wikitext","content":"example"}}}]}]}}"#;
        let (original,_)=parse_exact_article_revision(route,10,20,raw).unwrap();
        let good=br#"{"parse":{"pageid":10,"revid":20,"text":"<p>example</p>"}}"#;
        let (r,html)=parse_revision_rendering(&original,good).unwrap();
        assert_eq!(html,"<p>example</p>");
        assert_eq!(r["canonical_prose_paid"],false);
        assert_eq!(r["historical_template_state_verified"],false);
        assert!(parse_revision_rendering(&original,br#"{"parse":{"pageid":10,"revid":21,"text":"wrong"}}"#).is_err());
        assert!(parse_revision_rendering(&original,br#"{"parse":{"pageid":11,"revid":20,"text":"wrong"}}"#).is_err());
        assert!(fetch_revision_rendering(&original,raw,"changed").is_err());
    }
}


/// Revision-local MediaWiki parse link inventory. Original rows (including
/// excluded namespaces and missing pages) are retained. These are parser
/// manifestation coordinates, NOT original text spans or entity identity.
pub fn parse_revision_links(original:&Value,bytes:&[u8])->Result<Value,ProviderError>{
    let route=original["candidate_route"].as_str().ok_or_else(bad)?;
    let (host,_)=route_parts(route)?;
    let page=original["page_id"].as_u64().filter(|n|*n>0).ok_or_else(bad)?;
    let rev=original["revision_id"].as_u64().filter(|n|*n>0).ok_or_else(bad)?;
    let expected_ref=format!("mediawiki:{host}:page:{page}:revision:{rev}");
    if original["schema"]!="slr.wikipedia-original-revision-acquisition.v1"||
       original["site"]!=host||original["original_revision_ref"]!=expected_ref||
       original["candidate_only"]!=true||original["identity_paid"]!=false||
       original["world_truth_paid"]!=false||bytes.len()>CAP{return Err(bad());}
    let raw:Value=serde_json::from_slice(bytes).map_err(|_|bad())?;
    if raw.get("error").is_some()||raw.get("continue").is_some()||
       raw["parse"]["pageid"].as_u64()!=Some(page)||
       raw["parse"]["revid"].as_u64()!=Some(rev){return Err(bad());}
    let rows=raw["parse"]["links"].as_array().ok_or_else(bad)?;
    let mut out=Vec::with_capacity(rows.len());
    for (ordinal,row) in rows.iter().enumerate(){
        let ns=row["ns"].as_i64().ok_or_else(bad)?;
        let title=row["title"].as_str().or_else(||row["*"].as_str()).filter(|s|
            !s.trim().is_empty()&&!s.chars().any(char::is_control)).ok_or_else(bad)?;
        let exists=match row.get("exists"){
            Some(Value::Bool(v))=>Some(*v),
            Some(Value::String(v)) if v.is_empty()=>Some(true),
            None=>None,
            _=>return Err(bad()),
        };
        // Missing existence flag is unresolved, not proof of nonexistence.
        let target=if ns==0{Some(format!("https://{host}/wiki/{}",path_segment(&title.replace(' ',"_"))))}else{None};
        out.push(json!({"ordinal":ordinal,"namespace":ns,"title":title,
            "provider_exists":exists,"candidate_route":target,
            "eligible_main_namespace":ns==0,"original":row}));
    }
    Ok(json!({"schema":"slr.wikipedia-revision-link-inventory.v1",
        "original_revision_ref":expected_ref,"original_content_digest_ref":original["content_digest_ref"],
        "site":host,"page_id":page,"revision_id":rev,
        "response_sha256":hex_digest(&Sha256::digest(bytes)),
        "rows":out,"candidate_only":true,"identity_paid":false,"world_truth_paid":false,
        "historical_template_state_verified":false,"original_span_inverse_paid":false,
        "unlinked_mentions_covered":false,"all_page_bearing_targets_paid":false}))
}

/// Reopen the exact acquired original before requesting its parse links.
/// Network authority remains with the explicitly authorized caller.
pub fn fetch_revision_links(original:&Value,original_response:&[u8])
    ->Result<(Value,Vec<u8>),ProviderError>{
    let route=original["candidate_route"].as_str().ok_or_else(bad)?;
    let page=original["page_id"].as_u64().ok_or_else(bad)?;
    let rev=original["revision_id"].as_u64().ok_or_else(bad)?;
    let (reopened,_)=parse_exact_article_revision(route,page,rev,original_response)?;
    if ["original_revision_ref","content_digest_ref","response_sha256","site","page_id","revision_id","candidate_only","identity_paid","world_truth_paid"]
        .iter().any(|key|original[*key]!=reopened[*key]){return Err(bad());}
    let (host,_)=route_parts(route)?;
    let bytes=response_bytes(ureq::get(&format!("https://{host}/w/api.php"))
        .query("action","parse").query("format","json").query("formatversion","2")
        .query("oldid",&rev.to_string()).query("prop","links|revid"))?;
    let receipt=parse_revision_links(original,&bytes)?;
    Ok((receipt,bytes))
}

#[cfg(test)]
mod link_inventory_tests{
    use super::*;
    #[test]
    fn links_retain_namespace_missing_and_original_rows(){
        let route="https://en.wikipedia.org/wiki/Example";
        let raw=br#"{"query":{"pages":[{"ns":0,"pageid":10,"title":"Example","revisions":[{"revid":20,"timestamp":"2020-01-01T00:00:00Z","slots":{"main":{"contentmodel":"wikitext","content":"example"}}}]}]}}"#;
        let (original,_)=parse_exact_article_revision(route,10,20,raw).unwrap();
        let links=br#"{"parse":{"pageid":10,"revid":20,"links":[{"ns":0,"title":"Rice","exists":true},{"ns":0,"title":"Unknown"},{"ns":14,"title":"Category:Example","exists":true}]}}"#;
        let v=parse_revision_links(&original,links).unwrap();
        assert_eq!(v["rows"].as_array().unwrap().len(),3);
        assert_eq!(v["rows"][0]["candidate_route"],"https://en.wikipedia.org/wiki/Rice");
        assert!(v["rows"][1]["provider_exists"].is_null());
        assert!(v["rows"][2]["candidate_route"].is_null());
        assert_eq!(v["original_span_inverse_paid"],false);
        assert!(parse_revision_links(&original,br#"{"parse":{"pageid":10,"revid":21,"links":[]}}"#).is_err());
        assert!(parse_revision_links(&original,br#"{"continue":{},"parse":{"pageid":10,"revid":20,"links":[]}}"#).is_err());
    }
}

#[cfg(test)]
mod discovery_subject_tests{
    use super::*;
    #[test]
    fn subject_is_exact_acquisition_metadata_not_historical_identity(){
        let raw=json!({"query":{"pages":[{"ns":0,"pageid":10,"title":"Bush",
            "revisions":[{"revid":20}],"pageprops":{"wikibase_item":"Q207"}}]}});
        let bytes=serde_json::to_vec(&raw).unwrap();
        let receipt=json!({"page_id":10,"revision_id":20,"discovery_title":"Bush","redirects":null,
            "discovery_response_sha256":hex_digest(&Sha256::digest(&bytes)),
            "discovery_page_subject_qid":"Q207"});
        assert_eq!(reopen_discovery_page_subject(&receipt,&bytes).unwrap(),Some("Q207".into()));
        let mut bad=receipt.clone();bad["discovery_page_subject_qid"]=json!("Q23505");
        assert!(reopen_discovery_page_subject(&bad,&bytes).is_err());
        bad=receipt;bad["revision_id"]=json!(21);
        assert!(reopen_discovery_page_subject(&bad,&bytes).is_err());
    }
}
