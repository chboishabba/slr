use std::io::Read;

use serde_json::Value;

use super::{fetch_entity_rdf_revision_receipt, valid_qid, AcquiredEntityRdf, ProviderError};

const MAX_REVISION_LOOKUP_BYTES: usize = 1 << 20;

/// Parse an exact MediaWiki latest-revision coordinate for one Wikidata QID.
///
/// This returns only the revision id. The caller must subsequently acquire the
/// exact RDF revision before using any content as a durable source manifestation.
pub fn parse_latest_revision_id(qid: &str, json: &[u8]) -> Result<u64, ProviderError> {
    if !valid_qid(qid) {
        return Err(ProviderError::InvalidInput(format!("invalid QID {qid}")));
    }
    if json.len() > MAX_REVISION_LOOKUP_BYTES {
        return Err(ProviderError::InvalidInput(
            "latest-revision response exceeds size limit".into(),
        ));
    }

    let value: Value = serde_json::from_slice(json).map_err(|error| {
        ProviderError::InvalidInput(format!("invalid latest-revision JSON: {error}"))
    })?;
    let pages = value
        .get("query")
        .and_then(|query| query.get("pages"))
        .and_then(Value::as_array)
        .ok_or_else(|| ProviderError::InvalidInput("latest-revision response has no pages".into()))?;

    let page = pages
        .iter()
        .find(|page| page.get("title").and_then(Value::as_str) == Some(qid))
        .ok_or_else(|| {
            ProviderError::InvalidInput(format!(
                "latest-revision response does not contain requested QID {qid}"
            ))
        })?;
    let revision_id = page
        .get("revisions")
        .and_then(Value::as_array)
        .and_then(|revisions| revisions.first())
        .and_then(|revision| revision.get("revid"))
        .and_then(Value::as_u64)
        .filter(|revision_id| *revision_id > 0)
        .ok_or_else(|| {
            ProviderError::InvalidInput(format!(
                "latest-revision response has no positive revision for {qid}"
            ))
        })?;

    Ok(revision_id)
}

pub fn latest_revision_api_url(qid: &str) -> Result<String, ProviderError> {
    if !valid_qid(qid) {
        return Err(ProviderError::InvalidInput(format!("invalid QID {qid}")));
    }
    Ok(format!(
        "https://www.wikidata.org/w/api.php?action=query&format=json&formatversion=2&prop=revisions&rvprop=ids&titles={qid}"
    ))
}

pub fn fetch_latest_revision_id(qid: &str) -> Result<u64, ProviderError> {
    let agent=ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(30)).build();
    fetch_latest_revision_id_on(&agent,qid)
}

pub(crate) fn fetch_latest_revision_id_on(agent:&ureq::Agent,qid:&str)->Result<u64,ProviderError>{
    let url = latest_revision_api_url(qid)?;
    let response = agent.get(&url)
        .query("maxlag","5")
        .set("Accept", "application/json")
        .set("User-Agent",crate::RETRIEVAL_USER_AGENT)
        .call()?;
    let retry_after=response.header("Retry-After").and_then(|v|v.parse::<u64>().ok());
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take((MAX_REVISION_LOOKUP_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_REVISION_LOOKUP_BYTES {
        return Err(ProviderError::InvalidInput(
            "latest-revision response exceeds size limit".into(),
        ));
    }
    crate::check_action_api_deferral(&bytes,retry_after)?;
    parse_latest_revision_id(qid, &bytes)
}

/// Discover the current revision coordinate, then reacquire that exact RDF
/// manifestation. `latest` is therefore a lookup step only; the returned
/// semantic artifact is always revision-pinned.
pub fn fetch_latest_entity_rdf_revision_receipt(
    qid: &str,
) -> Result<AcquiredEntityRdf, ProviderError> {
    let revision_id = fetch_latest_revision_id(qid)?;
    fetch_entity_rdf_revision_receipt(qid, revision_id)
}

/// Parse the immediately preceding revision from a bounded MediaWiki revision
/// history response. The response must contain the requested starting revision
/// and at least one strictly older positive revision id.
pub fn parse_previous_revision_id(
    qid: &str,
    starting_revision_id: u64,
    json: &[u8],
) -> Result<u64, ProviderError> {
    if !valid_qid(qid) {
        return Err(ProviderError::InvalidInput(format!("invalid QID {qid}")));
    }
    if starting_revision_id == 0 {
        return Err(ProviderError::InvalidInput(
            "starting revision ID must be greater than zero".into(),
        ));
    }
    if json.len() > MAX_REVISION_LOOKUP_BYTES {
        return Err(ProviderError::InvalidInput(
            "revision-history response exceeds size limit".into(),
        ));
    }

    let value: Value = serde_json::from_slice(json).map_err(|error| {
        ProviderError::InvalidInput(format!("invalid revision-history JSON: {error}"))
    })?;
    let pages = value
        .get("query")
        .and_then(|query| query.get("pages"))
        .and_then(Value::as_array)
        .ok_or_else(|| {
            ProviderError::InvalidInput("revision-history response has no pages".into())
        })?;
    let page = pages
        .iter()
        .find(|page| page.get("title").and_then(Value::as_str) == Some(qid))
        .ok_or_else(|| {
            ProviderError::InvalidInput(format!(
                "revision-history response does not contain requested QID {qid}"
            ))
        })?;
    let revisions = page
        .get("revisions")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            ProviderError::InvalidInput(format!(
                "revision-history response has no revisions for {qid}"
            ))
        })?;

    let mut saw_start = false;
    for revision in revisions {
        let Some(revid) = revision.get("revid").and_then(Value::as_u64) else {
            continue;
        };
        if revid == starting_revision_id {
            saw_start = true;
            continue;
        }
        if saw_start && revid > 0 && revid < starting_revision_id {
            return Ok(revid);
        }
    }

    Err(ProviderError::InvalidInput(format!(
        "revision-history response has no predecessor for {qid} at {starting_revision_id}"
    )))
}

pub fn previous_revision_api_url(
    qid: &str,
    starting_revision_id: u64,
) -> Result<String, ProviderError> {
    if !valid_qid(qid) {
        return Err(ProviderError::InvalidInput(format!("invalid QID {qid}")));
    }
    if starting_revision_id == 0 {
        return Err(ProviderError::InvalidInput(
            "starting revision ID must be greater than zero".into(),
        ));
    }
    Ok(format!(
        "https://www.wikidata.org/w/api.php?action=query&format=json&formatversion=2&prop=revisions&rvprop=ids&rvdir=older&rvstartid={starting_revision_id}&rvlimit=2&titles={qid}"
    ))
}

pub fn fetch_previous_revision_id(
    qid: &str,
    starting_revision_id: u64,
) -> Result<u64, ProviderError> {
    let url = previous_revision_api_url(qid, starting_revision_id)?;
    let response = ureq::get(&url)
        .set("Accept", "application/json")
        .set(
            "User-Agent",
            "SensibLaw-SLR/0.1 (typed previous-revision coordinate lookup)",
        )
        .call()?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take((MAX_REVISION_LOOKUP_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_REVISION_LOOKUP_BYTES {
        return Err(ProviderError::InvalidInput(
            "revision-history response exceeds size limit".into(),
        ));
    }
    parse_previous_revision_id(qid, starting_revision_id, &bytes)
}

 
/// One revision-coordinate request for distinct exact titles. Missing or
/// invalid pages remain unresolved; never substitute a redirected title.
pub fn parse_latest_revision_batch(qids:&[String],bytes:&[u8])
    ->Result<std::collections::BTreeMap<String,u64>,ProviderError>{
    use std::collections::{BTreeMap,BTreeSet};
    let bad=||ProviderError::InvalidInput("invalid bounded batch revision response".into());
    let wanted:BTreeSet<&str>=qids.iter().map(String::as_str).collect();
    if qids.is_empty()||qids.len()>50||wanted.len()!=qids.len()
        ||!wanted.iter().all(|q|valid_qid(q))||bytes.len()>MAX_REVISION_LOOKUP_BYTES{return Err(bad());}
    let value:Value=serde_json::from_slice(bytes).map_err(|_|bad())?;
    if value.get("error").is_some()||value.get("continue").is_some(){return Err(bad());}
    let pages=value["query"]["pages"].as_array().ok_or_else(bad)?;
    let mut seen=BTreeSet::new();let mut out=BTreeMap::new();
    for page in pages{
        let title=page["title"].as_str().ok_or_else(bad)?;
        if !wanted.contains(title)||!seen.insert(title){return Err(bad());}
        if page.get("missing").is_some()||page.get("invalid").is_some(){continue;}
        let revs=page["revisions"].as_array().ok_or_else(bad)?;
        if revs.len()!=1{return Err(bad());}
        let rev=revs[0]["revid"].as_u64().filter(|n|*n>0).ok_or_else(bad)?;
        out.insert(title.to_owned(),rev);
    }
    if seen!=wanted{return Err(bad());}
    Ok(out)
}
pub(crate) fn fetch_latest_revision_batch_on(agent:&ureq::Agent,qids:&[String])
    ->Result<std::collections::BTreeMap<String,u64>,ProviderError>{
    let mut distinct=std::collections::BTreeSet::new();
    if qids.is_empty()||qids.len()>50||!qids.iter().all(|q|valid_qid(q)&&distinct.insert(q)){
        return Err(ProviderError::InvalidInput("invalid revision batch coordinates".into()));
    }
    let response=agent.get("https://www.wikidata.org/w/api.php")
        .query("action","query").query("format","json").query("formatversion","2")
        .query("prop","revisions").query("rvprop","ids").query("titles",&qids.join("|"))
        .query("maxlag","5").set("Accept","application/json")
        .set("User-Agent",crate::RETRIEVAL_USER_AGENT).call()?;
    let retry_after=response.header("Retry-After").and_then(|v|v.parse::<u64>().ok());
    let mut bytes=Vec::new();
    response.into_reader().take((MAX_REVISION_LOOKUP_BYTES+1) as u64).read_to_end(&mut bytes)?;
    if bytes.len()>MAX_REVISION_LOOKUP_BYTES{return Err(ProviderError::InvalidInput("revision batch exceeds byte cap".into()));}
    crate::check_action_api_deferral(&bytes,retry_after)?;
    parse_latest_revision_batch(qids,&bytes)
}
#[cfg(test)]
mod batch_revision_tests{
    use super::*;
    #[test]
    fn exact_title_order_independent_and_missing_not_paid(){
        let keys=vec!["Q1".to_owned(),"Q2".to_owned(),"Q3".to_owned()];
        let good=br#"{"query":{"pages":[{"title":"Q3","missing":true},{"title":"Q2","revisions":[{"revid":22}]},{"title":"Q1","revisions":[{"revid":11}]}]}}"#;
        let result=parse_latest_revision_batch(&keys,good).unwrap();
        assert_eq!(result.get("Q1"),Some(&11));assert_eq!(result.get("Q2"),Some(&22));assert!(!result.contains_key("Q3"));
        for bad in [
            br#"{"query":{"pages":[{"title":"Q1","revisions":[{"revid":11}]}]}}"#.as_slice(),
            br#"{"query":{"pages":[{"title":"Q1","revisions":[{"revid":11}]},{"title":"Q1","revisions":[{"revid":11}]},{"title":"Q3","missing":true}]}}"#.as_slice(),
            br#"{"error":{"code":"maxlag"}}"#.as_slice(),
            br#"{"continue":{"rvcontinue":"x"},"query":{"pages":[]}}"#.as_slice(),
        ]{assert!(parse_latest_revision_batch(&keys,bad).is_err());}
    }
}
