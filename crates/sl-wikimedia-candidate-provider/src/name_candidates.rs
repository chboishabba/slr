//! Search is retrieval only. A provider hit is not a resolved identity.
use crate::{ProviderError,valid_qid,hex_digest};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::io::Read;
use std::collections::BTreeSet;
const LIMIT:usize=1<<20;

pub fn parse_name_search_candidates(literal:&str,language:&str,bytes:&[u8])
    ->Result<Value,ProviderError>{
    let bad=||ProviderError::InvalidInput("invalid bounded name search response".into());
    if literal.trim().is_empty()||literal.chars().count()>256||
        language.is_empty()||language.len()>20||
        !language.bytes().all(|b|b.is_ascii_lowercase()||b==b'-')||bytes.len()>LIMIT{return Err(bad());}
    let raw:Value=serde_json::from_slice(bytes).map_err(|_|bad())?;
    if raw.get("error").is_some()||raw["success"]!=1{return Err(bad());}
    if let Some(next)=raw.get("search-continue"){
        if !next.is_null()&&next.as_u64().filter(|n|*n>0).is_none(){return Err(bad());}
    }
    let hits=raw["search"].as_array().ok_or_else(bad)?;
    if hits.len()>10{return Err(bad());}
    let mut seen=BTreeSet::new();
    let mut rows=Vec::new();
    for (rank,hit) in hits.iter().enumerate(){
        let id=hit["id"].as_str().filter(|s|valid_qid(s)).ok_or_else(bad)?;
        if !seen.insert(id){return Err(bad());}
        rows.push(json!({"qid_candidate":id,"provider_rank":rank,
            "original_search_hit":hit,"identity_paid":false}));
    }
    Ok(json!({"schema":"slr.wikimedia-name-search-candidates.v1",
        "search_literal":literal,"language":language,
        "response_sha256":hex_digest(&Sha256::digest(bytes)),
        "provider":"wikidata:wbsearchentities","requested_limit":10,
        "provider_continuation":raw.get("search-continue"),
        "candidates":rows,"candidate_only":true,"identity_paid":false,
        "exhaustive_identity_search_paid":false,"world_truth_paid":false}))
}

pub fn fetch_name_search_candidates(literal:&str,language:&str)->Result<(Value,Vec<u8>),ProviderError>{
    fetch_name_search_candidates_page(literal,language,None)
}

/// Continue the original provider workset, not a new rank-one search.
/// Caller retains and validates the request offset and original response.
pub fn fetch_name_search_candidates_page(literal:&str,language:&str,offset:Option<u64>)
    ->Result<(Value,Vec<u8>),ProviderError>{
    let agent=ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(30)).build();
    fetch_name_search_candidates_page_on(&agent,literal,language,offset)
}

pub(crate) fn fetch_name_search_candidates_page_on(agent:&ureq::Agent,literal:&str,language:&str,offset:Option<u64>)
    ->Result<(Value,Vec<u8>),ProviderError>{
    if literal.trim().is_empty()||literal.chars().count()>256||
        language.is_empty()||language.len()>20||
        !language.bytes().all(|b|b.is_ascii_lowercase()||b==b'-'){
        return Err(ProviderError::InvalidInput("invalid name search coordinate".into()));
    }
    let mut request=agent.get("https://www.wikidata.org/w/api.php")
        .query("action","wbsearchentities").query("search",literal)
        .query("language",language).query("uselang",language)
        .query("type","item").query("limit","10").query("format","json")
        .query("maxlag","5")
        .set("User-Agent",crate::RETRIEVAL_USER_AGENT);
    if let Some(n)=offset{
        if n==0{return Err(ProviderError::InvalidInput("invalid continuation offset".into()));}
        request=request.query("continue",&n.to_string());
    }
    let response=request.call()?;
    let retry_after=response.header("Retry-After").and_then(|v|v.parse::<u64>().ok());
    let mut bytes=Vec::new();
    response.into_reader().take((LIMIT+1) as u64).read_to_end(&mut bytes)?;
    if bytes.len()<=LIMIT{crate::check_action_api_deferral(&bytes,retry_after)?;}
    let result=parse_name_search_candidates(literal,language,&bytes)?;
    Ok((result,bytes))
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn alternatives_retained_no_identity_or_first_selection(){
        let b=br#"{"success":1,"search":[{"id":"Q1","label":"Same"},{"id":"Q2","label":"Same"}],"search-continue":10}"#;
        let v=parse_name_search_candidates("Same","en",b).unwrap();
        assert_eq!(v["candidates"].as_array().unwrap().len(),2);
        assert_eq!(v["identity_paid"],false);
        assert_eq!(v["provider_continuation"],10);
        assert!(parse_name_search_candidates("Same","en",br#"{"success":1,"search":[{"id":"Q1"},{"id":"Q1"}]}"#).is_err());
    }
}
