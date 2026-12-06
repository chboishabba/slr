//! Thin native JSON transport: SLR owns evaluation and review semantics.
use serde::Deserialize;
use serde_json::json;
use std::{collections::BTreeSet,path::Path};
use sensiblaw_core::modal_consumer::{ModalScope,ModalCandidateOutcome,modal_auxiliary_readout};
use sensiblaw_pg_source_store::modal_world::{ModalContextBinding,ModalStatementBinding,read_persisted_modal_candidates,prepare_modal_context_review};
use sensiblaw_proof_search_loop::modal_frontier::{modal_frontier,ModalAcquisitionTarget};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scope{claim_ref:String,logical_negation_ref:String,scope_ref:String,accessibility_ref:String,snapshot_ref:String}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Evidence{statement_ref:String,observation_ref:String,source_revision_ref:String,exact_span_ref:String}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding{context_ref:String,supports:bool,countersupports:bool,evidence:Vec<Evidence>}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Target{context_ref:String,source_or_object_ref:String,discovery_parent_ref:String}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request{schema:String,scope:Scope,declared_contexts:Vec<String>,domain_receipt_ref:String,
    bindings:Vec<Binding>,consumer_ref:String,frontier_ref:String,targets:Vec<Target>,salience:u64}
pub fn run(path:&Path,prepare:bool)->Result<(),String>{
    let request:Request=serde_json::from_slice(&std::fs::read(path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    if request.schema!="slr.indexed-modal-request.v1"{return Err("unsupported modal request".into());}
    let s=request.scope;
    let scope=ModalScope{claim_ref:s.claim_ref,logical_negation_ref:s.logical_negation_ref,
        scope_ref:s.scope_ref,accessibility_ref:s.accessibility_ref,snapshot_ref:s.snapshot_ref};
    let count=request.declared_contexts.len();
    let domain:BTreeSet<_>=request.declared_contexts.into_iter().collect();
    if count!=domain.len(){return Err("duplicate declared contexts".into());}
    let bindings:Vec<_>=request.bindings.into_iter().map(|b|ModalContextBinding{context_ref:b.context_ref,
        supports:b.supports,countersupports:b.countersupports,evidence:b.evidence.into_iter().map(|e|
            ModalStatementBinding{statement_ref:e.statement_ref,observation_ref:e.observation_ref,
                source_revision_ref:e.source_revision_ref,exact_span_ref:e.exact_span_ref}).collect()}).collect();
    let targets:Vec<_>=request.targets.into_iter().map(|t|ModalAcquisitionTarget{
        context_ref:t.context_ref,source_or_object_ref:t.source_or_object_ref,discovery_parent_ref:t.discovery_parent_ref}).collect();
    let config=sensiblaw_pg_source_store::load_database_config(None).map_err(|e|e.to_string())?;
    if prepare {
        let mut seen=BTreeSet::new();
        if bindings.iter().any(|b|!domain.contains(&b.context_ref)||!seen.insert(&b.context_ref)){
            return Err("invalid review context domain".into());
        }
        let mut items=Vec::new();
        for b in &bindings {
            let i=prepare_modal_context_review(&config,&scope,b,&request.consumer_ref).map_err(|e|e.to_string())?;
            items.push(json!({"review_item_ref":i.review_item_ref,"semantic_ref":i.semantic_ref}));
        }
        println!("{}",json!({"schema":"slr.indexed-modal-review-queue.v1","items":items,"candidate_only":true,"semantic_promotion":false}));
        return Ok(());
    }
    let read=read_persisted_modal_candidates(&config,&scope,&domain,&request.domain_receipt_ref,&bindings).map_err(|e|e.to_string())?;
    let p=modal_frontier(&read.receipt,&request.consumer_ref,&request.frontier_ref,&targets,request.salience).map_err(|e|format!("{e:?}"))?;
    let aux=modal_auxiliary_readout(&read.receipt).map_err(|e|format!("{e:?}"))?;
    let outcome=match &read.receipt.outcome{
        ModalCandidateOutcome::Diverse{first,second}=>json!({"kind":"diverse","first":first,"second":second}),
        ModalCandidateOutcome::Undetermined{missing_contexts}=>json!({"kind":"undetermined","missing_contexts":missing_contexts}),
        ModalCandidateOutcome::UniformOnDeclaredDomain{valuation_bit}=>json!({"kind":"uniform_on_declared_domain","valuation_bit":valuation_bit}),
        ModalCandidateOutcome::EmptyDeclaredDomain=>json!({"kind":"empty_declared_domain"}),
    };
    let residuals:Vec<_>=p.frontier.residuals.iter().map(|r|json!({"residual_ref":r.residual_ref,
        "proposition_ref":r.proposition_ref,"producer_class_ref":r.producer_class_ref,
        "status":format!("{:?}",r.status),"dependency_refs":r.dependency_refs,"salience":r.salience})).collect();
    let valuations:Vec<_>=read.receipt.valuations.values().map(|v|json!({"context_ref":v.context_ref,
        "supports":v.supports,"countersupports":v.countersupports,"qualification_ref":v.qualification_ref,
        "observations":v.observations.iter().map(|o|json!({"observation_ref":o.observation_ref,
            "source_revision_ref":o.source_revision_ref,"span_ref":o.span.span_ref})).collect::<Vec<_>>()})).collect();
    println!("{}",json!({"schema":"slr.indexed-modal-receipt.v1","candidate_only":true,
        "semantic_promotion":false,"consumer_ref":request.consumer_ref,"frontier_ref":request.frontier_ref,
        "claim_ref":scope.claim_ref,"logical_negation_ref":scope.logical_negation_ref,"scope_ref":scope.scope_ref,
        "accessibility_ref":scope.accessibility_ref,"snapshot_ref":scope.snapshot_ref,
        "domain_receipt_ref":request.domain_receipt_ref,"outcome":outcome,"valuations":valuations,
        "review_command_refs":read.review_command_refs,"unresolved_bindings":read.unresolved_bindings,
        "residuals":residuals,"unbound_contexts":p.unbound_contexts,
        "auxiliary":{"valuation_mask":aux.valuation_mask,"observed_contexts":aux.observed_contexts,
            "declared_contexts":aux.declared_contexts,"missing_contexts":aux.missing_contexts,
            "candidate_consumer_closed":aux.candidate_consumer_closed,"semantic_promotion":false}}));
    Ok(())
}
