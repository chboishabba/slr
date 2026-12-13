//! Digital ESD legacy retrieval residual ingress into the existing World
//! physical acquisition machine. No screening, access grant, transport or
//! evidence promotion is performed here. Candidate URLs are discovery hints.
use std::collections::{BTreeMap, BTreeSet};
use serde::Deserialize;
use sensiblaw_route_selector::ProducerFamily;
use thiserror::Error;
use crate::sprint1_acquisition_machine::{
    plan_physical_acquisition, LogicalAcquisitionRequest, LogicalToPhysicalPlanner,
    PhysicalAcquisitionPlan, ResolvedPhysicalObjects, Sprint1AcquisitionError,
};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct EsdRetrievalResidual {
    pub schema: String,
    pub retrieval_residual_reference: String,
    pub source_identity_reference: String,
    pub screening_decision: String,
    pub metadata_revision_reference: Option<String>,
    pub candidate_urls: Vec<String>,
    pub verified_fulltext_observed: bool,
    pub parsed_observed: bool,
    pub requires_retrieval_or_resolution: bool,
    pub candidate_only: bool,
    pub creates_source_truth: bool,
    pub creates_reviewed_evidence: bool,
    pub creates_source_audit_admission: bool,
}

#[derive(Debug, Error)]
pub enum EsdRetrievalError {
    #[error("invalid retrieval residual at line {line}: {reason}")]
    InvalidRow { line: usize, reason: String },
    #[error("conflicting replay of residual {0}")]
    ConflictingResidual(String),
    #[error("resolution has no retained residual: {0}")]
    UnexpectedResolution(String),
    #[error(transparent)]
    Plan(#[from] Sprint1AcquisitionError),
}

impl EsdRetrievalResidual {
    fn valid(&self) -> bool {
        self.schema == "digital-esd-fulltext-retrieval-residual-v1"
            && !self.retrieval_residual_reference.trim().is_empty()
            && !self.source_identity_reference.trim().is_empty()
            && matches!(self.screening_decision.as_str(), "include" | "probable")
            && !self.verified_fulltext_observed
            && self.requires_retrieval_or_resolution
            && self.candidate_only
            && !self.creates_source_truth
            && !self.creates_reviewed_evidence
            && !self.creates_source_audit_admission
    }
    pub fn request(&self) -> LogicalAcquisitionRequest {
        LogicalAcquisitionRequest {
            request_ref: self.retrieval_residual_reference.clone(),
            semantic_target_ref: self.source_identity_reference.clone(),
            producer: ProducerFamily::ArticleSemantic,
        }
    }
}

/// Retain exact replay once; reject a changed payload under the same identity.
/// No URL is interpreted as access permission or proof of full-text availability.
pub fn read_esd_retrieval_residuals(
    jsonl: &str,
) -> Result<Vec<EsdRetrievalResidual>, EsdRetrievalError> {
    let mut rows = BTreeMap::<String, EsdRetrievalResidual>::new();
    for (i, line) in jsonl.lines().enumerate() {
        if line.trim().is_empty() { continue; }
        let row: EsdRetrievalResidual = serde_json::from_str(line).map_err(|err|
            EsdRetrievalError::InvalidRow { line: i + 1, reason: err.to_string() })?;
        if !row.valid() {
            return Err(EsdRetrievalError::InvalidRow {
                line: i + 1, reason: "not a retained candidate-only missing-fulltext residual".into(),
            });
        }
        match rows.get(&row.retrieval_residual_reference) {
            Some(previous) if previous != &row => return Err(
                EsdRetrievalError::ConflictingResidual(row.retrieval_residual_reference)),
            Some(_) => {},
            None => { rows.insert(row.retrieval_residual_reference.clone(), row); },
        }
    }
    Ok(rows.into_values().collect())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsdWorldAcquisitionBatch {
    pub plan: PhysicalAcquisitionPlan,
    /// Includes all retained rows, including those without a candidate URL.
    pub residuals: Vec<EsdRetrievalResidual>,
    pub unresolved_request_refs: Vec<String>,
}

struct ProvidedResolution<'a>(&'a BTreeMap<String, ResolvedPhysicalObjects>);
impl LogicalToPhysicalPlanner for ProvidedResolution<'_> {
    fn resolve(&mut self, request: &LogicalAcquisitionRequest)
        -> Result<ResolvedPhysicalObjects, Sprint1AcquisitionError> {
        self.0.get(&request.request_ref).cloned().ok_or_else(||
            Sprint1AcquisitionError::UnresolvedLogicalRequest(request.request_ref.clone()))
    }
}

/// Lower only explicitly resolved requests to the existing planner. A resolution
/// must come from the governed provider/route owner, not from a bare ESD URL.
/// This function neither verifies access receipts nor executes transport.
/// Absent resolution is retained for later discovery rather than marked absent.
pub fn plan_esd_retrieval(
    jsonl: &str,
    resolutions: &BTreeMap<String, ResolvedPhysicalObjects>,
) -> Result<EsdWorldAcquisitionBatch, EsdRetrievalError> {
    let residuals = read_esd_retrieval_residuals(jsonl)?;
    let retained_refs = residuals.iter().map(|row| row.retrieval_residual_reference.as_str()).collect::<BTreeSet<_>>();
    for key in resolutions.keys() {
        if !retained_refs.contains(key.as_str()) {
            return Err(EsdRetrievalError::UnexpectedResolution(key.clone()));
        }
    }
    let (ready, pending): (Vec<_>, Vec<_>) = residuals.iter().map(EsdRetrievalResidual::request)
        .partition(|request| resolutions.contains_key(&request.request_ref));
    let plan = plan_physical_acquisition(&ready, &mut ProvidedResolution(resolutions))?;
    Ok(EsdWorldAcquisitionBatch {
        plan, residuals,
        unresolved_request_refs: pending.into_iter().map(|r| r.request_ref).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sprint1_acquisition_machine::{AcquisitionPath, PlannedPhysicalObject};
    use serde_json::json;
    fn row(id: &str, source: &str) -> serde_json::Value {
        json!({"schema":"digital-esd-fulltext-retrieval-residual-v1",
            "retrieval_residual_reference":id, "source_identity_reference":source,
            "screening_decision":"include", "metadata_revision_reference":"revision:metadata",
            "candidate_urls":[], "verified_fulltext_observed":false,"parsed_observed":false,
            "requires_retrieval_or_resolution":true,"candidate_only":true,
            "creates_source_truth":false,"creates_reviewed_evidence":false,
            "creates_source_audit_admission":false})
    }
    fn resolution(source: &str) -> ResolvedPhysicalObjects {
        ResolvedPhysicalObjects { resolved_node_ref: source.into(), objects: vec![PlannedPhysicalObject {
            physical_object_ref:"object:shared".into(), cache_key:"cache:shared".into(),
            route_ref:"route:shared".into(), source_ref:"source:shared".into(), source_range:None,
            expected_bytes:Some(128), acquisition_path:AcquisitionPath::PersistedExactRevision,
        }] }
    }
    #[test]
    fn distinct_demands_share_physical_object_and_unresolved_survives() {
        let data = format!("{}\n{}\n{}\n",row("r1","a"),row("r2","b"),row("r3","c"));
        let map = BTreeMap::from([("r1".into(),resolution("a")),("r2".into(),resolution("b"))]);
        let b = plan_esd_retrieval(&data,&map).unwrap();
        assert_eq!(b.residuals.len(),3);
        assert_eq!(b.plan.bindings.len(),2);
        assert_eq!(b.plan.unique_objects.len(),1);
        assert_eq!(b.unresolved_request_refs,vec!["r3"]);
    }
    #[test]
    fn identical_replay_is_idempotent_changed_replay_rejected() {
        let a = row("r1","a");
        assert_eq!(read_esd_retrieval_residuals(&format!("{a}\n{a}")).unwrap().len(),1);
        assert!(matches!(read_esd_retrieval_residuals(&format!("{a}\n{}",row("r1","b"))),
            Err(EsdRetrievalError::ConflictingResidual(_))));
    }
    #[test]
    fn rejects_promotion_and_nonretained_rows() {
        for (key,value) in [("creates_source_truth",json!(true)),("screening_decision",json!("exclude")),
            ("verified_fulltext_observed",json!(true)),("candidate_only",json!(false))] {
            let mut a = row("r1","a"); a[key] = value;
            assert!(read_esd_retrieval_residuals(&a.to_string()).is_err());
        }
    }
    #[test]
    fn rejects_conflicting_physical_identity_and_unowned_resolution() {
        let data = format!("{}\n{}",row("r1","a"),row("r2","b"));
        let mut changed = resolution("b"); changed.objects[0].cache_key = "cache:different".into();
        let map = BTreeMap::from([("r1".into(),resolution("a")),("r2".into(),changed)]);
        assert!(matches!(plan_esd_retrieval(&data,&map),
            Err(EsdRetrievalError::Plan(Sprint1AcquisitionError::ConflictingPhysicalObject(_)))));
        let map = BTreeMap::from([("unowned".into(),resolution("x"))]);
        assert!(matches!(plan_esd_retrieval(&data,&map),Err(EsdRetrievalError::UnexpectedResolution(_))));
    }
}
