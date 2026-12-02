//! Persisted candidate modal receiver. Reuses corpus.source_statement,
//! pnf.statement_observation_link and corpus.span. No new evidence tables.
//! A qualification reference is a content binding, not a proof verifier.
use std::collections::BTreeSet;
use postgres::{Client, NoTls, IsolationLevel};
use sha2::{Digest, Sha256};
use thiserror::Error;
use sensiblaw_core::canonical_evidence::{EvidenceObservation, EvidenceSpan, EvidenceSubstrateError};
use sensiblaw_core::modal_consumer::{ModalScope, ContextValuation, ModalCandidateReceipt, ModalError, evaluate_modal_candidates};
use crate::DatabaseConfig;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModalStatementBinding {
    pub statement_ref: String,
    pub observation_ref: String,
    pub source_revision_ref: String,
    pub exact_span_ref: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModalContextBinding {
    pub context_ref: String,
    pub supports: bool,
    pub countersupports: bool,
    pub evidence: Vec<ModalStatementBinding>,
}

// The producer must store this exact reference in a qualified observation link
// after independent scope/polarity review. A hash is NOT evidence of review.
pub fn modal_qualification_ref(scope: &ModalScope, binding: &ModalContextBinding) -> String {
    let mut h = Sha256::new();
    fn part(h: &mut Sha256, s: &str) {
        h.update((s.len() as u64).to_be_bytes());
        h.update(s.as_bytes());
    }
    for s in ["modal-context-qualification:v1", &scope.claim_ref,
        &scope.logical_negation_ref, &scope.scope_ref, &scope.accessibility_ref,
        &scope.snapshot_ref, &binding.context_ref] { part(&mut h,s); }
    h.update([u8::from(binding.supports),u8::from(binding.countersupports)]);
    let mut evidence: Vec<_> = binding.evidence.iter().collect();
    evidence.sort_by(|a,b| (&a.statement_ref,&a.observation_ref,&a.source_revision_ref,&a.exact_span_ref)
        .cmp(&(&b.statement_ref,&b.observation_ref,&b.source_revision_ref,&b.exact_span_ref)));
    h.update((evidence.len() as u64).to_be_bytes());
    for e in evidence { for s in [&e.statement_ref,&e.observation_ref,&e.source_revision_ref,&e.exact_span_ref] { part(&mut h,s); } }
    format!("modal-qualification:sha256:{:x}", h.finalize())
}

#[derive(Debug, Error)]
pub enum ModalStoreError {
    #[error("postgres: {0}")] Postgres(#[from] postgres::Error),
    #[error("invalid modal binding: {0}")] InvalidBinding(String),
    #[error("canonical evidence: {0:?}")] Evidence(EvidenceSubstrateError),
    #[error("modal consumer: {0:?}")] Consumer(ModalError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModalStoreRead {
    pub receipt: ModalCandidateReceipt,
    pub unresolved_bindings: Vec<String>,
}

// The manifest domain is caller-declared, not a proof of completeness.
// Missing qualification is a residual; mismatched/duplicate manifest rows fail.
pub fn read_persisted_modal_candidates(
    config: &DatabaseConfig, scope: &ModalScope, declared: &BTreeSet<String>,
    domain_receipt_ref: &str, bindings: &[ModalContextBinding],
) -> Result<ModalStoreRead, ModalStoreError> {
    let mut client = Client::connect(config.database_url(), NoTls)?;
    let mut tx = client.build_transaction().isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true).start()?;
    let mut rows = Vec::new();
    let mut unresolved = Vec::new();
    let mut contexts = BTreeSet::new();
    for binding in bindings {
        if binding.context_ref.trim().is_empty() || !declared.contains(&binding.context_ref)
            || !contexts.insert(binding.context_ref.clone()) || binding.evidence.is_empty() {
            return Err(ModalStoreError::InvalidBinding(binding.context_ref.clone()));
        }
        let qual = modal_qualification_ref(scope,binding);
        let mut observations = Vec::new();
        let mut seen = BTreeSet::new();
        for e in &binding.evidence {
            if [&e.statement_ref,&e.observation_ref,&e.source_revision_ref,&e.exact_span_ref]
                .iter().any(|v| v.trim().is_empty()) || !seen.insert((&e.statement_ref,&e.observation_ref)) {
                return Err(ModalStoreError::InvalidBinding(binding.context_ref.clone()));
            }
            // Use the exact persisted qualification, not merely a parsed or
            // semantically-admitted link. The same document/span/revision must reopen.
            let row = tx.query_opt(r#"SELECT s.start_char::bigint,s.end_char::bigint
                FROM corpus.source_statement st
                JOIN corpus.span s ON s.span_ref=st.exact_span_ref AND s.document_ref=st.document_ref
                JOIN pnf.statement_observation_link l ON l.statement_ref=st.statement_ref
                WHERE st.statement_ref=$1 AND l.observation_ref=$2
                  AND st.source_revision_ref=$3 AND st.exact_span_ref=$4
                  AND l.disposition_ref='qualified' AND l.qualification_ref=$5
                  AND st.candidate_only AND NOT st.creates_semantic_authority
                  AND NOT st.applicability_promoted AND NOT st.claim_truth_promoted
                  AND l.candidate_only AND NOT l.creates_semantic_authority
                  AND NOT l.applicability_promoted AND NOT l.claim_truth_promoted
                  AND s.start_char>=0 AND s.end_char>s.start_char
                GROUP BY s.start_char,s.end_char"#,
                &[&e.statement_ref,&e.observation_ref,&e.source_revision_ref,&e.exact_span_ref,&qual])?;
            let Some(row)=row else { continue; };
            let start: i64=row.get(0); let end: i64=row.get(1);
            let span=EvidenceSpan::text(&e.source_revision_ref,&e.exact_span_ref,start as u64,end as u64)
                .map_err(ModalStoreError::Evidence)?;
            observations.push(EvidenceObservation {
                observation_ref:e.observation_ref.clone(),source_revision_ref:e.source_revision_ref.clone(),
                span,predicate_ref:scope.claim_ref.clone(),value_ref:qual.clone(),
                candidate_only:true,creates_semantic_authority:false,
                applicability_promoted:false,claim_truth_promoted:false,
            });
        }
        if observations.len()!=binding.evidence.len() {
            unresolved.push(binding.context_ref.clone());
            continue;
        }
        rows.push(ContextValuation {scope:scope.clone(),context_ref:binding.context_ref.clone(),
            supports:binding.supports,countersupports:binding.countersupports,
            qualification_ref:qual,observations});
    }
    let receipt=evaluate_modal_candidates(scope,declared,domain_receipt_ref,rows)
        .map_err(ModalStoreError::Consumer)?;
    tx.commit()?;
    unresolved.sort();
    Ok(ModalStoreRead {receipt,unresolved_bindings:unresolved})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn qualification_cannot_be_replayed_for_other_snapshot_or_polarity() {
        let mut scope=ModalScope {claim_ref:"p".into(),logical_negation_ref:"not-p".into(),
            scope_ref:"scope".into(),accessibility_ref:"R".into(),snapshot_ref:"s1".into()};
        let mut b=ModalContextBinding {context_ref:"a".into(),supports:true,countersupports:false,
            evidence:vec![ModalStatementBinding {statement_ref:"st".into(),observation_ref:"obs".into(),
                source_revision_ref:"rev".into(),exact_span_ref:"span".into()}]};
        let q=modal_qualification_ref(&scope,&b);
        b.countersupports=true;
        assert_ne!(q,modal_qualification_ref(&scope,&b));
        b.countersupports=false; scope.snapshot_ref="s2".into();
        assert_ne!(q,modal_qualification_ref(&scope,&b));
    }
}
