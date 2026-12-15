use crate::frontier::{ProofResidual, ResidualStatus};
use sensiblaw_core::canonical_evidence::{EvidenceObservation, EvidenceSpan, EvidenceSubstrateError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum GetterBackend { SlrNative, LeanInterop, Other }

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RetrievalStatus { Retrieved, Missing, Failed }

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FreshnessStatus { Current, Stale, Unknown }

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ProvenanceClass {
    RevisionPinnedExternalSource,
    RevisionPinnedFixture,
    DigestPinnedExternalSource,
    OtherCandidateSource,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WorldObservation {
    pub request_ref: String,
    pub object_ref: String,
    pub relation_ref: String,
    pub source_ref: String,
    pub source_revision_ref: String,
    pub content_digest_ref: String,
    pub value_ref: String,
    pub retrieval_status: RetrievalStatus,
    pub freshness_status: FreshnessStatus,
    pub provenance_class: ProvenanceClass,
    pub backend: GetterBackend,
    pub candidate_only: bool,
    pub creates_semantic_authority: bool,
    pub claim_truth_promoted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedWorldObservation {
    pub request_ref: String,
    pub object_ref: String,
    pub relation_ref: String,
    pub source_ref: String,
    pub source_revision_ref: String,
    pub content_digest_ref: String,
    pub value_ref: String,
    pub retrieval_status: RetrievalStatus,
    pub freshness_status: FreshnessStatus,
    pub provenance_class: ProvenanceClass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldObservationError { EmptyCoordinate, MustRemainCandidateOnly, ObservationMayNotPromote }

impl WorldObservation {
    pub fn validate(&self) -> Result<(), WorldObservationError> {
        if [self.request_ref.as_str(), self.object_ref.as_str(), self.relation_ref.as_str(), self.source_ref.as_str(), self.source_revision_ref.as_str(), self.content_digest_ref.as_str(), self.value_ref.as_str()]
            .iter().any(|value| value.trim().is_empty()) {
            return Err(WorldObservationError::EmptyCoordinate);
        }
        if !self.candidate_only { return Err(WorldObservationError::MustRemainCandidateOnly); }
        if self.creates_semantic_authority || self.claim_truth_promoted { return Err(WorldObservationError::ObservationMayNotPromote); }
        Ok(())
    }

    pub fn canonical_evidence_observation(
        &self,
    ) -> Result<EvidenceObservation, EvidenceSubstrateError> {
        let span_ref = format!(
            "span:structured:{}:{}:{}",
            self.source_revision_ref, self.object_ref, self.relation_ref
        );
        let coordinate_ref = format!(
            "structured-coordinate:{}:{}:{}",
            self.object_ref, self.relation_ref, self.value_ref
        );
        let span = EvidenceSpan::structured(
            self.source_revision_ref.clone(),
            span_ref,
            coordinate_ref,
        )?;
        let observation = EvidenceObservation {
            observation_ref: format!(
                "observation:{}:{}:{}",
                self.request_ref, self.relation_ref, self.value_ref
            ),
            source_revision_ref: self.source_revision_ref.clone(),
            span,
            predicate_ref: self.relation_ref.clone(),
            value_ref: self.value_ref.clone(),
            candidate_only: self.candidate_only,
            creates_semantic_authority: self.creates_semantic_authority,
            applicability_promoted: false,
            claim_truth_promoted: self.claim_truth_promoted,
        };
        observation.validate()?;
        Ok(observation)
    }

    #[must_use]
    pub fn normalized(&self) -> NormalizedWorldObservation {
        NormalizedWorldObservation {
            request_ref: self.request_ref.clone(), object_ref: self.object_ref.clone(), relation_ref: self.relation_ref.clone(), source_ref: self.source_ref.clone(),
            source_revision_ref: self.source_revision_ref.clone(), content_digest_ref: self.content_digest_ref.clone(), value_ref: self.value_ref.clone(),
            retrieval_status: self.retrieval_status, freshness_status: self.freshness_status, provenance_class: self.provenance_class,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MismatchKind {
    RequestMismatch, ObjectMismatch, RelationMismatch, SourceMismatch, RevisionMismatch,
    DigestMismatch, ValueMismatch, RetrievalMismatch, FreshnessMismatch, ProvenanceMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetterParityResidual {
    pub residual_ref: String,
    pub left_backend: GetterBackend,
    pub right_backend: GetterBackend,
    pub kind: MismatchKind,
    pub candidate_only: bool,
    pub creates_semantic_authority: bool,
    pub claim_truth_promoted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObservationParity { Agreement, Residual(GetterParityResidual) }

fn mismatch_kind(left: &NormalizedWorldObservation, right: &NormalizedWorldObservation) -> Option<MismatchKind> {
    if left.request_ref != right.request_ref { return Some(MismatchKind::RequestMismatch); }
    if left.object_ref != right.object_ref { return Some(MismatchKind::ObjectMismatch); }
    if left.relation_ref != right.relation_ref { return Some(MismatchKind::RelationMismatch); }
    if left.source_ref != right.source_ref { return Some(MismatchKind::SourceMismatch); }
    if left.source_revision_ref != right.source_revision_ref { return Some(MismatchKind::RevisionMismatch); }
    if left.content_digest_ref != right.content_digest_ref { return Some(MismatchKind::DigestMismatch); }
    if left.value_ref != right.value_ref { return Some(MismatchKind::ValueMismatch); }
    if left.retrieval_status != right.retrieval_status { return Some(MismatchKind::RetrievalMismatch); }
    if left.freshness_status != right.freshness_status { return Some(MismatchKind::FreshnessMismatch); }
    if left.provenance_class != right.provenance_class { return Some(MismatchKind::ProvenanceMismatch); }
    None
}

#[must_use]
pub fn compare_observations(left: &WorldObservation, right: &WorldObservation) -> ObservationParity {
    let Some(kind) = mismatch_kind(&left.normalized(), &right.normalized()) else { return ObservationParity::Agreement; };
    ObservationParity::Residual(GetterParityResidual {
        residual_ref: format!("getter-parity:{}:{}:{:?}", left.request_ref, left.relation_ref, kind),
        left_backend: left.backend, right_backend: right.backend, kind,
        candidate_only: true, creates_semantic_authority: false, claim_truth_promoted: false,
    })
}

/// Convert an observation disagreement into the same open `ProofResidual`
/// surface consumed by the P7 frontier. Agreement creates no work. This is a
/// candidate diagnostic residual, never a truth judgment about either backend.
#[must_use]
pub fn getter_parity_to_proof_residual(
    parity: &ObservationParity,
    proposition_ref: impl Into<String>,
    jurisdiction_ref: Option<&str>,
    salience: u64,
) -> Option<ProofResidual> {
    let ObservationParity::Residual(residual) = parity else { return None; };
    Some(ProofResidual {
        residual_ref: residual.residual_ref.clone(),
        proposition_ref: proposition_ref.into(),
        producer_class_ref: "producer:getter-parity".into(),
        jurisdiction_ref: jurisdiction_ref.map(ToOwned::to_owned),
        authority_requirement_ref: None,
        salience,
        dependency_refs: vec![format!("backend:{:?}", residual.left_backend), format!("backend:{:?}", residual.right_backend)],
        status: ResidualStatus::Open,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mabo_observation(backend: GetterBackend, value_ref: &str) -> WorldObservation {
        WorldObservation {
            request_ref: "query:mabo:P710".into(), object_ref: "Q1501525".into(), relation_ref: "P710".into(), source_ref: "wikidata".into(),
            source_revision_ref: "wikidata:Q1501525:oldid:2333409615".into(), content_digest_ref: "sha256:mabo-fixture".into(), value_ref: value_ref.into(),
            retrieval_status: RetrievalStatus::Retrieved, freshness_status: FreshnessStatus::Current,
            provenance_class: ProvenanceClass::RevisionPinnedExternalSource, backend,
            candidate_only: true, creates_semantic_authority: false, claim_truth_promoted: false,
        }
    }

    #[test]
    fn same_mabo_property_from_two_backends_agrees_after_normalization() {
        assert_eq!(compare_observations(&mabo_observation(GetterBackend::SlrNative, "Q975866"), &mabo_observation(GetterBackend::LeanInterop, "Q975866")), ObservationParity::Agreement);
    }

    #[test]
    fn backend_identity_does_not_change_observation_semantics() {
        let slr = mabo_observation(GetterBackend::SlrNative, "Q975866");
        let lean = mabo_observation(GetterBackend::LeanInterop, "Q975866");
        assert_ne!(slr.backend, lean.backend);
        assert_eq!(slr.normalized(), lean.normalized());
    }

    #[test]
    fn mismatched_value_becomes_parity_residual_not_truth_judgment() {
        let parity = compare_observations(&mabo_observation(GetterBackend::SlrNative, "Q975866"), &mabo_observation(GetterBackend::LeanInterop, "Q36074"));
        assert!(matches!(parity, ObservationParity::Residual(GetterParityResidual { kind: MismatchKind::ValueMismatch, .. })));
    }

    #[test]
    fn nat_climate_fixture_can_use_same_observation_abi() {
        let observation = WorldObservation {
            request_ref: "query:nat-climate:p5991-p14143".into(), object_ref: "Q10884".into(), relation_ref: "migration:P5991->P14143".into(),
            source_ref: "sensiblaw:nat-climate-fixture".into(), source_revision_ref: "provided_snapshot_2026-04-01".into(),
            content_digest_ref: "fixture-content-hash-not-pinned-in-this-owner".into(), value_ref: "review-required".into(),
            retrieval_status: RetrievalStatus::Retrieved, freshness_status: FreshnessStatus::Unknown,
            provenance_class: ProvenanceClass::RevisionPinnedFixture, backend: GetterBackend::SlrNative,
            candidate_only: true, creates_semantic_authority: false, claim_truth_promoted: false,
        };
        assert!(observation.validate().is_ok());
        assert!(!observation.creates_semantic_authority);
        assert!(!observation.claim_truth_promoted);
    }
    #[test]
    fn world_observation_lowers_to_structured_canonical_observation() {
        use sensiblaw_core::canonical_evidence::EvidenceSpanKind;
        let observation = mabo_observation(GetterBackend::SlrNative, "Q975866");
        let canonical = observation.canonical_evidence_observation().unwrap();
        assert_eq!(canonical.source_revision_ref, observation.source_revision_ref);
        assert_eq!(canonical.predicate_ref, "P710");
        assert_eq!(canonical.value_ref, "Q975866");
        assert!(matches!(
            canonical.span.kind,
            EvidenceSpanKind::StructuredCoordinate { .. }
        ));
        assert!(canonical.validate().is_ok());
    }

}

/** An original member and its exact inverse into a checked inventory.
 * This is an adapter for the existing observation ABI, not an authority
 * validator. The caller must independently reopen the original checker.
 */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedObservationMember {
    pub observation: WorldObservation,
    pub lane: String,
    pub ordinal: usize,
    pub original: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedObservationInventory {
    pub members: Vec<IndexedObservationMember>,
    pub unavailable_lanes: Vec<String>,
    pub empty_lanes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IndexedObservationError { InvalidReceipt, InvalidLane, InvalidMember, InvalidObservation }

/// Read a recorded inventory as candidate-only observations. Each row
/// gets a content-addressed value and a distinct occurrence coordinate;
/// duplicate values never erase original members. No source flags alone
/// pay formal authority, semantic identity, or world truth.
// The v3 native binding is an operator provenance envelope, not a new kernel proof.
fn indexed_receipt_edition(receipt: &serde_json::Value) -> Result<&str, IndexedObservationError> {
    let bad=||IndexedObservationError::InvalidReceipt;
    let rev=receipt["inventory"]["article_revision"].as_str().ok_or_else(bad)?;
    let schema=receipt["schema"].as_str().ok_or_else(bad)?;
    if schema=="slr.jmd-indexed-world-fibre-receipt.v1" {
        if rev.strip_prefix("enwiki-revid:").and_then(|s|s.parse::<u64>().ok()).filter(|n|*n>0).is_none(){return Err(bad());}
        return Ok("en");
    }
    let edition=receipt["edition"].as_str().filter(|s|!s.is_empty()&&*s!="abstract"
        &&s.bytes().all(|b|b.is_ascii_lowercase()||b==b'-')).ok_or_else(bad)?;
    let site=format!("{}wiki",edition.replace('-',"_"));
    let title=receipt["title"].as_str().filter(|s|!s.is_empty()).ok_or_else(bad)?;
    if receipt["site"]!=site {return Err(bad());}
    if schema=="slr.jmd-indexed-world-fibre-receipt.v2" {
        let prefix=format!("{site}-revid:");
        let n=rev.strip_prefix(&prefix).and_then(|s|s.parse::<u64>().ok()).filter(|n|*n>0).ok_or_else(bad)?;
        if receipt["source_unit_ref"]!=format!("wikipedia:{edition}:{}:{n}",title.replace(' ',"_")){return Err(bad());}
    } else if schema=="slr.jmd-indexed-world-fibre-receipt.v3" {
        let hex64=|s:&str| s.len()==64&&s.bytes().all(|b|b.is_ascii_hexdigit());
        let n=receipt["external_revision"].as_u64().filter(|n|*n>0).ok_or_else(bad)?;
        let sha=receipt["source_sha256"].as_str().filter(|s|hex64(s)).ok_or_else(bad)?;
        if !rev.strip_prefix("source-revision:sha256:").map(hex64).unwrap_or(false)
            || receipt["native_revision"]!=rev
            || receipt["source_unit_ref"]!=format!("source:wikipedia:{edition}:{}:revid:{n}",title.replace(' ',"_"))
            || receipt["document_ref"]!=format!("document:sha256:{sha}")
            || !receipt["original_receipt_sha256"].as_str().map(hex64).unwrap_or(false)
            || receipt["binding_creates_semantic_authority"]!=false {return Err(bad());}
    } else {return Err(bad());}
    Ok(edition)
}

pub fn indexed_inventory_observations(receipt: &serde_json::Value)
    -> Result<IndexedObservationInventory, IndexedObservationError>
{
    use serde_json::Value;
    use sha2::{Digest,Sha256};
    let bad=||IndexedObservationError::InvalidReceipt;
    let version=receipt["schema"].as_str().ok_or_else(bad)?;
    if !["slr.jmd-indexed-world-fibre-receipt.v1","slr.jmd-indexed-world-fibre-receipt.v2","slr.jmd-indexed-world-fibre-receipt.v3"].contains(&version)
        || receipt["source_observation_checked"]!=true
        || receipt["cross_source_alignment_paid"]!=false
        || receipt["world_truth_paid"]!=false {return Err(bad());}
    let inv=&receipt["inventory"];
    if inv["schema"]!="slr.jmd-indexed-world-fibre.v1"
        || inv["semantic_coverage_paid"]!=false
        || inv["cross_source_alignment_paid"]!=false
        || inv["world_truth_paid"]!=false {return Err(bad());}
    let qid=inv["qid"].as_str().filter(|s|s.starts_with('Q')&&s.len()>1&&s[1..].bytes().all(|b|b.is_ascii_digit())).ok_or(IndexedObservationError::InvalidReceipt)?;
    if receipt["qid"]!=qid || receipt["title"]!=inv["title"] {return Err(IndexedObservationError::InvalidReceipt);}
    let article_revision=inv["article_revision"].as_str().filter(|s|!s.trim().is_empty()).ok_or(IndexedObservationError::InvalidReceipt)?;
    let edition=indexed_receipt_edition(receipt)?;
    let entity_revision=receipt["entity_revision"].as_u64().filter(|v|*v>0).ok_or(IndexedObservationError::InvalidReceipt)?;
    let digest=|key:&str| -> Result<String,IndexedObservationError>{
        receipt[key].as_str().filter(|s|s.len()==64&&s.bytes().all(|b|b.is_ascii_hexdigit()))
            .map(|s|format!("sha256:{}",s.to_ascii_lowercase())).ok_or(IndexedObservationError::InvalidReceipt)
    };
    let article_digest=digest("source_sha256")?;
    let entity_digest=digest("entity_sha256")?;
    let projection_digest=digest("projection_sha256")?;
    let original_slr_digest=digest("original_slr_sha256")?;
    let entity_revision=format!("wikidata:{qid}:oldid:{entity_revision}");
    let mut out=IndexedObservationInventory{members:Vec::new(),unavailable_lanes:Vec::new(),empty_lanes:Vec::new()};
    for (chart,revision,source_digest) in [
        ("article_lanes",article_revision,article_digest.as_str()),
        ("wikidata_lanes",entity_revision.as_str(),entity_digest.as_str())
    ]{
        let lanes=inv[chart].as_object().ok_or(IndexedObservationError::InvalidLane)?;
        for (lane,value) in lanes{
            if lane.trim().is_empty(){return Err(IndexedObservationError::InvalidLane);}
            let lane_ref=format!("{chart}:{lane}");
            if value.is_null(){out.unavailable_lanes.push(lane_ref);continue;}
            let rows=value.as_array().ok_or(IndexedObservationError::InvalidLane)?;
            if rows.is_empty(){out.empty_lanes.push(lane_ref);continue;}
            for (ordinal,row) in rows.iter().enumerate(){
                if !row.is_object(){return Err(IndexedObservationError::InvalidMember);}
                let bytes=serde_json::to_vec(row).map_err(|_|IndexedObservationError::InvalidMember)?;
                let value_ref=format!("sha256:{:x}",Sha256::digest(bytes));
                let chart_digest=if chart=="article_lanes"{
                    if lane=="pnf_candidates"||lane=="named_entities"{&original_slr_digest}else{&projection_digest}
                }else{&entity_digest};
                let obs=WorldObservation{
                    request_ref:format!("indexed-member:{qid}:{revision}:{chart_digest}:{lane}:{ordinal}"),
                    object_ref:qid.to_owned(),relation_ref:lane_ref.clone(),
                    source_ref:if chart=="article_lanes"{format!("wikipedia:{edition}:{qid}")}else{format!("wikidata:{qid}")},
                    source_revision_ref:revision.to_owned(),content_digest_ref:source_digest.to_owned(),
                    value_ref,retrieval_status:RetrievalStatus::Retrieved,freshness_status:FreshnessStatus::Unknown,
                    provenance_class:ProvenanceClass::RevisionPinnedExternalSource,backend:GetterBackend::LeanInterop,
                    candidate_only:true,creates_semantic_authority:false,claim_truth_promoted:false,
                };
                obs.validate().map_err(|_|IndexedObservationError::InvalidObservation)?;
                out.members.push(IndexedObservationMember{observation:obs,lane:lane_ref.clone(),ordinal,original:row.clone()});
            }
        }
    }
    Ok(out)
}

/// A recorded inventory may expose missing observation lanes without
/// implying a missing fact. Only explicitly demanded unavailable lanes
/// become open producer residuals. An observed empty lane is not a denial.
pub fn indexed_inventory_frontier(inventory:&IndexedObservationInventory,
    consumer_ref:&str, frontier_ref:&str, required_lanes:&[String])
    ->Result<crate::frontier::ProofFrontier,IndexedObservationError>{
    use crate::frontier::ProofFrontier;
    use std::collections::BTreeSet;
    if consumer_ref.trim().is_empty()||frontier_ref.trim().is_empty(){
        return Err(IndexedObservationError::InvalidObservation);
    }
    let required:BTreeSet<&str>=required_lanes.iter().map(String::as_str).collect();
    if required.len()!=required_lanes.len()||required.iter().any(|k|k.trim().is_empty()){
        return Err(IndexedObservationError::InvalidLane);
    }
    let present:BTreeSet<&str>=inventory.members.iter().map(|m|m.lane.as_str())
        .chain(inventory.empty_lanes.iter().map(String::as_str)).collect();
    let residuals=required.into_iter().filter(|lane|!present.contains(lane))
        .map(|lane|ProofResidual{
            residual_ref:format!("{frontier_ref}:unobserved:{lane}"),
            proposition_ref:format!("recorded-lane:{lane}"),
            producer_class_ref:"producer:indexed-source-observation".into(),
            jurisdiction_ref:None,authority_requirement_ref:None,salience:1,
            dependency_refs:vec![format!("consumer:{consumer_ref}"),format!("lane:{lane}")],
            status:ResidualStatus::Open,
        }).collect();
    Ok(ProofFrontier{consumer_ref:consumer_ref.into(),frontier_ref:frontier_ref.into(),
        residuals,satisfied_payment_refs:vec![],contested_coordinate_refs:vec![],
        authority_blocked_refs:vec![],authority:"experimental_candidate_only"})
}

/// Native read-only inspection of normalized members and their inverse.
pub fn inspect_indexed_inventory(receipt:&serde_json::Value,consumer:&str,
    required_lanes:&[String])->Result<serde_json::Value,IndexedObservationError>{
    use serde_json::json;
    use sha2::{Digest,Sha256};
    let inventory=indexed_inventory_observations(receipt)?;
    let digest=format!("sha256:{:x}",Sha256::digest(
        serde_json::to_vec(receipt).map_err(|_|IndexedObservationError::InvalidReceipt)?));
    let frontier=indexed_inventory_frontier(&inventory,consumer,&format!("frontier:{digest}"),required_lanes)?;
    let members:Vec<_>=inventory.members.iter().map(|m|{
        let o=m.observation.normalized();
        json!({"request_ref":o.request_ref,"object_ref":o.object_ref,"relation_ref":o.relation_ref,
            "source_ref":o.source_ref,"source_revision_ref":o.source_revision_ref,
            "content_digest_ref":o.content_digest_ref,"value_ref":o.value_ref,
            "retrieval_status":"retrieved","freshness_status":"unknown",
            "lane":m.lane,"ordinal":m.ordinal,"original":m.original})
    }).collect();
    let residuals:Vec<_>=frontier.open_residuals().map(|r|json!({
        "residual_ref":r.residual_ref,"proposition_ref":r.proposition_ref,
        "producer_class_ref":r.producer_class_ref,"dependency_refs":r.dependency_refs,
        "status":"open"})).collect();
    Ok(json!({"schema":"slr.indexed-observation-inspection.v1","receipt_sha256":digest,
        "consumer_ref":consumer,"members":members,"unavailable_lanes":inventory.unavailable_lanes,
        "empty_lanes":inventory.empty_lanes,"required_lanes":required_lanes,
        "frontier_ref":frontier.frontier_ref,"residuals":residuals,
        "candidate_only":true,"original_checker_replayed":false,
        "semantic_coverage_paid":false,"world_truth_paid":false,"writes_database":false}))
}

/// Compare the same source manifestation across the JMD event inventory and
/// native token/role coordinate chart. Group by literal source occurrence,
/// never by name, lemma, row hash, or claimed world identity. The native
/// chart includes nonpredicate tokens, so native-only rows are restricted
/// to actual checked or numeric predicate heads.
pub fn inspect_indexed_native_predicate_meet(receipt:&serde_json::Value,
    native:&serde_json::Value,consumer:&str)->Result<serde_json::Value,IndexedObservationError>{
    use serde_json::{json,Value};
    use sha2::{Digest,Sha256};
    use std::collections::{BTreeMap,BTreeSet};
    let bad=||IndexedObservationError::InvalidReceipt;
    let inv=indexed_inventory_observations(receipt)?;
    if consumer.trim().is_empty(){return Err(bad());}
    let meet=&native["source_coordinate_meet"];
    if native["schema"]!="slr.predicate-role-transport.v1"
        ||native["semantic_coverage_paid"]!=false||native["world_truth_paid"]!=false
        ||meet["schema"]!="slr.article-numeric-coordinate-meet.v1"
        ||meet["source_revision_ref"]!=receipt["inventory"]["article_revision"]
        ||meet["source_content_digest_ref"]!=format!("sha256:{}",receipt["source_sha256"].as_str().ok_or_else(bad)?)
        ||meet["common_current_authority_snapshot"]!=false{return Err(bad());}
    type Key=(u64,u64,String);
    let key=|a:&Value,b:&Value,t:&Value|->Result<Key,IndexedObservationError>{
        let a=a.as_u64().ok_or_else(bad)?;
        let b=b.as_u64().ok_or_else(bad)?;
        let t=t.as_str().ok_or_else(bad)?;
        if a>=b||t.chars().count() as u64!=b-a{return Err(bad());}
        Ok((a,b,t.to_owned()))
    };
    let mut groups:BTreeMap<Key,(Vec<Value>,Vec<Value>)>=BTreeMap::new();
    for m in inv.members.iter().filter(|m|m.lane=="article_lanes:event_candidates"){
        let p=&m.original["predicate"];
        let k=key(&p["start_char"],&p["end_char"],&p["surface"])?;
        groups.entry(k).or_default().0.push(json!({"request_ref":m.observation.request_ref,
            "ordinal":m.ordinal,"original":m.original}));
    }
    let mut checked=BTreeMap::<(String,String),Key>::new();
    let mut tokens=BTreeMap::<i64,Key>::new();
    for g in meet["coordinates"].as_array().ok_or_else(bad)?{
        let k=key(&g["span"][0],&g["span"][1],&g["literal"])?;
        for c in g["checked"].as_array().ok_or_else(bad)?{
            let id=(c["batch_ref"].as_str().ok_or_else(bad)?.to_owned(),
                c["factor_ref"].as_str().ok_or_else(bad)?.to_owned());
            if checked.insert(id,k.clone()).is_some(){return Err(bad());}
        }
        for n in g["numeric"].as_array().ok_or_else(bad)?{
            if tokens.insert(n["numeric_token_id"].as_i64().ok_or_else(bad)?,k.clone()).is_some(){return Err(bad());}
        }
    }
    for row in native["checked_predicates"].as_array().ok_or_else(bad)?{
        let id=(row["batch_ref"].as_str().ok_or_else(bad)?.to_owned(),
            row["checked_observation"]["predicate_candidate_ref"].as_str().ok_or_else(bad)?.to_owned());
        let k=checked.get(&id).ok_or_else(bad)?;
        groups.entry(k.clone()).or_default().1.push(json!({"kind":"checked_predicate","original":row}));
    }
    for row in native["numeric_only_predicates"].as_array().ok_or_else(bad)?{
        let heads:Vec<_>=row["role_inverse"].as_array().ok_or_else(bad)?.iter()
            .filter(|r|r["original_role"]["role"]=="head").collect();
        if heads.len()!=1{return Err(bad());}
        let token=heads[0]["numeric_token_id"].as_i64().ok_or_else(bad)?;
        let k=tokens.get(&token).ok_or_else(bad)?;
        groups.entry(k.clone()).or_default().1.push(json!({"kind":"numeric_only_predicate","original":row}));
    }
    let digest=format!("sha256:{:x}",Sha256::digest(serde_json::to_vec(&(receipt,native))
        .map_err(|_|bad())?));
    let frontier_ref=format!("frontier:predicate-coordinate:{digest}");
    let mut residuals=Vec::new();
    let mut rows=Vec::new();
    for (i,(k,(left,right))) in groups.into_iter().enumerate(){
        let status=match (left.len(),right.len()){
            (1,1)=>"unique_coordinate_match",(_,0)=>"indexed_only",
            (0,_)=>"native_only",_=>"ambiguous_coordinate_match"};
        if status!="unique_coordinate_match"{
            residuals.push(ProofResidual{residual_ref:format!("{frontier_ref}:{i}"),
                proposition_ref:format!("predicate-occurrence:{}:{}",k.0,k.1),
                producer_class_ref:"producer:source-coordinate-reconciliation".into(),
                jurisdiction_ref:None,authority_requirement_ref:None,salience:1,
                dependency_refs:vec![format!("source:{}",meet["source_content_digest_ref"].as_str().ok_or_else(bad)?),
                    format!("coordinate:{}:{}",k.0,k.1),format!("status:{status}")],
                status:ResidualStatus::Open});
        }
        rows.push(json!({"span":[k.0,k.1],"literal":k.2,"indexed":left,"native":right,
            "status":status,"semantic_alignment_paid":false}));
    }
    let frontier=crate::frontier::ProofFrontier{consumer_ref:consumer.into(),frontier_ref,
        residuals,satisfied_payment_refs:vec![],contested_coordinate_refs:vec![],
        authority_blocked_refs:vec![],authority:"experimental_candidate_only"};
    let open:Vec<_>=frontier.open_residuals().map(|r|json!({
        "residual_ref":r.residual_ref,"proposition_ref":r.proposition_ref,
        "producer_class_ref":r.producer_class_ref,"dependency_refs":r.dependency_refs,
        "status":"open"})).collect();
    let outside_lanes:BTreeSet<_>=inv.members.iter().filter(|m|m.lane!="article_lanes:event_candidates")
        .map(|m|m.lane.clone()).collect();
    Ok(json!({"schema":"slr.indexed-native-predicate-meet.v1","consumer_ref":consumer,
        "source_revision_ref":meet["source_revision_ref"],"source_content_digest_ref":meet["source_content_digest_ref"],
        "frontier_ref":frontier.frontier_ref,"coordinates":rows,"residuals":open,
        "other_recorded_lanes":outside_lanes,"candidate_only":true,"original_checker_replayed":false,
        "semantic_coverage_paid":false,"world_truth_paid":false,"writes_database":false}))
}

/// Heterogeneous corpus retrieval, deliberately not source-coordinate parity.
 /// Inverted indexes retain a factorised many-to-many candidate relation;
 /// no Cartesian pair explosion and no implied semantic correspondence.
// A common *syntactic* vocabulary, not semantic Actor/Patient. In particular
// passive subjects never share the active-subject feature. Original labels
// remain in the inverse row; unsupported labels simply have no common key.
fn overlap_dependency_class(dep:&str)->Option<&'static str>{
    match dep.to_ascii_lowercase().as_str(){
        "nsubj"=>Some("nominal_subject"),
        "nsubjpass"|"nsubj:pass"=>Some("passive_nominal_subject"),
        "csubj"=>Some("clausal_subject"),
        "csubjpass"|"csubj:pass"=>Some("passive_clausal_subject"),
        "dobj"|"obj"=>Some("direct_object"),
        "iobj"=>Some("indirect_object"),
        "pobj"=>Some("prepositional_object"),
        "attr"=>Some("attribute"),
        "oprd"=>Some("object_predicative"),
        "agent"=>Some("agent_dependency"),
        "obl"=>Some("oblique"),
        "ccomp"=>Some("content_clause"),
        "xcomp"=>Some("open_complement"),
        "neg"=>Some("negation_dependency"),
        _=>None,
    }
}

fn dependent_overlap_features(head:&serde_json::Value,
    dependents:&[(&str,&serde_json::Value)])->Vec<(String,String)>{
    use std::collections::BTreeSet;
    let Some(lemma)=head["lemma"].as_str().filter(|s|!s.is_empty())else{return vec![]};
    let lemma=lemma.to_lowercase();
    let mut features=BTreeSet::new();
    for (dep,atom) in dependents{
        let Some(role)=overlap_dependency_class(dep)else{continue};
        let encode=|parts:&[&str]|serde_json::to_string(parts).expect("string tuple serialization");
        features.insert(("predicate_dependency".to_owned(),encode(&[&lemma,role])));
        if let Some(surface)=atom["surface"].as_str().or_else(||atom["text"].as_str()).filter(|s|!s.is_empty()){
            features.insert(("predicate_dependency_surface".to_owned(),encode(&[&lemma,role,surface])));
        }
        if let Some(value)=atom["lemma"].as_str().filter(|s|!s.is_empty()){
            features.insert(("predicate_dependency_lemma".to_owned(),encode(&[&lemma,role,&value.to_lowercase()])));
        }
    }
    features.into_iter().collect()
}

// Original typed-feature retrieval is not event identity. Group numeric rows
// sharing an exact head occurrence, preserving every relation inverse. A
// low spectral score cannot delete an event, a residual or a protected witness.
fn event_coverage_projection(left:&[serde_json::Value],right:&[serde_json::Value],
    groups:&[serde_json::Value],left_available:bool)->serde_json::Value {
    use serde_json::{json,Value};
    use std::collections::{BTreeMap,BTreeSet};
    let mut heads:BTreeMap<(u64,u64,String),usize>=BTreeMap::new();
    let mut book:Vec<Vec<usize>>=Vec::new();
    let mut right_to_event=Vec::new();
    for (i,row) in right.iter().enumerate(){
        let head=row["original"]["role_inverse"].as_array().and_then(|a|a.iter()
            .find(|r|r["original_role"]["role"]=="head")).map(|r|&r["original_atom"]);
        let key=head.and_then(|h|Some((h["span"][0].as_u64()?,h["span"][1].as_u64()?,
            h["text"].as_str()?.to_owned()))).filter(|(a,b,t)|a<b&&t.chars().count() as u64==b-a);
        let e=if let Some(k)=key{
            *heads.entry(k).or_insert_with(||{book.push(Vec::new());book.len()-1})
        }else{book.push(Vec::new());book.len()-1};
        book[e].push(i);right_to_event.push(e);
    }
    let mut l_any=vec![false;left.len()];let mut r_any=vec![false;book.len()];
    let mut l_strong=l_any.clone();let mut r_strong=r_any.clone();
    let mut l_amb=l_any.clone();let mut r_amb=r_any.clone();
    // Keep a bounded two-witness union of opposite dependent-feature partners.
    // Two is enough to distinguish uniqueness from multiplicity; original
    // feature groups remain the complete posting-list inverse.
    let mut l_dependent=vec![BTreeSet::<usize>::new();left.len()];
    let mut r_dependent=vec![BTreeSet::<usize>::new();book.len()];
    for g in groups{
        let l: BTreeSet<_>=g["left_members"].as_array().into_iter().flatten()
            .filter_map(|v|v.as_u64().map(|n|n as usize)).collect();
        let r:BTreeSet<_>=g["right_members"].as_array().into_iter().flatten()
            .filter_map(|v|v.as_u64().and_then(|n|right_to_event.get(n as usize).copied())).collect();
        if l.is_empty()||r.is_empty(){continue;}
        let strong=matches!(g["axis"].as_str(),Some("predicate_dependency_surface"|"predicate_dependency_lemma"));
        for i in &l{l_any[*i]=true;l_strong[*i]|=strong;l_amb[*i]|=l.len()!=1||r.len()!=1;
            if strong{for j in r.iter().take(2){if l_dependent[*i].len()<2{l_dependent[*i].insert(*j);}}}}
        for i in &r{r_any[*i]=true;r_strong[*i]|=strong;r_amb[*i]|=l.len()!=1||r.len()!=1;
            if strong{for j in l.iter().take(2){if r_dependent[*i].len()<2{r_dependent[*i].insert(*j);}}}}
    }
    let feature_set=|row:&Value|->BTreeSet<String>{
        row["features"].as_array().into_iter().flatten().map(|x|x.to_string()).collect()
    };
    let book_features:Vec<BTreeSet<String>>=book.iter().map(|rs|
        rs.iter().flat_map(|i|feature_set(&right[*i])).collect()).collect();
    let status=|available:bool,featured:bool,any:bool,strong:bool,amb:bool|{
        if !available{"opposite_lane_unavailable"}else if !featured{"feature_unavailable"}
        else if !any{"no_candidate_in_recorded_scope"}else if amb{"ambiguous_candidate"}
        else if strong{"dependent_feature_candidate"}else{"weak_feature_candidate"}
    };
    let dependent_status=|xs:&BTreeSet<usize>|match xs.len(){
        0=>"no_dependent_feature_candidate",1=>"one_directional_dependent_candidate",
        _=>"multiple_dependent_candidates"};
    let wiki:Vec<_>=left.iter().enumerate().map(|(i,r)|json!({"member_index":i,
        "member_ref":r["member_ref"],"status":status(true,!feature_set(r).is_empty(),l_any[i],l_strong[i],l_amb[i]),
        "dependent_feature_status":dependent_status(&l_dependent[i]),
        "dependent_partner_witness_indices":l_dependent[i],
        "opposite_lane_available":true,"semantic_absence_paid":false})).collect();
    let book_rows:Vec<_>=book.iter().enumerate().map(|(i,rs)|json!({"event_index":i,
        "relation_member_indices":rs,"relation_member_refs":rs.iter().map(|j|&right[*j]["member_ref"]).collect::<Vec<_>>(),
        "status":status(left_available,!book_features[i].is_empty(),r_any[i],r_strong[i],r_amb[i]),
        "dependent_feature_status":dependent_status(&r_dependent[i]),
        "dependent_partner_witness_indices":r_dependent[i],
        "reciprocal_singleton_dependent_candidate":r_dependent[i].len()==1&&
            r_dependent[i].iter().all(|j|l_dependent[*j].len()==1&&l_dependent[*j].contains(&i)),
        "semantic_absence_paid":false})).collect();
    let mp=source_mp_candidate_diagnostic(&book_features);
    json!({"schema":"slr.bidirectional-event-coverage.v1","wiki_occurrences":wiki,
        "book_head_occurrences":book_rows,"book_relation_count":right.len(),
        "book_head_count":book.len(),"wiki_occurrence_count":left.len(),
        "wiki_no_candidate_indices":(0..left.len()).filter(|i|!l_any[*i]&&!feature_set(&left[*i]).is_empty()).collect::<Vec<_>>(),
        "book_no_candidate_indices":(0..book.len()).filter(|i|left_available&&!r_any[*i]&&!book_features[*i].is_empty()).collect::<Vec<_>>(),
        "book_mp_diagnostic":mp,"all_original_members_retained":true,
        "dependent_partner_witness_cap":2,"dependent_partner_indices_are_complete":false,
        "dependent_status_policy":"opposite partner union on dependent features; reciprocal singleton is retrieval only; full groups retain all alternatives",
        "event_identity_paid":false,"whole_source_absence_paid":false,"world_truth_paid":false,
        "display_reduction":"group relation rows by exact original head; expand through relation_member_indices",
        "protection":"all event occurrences and unmatched/ambiguous residuals retained; formal/review protection must be joined before any further hiding"})
}

// Port the finite centered covariance / trace variance / p/(n-1) MP
// diagnostic from DASHI scripts/pnf_marchenko_pastur_numeric.py. Explicit
// bounded binary feature panel; no assumption of an IID textual null.
// Jacobi diagonalization is only a numeric diagnostic; fail closed on
// nonconvergence, and never hide a row based on its spectral energy.
/// Reuse finite MP diagnostics on the source-region panel, not just event
/// heads. Exact duplicate display groups retain every occurrence, and
/// neither spectral scores nor duplicate text certify reviewed omission.
pub fn inspect_source_region_reading_view(panel:&serde_json::Value)
    ->Result<serde_json::Value,IndexedObservationError>{
    use serde_json::{json,Value};
    use std::collections::{BTreeMap,BTreeSet};
    use sha2::{Digest,Sha256};
    let bad=||IndexedObservationError::InvalidReceipt;
    if panel["schema"]!="slr.original-source-region-panel.v1"||
        panel["exact_ordered_source_expansion"]!=true||panel["candidate_only"]!=true||
        panel["writes_database"]!=false||panel["world_truth_paid"]!=false{return Err(bad());}
    let rows=panel["rows"].as_array().ok_or_else(bad)?;
    let mut cursor=0u64;let mut hash=Sha256::new();
    let mut feature_rows=Vec::new();let mut feature_indices=Vec::new();
    let mut groups=BTreeMap::<String,Vec<usize>>::new();
    for (i,r) in rows.iter().enumerate(){
        let c=&r["coordinate"];
        let a=c["span"][0].as_u64().ok_or_else(bad)?;
        let b=c["span"][1].as_u64().ok_or_else(bad)?;
        let literal=r["literal"].as_str().ok_or_else(bad)?;
        let digest=format!("{:x}",Sha256::digest(literal.as_bytes()));
        if a!=cursor||b<=a||literal.chars().count() as u64!=b-a||
            c["literal_sha256"]!=digest||r["row_index"]!=i||
            c["source_revision_ref"]!=panel["source_revision_ref"]||
            c["source_sha256"]!=panel["source_sha256"]||c["parser_run_ref"]!=panel["parser_run_ref"]||
            r["retained"]!=true||r["reviewed_omission_paid"]!=false{return Err(bad());}
        hash.update(literal.as_bytes());cursor=b;
        if !c["original_region_ref"].is_null(){
            let features=r["features"].as_array().ok_or_else(bad)?.iter()
                .map(|x|x.as_str().map(str::to_owned).ok_or_else(bad))
                .collect::<Result<BTreeSet<_>,_>>()?;
            feature_rows.push(features);feature_indices.push(i);
        }
        groups.entry(digest).or_default().push(i);
    }
    if panel["source_codepoints"].as_u64()!=Some(cursor)||
        panel["source_sha256"]!=format!("{:x}",hash.finalize()){return Err(bad());}
    let duplicates:Vec<_>=groups.into_iter().filter(|(_,ix)|ix.len()>1)
        .map(|(digest,ix)|json!({"literal_sha256":digest,"occurrence_indices":ix,
            "display_group_only":true,"semantic_redundancy_paid":false})).collect();
    let mp=source_mp_candidate_diagnostic(&feature_rows);
    let mut ranked=Vec::new();
    if let Some(scores)=mp["scores"].as_array(){
        if scores.len()!=feature_indices.len(){return Err(bad());}
        for (j,score) in scores.iter().enumerate(){
            let i=feature_indices[j];
            ranked.push(json!({"row_index":i,"coordinate":rows[i]["coordinate"],
                "above_edge_energy":score["above_edge_energy"],
                "centered_energy":score["centered_energy"],
                "protection_candidate_reasons":rows[i]["protection_candidate_reasons"],
                "omission_authorized":false}));
        }
        ranked.sort_by(|a,b|a["above_edge_energy"].as_f64().unwrap_or(f64::INFINITY)
            .total_cmp(&b["above_edge_energy"].as_f64().unwrap_or(f64::INFINITY))
            .then(a["row_index"].as_u64().cmp(&b["row_index"].as_u64())));
    }
    Ok(json!({"schema":"slr.source-region-reading-view.v1","original_panel":panel,
        "spectral_row_to_original_row":feature_indices,"mp_diagnostic":mp,
        "low_energy_review_order":ranked,"exact_duplicate_display_groups":duplicates,
        "all_original_rows_retained":true,"exact_ordered_source_expansion":true,
        "protection_status":"reviewed_and_formal_protection_not_joined; all retained",
        "omitted_row_count":0,"consumer_sufficiency_paid":false,"world_truth_paid":false,
        "candidate_only":true,"writes_database":false}))
}


/// Lossless candidate reading capsule. Factor only identical UTF-8 literals,
/// never event occurrences, coordinates, protections, or review metadata.
/// MP remains a review ordering, not an omission authorization. No external
/// protection claims are accepted: absent joined review/formal evidence the
/// entire row universe remains protected from semantic omission.
pub fn compact_source_region_reading_view(view:&serde_json::Value)
    ->Result<serde_json::Value,IndexedObservationError>{
    use serde_json::{json,Value};
    use sha2::{Digest,Sha256};
    use sensiblaw_core::SymbolTable;
    let bad=||IndexedObservationError::InvalidReceipt;
    if inspect_source_region_reading_view(&view["original_panel"])?!=*view{return Err(bad());}
    let original_sha=format!("{:x}",Sha256::digest(serde_json::to_vec(view).map_err(|_|bad())?));
    let mut metadata=view.clone();
    let rows=std::mem::take(&mut metadata["original_panel"]["rows"]);
    let Value::Array(rows)=rows else{return Err(bad())};
    let mut dict=SymbolTable::default();
    let mut occurrences=Vec::new();
    for mut row in rows{
        let literal=row["literal"].as_str().ok_or_else(bad)?.to_owned();
        if dict.len() >= u32::MAX as usize { return Err(bad()); }
        let index=dict.intern(&literal);
        row.as_object_mut().ok_or_else(bad)?.remove("literal");
        occurrences.push(json!({"literal_index":index,"row":row}));
    }
    let total=occurrences.len();
    Ok(json!({"schema":"slr.source-region-reading-capsule.v1","original_view_sha256":original_sha,
        "metadata":metadata,"literal_dictionary":dict.values(),"occurrences":occurrences,
        "original_row_count":total,"all_occurrences_protected_from_omission":true,
        "semantic_omission_count":0,"reviewed_protection_join_paid":false,
        "formal_protection_join_paid":false,"candidate_only":true,"world_truth_paid":false}))
}
pub fn expand_source_region_reading_capsule(cap:&serde_json::Value,expected:&str)
    ->Result<serde_json::Value,IndexedObservationError>{
    use serde_json::Value;
    use sha2::{Digest,Sha256};
    let bad=||IndexedObservationError::InvalidReceipt;
    if cap["schema"]!="slr.source-region-reading-capsule.v1"||cap["original_view_sha256"]!=expected||
        cap["all_occurrences_protected_from_omission"]!=true||cap["semantic_omission_count"]!=0||
        cap["reviewed_protection_join_paid"]!=false||cap["formal_protection_join_paid"]!=false||
        cap["candidate_only"]!=true||cap["world_truth_paid"]!=false{return Err(bad());}
    let dict=cap["literal_dictionary"].as_array().ok_or_else(bad)?;
    let occurrences=cap["occurrences"].as_array().ok_or_else(bad)?;
    if cap["original_row_count"].as_u64()!=Some(occurrences.len() as u64){return Err(bad());}
    let mut view=cap["metadata"].clone();
    if !view["original_panel"]["rows"].is_null(){return Err(bad());}
    let mut rows=Vec::new();
    for o in occurrences{
        let index=o["literal_index"].as_u64().and_then(|i|usize::try_from(i).ok()).ok_or_else(bad)?;
        let literal=dict.get(index).and_then(Value::as_str).ok_or_else(bad)?;
        let mut row=o["row"].clone();
        let obj=row.as_object_mut().ok_or_else(bad)?;
        if obj.contains_key("literal"){return Err(bad());}
        obj.insert("literal".into(),Value::String(literal.into()));
        rows.push(row);
    }
    view["original_panel"]["rows"]=Value::Array(rows);
    if format!("{:x}",Sha256::digest(serde_json::to_vec(&view).map_err(|_|bad())?))!=expected||
        inspect_source_region_reading_view(&view["original_panel"])?!=view||
        compact_source_region_reading_view(&view)?!=*cap{return Err(bad());}
    Ok(view)
}



/// Exact coarse/fine factorisation of the existing report input. The batch
/// atom inventory is the shared core; each ordered role remains a residual
/// occurrence pointing into that same batch. Never merge role occurrences or
/// infer semantic equivalence across batches, sources or parser revisions.
pub fn compact_native_source_report_inputs(input: &serde_json::Value)
    -> Result<serde_json::Value, IndexedObservationError> {
    use serde_json::{json, Value};
    use sha2::{Digest, Sha256};
    let bad = || IndexedObservationError::InvalidReceipt;
    if input["schema"] != "slr.native-source-report-inputs.v1"
        || input["shared_transaction_snapshot"] != true
        || input["candidate_only"] != true || input["world_truth_paid"] != false {
        return Err(bad());
    }
    let batches = input["relations"]["original_factor_batches"].as_array().ok_or_else(bad)?;
    let original = input["relations"]["answers"].as_array().ok_or_else(bad)?;
    let mut core = input.clone();
    let mut count = 0usize;
    for (row, residual) in original.iter().zip(
        core["relations"]["answers"].as_array_mut().ok_or_else(bad)?.iter_mut()
    ) {
        let index = row["original_factor_batch_index"].as_u64()
            .and_then(|x| usize::try_from(x).ok()).ok_or_else(bad)?;
        let batch = batches.get(index).ok_or_else(bad)?;
        if row["original_factor_batch_ref"] != batch["batch_ref"] { return Err(bad()); }
        for (role, out) in row["role_inverse"].as_array().ok_or_else(bad)?.iter().zip(
            residual["role_inverse"].as_array_mut().ok_or_else(bad)?.iter_mut()
        ) {
            let atom = &role["original_atom"];
            let key = atom["candidate_ref"].as_str().ok_or_else(bad)?;
            if batch["atoms"].get(key) != Some(atom) { return Err(bad()); }
            crate::exact_shared_core::factor_field(out,"original_atom","original_atom_ref",
                Value::String(key.to_owned()),batch["atoms"].get(key).ok_or_else(bad)?)
                .map_err(|_|bad())?;
            count = count.checked_add(1).ok_or_else(bad)?;
        }
    }
    let raw = serde_json::to_vec(input).map_err(|_| bad())?;
    let compact = serde_json::to_vec(&core).map_err(|_| bad())?;
    Ok(json!({"schema":"slr.native-source-report-capsule.v1",
        "original_input_sha256":format!("sha256:{:x}",Sha256::digest(&raw)),
        "original_input_json_bytes":raw.len(),"factored_body_json_bytes":compact.len(),
        "role_atom_reference_count":count,"factored_input":core,
        "semantic_omission_count":0,"candidate_only":true,"world_truth_paid":false,
        "current_database_revision_verified":false}))
}

/// The expected digest must come from a trusted prior input/report, not from
/// the capsule itself. Reopening is historical exact readback, not a live
/// database or independently authenticated semantic receipt.
pub fn expand_native_source_report_inputs(capsule: &serde_json::Value, expected: &str)
    -> Result<serde_json::Value, IndexedObservationError> {
    use sha2::{Digest, Sha256};
    let bad = || IndexedObservationError::InvalidReceipt;
    if capsule["schema"] != "slr.native-source-report-capsule.v1"
        || capsule["original_input_sha256"] != expected
        || capsule["semantic_omission_count"] != 0
        || capsule["candidate_only"] != true || capsule["world_truth_paid"] != false
        || capsule["current_database_revision_verified"] != false {
        return Err(bad());
    }
    let factored = &capsule["factored_input"];
    let batches = factored["relations"]["original_factor_batches"].as_array().ok_or_else(bad)?;
    let mut input = factored.clone();
    for row in input["relations"]["answers"].as_array_mut().ok_or_else(bad)? {
        let index = row["original_factor_batch_index"].as_u64()
            .and_then(|x| usize::try_from(x).ok()).ok_or_else(bad)?;
        let batch = batches.get(index).ok_or_else(bad)?;
        if row["original_factor_batch_ref"] != batch["batch_ref"] { return Err(bad()); }
        for role in row["role_inverse"].as_array_mut().ok_or_else(bad)? {
            crate::exact_shared_core::expand_field(role,"original_atom","original_atom_ref",
                |key|batch["atoms"].get(key.as_str()?)).map_err(|_|bad())?;
        }
    }
    let raw = serde_json::to_vec(&input).map_err(|_| bad())?;
    if format!("sha256:{:x}", Sha256::digest(&raw)) != expected
        || compact_native_source_report_inputs(&input)? != *capsule { return Err(bad()); }
    Ok(input)
}


/// Stream the original canonical JSON digest from the shared core. Only a
/// single answer row is expanded transiently; the complete expanded input
/// is never allocated. Object iteration follows serde_json's own map order.
pub(crate) fn verify_factored_report_capsule<'a>(capsule:&'a serde_json::Value,expected:&str)
    ->Result<&'a serde_json::Value,IndexedObservationError>{
    use serde_json::Value;
    use sha2::{Digest,Sha256};
    use std::io::{self,Write};
    let bad=||IndexedObservationError::InvalidReceipt;
    struct Sink{hash:Sha256,bytes:usize}
    impl Write for Sink{
        fn write(&mut self,buf:&[u8])->io::Result<usize>{
            self.bytes=self.bytes.checked_add(buf.len()).ok_or_else(||io::Error::new(io::ErrorKind::InvalidData,"byte count overflow"))?;
            self.hash.update(buf);Ok(buf.len())
        }
        fn flush(&mut self)->io::Result<()>{Ok(())}
    }
    impl Sink{
        fn new()->Self{Self{hash:Sha256::new(),bytes:0}}
        fn raw(&mut self,b:&[u8])->Result<(),IndexedObservationError>{
            self.write_all(b).map_err(|_|IndexedObservationError::InvalidReceipt)
        }
        fn json<T:serde::Serialize+?Sized>(&mut self,v:&T)->Result<(),IndexedObservationError>{
            serde_json::to_writer(self,v).map_err(|_|IndexedObservationError::InvalidReceipt)
        }
    }
    const HEADER_FIELDS:[&str;10]=["schema","original_input_sha256","original_input_json_bytes",
        "factored_body_json_bytes","role_atom_reference_count","factored_input",
        "semantic_omission_count","candidate_only","world_truth_paid","current_database_revision_verified"];
    if !capsule.as_object().is_some_and(|o|o.len()==HEADER_FIELDS.len()&&HEADER_FIELDS.iter().all(|k|o.contains_key(*k)))
        ||capsule["schema"]!="slr.native-source-report-capsule.v1"
        ||capsule["original_input_sha256"]!=expected
        ||capsule["semantic_omission_count"]!=0||capsule["candidate_only"]!=true
        ||capsule["world_truth_paid"]!=false||capsule["current_database_revision_verified"]!=false{
        return Err(bad());
    }
    let core=&capsule["factored_input"];
    if core["schema"]!="slr.native-source-report-inputs.v1"||core["shared_transaction_snapshot"]!=true
        ||core["candidate_only"]!=true||core["world_truth_paid"]!=false{return Err(bad());}
    let rel=&core["relations"];
    let batches=rel["original_factor_batches"].as_array().ok_or_else(bad)?;
    let mut sink=Sink::new();let mut count=0usize;
    sink.raw(b"{")?;
    for (i,(k,v)) in core.as_object().ok_or_else(bad)?.iter().enumerate(){
        if i>0{sink.raw(b",")?;}sink.json(k)?;sink.raw(b":")?;
        if k!="relations"{sink.json(v)?;continue;}
        sink.raw(b"{")?;
        for (j,(rk,rv)) in rel.as_object().ok_or_else(bad)?.iter().enumerate(){
            if j>0{sink.raw(b",")?;}sink.json(rk)?;sink.raw(b":")?;
            if rk!="answers"{sink.json(rv)?;continue;}
            sink.raw(b"[")?;
            for (n,row) in rv.as_array().ok_or_else(bad)?.iter().enumerate(){
                if n>0{sink.raw(b",")?;}
                let index=row["original_factor_batch_index"].as_u64().and_then(|x|usize::try_from(x).ok()).ok_or_else(bad)?;
                let batch=batches.get(index).ok_or_else(bad)?;
                if row["original_factor_batch_ref"]!=batch["batch_ref"]{return Err(bad());}
                let mut original=row.clone();
                for role in original["role_inverse"].as_array_mut().ok_or_else(bad)?{
                    crate::exact_shared_core::expand_field(role,"original_atom","original_atom_ref",|key|{
                        let atom=batch["atoms"].get(key.as_str()?)?;
                        (atom["candidate_ref"]==*key).then_some(atom)
                    }).map_err(|_|bad())?;
                    count=count.checked_add(1).ok_or_else(bad)?;
                }
                sink.json(&original)?;
            }
            sink.raw(b"]")?;
        }
        sink.raw(b"}")?;
    }
    sink.raw(b"}")?;
    let mut factored=Sink::new();factored.json(core)?;
    let digest=format!("sha256:{:x}",sink.hash.finalize());
    if capsule["original_input_json_bytes"].as_u64()!=Some(sink.bytes as u64)
        ||capsule["factored_body_json_bytes"].as_u64()!=Some(factored.bytes as u64)
        ||capsule["role_atom_reference_count"].as_u64()!=Some(count as u64)
        ||digest!=expected{
        return Err(bad());
    }
    Ok(core)
}

/// Read directly from the verified shared atom core. The existing report
/// semantics and original digest remain unchanged. This avoids full inverse
/// allocation, not the full inventory verification/MP scan.
pub fn query_native_source_report_capsule(capsule:&serde_json::Value,expected:&str,
    kind:&str,needle:&str,offset:usize,limit:usize)
    ->Result<serde_json::Value,IndexedObservationError>{
    let core=verify_factored_report_capsule(capsule,expected)?;
    native_source_world_report_inner(core,kind,needle,offset,limit,Some(expected))
}

fn report_role_atom<'a>(batch:&'a serde_json::Value,role:&'a serde_json::Value,factored:bool)
    ->Result<&'a serde_json::Value,IndexedObservationError>{
    let bad=||IndexedObservationError::InvalidReceipt;
    if factored{
        if role.get("original_atom").is_some(){return Err(bad());}
        let key=role["original_atom_ref"].as_str().ok_or_else(bad)?;
        let atom=batch["atoms"].get(key).ok_or_else(bad)?;
        if atom["candidate_ref"]!=key{return Err(bad());}
        Ok(atom)
    }else{
        let atom=&role["original_atom"];
        let key=atom["candidate_ref"].as_str().ok_or_else(bad)?;
        if batch["atoms"].get(key)!=Some(atom){return Err(bad());}
        Ok(atom)
    }
}

/// Agent-facing report over the existing checked predicate and name owners.
// This is a read projection, not a second semantic graph. A page returns
// recorded direct-child incidence; exact full-name alternatives remain
// separate and source-scoped. Co-region occurrence is NOT interaction.
// Historical name is an API alias, not a second book pipeline.
pub use native_source_world_report as native_source_book_report;

pub fn native_source_world_report(input:&serde_json::Value,kind:&str,needle:&str,offset:usize,limit:usize)
    ->Result<serde_json::Value,IndexedObservationError>{
    native_source_world_report_inner(input,kind,needle,offset,limit,None)
}

fn native_source_world_report_inner(input:&serde_json::Value,kind:&str,needle:&str,offset:usize,limit:usize,
    verified_original_digest:Option<&str>)->Result<serde_json::Value,IndexedObservationError>{
    PreparedNativeSourceReport::prepare(input,verified_original_digest,true)?.query(kind,needle,offset,limit)
}

use sensiblaw_core::shared_incidence::SharedIncidence;
use std::collections::{BTreeMap as ReportMap,BTreeSet as ReportSet};
use serde_json::Value as ReportValue;

#[derive(Debug)]
struct PreparedRole<'a>{
    atom:&'a ReportValue,
    occurrence:&'a ReportValue,
    role:&'a str,
    factor:&'a str,
    start:u64,
    end:u64,
    surface:&'a str,
    pos:&'a str,
    containing_mentions:Vec<usize>,
}
#[derive(Debug)]
struct PreparedRelation<'a>{
    relation:&'a str,
    region:&'a str,
    lemma:&'a str,
    roles:Vec<PreparedRole<'a>>,
}

/// Immutable, source/consumer/revision-bound prepared report. No external
/// index can be supplied: all postings are derived after verification from
/// the exact same borrowed inventory. Original atoms are borrowed, not
/// re-materialised. No live database freshness or semantic licence follows.
pub struct PreparedNativeSourceReport<'a>{
    base:ReportValue,
    demands:&'a [ReportValue],
    rows:Vec<PreparedRelation<'a>>,
    relation_index:SharedIncidence<usize,(u8,String)>,
    name_index:SharedIncidence<usize,String>,
}

/// Logical work counters, not a latency estimate or semantic coverage proof.
/// Posting traversal and page materialisation are reported separately.
#[derive(Debug,Clone,PartialEq,Eq,serde::Serialize)]
pub struct PreparedReportQueryWork{
    pub inventory_relation_count:usize,
    pub inventory_name_alternative_count:usize,
    pub matched_relation_count:usize,
    pub matched_name_alternative_count:usize,
    pub relation_rows_visited:usize,
    pub role_rows_visited:usize,
    pub containing_mention_refs_visited:usize,
    pub relation_rows_emitted:usize,
    pub name_alternatives_emitted:usize,
    pub global_inventory_preparations_during_query:usize,
    pub mp_recomputations_during_query:usize,
}

fn report_span(v:&ReportValue)->Result<(u64,u64),IndexedObservationError>{
    let bad=||IndexedObservationError::InvalidReceipt;
    let a=v["span"][0].as_u64().ok_or_else(bad)?;
    let b=v["span"][1].as_u64().ok_or_else(bad)?;
    if a>=b{return Err(bad());}Ok((a,b))
}

impl<'a> PreparedNativeSourceReport<'a>{
    /// Historical capsule preparation verifies the independently supplied
    /// original digest once. Rust borrowing prevents subsequent mutation
    /// of the backing capsule while this prepared owner remains live.
    pub fn from_capsule(capsule:&'a ReportValue,expected:&str)
        ->Result<Self,IndexedObservationError>{
        let input=verify_factored_report_capsule(capsule,expected)?;
        Self::prepare(input,Some(expected),true)
    }

    pub fn from_original(input:&'a ReportValue)->Result<Self,IndexedObservationError>{
        Self::prepare(input,None,true)
    }

    /// Exact transpose of the already validated direct-child containment
    /// relation. Owner keys are ordered local relation and role occurrences,
    /// not semantic actor IDs. No new mention or dependency inference.
    pub(crate) fn mention_role_incidence(&self)
        ->Result<SharedIncidence<(usize,usize),usize>,IndexedObservationError>{
        SharedIncidence::from_rows(
            self.rows.iter().enumerate().flat_map(|(i,r)|
                r.roles.iter().enumerate().map(move |(j,role)|
                    ((i,j),role.containing_mentions.iter().copied().collect::<ReportSet<_>>()))))
            .ok_or(IndexedObservationError::InvalidReceipt)
    }

    /// Internal manifest consumer: global MP is supplied by the verified
    /// manifest index. Do not compute or advertise a local spectral result.
    pub(crate) fn from_manifest_capsule(capsule:&'a ReportValue,expected:&str)
        ->Result<Self,IndexedObservationError>{
        let input=verify_factored_report_capsule(capsule,expected)?;
        Self::prepare(input,Some(expected),false)
    }

    fn prepare(input:&'a ReportValue,verified_original_digest:Option<&str>,compute_mp:bool)
        ->Result<Self,IndexedObservationError>{
        use serde_json::{json,Value};
        use sha2::{Digest,Sha256};
        let bad=||IndexedObservationError::InvalidReceipt;
        if input["schema"]!="slr.native-source-report-inputs.v1"||input["shared_transaction_snapshot"]!=true||
            input["candidate_only"]!=true||input["world_truth_paid"]!=false{return Err(bad());}
        let rel=&input["relations"];let names=&input["names"];
        let windowed=rel["scope"]=="bounded_recorded_checked_pnf_batches";
        if rel["schema"]!="slr.original-relation-query.v1"
            ||(!windowed&&rel["scope"]!="complete_recorded_checked_pnf_batches")
            ||rel["complete_recorded_query"]!=!windowed||rel["world_truth_paid"]!=false||
            names["schema"]!="slr.original-source-name-demands.v1"||names["identity_paid"]!=false||
            names["candidate_only"]!=true{return Err(bad());}
        for key in ["source_revision_ref","source_sha256","parser_run_ref"]{
            if rel[key]!=names[key]||rel[key].as_str().is_none(){return Err(bad());}
        }
        let batches=rel["original_factor_batches"].as_array().ok_or_else(bad)?;
        let rows=rel["answers"].as_array().ok_or_else(bad)?;
        let ds=names["demands"].as_array().ok_or_else(bad)?;
        if rel["answer_count"].as_u64()!=Some(rows.len() as u64){return Err(bad());}
        if windowed{
            let s=&rel["window_scope"];
            let coords=s["selected_region_coordinates"].as_array().ok_or_else(bad)?;
            let first=s["first_region"].as_u64().ok_or_else(bad)?;
            let n=s["selected_regions"].as_u64().ok_or_else(bad)?;
            let total=s["total_parser_job_regions"].as_u64().ok_or_else(bad)?;
            let requested=s["requested_regions"].as_u64().ok_or_else(bad)?;
            let end=first.checked_add(n).ok_or_else(bad)?;
            if s!=&names["window_scope"]||s["schema"]!="slr.source-report-window.v1"
                ||s["global_query_complete"]!=false||s["global_mp_paid"]!=false
                ||rel["full_document_parser_coverage"]!=false||names["full_document_parser_coverage"]!=false
                ||rel["complete_recorded_parser_region_batch_coverage"]!=false
                ||!(1..=64).contains(&requested)||first>=total||n!=requested.min(total-first)||n!=coords.len() as u64
                ||rel["original_region_count"].as_u64()!=Some(n)
                ||(!names["original_region_count"].is_null() && names["original_region_count"].as_u64()!=Some(n))
                ||s["next_first_region"]!=(if end<total{json!(end)}else{Value::Null}){return Err(bad());}
            let mut ids=ReportMap::new();
            let mut keys=ReportSet::new();
            let mut previous_end=0;
            for coord in coords{
                let r=coord["region_ref"].as_str().ok_or_else(bad)?;
                let key=coord["compilation_key"].as_str().ok_or_else(bad)?;
                let (a,b)=report_span(coord)?;
                if r.is_empty()||key.is_empty()||a<previous_end||!keys.insert(key)||ids.insert(r,(a,b)).is_some(){return Err(bad());}
                previous_end=b;
            }
            for batch in batches{
                let region=batch["region_ref"].as_str().ok_or_else(bad)?;
                let (start,end)=*ids.get(region).ok_or_else(bad)?;
                for atom in batch["atoms"].as_object().ok_or_else(bad)?.values(){
                    let (a,b)=report_span(atom)?;
                    if a<start||b>end{return Err(bad());}
                }
            }
            for d in ds{
                let coord=&d["original_coordinate"];
                let region=coord["original_region_ref"].as_str().ok_or_else(bad)?;
                let (start,end)=*ids.get(region).ok_or_else(bad)?;
                let (a,b)=report_span(coord)?;
                if a<start||b>end{return Err(bad());}
            }
        }else if rel.get("window_scope").is_some()||names.get("window_scope").is_some(){return Err(bad());}
        let mut by_region=ReportMap::<&str,Vec<usize>>::new();
        let mut name_counts=ReportMap::<&str,usize>::new();
        let mut ids=ReportSet::new();
        let mut name_rows=Vec::with_capacity(ds.len());
        for (i,d) in ds.iter().enumerate(){
            let c=&d["original_coordinate"];
            let (a,b)=report_span(c)?;
            let literal=c["literal"].as_str().ok_or_else(bad)?;
            let id=d["demand_ref"].as_str().ok_or_else(bad)?;
            let region=c["original_region_ref"].as_str().ok_or_else(bad)?;
            if !ids.insert(id)||literal.chars().count() as u64!=b-a||d["candidate_search_literal"]!=literal||
                d["candidate_only"]!=true||d["identity_paid"]!=false||
                c["source_revision_ref"]!=names["source_revision_ref"]||c["source_sha256"]!=names["source_sha256"]||
                c["parser_run_ref"]!=names["parser_run_ref"]||c["consumer_ref"]!=names["consumer_ref"]{return Err(bad());}
            by_region.entry(region).or_default().push(i);
            name_rows.push((i,ReportSet::from([literal.to_lowercase()])));
            if d["page_search_candidate"]==true{*name_counts.entry(literal).or_default()+=1;}
        }
        let name_index=SharedIncidence::from_rows(name_rows).ok_or_else(bad)?;
        let mut predicates=ReportMap::<&str,usize>::new();
        let mut dep_counts=ReportMap::<&str,usize>::new();
        let mut feature_rows=Vec::<ReportSet<String>>::new();
        let mut regions=Vec::<&str>::new();
        for batch in batches{
            let r=batch["region_ref"].as_str().ok_or_else(bad)?;
            if !compute_mp{continue;}
            let fs=source_report_batch_feature_row(batch).ok_or_else(bad)?;
            feature_rows.push(fs);regions.push(r);
        }
        let mut prepared=Vec::with_capacity(rows.len());
        let mut postings=Vec::with_capacity(rows.len());
        let mut recorded_regions=ReportSet::new();
        let mut relation_ids=ReportSet::new();
        for (n,row) in rows.iter().enumerate(){
            let index=row["original_factor_batch_index"].as_u64().and_then(|x|usize::try_from(x).ok()).ok_or_else(bad)?;
            let batch=batches.get(index).ok_or_else(bad)?;
            let r=batch["region_ref"].as_str().ok_or_else(bad)?;
            let relation=row["relation_ref"].as_str().ok_or_else(bad)?;
            if !relation_ids.insert(relation)||row["original_factor_batch_ref"]!=batch["batch_ref"]||
                row["semantic_coverage_paid"]!=false{return Err(bad());}
            let roles=row["role_inverse"].as_array().filter(|x|!x.is_empty()).ok_or_else(bad)?;
            let head=report_role_atom(batch,&roles[0],verified_original_digest.is_some())?;
            let lemma=head["lemma"].as_str().ok_or_else(bad)?;
            if roles[0]["original_role"]["role"]!="head"{return Err(bad());}
            *predicates.entry(lemma).or_default()+=1;
            recorded_regions.insert(r);
            postings.push((n,ReportSet::from([(0,r.to_owned()),(1,lemma.to_lowercase())])));
            let mentions=by_region.get(r).map(Vec::as_slice).unwrap_or(&[]);
            let mut prepared_roles=Vec::with_capacity(roles.len());
            for role in roles{
                let atom=report_role_atom(batch,role,verified_original_digest.is_some())?;
                let rf=role["original_role"]["role"].as_str().ok_or_else(bad)?;
                let factor=atom["candidate_ref"].as_str().ok_or_else(bad)?;
                if batch["atoms"].get(factor)!=Some(atom){return Err(bad());}
                let (a,b)=report_span(atom)?;
                let literal=atom["surface"].as_str().ok_or_else(bad)?;
                let pos=atom["pos"].as_str().ok_or_else(bad)?;
                *dep_counts.entry(rf).or_default()+=1;
                let mut containing_mentions=Vec::new();
                if rf!="head"{
                    for &i in mentions{
                        let nc=&ds[i]["original_coordinate"];let (x,y)=report_span(nc)?;
                        if x<=a&&b<=y{
                            let full=nc["literal"].as_str().ok_or_else(bad)?;
                            if full.chars().skip((a-x) as usize).take((b-a) as usize).collect::<String>()!=literal{return Err(bad());}
                            containing_mentions.push(i);
                        }
                    }
                }
                prepared_roles.push(PreparedRole{atom,occurrence:&role["original_role"]["occurrence"],role:rf,
                    factor,start:a,end:b,surface:literal,pos,containing_mentions});
            }
            prepared.push(PreparedRelation{relation,region:r,lemma,roles:prepared_roles});
        }
        let relation_index=SharedIncidence::from_rows(postings).ok_or_else(bad)?;
        let mut top_names=name_counts.into_iter().collect::<Vec<_>>();
        top_names.sort_by(|a,b|b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        let mut top_pred=predicates.into_iter().collect::<Vec<_>>();
        top_pred.sort_by(|a,b|b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        let mut mp_summary=if compute_mp{source_mp_candidate_diagnostic(&feature_rows)}
            else{json!({"status":"held_local_mp_not_requested_by_manifest_consumer","candidate_only":true})};
        let scores=mp_summary.as_object_mut().and_then(|m|m.remove("scores"));
        let mut review=Vec::new();
        if let Some(Value::Array(scores))=scores{
            let mut ix=(0..scores.len()).collect::<Vec<_>>();
            ix.sort_by(|&a,&b|scores[b]["above_edge_energy"].as_f64().unwrap_or(0.0)
                .total_cmp(&scores[a]["above_edge_energy"].as_f64().unwrap_or(0.0)).then(a.cmp(&b)));
            for i in ix.into_iter().take(12){review.push(json!([regions.get(i).ok_or_else(bad)?,scores[i]["above_edge_energy"]]));}
        }
        let input_digest=match verified_original_digest{
            Some(d)=>d.to_owned(),
            None=>format!("sha256:{:x}",Sha256::digest(serde_json::to_vec(input).map_err(|_|bad())?))
        };
        input["source_utf8_bytes"].as_u64().ok_or_else(bad)?;
        let mut base=json!({"schema":"slr.native-source-book-report.v1",
            "source_inventory_digest":input_digest,
            "source_revision_ref":rel["source_revision_ref"],"source_sha256":rel["source_sha256"],
            "parser_run_ref":rel["parser_run_ref"],"consumer_ref":names["consumer_ref"],
            "recorded_inventory_sha256":rel["recorded_inventory_sha256"],
            "source_utf8_bytes":input["source_utf8_bytes"],
            "counts":{"original_regions":rel["original_region_count"],"represented_regions":rel["represented_region_count"],
                "regions_with_predicates":recorded_regions.len(),"predicates":rows.len(),"name_alternatives":ds.len(),
                "original_factors":rel["original_factor_count"],"missing_original_tags":rel["missing_original_tag_count"]},
            "coverage":{"parser":rel["full_document_parser_coverage"],"checked_batches":rel["complete_recorded_parser_region_batch_coverage"],
                "unrepresented_region_count":rel["unrepresented_region_refs"].as_array().map_or(0,Vec::len),
                "coverage_residuals":rel["coverage_residuals"],"semantic_coverage_paid":false},
            "top_name_literals":top_names.into_iter().take(20).collect::<Vec<_>>(),
            "top_predicate_lemmas":top_pred.into_iter().take(20).collect::<Vec<_>>(),
            "recorded_role_counts":dep_counts,
            "mp_review":{"diagnostic":mp_summary,"high_energy_region_examples":review,"omission_authorized":false},
            "role_columns":["dependency","occurrence","token_ordinal","start","end","surface","pos","containing_name_alternatives"],
            "source_reopen_required_for_full_text":true,
            "same_region_is_not_interaction":true,"all_live_semantic_readings_covered":false,
            "canonical_source_retained":true,"semantic_omission_authorized":false,
            "candidate_only":true,"identity_paid":false,"world_truth_paid":false,"writes_database":false});
        if windowed{
            base["window_scope"]=rel["window_scope"].clone();
            base["query_scope"]="selected_parser_job_window_only".into();
            base["mp_review"]["scope"]="selected_parser_job_window_only".into();
        }
        Ok(Self{base,demands:ds,rows:prepared,relation_index,name_index})
    }

    /// Query only the relevant posting fibres; global MP, counts, digest
    /// and role containment checks are reused. A pair still requires the
    /// same distinct-factor/disjoint-span witness for a direct recorded hit.
    pub fn query(&self,kind:&str,needle:&str,offset:usize,limit:usize)
        ->Result<ReportValue,IndexedObservationError>{
        self.query_with_work(kind,needle,offset,limit).map(|(report,_)|report)
    }

    pub fn query_with_work(&self,kind:&str,needle:&str,offset:usize,limit:usize)
        ->Result<(ReportValue,PreparedReportQueryWork),IndexedObservationError>{
        use serde_json::json;
        use sha2::{Digest,Sha256};
        let bad=||IndexedObservationError::InvalidReceipt;
        if !matches!(kind,"overview"|"name"|"pair"|"predicate"|"region")||!(1..=100).contains(&limit)||
            (kind=="overview"&&!needle.is_empty())||(kind!="overview"&&needle.trim().is_empty()){return Err(bad());}
        let query=needle.to_lowercase();
        let pair:Option<[String;2]>=if kind=="pair"{
            let p:[String;2]=serde_json::from_str(needle).map_err(|_|bad())?;
            let p=p.map(|s|s.to_lowercase());
            if p.iter().any(|s|s.trim().is_empty())||p[0]==p[1]{return Err(bad());}
            Some(p)
        }else{None};
        let mut matching_mentions=ReportSet::<usize>::new();
        let mut by_region=ReportMap::<&str,ReportSet<usize>>::new();
        let mut region_sets=Vec::<ReportSet<&str>>::new();
        if matches!(kind,"name"|"pair"){
            let keys:Vec<&String>=match &pair{Some(p)=>p.iter().collect(),None=>vec![&query]};
            for key in keys{
                let mut regions=ReportSet::new();
                if let Some(posting)=self.name_index.owners_for(key){
                    for &i in posting{
                        let nc=&self.demands[i]["original_coordinate"];
                        let region=nc["original_region_ref"].as_str().ok_or_else(bad)?;
                        regions.insert(region);matching_mentions.insert(i);
                        by_region.entry(region).or_default().insert(i);
                    }
                }
                region_sets.push(regions);
            }
        }
        let matched:ReportSet<usize>=match kind{
            "overview"=>self.relation_index.owners().clone(),
            "predicate"=>self.relation_index.owners_for(&(1,query.clone())).cloned().unwrap_or_default(),
            "region"=>self.relation_index.owners_for(&(0,needle.to_owned())).cloned().unwrap_or_default(),
            "name"|"pair"=>{
                let mut regions=region_sets.first().cloned().unwrap_or_default();
                for s in region_sets.iter().skip(1){regions=regions.intersection(s).copied().collect();}
                let mut owners=ReportSet::new();
                for r in regions{
                    if let Some(posting)=self.relation_index.owners_for(&(0,r.to_owned())){
                        owners.extend(posting.iter().copied());
                    }
                }
                owners
            },
            _=>return Err(bad()),
        };
        let name_occurrence_count=matching_mentions.len();
        let name_page=matching_mentions.iter().skip(offset).take(limit).map(|&i|{
            let d=&self.demands[i];let nc=&d["original_coordinate"];
            json!([nc["literal"],nc["original_region_ref"],nc["span"],d["demand_ref"]])
        }).collect::<Vec<_>>();
        let match_count=matched.len();
        let mut work=PreparedReportQueryWork{
            inventory_relation_count:self.rows.len(),inventory_name_alternative_count:self.demands.len(),
            matched_relation_count:match_count,matched_name_alternative_count:name_occurrence_count,
            relation_rows_visited:0,role_rows_visited:0,containing_mention_refs_visited:0,
            relation_rows_emitted:0,name_alternatives_emitted:name_page.len(),
            global_inventory_preparations_during_query:0,mp_recomputations_during_query:0,
        };
        let mut direct_matches=0usize;
        let mut selected=Vec::new();
        let empty=ReportSet::new();
        // For non-name queries, only open the requested relation page.
        // Name/pair aggregate direct counts require all matching rows,
        // not all original rows; role payloads stay borrowed throughout.
        let name_query=matches!(kind,"name"|"pair");
        let page_end=offset.saturating_add(limit);
        let iterator:Box<dyn Iterator<Item=(usize,&usize)>+'_>=if name_query{
            Box::new(matched.iter().enumerate())
        }else{
            Box::new(matched.iter().enumerate().skip(offset).take(limit))
        };
        for (position,&i) in iterator{
            work.relation_rows_visited+=1;
            let row=self.rows.get(i).ok_or_else(bad)?;
            let region_matches=by_region.get(row.region).unwrap_or(&empty);
            let on_page=position>=offset&&position<page_end;
            let mut direct=ReportMap::<usize,ReportSet<&str>>::new();
            let mut incidence=Vec::new();
            for role in &row.roles{
                work.role_rows_visited+=1;
                // Only name queries need direct-role matching. Other modes
                // materialise containment references solely for the page.
                if name_query{
                    for &j in &role.containing_mentions{
                        work.containing_mention_refs_visited+=1;
                        if region_matches.contains(&j){direct.entry(j).or_default().insert(role.factor);}
                    }
                }
                if on_page{
                    work.containing_mention_refs_visited+=role.containing_mentions.len();
                    let containing=role.containing_mentions.iter().map(|&j|{
                        let nc=&self.demands[j]["original_coordinate"];
                        json!([nc["literal"],nc["span"][0],nc["span"][1]])
                    }).collect::<Vec<_>>();
                    incidence.push(json!([role.role,role.occurrence,role.atom["token_ordinal"],
                        role.start,role.end,role.surface,role.pos,containing]));
                }
            }
            let mut distinct_pair=false;
            if let Some(p)=&pair{
                for (&i,fi) in &direct{
                    if !self.demands[i]["candidate_search_literal"].as_str().is_some_and(|s|s.to_lowercase()==p[0]){continue;}
                    let (a,b)=report_span(&self.demands[i]["original_coordinate"])?;
                    for (&j,fj) in &direct{
                        if !self.demands[j]["candidate_search_literal"].as_str().is_some_and(|s|s.to_lowercase()==p[1]){continue;}
                        let (x,y)=report_span(&self.demands[j]["original_coordinate"])?;
                        if (b<=x||y<=a)&&fi.iter().any(|f|fj.iter().any(|g|f!=g)){distinct_pair=true;}
                    }
                }
            }
            if if kind=="pair"{distinct_pair}else{!direct.is_empty()}{direct_matches+=1;}
            if on_page{
                let contextual=region_matches.iter().map(|&j|{
                    let nc=&self.demands[j]["original_coordinate"];json!([nc["literal"],nc["span"]])
                }).collect::<Vec<_>>();
                selected.push(json!({"relation_ref":row.relation,"region_ref":row.region,"head_lemma":row.lemma,
                    "role_rows":incidence,"query_name_occurrences_in_region":contextual,
                    "query_name_direct_role_count":direct.len(),
                    "status":if kind=="pair"{if distinct_pair{"both_names_distinct_direct_roles"}else{"same_region_only_or_partial_direct_role"}}
                        else if kind=="name"&&direct.is_empty(){"same_region_only"}else{"recorded_direct_dependency"},
                    "semantic_actor_or_interaction_paid":false}));
            }
        }
        let mut body=self.base.clone();
        body["query"]=json!({"kind":kind,"literal":needle,"offset":offset,"limit":limit,"match_count":match_count,
            "direct_name_match_count":if name_query{Some(direct_matches)}else{None},
            "matching_name_occurrence_count":name_occurrence_count,"matching_name_occurrence_page":name_page,
            "name_occurrence_next_offset":if offset.saturating_add(name_page.len())<name_occurrence_count{Some(offset+name_page.len())}else{None},
            "next_offset":if offset.saturating_add(selected.len())<match_count{Some(offset+selected.len())}else{None},
            "recorded_relation_match_empty":match_count==0,"world_absence_paid":false});
        work.relation_rows_emitted=selected.len();
        body["relations"]=json!(selected);
        let raw=serde_json::to_vec(&body).map_err(|_|bad())?;
        let bytes=raw.len();
        let original=self.base["source_utf8_bytes"].as_u64().ok_or_else(bad)?;
        Ok((json!({"report":body,"report_body_sha256":format!("sha256:{:x}",Sha256::digest(&raw)),
            "report_body_json_bytes":bytes,"source_utf8_bytes":original,
            "report_body_smaller_than_original":(bytes as u64)<original,
            "measurement":"compact JSON view, excludes DB and envelope; not semantic sufficiency or physical compression"}),work))
    }
}

/// Common exact binary feature chart for both prepared and cross-window
/// candidate MP. No semantic promotion or feature selection occurs here.
pub fn source_report_batch_feature_row(batch:&serde_json::Value)->Option<std::collections::BTreeSet<String>>{
    batch["atoms"].as_object()?.values().map(|atom|
        serde_json::to_string(&(&atom["pos"],&atom["dependency"],&atom["lemma"])).ok()).collect()
}
pub fn source_mp_candidate_diagnostic(rows:&[std::collections::BTreeSet<String>])->serde_json::Value{
    use serde_json::json;
    use std::collections::BTreeMap;
    let n=rows.len();
    let mut df=BTreeMap::<String,usize>::new();
    for r in rows{for f in r{*df.entry(f.clone()).or_default()+=1;}}
    let mut cols:Vec<_>=df.into_iter().filter(|(_,c)|*c>0&&*c<n).collect();
    cols.sort_by(|a,b|b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let eligible=cols.len();cols.truncate(32);
    let p=cols.len();
    if n<2||p==0{return json!({"status":"held_degenerate_panel","n":n,"p":p,"candidate_only":true});}
    let x:Vec<Vec<f64>>=rows.iter().map(|r|cols.iter().map(|(f,c)|
        (if r.contains(f){1.0}else{0.0})-*c as f64/n as f64).collect()).collect();
    let mut a=vec![vec![0.0;p];p];let mut v=a.clone();
    for i in 0..p{v[i][i]=1.0;for j in i..p{
        let c=x.iter().map(|r|r[i]*r[j]).sum::<f64>()/(n-1) as f64;
        a[i][j]=c;a[j][i]=c;
    }}
    finish_source_mp(n,eligible,cols,x,a,v)
}

/// Global binary incidence fold: first moments determine feature selection,
/// intersection cardinalities give exact integer second moments. Centering
/// and diagonalization occur once on the global panel, never per-shard means.
pub fn source_mp_incidence_diagnostic(incidence:&sensiblaw_core::shared_incidence::SharedIncidence<usize,String>)
    ->serde_json::Value{
    use sensiblaw_core::shared_incidence::BinaryPanelMoments;
    let panel=BinaryPanelMoments::from_incidence(incidence,32);
    source_mp_from_moments(incidence,&panel)
}

/// Use the exact cached moments after a checked row delta. Ranking and the
/// eigensystem can change globally even when only one source row changed.
/// Scores are recomputed as diagnostic output, never semantic evaluation.
pub fn source_mp_incremental_diagnostic<O:Ord+Clone>(
    index:&sensiblaw_core::shared_incidence::IncrementalBinaryMoments<O,String>)
    ->serde_json::Value{
    // Preserve the original fixed 32-feature diagnostic policy; a caller
    // using a different panel cap cannot silently substitute its result.
    let panel=index.panel();
    if panel.columns().len()!=panel.eligible().min(32){
        return serde_json::json!({"status":"held_foreign_panel_policy","candidate_only":true});
    }
    source_mp_from_moments(index.incidence(),panel)
}

fn source_mp_from_moments<O:Ord+Clone>(
    incidence:&sensiblaw_core::shared_incidence::SharedIncidence<O,String>,
    panel:&sensiblaw_core::shared_incidence::BinaryPanelMoments<String>)
    ->serde_json::Value{
    use serde_json::json;
    let n=panel.n();
    let cols=panel.columns().to_vec();
    let eligible=panel.eligible();
    let p=cols.len();
    if n<2||p==0{return json!({"status":"held_degenerate_panel","n":n,"p":p,"candidate_only":true});}
    let postings=cols.iter().map(|(f,_)|&incidence.coordinates()[f]).collect::<Vec<_>>();
    let x=incidence.owners().iter().map(|i|cols.iter().zip(&postings).map(|((_,c),s)|
        (if s.contains(i){1.0}else{0.0})-*c as f64/n as f64).collect::<Vec<_>>()).collect::<Vec<_>>();
    let mut a=vec![vec![0.0;p];p];let mut v=a.clone();
    for i in 0..p{
        v[i][i]=1.0;
        for j in i..p{
            let both=panel.pair(i,j).expect("owned square moment panel");
            let c=(both as f64-cols[i].1 as f64*cols[j].1 as f64/n as f64)/(n-1) as f64;
            a[i][j]=c;a[j][i]=c;
        }
    }
    finish_source_mp(n,eligible,cols,x,a,v)
}

fn finish_source_mp(n:usize,eligible:usize,cols:Vec<(String,usize)>,x:Vec<Vec<f64>>,
    mut a:Vec<Vec<f64>>,mut v:Vec<Vec<f64>>)->serde_json::Value{
    use serde_json::json;
    let p=cols.len();
    let variance=(0..p).map(|i|a[i][i]).sum::<f64>()/p as f64;
    let gamma=p as f64/(n-1) as f64;
    let edge=variance*(1.0+gamma.sqrt()).powi(2);
    let tol=1e-12*variance.max(1.0);
    let mut converged=false;
    for _ in 0..(100*p*p){
        let(mut i,mut j,mut mx)=(0,0,0.0);
        for k in 0..p{for l in k+1..p{if a[k][l].abs()>mx{i=k;j=l;mx=a[k][l].abs();}}}
        if mx<=tol{converged=true;break;}
        let theta=0.5*(2.0*a[i][j]).atan2(a[j][j]-a[i][i]);
        let(c,s)=(theta.cos(),theta.sin());
        let(ai,aj,off)=(a[i][i],a[j][j],a[i][j]);
        for k in 0..p{if k!=i&&k!=j{
            let(u,w)=(a[k][i],a[k][j]);
            a[k][i]=c*u-s*w;a[i][k]=a[k][i];a[k][j]=s*u+c*w;a[j][k]=a[k][j];
        }}
        a[i][i]=c*c*ai-2.0*s*c*off+s*s*aj;
        a[j][j]=s*s*ai+2.0*s*c*off+c*c*aj;
        a[i][j]=0.0;a[j][i]=0.0;
        for k in 0..p{let(u,w)=(v[k][i],v[k][j]);v[k][i]=c*u-s*w;v[k][j]=s*u+c*w;}
    }
    if !converged||!variance.is_finite()||variance<=0.0||
        (0..p).any(|i|!a[i][i].is_finite()||a[i][i] < -tol){
        return json!({"status":"held_numeric_diagonalization","candidate_only":true,"n":n,"p":p});
    }
    let eigen:Vec<_>=(0..p).map(|i|a[i][i].max(0.0)).collect();
    let modes:Vec<_>=(0..p).filter(|i|eigen[*i]>edge+tol).collect();
    let scores:Vec<_>=x.iter().enumerate().map(|(i,r)|{
        let total=r.iter().map(|z|z*z).sum::<f64>();
        let retained=modes.iter().map(|j|(0..p).map(|k|r[k]*v[k][*j]).sum::<f64>().powi(2)).sum::<f64>();
        json!({"event_index":i,"centered_energy":total,"above_edge_energy":retained,
            "display_rank_signal_only":true})
    }).collect();
    json!({"status":"candidate_only_uncalibrated_iid_baseline","n":n,"p":p,
        "eligible_variable_features":eligible,"feature_cap":32,"feature_columns":cols,
        "gamma":gamma,"variance":variance,"mp_upper":edge,"eigenvalues":eigen,
        "above_edge_modes":modes,"scores":scores,"semantic_authority_paid":false,
        "source_specific_null_paid":false,"finite_sample_significance_paid":false,
        "rows_hidden":0,"attribution":"Marchenko–Pastur; DASHI finite numeric/protected reduction donors"})
}

// Source-local proper-name atoms nominate entity investigation, never a
// resolved QID or a page title. Full name span expansion belongs to the
// existing native nominal_span_indices / mention binding owner.
fn book_participant_entity_demands(native:&serde_json::Value,consumer:&str)
    ->Vec<serde_json::Value>{
    use serde_json::{json,Value};
    use std::collections::BTreeMap;
    use sha2::{Digest,Sha256};
    let mut by_occurrence=BTreeMap::<(u64,u64,String),Vec<Value>>::new();
    for row in native["answers"].as_array().into_iter().flatten(){
        for role in row["role_inverse"].as_array().into_iter().flatten(){
            if role["original_role"]["role"]=="head"{continue;}
            let atom=&role["original_atom"];
            if atom["pos"]!="PROPN"{continue;}
            let Some(start)=atom["span"][0].as_u64()else{continue};
            let Some(end)=atom["span"][1].as_u64()else{continue};
            let Some(literal)=atom["text"].as_str()else{continue};
            if start>=end||literal.chars().count() as u64!=end-start{continue;}
            by_occurrence.entry((start,end,literal.to_owned())).or_default().push(json!({
                "relation_ref":row["relation_ref"],"role_inverse":role}));
        }
    }
    by_occurrence.into_iter().map(|((start,end,literal),incidence)|{
        let coordinate=json!({"source_revision_ref":native["source_revision_ref"],
            "source_sha256":native["source_sha256"],"parser_run_ref":native["parser_run_ref"],
            "numeric_run_ref":native["numeric_run_ref"],"snapshot_ref":native["snapshot_ref"],
            "packet_sha256":native["packet_sha256"],"span":[start,end],"literal":literal,
            "consumer_ref":consumer});
        let digest=format!("{:x}",Sha256::digest(coordinate.to_string().as_bytes()));
        json!({"demand_ref":format!("candidate-entity-mention:sha256:{digest}"),
            "original_coordinate":coordinate,"incident_relations":incidence,
            "demand_kind":"source_bound_proper_name_atom_resolution",
            "target_provider_candidates":["wikidata","wikipedia"],
            "candidate_search_literal":literal,"full_mention_span_paid":false,
            "resolved_qid":null,"resolved_page_revision":null,
            "access_scope":null,"status":"requires_native_mention_expansion_and_governed_resolution",
            "candidate_only":true,"identity_paid":false,"provider_acquisition_executed":false,
            "creates_acquisition_authority":false,"world_truth_paid":false})
    }).collect()
}

/// Reuse the native participant-atom owner for a single source (article, book,
/// or other native chart) without requiring an unrelated comparison source.
/// This is only a coordinate adapter to the existing containment join.
pub fn native_predicate_name_join_input(native:&serde_json::Value,names:&serde_json::Value)
    ->Result<serde_json::Value,IndexedObservationError>{
    use serde_json::json;
    let bad=||IndexedObservationError::InvalidReceipt;
    if native["schema"]!="slr.original-relation-query.v1"||
        native["query_relation_type"]!="predicate"||
        native["complete_recorded_query"]!=true||
        native["world_truth_paid"]!=false||native["governed_identity_paid"]!=false||
        native["source_revision_ref"]!=names["source_revision_ref"]||
        native["source_sha256"]!=names["source_sha256"]||
        native["parser_run_ref"]!=names["parser_run_ref"]{
        return Err(bad());}
    let answers=native["answers"].as_array().ok_or_else(bad)?;
    if native["answer_count"].as_u64()!=Some(answers.len() as u64){return Err(bad());}
    let consumer=names["consumer_ref"].as_str().filter(|v|!v.trim().is_empty()).ok_or_else(bad)?;
    let input=json!({"schema":"slr.heterogeneous-predicate-overlap.v1","consumer_ref":consumer,
        "right_source":{"revision":native["source_revision_ref"],"sha256":native["source_sha256"],
            "parser_run_ref":native["parser_run_ref"]},
        "book_participant_entity_demands":book_participant_entity_demands(native,consumer)});
    // Verify the existing inverse before returning the adapter input.
    attach_source_name_event_incidence(&input,names)?;
    Ok(input)
}

/// Join source-wide original name alternatives to the exact participant
/// atom occurrences. All containing spans survive; no surname/full-name
/// choice, entity identity or provider authorization follows from containment.
pub fn attach_source_name_event_incidence(overlap:&serde_json::Value,names:&serde_json::Value)
    ->Result<serde_json::Value,IndexedObservationError>{
    use serde_json::{json,Value};
    use std::collections::{BTreeMap,BTreeSet};
    let bad=||IndexedObservationError::InvalidReceipt;
    let source=&overlap["right_source"];
    if overlap["schema"]!="slr.heterogeneous-predicate-overlap.v1"||
        names["schema"]!="slr.original-source-name-demands.v1"||
        overlap["consumer_ref"]!=names["consumer_ref"]||
        source["revision"]!=names["source_revision_ref"]||
        source["sha256"]!=names["source_sha256"]||source["parser_run_ref"]!=names["parser_run_ref"]||
        names["candidate_only"]!=true||names["identity_paid"]!=false||names["writes_database"]!=false{
        return Err(bad());
    }
    let spans=|v:&Value|->Result<(u64,u64),IndexedObservationError>{
        let a=v["span"][0].as_u64().ok_or_else(bad)?;
        let b=v["span"][1].as_u64().ok_or_else(bad)?;
        let literal=v["literal"].as_str().ok_or_else(bad)?;
        if a>=b||literal.chars().count() as u64!=b-a{return Err(bad());}Ok((a,b))
    };
    let demands=names["demands"].as_array().ok_or_else(bad)?;
    let mut ordered=Vec::new();let mut seen=BTreeSet::new();
    for (i,d) in demands.iter().enumerate(){
        let c=&d["original_coordinate"];
        let (a,b)=spans(c)?;
        let id=d["demand_ref"].as_str().ok_or_else(bad)?;
        if !seen.insert(id)||c["source_revision_ref"]!=names["source_revision_ref"]||
            c["source_sha256"]!=names["source_sha256"]||c["parser_run_ref"]!=names["parser_run_ref"]||
            c["literal"]!=d["candidate_search_literal"]||d["candidate_only"]!=true||d["identity_paid"]!=false{
            return Err(bad());}
        ordered.push((a,b,i));
    }
    ordered.sort_unstable();
    let atoms=overlap["book_participant_entity_demands"].as_array().ok_or_else(bad)?;
    let mut atom_order=Vec::new();
    for (i,d) in atoms.iter().enumerate(){
        let c=&d["original_coordinate"];
        if c["source_revision_ref"]!=names["source_revision_ref"]||c["source_sha256"]!=names["source_sha256"]||
            c["parser_run_ref"]!=names["parser_run_ref"]{return Err(bad());}
        let (a,b)=spans(c)?;atom_order.push((a,b,i));
    }
    atom_order.sort_unstable();
    let mut active=BTreeMap::<(u64,usize),u64>::new();let mut next=0usize;
    let mut inverse=Vec::new();let mut name_to_atoms=BTreeMap::<usize,Vec<usize>>::new();
    for (a,b,i) in atom_order{
        while next<ordered.len()&&ordered[next].0<=a{
            let (start,end,j)=ordered[next];active.insert((end,j),start);next+=1;
        }
        active.retain(|(end,_),_|*end>a);
        let mut hits=Vec::new();
        for (&(end,j),&start) in &active{
            if start<=a&&b<=end{
                let full=demands[j]["candidate_search_literal"].as_str().ok_or_else(bad)?;
                let part=atoms[i]["candidate_search_literal"].as_str().ok_or_else(bad)?;
                if full.chars().skip((a-start) as usize).take((b-a) as usize).collect::<String>()!=part{
                    return Err(bad());}
                hits.push(j);name_to_atoms.entry(j).or_default().push(i);
            }
        }
        hits.sort_unstable();
        inverse.push(json!({"participant_atom_index":i,"participant_atom_demand_ref":atoms[i]["demand_ref"],
            "containing_name_indices":hits,"status":if hits.is_empty(){"no_original_name_span"}else if hits.len()==1{"one_span_candidate"}else{"multiple_span_alternatives"},
            "identity_paid":false}));
    }
    let names_with_incidence:Vec<_>=demands.iter().enumerate().map(|(i,d)|{
        let linked=name_to_atoms.remove(&i).unwrap_or_default();
        json!({"name_index":i,"demand_ref":d["demand_ref"],"literal":d["candidate_search_literal"],
            "original_coordinate":d["original_coordinate"],"participant_atom_indices":linked,
            "event_incidence_available":!linked.is_empty(),"identity_paid":false})
    }).collect();
    Ok(json!({"schema":"slr.source-name-event-incidence.v1","source_revision_ref":names["source_revision_ref"],
        "source_sha256":names["source_sha256"],"parser_run_ref":names["parser_run_ref"],
        "names":names_with_incidence,"participant_atom_inverse":inverse,
        "all_original_name_demands_retained":true,"all_participant_atoms_retained":true,
        "candidate_only":true,"identity_paid":false,"world_truth_paid":false,
        "provider_acquisition_executed":false,"writes_database":false}))
}

/// Deterministic stratified human inspection rows. Original members are
/// retained in the main overlap receipt. This is a review sample, not
/// measured precision or a representative statistical estimate.
fn event_review_samples(left:&[serde_json::Value],right:&[serde_json::Value],
    coverage:&serde_json::Value)->serde_json::Value{
    use serde_json::json;
    use std::collections::BTreeMap;
    let mut wiki_counts=BTreeMap::<String,usize>::new();
    let mut book_counts=BTreeMap::<String,usize>::new();
    let mut wiki=Vec::new();let mut book=Vec::new();
    for r in coverage["wiki_occurrences"].as_array().into_iter().flatten(){
        let key=r["status"].as_str().unwrap_or("unknown").to_owned();
        let count=wiki_counts.entry(key).or_default();*count+=1;
        if *count<=5{
            let i=r["member_index"].as_u64().unwrap_or(u64::MAX) as usize;
            if let Some(m)=left.get(i){wiki.push(json!({"status":r,"original":m["original"],"member_ref":m["member_ref"]}));}
        }
    }
    for r in coverage["book_head_occurrences"].as_array().into_iter().flatten(){
        let key=r["status"].as_str().unwrap_or("unknown").to_owned();
        let count=book_counts.entry(key).or_default();*count+=1;
        if *count<=5{
            let original:Vec<_>=r["relation_member_indices"].as_array().into_iter().flatten()
                .filter_map(|v|v.as_u64().and_then(|i|right.get(i as usize))).collect();
            let partners:Vec<_>=r["dependent_partner_witness_indices"].as_array().into_iter().flatten()
                .filter_map(|v|v.as_u64().and_then(|i|left.get(i as usize))).collect();
            book.push(json!({"status":r,"original_relation_members":original,
                "dependent_wiki_partner_witnesses":partners}));
        }
    }
    json!({"schema":"slr.event-coverage-usability-sample.v1","wiki_status_counts":wiki_counts,
        "book_status_counts":book_counts,"wiki_samples":wiki,"book_samples":book,
        "sample_cap_per_status_per_side":5,"sample_policy":"deterministic first original occurrences per status; not statistical sample",
        "manual_review_complete":false,"semantic_precision_paid":false,
        "whole_source_absence_paid":false,"candidate_only":true})
}

pub fn inspect_heterogeneous_predicate_overlap(receipt:&serde_json::Value,
    native:&serde_json::Value,consumer:&str)->Result<serde_json::Value,IndexedObservationError>{
    use serde_json::{json,Value};
    use std::collections::{BTreeMap,BTreeSet};
    use sha2::{Digest,Sha256};
    let bad=||IndexedObservationError::InvalidReceipt;
    let progress=sensiblaw_core::progress::Progress::new("heterogeneous-indexed-receipt","members",None);
    let inv=indexed_inventory_observations(receipt)?;
    if consumer.trim().is_empty() || native["schema"]!="slr.original-relation-query.v1"
        ||native["query_relation_type"]!="predicate"||native["exact_persisted_packet_readback"]!=true
        ||native["complete_recorded_query"]!=true||native["all_live_semantic_readings_covered"]!=false
        ||native["governed_identity_paid"]!=false||native["world_truth_paid"]!=false{return Err(bad());}
    let rev=native["source_revision_ref"].as_str().filter(|x|!x.is_empty()).ok_or_else(bad)?;
    let sha=native["source_sha256"].as_str().filter(|x|x.len()==64&&x.bytes().all(|b|b.is_ascii_hexdigit())).ok_or_else(bad)?;
    if native["document_ref"]!=format!("document:sha256:{sha}"){return Err(bad());}
    // Source revisions and bytes are separate. Equal bytes at different
    // revisions are not sufficient to establish identical manifestation.
    let left_rev=receipt["inventory"]["article_revision"].as_str().ok_or_else(bad)?;
    let left_sha=receipt["source_sha256"].as_str().ok_or_else(bad)?;
    if rev==left_rev && sha==left_sha{return Err(bad());}
    let rows=native["answers"].as_array().ok_or_else(bad)?;
    if native["answer_count"].as_u64()!=Some(rows.len() as u64)
        ||native["relation_type_inventory"]["predicate"].as_u64().unwrap_or(0)!=rows.len() as u64{return Err(bad());}
    let lane="article_lanes:event_candidates";
    let left_available=!inv.unavailable_lanes.iter().any(|s|s==lane)
        &&receipt["inventory"]["article_lanes"].get("event_candidates").is_some();
    let mut left=Vec::new();
    let mut right=Vec::new();
    // Separate surface and lemma channels, case-sensitive original surface,
    // lowercase lemma diagnostic only. Role shape retains parser-local labels.
    let features=|head:&Value| -> Vec<(String,String)> {
        let mut out=Vec::new();
        if let Some(v)=head["surface"].as_str().or_else(||head["text"].as_str()).filter(|v|!v.is_empty()){
            out.push(("literal_surface".into(),v.into()));
        }
        if let Some(v)=head["lemma"].as_str().filter(|v|!v.is_empty()){
            out.push(("predicate_lemma".into(),v.to_lowercase()));
        }
        out
    };
    let mut index=BTreeMap::<(String,String),(Vec<usize>,Vec<usize>)>::new();
    let left_count=inv.members.iter().filter(|m|m.lane==lane).count();
    progress.phase("heterogeneous-left-index","occurrences",Some(left_count),0,"indexed event candidates");
    for m in inv.members.iter().filter(|m|m.lane==lane){
        progress.update(left.len(),"constructing left retrieval features");
        let head=&m.original["predicate"];
        let mut keys=features(head);
        let mut dependents=Vec::new();
        for lane in ["actors","patients"]{
            if let Some(atoms)=m.original[lane].as_array(){
                for atom in atoms{
                    if let Some(dep)=atom["dep"].as_str(){dependents.push((dep,atom));}
                }
            }
        }
        keys.extend(dependent_overlap_features(head,&dependents));
        let i=left.len();
        for k in &keys{index.entry(k.clone()).or_default().0.push(i);}
        left.push(json!({"member_ref":m.observation.request_ref,"ordinal":m.ordinal,
            "features":keys,"original":m.original}));
    }
    progress.update(left.len(),"left retrieval features built");
    progress.phase("heterogeneous-right-index","relation_rows",Some(rows.len()),0,"original numeric candidates");
    let mut seen=BTreeSet::new();
    for row in rows{
        progress.update(right.len(),"constructing right retrieval features and inverse");
        if row["original_relation"]["type"]!="predicate"{return Err(bad());}
        let id=row["relation_ref"].as_str().filter(|s|!s.is_empty()).ok_or_else(bad)?;
        if !seen.insert(id){return Err(bad());}
        let roles=row["role_inverse"].as_array().ok_or_else(bad)?;
        let heads:Vec<_>=roles.iter().filter(|r|r["original_role"]["role"]=="head").collect();
        if heads.len()!=1{return Err(bad());}
        let head=&heads[0]["original_atom"];
        let mut keys=features(head);
        let dependents:Vec<_>=roles.iter().filter(|r|r["original_role"]["role"]!="head")
            .filter_map(|r|{
                let atom=&r["original_atom"];
                atom["dependency"].as_str().map(|dep|(dep,atom))
            }).collect();
        keys.extend(dependent_overlap_features(head,&dependents));
        let i=right.len();
        for k in &keys{index.entry(k.clone()).or_default().1.push(i);}
        right.push(json!({"member_ref":id,"ordinal":i,"features":keys,"original":row}));
    }
    let mut matched_l=BTreeMap::<String,BTreeSet<usize>>::new();
    let mut matched_r=BTreeMap::<String,BTreeSet<usize>>::new();
    let mut ambiguity_l=BTreeMap::<String,BTreeSet<usize>>::new();
    let mut ambiguity_r=BTreeMap::<String,BTreeSet<usize>>::new();
    let mut groups=Vec::new();
    progress.update(right.len(),"right retrieval features built");
    let group_count=index.len();
    progress.phase("heterogeneous-postings","feature_groups",Some(group_count),0,"factorised posting lists");
    for ((axis,value),(l,r)) in index{
        progress.update(groups.len(),"constructing directional postings");
        if !l.is_empty()&&!r.is_empty(){
            matched_l.entry(axis.clone()).or_default().extend(l.iter().copied());
            matched_r.entry(axis.clone()).or_default().extend(r.iter().copied());
            if l.len()!=1||r.len()!=1{
                ambiguity_l.entry(axis.clone()).or_default().extend(l.iter().copied());
                ambiguity_r.entry(axis.clone()).or_default().extend(r.iter().copied());
            }
        }
        let status=match(l.len(),r.len()){(1,1)=>"singleton_candidate",(_,0)=>"left_feature_only",
            (0,_)=>"right_feature_only",_=>"ambiguous_candidates"};
        groups.push(json!({"axis":axis,"value":value,"left_members":l,"right_members":r,
            "status":status,"semantic_alignment_paid":false}));
    }
    progress.update(groups.len(),"posting groups built");
    progress.phase("heterogeneous-directional-coverage","axes",Some(5),0,"coverage and ambiguity");
    let mut coverage=Vec::new();
    for axis in ["literal_surface","predicate_lemma","predicate_dependency","predicate_dependency_surface","predicate_dependency_lemma"]{
        progress.update(coverage.len(),axis);
        let axis_members=|members:&Vec<Value>| members.iter().enumerate()
            .filter(|(_,m)|m["features"].as_array().is_some_and(|fs|fs.iter().any(|f|f[0]==axis)))
            .map(|(i,_)|i).collect::<BTreeSet<_>>();
        let lu=axis_members(&left);let ru=axis_members(&right);
        let lm=matched_l.remove(axis).unwrap_or_default();let rm=matched_r.remove(axis).unwrap_or_default();
        let fraction=|n:usize,d:usize,available:bool|if available&&d>0{json!(n as f64/d as f64)}else{Value::Null};
        coverage.push(json!({"axis":axis,"left_observed_members":left.len(),"right_observed_members":right.len(),
            "left_feature_members":lu.len(),"right_feature_members":ru.len(),
            "left_matched_members":lm.len(),"right_matched_members":rm.len(),
            "left_coverage":fraction(lm.len(),left.len(),left_available),
            "right_coverage":fraction(rm.len(),right.len(),left_available),
            "left_unmatched":lu.difference(&lm).collect::<Vec<_>>(),
            "right_unmatched":ru.difference(&rm).collect::<Vec<_>>(),
            "left_feature_unavailable":(0..left.len()).filter(|i|!lu.contains(i)).collect::<Vec<_>>(),
            "right_feature_unavailable":(0..right.len()).filter(|i|!ru.contains(i)).collect::<Vec<_>>(),
            "left_ambiguous":ambiguity_l.remove(axis).unwrap_or_default(),
            "right_ambiguous":ambiguity_r.remove(axis).unwrap_or_default()}));
    }
    let digest=|v:&Value| -> Result<String,IndexedObservationError>{
        Ok(format!("sha256:{:x}",Sha256::digest(serde_json::to_vec(v).map_err(|_|bad())?)))
    };
    progress.update(coverage.len(),"coverage axes complete");
    progress.phase("heterogeneous-event-coverage-and-mp","operations",None,0,"event grouping, spectral diagnostics and review samples");
    let event_coverage=event_coverage_projection(&left,&right,&groups,left_available);
    let usability_samples=event_review_samples(&left,&right,&event_coverage);
    progress.phase("heterogeneous-receipt-digest","receipts",Some(2),0,"hashing original receipt bytes");
    let left_digest=digest(receipt)?;
    progress.update(1,"left receipt hashed");
    let right_digest=digest(native)?;
    progress.update(2,"both receipts hashed");
    progress.phase("heterogeneous-result-materialization","operations",None,0,"building original inverse-bearing result");
    let output=json!({"schema":"slr.heterogeneous-predicate-overlap.v1","consumer_ref":consumer,
        "left_receipt_digest":left_digest,"right_receipt_digest":right_digest,
        "left_source":{"revision":left_rev,"sha256":left_sha,"lane_available":left_available,
            "recorded_scope":"indexed_event_candidates"},
        "right_source":{"revision":rev,"sha256":sha,"parser_run_ref":native["parser_run_ref"],"scope":native["scope"],
            "prefix_end_char":native["prefix_end_char"],"packet_sha256":native["packet_sha256"],
            "numeric_run_ref":native["numeric_run_ref"],"document_ref":native["document_ref"],
            "snapshot_ref":native["snapshot_ref"],"missing_original_tags":native["missing_original_tags"],
            "prefix_uncovered_nonwhitespace":native["prefix_uncovered_nonwhitespace"]},
        "left_members":left,"right_members":right,"feature_groups":groups,"directional_coverage":coverage,
        "right_original_factor_batches":native["original_factor_batches"],
        "right_recorded_inventory_sha256":native["recorded_inventory_sha256"],
        "right_coverage_receipt":{"original_region_count":native["original_region_count"],
            "represented_region_count":native["represented_region_count"],"unrepresented_region_refs":native["unrepresented_region_refs"],
            "full_document_parser_coverage":native["full_document_parser_coverage"],
            "complete_recorded_parser_region_batch_coverage":native["complete_recorded_parser_region_batch_coverage"],
            "coverage_residuals":native["coverage_residuals"],"missing_original_tag_count":native["missing_original_tag_count"],
            "legacy_coarse_predicate_count":native["legacy_coarse_predicate_count"],"checked_predicate_count":native["checked_predicate_count"]},
        "event_coverage":event_coverage,"usability_samples":usability_samples,
        "book_participant_entity_demands":book_participant_entity_demands(native,consumer),
        "candidate_relation_encoding":"factorised_by_feature; indices address side member arrays",
        "dependent_feature_policy":"predicate lemma plus normalized original syntactic dependency, optionally dependent surface or lemma; not semantic role alignment",
        "ambiguity_scope":"per feature group; singleton is not a unique global event correspondence",
        "same_manifestation_paid":false,"candidate_only":true,"source_independence_paid":false,
        "semantic_coverage_paid":false,"governed_identity_paid":false,"world_truth_paid":false,
        "licensed_crosswalk_count":0,"original_checker_replayed":false,"writes_database":false});
    progress.finish("complete",&format!("wiki_occurrences={} book_relation_rows={}",output["event_coverage"]["wiki_occurrence_count"],output["event_coverage"]["book_relation_count"]));
    Ok(output)
}


/// Reverse-solve one selected heterogeneous candidate through the two
/// original source charts. This consumes the existing feature index and
/// exact indexed/native coordinate meet, not another similarity engine.
/// A common feature is a retrieval witness only. The selected pair cannot
/// create a SourceQueryLicence, semantic alignment or source independence.
pub fn select_heterogeneous_native_pair(receipt:&serde_json::Value,
    article_transport:&serde_json::Value, other_transport:&serde_json::Value,
    other_predicates:&serde_json::Value,consumer:&str,
    indexed_member:&str,other_relation:&str)->Result<serde_json::Value,IndexedObservationError>{
    use serde_json::{json,Value};
    use sha2::{Digest,Sha256};
    let bad=||IndexedObservationError::InvalidReceipt;
    if indexed_member.trim().is_empty()||other_relation.trim().is_empty(){return Err(bad());}
    let overlap=inspect_heterogeneous_predicate_overlap(receipt,other_predicates,consumer)?;
    let article=inspect_indexed_native_predicate_meet(receipt,article_transport,consumer)?;
    if article_transport["source_coordinate_meet"]["native_source_family"]!="wiki"{
        return Err(bad());
    }
    let meet=&other_transport["source_coordinate_meet"];
    if other_transport["schema"]!="slr.predicate-role-transport.v1"
        ||other_transport["semantic_coverage_paid"]!=false||other_transport["world_truth_paid"]!=false
        ||meet["schema"]!="slr.article-numeric-coordinate-meet.v1"
        ||meet["source_revision_ref"]!=overlap["right_source"]["revision"]
        ||meet["source_content_digest_ref"]!=format!("sha256:{}",overlap["right_source"]["sha256"].as_str().ok_or_else(bad)?)
        ||meet["common_current_authority_snapshot"]!=false
        ||["packet_sha256","numeric_run_ref","snapshot_ref"].iter().any(|k|
            !other_predicates[*k].as_str().is_some_and(|s|!s.is_empty()))
        ||meet["numeric_original"]["packet_sha256"]!=other_predicates["packet_sha256"]
        ||meet["numeric_original"]["numeric_run_ref"]!=other_predicates["numeric_run_ref"]
        ||meet["numeric_original"]["snapshot_ref"]!=other_predicates["snapshot_ref"]
        ||overlap["left_source"]["sha256"]==overlap["right_source"]["sha256"]{
        return Err(bad());
    }
    let members=|key:&str,id:&str|->Result<(usize,Value),IndexedObservationError>{
        let mut matches=overlap[key].as_array().ok_or_else(bad)?.iter().enumerate()
            .filter(|(_,m)|m["member_ref"]==id);
        let (i,m)=matches.next().ok_or_else(bad)?;
        if matches.next().is_some(){return Err(bad());}
        Ok((i,m.clone()))
    };
    let (li,left)=members("left_members",indexed_member)?;
    let (ri,right)=members("right_members",other_relation)?;
    // A pair may share several feature groups, but one group does not
    // choose a globally unique match. Preserve both posting-list degrees.
    let contains=|g:&Value,key:&str,i:usize|g[key].as_array().is_some_and(|a|
        a.iter().any(|n|n.as_u64()==Some(i as u64)));
    let shared:Vec<_>=overlap["feature_groups"].as_array().ok_or_else(bad)?.iter()
        .filter(|g|contains(g,"left_members",li)&&contains(g,"right_members",ri))
        .map(|g|json!({"axis":g["axis"],"value":g["value"],
            "left_posting_count":g["left_members"].as_array().map(Vec::len),
            "right_posting_count":g["right_members"].as_array().map(Vec::len),
            "status":g["status"],"semantic_alignment_paid":false})).collect();
    let mut left_inverse=Vec::new();
    for row in article["coordinates"].as_array().ok_or_else(bad)?{
        let indexed=row["indexed"].as_array().ok_or_else(bad)?;
        if !indexed.iter().any(|m|m["request_ref"]==indexed_member){continue;}
        for n in row["native"].as_array().ok_or_else(bad)?{
            if n["kind"]=="checked_predicate"{
                left_inverse.push(json!({"coordinate_status":row["status"],
                    "indexed_count":indexed.len(),"native_count":row["native"].as_array().ok_or_else(bad)?.len(),
                    "batch_ref":n["original"]["batch_ref"],
                    "predicate_candidate_ref":n["original"]["checked_observation"]["predicate_candidate_ref"],
                    "observation":n["original"]["checked_observation"],"original_transport":n["original"]}));
            }
        }
    }
    let mut right_inverse=Vec::new();
    for row in other_transport["checked_predicates"].as_array().ok_or_else(bad)?{
        for alt in row["numeric_alternatives"].as_array().ok_or_else(bad)?{
            if alt["numeric_relation"]["relation_ref"]!=other_relation{continue;}
            // Both readbacks must refer to the identical original relation
            // and role inverse, not merely a matching label or numeric ID.
            if alt["numeric_relation"]["original_relation"]!=right["original"]["original_relation"]
                ||alt["numeric_relation"]["role_inverse"]!=right["original"]["role_inverse"]{return Err(bad());}
            right_inverse.push(json!({"batch_ref":row["batch_ref"],
                "predicate_candidate_ref":row["checked_observation"]["predicate_candidate_ref"],
                "observation":row["checked_observation"],"original_transport":row,
                "selected_numeric_alternative":alt}));
        }
    }
    let mut holds=Vec::new();
    if shared.is_empty(){holds.push("no_shared_retrieval_feature");}
    if left_inverse.len()!=1||left_inverse[0]["coordinate_status"]!="unique_coordinate_match"
        ||left_inverse[0]["indexed_count"]!=1||left_inverse[0]["native_count"]!=1{
        holds.push("article_checked_predicate_inverse_not_unique");
    }
    if right_inverse.len()!=1{holds.push("other_checked_predicate_inverse_not_unique");}
    let exact_coords=|rows:&[Value]|rows.iter().all(|r|
        ["batch_ref","predicate_candidate_ref"].iter().all(|k|r[*k].as_str().is_some_and(|s|!s.is_empty())));
    if !exact_coords(&left_inverse)||!exact_coords(&right_inverse){return Err(bad());}
    let ready=holds.is_empty();
    let digest=format!("sha256:{:x}",Sha256::digest(serde_json::to_vec(&(
        &overlap["left_receipt_digest"],&overlap["right_receipt_digest"],consumer,indexed_member,other_relation,
        &left_inverse,&right_inverse,&shared)).map_err(|_|bad())?));
    Ok(json!({"schema":"slr.heterogeneous-native-selection.v1","consumer_ref":consumer,
        "selection_ref":format!("selection:{digest}"),"left_receipt_digest":overlap["left_receipt_digest"],
        "right_receipt_digest":overlap["right_receipt_digest"],"left_source":overlap["left_source"],
        "right_source":overlap["right_source"],"left_member":left,"right_member":right,
        "shared_features":shared,"left_inverse":left_inverse,"right_inverse":right_inverse,
        "holds":holds,"candidate_selector_ready":ready,"candidate_only":true,
        "semantic_alignment_paid":false,"source_independence_paid":false,
        "formal_consumer_equivalence_paid":false,"world_truth_paid":false,
        "original_checker_replayed":false,"writes_database":false}))
}


/** Cohort inspection of independent, revision-pinned prose editions.
    All recorded members retain their source inverse. Same QID is navigation,
    not translation equivalence. A structural role overlap is only retrieval
    pressure; unavailable lanes are not empty or denied propositions. */
pub fn inspect_indexed_view_cohort(receipts:&[serde_json::Value],consumer:&str)
    ->Result<serde_json::Value,IndexedObservationError>{
    use serde_json::{json,Value};
    use sha2::{Digest,Sha256};
    use std::collections::{BTreeMap,BTreeSet};
    let bad=||IndexedObservationError::InvalidReceipt;
    if consumer.trim().is_empty()||receipts.len()<2||receipts.len()>8{return Err(bad());}
    let qid=receipts[0]["qid"].as_str().ok_or_else(bad)?;
    let mut identities=BTreeSet::new();
    let mut views=Vec::new();
    let mut signatures=Vec::new();
    for receipt in receipts{
        if receipt["qid"]!=qid{return Err(bad());}
        let inv=indexed_inventory_observations(receipt)?;
        let edition=indexed_receipt_edition(receipt)?;
        let rev=receipt["inventory"]["article_revision"].as_str().ok_or_else(bad)?;
        let sha=receipt["source_sha256"].as_str().ok_or_else(bad)?;
        // A repeated edition/revision is not another independent view,
        // even if a caller supplies conflicting bytes or projection digests.
        if edition=="en"&&receipt["schema"]=="slr.jmd-indexed-world-fibre-receipt.v1"
            &&rev.strip_prefix("enwiki-revid:").and_then(|s|s.parse::<u64>().ok())
                .filter(|n|*n>0).is_none(){return Err(bad());}
        let external_identity=if receipt["schema"]=="slr.jmd-indexed-world-fibre-receipt.v3" {
            receipt["external_revision"].as_u64().ok_or_else(bad)?.to_string()
        } else {rev.rsplit(':').next().ok_or_else(bad)?.to_owned()};
        if !identities.insert((edition,external_identity)){return Err(bad());}
        let receipt_digest=format!("sha256:{:x}",Sha256::digest(serde_json::to_vec(receipt).map_err(|_|bad())?));
        let lane="article_lanes:event_candidates";
        let available=receipt["inventory"]["article_lanes"].get("event_candidates").is_some()
            && !inv.unavailable_lanes.iter().any(|l|l==lane);
        let mut index=BTreeMap::<String,Vec<String>>::new();
        let mut event_count=0usize;
        let mut feature_count=0usize;
        let mut unfeatured=Vec::new();
        for m in inv.members.iter().filter(|m|m.lane==lane){
            event_count+=1;
            let mut roles=BTreeMap::<&str,usize>::new();
            for lane in ["actors","patients"]{
                if let Some(atoms)=m.original[lane].as_array(){
                    for atom in atoms{
                        if let Some(role)=atom["dep"].as_str().and_then(overlap_dependency_class){
                            *roles.entry(role).or_default()+=1;
                        }
                    }
                }
            }
            if !roles.is_empty(){
                feature_count+=1;
                let key=serde_json::to_string(&roles).map_err(|_|bad())?;
                index.entry(key).or_default().push(m.observation.request_ref.clone());
            }else{unfeatured.push(m.observation.request_ref.clone());}
        }
        signatures.push(index);
        let members:Vec<_>=inv.members.iter().map(|m|json!({"member_ref":m.observation.request_ref,
            "source_ref":m.observation.source_ref,"revision_ref":m.observation.source_revision_ref,
            "source_digest_ref":m.observation.content_digest_ref,"lane":m.lane,
            "ordinal":m.ordinal,"original":m.original})).collect();
        views.push(json!({"edition":edition,"title":receipt["title"],"revision":rev,"source_sha256":sha,
            "receipt_digest":receipt_digest,"entity_revision":receipt["entity_revision"],
            "entity_sha256":receipt["entity_sha256"],"event_lane_available":available,
            "event_count":if available{json!(event_count)}else{Value::Null},
            "role_feature_count":if available{json!(feature_count)}else{Value::Null},
            "unfeatured_event_members":unfeatured,
            "unavailable_lanes":inv.unavailable_lanes,"empty_lanes":inv.empty_lanes,"members":members}));
    }
    let mut pairs=Vec::new();
    for i in 0..views.len(){
        for j in 0..views.len(){
            if i==j{continue;}
            let l=&signatures[i];let r=&signatures[j];
            let available=views[i]["event_lane_available"]==true&&views[j]["event_lane_available"]==true;
            let mut groups=Vec::new();let mut matched_l=0usize;let mut matched_r=0usize;
            let keys:BTreeSet<_>=l.keys().chain(r.keys()).collect();
            for key in keys{
                let a=l.get(key).map(Vec::as_slice).unwrap_or(&[]);
                let b=r.get(key).map(Vec::as_slice).unwrap_or(&[]);
                if !a.is_empty()&&!b.is_empty(){matched_l+=a.len();matched_r+=b.len();}
                groups.push(json!({"role_signature":key,"left_members":a,"right_members":b,
                    "status":if !available{"unavailable"}else if a.is_empty(){"right_only"}
                        else if b.is_empty(){"left_only"}else{"shared_role_shape"},
                    "semantic_alignment_paid":false}));
            }
            let coverage=|count:usize,v:&Value|match v["event_count"].as_u64(){
                Some(n) if available&&n>0=>json!(count as f64/n as f64),_=>Value::Null};
            pairs.push(json!({"left_view":i,"right_view":j,"role_groups":groups,
                "left_coverage":coverage(matched_l,&views[i]),"right_coverage":coverage(matched_r,&views[j]),
                "same_entity_snapshot":views[i]["entity_revision"]==views[j]["entity_revision"]
                    &&views[i]["entity_sha256"]==views[j]["entity_sha256"],
                "shared_snapshot_is_not_independent_corroboration":true,
                "translation_equivalence_paid":false,"consumer_proof_equivalence_paid":false}));
        }
    }
    Ok(json!({"schema":"slr.indexed-view-cohort.v1","consumer_ref":consumer,"qid":qid,
        "views":views,"directed_pairs":pairs,"candidate_only":true,"original_checker_replayed":false,
        "abstract_constructor_view_supported":false,"semantic_coverage_paid":false,
        "world_truth_paid":false,"writes_database":false}))
}

#[cfg(test)]
mod indexed_inventory_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn preserves_duplicate_occurrences_and_unavailable_vs_empty_lanes(){
        let h="a".repeat(64);
        let mut r=json!({"schema":"slr.jmd-indexed-world-fibre-receipt.v1","qid":"Q9","title":"Example",
            "source_observation_checked":true,"cross_source_alignment_paid":false,"world_truth_paid":false,
            "source_sha256":h,"original_slr_sha256":h,"projection_sha256":h,"entity_sha256":h,"entity_revision":42,
            "inventory":{"schema":"slr.jmd-indexed-world-fibre.v1","qid":"Q9","title":"Example","article_revision":"enwiki-revid:23",
            "article_lanes":{"event_candidates":[{"x":1},{"x":1}],"named_entities":null,"time_mentions":[]},
            "wikidata_lanes":{"P31":[{"id":"Q9$example"}]},"semantic_coverage_paid":false,
            "cross_source_alignment_paid":false,"world_truth_paid":false}});
        let out=indexed_inventory_observations(&r).unwrap();
        assert_eq!(out.members.len(),3);
        assert_eq!(out.members[0].observation.value_ref,out.members[1].observation.value_ref);
        assert_ne!(out.members[0].observation.request_ref,out.members[1].observation.request_ref);
        assert_eq!(out.unavailable_lanes,vec!["article_lanes:named_entities"]);
        assert_eq!(out.empty_lanes,vec!["article_lanes:time_mentions"]);
        assert_eq!(out.members[2].observation.source_revision_ref,"wikidata:Q9:oldid:42");
        let required=vec!["article_lanes:named_entities".into(),"article_lanes:time_mentions".into(),
            "article_lanes:missing".into()];
        let inspected=inspect_indexed_inventory(&r,"consumer:test",&required).unwrap();
        assert_eq!(inspected["residuals"].as_array().unwrap().len(),2);
        assert_eq!(inspected["members"].as_array().unwrap().len(),3);
        assert_eq!(inspected["original_checker_replayed"],false);
        r["world_truth_paid"]=json!(true);
        assert!(indexed_inventory_observations(&r).is_err());
    }
}

#[cfg(test)]
mod heterogeneous_overlap_tests {
    use super::*;
    use serde_json::{json,Value};

    fn fixture() -> (Value,Value) {
        let a="a".repeat(64);
        let b="b".repeat(64);
        let event=|surface:&str,dep:&str,person:&str|json!({
            "predicate":{"surface":surface,"lemma":"appoint"},
            "actors":[{"surface":person,"lemma":person,"dep":dep}],"patients":[]
        });
        let relation=|id:&str,dep:&str,person:&str|json!({
            "relation_ref":id,"original_relation":{"type":"predicate"},
            "role_inverse":[
                {"original_role":{"role":"head"},"original_atom":{"text":"appointed","lemma":"appoint"}},
                {"original_role":{"role":"subject"},"original_atom":{"text":person,"lemma":person,"dependency":dep}}
            ]
        });
        let indexed=json!({"schema":"slr.jmd-indexed-world-fibre-receipt.v1","qid":"Q9","title":"Example",
            "source_observation_checked":true,"cross_source_alignment_paid":false,"world_truth_paid":false,
            "source_sha256":a,"original_slr_sha256":a,"projection_sha256":a,"entity_sha256":a,"entity_revision":42,
            "inventory":{"schema":"slr.jmd-indexed-world-fibre.v1","qid":"Q9","title":"Example","article_revision":"enwiki-revid:23",
                "article_lanes":{"event_candidates":[event("appointed","nsubj","Alice"),
                    event("appoints","nsubjpass","Alice"),event("appointed","nsubj","Alice"),
                    {"predicate":{"surface":"left","lemma":"leave"},"actors":[],"patients":[]}]},
                "wikidata_lanes":{},"semantic_coverage_paid":false,"cross_source_alignment_paid":false,"world_truth_paid":false}});
        let native=json!({"schema":"slr.original-relation-query.v1","query_relation_type":"predicate",
            "exact_persisted_packet_readback":true,"complete_recorded_query":true,
            "all_live_semantic_readings_covered":false,"governed_identity_paid":false,"world_truth_paid":false,
            "source_revision_ref":"book:rev:1","source_sha256":b,"document_ref":format!("document:sha256:{b}"),
            "answer_count":2,"relation_type_inventory":{"predicate":2},
            "answers":[relation("r1","nsubj","Alice"),relation("r2","nsubj","Bob")]});
        (indexed,native)
    }

    #[test]
    fn dependent_partner_union_is_not_overridden_by_generic_ambiguity(){
        let (indexed,native)=fixture();
        let out=inspect_heterogeneous_predicate_overlap(&indexed,&native,"consumer:test").unwrap();
        let e=&out["event_coverage"];
        assert_eq!(e["book_head_occurrences"][0]["dependent_feature_status"],"multiple_dependent_candidates");
        // Different broad posting list sizes do not establish or refute
        // a directional unique dependent partner.
        assert_eq!(e["book_head_occurrences"][1]["dependent_feature_status"],"no_dependent_feature_candidate");
        assert_eq!(e["book_head_occurrences"][1]["status"],"ambiguous_candidate");
    }

    #[test]
    fn source_name_incidence_preserves_full_name_and_component_and_refuses_foreign_literal(){
        let (indexed,mut native)=fixture();
        native["parser_run_ref"]=json!("parser:book");
        native["answers"][0]["role_inverse"][1]["original_atom"]["pos"]=json!("PROPN");
        native["answers"][0]["role_inverse"][1]["original_atom"]["span"]=json!([20,25]);
        let out=inspect_heterogeneous_predicate_overlap(&indexed,&native,"consumer:test").unwrap();
        let name=|id:&str,a:u64,b:u64,literal:&str|json!({
            "demand_ref":id,"candidate_search_literal":literal,"candidate_only":true,"identity_paid":false,
            "original_coordinate":{"source_revision_ref":"book:rev:1","source_sha256":native["source_sha256"],
                "parser_run_ref":"parser:book","span":[a,b],"literal":literal}});
        let mut names=json!({"schema":"slr.original-source-name-demands.v1","consumer_ref":"consumer:test",
            "source_revision_ref":"book:rev:1","source_sha256":native["source_sha256"],
            "parser_run_ref":"parser:book","candidate_only":true,"identity_paid":false,"writes_database":false,
            "demands":[name("full",20,31,"Alice Smith"),name("component",20,25,"Alice"),name("other",40,43,"Bob")]});
        let joined=attach_source_name_event_incidence(&out,&names).unwrap();
        assert_eq!(joined["participant_atom_inverse"][0]["containing_name_indices"],json!([0,1]));
        assert_eq!(joined["names"][2]["event_incidence_available"],false);
        // Native full-source breadth does not disappear just because Bob has
        // no participant/event incidence. The two containing name alternatives
        // both remain bound to the original source event, without guessing QIDs.
        use crate::gap_world_routes::{native_name_event_inventory,GapWorldGraph,NodeKind};
        let inventory=native_name_event_inventory(&out,&names).unwrap();
        assert_eq!(inventory.breadth_roots.len(),3);
        assert_eq!(inventory.original_names,names["demands"].as_array().unwrap().clone());
        assert_eq!(inventory.associations.len(),2);
        let event=inventory.associations[0].left.clone();
        let graph=GapWorldGraph::from_associations(inventory.associations).unwrap();
        let residual=ProofResidual{residual_ref:"gap:native".into(),proposition_ref:"prop:native".into(),
            producer_class_ref:"producer:wikimedia".into(),jurisdiction_ref:None,authority_requirement_ref:None,
            salience:1,dependency_refs:vec![event.coordinate()],status:ResidualStatus::Open};
        let plan=graph.plan(&inventory.breadth_roots,&[residual.clone()],&std::collections::BTreeSet::new(),1).unwrap();
        assert_eq!(plan.targets.len(),3);
        assert_eq!(plan.targets.iter().filter(|t|t.distinct_gap_count()==1).count(),2);
        let bob=plan.targets.iter().find(|t|t.target.kind==NodeKind::Mention&&t.target.reference=="other").unwrap();
        assert!(bob.breadth.is_some()&&bob.gaps.is_empty());
        for t in &plan.targets {
            for gap in &t.gaps { assert!(graph.verify_gap_route(gap,&residual,&t.target,1)); }
        }
        names["demands"][0]["candidate_search_literal"]=json!("Wrong Smith");
        names["demands"][0]["original_coordinate"]["literal"]=json!("Wrong Smith");
        assert!(attach_source_name_event_incidence(&out,&names).is_err());
    }

    #[test]
    fn reading_view_preserves_exact_unicode_gaps_and_duplicate_occurrences(){
        use sha2::{Digest,Sha256};
        let sha=format!("{:x}",Sha256::digest("é é".as_bytes()));
        let row=|i:usize,a:usize,b:usize,literal:&str,region:Value|json!({
            "row_index":i,"coordinate":{"span":[a,b],"literal_sha256":format!("{:x}",Sha256::digest(literal.as_bytes())),
                "source_revision_ref":"rev","source_sha256":sha,"parser_run_ref":"parser","original_region_ref":region},
            "literal":literal,"features":["noun"],"retained":true,
            "reviewed_omission_paid":false,"protection_candidate_reasons":[]});
        let mut panel=json!({"schema":"slr.original-source-region-panel.v1","source_revision_ref":"rev",
            "source_sha256":sha,"parser_run_ref":"parser","source_codepoints":3,
            "exact_ordered_source_expansion":true,"candidate_only":true,"writes_database":false,"world_truth_paid":false,
            "rows":[row(0,0,1,"é",json!("r1")),row(1,1,2," ",Value::Null),row(2,2,3,"é",json!("r2"))]});
        let view=inspect_source_region_reading_view(&panel).unwrap();
        let cap=compact_source_region_reading_view(&view).unwrap();
        let expected=cap["original_view_sha256"].as_str().unwrap();
        assert_eq!(expand_source_region_reading_capsule(&cap,expected).unwrap(),view);
        let mut corrupt=cap.clone();
        corrupt["occurrences"][0]["literal_index"]=json!(999999);
        assert!(expand_source_region_reading_capsule(&corrupt,expected).is_err());
        assert!(expand_source_region_reading_capsule(&cap,"wrong").is_err());
        assert_eq!(cap["semantic_omission_count"],0);
        assert_eq!(view["omitted_row_count"],0);
        assert_eq!(view["spectral_row_to_original_row"],json!([0,2]));
        assert_eq!(view["exact_duplicate_display_groups"][0]["occurrence_indices"],json!([0,2]));
        panel["rows"][1]["literal"]=json!("x");
        assert!(inspect_source_region_reading_view(&panel).is_err());
    }

    #[test]
    fn proper_name_demands_bind_exact_occurrence_and_never_guess_identity(){
        let (indexed,mut native)=fixture();
        native["answers"][0]["role_inverse"][1]["original_atom"]["pos"]=json!("PROPN");
        native["answers"][0]["role_inverse"][1]["original_atom"]["span"]=json!([20,25]);
        native["answers"][1]["role_inverse"][1]["original_atom"]["pos"]=json!("PRON");
        native["answers"][1]["role_inverse"][1]["original_atom"]["span"]=json!([30,33]);
        let out=inspect_heterogeneous_predicate_overlap(&indexed,&native,"consumer:test").unwrap();
        let demands=out["book_participant_entity_demands"].as_array().unwrap();
        assert_eq!(demands.len(),1);
        assert_eq!(demands[0]["candidate_search_literal"],"Alice");
        assert_eq!(demands[0]["original_coordinate"]["span"],json!([20,25]));
        assert_eq!(demands[0]["resolved_qid"],Value::Null);
        assert_eq!(demands[0]["full_mention_span_paid"],false);
        assert_eq!(demands[0]["incident_relations"][0]["relation_ref"],"r1");
        assert_eq!(demands[0]["creates_acquisition_authority"],false);
    }

    #[test]
    fn event_projection_preserves_both_directions_and_head_multiplicity(){
        let (indexed,mut native)=fixture();
        native["answers"][0]["role_inverse"][0]["original_atom"]["span"]=json!([10,19]);
        native["answers"][1]["role_inverse"][0]["original_atom"]["span"]=json!([10,19]);
        let out=inspect_heterogeneous_predicate_overlap(&indexed,&native,"consumer:test").unwrap();
        let e=&out["event_coverage"];
        assert_eq!(e["book_head_count"],1);
        assert_eq!(e["book_head_occurrences"][0]["relation_member_indices"],json!([0,1]));
        assert_eq!(e["wiki_no_candidate_indices"],json!([3]));
        assert_eq!(e["all_original_members_retained"],true);
        assert_eq!(e["whole_source_absence_paid"],false);
    }

    #[test]
    fn mp_diagnostic_retains_singletons_and_handles_degenerate_panel(){
        use std::collections::BTreeSet;
        let rows:Vec<BTreeSet<String>>=vec![
            ["a".to_owned()].into_iter().collect(),
            ["b".to_owned()].into_iter().collect(),
            ["a".to_owned()].into_iter().collect(),
            ["rare".to_owned()].into_iter().collect()];
        let result=source_mp_candidate_diagnostic(&rows);
        assert_eq!(result["scores"].as_array().unwrap().len(),4);
        assert_eq!(result["rows_hidden"],0);
        assert_eq!(result["source_specific_null_paid"],false);
        assert_eq!(source_mp_candidate_diagnostic(&rows[..1])["status"],"held_degenerate_panel");
    }

    #[test]
    fn dependent_overlap_retains_passive_and_missing_residuals() {
        let (indexed,native)=fixture();
        let out=inspect_heterogeneous_predicate_overlap(&indexed,&native,"consumer:test").unwrap();
        let coverage=out["directional_coverage"].as_array().unwrap().iter()
            .find(|x|x["axis"]=="predicate_dependency_surface").unwrap();
        assert_eq!(coverage["left_observed_members"],4);
        assert_eq!(coverage["left_matched_members"],2);
        assert_eq!(coverage["right_matched_members"],1);
        assert_eq!(coverage["left_unmatched"],json!([1]));
        assert_eq!(coverage["left_feature_unavailable"],json!([3]));
        assert_eq!(coverage["right_unmatched"],json!([1]));
        assert_eq!(coverage["left_ambiguous"],json!([0,2]));
        assert_eq!(out["licensed_crosswalk_count"],0);
        assert_eq!(out["world_truth_paid"],false);
        assert_eq!(out["right_members"][0]["original"],native["answers"][0]);
    }


    #[test]
    fn selected_heterogeneous_pair_retains_both_inverses_and_holds_ambiguity(){
        let (mut indexed,mut native)=fixture();
        let events=indexed["inventory"]["article_lanes"]["event_candidates"].as_array_mut().unwrap();
        for (i,e) in events.iter_mut().enumerate(){
            let n=e["predicate"]["surface"].as_str().unwrap().chars().count();
            e["predicate"]["start_char"]=json!(i*20);
            e["predicate"]["end_char"]=json!(i*20+n);
        }
        native["packet_sha256"]=json!("packet");
        native["numeric_run_ref"]=json!("book-run");
        native["snapshot_ref"]=json!("snapshot");
        let inv=indexed_inventory_observations(&indexed).unwrap();
        let member=inv.members.iter().find(|m|m.lane=="article_lanes:event_candidates"&&m.ordinal==0)
            .unwrap().observation.request_ref.clone();
        let article=json!({"schema":"slr.predicate-role-transport.v1","semantic_coverage_paid":false,
            "world_truth_paid":false,"source_coordinate_meet":{"schema":"slr.article-numeric-coordinate-meet.v1",
                "source_revision_ref":"enwiki-revid:23","source_content_digest_ref":format!("sha256:{}","a".repeat(64)),
                "native_source_family":"wiki","common_current_authority_snapshot":false,
                "coordinates":[{"span":[0,9],"literal":"appointed","checked":[{"batch_ref":"a-batch","factor_ref":"a-pred"}],"numeric":[]}]},
            "checked_predicates":[{"batch_ref":"a-batch","checked_observation":{"predicate_candidate_ref":"a-pred"}}],
            "numeric_only_predicates":[]});
        let book_row=json!({"batch_ref":"b-batch","checked_observation":{"predicate_candidate_ref":"b-pred"},
            "numeric_alternatives":[{"numeric_relation":native["answers"][0]}]});
        let mut book=json!({"schema":"slr.predicate-role-transport.v1","semantic_coverage_paid":false,"world_truth_paid":false,
            "source_coordinate_meet":{"schema":"slr.article-numeric-coordinate-meet.v1",
                "source_revision_ref":"book:rev:1","source_content_digest_ref":format!("sha256:{}","b".repeat(64)),
                "common_current_authority_snapshot":false,"numeric_original":{"packet_sha256":"packet",
                    "numeric_run_ref":"book-run","snapshot_ref":"snapshot"}},
            "checked_predicates":[book_row]});
        let out=select_heterogeneous_native_pair(&indexed,&article,&book,&native,"consumer:test",&member,"r1").unwrap();
        assert_eq!(out["candidate_selector_ready"],true);
        assert_eq!(out["left_inverse"][0]["predicate_candidate_ref"],"a-pred");
        assert_eq!(out["right_inverse"][0]["predicate_candidate_ref"],"b-pred");
        assert_eq!(out["semantic_alignment_paid"],false);
        let dup=book["checked_predicates"][0].clone();
        book["checked_predicates"].as_array_mut().unwrap().push(dup);
        let held=select_heterogeneous_native_pair(&indexed,&article,&book,&native,"consumer:test",&member,"r1").unwrap();
        assert_eq!(held["candidate_selector_ready"],false);
        assert_eq!(held["right_inverse"].as_array().unwrap().len(),2);
        book["source_coordinate_meet"]["numeric_original"]["packet_sha256"]=json!("foreign");
        assert!(select_heterogeneous_native_pair(&indexed,&article,&book,&native,"consumer:test",&member,"r1").is_err());
    }

    #[test]
    fn edition_cohort_preserves_inverse_multiplicity_missing_and_foreign_site(){
        let (en,_)=fixture();
        let mut fi=en.clone();
        fi["schema"]=json!("slr.jmd-indexed-world-fibre-receipt.v2");
        fi["edition"]=json!("fi"); fi["site"]=json!("fiwiki");
        fi["title"]=json!("Esimerkki");fi["inventory"]["title"]=json!("Esimerkki");
        fi["inventory"]["article_revision"]=json!("fiwiki-revid:25");
        fi["source_unit_ref"]=json!("wikipedia:fi:Esimerkki:25");
        fi["source_sha256"]=json!("b".repeat(64));
        fi["projection_sha256"]=json!("c".repeat(64));
        let out=inspect_indexed_view_cohort(&[en.clone(),fi.clone()],"consumer:cohort").unwrap();
        assert_eq!(out["directed_pairs"].as_array().unwrap().len(),2);
        assert_eq!(out["views"][1]["members"][0]["source_ref"],"wikipedia:fi:Q9");
        assert_eq!(out["views"][0]["unfeatured_event_members"].as_array().unwrap().len(),1);
        assert_eq!(out["directed_pairs"][0]["left_coverage"],json!(0.75));
        assert_eq!(out["directed_pairs"][0]["same_entity_snapshot"],true);
        assert_eq!(out["directed_pairs"][0]["consumer_proof_equivalence_paid"],false);
        fi["inventory"]["article_lanes"]["event_candidates"]=Value::Null;
        let held=inspect_indexed_view_cohort(&[en.clone(),fi.clone()],"consumer:cohort").unwrap();
        assert!(held["directed_pairs"][0]["left_coverage"].is_null());
        assert!(held["views"][1]["event_count"].is_null());
        fi["site"]=json!("enwiki");
        assert!(inspect_indexed_view_cohort(&[en.clone(),fi],"consumer:cohort").is_err());
        let mut conflicting=en.clone();
        conflicting["source_sha256"]=json!("d".repeat(64));
        assert!(inspect_indexed_view_cohort(&[en.clone(),conflicting],"consumer:cohort").is_err());
        assert!(inspect_indexed_view_cohort(&[en.clone(),en],"consumer:cohort").is_err());
    }
    #[test]
    fn native_edition_binding_rejects_unbound_and_duplicate_external_revision() {
        let (en,_)=fixture();
        let mut es=en.clone();
        let revision=format!("source-revision:sha256:{}","a".repeat(64));
        es["inventory"]["article_revision"]=json!(revision);
        assert!(indexed_inventory_observations(&es).is_err());
        es["schema"]=json!("slr.jmd-indexed-world-fibre-receipt.v3");
        es["edition"]=json!("es");
        es["site"]=json!("eswiki");
        es["external_revision"]=json!(25);
        es["native_revision"]=json!(revision);
        es["source_unit_ref"]=json!("source:wikipedia:es:Example:revid:25");
        es["document_ref"]=json!(format!("document:sha256:{}",es["source_sha256"].as_str().unwrap()));
        es["original_receipt_sha256"]=json!("c".repeat(64));
        es["binding_creates_semantic_authority"]=json!(false);
        let out=inspect_indexed_view_cohort(&[en,es.clone()],"consumer:cohort").unwrap();
        assert_eq!(out["views"][1]["members"][0]["source_ref"],"wikipedia:es:Q9");
        let mut duplicate=es.clone();
        duplicate["inventory"]["article_revision"]=json!(format!("source-revision:sha256:{}","d".repeat(64)));
        duplicate["native_revision"]=duplicate["inventory"]["article_revision"].clone();
        assert!(inspect_indexed_view_cohort(&[es.clone(),duplicate],"consumer:cohort").is_err());
        es["site"]=json!("enwiki");
        assert!(indexed_inventory_observations(&es).is_err());
    }
    #[test]
    fn rejects_same_manifestation_and_promotion_and_marks_unavailable() {
        let (mut indexed,mut native)=fixture();
        indexed["inventory"]["article_lanes"]["event_candidates"]=Value::Null;
        let out=inspect_heterogeneous_predicate_overlap(&indexed,&native,"consumer:test").unwrap();
        assert!(out["directional_coverage"].as_array().unwrap().iter().all(|r|r["right_coverage"].is_null()));
        native["world_truth_paid"]=json!(true);
        assert!(inspect_heterogeneous_predicate_overlap(&indexed,&native,"consumer:test").is_err());
        native["world_truth_paid"]=json!(false);
        native["source_revision_ref"]=indexed["inventory"]["article_revision"].clone();
        native["source_sha256"]=indexed["source_sha256"].clone();
        native["document_ref"]=json!(format!("document:sha256:{}",indexed["source_sha256"].as_str().unwrap()));
        assert!(inspect_heterogeneous_predicate_overlap(&indexed,&native,"consumer:test").is_err());
    }
}


#[cfg(test)]
fn pre_index_report_oracle(input:&serde_json::Value,kind:&str,needle:&str,offset:usize,limit:usize,
    verified_original_digest:Option<&str>)->Result<serde_json::Value,IndexedObservationError>{
    use serde_json::{json,Value};
    use std::collections::{BTreeMap,BTreeSet};
    use sha2::{Digest,Sha256};
    let bad=||IndexedObservationError::InvalidReceipt;
    if input["schema"]!="slr.native-source-report-inputs.v1"||input["shared_transaction_snapshot"]!=true||
        input["candidate_only"]!=true||input["world_truth_paid"]!=false||
        !matches!(kind,"overview"|"name"|"pair"|"predicate"|"region")||!(1..=100).contains(&limit)||
        (kind=="overview"&&!needle.is_empty())||(kind!="overview"&&needle.trim().is_empty()){
        return Err(bad());
    }
    let rel=&input["relations"];let names=&input["names"];
    if rel["schema"]!="slr.original-relation-query.v1"||rel["scope"]!="complete_recorded_checked_pnf_batches"||
        rel["complete_recorded_query"]!=true||rel["world_truth_paid"]!=false||
        names["schema"]!="slr.original-source-name-demands.v1"||names["identity_paid"]!=false||
        names["candidate_only"]!=true{return Err(bad());}
    for key in ["source_revision_ref","source_sha256","parser_run_ref"]{
        if rel[key]!=names[key]||rel[key].as_str().is_none(){return Err(bad());}
    }
    let batches=rel["original_factor_batches"].as_array().ok_or_else(bad)?;
    let rows=rel["answers"].as_array().ok_or_else(bad)?;
    let ds=names["demands"].as_array().ok_or_else(bad)?;
    if rel["answer_count"].as_u64()!=Some(rows.len() as u64){return Err(bad());}
    let span=|v:&Value|->Result<(u64,u64),IndexedObservationError>{
        let a=v["span"][0].as_u64().ok_or_else(bad)?;
        let b=v["span"][1].as_u64().ok_or_else(bad)?;
        if a>=b{return Err(bad());}Ok((a,b))
    };
    let mut by_region=BTreeMap::<&str,Vec<usize>>::new();
    let mut name_counts=BTreeMap::<&str,usize>::new();
    let mut ids=BTreeSet::new();
    for (i,d) in ds.iter().enumerate(){
        let c=&d["original_coordinate"];
        let (a,b)=span(c)?;
        let literal=c["literal"].as_str().ok_or_else(bad)?;
        let id=d["demand_ref"].as_str().ok_or_else(bad)?;
        let region=c["original_region_ref"].as_str().ok_or_else(bad)?;
        if !ids.insert(id)||literal.chars().count() as u64!=b-a||d["candidate_search_literal"]!=literal||
            d["candidate_only"]!=true||d["identity_paid"]!=false||
            c["source_revision_ref"]!=names["source_revision_ref"]||c["source_sha256"]!=names["source_sha256"]||
            c["parser_run_ref"]!=names["parser_run_ref"]||c["consumer_ref"]!=names["consumer_ref"]{return Err(bad());}
        by_region.entry(region).or_default().push(i);
        if d["page_search_candidate"]==true{*name_counts.entry(literal).or_default()+=1;}
    }
    let query=needle.to_lowercase();
    let pair:Option<[String;2]>=if kind=="pair"{
        let p:[String;2]=serde_json::from_str(needle).map_err(|_|bad())?;
        let p=p.map(|s|s.to_lowercase());
        if p.iter().any(|s|s.trim().is_empty())||p[0]==p[1]{return Err(bad());}
        Some(p)
    }else{None};
    let matches_name=|s:&str|if let Some(p)=&pair{p.iter().any(|x|x==&s.to_lowercase())}else{s.to_lowercase()==query};
    let matching_mentions=ds.iter().filter(|d|matches!(kind,"name"|"pair")&&
        d["candidate_search_literal"].as_str().is_some_and(&matches_name)).collect::<Vec<_>>();
    let name_occurrence_count=matching_mentions.len();
    let name_page=matching_mentions.iter().skip(offset).take(limit).map(|d|{
        let c=&d["original_coordinate"];json!([c["literal"],c["original_region_ref"],c["span"],d["demand_ref"]])
    }).collect::<Vec<_>>();
    let mut predicates=BTreeMap::<&str,usize>::new();
    let mut dep_counts=BTreeMap::<&str,usize>::new();
    let mut feature_rows=Vec::<BTreeSet<String>>::new();
    let mut regions=Vec::<&str>::new();
    // MP uses the existing uncalibrated diagnostic, only over source-local
    // observed POS/dependency/lemma features; no pruning follows.
    for batch in batches{
        let r=batch["region_ref"].as_str().ok_or_else(bad)?;
        let mut fs=BTreeSet::new();
        for atom in batch["atoms"].as_object().ok_or_else(bad)?.values(){
            fs.insert(serde_json::to_string(&(&atom["pos"],&atom["dependency"],&atom["lemma"])).map_err(|_|bad())?);
        }
        feature_rows.push(fs);regions.push(r);
    }
    let mut selected=Vec::new();
    let mut match_count=0usize;let mut direct_matches=0usize;
    let mut recorded_regions=BTreeSet::new();
    let mut relation_ids=BTreeSet::new();
    for row in rows{
        let index=row["original_factor_batch_index"].as_u64().and_then(|x|usize::try_from(x).ok()).ok_or_else(bad)?;
        let batch=batches.get(index).ok_or_else(bad)?;
        let r=batch["region_ref"].as_str().ok_or_else(bad)?;
        let relation=row["relation_ref"].as_str().ok_or_else(bad)?;
        if !relation_ids.insert(relation)||row["original_factor_batch_ref"]!=batch["batch_ref"]||
            row["semantic_coverage_paid"]!=false{return Err(bad());}
        let roles=row["role_inverse"].as_array().filter(|x|!x.is_empty()).ok_or_else(bad)?;
        let head=report_role_atom(batch,&roles[0],verified_original_digest.is_some())?;
        let lemma=head["lemma"].as_str().ok_or_else(bad)?;
        if roles[0]["original_role"]["role"]!="head"{return Err(bad());}
        *predicates.entry(lemma).or_default()+=1;
        recorded_regions.insert(r);
        let mentions=by_region.get(r).map(Vec::as_slice).unwrap_or(&[]);
        let region_matches=mentions.iter().copied().filter(|i|matches!(kind,"name"|"pair")&&
            ds[*i]["candidate_search_literal"].as_str().is_some_and(&matches_name)).collect::<BTreeSet<_>>();
        let pair_present=|indices:&BTreeSet<usize>|pair.as_ref().is_some_and(|p|p.iter().all(|q|
            indices.iter().any(|&i|ds[i]["candidate_search_literal"].as_str().is_some_and(|s|s.to_lowercase()==*q))));
        let matched=match kind{
            "overview"=>true,"name"=>!region_matches.is_empty(),"pair"=>pair_present(&region_matches),
            "predicate"=>lemma.to_lowercase()==query,"region"=>r==needle,_=>false};
        let on_page=matched&&match_count>=offset&&selected.len()<limit;
        let mut incidence=Vec::new();
        let mut direct=BTreeSet::new();
        let mut direct_factors=BTreeMap::<usize,BTreeSet<&str>>::new();
        for role in roles{
            let atom=report_role_atom(batch,role,verified_original_digest.is_some())?;
            let rf=role["original_role"]["role"].as_str().ok_or_else(bad)?;
            let factor=atom["candidate_ref"].as_str().ok_or_else(bad)?;
            if batch["atoms"].get(factor)!=Some(atom){return Err(bad());}
            let (a,b)=span(atom)?;
            let literal=atom["surface"].as_str().ok_or_else(bad)?;
            let pos=atom["pos"].as_str().ok_or_else(bad)?;
            *dep_counts.entry(rf).or_default()+=1;
            let mut containing=Vec::new();
            if rf!="head"{
                for &i in mentions{
                    let c=&ds[i]["original_coordinate"];let (x,y)=span(c)?;
                    if x<=a&&b<=y{
                        let full=c["literal"].as_str().ok_or_else(bad)?;
                        if full.chars().skip((a-x) as usize).take((b-a) as usize).collect::<String>()!=literal{return Err(bad());}
                        if on_page{containing.push(json!([c["literal"],x,y]));}
                        if region_matches.contains(&i){
                            direct.insert(i);direct_factors.entry(i).or_default().insert(factor);
                        }
                    }
                }
            }
            // Local token ordinal and exact spans are inverse locators.
            // Do not inline duplicated full factor IDs or original text.
            if on_page{incidence.push(json!([rf,role["original_role"]["occurrence"],atom["token_ordinal"],a,b,literal,pos,containing]));}
        }
        if !matched{continue;}
        // Distinct factors and disjoint original name spans are required
        // even for a *recorded* two-role hit. Overlapping aliases must not
        // appear as two people or two participant occurrences.
        let mut distinct_pair=false;
        if let Some(p)=&pair{
            for (&i,fi) in &direct_factors{
                if !ds[i]["candidate_search_literal"].as_str().is_some_and(|s|s.to_lowercase()==p[0]){continue;}
                let (a,b)=span(&ds[i]["original_coordinate"])?;
                for (&j,fj) in &direct_factors{
                    if !ds[j]["candidate_search_literal"].as_str().is_some_and(|s|s.to_lowercase()==p[1]){continue;}
                    let (x,y)=span(&ds[j]["original_coordinate"])?;
                    if (b<=x||y<=a)&&fi.iter().any(|f|fj.iter().any(|g|f!=g)){
                        distinct_pair=true;
                    }
                }
            }
        }
        if if kind=="pair"{distinct_pair}else{!direct.is_empty()}{direct_matches+=1;}
        if on_page{
            let contextual=region_matches.iter().map(|i|{
                let c=&ds[*i]["original_coordinate"];json!([c["literal"],c["span"]])
            }).collect::<Vec<_>>();
            selected.push(json!({"relation_ref":relation,"region_ref":r,"head_lemma":lemma,
                "role_rows":incidence,"query_name_occurrences_in_region":contextual,
                "query_name_direct_role_count":direct.len(),
                "status":if kind=="pair"{if distinct_pair{"both_names_distinct_direct_roles"}else{"same_region_only_or_partial_direct_role"}}
                    else if kind=="name"&&direct.is_empty(){"same_region_only"}else{"recorded_direct_dependency"},
                "semantic_actor_or_interaction_paid":false}));
        }
        match_count+=1;
    }
    let mut top_names=name_counts.into_iter().collect::<Vec<_>>();
    top_names.sort_by(|a,b|b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let mut top_pred=predicates.into_iter().collect::<Vec<_>>();
    top_pred.sort_by(|a,b|b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let mp=source_mp_candidate_diagnostic(&feature_rows);
    let mut mp_summary=mp.clone();
    let scores=mp_summary.as_object_mut().and_then(|m|m.remove("scores"));
    let mut review=Vec::new();
    if let Some(Value::Array(scores))=scores{
        let mut ix=(0..scores.len()).collect::<Vec<_>>();
        ix.sort_by(|&a,&b|scores[b]["above_edge_energy"].as_f64().unwrap_or(0.0)
            .total_cmp(&scores[a]["above_edge_energy"].as_f64().unwrap_or(0.0)).then(a.cmp(&b)));
        for i in ix.into_iter().take(12){review.push(json!([regions.get(i).ok_or_else(bad)?,scores[i]["above_edge_energy"]]));}
    }
    // Bounded first view. Full original graph is replayable from its source
    // owner; zero matches is a scoped recorded result, never world absence.
    let input_digest=match verified_original_digest{
        Some(d)=>d.to_owned(),
        None=>format!("sha256:{:x}",Sha256::digest(serde_json::to_vec(input).map_err(|_|bad())?))
    };
    let body=json!({"schema":"slr.native-source-book-report.v1",
        "source_inventory_digest":input_digest,
        "source_revision_ref":rel["source_revision_ref"],"source_sha256":rel["source_sha256"],
        "parser_run_ref":rel["parser_run_ref"],"consumer_ref":names["consumer_ref"],
        "recorded_inventory_sha256":rel["recorded_inventory_sha256"],
        "source_utf8_bytes":input["source_utf8_bytes"],
        "counts":{"original_regions":rel["original_region_count"],"represented_regions":rel["represented_region_count"],
            "regions_with_predicates":recorded_regions.len(),"predicates":rows.len(),"name_alternatives":ds.len(),
            "original_factors":rel["original_factor_count"],"missing_original_tags":rel["missing_original_tag_count"]},
        "coverage":{"parser":rel["full_document_parser_coverage"],"checked_batches":rel["complete_recorded_parser_region_batch_coverage"],
            "unrepresented_region_count":rel["unrepresented_region_refs"].as_array().map_or(0,Vec::len),
            "coverage_residuals":rel["coverage_residuals"],"semantic_coverage_paid":false},
        "top_name_literals":top_names.into_iter().take(20).collect::<Vec<_>>(),
        "top_predicate_lemmas":top_pred.into_iter().take(20).collect::<Vec<_>>(),
        "recorded_role_counts":dep_counts,
        "mp_review":{"diagnostic":mp_summary,"high_energy_region_examples":review,"omission_authorized":false},
        "query":{"kind":kind,"literal":needle,"offset":offset,"limit":limit,"match_count":match_count,
            "direct_name_match_count":if matches!(kind,"name"|"pair"){Some(direct_matches)}else{None},
            "matching_name_occurrence_count":name_occurrence_count,"matching_name_occurrence_page":name_page,
            "name_occurrence_next_offset":if offset.saturating_add(name_page.len())<name_occurrence_count{Some(offset+name_page.len())}else{None},
            "next_offset":if offset.saturating_add(selected.len())<match_count{Some(offset+selected.len())}else{None},
            "recorded_relation_match_empty":match_count==0,"world_absence_paid":false},
        "role_columns":["dependency","occurrence","token_ordinal","start","end","surface","pos","containing_name_alternatives"],
        "relations":selected,"source_reopen_required_for_full_text":true,
        "same_region_is_not_interaction":true,"all_live_semantic_readings_covered":false,
        "canonical_source_retained":true,"semantic_omission_authorized":false,
        "candidate_only":true,"identity_paid":false,"world_truth_paid":false,"writes_database":false});
    let raw=serde_json::to_vec(&body).map_err(|_|bad())?;
    let bytes=raw.len();
    let original=input["source_utf8_bytes"].as_u64().ok_or_else(bad)?;
    Ok(json!({"report":body,"report_body_sha256":format!("sha256:{:x}",Sha256::digest(&raw)),
        "report_body_json_bytes":bytes,"source_utf8_bytes":original,
        "report_body_smaller_than_original":(bytes as u64)<original,
        "measurement":"compact JSON view, excludes DB and envelope; not semantic sufficiency or physical compression"}))
}

#[cfg(test)]
pub(crate) mod native_book_report_tests {
    use super::native_source_world_report;
    use serde_json::{json,Value};
    pub(crate) fn fixture()->Value{
        let actor=json!({"candidate_ref":"a","span":[0,5],"surface":"Alice","lemma":"Alice","pos":"PROPN","dependency":"nsubj","token_ordinal":0});
        let head=json!({"candidate_ref":"h","span":[6,9],"surface":"met","lemma":"meet","pos":"VERB","dependency":"ROOT","token_ordinal":1});
        let patient=json!({"candidate_ref":"b","span":[10,13],"surface":"Bob","lemma":"Bob","pos":"PROPN","dependency":"obj","token_ordinal":2});
        let role=|r:&str,a:&Value|json!({"original_role":{"role":r,"occurrence":0},"original_atom":a});
        let name=|id:&str,literal:&str,a:u64,b:u64|json!({"demand_ref":id,
            "original_coordinate":{"source_revision_ref":"rev","source_sha256":"sha","parser_run_ref":"parser",
                "consumer_ref":"consumer","original_region_ref":"region","span":[a,b],"literal":literal},
            "candidate_search_literal":literal,"page_search_candidate":true,"candidate_only":true,"identity_paid":false});
        json!({"schema":"slr.native-source-report-inputs.v1","shared_transaction_snapshot":true,
            "candidate_only":true,"world_truth_paid":false,"source_utf8_bytes":13,
            "relations":{"schema":"slr.original-relation-query.v1","scope":"complete_recorded_checked_pnf_batches",
                "complete_recorded_query":true,"world_truth_paid":false,"source_revision_ref":"rev","source_sha256":"sha","parser_run_ref":"parser",
                "original_factor_batches":[{"region_ref":"region","batch_ref":"batch","atoms":{"a":actor,"h":head,"b":patient}}],
                "answers":[{"original_factor_batch_index":0,"original_factor_batch_ref":"batch","relation_ref":"r",
                    "semantic_coverage_paid":false,"role_inverse":[role("head",&head),role("nsubj",&actor),role("obj",&patient)]}],
                "answer_count":1,"original_region_count":1,"represented_region_count":1,"original_factor_count":3,
                "unrepresented_region_refs":[],"full_document_parser_coverage":true,"complete_recorded_parser_region_batch_coverage":true,
                "coverage_residuals":[],"recorded_inventory_sha256":"inventory","missing_original_tag_count":0},
            "names":{"schema":"slr.original-source-name-demands.v1","candidate_only":true,"identity_paid":false,
                "source_revision_ref":"rev","source_sha256":"sha","parser_run_ref":"parser","consumer_ref":"consumer",
                "demands":[name("n1","Alice",0,5),name("n2","Bob",10,13),name("n3","Alice met",0,9)]}})
    }
    #[test]
    fn shared_atom_core_roundtrip_and_all_report_queries() {
        use super::{compact_native_source_report_inputs,expand_native_source_report_inputs,query_native_source_report_capsule};
        let input=fixture();
        let cap=compact_native_source_report_inputs(&input).unwrap();
        let digest=cap["original_input_sha256"].as_str().unwrap();
        let reopened=expand_native_source_report_inputs(&cap,digest).unwrap();
        assert_eq!(reopened,input);
        assert_eq!(cap["role_atom_reference_count"],3);
        for (kind,needle) in [("overview",""),("name","Alice"),("pair",r#"["Alice","Bob"]"#),
            ("predicate","meet"),("region","region"),("name","unrecorded")] {
            for offset in [0,1,2]{
                let original=native_source_world_report(&input,kind,needle,offset,1).unwrap();
                assert_eq!(original,native_source_world_report(&reopened,kind,needle,offset,1).unwrap());
                assert_eq!(original,query_native_source_report_capsule(&cap,digest,kind,needle,offset,1).unwrap());
            }
        }
        assert!(expand_native_source_report_inputs(&cap,"wrong").is_err());
        assert!(query_native_source_report_capsule(&cap,"wrong","overview","",0,1).is_err());
        let mut corrupted=cap.clone();
        corrupted["factored_input"]["relations"]["answers"][0]["role_inverse"][1]["original_atom_ref"]=json!("b");
        assert!(expand_native_source_report_inputs(&corrupted,digest).is_err());
        assert!(query_native_source_report_capsule(&corrupted,digest,"overview","",0,1).is_err());
        let mut omitted=cap.clone();
        omitted["factored_input"]["relations"]["answers"][0]["role_inverse"].as_array_mut().unwrap().pop();
        assert!(expand_native_source_report_inputs(&omitted,digest).is_err());
        assert!(query_native_source_report_capsule(&omitted,digest,"overview","",0,1).is_err());
        let mut forged=cap.clone();
        forged["original_input_json_bytes"]=json!(0);
        assert!(query_native_source_report_capsule(&forged,digest,"overview","",0,1).is_err());
        let mut inconsistent=input.clone();
        inconsistent["relations"]["answers"][0]["role_inverse"][1]["original_atom"]["surface"]=json!("other");
        assert!(compact_native_source_report_inputs(&inconsistent).is_err());
    }
    #[test]
    fn bounded_report_window_preserves_local_matches_and_refuses_global_promotion(){
        use super::{PreparedNativeSourceReport,compact_native_source_report_inputs};
        let full=fixture();
        let mut input=full.clone();
        let scope=json!({"schema":"slr.source-report-window.v1","first_region":0,
            "requested_regions":1,"selected_regions":1,"total_parser_job_regions":2,
            "next_first_region":1,"selected_region_coordinates":[
                {"region_ref":"region","compilation_key":"key","span":[0,13]}],
            "global_query_complete":false,"global_mp_paid":false});
        input["relations"]["scope"]=json!("bounded_recorded_checked_pnf_batches");
        input["relations"]["complete_recorded_query"]=json!(false);
        input["relations"]["complete_recorded_parser_region_batch_coverage"]=json!(false);
        input["relations"]["full_document_parser_coverage"]=json!(false);
        input["names"]["full_document_parser_coverage"]=json!(false);
        input["relations"]["window_scope"]=scope.clone();
        input["names"]["window_scope"]=scope;
        let cap=compact_native_source_report_inputs(&input).unwrap();
        let prepared=PreparedNativeSourceReport::from_capsule(&cap,cap["original_input_sha256"].as_str().unwrap()).unwrap();
        for (kind,needle) in [("overview",""),("name","Alice"),("pair",r#"["Alice","Bob"]"#),("name","absent")]{
            let r=prepared.query(kind,needle,0,10).unwrap();
            let original=native_source_world_report(&full,kind,needle,0,10).unwrap();
            assert_eq!(r["report"]["query"],original["report"]["query"]);
            assert_eq!(r["report"]["relations"],original["report"]["relations"]);
            assert_eq!(r["report"]["query_scope"],"selected_parser_job_window_only");
            assert_eq!(r["report"]["mp_review"]["scope"],"selected_parser_job_window_only");
            assert_eq!(r["report"]["window_scope"]["global_query_complete"],false);
            assert_eq!(r["report"]["query"]["world_absence_paid"],false);
        }
        let mut changed=input.clone();
        changed["relations"]["complete_recorded_query"]=json!(true);
        assert!(PreparedNativeSourceReport::from_original(&changed).is_err());
        let mut outside=input.clone();
        outside["names"]["demands"][0]["original_coordinate"]["original_region_ref"]=json!("outside");
        assert!(PreparedNativeSourceReport::from_original(&outside).is_err());
        let mut bounds=input.clone();
        bounds["relations"]["window_scope"]["selected_region_coordinates"][0]["span"]=json!([0,5]);
        bounds["names"]["window_scope"]=bounds["relations"]["window_scope"].clone();
        assert!(PreparedNativeSourceReport::from_original(&bounds).is_err());
        let mut next=input.clone();
        next["relations"]["window_scope"]["next_first_region"]=json!(2);
        next["names"]["window_scope"]=next["relations"]["window_scope"].clone();
        assert!(PreparedNativeSourceReport::from_original(&next).is_err());
    }

    #[test]
    fn prepared_postings_reuse_global_summary_and_match_pre_index_oracle(){
        use super::{PreparedNativeSourceReport,compact_native_source_report_inputs,pre_index_report_oracle};
        let mut input=fixture();
        // Distinct recorded relation in another region, including same name
        // without a direct role; names outside any recorded relation retained.
        let mut batch=input["relations"]["original_factor_batches"][0].clone();
        batch["region_ref"]=json!("other");
        batch["batch_ref"]=json!("batch2");
        input["relations"]["original_factor_batches"].as_array_mut().unwrap().push(batch);
        let mut row=input["relations"]["answers"][0].clone();
        row["relation_ref"]=json!("r2");row["original_factor_batch_index"]=json!(1);
        row["original_factor_batch_ref"]=json!("batch2");
        input["relations"]["answers"].as_array_mut().unwrap().push(row);
        input["relations"]["answer_count"]=json!(2);
        input["relations"]["original_region_count"]=json!(2);
        input["relations"]["represented_region_count"]=json!(2);
        input["relations"]["original_factor_count"]=json!(6);
        let mut name=input["names"]["demands"][0].clone();
        name["demand_ref"]=json!("n4");
        name["original_coordinate"]["original_region_ref"]=json!("outside");
        input["names"]["demands"].as_array_mut().unwrap().push(name);
        let cap=compact_native_source_report_inputs(&input).unwrap();
        let prepared=PreparedNativeSourceReport::from_capsule(&cap,cap["original_input_sha256"].as_str().unwrap()).unwrap();
        for (kind,needle) in [("overview",""),("name","Alice"),("name","ALICE"),("name","missing"),
            ("pair",r#"["Alice","Bob"]"#),("pair",r#"["Alice","Alice met"]"#),
            ("predicate","MEET"),("region","other"),("region","missing")]{
            for offset in [0,1,2,usize::MAX]{
                for limit in [1,2,100]{
                    assert_eq!(prepared.query(kind,needle,offset,limit).unwrap(),
                        pre_index_report_oracle(&input,kind,needle,offset,limit,None).unwrap());
                }
            }
        }
        let (_,overview_work)=prepared.query_with_work("overview","",0,1).unwrap();
        assert_eq!(overview_work.inventory_relation_count,2);
        assert_eq!(overview_work.matched_relation_count,2);
        assert_eq!(overview_work.relation_rows_visited,1);
        assert_eq!(overview_work.role_rows_visited,3);
        let (_,name_work)=prepared.query_with_work("name","Alice",0,1).unwrap();
        assert_eq!(name_work.matched_name_alternative_count,2);
        assert_eq!(name_work.relation_rows_visited,1);
        let (_,missing_work)=prepared.query_with_work("name","missing",0,1).unwrap();
        assert_eq!(missing_work.relation_rows_visited,0);
        assert_eq!(missing_work.role_rows_visited,0);
        assert_eq!(missing_work.mp_recomputations_during_query,0);
        assert!(prepared.query("pair",r#"["Alice","alice"]"#,0,1).is_err());
        assert!(prepared.query("overview","",0,0).is_err());
    }
    #[test]
    fn two_distinct_roles_not_identity_or_world_interaction(){
        let r=native_source_world_report(&fixture(),"pair",r#"["Alice","Bob"]"#,0,10).unwrap();
        assert_eq!(r["report"]["query"]["match_count"],1);
        assert_eq!(r["report"]["query"]["direct_name_match_count"],1);
        assert_eq!(r["report"]["relations"][0]["status"],"both_names_distinct_direct_roles");
        assert_eq!(r["report"]["relations"][0]["semantic_actor_or_interaction_paid"],false);
        assert_eq!(r["report"]["identity_paid"],false);
    }
    #[test]
    fn overlapping_name_alternatives_and_missing_names_do_not_pay_interaction_or_absence(){
        let r=native_source_world_report(&fixture(),"pair",r#"["Alice","Alice met"]"#,0,10).unwrap();
        assert_eq!(r["report"]["query"]["match_count"],1);
        assert_eq!(r["report"]["query"]["direct_name_match_count"],0);
        let r=native_source_world_report(&fixture(),"name","unrecorded",0,10).unwrap();
        assert_eq!(r["report"]["query"]["match_count"],0);
        assert_eq!(r["report"]["query"]["world_absence_paid"],false);
        assert_eq!(r["report_body_smaller_than_original"],false);
    }
}
