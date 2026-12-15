mod article_revision;
pub use article_revision::{fetch_selected_article_rendering,fetch_selected_article_revision,
    parse_exact_article_rendering,parse_exact_article_revision,fetch_revision_rendering,
    parse_revision_rendering,parse_revision_links,fetch_revision_links,reopen_discovery_page_subject};
mod name_candidates;
pub use name_candidates::{parse_name_search_candidates,fetch_name_search_candidates,fetch_name_search_candidates_page};
mod latest_revision;
mod historical_zobject;
mod historical_graph;
pub use historical_graph::{resolve_historical_graph,resolve_historical_graph_targeted,evaluate_composition_candidate,evaluate_composition_with_language,inspect_composition_envelope,inspect_historical_tester_contracts,inspect_abstract_call_types,inspect_execution_demands,resolve_historical_graph_with_language,inspect_root_tester_runs,inspect_root_validator_runs,inspect_person_lookup_requests,inspect_person_lookup_envelope,inspect_root_tester_envelopes,inspect_branch_execution_demands};
pub use historical_zobject::{fetch_historical_zobject,parse_historical_zobject,HistoricalZObject};

pub use latest_revision::{
    fetch_latest_entity_rdf_revision_receipt, fetch_latest_revision_id,
    fetch_previous_revision_id, latest_revision_api_url, parse_latest_revision_id,
    parse_previous_revision_id, previous_revision_api_url,
};

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use sensiblaw_route_selector::{
    encode_route_candidate, ProducerFamily, RouteCandidate, RouteFamily, RouteSelectorError,
};
use sha2::{Digest, Sha256};
use std::io::{BufRead, Read, Write};
use thiserror::Error;

const ENTITY_PREFIX: &str = "http://www.wikidata.org/entity/";
const ENWIKI_ROOT: &str = "https://en.wikipedia.org/";
const MAX_RDF_BYTES: usize = 64 << 20;

#[derive(Debug, Error)]
pub enum ProviderError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("route candidate error: {0}")]
    Route(#[from] RouteSelectorError),
    #[error("rdf/xml error: {0}")]
    Xml(#[from] quick_xml::Error),
    #[error("network error: {0}")]
    Network(Box<ureq::Error>),
    #[error("invalid provider input: {0}")]
    InvalidInput(String),
    #[error("provider deferred request: {reason}")]
    Deferred{reason:String,retry_after_seconds:Option<u64>},
}

impl From<ureq::Error> for ProviderError {
    fn from(error: ureq::Error) -> Self { Self::Network(Box::new(error)) }
}

impl ProviderError {
    #[must_use]
    pub fn network_status_code(&self) -> Option<u16> {
        match self {
            Self::Network(error) => match error.as_ref() {
                ureq::Error::Status(code, _) => Some(*code),
                ureq::Error::Transport(_) => None,
            },
            _ => None,
        }
    }

    #[must_use]
    pub fn network_retry_after_seconds(&self) -> Option<f64> {
        match self {
            Self::Deferred{retry_after_seconds,..}=>retry_after_seconds.map(|v|v as f64),
            Self::Network(error) => match error.as_ref() {
                ureq::Error::Status(_, response) => response
                    .header("Retry-After")
                    .and_then(|raw| raw.parse::<f64>().ok())
                    .map(|seconds| seconds.max(0.0)),
                ureq::Error::Transport(_) => None,
            },
            _ => None,
        }
    }

    #[must_use]
    pub fn network_is_retryable(&self) -> bool {
        match self {
            Self::Deferred{..}=>true,
            Self::Network(error) => match error.as_ref() {
                ureq::Error::Status(code, _) => matches!(*code, 429 | 502 | 503 | 504),
                ureq::Error::Transport(_) => true,
            },
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderReceipt {
    pub direct_property_candidates: u64,
    pub wikipedia_article_candidates: u64,
    pub producer_search_candidates: u64,
    pub parser_repair_candidates: u64,
    pub rdf_xml: bool,
    pub json_transport: bool,
    pub regex_parser: bool,
    pub route_candidate_is_claim_truth: bool,
    pub semantic_promotion: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MultilingualArticleProjectionReceipt {
    pub wikipedia_article_candidates: u64,
    pub candidate_only: bool,
    pub semantic_promotion: bool,
    pub same_qid_creates_semantic_equivalence: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcquiredEntityRdf {
    pub qid: String,
    pub revision_id: u64,
    pub source_revision_ref: String,
    pub content_digest_ref: String,
    pub rdf_bytes: Vec<u8>,
    pub candidate_only: bool,
    pub semantic_promotion: bool,
}

fn valid_qid(value: &str) -> bool {
    let Some(rest) = value.strip_prefix('Q') else { return false; };
    !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit())
}

fn hex_digest(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

pub fn entity_data_rdf_url(qid: &str) -> Result<String, ProviderError> {
    if !valid_qid(qid) {
        return Err(ProviderError::InvalidInput(format!("invalid QID {qid}")));
    }
    Ok(format!("https://www.wikidata.org/wiki/Special:EntityData/{qid}.rdf"))
}

pub fn entity_data_rdf_revision_url(qid: &str, revision_id: u64) -> Result<String, ProviderError> {
    if revision_id == 0 {
        return Err(ProviderError::InvalidInput("revision ID must be greater than zero".into()));
    }
    let base = entity_data_rdf_url(qid)?;
    Ok(format!("{base}?revision={revision_id}"))
}

pub fn entity_revision_receipt_from_rdf(
    qid: &str,
    revision_id: u64,
    rdf_bytes: Vec<u8>,
) -> Result<AcquiredEntityRdf, ProviderError> {
    if !valid_qid(qid) {
        return Err(ProviderError::InvalidInput(format!("invalid QID {qid}")));
    }
    if revision_id == 0 {
        return Err(ProviderError::InvalidInput("revision ID must be greater than zero".into()));
    }
    if rdf_bytes.len() > MAX_RDF_BYTES {
        return Err(ProviderError::InvalidInput("RDF entity document exceeds size limit".into()));
    }
    let digest = Sha256::digest(&rdf_bytes);
    Ok(AcquiredEntityRdf {
        qid: qid.to_owned(),
        revision_id,
        source_revision_ref: format!("wikidata:{qid}:oldid:{revision_id}"),
        content_digest_ref: format!("sha256:{}", hex_digest(&digest)),
        rdf_bytes,
        candidate_only: true,
        semantic_promotion: false,
    })
}

fn attribute_value(start: &BytesStart<'_>, key: &[u8]) -> Result<Option<String>, ProviderError> {
    for attribute in start.attributes().with_checks(false) {
        let attribute = attribute.map_err(|error| ProviderError::InvalidInput(error.to_string()))?;
        if attribute.key.as_ref() == key {
            return Ok(Some(String::from_utf8(attribute.value.into_owned())
                .map_err(|_| ProviderError::InvalidInput("attribute is not UTF-8".into()))?));
        }
    }
    Ok(None)
}

fn qid_from_entity_uri(uri: &str) -> Option<String> {
    let qid = uri.strip_prefix(ENTITY_PREFIX)?;
    valid_qid(qid).then(|| qid.to_owned())
}

fn property_specificity(property: &str) -> Option<u32> {
    match property {
        "P31" | "P279" | "P4006" => Some(5),
        "P361" | "P527" => Some(4),
        "P131" | "P17" | "P1269" | "P1001" | "P710" | "P4884" | "P1594" => Some(3),
        _ => None,
    }
}

fn property_producer(property: &str) -> Option<ProducerFamily> {
    match property {
        "P31" | "P279" => Some(ProducerFamily::ClassificationEvidence),
        "P4006" => Some(ProducerFamily::AuthoritySource),
        "P361" | "P527" | "P131" | "P17" | "P1269" | "P1001" | "P710" | "P4884" | "P1594" => Some(ProducerFamily::IdentitySource),
        _ => None,
    }
}

fn direct_property_candidate(root_qid: &str, property: &str, target_qid: &str) -> Option<RouteCandidate> {
    Some(RouteCandidate {
        candidate_id: format!("wikidata:{root_qid}:{property}:{target_qid}"),
        producer: property_producer(property)?,
        route_family: RouteFamily::WikidataProperty,
        source_ref: root_qid.to_owned(),
        target_ref: target_qid.to_owned(),
        property_ref: property.to_owned(),
        cross_language_gap_coverage: 0,
        source_surface_support: 0,
        root_qid_support: 1,
        typed_property_support: 1,
        route_specificity: property_specificity(property)?,
        yield_history_observed: 0,
        prior_contracted_old_gaps: 0,
        prior_retired_obligations: 0,
        prior_new_gap_atoms: 0,
        prior_network_requests: 0,
    })
}

fn article_candidate(root_qid: &str, article_url: &str) -> RouteCandidate {
    RouteCandidate {
        candidate_id: format!("wikipedia-article:{root_qid}:{article_url}"),
        producer: ProducerFamily::ArticleSemantic,
        route_family: RouteFamily::WikipediaArticle,
        source_ref: root_qid.to_owned(),
        target_ref: article_url.to_owned(),
        property_ref: String::new(),
        cross_language_gap_coverage: 0,
        source_surface_support: 1,
        root_qid_support: 1,
        typed_property_support: 0,
        route_specificity: 4,
        yield_history_observed: 0,
        prior_contracted_old_gaps: 0,
        prior_retired_obligations: 0,
        prior_new_gap_atoms: 0,
        prior_network_requests: 0,
    }
}

fn multilingual_article_candidate(root_qid: &str, article_url: &str) -> RouteCandidate {
    let mut candidate = article_candidate(root_qid, article_url);
    candidate.cross_language_gap_coverage = 1;
    candidate
}

fn wikipedia_root(value: &str) -> bool {
    let Some(host) = value
        .strip_prefix("https://")
        .and_then(|rest| rest.strip_suffix('/'))
    else {
        return false;
    };
    let Some(language) = host.strip_suffix(".wikipedia.org") else {
        return false;
    };
    !language.is_empty()
        && language
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

fn search_candidate(root_qid: &str, producer: ProducerFamily, route_family: RouteFamily, label: &str) -> RouteCandidate {
    RouteCandidate {
        candidate_id: format!("search:{root_qid}:{label}"),
        producer,
        route_family,
        source_ref: root_qid.to_owned(),
        target_ref: format!("search:{label}:{root_qid}"),
        property_ref: String::new(),
        cross_language_gap_coverage: 0,
        source_surface_support: 0,
        root_qid_support: 1,
        typed_property_support: 0,
        route_specificity: 1,
        yield_history_observed: 0,
        prior_contracted_old_gaps: 0,
        prior_retired_obligations: 0,
        prior_new_gap_atoms: 0,
        prior_network_requests: 0,
    }
}

fn parser_repair_candidate(root_qid: &str) -> RouteCandidate {
    search_candidate(root_qid, ProducerFamily::ParserRepair, RouteFamily::ParserRepair, "parser-repair")
}

fn emit_search_candidates<W: Write>(root_qid: &str, writer: &mut W) -> Result<u64, ProviderError> {
    let rows = [
        search_candidate(root_qid, ProducerFamily::IdentitySource, RouteFamily::PrimarySourceSearch, "identity-source"),
        search_candidate(root_qid, ProducerFamily::AuthoritySource, RouteFamily::PrimarySourceSearch, "authority-source"),
        search_candidate(root_qid, ProducerFamily::MechanismEvidence, RouteFamily::PrimarySourceSearch, "mechanism-evidence"),
        search_candidate(root_qid, ProducerFamily::MeasurementEvidence, RouteFamily::MeasurementSourceSearch, "measurement-evidence"),
        search_candidate(root_qid, ProducerFamily::ComparatorEvidence, RouteFamily::ComparatorSourceSearch, "comparator-evidence"),
    ];
    for row in &rows { encode_route_candidate(writer, row)?; }
    Ok(rows.len() as u64)
}

fn process_xml<R: BufRead, W: Write>(root_qid: &str, reader: R, writer: &mut W) -> Result<(u64, u64), ProviderError> {
    let mut xml = Reader::from_reader(reader);
    xml.config_mut().trim_text(true);
    let mut buffer = Vec::new();
    let mut current_entity: Option<String> = None;
    let mut current_article_url: Option<String> = None;
    let mut current_article_is_article = false;
    let mut article_about_root = false;
    let mut article_is_enwiki = false;
    let mut direct_count = 0u64;
    let mut article_count = 0u64;

    loop {
        match xml.read_event_into(&mut buffer)? {
            Event::Start(start) => match start.name().as_ref() {
                b"rdf:Description" => {
                    let about = attribute_value(&start, b"rdf:about")?;
                    current_entity = about.as_deref().and_then(qid_from_entity_uri);
                    current_article_url = about;
                    current_article_is_article = false;
                    article_about_root = false;
                    article_is_enwiki = false;
                }
                b"schema:Article" => {
                    current_article_url = attribute_value(&start, b"rdf:about")?;
                    current_article_is_article = true;
                    article_about_root = false;
                    article_is_enwiki = false;
                }
                _ => {}
            },
            Event::Empty(empty) => {
                let name = empty.name();
                let raw = name.as_ref();
                if let Some(property) = std::str::from_utf8(raw).ok().and_then(|value| value.strip_prefix("wdt:")) {
                    if current_entity.as_deref() == Some(root_qid) && property_specificity(property).is_some() {
                        if let Some(target) = attribute_value(&empty, b"rdf:resource")?.and_then(|value| qid_from_entity_uri(&value)) {
                            if let Some(row) = direct_property_candidate(root_qid, property, &target) {
                                encode_route_candidate(writer, &row)?;
                                direct_count += 1;
                            }
                        }
                    }
                } else if raw == b"rdf:type" && current_article_url.is_some() {
                    current_article_is_article = attribute_value(&empty, b"rdf:resource")?.as_deref() == Some("http://schema.org/Article");
                } else if raw == b"schema:about" && current_article_url.is_some() {
                    article_about_root = attribute_value(&empty, b"rdf:resource")?.and_then(|value| qid_from_entity_uri(&value)).as_deref() == Some(root_qid);
                } else if raw == b"schema:isPartOf" && current_article_url.is_some() {
                    article_is_enwiki = attribute_value(&empty, b"rdf:resource")?.as_deref() == Some(ENWIKI_ROOT);
                }
            }
            Event::End(end) => match end.name().as_ref() {
                b"rdf:Description" => {
                    if current_article_is_article && article_about_root && article_is_enwiki {
                        if let Some(url) = current_article_url.as_deref() {
                            encode_route_candidate(writer, &article_candidate(root_qid, url))?;
                            article_count += 1;
                        }
                    }
                    current_entity = None;
                    current_article_url = None;
                    current_article_is_article = false;
                    article_about_root = false;
                    article_is_enwiki = false;
                }
                b"schema:Article" => {
                    if article_about_root && article_is_enwiki {
                        if let Some(url) = current_article_url.as_deref() {
                            encode_route_candidate(writer, &article_candidate(root_qid, url))?;
                            article_count += 1;
                        }
                    }
                    current_article_url = None;
                    current_article_is_article = false;
                    article_about_root = false;
                    article_is_enwiki = false;
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
        buffer.clear();
    }
    Ok((direct_count, article_count))
}

/// Emit every language-specific Wikipedia article surface attached to one
/// exact Wikidata RDF manifestation. All surfaces are peer candidates:
/// shared QID identity never establishes translation or semantic equivalence.
pub fn emit_multilingual_wikipedia_candidates_from_rdf<R: Read, W: Write>(
    root_qid: &str,
    mut rdf: R,
    writer: &mut W,
) -> Result<MultilingualArticleProjectionReceipt, ProviderError> {
    if !valid_qid(root_qid) {
        return Err(ProviderError::InvalidInput(format!("invalid QID {root_qid}")));
    }
    let mut bytes = Vec::new();
    rdf.by_ref()
        .take((MAX_RDF_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_RDF_BYTES {
        return Err(ProviderError::InvalidInput(
            "RDF entity document exceeds size limit".into(),
        ));
    }

    let mut xml = Reader::from_reader(std::io::Cursor::new(bytes));
    xml.config_mut().trim_text(true);
    let mut buffer = Vec::new();
    let mut current_article_url: Option<String> = None;
    let mut current_article_is_article = false;
    let mut article_about_root = false;
    let mut article_is_wikipedia = false;
    let mut count = 0u64;

    loop {
        match xml.read_event_into(&mut buffer)? {
            Event::Start(start) => match start.name().as_ref() {
                b"rdf:Description" | b"schema:Article" => {
                    current_article_url = attribute_value(&start, b"rdf:about")?;
                    current_article_is_article = start.name().as_ref() == b"schema:Article";
                    article_about_root = false;
                    article_is_wikipedia = false;
                }
                _ => {}
            },
            Event::Empty(empty) => {
                let raw = empty.name();
                match raw.as_ref() {
                    b"rdf:type" if current_article_url.is_some() => {
                        current_article_is_article =
                            attribute_value(&empty, b"rdf:resource")?.as_deref()
                                == Some("http://schema.org/Article");
                    }
                    b"schema:about" if current_article_url.is_some() => {
                        article_about_root = attribute_value(&empty, b"rdf:resource")?
                            .and_then(|value| qid_from_entity_uri(&value))
                            .as_deref()
                            == Some(root_qid);
                    }
                    b"schema:isPartOf" if current_article_url.is_some() => {
                        article_is_wikipedia = attribute_value(&empty, b"rdf:resource")?
                            .as_deref()
                            .is_some_and(wikipedia_root);
                    }
                    _ => {}
                }
            }
            Event::End(end)
                if matches!(end.name().as_ref(), b"rdf:Description" | b"schema:Article") =>
            {
                if current_article_is_article && article_about_root && article_is_wikipedia {
                    if let Some(url) = current_article_url.as_deref() {
                        encode_route_candidate(
                            writer,
                            &multilingual_article_candidate(root_qid, url),
                        )?;
                        count += 1;
                    }
                }
                current_article_url = None;
                current_article_is_article = false;
                article_about_root = false;
                article_is_wikipedia = false;
            }
            Event::Eof => break,
            _ => {}
        }
        buffer.clear();
    }

    Ok(MultilingualArticleProjectionReceipt {
        wikipedia_article_candidates: count,
        candidate_only: true,
        semantic_promotion: false,
        same_qid_creates_semantic_equivalence: false,
    })
}

pub fn emit_candidates_from_rdf<R: Read, W: Write>(root_qid: &str, mut rdf: R, writer: &mut W) -> Result<ProviderReceipt, ProviderError> {
    if !valid_qid(root_qid) { return Err(ProviderError::InvalidInput(format!("invalid QID {root_qid}"))); }
    let mut bytes = Vec::new();
    rdf.by_ref().take((MAX_RDF_BYTES + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_RDF_BYTES { return Err(ProviderError::InvalidInput("RDF entity document exceeds size limit".into())); }
    let (direct_property_candidates, wikipedia_article_candidates) = process_xml(root_qid, std::io::Cursor::new(bytes), writer)?;
    let producer_search_candidates = emit_search_candidates(root_qid, writer)?;
    encode_route_candidate(writer, &parser_repair_candidate(root_qid))?;
    Ok(ProviderReceipt {
        direct_property_candidates,
        wikipedia_article_candidates,
        producer_search_candidates,
        parser_repair_candidates: 1,
        rdf_xml: true,
        json_transport: false,
        regex_parser: false,
        route_candidate_is_claim_truth: false,
        semantic_promotion: false,
    })
}

fn fetch_entity_rdf_at_url(url: &str) -> Result<Vec<u8>, ProviderError> {
    let agent=ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(30)).build();
    fetch_entity_rdf_at_url_on(&agent,url)
}
fn fetch_entity_rdf_at_url_on(agent:&ureq::Agent,url:&str)->Result<Vec<u8>,ProviderError>{
    let response = agent.get(url)
        .set("Accept", "application/rdf+xml")
        .set("User-Agent", RETRIEVAL_USER_AGENT)
        .call()?;
    let mut bytes = Vec::new();
    response.into_reader().take((MAX_RDF_BYTES + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_RDF_BYTES { return Err(ProviderError::InvalidInput("RDF entity document exceeds size limit".into())); }
    Ok(bytes)
}

pub fn fetch_entity_rdf(qid: &str) -> Result<Vec<u8>, ProviderError> {
    fetch_entity_rdf_at_url(&entity_data_rdf_url(qid)?)
}

pub fn fetch_entity_rdf_revision(qid: &str, revision_id: u64) -> Result<Vec<u8>, ProviderError> {
    fetch_entity_rdf_at_url(&entity_data_rdf_revision_url(qid, revision_id)?)
}

pub fn fetch_entity_rdf_revision_receipt(qid: &str, revision_id: u64) -> Result<AcquiredEntityRdf, ProviderError> {
    let bytes = fetch_entity_rdf_revision(qid, revision_id)?;
    entity_revision_receipt_from_rdf(qid, revision_id, bytes)
}

pub fn fetch_and_emit<W: Write>(qid: &str, writer: &mut W) -> Result<ProviderReceipt, ProviderError> {
    let bytes = fetch_entity_rdf(qid)?;
    emit_candidates_from_rdf(qid, std::io::Cursor::new(bytes), writer)
}

pub fn fetch_and_emit_revision<W: Write>(qid: &str, revision_id: u64, writer: &mut W) -> Result<ProviderReceipt, ProviderError> {
    let acquired = fetch_entity_rdf_revision_receipt(qid, revision_id)?;
    emit_candidates_from_rdf(qid, std::io::Cursor::new(acquired.rdf_bytes), writer)
}


// Exact original JSON for the existing JMD all-property runner. Do not
// project through the bounded RDF context property whitelist.
pub fn parse_exact_entity_json(qid:&str,revision:u64,bytes:&[u8])->Result<serde_json::Value,ProviderError>{
    let bad=||ProviderError::InvalidInput("foreign original EntityData JSON".into());
    if !valid_qid(qid)||revision==0||bytes.len()>MAX_RDF_BYTES{return Err(bad());}
    let raw:serde_json::Value=serde_json::from_slice(bytes).map_err(|_|bad())?;
    let entities=raw["entities"].as_object().ok_or_else(bad)?;
    let entity=entities.get(qid).ok_or_else(bad)?;
    if entities.len()!=1||entity["id"]!=qid||entity["lastrevid"].as_u64()!=Some(revision)||
       entity["claims"].as_object().is_none(){return Err(bad());}
    Ok(serde_json::json!({"qid":qid,"revision_id":revision,
        "entity_sha256":hex_digest(&Sha256::digest(bytes)),
        "property_count":entity["claims"].as_object().ok_or_else(bad)?.len(),
        "candidate_only":true,"world_truth_paid":false}))
}
pub fn fetch_exact_entity_json(qid:&str,revision:u64)->Result<(serde_json::Value,Vec<u8>),ProviderError>{
    if !valid_qid(qid)||revision==0{return Err(ProviderError::InvalidInput("invalid entity coordinate".into()));}
    let url=format!("https://www.wikidata.org/wiki/Special:EntityData/{qid}.json");
    let response=ureq::get(&url).query("revision",&revision.to_string())
        .set("User-Agent","SLR/0.1 (revision-bound JMD proof input)")
        .timeout(std::time::Duration::from_secs(30)).call()?;
    let mut bytes=Vec::new();
    response.into_reader().take((MAX_RDF_BYTES+1) as u64).read_to_end(&mut bytes)?;
    let receipt=parse_exact_entity_json(qid,revision,&bytes)?;
    Ok((receipt,bytes))
}
#[cfg(test)]
mod original_entity_json_tests{
    use super::*;
    #[test]
    fn exact_revision_and_all_properties_retained(){
        let raw=br#"{"entities":{"Q1":{"id":"Q1","lastrevid":7,"claims":{"P1":[],"P999":[]}}}}"#;
        assert_eq!(parse_exact_entity_json("Q1",7,raw).unwrap()["property_count"],2);
        assert!(parse_exact_entity_json("Q1",8,raw).is_err());
        assert!(parse_exact_entity_json("Q2",7,raw).is_err());
    }
}


/// One bounded, sequential acquisition stream; pooled HTTP connections, exact
/// original provider parsers. No implicit retry or candidate-rank change.
pub(crate) const RETRIEVAL_USER_AGENT:&str="SensibLaw-SLR/0.1 (https://github.com/chboishabba/slr)";
/// The Action API can return a rate/lag error with HTTP success. Do not
/// convert this into a permanent search failure or a missing entity.
pub(crate) fn check_action_api_deferral(bytes:&[u8],retry_after:Option<u64>)->Result<(),ProviderError>{
    if let Ok(v)=serde_json::from_slice::<serde_json::Value>(bytes){
        if let Some(code)=v["error"]["code"].as_str(){
            if matches!(code,"maxlag"|"ratelimited"|"readonly"|"internal_api_error_DBConnectionError"|"internal_api_error_DBQueryError"){
                return Err(ProviderError::Deferred{reason:code.to_owned(),retry_after_seconds:Some(retry_after.unwrap_or(5).max(5))});
            }
        }
    }
    Ok(())
}

pub struct WikimediaRetrievalSession{
    agent:ureq::Agent,
    last_dispatch:std::cell::Cell<Option<std::time::Instant>>,
    request_dispatches:std::cell::Cell<u64>,
}
impl WikimediaRetrievalSession{
    pub const REQUEST_TIMEOUT_SECONDS:u64=12;
    pub fn new()->Self{
        Self{agent:ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(Self::REQUEST_TIMEOUT_SECONDS)).build(),
            last_dispatch:std::cell::Cell::new(None),request_dispatches:std::cell::Cell::new(0)}
    }
    // Conservative per-session dispatch spacing (at most ~120/minute);
    // not a claim about the operator's other clients or global quota.
    fn dispatch(&self){
        let interval=std::time::Duration::from_millis(500);
        if let Some(last)=self.last_dispatch.get(){
            if let Some(wait)=interval.checked_sub(last.elapsed()){std::thread::sleep(wait);}
        }
        self.last_dispatch.set(Some(std::time::Instant::now()));
        self.request_dispatches.set(self.request_dispatches.get().saturating_add(1));
    }
    pub fn request_dispatches(&self)->u64{self.request_dispatches.get()}
    pub fn search(&self,literal:&str,language:&str,offset:Option<u64>)->Result<(serde_json::Value,Vec<u8>),ProviderError>{
        self.dispatch();
        name_candidates::fetch_name_search_candidates_page_on(&self.agent,literal,language,offset)
    }
    pub fn latest_revisions(&self,qids:&[String])->Result<std::collections::BTreeMap<String,u64>,ProviderError>{
        self.dispatch();
        latest_revision::fetch_latest_revision_batch_on(&self.agent,qids)
    }
    pub fn latest_revision(&self,qid:&str)->Result<u64,ProviderError>{
        self.dispatch();
        latest_revision::fetch_latest_revision_id_on(&self.agent,qid)
    }
    pub fn entity_at_revision(&self,qid:&str,rev:u64)->Result<AcquiredEntityRdf,ProviderError>{
        let url=entity_data_rdf_revision_url(qid,rev)?;
        self.dispatch();
        let raw=fetch_entity_rdf_at_url_on(&self.agent,&url)?;
        entity_revision_receipt_from_rdf(qid,rev,raw)
    }
    pub fn entity(&self,qid:&str)->Result<AcquiredEntityRdf,ProviderError>{
        let rev=self.latest_revision(qid)?;
        self.entity_at_revision(qid,rev)
    }
}
impl Default for WikimediaRetrievalSession{fn default()->Self{Self::new()}}

#[cfg(test)]
mod retrieval_policy_tests{
    use super::*;
    #[test]
    fn action_api_deferral_is_not_terminal_failure(){
        let e=check_action_api_deferral(br#"{"error":{"code":"maxlag"}}"#,Some(17)).unwrap_err();
        assert!(e.network_is_retryable());assert_eq!(e.network_retry_after_seconds(),Some(17.0));
        assert!(check_action_api_deferral(br#"{"error":{"code":"ratelimited"}}"#,None).unwrap_err().network_is_retryable());
        assert!(check_action_api_deferral(br#"{"success":1,"search":[]}"#,None).is_ok());
    }
}
