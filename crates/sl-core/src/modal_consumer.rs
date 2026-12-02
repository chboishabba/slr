//! Native candidate-only receiver for DASHI IndexedModalCatuskotiExact,
//! ModalCatuskotiMaskExact and ModalObservationCoverageBidiExact (Agda PR #1563).
//! Belnap/Dunn support geometry and Chapman (2026) modal specification retain
//! original attribution. No upstream Lean source copied. This is a projection
//! of externally qualified fixed-snapshot valuations, NOT a polarity parser.
use std::collections::{BTreeMap, BTreeSet};
use super::canonical_evidence::{EvidenceObservation, EvidenceSubstrateError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModalScope {
    pub claim_ref: String,
    pub logical_negation_ref: String,
    pub scope_ref: String,
    pub accessibility_ref: String,
    pub snapshot_ref: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextValuation {
    pub scope: ModalScope,
    pub context_ref: String,
    pub supports: bool,
    pub countersupports: bool,
    // Full valuation binding is supplied by upstream admission, not fabricated
    // from parser syntax or inferred from the presence of a span.
    pub qualification_ref: String,
    pub observations: Vec<EvidenceObservation>,
}

impl ContextValuation {
    pub fn mask_bit(&self) -> u8 {
        match (self.supports, self.countersupports) {
            (true, false) => 1,
            (false, true) => 2,
            (true, true) => 4,
            (false, false) => 8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModalError {
    EmptyCoordinate,
    ScopeMismatch,
    UndeclaredContext,
    DuplicateContext,
    InvalidObservation(EvidenceSubstrateError),
    MissingEvidence,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModalCandidateOutcome {
    Diverse { first: String, second: String },
    Undetermined { missing_contexts: Vec<String> },
    // Only relative to the declared finite domain and supplied valuations.
    // Never a proof of semantic necessity or actual source completeness.
    UniformOnDeclaredDomain { valuation_bit: u8 },
    EmptyDeclaredDomain,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModalCandidateReceipt {
    pub scope: ModalScope,
    pub mask: u8,
    pub outcome: ModalCandidateOutcome,
    pub valuations: BTreeMap<String, ContextValuation>,
    pub domain_receipt_ref: String,
    pub declared_contexts: BTreeSet<String>,
    pub candidate_only: bool,
    pub semantic_promotion: bool,
}

pub fn evaluate_modal_candidates(
    scope: &ModalScope,
    declared: &BTreeSet<String>,
    domain_receipt_ref: &str,
    rows: impl IntoIterator<Item = ContextValuation>,
) -> Result<ModalCandidateReceipt, ModalError> {
    let nonempty = |s: &str| !s.trim().is_empty();
    if ![&scope.claim_ref, &scope.logical_negation_ref, &scope.scope_ref,
        &scope.accessibility_ref, &scope.snapshot_ref].iter().all(|s| nonempty(s))
        || !nonempty(domain_receipt_ref) || declared.iter().any(|s| !nonempty(s)) {
        return Err(ModalError::EmptyCoordinate);
    }
    let mut valuations = BTreeMap::new();
    let mut mask = 0u8;
    for row in rows {
        if &row.scope != scope { return Err(ModalError::ScopeMismatch); }
        if !declared.contains(&row.context_ref) { return Err(ModalError::UndeclaredContext); }
        if !nonempty(&row.qualification_ref) { return Err(ModalError::EmptyCoordinate); }
        if row.observations.is_empty() { return Err(ModalError::MissingEvidence); }
        for obs in &row.observations {
            obs.validate().map_err(ModalError::InvalidObservation)?;
        }
        mask |= row.mask_bit();
        let key = row.context_ref.clone();
        if valuations.insert(key, row).is_some() { return Err(ModalError::DuplicateContext); }
    }
    let outcome = if mask.count_ones() >= 2 {
        let (first, a) = valuations.iter().next().expect("diverse mask is nonempty");
        let (second, _) = valuations.iter().find(|(_, b)| a.mask_bit() != b.mask_bit())
            .expect("diverse mask has a different valuation");
        ModalCandidateOutcome::Diverse { first: first.clone(), second: second.clone() }
    } else if valuations.len() != declared.len() {
        ModalCandidateOutcome::Undetermined {
            missing_contexts: declared.iter().filter(|k| !valuations.contains_key(*k)).cloned().collect()
        }
    } else if declared.is_empty() {
        ModalCandidateOutcome::EmptyDeclaredDomain
    } else {
        ModalCandidateOutcome::UniformOnDeclaredDomain { valuation_bit: mask }
    };
    Ok(ModalCandidateReceipt { scope: scope.clone(), mask, outcome, valuations,
        domain_receipt_ref: domain_receipt_ref.into(), declared_contexts: declared.clone(),
        candidate_only: true, semantic_promotion: false })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_evidence::EvidenceSpan;
    fn scope() -> ModalScope {
        ModalScope { claim_ref: "p".into(), logical_negation_ref: "not:p".into(),
            scope_ref: "scope".into(), accessibility_ref: "R".into(), snapshot_ref: "s1".into() }
    }
    fn row(k: &str, bits: (bool,bool)) -> ContextValuation {
        ContextValuation { scope: scope(), context_ref: k.into(), supports: bits.0,
            countersupports: bits.1, qualification_ref: format!("qualified:{k}"),
            observations: vec![EvidenceObservation {
                observation_ref: format!("obs:{k}"), source_revision_ref: "rev".into(),
                span: EvidenceSpan::text("rev", format!("span:{k}"), 0, 1).unwrap(),
                predicate_ref: "fixture".into(), value_ref: "candidate".into(),
                candidate_only: true, creates_semantic_authority: false,
                applicability_promoted: false, claim_truth_promoted: false,
            }] }
    }
    fn domain() -> BTreeSet<String> { ["a","b"].into_iter().map(String::from).collect() }
    #[test]
    fn all_sixteen_pairs_match_golden_mask() {
        let bits = [(true,false),(false,true),(true,true),(false,false)];
        for (i,a) in bits.iter().enumerate() {
            for (j,b) in bits.iter().enumerate() {
                let r = evaluate_modal_candidates(&scope(), &domain(), "domain",
                    [row("a",*a),row("b",*b)]).unwrap();
                assert_eq!(r.mask, (1u8 << i) | (1u8 << j));
                assert_eq!(matches!(r.outcome,ModalCandidateOutcome::Diverse{..}), i != j);
                assert!(r.candidate_only && !r.semantic_promotion);
            }
        }
    }
    #[test]
    fn partial_uniform_never_promotes() {
        let r = evaluate_modal_candidates(&scope(), &domain(), "domain",
            [row("a",(true,false))]).unwrap();
        assert_eq!(r.outcome, ModalCandidateOutcome::Undetermined {missing_contexts:vec!["b".into()]});
        assert_eq!(evaluate_modal_candidates(&scope(), &BTreeSet::new(), "empty", []).unwrap().outcome,
            ModalCandidateOutcome::EmptyDeclaredDomain);
    }
    #[test]
    fn duplicate_scope_and_revision_controls() {
        let a = row("a",(true,false));
        assert_eq!(evaluate_modal_candidates(&scope(),&domain(),"domain",[a.clone(),a.clone()]),
            Err(ModalError::DuplicateContext));
        let mut b=a.clone(); b.scope.snapshot_ref="s2".into();
        assert_eq!(evaluate_modal_candidates(&scope(),&domain(),"domain",[b]),Err(ModalError::ScopeMismatch));
        let mut b=a; b.observations[0].source_revision_ref="wrong".into();
        assert_eq!(evaluate_modal_candidates(&scope(),&domain(),"domain",[b]),
            Err(ModalError::InvalidObservation(EvidenceSubstrateError::RevisionMismatch)));
    }
}

// Learner-facing auxiliary readout: missing contexts stay visible even when
// the diversity consumer already closes. No truth label or training loss.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModalAuxiliaryReadout {
    pub valuation_mask: u8,
    pub observed_contexts: usize,
    pub declared_contexts: usize,
    pub missing_contexts: Vec<String>,
    pub candidate_consumer_closed: bool,
    pub semantic_promotion: bool,
}

pub fn modal_auxiliary_readout(receipt: &ModalCandidateReceipt)
    -> Result<ModalAuxiliaryReadout, ModalError> {
    let checked=evaluate_modal_candidates(&receipt.scope,&receipt.declared_contexts,
        &receipt.domain_receipt_ref,receipt.valuations.values().cloned())?;
    if &checked != receipt {return Err(ModalError::ScopeMismatch);}
    Ok(ModalAuxiliaryReadout {
        valuation_mask:receipt.mask, observed_contexts:receipt.valuations.len(),
        declared_contexts:receipt.declared_contexts.len(),
        missing_contexts:receipt.declared_contexts.iter()
            .filter(|c|!receipt.valuations.contains_key(*c)).cloned().collect(),
        candidate_consumer_closed:!matches!(&receipt.outcome,ModalCandidateOutcome::Undetermined{..}),
        semantic_promotion:false,
    })
}
