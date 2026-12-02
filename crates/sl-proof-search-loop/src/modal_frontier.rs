//! Modal residual re-entry on the existing proof frontier, not another planner.
//! Consumer closure is scoped to this candidate snapshot. Do not close unrelated
//! world reconstruction obligations or turn acquisition into semantic payment.
use std::collections::BTreeMap;
use sha2::{Digest,Sha256};
use sensiblaw_core::modal_consumer::{ModalCandidateReceipt,ModalCandidateOutcome};
use crate::frontier::{ProofFrontier,ProofResidual,ResidualStatus};
use crate::world_expansion::{ResidualClass,ExpansionCandidate,select_for_proof_residual};
use crate::world_expansion_step::ResidualRouting;

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct ModalAcquisitionTarget {
    pub context_ref:String,
    pub source_or_object_ref:String,
    pub discovery_parent_ref:String,
}

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct ModalFrontierProjection {
    pub frontier:ProofFrontier,
    pub routes:Vec<ResidualRouting>,
    pub targets:BTreeMap<String,ModalAcquisitionTarget>,
    pub unbound_contexts:Vec<String>,
    pub candidate_consumer_closed:bool,
}

#[derive(Debug,Clone,PartialEq,Eq)]
pub enum ModalFrontierError { InvalidReceipt, InvalidTarget, DuplicateTarget }

fn key(r:&ModalCandidateReceipt,consumer:&str,context:&str)->String {
    let mut h=Sha256::new();
    for v in [consumer,&r.scope.claim_ref,&r.scope.logical_negation_ref,&r.scope.scope_ref,
        &r.scope.accessibility_ref,&r.scope.snapshot_ref,&r.domain_receipt_ref,context] {
        h.update((v.len() as u64).to_be_bytes()); h.update(v.as_bytes());
    }
    format!("modal-gap:sha256:{:x}",h.finalize())
}

pub fn modal_frontier(
    receipt:&ModalCandidateReceipt, consumer_ref:&str, frontier_ref:&str,
    targets:&[ModalAcquisitionTarget], salience:u64,
)->Result<ModalFrontierProjection,ModalFrontierError> {
    if !receipt.candidate_only || receipt.semantic_promotion || consumer_ref.trim().is_empty()
        || frontier_ref.trim().is_empty() {return Err(ModalFrontierError::InvalidReceipt);}
    // Public receipt fields are not trusted blindly. Re-evaluate using the owner.
    let checked=sensiblaw_core::modal_consumer::evaluate_modal_candidates(
        &receipt.scope,&receipt.declared_contexts,&receipt.domain_receipt_ref,
        receipt.valuations.values().cloned()).map_err(|_|ModalFrontierError::InvalidReceipt)?;
    if &checked!=receipt {return Err(ModalFrontierError::InvalidReceipt);}
    let mut indexed=BTreeMap::new();
    for t in targets {
        if !receipt.declared_contexts.contains(&t.context_ref)
            || t.source_or_object_ref.trim().is_empty() || t.discovery_parent_ref.trim().is_empty() {
            return Err(ModalFrontierError::InvalidTarget);
        }
        if indexed.insert(t.context_ref.as_str(),t).is_some(){return Err(ModalFrontierError::DuplicateTarget);}
    }
    let mut residuals=Vec::new(); let mut routes=Vec::new();
    let mut bound=BTreeMap::new(); let mut unbound=Vec::new();
    if let ModalCandidateOutcome::Undetermined{missing_contexts}= &receipt.outcome {
        for context in missing_contexts {
            let residual_ref=key(receipt,consumer_ref,context);
            let mut dependencies=vec![receipt.scope.snapshot_ref.clone(),receipt.scope.scope_ref.clone(),
                receipt.scope.logical_negation_ref.clone(),receipt.scope.accessibility_ref.clone(),
                receipt.domain_receipt_ref.clone(),context.clone()];
            let status=if let Some(t)=indexed.get(context.as_str()) {
                dependencies.push(t.source_or_object_ref.clone());
                dependencies.push(t.discovery_parent_ref.clone());
                bound.insert(residual_ref.clone(),(**t).clone());
                routes.push(ResidualRouting {residual_ref:residual_ref.clone(),
                    residual_class:ResidualClass::Context,
                    routing_reason_ref:"modal:missing-qualified-context".into()});
                ResidualStatus::Open
            } else {unbound.push(context.clone());ResidualStatus::Underidentified};
            residuals.push(ProofResidual {residual_ref,proposition_ref:receipt.scope.claim_ref.clone(),
                producer_class_ref:"producer:modal-context-qualification".into(),jurisdiction_ref:None,
                authority_requirement_ref:None,salience,dependency_refs:dependencies,status});
        }
    }
    Ok(ModalFrontierProjection {frontier:ProofFrontier {consumer_ref:consumer_ref.into(),
        frontier_ref:frontier_ref.into(),residuals,satisfied_payment_refs:vec![],
        contested_coordinate_refs:vec![],authority_blocked_refs:vec![],
        authority:"experimental_candidate_only"},routes,targets:bound,unbound_contexts:unbound,
        candidate_consumer_closed:!matches!(&receipt.outcome,ModalCandidateOutcome::Undetermined{..})})
}

// Reuse the existing selector. Only a candidate for the exact target/parent
// may compete; discovery of a related object can be admitted separately by
// the world expansion owner but does not itself pay the valuation gap.
pub fn select_modal_candidate<'a>(p:&ModalFrontierProjection,residual_ref:&str,
    candidates:&'a [ExpansionCandidate],minimum:u64)->Option<&'a ExpansionCandidate>{
    let target=p.targets.get(residual_ref)?;
    let residual=p.frontier.open_residuals().find(|r|r.residual_ref==residual_ref)?;
    // Select on cloned eligible values, then return the original by index.
    let eligible:Vec<_>=candidates.iter().enumerate().filter(|(_,c)|
        c.object_ref==target.source_or_object_ref && c.discovery_parent_ref==target.discovery_parent_ref
        && c.triggering_residual_ref==residual_ref).collect();
    let copies:Vec<_>=eligible.iter().map(|(_,c)|(**c).clone()).collect();
    let selected=select_for_proof_residual(residual,ResidualClass::Context,&copies,minimum)?;
    let index=copies.iter().position(|c|c==selected)?;
    Some(eligible[index].1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use sensiblaw_core::canonical_evidence::{EvidenceObservation,EvidenceSpan};
    use sensiblaw_core::modal_consumer::{ModalScope,ContextValuation,evaluate_modal_candidates,modal_auxiliary_readout};
    fn scope()->ModalScope{ModalScope{claim_ref:"p".into(),logical_negation_ref:"not-p".into(),
        scope_ref:"scope".into(),accessibility_ref:"R".into(),snapshot_ref:"s1".into()}}
    fn row(k:&str,p:bool,n:bool)->ContextValuation{ContextValuation{scope:scope(),context_ref:k.into(),
        supports:p,countersupports:n,qualification_ref:format!("q:{k}"),observations:vec![
        EvidenceObservation{observation_ref:format!("obs:{k}"),source_revision_ref:"rev".into(),
        span:EvidenceSpan::text("rev",format!("span:{k}"),0,1).unwrap(),predicate_ref:"p".into(),
        value_ref:"candidate".into(),candidate_only:true,creates_semantic_authority:false,
        applicability_promoted:false,claim_truth_promoted:false}]}}
    #[test]
    fn consumer_closure_retains_world_gap(){
        let domain:BTreeSet<String>=["a","b","c"].into_iter().map(String::from).collect();
        let first=evaluate_modal_candidates(&scope(),&domain,"domain",[row("a",true,false)]).unwrap();
        let target=ModalAcquisitionTarget{context_ref:"b".into(),source_or_object_ref:"Rice".into(),discovery_parent_ref:"Bush".into()};
        let p=modal_frontier(&first,"modal:p","f1",&[target],1).unwrap();
        assert_eq!(p.frontier.open_residuals().count(),1);
        assert_eq!(p.unbound_contexts,vec![String::from("c")]);
        assert!(!p.candidate_consumer_closed);
        let next=evaluate_modal_candidates(&scope(),&domain,"domain",[row("a",true,false),row("b",false,true)]).unwrap();
        let p2=modal_frontier(&next,"modal:p","f2",&[],1).unwrap();
        assert!(p2.candidate_consumer_closed);
        assert!(p2.frontier.residuals.is_empty());
        assert!(p2.frontier.satisfied_payment_refs.is_empty());
        let aux=modal_auxiliary_readout(&next).unwrap();
        assert_eq!(aux.valuation_mask,3);
        assert_eq!(aux.missing_contexts,vec![String::from("c")]);
        assert!(!aux.semantic_promotion);
    }
}
