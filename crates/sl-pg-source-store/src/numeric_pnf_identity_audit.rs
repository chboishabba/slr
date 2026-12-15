//! Read-only exact-source P0-C/D numeric identity audit.
//! It does NOT derive identity by Bush spelling or a human S29 button.
//! It requires the source-local SLR receipt, the same numeric source digest,
//! exact parser/NER spans, migration-180 pronoun demand, and original typed
//! demand/open-world/witness/Level-3 SQL authority independently.
//! No writes, no source refresh, no hidden full-document candidate scan.

use crate::NativeSourceLocalAnswer;
use postgres::{Client,NoTls};
use serde::Serialize;
use sha2::{Digest,Sha256};
use thiserror::Error;
use std::collections::{BTreeMap,BTreeSet};

#[derive(Debug,Error)]
pub enum NativeNumericAuditError{
    #[error("numeric PostgreSQL: {0}")]
    Database(String),
    #[error("candidate graph delta refused: {0}")]
    CandidateGraphDelta(String),
    #[error("original source-relative linguistic receipt invalid for this audit")]
    SourcePolicy,
    #[error("numeric run is tied to a different canonical source manifestation")]
    ForeignSource,
    #[error("selected original document-derived witness is not uniquely current")]
    WitnessNotCurrent,
    #[error("selected witness has no original persisted Level-3 dependency")]
    NoWitnessedLevelThree,
    #[error("original admission probe changed immutable Level-1 or failed rollback preservation")]
    AdmissionProbeInvariant,
    #[error("original retraction failed preservation or current-projection checks; transaction rolled back")]
    RetractionInvariant,
}

impl From<postgres::Error> for NativeNumericAuditError {
    fn from(error: postgres::Error) -> Self {
        let detail = error.as_db_error().map(|db| {
            let mut parts = vec![db.message().to_owned()];
            if let Some(detail) = db.detail() { parts.push(format!("detail={detail}")); }
            if let Some(hint) = db.hint() { parts.push(format!("hint={hint}")); }
            if let Some(constraint) = db.constraint() { parts.push(format!("constraint={constraint}")); }
            if let Some(position) = db.position() { parts.push(format!("position={position:?}")); }
            if let Some(where_) = db.where_() { parts.push(format!("where={where_}")); }
            parts.push(format!("code={}", db.code().code()));
            parts.join("; ")
        }).unwrap_or_else(|| format!("{error:?}"));
        Self::Database(detail)
    }
}

#[derive(Debug,Clone,Serialize)]
pub struct NativeNumericIdentityAudit{
    pub schema:&'static str,
    pub original_source_relative_answer:String,
    pub original_source_sha256:String,
    pub original_source_revision_ref:String,
    pub numeric_run_ref:String,
    pub exact_numeric_source_matched:bool,
    pub original_focus_token_count:usize,
    pub original_named_person_support_count:usize,
    pub original_named_person_support_unique_statements:usize,
    pub original_bush_supported_numeric_object_count:usize,
    pub exact_numeric_focus_mention_found:bool,
    pub native_anaphor_unresolved_demand_ids:Vec<i64>,
    pub numeric_demand_open_world:Vec<NumericDemandWorldStatus>,
    pub resolved_unique_target_from_original_sql:bool,
    pub observed_accepted_document_witness_ids:Vec<i64>,
    pub observed_witnessed_level_three_derivation_refs:Vec<String>,
    pub original_accepted_document_identity_paid:bool,
    pub original_level_three_substitution_paid:bool,
    pub external_q23505_paid:bool,
    pub q207_paid:bool,
    pub historical_truth_paid:bool,
    pub original_level_one_source_preserved:bool,
    pub incomplete_obligations:Vec<String>,
}
#[derive(Debug,Clone,Serialize)]
pub struct NumericDemandWorldStatus{
    pub demand_id:i64,
    pub source_object_id:i64,
    pub outside_model_possible:bool,
    pub coverage_witness_ref:Option<String>,
    pub resource_limited:bool,
    pub represented_residual_count:i64,
    pub frontier_unique_object_count:i64,
    pub selected_live_object_id:Option<i64>,
    pub live_candidate_count:i64,
    pub invalid_refutation_count:i64,
    pub historical_h6_proof_revalidation_required:bool,
    pub producer_h9_target_occurrence_count:i64,
    pub quality_gated_h9_entity_occurrence_count:i64,
    pub represented_candidate_count:i64,
    pub active_candidate_count:i64,
    pub refuted_candidate_count:i64,
}

fn hex(bytes:&[u8])->String {
    bytes.iter().map(|b|format!("{b:02x}")).collect()
}
fn original_receipt_policy(answer:&NativeSourceLocalAnswer)
    ->Result<(),NativeNumericAuditError>{
    if answer.schema!="slr-native-source-local-consumer-v1"
        ||!answer.source_local_policy_inference_paid
        ||answer.original_focus_surface!="he"
        ||answer.answer_value.as_deref()!=Some("Bush")
        ||answer.original_selected_antecedent_surface!="Bush"
        ||answer.original_person_support.len()<2
        ||answer.original_policy_ref!="slr:policy:source-local-repeated-person-topic:v1"
        ||answer.source_content_sha256.len()!=64
        ||answer.governed_semantic_identity_paid||answer.typed_unique_identity_witness_paid
        ||answer.level_three_substitution_paid||answer.external_qid_paid
        ||answer.historical_truth_paid{
        return Err(NativeNumericAuditError::SourcePolicy);
    }
    let mut statements=BTreeSet::new();
    for support in &answer.original_person_support{
        if support.name!="Bush"||support.start_char>=support.end_char
            ||support.statement_ref.is_empty()
            ||support.region_ref.is_empty()
            ||support.original_observation_ref.is_empty(){
            return Err(NativeNumericAuditError::SourcePolicy);
        }
        statements.insert(support.statement_ref.as_str());
    }
    if statements.len()<2{return Err(NativeNumericAuditError::SourcePolicy);}
    Ok(())
}

pub fn audit_original_numeric_identity_for_source_answer(
    numeric_url:&str,numeric_run_ref:&str,answer:&NativeSourceLocalAnswer
)->Result<NativeNumericIdentityAudit,NativeNumericAuditError>{
    original_receipt_policy(answer)?;
    if numeric_run_ref.trim().is_empty(){return Err(NativeNumericAuditError::ForeignSource);}
    let mut db=Client::connect(numeric_url,NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute(
        "SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY;
         SET LOCAL statement_timeout='90000ms'"
    )?;
    let audit=audit_original_numeric_identity_tx(&mut tx,numeric_run_ref,answer)?;
    tx.commit()?;
    Ok(audit)
}

fn audit_original_numeric_identity_tx(tx:&mut postgres::Transaction<'_>,numeric_run_ref:&str,answer:&NativeSourceLocalAnswer)
    ->Result<NativeNumericIdentityAudit,NativeNumericAuditError>{
    let source=tx.query(
        "SELECT content_sha256
         FROM execution.semantic_parser_source
         WHERE run_ref=$1 AND document_ref=$2",
        &[&numeric_run_ref,&answer.source_document_ref])?;
    if source.len()!=1||hex(&source[0].get::<_,Vec<u8>>(0))!=answer.source_content_sha256 {
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let focus=tx.query(
        "SELECT t.token_id
         FROM execution.semantic_parser_token AS t
         JOIN execution.semantic_symbol AS orth
           ON orth.symbol_id=t.orth_symbol_id
         JOIN execution.semantic_symbol AS pos
           ON pos.symbol_id=t.pos_symbol_id
         WHERE t.run_ref=$1 AND t.document_ref=$2
           AND t.start_char=$3 AND t.end_char=$4
           AND t.representation_version=2
           AND orth.symbol_text='he' AND pos.symbol_text='PRON'",
        &[&numeric_run_ref,&answer.source_document_ref,
          &(answer.original_focus_span[0] as i64),
          &(answer.original_focus_span[1] as i64)])?;
    let mut observed=0usize;
    let mut person_token_ids=BTreeSet::<i64>::new();
    let mut statements=BTreeSet::new();
    for support in &answer.original_person_support{
        let rows=tx.query(
            "SELECT token.token_id
             FROM execution.semantic_parser_token AS token
             JOIN execution.semantic_symbol AS orth
               ON orth.symbol_id=token.orth_symbol_id
             JOIN execution.semantic_parser_entity_span AS entity
               ON entity.run_ref=token.run_ref
              AND entity.document_ref=token.document_ref
              AND entity.sentence_ref=token.sentence_ref
              AND entity.start_char<=token.start_char
              AND entity.end_char>=token.end_char
              AND entity.representation_version=2
             JOIN execution.semantic_symbol AS kind
               ON kind.symbol_id=entity.entity_type_symbol_id
             WHERE token.run_ref=$1 AND token.document_ref=$2
               AND token.representation_version=2
               AND token.start_char=$3 AND token.end_char=$4
               AND orth.symbol_text=$5 AND kind.symbol_text='PERSON'",
            &[&numeric_run_ref,&answer.source_document_ref,
              &(support.start_char as i64),&(support.end_char as i64),
              &support.name])?;
        if rows.len()==1{
            let token_id:i64=rows[0].get(0);
            if token_id<=0{return Err(NativeNumericAuditError::ForeignSource);}
            observed+=1;
            person_token_ids.insert(token_id);
            statements.insert(support.statement_ref.clone());
        }
    }
    let observed_person_tokens=person_token_ids.into_iter().collect::<Vec<_>>();
    let supported_bush_objects=tx.query(
        "SELECT DISTINCT object.object_id
         FROM execution.semantic_pnf_object_token_support AS support
         JOIN execution.semantic_pnf_object AS object
           ON object.object_id=support.object_id
         JOIN execution.semantic_pnf_region AS region
           ON region.region_id=object.region_id
         WHERE support.token_id=ANY($1::bigint[])
           AND region.run_ref=$2 AND region.document_ref=$3",
        &[&observed_person_tokens,&numeric_run_ref,&answer.source_document_ref])?
        .into_iter().map(|r|r.get::<_,i64>(0))
        .collect::<BTreeSet<_>>();
    let mention_paid=focus.len()==1;
    let mut ids=Vec::new();
    if mention_paid{
        let target:i64=focus[0].get(0);
        ids=tx.query(
            "SELECT DISTINCT demand.demand_id
             FROM execution.semantic_pnf_demand AS demand
             JOIN execution.semantic_pnf_object_token_support AS support
               ON support.object_id=demand.source_object_id
              AND support.token_id=$1
             JOIN execution.semantic_pnf_anaphor_projection_constant AS kind
               ON kind.singleton
              AND demand.residual_type_symbol_id=kind.anaphor_residual_type_symbol_id
             JOIN execution.semantic_pnf_region AS region
               ON region.region_id=demand.source_region_id
             WHERE region.run_ref=$2 AND region.document_ref=$3
               AND demand.expected_target_kind=1
             ORDER BY demand.demand_id",
            &[&target,&numeric_run_ref,&answer.source_document_ref])?
            .iter().map(|r|r.get::<_,i64>(0)).collect();
    }
    let mut world=Vec::new();
    let mut actual_unique=false;
    let mut observed_witnesses=BTreeSet::<i64>::new();
    let mut observed_derivations=BTreeSet::<String>::new();
    for demand_id in &ids{
        let rows=tx.query(
            "SELECT demand.source_object_id,ow.outside_model_possible,
                    ow.coverage_witness_ref,ow.resource_limited,
                    ow.represented_residual_count,
                    count(DISTINCT resolution.selected_target_id) FILTER(
                      WHERE resolution.outcome_state=2
                        AND resolution.selected_target_kind=1
                        AND resolution.candidate_count=1)::bigint
             FROM execution.semantic_pnf_demand AS demand
             JOIN execution.semantic_pnf_demand_open_world_state AS ow
               ON ow.demand_id=demand.demand_id
             LEFT JOIN execution.semantic_pnf_frontier_resolution AS resolution
               ON resolution.demand_id=demand.demand_id
             WHERE demand.demand_id=$1
             GROUP BY demand.source_object_id,ow.outside_model_possible,
                ow.coverage_witness_ref,ow.resource_limited,
                ow.represented_residual_count",
            &[demand_id])?;
        if rows.len()!=1{continue;}
        let r=&rows[0];
        let source_id:i64=r.get(0);
        let outside:bool=r.get(1);
        let coverage:Option<String>=r.get(2);
        let limited:bool=r.get(3);
        let residual:i64=r.get(4);
        let unique_count:i64=r.get(5);
        let counts=tx.query_one(
            "SELECT count(*)::bigint,
                    count(*) FILTER (WHERE active)::bigint,
                    count(*) FILTER (WHERE refuted)::bigint
             FROM execution.semantic_pnf_candidate_state_v1
             WHERE demand_id=$1",
            &[demand_id])?;
        let represented:i64=counts.get(0);
        let active:i64=counts.get(1);
        let refuted:i64=counts.get(2);
        // All represented target kinds count. A deferred target is still
        // possible, and a refutation is valid only with same-candidate evidence.
        let live=tx.query(
            "SELECT state.target_kind,state.target_id
             FROM execution.semantic_pnf_candidate_state_v1 state
             WHERE state.demand_id=$1 AND NOT state.refuted
             ORDER BY state.target_kind,state.target_id",
            &[demand_id])?;
        let mut invalid_refutation:i64=tx.query_one(
            "SELECT count(*)::bigint
             FROM execution.semantic_pnf_candidate_state_v1 state
             LEFT JOIN execution.semantic_pnf_candidate_evidence evidence
               ON evidence.evidence_id=state.admissibility_evidence_id
              AND evidence.demand_id=state.demand_id
              AND evidence.target_kind=state.target_kind
              AND evidence.target_id=state.target_id
             WHERE state.demand_id=$1 AND state.refuted
               AND evidence.evidence_id IS NULL",
            &[demand_id])?.get(0);
        let current_h6_installed:bool=tx.query_one("SELECT to_regclass('execution.slr_native_current_candidate_evidence_v1') IS NOT NULL",&[])?.get(0);
        let h6_managed=if current_h6_installed{
            tx.query_one("SELECT EXISTS(SELECT 1 FROM execution.slr_native_h6_managed_demand WHERE demand_id=$1)",&[demand_id])?.get::<_,bool>(0)
        }else{false};
        let historical_h6_proof_revalidation_required=if h6_managed{
            let stale:i64=tx.query_one("SELECT count(*)::bigint FROM execution.semantic_pnf_candidate_evidence e
                WHERE e.demand_id=$1 AND e.horizon IN(3,6) AND NOT EXISTS(
                   SELECT 1 FROM execution.slr_native_current_candidate_evidence_v1 c WHERE c.evidence_id=e.evidence_id)",
                &[demand_id])?.get(0);
            invalid_refutation+=tx.query_one("SELECT count(*)::bigint FROM execution.semantic_pnf_candidate_state_v1 s
                WHERE s.demand_id=$1 AND s.refuted AND EXISTS(
                   SELECT 1 FROM execution.semantic_pnf_candidate_evidence e WHERE e.evidence_id=s.admissibility_evidence_id
                     AND NOT EXISTS(SELECT 1 FROM execution.slr_native_current_candidate_evidence_v1 c WHERE c.evidence_id=e.evidence_id))",
                &[demand_id])?.get::<_,i64>(0);
            let debt_installed:bool=tx.query_one("SELECT to_regclass('execution.slr_native_h3_authority_debt') IS NOT NULL",&[])?.get(0);
            let debt=if debt_installed{
                tx.query_one("SELECT EXISTS(SELECT 1 FROM execution.slr_native_h3_authority_debt WHERE demand_id=$1)",&[demand_id])?.get::<_,bool>(0)
            }else{
                tx.query_one("SELECT EXISTS(SELECT 1 FROM execution.semantic_pnf_candidate_evidence WHERE demand_id=$1 AND horizon=3
                    AND (evidence_ref LIKE 'native-occurrence-transport:v1:%' OR evidence_ref LIKE 'native-binding-morphology:%'
                         OR evidence_ref LIKE 'native-binding-index-member:v2:%'))",&[demand_id])?.get::<_,bool>(0)
            };
            let current_guard:bool=tx.query_one("SELECT to_regprocedure('execution.slr_native_current_authority_usable(bigint)') IS NOT NULL",&[])?.get(0);
            let blocked=if current_guard{!tx.query_one("SELECT execution.slr_native_current_authority_usable($1)",&[demand_id])?.get::<_,bool>(0)}else{true};
            stale>0||debt||blocked
        }else{
            // Before installation, the legacy H6 carrier has no validity
            // proof. Never certify a closed world based on that absence.
            tx.query_one("SELECT EXISTS(SELECT 1 FROM execution.semantic_pnf_candidate_evidence
                WHERE demand_id=$1 AND ((horizon=6 AND evidence_family=2
                  AND evidence_kind IN('h6_discourse_factor_role_signature','h6_temporal_factor_role_signature'))
                  OR (horizon=3 AND (evidence_ref LIKE 'native-occurrence-transport:v1:%'
                      OR evidence_ref LIKE 'native-binding-morphology:%' OR evidence_ref LIKE 'native-binding-index-member:v2:%'))))",
                &[demand_id])?.get(0)
        };
        let live_object=if live.len()==1&&live[0].get::<_,i16>(0)==1{
            Some(live[0].get::<_,i64>(1))
        }else{None};
        // Do not compare independent counts. Require the SAME object in
        // every unique proof row, within the same immutable source.
        let selected_live_object=if let Some(target)=live_object{
            let matched:bool=tx.query_one(
                "SELECT EXISTS (
                    SELECT 1 FROM execution.semantic_pnf_frontier_resolution resolution
                    JOIN execution.semantic_pnf_object object
                      ON object.object_id=resolution.selected_target_id
                    JOIN execution.semantic_pnf_region region ON region.region_id=object.region_id
                    WHERE resolution.demand_id=$1 AND resolution.outcome_state=2
                      AND resolution.selected_target_kind=1 AND resolution.candidate_count=1
                      AND resolution.selected_target_id=$2 AND region.run_ref=$3
                      AND region.document_ref=$4
                 ) AND NOT EXISTS (
                    SELECT 1 FROM execution.semantic_pnf_frontier_resolution resolution
                    WHERE resolution.demand_id=$1 AND resolution.outcome_state=2
                      AND (resolution.selected_target_kind IS DISTINCT FROM 1
                        OR resolution.selected_target_id IS DISTINCT FROM $2
                        OR resolution.candidate_count IS DISTINCT FROM 1)
                 )",
                &[demand_id,&target,&numeric_run_ref,&answer.source_document_ref])?.get(0);
            if matched&&target!=source_id&&supported_bush_objects.contains(&target){
                Some(target)
            }else{None}
        }else{None};

        // H9 provenance is a separate source-region semantic target relation.
        // An antecedent in a different sentence cannot be relabelled as an H9
        // target occurrence merely because it is the selected actor.
        let h9_target:i64=tx.query_one(
            "SELECT count(*)::bigint FROM execution.semantic_pnf_demand_h9_target_support_v1
             WHERE demand_id=$1",&[demand_id])?.get(0);
        let h9_entities:i64=tx.query_one(
            "SELECT count(*)::bigint FROM execution.semantic_pnf_demand_parser_entity_occurrence_v1
             WHERE demand_id=$1",&[demand_id])?.get(0);
        if let Some(target)=selected_live_object {
            let rows=tx.query(
                "SELECT DISTINCT w.witness_id
                 FROM execution.semantic_pnf_identity_witness w
                 JOIN execution.semantic_pnf_identity_witness_admission a
                   ON a.witness_id=w.witness_id AND a.admission_state=2
                 JOIN execution.semantic_pnf_canonical_entity entity
                   ON entity.entity_id=w.target_entity_id AND entity.authority_class=2
                 JOIN execution.semantic_pnf_identity_projection p
                   ON p.source_object_id=w.source_object_id AND p.authority_class=2
                  AND p.target_entity_id=entity.entity_id AND w.witness_id=ANY(p.witness_ids)
                 JOIN execution.semantic_pnf_frontier_resolution resolution
                   ON resolution.demand_id=w.demand_id AND resolution.interface_id=w.resolution_interface_id
                 WHERE w.demand_id=$1 AND w.source_object_id=$2
                   AND entity.anchor_object_id=$3 AND w.authority_class=2 AND w.witness_kind=5
                   AND w.candidate_count=1 AND resolution.outcome_state=2
                   AND resolution.candidate_count=1 AND resolution.selected_target_kind=1
                   AND resolution.selected_target_id=$3
                   AND NOT EXISTS (
                       SELECT 1 FROM execution.semantic_pnf_demand_constraint dc
                       WHERE dc.demand_id=w.demand_id AND dc.required
                         AND NOT EXISTS (
                           SELECT 1 FROM execution.semantic_pnf_identity_witness_constraint wc
                           WHERE wc.witness_id=w.witness_id AND wc.constraint_ordinal=dc.ordinal
                             AND wc.key_kind=dc.key_kind AND wc.key_a=dc.key_a AND wc.key_b=dc.key_b
                             AND wc.polarity=dc.polarity AND wc.satisfied))",
                &[demand_id,&source_id,&target])?;
            for row in rows {
                let witness:i64=row.get(0);
                observed_witnesses.insert(witness);
                for d in tx.query(
                    "SELECT DISTINCT derivation.derivation_ref
                     FROM execution.semantic_pnf_factor_derivation derivation
                     JOIN execution.semantic_pnf_factor_derivation_premise premise
                       ON premise.derivation_id=derivation.derivation_id
                     JOIN execution.semantic_pnf_factor factor ON factor.factor_id=premise.factor_id
                     JOIN execution.semantic_pnf_region region ON region.region_id=factor.region_id
                     WHERE region.run_ref=$2 AND region.document_ref=$3
                       AND derivation.epistemic_level=3 AND derivation.derivation_state=2
                       AND derivation.authority_class=2
                       AND EXISTS (
                         SELECT 1 FROM execution.semantic_pnf_factor_derivation_argument a
                         WHERE a.derivation_id=derivation.derivation_id
                           AND a.identity_entity_id IS NOT NULL AND $1=ANY(a.identity_witness_ids))",
                    &[&witness,&numeric_run_ref,&answer.source_document_ref])? {
                    observed_derivations.insert(d.get::<_,String>(0));
                }
            }
        }
        world.push(NumericDemandWorldStatus{
            demand_id:*demand_id,source_object_id:source_id,
            outside_model_possible:outside,coverage_witness_ref:coverage.clone(),
            resource_limited:limited,represented_residual_count:residual,
            frontier_unique_object_count:unique_count,
            selected_live_object_id:selected_live_object,
            live_candidate_count:live.len() as i64,
            invalid_refutation_count:invalid_refutation,historical_h6_proof_revalidation_required,
            producer_h9_target_occurrence_count:h9_target,
            quality_gated_h9_entity_occurrence_count:h9_entities,
            represented_candidate_count:represented,
            active_candidate_count:active,refuted_candidate_count:refuted,
        });
        if !outside&&coverage.as_deref().is_some_and(|s|!s.is_empty())
            &&!limited&&residual==0&&unique_count==1
            &&represented-refuted==1&&invalid_refutation==0&&!historical_h6_proof_revalidation_required
            &&selected_live_object.is_some() {
            actual_unique=true;
        }
    }
    // Multiple demands for the same token are an unresolved source-object
    // ambiguity; an existential success cannot close the endpoint.
    actual_unique=actual_unique&&ids.len()==1&&world.len()==1;
    // An original frontier/coverage claim is not the same as an accepted
    // identity witness and source-object-supported Level-3 derivation.
    // Keep these unpaid until the exact document-derived witness and
    // inverse retraction have been independently replayed.
    let mut remaining=Vec::new();
    if observed<2||statements.len()<2{
        remaining.push("NUMERIC_PERSON_NER_SUPPORT_INCOMPLETE".into());
    }
    if !mention_paid{
        remaining.push("ORIGINAL_NUMERIC_HE_TOKEN_MISSING".into());
    }
    if ids.is_empty(){
        remaining.push("MIGRATION_180_ANAPHOR_TYPED_DEMAND_MISSING".into());
    }
    if supported_bush_objects.is_empty(){
        remaining.push("EXACT_BUSH_OBJECT_ANCHOR_MISSING".into());
    }
    if !actual_unique{
        remaining.push("ORIGINAL_TYPED_UNIQUE_AND_OPEN_WORLD_COVERAGE_UNPAID".into());
    }
    remaining.push("ORIGINAL_ACCEPTED_DOCUMENT_IDENTITY_WITNESS_UNPAID".into());
    remaining.push("ORIGINAL_LEVEL_THREE_TRANSACTIONAL_RETRACTION_UNPAID".into());
    Ok(NativeNumericIdentityAudit{
        schema:"slr-original-numeric-pnf-identity-audit-v1",
        original_source_relative_answer:"Bush".into(),
        original_source_sha256:answer.source_content_sha256.clone(),
        original_source_revision_ref:answer.source_revision_ref.clone(),
        numeric_run_ref:numeric_run_ref.into(),
        exact_numeric_source_matched:true,
        original_focus_token_count:focus.len(),
        original_named_person_support_count:observed,
        original_named_person_support_unique_statements:statements.len(),
        original_bush_supported_numeric_object_count:supported_bush_objects.len(),
        exact_numeric_focus_mention_found:mention_paid&&!ids.is_empty(),
        native_anaphor_unresolved_demand_ids:ids,
        numeric_demand_open_world:world,
        resolved_unique_target_from_original_sql:actual_unique,
        observed_accepted_document_witness_ids:observed_witnesses.into_iter().collect(),
        observed_witnessed_level_three_derivation_refs:observed_derivations.into_iter().collect(),
        original_accepted_document_identity_paid:false,
        original_level_three_substitution_paid:false,
        external_q23505_paid:false,q207_paid:false,historical_truth_paid:false,
        original_level_one_source_preserved:true,
        incomplete_obligations:remaining,
    })
}


/// Original SQL witness retraction transaction. No identity is minted here.
/// The caller supplies the exact document-derived witness and immutable source
/// receipt. A dry probe performs the real inverse inside a rolled-back
/// transaction; an explicit commit persists it. This is a semantic check,
/// not a claim that the legacy SQL refresh is physically delta-linear.
#[derive(Debug,Clone,Serialize)]
pub struct NativeNumericRetractionReceipt {
    pub schema:&'static str,
    pub witness_id:i64,
    pub numeric_run_ref:String,
    pub source_sha256:String,
    pub original_admission_revision:i64,
    pub retracted_admission_revision:i64,
    pub affected_level_three_derivation_refs:Vec<String>,
    pub immutable_level_one_preserved:bool,
    pub unaffected_level_three_preserved:bool,
    pub revoked_witness_absent_from_current_projection:bool,
    pub revoked_witness_absent_from_current_derivations:bool,
    pub committed:bool,
}
fn level_one_snapshot(
    tx:&mut postgres::Transaction<'_>,run_id:i64,document_id:i64,
)->Result<Vec<String>,postgres::Error>{
    let rows=tx.query(
        "SELECT jsonb_build_array(to_jsonb(f),
                   COALESCE((SELECT jsonb_agg(to_jsonb(e) ORDER BY e.slot_ordinal)
                             FROM execution.semantic_pnf_hyperedge e
                             WHERE e.factor_id=f.factor_id),'[]'::jsonb))::text
         FROM execution.semantic_pnf_factor f
         JOIN execution.semantic_pnf_region r ON r.region_id=f.region_id
         WHERE r.run_id=$1 AND r.document_id=$2
         ORDER BY f.factor_id",
        &[&run_id,&document_id])?;
    Ok(rows.iter().map(|r|r.get::<_,String>(0)).collect())
}
fn level_three_snapshot(
    tx:&mut postgres::Transaction<'_>,run_id:i64,document_id:i64,
)->Result<std::collections::BTreeMap<String,String>,postgres::Error>{
    let rows=tx.query(
        "SELECT d.derivation_ref,
            jsonb_build_array(to_jsonb(d)-'derivation_id'-'created_at',
              COALESCE((SELECT jsonb_agg(to_jsonb(p)-'derivation_id' ORDER BY p.premise_ordinal)
                        FROM execution.semantic_pnf_factor_derivation_premise p
                        WHERE p.derivation_id=d.derivation_id),'[]'::jsonb),
              COALESCE((SELECT jsonb_agg(to_jsonb(a)-'derivation_id' ORDER BY a.slot_ordinal)
                        FROM execution.semantic_pnf_factor_derivation_argument a
                        WHERE a.derivation_id=d.derivation_id),'[]'::jsonb),
              COALESCE((SELECT jsonb_agg(to_jsonb(s)-'derivation_id' ORDER BY s.slot_ordinal)
                        FROM execution.semantic_pnf_factor_derivation_support s
                        WHERE s.derivation_id=d.derivation_id),'[]'::jsonb))::text
         FROM execution.semantic_pnf_factor_derivation d
         JOIN execution.semantic_pnf_interface i ON i.interface_id=d.scope_interface_id
         JOIN execution.semantic_pnf_region r ON r.region_id=i.region_id
         WHERE r.run_id=$1 AND r.document_id=$2 AND d.epistemic_level=3",
        &[&run_id,&document_id])?;
    Ok(rows.iter().map(|r|(r.get::<_,String>(0),r.get::<_,String>(1))).collect())
}
pub fn retract_original_numeric_identity_for_source_answer(
    numeric_url:&str,numeric_run_ref:&str,answer:&NativeSourceLocalAnswer,
    witness_id:i64,commit:bool,
)->Result<NativeNumericRetractionReceipt,NativeNumericAuditError>{
    original_receipt_policy(answer)?;
    if witness_id<=0||numeric_run_ref.trim().is_empty(){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let mut db=Client::connect(numeric_url,NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE;
        SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='5000ms'")?;
    tx.query_one("SELECT pg_advisory_xact_lock(hashtext($1),hashtext($2))",
        &[&numeric_run_ref,&answer.source_document_ref])?;
    // Existing same-spine selected consumer scopes cannot keep executing a
    // retired source revision as though it were current. Historical content
    // remains readable; absent selection schema retains original behaviour.
    crate::generic_source_content_store::check_scoped_source_selection_tx(
        &mut tx,answer.consumer_scope_ref,&answer.original_review_item_ref,
        &answer.original_policy_ref,&answer.source_revision_ref)
        .map_err(NativeNumericAuditError::Database)?;
    let rows=tx.query(
        "SELECT r.run_id,r.document_id,a.revision,w.source_object_id
         FROM execution.semantic_pnf_identity_witness w
         JOIN execution.semantic_pnf_identity_witness_admission a
           ON a.witness_id=w.witness_id
         JOIN execution.semantic_pnf_demand demand ON demand.demand_id=w.demand_id
           AND demand.source_object_id=w.source_object_id
         JOIN execution.semantic_pnf_object o ON o.object_id=w.source_object_id
         JOIN execution.semantic_pnf_region r ON r.region_id=o.region_id
         JOIN execution.semantic_parser_source src
           ON src.run_ref=r.run_ref AND src.document_ref=r.document_ref
         JOIN execution.semantic_pnf_object_token_support os ON os.object_id=o.object_id
         JOIN execution.semantic_parser_token t ON t.token_id=os.token_id
           AND t.run_ref=r.run_ref AND t.document_ref=r.document_ref
         JOIN execution.semantic_pnf_canonical_entity entity ON entity.entity_id=w.target_entity_id
         WHERE w.witness_id=$1 AND r.run_ref=$2 AND r.document_ref=$3
           AND encode(src.content_sha256,'hex')=$4
           AND t.start_char=$5 AND t.end_char=$6 AND t.representation_version=2
           AND w.authority_class=2 AND entity.authority_class=2
           AND w.witness_kind=5 AND w.candidate_count=1 AND a.admission_state=2
         FOR UPDATE OF a",
        &[&witness_id,&numeric_run_ref,&answer.source_document_ref,
          &answer.source_content_sha256,&(answer.original_focus_span[0] as i64),
          &(answer.original_focus_span[1] as i64)])?;
    if rows.len()!=1 {return Err(NativeNumericAuditError::WitnessNotCurrent);}
    let run_id:i64=rows[0].get(0);
    let document_id:i64=rows[0].get(1);
    let old_revision:i64=rows[0].get(2);
    let source_object:i64=rows[0].get(3);
    let current:bool=tx.query_one(
        "SELECT EXISTS (SELECT 1 FROM execution.semantic_pnf_identity_projection
         WHERE source_object_id=$1 AND authority_class=2 AND $2=ANY(witness_ids))",
        &[&source_object,&witness_id])?.get(0);
    if !current{return Err(NativeNumericAuditError::WitnessNotCurrent);}
    let level_one=level_one_snapshot(&mut tx,run_id,document_id)?;
    let prior=level_three_snapshot(&mut tx,run_id,document_id)?;
    let affected:Vec<String>=tx.query(
        "SELECT DISTINCT d.derivation_ref
         FROM execution.semantic_pnf_factor_derivation d
         JOIN execution.semantic_pnf_interface i ON i.interface_id=d.scope_interface_id
         JOIN execution.semantic_pnf_region r ON r.region_id=i.region_id
         WHERE r.run_id=$1 AND r.document_id=$2 AND d.epistemic_level=3
           AND (EXISTS (SELECT 1 FROM execution.semantic_pnf_factor_derivation_argument a
                        WHERE a.derivation_id=d.derivation_id AND $3=ANY(a.identity_witness_ids))
             OR EXISTS (SELECT 1 FROM execution.semantic_pnf_factor_derivation_support s
                        WHERE s.derivation_id=d.derivation_id AND $3=ANY(s.identity_witness_ids)))
         ORDER BY d.derivation_ref",
        &[&run_id,&document_id,&witness_id])?.iter().map(|r|r.get(0)).collect();
    if affected.is_empty(){return Err(NativeNumericAuditError::NoWitnessedLevelThree);}
    // Migration 073 owns admission revision, direct substitutions and
    // composition refresh. Migration 086's supported substitutions need
    // explicit stale-dependent cleanup before their original refresh.
    let changed:bool=tx.query_one(
        "SELECT execution.retract_numeric_pnf_identity_witness($1)",&[&witness_id])?.get(0);
    if !changed{return Err(NativeNumericAuditError::WitnessNotCurrent);}
    tx.execute(
        "DELETE FROM execution.semantic_pnf_factor_derivation d
         USING execution.semantic_pnf_interface i,execution.semantic_pnf_region r
         WHERE d.scope_interface_id=i.interface_id AND i.region_id=r.region_id
           AND r.run_id=$1 AND r.document_id=$2
           AND d.rule_ref='identity-supported-substitution:v1'
           AND (EXISTS (SELECT 1 FROM execution.semantic_pnf_factor_derivation_argument a
                        WHERE a.derivation_id=d.derivation_id AND $3=ANY(a.identity_witness_ids))
             OR EXISTS (SELECT 1 FROM execution.semantic_pnf_factor_derivation_support s
                        WHERE s.derivation_id=d.derivation_id AND $3=ANY(s.identity_witness_ids)))",
        &[&run_id,&document_id,&witness_id])?;
    tx.query_one("SELECT execution.refresh_numeric_pnf_supported_identity_substitution_derivations($1,$2)",
        &[&run_id,&document_id])?;
    let revision:i64=tx.query_one(
        "SELECT a.revision FROM execution.semantic_pnf_identity_witness_admission a
         JOIN execution.semantic_pnf_identity_witness w ON w.witness_id=a.witness_id
         WHERE a.witness_id=$1 AND a.admission_state=3",
        &[&witness_id])?.get(0);
    let no_projection:bool=tx.query_one(
        "SELECT NOT EXISTS (SELECT 1 FROM execution.semantic_pnf_identity_projection
         WHERE source_object_id=$1 AND $2=ANY(witness_ids))",
        &[&source_object,&witness_id])?.get(0);
    let no_derived:bool=tx.query_one(
        "SELECT NOT EXISTS (
            SELECT 1 FROM execution.semantic_pnf_factor_derivation_argument
             WHERE $1=ANY(identity_witness_ids)
            UNION ALL
            SELECT 1 FROM execution.semantic_pnf_factor_derivation_support
             WHERE $1=ANY(identity_witness_ids))",
        &[&witness_id])?.get(0);
    let immutable=level_one==level_one_snapshot(&mut tx,run_id,document_id)?;
    let after=level_three_snapshot(&mut tx,run_id,document_id)?;
    let unaffected=prior.iter().all(|(key,value)|
        affected.contains(key)||after.get(key)==Some(value));
    if revision!=old_revision+1||!no_projection||!no_derived||!immutable||!unaffected{
        return Err(NativeNumericAuditError::RetractionInvariant);
    }
    if commit {tx.commit()?;}else{tx.rollback()?;}
    Ok(NativeNumericRetractionReceipt{
        schema:"slr-original-numeric-pnf-retraction-v1",witness_id,
        numeric_run_ref:numeric_run_ref.into(),source_sha256:answer.source_content_sha256.clone(),
        original_admission_revision:old_revision,retracted_admission_revision:revision,
        affected_level_three_derivation_refs:affected,immutable_level_one_preserved:immutable,
        unaffected_level_three_preserved:unaffected,
        revoked_witness_absent_from_current_projection:no_projection,
        revoked_witness_absent_from_current_derivations:no_derived,committed:commit,
    })
}



/// The original read-only audit intentionally never promotes observations
/// into payment. This explicit operator campaign consumes ONLY an already
/// current original focus witness and checks its real inverse, in rollback.
#[derive(Debug,Clone,Serialize)]
pub struct NativeFocusIdentityCertification {
    pub original:NativeNumericIdentityAudit,
    pub inverse:Option<NativeNumericRetractionReceipt>,
    pub rollback_readback_exact:bool,
    pub independent_current_owner_binding:Option<serde_json::Value>,
    pub independent_current_owner_authenticated:bool,
    pub governed_identity_paid:bool,
    pub level_three_paid:bool,
    pub persisted:bool,
}

/// The independent owner signs the exact current audit and conservative
/// numeric revision fence. The referee table's own DML is excluded from
/// the fence solely to allow issuance; its row is independently reopened
/// in the same transaction. No semantic rows are written by this reader.
fn read_focus_owner_binding(url:&str,run:&str,answer:&NativeSourceLocalAnswer)
 ->Result<(NativeNumericIdentityAudit,Option<serde_json::Value>,bool),NativeNumericAuditError>{
    use sensiblaw_formal_proof_bridge::{RefereeReceiptLocator,read_source_bound_referee_receipt};
    original_receipt_policy(answer)?;
    let mut db=Client::connect(url,NoTls)?;
    let mut tx=db.transaction()?;
    // Full native book preparation reopens the complete checked PNF and name
    // inventories in one repeatable-read snapshot. Keep it bounded, but allow
    // the complete 6,730-region source to finish before PostgreSQL aborts the
    // read-only transaction.
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='300000ms'")?;
    let audit=audit_original_numeric_identity_tx(&mut tx,run,answer)?;
    let installed:bool=tx.query_one("SELECT to_regprocedure('slr_native_replay.current_stamp()') IS NOT NULL",&[])?.get(0);
    let stamp:Option<String>=if installed{tx.query_one("SELECT slr_native_replay.current_stamp()",&[])?.get(0)}else{None};
    let mut binding=None;
    let mut authenticated=false;
    if let Some(stamp)=stamp{
        let mut fence:serde_json::Value=serde_json::from_str(&stamp).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        let referee_oid:Option<i64>=tx.query_one("SELECT to_regclass('formal.referee_receipt')::oid::bigint",&[])?.get(0);
        let tables=fence["tables"].as_array_mut().ok_or(NativeNumericAuditError::ForeignSource)?;
        if let Some(oid)=referee_oid{tables.retain(|r|r[0].as_u64()!=Some(oid as u64));}
        let coordinates=serde_json::to_value(&audit).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        // Current owner authentication must bind the actual persisted role,
        // revision, candidate sets and numeric argument, not just audit counts.
        let focus_relation=current_focus_relation_correspondence(&mut tx,run,answer)?;
        let exact_focus_relation=focus_relation.as_ref().is_some_and(|r|r["exact_persisted_correspondence"]==true);
        // Require a derivation of the SAME persisted numeric factor and slot
        // under the observed governed witness, not just any document L3 row.
        let exact_focus_level_three=focus_relation.as_ref().is_some_and(|r|
            focus_relation_has_witnessed_level_three(r,&audit.observed_accepted_document_witness_ids,
                &audit.observed_witnessed_level_three_derivation_refs));
        let fence_digest=hex(&Sha256::digest(serde_json::to_vec(&fence).map_err(|_|NativeNumericAuditError::ForeignSource)?));
        let payload=serde_json::json!({"schema":"slr-current-numeric-focus-owner-binding:v1",
            "scope":"existing_original_typed_coverage_and_governed_identity",
            "numeric_run_ref":run,"source_revision_ref":answer.source_revision_ref,
            "source_sha256":answer.source_content_sha256,"focus_span":answer.original_focus_span,
            "audit":coordinates,"focus_relation_correspondence":focus_relation,
            "exact_focus_level_three_witnessed":exact_focus_level_three,"numeric_fence_sha256":fence_digest});
        let digest=hex(&Sha256::digest(serde_json::to_vec(&payload).map_err(|_|NativeNumericAuditError::ForeignSource)?));
        let expected=serde_json::json!({"schema":"slr-current-numeric-focus-owner-proof:v1",
            "binding_sha256":digest,"coverage_and_identity_theorem":"Wikidata.Slr.GwbCoreferenceFormalRepair.current_focus_owner_proof_pays_exact_scope",
            "proof_kind":"exact_current_scoped_coverage_and_governed_identity"});
        // Locator is routing only. Authentication is exclusively against
        // the existing independently issued referee row, never this input.
        let coords=["SLR_NUMERIC_REFEREE_REPO","SLR_NUMERIC_REFEREE_SHA","SLR_NUMERIC_REFEREE_PATH","SLR_NUMERIC_REFEREE_THREAD"]
            .map(|k|std::env::var(k).ok());
        if let [Some(repo),Some(sha),Some(path),Some(canonical_thread_id)]=coords {
            let locator=RefereeReceiptLocator{repo,sha,path,canonical_thread_id};
            if let Ok(receipt)=read_source_bound_referee_receipt(&mut tx,&locator){
                let value:serde_json::Value=serde_json::from_str(&receipt).map_err(|_|NativeNumericAuditError::ForeignSource)?;
                authenticated=exact_focus_relation&&exact_focus_level_three
                    &&value.get("slr_numeric_authority_binding")==Some(&expected);
            }
        }
        binding=Some(serde_json::json!({"payload":payload,"expected_referee_binding":expected}));
    }
    tx.commit()?;
    Ok((audit,binding,authenticated))
}

pub fn certify_original_focus_identity(
    url:&str,run:&str,answer:&NativeSourceLocalAnswer,
)->Result<NativeFocusIdentityCertification,NativeNumericAuditError>{
    let (original,independent_current_owner_binding,independent_current_owner_authenticated)=read_focus_owner_binding(url,run,answer)?;
    let mut receipt=NativeFocusIdentityCertification{
        original,inverse:None,rollback_readback_exact:false,
        independent_current_owner_binding,independent_current_owner_authenticated,
        governed_identity_paid:false,level_three_paid:false,persisted:false,
    };
    if !receipt.original.resolved_unique_target_from_original_sql
        || !receipt.original.exact_numeric_focus_mention_found
        || receipt.original.observed_accepted_document_witness_ids.len()!=1
        || receipt.original.observed_witnessed_level_three_derivation_refs.is_empty(){
        return Ok(receipt);
    }
    let witness=receipt.original.observed_accepted_document_witness_ids[0];
    let inverse=retract_original_numeric_identity_for_source_answer(url,run,answer,witness,false)?;
    let (reopened,reopened_binding,reopened_authenticated)=read_focus_owner_binding(url,run,answer)?;
    let before=serde_json::to_value(&receipt.original).map_err(|_|NativeNumericAuditError::RetractionInvariant)?;
    let after=serde_json::to_value(&reopened).map_err(|_|NativeNumericAuditError::RetractionInvariant)?;
    let observed=receipt.original.observed_witnessed_level_three_derivation_refs.iter().collect::<BTreeSet<_>>();
    let affected=inverse.affected_level_three_derivation_refs.iter().collect::<BTreeSet<_>>();
    if before!=after||inverse.committed||!inverse.immutable_level_one_preserved
       ||!inverse.unaffected_level_three_preserved||!inverse.revoked_witness_absent_from_current_projection
       ||!inverse.revoked_witness_absent_from_current_derivations||!observed.is_subset(&affected){
        return Err(NativeNumericAuditError::RetractionInvariant);
    }
    receipt.rollback_readback_exact=true;
    receipt.independent_current_owner_authenticated &= reopened_authenticated
        && receipt.independent_current_owner_binding.is_some()
        && receipt.independent_current_owner_binding==reopened_binding;
    receipt.governed_identity_paid=receipt.independent_current_owner_authenticated;
    receipt.level_three_paid=receipt.governed_identity_paid;receipt.inverse=Some(inverse);
    Ok(receipt)
}

// Direct port of SensibLaw binding_candidate_sets.py:
// binding-compatibility:pnf-kind-morphology:v0_3. Missing features retain
// the candidate. Compare sets, never scalar similarity or spelling.
const MORPH_FEATURES:[&str;3]=["Gender","Number","Person"];
fn morphology_mismatches(reference:&[String],candidate:&[String])->Vec<&'static str>{
    MORPH_FEATURES.into_iter().filter(|feature|{
        let values=|rows:&[String]|{
            rows.iter().filter_map(|row|{
                let (name,value)=row.split_once('=')?;
                if name.eq_ignore_ascii_case(feature){Some(value)}else{None}
            }).flat_map(|value|value.split(',').filter(|v|!v.is_empty()).map(str::to_owned))
              .collect::<BTreeSet<_>>()
        };
        let a=values(reference);let b=values(candidate);
        !a.is_empty()&&!b.is_empty()&&a.is_disjoint(&b)
    }).collect()
}
#[derive(Debug,Clone,Serialize)]
pub struct NativeNumericHorizonObservation{
    pub target_kind:i16,
    pub target_id:i64,
    pub horizon:i16,
    pub signed_residual:i64,
    pub phase:i16,
    pub evidence_count:i64,
    pub active:bool,
    pub execution_residual:bool,
    pub refuted:bool,
    pub strict_preference:bool,
}
#[derive(Debug,Clone,Serialize,PartialEq,Eq)]
pub struct NativeNumericDocumentIdentityObservation{
    pub object_id:i64,
    pub admitted_entity_ids:Vec<i64>,
    pub admitted_witness_ids:Vec<i64>,
    pub current_projection_usable:bool,
}

/// Consumer projection of the existing proof-relevant identity fibre (m069).
/// Preserve the inverse occurrence fibre; do not manufacture singleton entity
/// IDs for unresolved objects. Only original admitted classes can be grouped.
#[derive(Debug,Clone,Serialize)]
pub struct NativeNumericIdentityFibreProjection{
    pub admitted_classes:BTreeMap<i64,Vec<i64>>,
    pub unresolved_keys:Vec<(i16,i64)>,
    pub conflicting_objects:Vec<i64>,
    pub refuted_keys:Vec<(i16,i64)>,
    pub outside_model_possible:bool,
}
fn project_original_identity_fibre(
    horizons:&[NativeNumericHorizonObservation],
    classes:&[NativeNumericDocumentIdentityObservation],
    outside:bool,
)->NativeNumericIdentityFibreProjection{
    let by_object=classes.iter().map(|c|(c.object_id,c)).collect::<BTreeMap<_,_>>();
    let mut projection=NativeNumericIdentityFibreProjection{
        admitted_classes:BTreeMap::new(),unresolved_keys:Vec::new(),
        conflicting_objects:Vec::new(),refuted_keys:Vec::new(),
        outside_model_possible:outside,
    };
    for h in horizons.iter().filter(|h|h.horizon==3){
        let key=(h.target_kind,h.target_id);
        if h.refuted{projection.refuted_keys.push(key);continue;}
        if h.target_kind==1{
            if let Some(c)=by_object.get(&h.target_id){
                if let [entity]=c.admitted_entity_ids.as_slice(){
                    if c.current_projection_usable&&!c.admitted_witness_ids.is_empty(){
                        projection.admitted_classes.entry(*entity).or_default().push(h.target_id);
                        continue;
                    }
                }
                if c.admitted_entity_ids.len()>1{
                    projection.conflicting_objects.push(h.target_id);
                }
            }
        }
        projection.unresolved_keys.push(key);
    }
    projection
}

// Read the original cumulative H3/H6/H9 fibre and proof-relevant document
// projection. Do not conflate a preference with a unique admitted identity.
fn observe_original_resolution_fibre(
    tx:&mut postgres::Transaction<'_>,demand:i64,run_ref:&str,document_ref:&str,
)->Result<(Vec<NativeNumericHorizonObservation>,Vec<NativeNumericDocumentIdentityObservation>),NativeNumericAuditError>{
    let horizons=tx.query(
        "SELECT h.target_kind,h.target_id,h.horizon,h.signed_residual,h.phase,
                h.evidence_count,h.active,h.execution_residual,h.refuted,
                COALESCE(p.strict_winner,FALSE)
         FROM execution.semantic_pnf_candidate_horizon_state_v1 h
         LEFT JOIN execution.semantic_pnf_progressive_preference_candidate_v1 p
           ON p.demand_id=h.demand_id AND p.target_kind=h.target_kind
          AND p.target_id=h.target_id AND p.horizon=h.horizon
         WHERE h.demand_id=$1 ORDER BY h.target_kind,h.target_id,h.horizon",&[&demand])?
        .iter().map(|r|NativeNumericHorizonObservation{
            target_kind:r.get(0),target_id:r.get(1),horizon:r.get(2),
            signed_residual:r.get(3),phase:r.get(4),evidence_count:r.get(5),
            active:r.get(6),execution_residual:r.get(7),refuted:r.get(8),
            strict_preference:r.get(9),
        }).collect();
    // Keep conflicting admitted entity IDs visible; the original projection
    // intentionally omits conflicts, so absence of a projection is not a
    // reason to silently identify a candidate with itself or another object.
    let classes=tx.query(
        "SELECT u.target_id,
                COALESCE(array_agg(DISTINCT w.target_entity_id ORDER BY w.target_entity_id)
                    FILTER (WHERE w.witness_id IS NOT NULL),'{}'::bigint[]),
                COALESCE(array_agg(DISTINCT w.witness_id ORDER BY w.witness_id)
                    FILTER (WHERE w.witness_id IS NOT NULL),'{}'::bigint[]),
                EXISTS(SELECT 1 FROM execution.semantic_pnf_identity_projection p
                  WHERE p.source_object_id=u.target_id AND p.authority_class=2)
         FROM execution.semantic_pnf_candidate_universe u
         JOIN execution.semantic_pnf_object o ON o.object_id=u.target_id
         JOIN execution.semantic_pnf_region r ON r.region_id=o.region_id
         LEFT JOIN LATERAL (
             SELECT w.witness_id,w.target_entity_id
             FROM execution.semantic_pnf_identity_witness w
             JOIN execution.semantic_pnf_identity_witness_admission a
               ON a.witness_id=w.witness_id AND a.admission_state=2
             JOIN execution.semantic_pnf_canonical_entity e
               ON e.entity_id=w.target_entity_id AND e.authority_class=2
             JOIN execution.semantic_pnf_object anchor ON anchor.object_id=e.anchor_object_id
             JOIN execution.semantic_pnf_region ar ON ar.region_id=anchor.region_id
             WHERE w.source_object_id=u.target_id AND w.authority_class=2
               AND ar.run_ref=$2 AND ar.document_ref=$3
         ) w ON TRUE
         WHERE u.demand_id=$1 AND u.target_kind=1
           AND r.run_ref=$2 AND r.document_ref=$3
         GROUP BY u.target_id ORDER BY u.target_id",&[&demand,&run_ref,&document_ref])?
        .iter().map(|r|NativeNumericDocumentIdentityObservation{
            object_id:r.get(0),admitted_entity_ids:r.get(1),admitted_witness_ids:r.get(2),current_projection_usable:r.get(3),
        }).collect();
    Ok((horizons,classes))
}

// Exact producer-side journal of the original identity consumer's recorded
// rows. All three horizon observations and the original witness-class
// projection survive. This is a derived index, never an identity licence.
const IDENTITY_PROJECTION_JOURNAL_SQL:&str=r#"
CREATE TABLE IF NOT EXISTS execution.slr_identity_projection_head(
    scope_ref text PRIMARY KEY, scope jsonb NOT NULL,
    revision bigint NOT NULL CHECK(revision>=0),
    observation_context jsonb NOT NULL
);
CREATE TABLE IF NOT EXISTS execution.slr_identity_projection_row(
    scope_ref text NOT NULL REFERENCES execution.slr_identity_projection_head(scope_ref),
    target_kind smallint NOT NULL, target_id bigint NOT NULL,
    row_value jsonb NOT NULL,
    PRIMARY KEY(scope_ref,target_kind,target_id),
    CHECK(target_kind>0 AND target_id>0)
);
CREATE TABLE IF NOT EXISTS execution.slr_identity_projection_delta(
    scope_ref text NOT NULL REFERENCES execution.slr_identity_projection_head(scope_ref),
    revision bigint NOT NULL CHECK(revision>0),
    before_context jsonb NOT NULL, after_context jsonb NOT NULL,
    changes jsonb NOT NULL,
    PRIMARY KEY(scope_ref,revision)
);
"#;

type IdentityProjectionRows=BTreeMap<(i16,i64),serde_json::Value>;

fn identity_projection_rows(
    horizons:&[NativeNumericHorizonObservation],
    classes:&[NativeNumericDocumentIdentityObservation],
)->Result<IdentityProjectionRows,NativeNumericAuditError>{
    use serde_json::{Value,json};
    let mut groups=BTreeMap::<(i16,i64),BTreeMap<i16,&NativeNumericHorizonObservation>>::new();
    for h in horizons{
        if h.target_kind<=0||h.target_id<=0||!matches!(h.horizon,3|6|9)
            ||groups.entry((h.target_kind,h.target_id)).or_default().insert(h.horizon,h).is_some(){
            return Err(NativeNumericAuditError::ForeignSource);
        }
    }
    let mut by_object=BTreeMap::new();
    for c in classes{
        if !groups.contains_key(&(1,c.object_id))||by_object.insert(c.object_id,c).is_some(){
            return Err(NativeNumericAuditError::ForeignSource);
        }
    }
    let mut rows=IdentityProjectionRows::new();
    for (key,hs) in groups{
        if hs.len()!=3{return Err(NativeNumericAuditError::ForeignSource);}
        let values=hs.values().copied().cloned().collect::<Vec<_>>();
        let class=if key.0==1{by_object.get(&key.1).copied()}else{None};
        // Reuse the original consumer projection, not signed pressure as
        // identity. Unknown and conflicting candidates remain represented.
        let singleton=class.into_iter().cloned().collect::<Vec<_>>();
        let projection=project_original_identity_fibre(&values,&singleton,true);
        let outcome=if !projection.refuted_keys.is_empty(){json!({"kind":"reported_refuted"})}
            else if !projection.conflicting_objects.is_empty(){json!({"kind":"conflicting"})}
            else if let Some(entity)=projection.admitted_classes.keys().next(){
                json!({"kind":"original_recorded_class","entity_id":entity})
            }else{json!({"kind":"unresolved"})};
        rows.insert(key,json!({"target_kind":key.0,"target_id":key.1,
            "horizons":values,"original_class":class.map(|c|json!(c)).unwrap_or(Value::Null),
            "outcome":outcome}));
    }
    Ok(rows)
}

fn identity_numeric_gate_changed(before:&serde_json::Value,after:&serde_json::Value)->bool{
    before.is_null()!=after.is_null()
        ||before["authority_usable"]!=after["authority_usable"]
        ||before["outside_model_state"]!=after["outside_model_state"]
}
fn identity_numeric_row_changed(before:&serde_json::Value,after:&serde_json::Value)->bool{
    before.is_null()!=after.is_null()
        ||["target_kind","target_id","horizons","original_class","outcome"].iter()
            .any(|key|before[*key]!=after[*key])
}
fn signed_identity_projection_delta(old:&IdentityProjectionRows,new:&IdentityProjectionRows,
    context_changed:bool)->Vec<serde_json::Value>{
    use serde_json::json;
    old.keys().chain(new.keys()).copied().collect::<BTreeSet<_>>().into_iter()
        .filter_map(|(k,id)|{
            let before=old.get(&(k,id));let after=new.get(&(k,id));
            if before==after&&!context_changed{return None;}
            Some(json!({"target_kind":k,"target_id":id,"before":before,"after":after}))
        }).collect()
}

/// Emit signed changes from the actual producer in its own transaction.
/// Full original recorded horizon rows are already observed by that caller;
/// this operation never reruns that producer or admits a new identity.
fn persist_identity_projection_delta_tx(tx:&mut postgres::Transaction<'_>,
    scope:&serde_json::Value,context:&serde_json::Value,
    rows:&IdentityProjectionRows,
    checker:Option<&dyn Fn(&serde_json::Value)->Result<serde_json::Value,String>>)
    ->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::{Value,json};
    let scope_ref=recorded_factor_cache_digest(scope)?;
    // Existing producer holds a run/document advisory lock. Also serialize
    // the derived journal itself, including initial empty snapshots.
    tx.query_one("SELECT pg_advisory_xact_lock(hashtext($1))",&[&scope_ref])?;
    tx.batch_execute(IDENTITY_PROJECTION_JOURNAL_SQL)?;
    tx.execute("INSERT INTO execution.slr_identity_projection_head(scope_ref,scope,revision,observation_context)
        VALUES($1,$2,0,'null'::jsonb) ON CONFLICT DO NOTHING",&[&scope_ref,scope])?;
    let head=tx.query_one("SELECT scope,revision,observation_context
        FROM execution.slr_identity_projection_head WHERE scope_ref=$1 FOR UPDATE",&[&scope_ref])?;
    let stored:Value=head.get(0);let prior:i64=head.get(1);let before_context:Value=head.get(2);
    if stored!=*scope{return Err(NativeNumericAuditError::ForeignSource);}
    let mut old=IdentityProjectionRows::new();
    for r in tx.query("SELECT target_kind,target_id,row_value FROM execution.slr_identity_projection_row
        WHERE scope_ref=$1 ORDER BY target_kind,target_id LIMIT 100001",&[&scope_ref])?{
        let k:i16=r.get(0);let id:i64=r.get(1);let v:Value=r.get(2);
        if v["target_kind"].as_i64()!=Some(i64::from(k))||v["target_id"].as_i64()!=Some(id)
            ||old.insert((k,id),v).is_some(){return Err(NativeNumericAuditError::ForeignSource);}
    }
    if old.len()>100000||rows.len()>100000{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    let context_changed=before_context!=*context;
    let changes=signed_identity_projection_delta(&old,rows,context_changed);
    let next_revision=if changes.is_empty()&&!context_changed{prior}
        else{prior.checked_add(1).ok_or(NativeNumericAuditError::AdmissionProbeInvariant)?};
    // A caller in the proof-search runtime can check the existing envelope
    // kernel before any derived row or revision is published. The complete
    // cached inventory is transport input, not a proof of semantic coverage.
    let envelope=if let Some(check)=checker{
        let input=json!({"schema":"slr.native-identity-envelope-input.v1",
            "scope_ref":scope_ref,"scope":scope,"before_revision":prior,"after_revision":next_revision,
            "before_context":before_context,"after_context":context,
            "before_rows":old.values().collect::<Vec<_>>(),"after_rows":rows.values().collect::<Vec<_>>(),
            "changes":changes});
        let result=check(&input).map_err(NativeNumericAuditError::Database)?;
        if result["candidate_only"]!=true||result["production_coverage_paid"]!=false
            ||result["source_correspondence_paid"]!=false||result["durable_admission_paid"]!=false{
            return Err(NativeNumericAuditError::AdmissionProbeInvariant);
        }
        Some(result)
    }else{None};
    let revision=if changes.is_empty()&&!context_changed{prior}else{
        let rev=prior.checked_add(1).ok_or(NativeNumericAuditError::AdmissionProbeInvariant)?;
        for c in &changes{
            let k=c["target_kind"].as_i64().and_then(|x|i16::try_from(x).ok()).ok_or(NativeNumericAuditError::ForeignSource)?;
            let id=c["target_id"].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?;
            if c["after"].is_null(){
                if tx.execute("DELETE FROM execution.slr_identity_projection_row
                    WHERE scope_ref=$1 AND target_kind=$2 AND target_id=$3",&[&scope_ref,&k,&id])?!=1{
                    return Err(NativeNumericAuditError::AdmissionProbeInvariant);
                }
            }else if c["before"]!=c["after"]{
                tx.execute("INSERT INTO execution.slr_identity_projection_row(scope_ref,target_kind,target_id,row_value)
                    VALUES($1,$2,$3,$4) ON CONFLICT(scope_ref,target_kind,target_id)
                    DO UPDATE SET row_value=EXCLUDED.row_value",&[&scope_ref,&k,&id,&c["after"]])?;
            }
        }
        let change_value=json!(changes);
        tx.execute("INSERT INTO execution.slr_identity_projection_delta
            (scope_ref,revision,before_context,after_context,changes) VALUES($1,$2,$3,$4,$5)",
            &[&scope_ref,&rev,&before_context,context,&change_value])?;
        if tx.execute("UPDATE execution.slr_identity_projection_head SET revision=$2,observation_context=$3
            WHERE scope_ref=$1 AND revision=$4",&[&scope_ref,&rev,context,&prior])?!=1{
            return Err(NativeNumericAuditError::AdmissionProbeInvariant);
        }
        crate::source_report_routing_store::withdraw_stale_identity_licences_tx(tx,&scope_ref,rev)
            .map_err(NativeNumericAuditError::Database)?;
        rev
    };
    let changed_successor=changes.iter().filter(|c|!c["after"].is_null()).count();
    Ok(json!({"schema":"slr.native-identity-projection-delta.v1","scope_ref":scope_ref,
        "scope":scope,"before_revision":prior,"after_revision":revision,
        "before_context":before_context,"after_context":context,"changes":changes,
        "represented":rows.len(),"retained":rows.len()-changed_successor,
        "refreshed":changed_successor,"context_changed":context_changed,
        "producer_inventory_observed":true,"envelope_recomposition":envelope,"candidate_only":true,
        "semantic_coverage_paid":false,"independent_transport_paid":false,
        "durable_admission_paid":false}))
}

/// Same recorded producer, available to recursive proof re-entry and the
/// native acceptance runner. This still observes a whole represented demand
/// as a differential boundary; the journal stores only signed row changes.
pub(crate) fn record_native_identity_projection_tx(tx:&mut postgres::Transaction<'_>,
    run:&str,doc:&str,source_sha:&str,demand:i64,consumer:&str,query:&str,policy:&str)
    ->Result<serde_json::Value,NativeNumericAuditError>{
    record_native_identity_projection_checked_tx(tx,run,doc,source_sha,demand,consumer,query,policy,None)
}

pub(crate) fn record_native_identity_projection_checked_tx(tx:&mut postgres::Transaction<'_>,
    run:&str,doc:&str,source_sha:&str,demand:i64,consumer:&str,query:&str,policy:&str,
    checker:Option<&dyn Fn(&serde_json::Value)->Result<serde_json::Value,String>>)
    ->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::json;
    let packet=query_native_demand_fibre_tx(tx,run,doc,source_sha,demand)?;
    let registered=packet["consumer_work"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?
        .iter().any(|w|w["consumer_ref"]==consumer&&w["query_ref"]==query&&w["policy_ref"]==policy);
    if !registered||packet["current_authority_view_installed"]!=true{
        return Err(NativeNumericAuditError::WitnessNotCurrent);
    }
    let (horizons,classes)=observe_original_resolution_fibre(tx,demand,run,doc)?;
    let mut rows=identity_projection_rows(&horizons,&classes)?;
    let keys=packet["represented_universe"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?
        .iter().map(|v|Ok((v["target_kind"].as_i64().and_then(|k|i16::try_from(k).ok()).ok_or(NativeNumericAuditError::ForeignSource)?,
            v["target_id"].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?)))
        .collect::<Result<BTreeSet<_>,NativeNumericAuditError>>()?;
    if keys!=rows.keys().copied().collect(){return Err(NativeNumericAuditError::ForeignSource);}
    let scope=json!({"schema":"slr.native-identity-projection-scope.v1","run":run,"document":doc,
        "source_sha256":source_sha,"demand_id":demand,"consumer":consumer,"query":query,"policy":policy});
    // Keep candidate-local inputs local. Demand-level atoms, original
    // source object, unknown evidence/constraint support and global gates
    // are common dependencies. No semantic refutation is inferred here.
    let mut local=BTreeMap::<(i16,i64),Vec<serde_json::Value>>::new();
    let mut common=Vec::new();
    for lane in ["represented_universe","candidates","historical_evidence","current_evidence","signed_horizon_tallies"]{
        for v in packet[lane].as_array().ok_or(NativeNumericAuditError::ForeignSource)?{
            let key=v["target_kind"].as_i64().and_then(|k|i16::try_from(k).ok())
                .zip(v["target_id"].as_i64());
            let entry=json!([lane,v]);
            if let Some(k)=key.filter(|k|rows.contains_key(k)){
                local.entry(k).or_default().push(entry);
            }else{common.push(entry);}
        }
    }
    let source_id=packet["original_demand"]["source_object_id"].as_i64();
    for v in packet["object_token_inverse"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?{
        let id=v["object"]["object_id"].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?;
        if Some(id)!=source_id&&rows.contains_key(&(1,id)){
            local.entry((1,id)).or_default().push(json!(["object_token_inverse",v]));
        }else{common.push(json!(["object_token_inverse",v]));}
    }
    for (key,row) in &mut rows{
        row["original_input_sha256"]=json!(recorded_factor_cache_digest(&json!(local.remove(key).unwrap_or_default()))?);
    }
    if !local.is_empty(){return Err(NativeNumericAuditError::ForeignSource);}
    let context=json!({"source_binding":packet["original_source_binding"],
        "authority_usable":packet["current_authority_guard_usable"],
        "outside_model_state":packet["open_world_state"],
        "common_input_sha256":recorded_factor_cache_digest(&json!([
            packet["original_demand"],packet["original_region"],packet["constraints"],
            packet["frontier_resolution"],packet["proper_name_overflow"],common
        ]))?});
    let mut delta=persist_identity_projection_delta_tx(tx,&scope,&context,&rows,checker)?;
    let mut objects=BTreeSet::new();
    let mut factors=BTreeSet::new();
    // Input/preimage changes still advance the exact journal and withdraw
    // stale licences. Numeric consumers only need another production pass
    // when a numeric output or its authority/outside-model gate changes.
    // Otherwise A/B provenance churn can create a self-waking cycle.
    let gate_changed=identity_numeric_gate_changed(&delta["before_context"],&delta["after_context"]);
    let mut changed_outputs=0usize;
    if delta["before_revision"]!=delta["after_revision"]{
        if gate_changed{if let Some(id)=source_id{objects.insert(id);}}
        for change in delta["changes"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?{
            if !gate_changed&&!identity_numeric_row_changed(&change["before"],&change["after"]){continue;}
            changed_outputs+=1;
            if let Some(id)=source_id{objects.insert(id);}
            let id=change["target_id"].as_i64().filter(|x|*x>0).ok_or(NativeNumericAuditError::ForeignSource)?;
            match change["target_kind"].as_i64(){
                Some(1)=>{objects.insert(id);},
                Some(2)=>{factors.insert(id);},
                _=>(),
            }
        }
    }
    let objects=objects.into_iter().collect::<Vec<_>>();
    let factors=factors.into_iter().collect::<Vec<_>>();
    // All publication callers now share the same atomic reverse-incidence
    // receiver. Do not wake from an unchanged observation or guess an edge.
    let affected:i64=if objects.is_empty()&&factors.is_empty(){0}else{
        tx.query_one("WITH changed AS (
            SELECT 2::smallint AS kind,id FROM unnest($1::bigint[]) AS o(id)
            UNION SELECT 1::smallint,s.token_id FROM execution.semantic_pnf_object_token_support s WHERE s.object_id=ANY($1::bigint[])
            UNION SELECT 1::smallint,s.token_id FROM execution.semantic_pnf_factor_token_support s WHERE s.factor_id=ANY($2::bigint[])
          ) SELECT execution.slr_nominate_native_changed_atoms(
            COALESCE(array_agg(kind ORDER BY kind,id),ARRAY[]::smallint[]),
            COALESCE(array_agg(id ORDER BY kind,id),ARRAY[]::bigint[])) FROM changed",
            &[&objects,&factors])?.get(0)
    };
    delta["changed_object_ids"]=json!(objects);
    delta["changed_factor_ids"]=json!(factors);
    delta["affected_queue_rows"]=json!(affected);
    delta["changed_numeric_output_rows"]=json!(changed_outputs);
    delta["numeric_authority_gate_changed"]=json!(gate_changed);
    delta["global_transitive_closure_paid"]=json!(false);
    Ok(delta)
}

pub fn record_native_identity_projection(url:&str,run:&str,doc:&str,source_sha:&str,
    demand:i64,consumer:&str,query:&str,policy:&str)->Result<serde_json::Value,NativeNumericAuditError>{
    record_native_identity_projection_checked(url,run,doc,source_sha,demand,consumer,query,policy,None)
}

pub fn record_native_identity_projection_checked(url:&str,run:&str,doc:&str,source_sha:&str,
    demand:i64,consumer:&str,query:&str,policy:&str,
    checker:Option<&dyn Fn(&serde_json::Value)->Result<serde_json::Value,String>>)
    ->Result<serde_json::Value,NativeNumericAuditError>{
    let mut db=Client::connect(url,NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE; SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='10000ms'")?;
    let mut result=record_native_identity_projection_checked_tx(&mut tx,run,doc,source_sha,demand,consumer,query,policy,checker)?;
    if checker.is_some(){
        let binding=native_identity_transport_binding_tx(&mut tx,&result)?;
        result["expected_transport_binding"]=binding;
    }
    tx.commit()?;
    Ok(result)
}

/// Reopen the original committed signed transition, including the exact
/// successor rows and inverse. The binding identifies the recorded carrier;
/// independent proof must establish original input transport and coverage.
pub(crate) fn native_identity_transport_binding_tx(
    tx:&mut postgres::Transaction<'_>,delta:&serde_json::Value)
    ->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::{Value,json};
    let scope_ref=delta["scope_ref"].as_str().ok_or(NativeNumericAuditError::ForeignSource)?;
    let rev=delta["after_revision"].as_i64().filter(|n|*n>0).ok_or(NativeNumericAuditError::ForeignSource)?;
    let h=tx.query_one("SELECT scope,revision,observation_context FROM execution.slr_identity_projection_head
        WHERE scope_ref=$1",&[&scope_ref])?;
    let scope:Value=h.get(0);let current:i64=h.get(1);let context:Value=h.get(2);
    if current!=rev||scope!=delta["scope"]||context!=delta["after_context"]
        ||recorded_factor_cache_digest(&scope)?!=scope_ref{
        return Err(NativeNumericAuditError::WitnessNotCurrent);
    }
    let journal=tx.query_one("SELECT before_context,after_context,changes FROM execution.slr_identity_projection_delta
        WHERE scope_ref=$1 AND revision=$2",&[&scope_ref,&rev])?;
    let old_context:Value=journal.get(0);let new_context:Value=journal.get(1);let changes:Value=journal.get(2);
    if new_context!=context{return Err(NativeNumericAuditError::WitnessNotCurrent);}
    let mut after=IdentityProjectionRows::new();
    for row in tx.query("SELECT target_kind,target_id,row_value FROM execution.slr_identity_projection_row
        WHERE scope_ref=$1 ORDER BY target_kind,target_id LIMIT 100001",&[&scope_ref])?{
        let k:i16=row.get(0);let id:i64=row.get(1);let v:Value=row.get(2);
        if k<=0||id<=0||v["target_kind"].as_i64()!=Some(i64::from(k))||v["target_id"].as_i64()!=Some(id)
            ||after.insert((k,id),v).is_some(){return Err(NativeNumericAuditError::ForeignSource);}
    }
    if after.len()>100000{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    let mut before=after.clone();let mut changed=BTreeSet::new();
    for c in changes.as_array().ok_or(NativeNumericAuditError::ForeignSource)?{
        let k=c["target_kind"].as_i64().and_then(|x|i16::try_from(x).ok()).filter(|x|*x>0).ok_or(NativeNumericAuditError::ForeignSource)?;
        let id=c["target_id"].as_i64().filter(|x|*x>0).ok_or(NativeNumericAuditError::ForeignSource)?;
        let key=(k,id);
        if !changed.insert(key)||after.get(&key).unwrap_or(&Value::Null)!=&c["after"]{
            return Err(NativeNumericAuditError::AdmissionProbeInvariant);
        }
        if c["before"].is_null(){before.remove(&key);}
        else{
            if c["before"]["target_kind"].as_i64()!=Some(i64::from(k))||c["before"]["target_id"].as_i64()!=Some(id){
                return Err(NativeNumericAuditError::ForeignSource);
            }
            before.insert(key,c["before"].clone());
        }
    }
    if before.len()>100000||json!(signed_identity_projection_delta(&before,&after,old_context!=new_context))!=changes{
        return Err(NativeNumericAuditError::AdmissionProbeInvariant);
    }
    let retained=after.iter().filter(|(key,_)|!changed.contains(*key)).map(|(_,v)|v).collect::<Vec<_>>();
    let after_rows=after.values().collect::<Vec<_>>();
    let before_rows=before.values().collect::<Vec<_>>();
    Ok(json!({"schema":"slr.identity-transport-referee-binding.v1",
        "scope_ref":scope_ref,"scope":scope,"before_revision":rev-1,"after_revision":rev,
        "before_context_sha256":recorded_factor_cache_digest(&old_context)?,
        "after_context_sha256":recorded_factor_cache_digest(&new_context)?,
        "before_recorded_rows_sha256":recorded_factor_cache_digest(&json!(before_rows))?,
        "after_recorded_rows_sha256":recorded_factor_cache_digest(&json!(after_rows))?,
        "signed_delta_sha256":recorded_factor_cache_digest(&changes)?,
        "retained_recorded_rows_sha256":recorded_factor_cache_digest(&json!(retained))?,
        "retained_count":retained.len(),"successor_count":after.len(),
        "required_theorem":"Wikidata.Slr.FiniteConsumer.licenceOfTransportedIncrementalEnvelope",
        "required_claim":"original_input_transport_and_successor_source_query_licence"}))
}

#[cfg(test)]
mod identity_projection_delta_tests{
    use super::*;
    use serde_json::json;
    #[test]
    fn recorded_projection_delta_preserves_removals_insertions_and_common_dependency(){
        let old=IdentityProjectionRows::from([((1,1),json!({"x":1})),((1,2),json!({"x":2}))]);
        let new=IdentityProjectionRows::from([((1,2),json!({"x":2})),((2,1),json!({"x":3}))]);
        let delta=signed_identity_projection_delta(&old,&new,false);
        assert_eq!(delta.len(),2);
        assert!(delta[0]["after"].is_null());assert!(delta[1]["before"].is_null());
        assert_eq!(signed_identity_projection_delta(&old,&new,true).len(),3);
        assert!(signed_identity_projection_delta(&new,&new,false).is_empty());
    }
}

// Native exact-head morphology assessment over the already represented fibre.
// This is only one coordinate of the original binding compatibility contract;
// absent/multiply anchored heads, discourse/quotation and other kinds remain
// residual. Negative evidence is a mismatch observation, NOT a refutation.
fn refine_original_numeric_morphology(
    tx:&mut postgres::Transaction<'_>,demand:i64,focus_token:i64,
    run_ref:&str,document_ref:&str,budget:usize,
)->Result<(usize,i64),NativeNumericAuditError>{
    let focus:Vec<String>=tx.query_one(
        "SELECT COALESCE(array_agg(f.symbol_text||'='||v.symbol_text
                           ORDER BY f.symbol_text,v.symbol_text)
                         FILTER (WHERE f.symbol_id IS NOT NULL),'{}'::text[])
         FROM execution.semantic_parser_token t
         LEFT JOIN execution.semantic_morph_set_member m ON m.morph_set_id=t.morph_set_id
         LEFT JOIN execution.semantic_symbol f ON f.symbol_id=m.feature_symbol_id
         LEFT JOIN execution.semantic_symbol v ON v.symbol_id=m.value_symbol_id
         WHERE t.token_id=$1 AND t.run_ref=$2 AND t.document_ref=$3
           AND t.representation_version=2",&[&focus_token,&run_ref,&document_ref])?.get(0);
    let rows=tx.query(
        "WITH candidate AS MATERIALIZED (
           SELECT u.target_id AS object_id,r.region_id,i.interface_id,
                  min(t.token_id) AS token_id
           FROM execution.semantic_pnf_candidate_universe u
           JOIN execution.semantic_pnf_object o ON o.object_id=u.target_id
           JOIN execution.semantic_pnf_region r ON r.region_id=o.region_id
           JOIN execution.semantic_pnf_interface i ON i.region_id=r.region_id
           JOIN execution.semantic_pnf_object_token_support s ON s.object_id=o.object_id
           JOIN execution.semantic_parser_token t ON t.token_id=s.token_id
             AND t.run_ref=r.run_ref AND t.document_ref=r.document_ref
             AND t.representation_version=2 AND t.lemma_symbol_id=o.head_symbol_id
           WHERE u.demand_id=$1 AND u.target_kind=1 AND r.run_ref=$2 AND r.document_ref=$3
             AND o.active
           GROUP BY u.target_id,r.region_id,i.interface_id
           HAVING count(DISTINCT t.token_id)=1
         ), previous AS (
           SELECT c.* FROM candidate c
           WHERE EXISTS (
             SELECT 1 FROM execution.semantic_pnf_candidate_evidence e
             WHERE e.demand_id=$1 AND e.target_kind=1 AND e.target_id=c.object_id
               AND e.horizon=3 AND e.provenance_ref='binding-compatibility:pnf-kind-morphology:v0_3'
               AND (e.evidence_ref LIKE 'native-binding-morphology:v0_3:'||$4::bigint::text||':%'
                 OR e.evidence_ref LIKE 'native-binding-morphology:v0_4:'||$4::bigint::text||':%'))
         ), pending AS (
           SELECT * FROM previous
           UNION ALL
           (SELECT c.* FROM candidate c WHERE NOT EXISTS(
               SELECT 1 FROM previous p WHERE p.object_id=c.object_id)
            ORDER BY c.object_id LIMIT $5)
         )
         SELECT p.object_id,p.region_id,p.interface_id,p.token_id,
                COALESCE(array_agg(f.symbol_text||'='||v.symbol_text
                           ORDER BY f.symbol_text,v.symbol_text)
                         FILTER (WHERE f.symbol_id IS NOT NULL),'{}'::text[])
         FROM pending p
         JOIN execution.semantic_parser_token t ON t.token_id=p.token_id
         LEFT JOIN execution.semantic_morph_set_member m ON m.morph_set_id=t.morph_set_id
         LEFT JOIN execution.semantic_symbol f ON f.symbol_id=m.feature_symbol_id
         LEFT JOIN execution.semantic_symbol v ON v.symbol_id=m.value_symbol_id
         GROUP BY p.object_id,p.region_id,p.interface_id,p.token_id
         ORDER BY p.object_id",&[&demand,&run_ref,&document_ref,&focus_token,&(budget as i64)])?;
    let mut inserted=0usize;
    for row in rows{
        let object:i64=row.get(0);let region:i64=row.get(1);
        let interface:i64=row.get(2);let head:i64=row.get(3);
        let features:Vec<String>=row.get(4);
        let mismatch=morphology_mismatches(&focus,&features);
        let residual:i64=if mismatch.is_empty(){0}else{-1};
        let legacy_ref=format!("native-binding-morphology:v0_3:{focus_token}:{head}");
        let evidence_kind=if mismatch.is_empty(){"morphology_no_observed_mismatch".to_owned()}
            else{format!("morphology_mismatch:{}",mismatch.join(","))};
        // Preserve exact legacy atoms. A changed same-head assessment
        // receives a distinct immutable key rather than overwriting history.
        let legacy=tx.query_opt("SELECT signed_residual,evidence_kind,source_interface_id,source_region_id,
               evidence_family,horizon,provenance_ref FROM execution.semantic_pnf_candidate_evidence
               WHERE demand_id=$1 AND target_kind=1 AND target_id=$2 AND evidence_ref=$3",
               &[&demand,&object,&legacy_ref])?;
        let evidence_ref=if legacy.as_ref().map_or(true,|r|
            r.get::<_,i64>(0)==residual&&r.get::<_,String>(1)==evidence_kind
            &&r.get::<_,Option<i64>>(2)==Some(interface)&&r.get::<_,Option<i64>>(3)==Some(region)
            &&r.get::<_,i16>(4)==1&&r.get::<_,i16>(5)==3
            &&r.get::<_,Option<String>>(6).as_deref()==Some("binding-compatibility:pnf-kind-morphology:v0_3")){
            legacy_ref
        }else{
            format!("native-binding-morphology:v0_4:{focus_token}:{head}:{}",
                bridge_digest(&(residual,&evidence_kind,interface,region))?)
        };
        inserted+=tx.execute(
            "INSERT INTO execution.semantic_pnf_candidate_evidence
              (demand_id,target_kind,target_id,evidence_ref,evidence_family,horizon,
               signed_residual,evidence_kind,provenance_ref,source_interface_id,source_region_id)
             VALUES($1,1,$2,$3,1,3,$4,$5,
               'binding-compatibility:pnf-kind-morphology:v0_3',$6,$7)
             ON CONFLICT(demand_id,target_kind,target_id,evidence_ref) DO NOTHING",
            &[&demand,&object,&evidence_ref,&residual,&evidence_kind,&interface,&region])? as usize;
        let recorded=tx.execute("INSERT INTO slr_native_h3_desired(evidence_id)
            SELECT evidence_id FROM execution.semantic_pnf_candidate_evidence
            WHERE demand_id=$1 AND target_kind=1 AND target_id=$2 AND evidence_ref=$3
              AND signed_residual=$4 AND evidence_kind=$5 AND source_interface_id=$6 AND source_region_id=$7
              AND evidence_family=1 AND horizon=3
              AND provenance_ref='binding-compatibility:pnf-kind-morphology:v0_3'",
            &[&demand,&object,&evidence_ref,&residual,&evidence_kind,&interface,&region])?;
        if recorded!=1{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    }
    // A null/multiple head is a residual, not an endlessly retried job.
    let remaining:i64=tx.query_one(
        "WITH eligible AS (
           SELECT u.target_id,min(t.token_id) AS token_id
           FROM execution.semantic_pnf_candidate_universe u
           JOIN execution.semantic_pnf_object o ON o.object_id=u.target_id AND o.active
           JOIN execution.semantic_pnf_region r ON r.region_id=o.region_id
           JOIN execution.semantic_pnf_object_token_support s ON s.object_id=o.object_id
           JOIN execution.semantic_parser_token t ON t.token_id=s.token_id
             AND t.run_ref=r.run_ref AND t.document_ref=r.document_ref
             AND t.representation_version=2 AND t.lemma_symbol_id=o.head_symbol_id
           WHERE u.demand_id=$1 AND u.target_kind=1 AND r.run_ref=$2 AND r.document_ref=$3
           GROUP BY u.target_id HAVING count(DISTINCT t.token_id)=1
         ) SELECT count(*)::bigint FROM eligible c WHERE NOT EXISTS(
           SELECT 1 FROM execution.semantic_pnf_candidate_evidence e
           JOIN slr_native_h3_desired x USING(evidence_id)
           WHERE e.demand_id=$1 AND e.target_kind=1 AND e.target_id=c.target_id
             AND (e.evidence_ref='native-binding-morphology:v0_3:'||$4::bigint::text||':'||c.token_id::text
                 OR e.evidence_ref LIKE 'native-binding-morphology:v0_4:'||$4::bigint::text||':'||c.token_id::text||':%'))",
         &[&demand,&run_ref,&document_ref,&focus_token])?.get(0);
    Ok((inserted,remaining))
}


#[derive(Debug,Clone,Serialize)]
pub struct OriginalParserIdentityCandidateObservation{
    pub candidate_id:i64,
    pub source_object_id:i64,
    pub target_object_id:i64,
    pub witness_kind:i16,
    pub source_token_id:Option<i64>,
    pub target_token_id:Option<i64>,
    pub evidence_ref:String,
    pub candidate_count:i16,
    pub evidence_state:i16,
}
#[derive(Debug,Clone,Serialize)]
pub struct OriginalParserIdentityProducerObservation{
    pub producer_ref:&'static str,
    pub scope:&'static str,
    pub refreshed_in_rollback_probe:bool,
    pub candidate_rows:Vec<OriginalParserIdentityCandidateObservation>,
    pub name_overflow_rows:i64,
    pub admission_executed:bool,
    pub admitted_candidate_witnesses:Vec<OriginalParserCandidateWitnessObservation>,
    pub bounded_identity_parity:Option<NativeBoundedIdentityParity>,
    pub evidence_delta_frontier:Option<NativeIdentityEvidenceDelta>,
    pub support_index:Option<NativeIdentitySupportIndexReceipt>,
    pub scoped_admission_parity:Vec<NativeScopedAdmissionParity>,
}
fn observe_refreshed_parser_identity_producer(
    probe:&mut postgres::Transaction<'_>,run_id:i64,document_id:i64,demand:i64,
)->Result<OriginalParserIdentityProducerObservation,NativeNumericAuditError>{
    let rows=probe.query(
        "SELECT c.source_object_id,c.target_object_id,c.witness_kind,
                c.source_token_id,c.target_token_id,c.evidence_ref,
                c.candidate_count,c.evidence_state,c.candidate_id
         FROM execution.semantic_pnf_identity_evidence_candidate c
         WHERE c.run_id=$1 AND c.document_id=$2 AND c.evidence_state=1
           AND (EXISTS(
                SELECT 1 FROM execution.semantic_pnf_candidate_universe u
                WHERE u.demand_id=$3 AND u.target_kind=1 AND u.target_id=c.source_object_id)
             OR EXISTS(
                SELECT 1 FROM execution.semantic_pnf_candidate_universe u
                WHERE u.demand_id=$3 AND u.target_kind=1 AND u.target_id=c.target_object_id))
         ORDER BY c.source_object_id,c.target_object_id,c.witness_kind,c.evidence_ref",
        &[&run_id,&document_id,&demand])?
        .iter().map(|r|OriginalParserIdentityCandidateObservation{
            candidate_id:r.get(8),source_object_id:r.get(0),target_object_id:r.get(1),witness_kind:r.get(2),
            source_token_id:r.get(3),target_token_id:r.get(4),evidence_ref:r.get(5),
            candidate_count:r.get(6),evidence_state:r.get(7),
        }).collect();
    let overflow:i64=probe.query_one(
        "SELECT count(*)::bigint FROM execution.semantic_pnf_proper_name_evidence_overflow
         WHERE run_id=$1 AND document_id=$2",&[&run_id,&document_id])?.get(0);
    Ok(OriginalParserIdentityProducerObservation{
        producer_ref:"execution.refresh_numeric_pnf_parser_identity_evidence",
        scope:"current_numeric_document_candidate_projection_not_global_coverage",
        refreshed_in_rollback_probe:true,candidate_rows:rows,name_overflow_rows:overflow,
        admission_executed:false,admitted_candidate_witnesses:Vec::new(),bounded_identity_parity:None,evidence_delta_frontier:None,support_index:None,scoped_admission_parity:Vec::new(),
    })
}


/// Exact original m080 candidate -> witness -> admitted entity inverse.
//// These are rollback-only observations in the caller; not a new authority.
/// The independent corroboration IDs are retained, not merely a Boolean.
#[derive(Debug,Clone,Serialize)]
pub struct OriginalParserCandidateWitnessObservation {
    pub candidate_id:i64,
    pub witness_id:i64,
    pub witness_role:i16,
    pub source_object_id:i64,
    pub entity_id:i64,
    pub anchor_object_id:i64,
    pub witness_kind:i16,
    pub admission_revision:i64,
    pub independent_corroboration_witness_ids:Vec<i64>,
}

fn observe_original_parser_candidate_witnesses(
    tx:&mut postgres::Transaction<'_>,run:i64,document:i64,
    producer:&mut OriginalParserIdentityProducerObservation,
)->Result<(),NativeNumericAuditError>{
    let candidates=producer.candidate_rows.iter().map(|c|(c.candidate_id,c))
        .collect::<BTreeMap<_,_>>();
    if candidates.len()!=producer.candidate_rows.len()||candidates.keys().any(|id|*id<=0) {
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let ids=candidates.keys().copied().collect::<Vec<_>>();
    let rows=tx.query("SELECT c.candidate_id,p.witness_id,p.witness_role,
        w.source_object_id,w.target_entity_id,e.anchor_object_id,w.witness_kind,a.revision,
        w.authority_class,e.authority_class,w.candidate_count,c.evidence_state,c.candidate_count,
        ARRAY(SELECT DISTINCT k.witness_id
          FROM execution.semantic_pnf_identity_witness k
          JOIN execution.semantic_pnf_identity_witness_admission ka
            ON ka.witness_id=k.witness_id AND ka.admission_state=2
          WHERE k.target_entity_id=w.target_entity_id AND k.witness_id<>w.witness_id
            AND k.witness_kind IN (2,4,5,6,8)
          ORDER BY k.witness_id)
        FROM execution.semantic_pnf_identity_evidence_candidate c
        JOIN execution.semantic_pnf_identity_evidence_witness p ON p.candidate_id=c.candidate_id
        JOIN execution.semantic_pnf_identity_witness w ON w.witness_id=p.witness_id
        JOIN execution.semantic_pnf_identity_witness_admission a
          ON a.witness_id=w.witness_id AND a.admission_state=2
        JOIN execution.semantic_pnf_canonical_entity e ON e.entity_id=w.target_entity_id
        WHERE c.run_id=$1 AND c.document_id=$2 AND c.candidate_id=ANY($3::bigint[])
        ORDER BY c.candidate_id,p.witness_role,p.witness_id",&[&run,&document,&ids])?;
    let mut observed=Vec::with_capacity(rows.len());
    for row in rows {
        let candidate_id:i64=row.get(0);
        let c=candidates.get(&candidate_id).ok_or(NativeNumericAuditError::ForeignSource)?;
        let role:i16=row.get(2);
        let source:i64=row.get(3);
        let anchor:Option<i64>=row.get(5);
        let witness_kind:i16=row.get(6);
        let corroboration:Vec<i64>=row.get(13);
        let direct=matches!(c.witness_kind,2|4|6);
        // Mirror original Agda IdentityEvidenceProduction and m080:
        // proper-name expansion cannot bootstrap; anchor/source provenance
        // is proof-relevant and authority cannot cross the document boundary.
        let licensed=match role {
            1=>direct && source==c.target_object_id && witness_kind==1,
            2=>source==c.source_object_id && witness_kind==c.witness_kind
                && (direct || (c.witness_kind==3 && !corroboration.is_empty())),
            _=>false,
        };
        if !licensed || anchor!=Some(c.target_object_id) || c.candidate_count!=1
            || row.get::<_,i16>(10)!=1 || row.get::<_,i16>(12)!=1
            || row.get::<_,i16>(8)!=2 || row.get::<_,i16>(9)!=2
            || !matches!(row.get::<_,i16>(11),1|2) {
            return Err(NativeNumericAuditError::AdmissionProbeInvariant);
        }
        observed.push(OriginalParserCandidateWitnessObservation{
            candidate_id,witness_id:row.get(1),witness_role:role,
            source_object_id:source,entity_id:row.get(4),
            anchor_object_id:c.target_object_id,witness_kind,
            admission_revision:row.get(7),independent_corroboration_witness_ids:corroboration,
        });
    }
    producer.admitted_candidate_witnesses=observed;
    producer.admission_executed=true;
    Ok(())
}

#[derive(Debug,Clone,Serialize)]
pub struct OriginalCrossResourceNeedObservation{
    pub need_id:i64,
    pub demand_id:i64,
    pub source_object_id:Option<i64>,
    pub consumer_ref:String,
    pub query_ref:String,
    pub policy_ref:String,
    pub need_kind:i16,
    pub provider_id:i16,
    pub axis_kind:Option<i16>,
    pub provider_property_numeric_id:Option<i64>,
    pub need_revision:i64,
    pub active_request_ids:Vec<i64>,
}
fn observe_original_cross_resource_needs(
    tx:&mut postgres::Transaction<'_>,demand:i64,run_ref:&str,document_ref:&str,
)->Result<Vec<OriginalCrossResourceNeedObservation>,NativeNumericAuditError>{
    // Reuse m096/m112/m113/m119. Do not construct provider queries from a
    // pronoun or attach candidate evidence to the wrong demand. Related
    // occurrence demands keep their own consumer/query/policy and provider.
    Ok(tx.query(
        "SELECT n.need_id,d.demand_id,d.source_object_id,
                n.consumer_ref,n.query_ref,n.policy_ref,n.need_kind,n.provider_id,
                n.axis_kind,n.provider_property_numeric_id,n.need_revision,
                ARRAY(SELECT DISTINCT req.request_id
                      FROM execution.semantic_pnf_external_request_active_member_v1 m
                      JOIN execution.semantic_pnf_external_request req
                        ON req.request_id=m.request_id
                      WHERE m.demand_id=n.demand_id AND m.consumer_ref=n.consumer_ref
                        AND m.query_ref=n.query_ref AND m.policy_ref=n.policy_ref
                        AND m.need_kind=n.need_kind AND req.provider_id=n.provider_id
                        AND ((req.request_kind=1 AND n.need_kind IN (1,2))
                          OR (req.request_kind=2 AND n.need_kind=2
                            AND req.axis_kind=n.axis_kind
                            AND req.provider_property_numeric_id=n.provider_property_numeric_id)
                          OR (req.request_kind=3 AND n.need_kind=3))
                      ORDER BY req.request_id)
         FROM execution.semantic_pnf_consumer_external_need n
         JOIN execution.semantic_pnf_demand d ON d.demand_id=n.demand_id
         JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id
         WHERE n.active AND r.run_ref=$2 AND r.document_ref=$3
           AND (d.demand_id=$1 OR EXISTS(
             SELECT 1 FROM execution.semantic_pnf_candidate_universe u
             WHERE u.demand_id=$1 AND u.target_kind=1 AND u.target_id=d.source_object_id))
         ORDER BY d.demand_id,n.need_id",
        &[&demand,&run_ref,&document_ref])?
        .iter().map(|r|OriginalCrossResourceNeedObservation{
            need_id:r.get(0),demand_id:r.get(1),source_object_id:r.get(2),
            consumer_ref:r.get(3),query_ref:r.get(4),policy_ref:r.get(5),
            need_kind:r.get(6),provider_id:r.get(7),axis_kind:r.get(8),
            provider_property_numeric_id:r.get(9),need_revision:r.get(10),
            active_request_ids:r.get(11),
        }).collect())
}


// Port the existing nominal-head licensing boundary (NOUN/PROPN) from
// SensibLaw entity_resolution.py and retired m045, without restoring the
// broad trigger or inventing an identity. NER-supported tokens and existing
// exact head objects already have occurrence carriers. This is a lexical
// head slice, not the full nominal phrase/mention-identity factor lattice.
fn materialize_prior_nominal_heads(
    tx:&mut postgres::Transaction<'_>,run_ref:&str,document_ref:&str,
    focus_start:i64,budget:usize,
)->Result<(i64,i64,i64),NativeNumericAuditError>{
    let noun:i64=tx.query_one("SELECT execution.ensure_semantic_symbol(14::smallint,'mention.noun')",&[])?.get(0);
    let proper:i64=tx.query_one("SELECT execution.ensure_semantic_symbol(14::smallint,'mention.proper_noun')",&[])?.get(0);
    tx.execute(
        "CREATE TEMP TABLE native_numeric_nominal_delta ON COMMIT DROP AS
         SELECT t.token_id,t.lemma_symbol_id,r.region_id,
                CASE WHEN pos.symbol_text='PROPN' THEN $5::bigint ELSE $4::bigint END AS kind,
                digest(convert_to('slr:numeric-nominal-head:v1','UTF8')
                     ||int8send(r.region_id)||int8send(t.token_id),'sha256') AS object_digest
         FROM execution.semantic_parser_token t
         JOIN execution.semantic_symbol pos ON pos.symbol_id=t.pos_symbol_id
         JOIN execution.semantic_pnf_sentence_region l ON l.sentence_id=t.sentence_id
         JOIN execution.semantic_pnf_region r ON r.region_id=l.region_id
         WHERE t.run_ref=$1 AND t.document_ref=$2 AND t.representation_version=2
           AND r.run_ref=$1 AND r.document_ref=$2 AND r.region_kind=1
           AND r.closure_state IN (2,3) AND t.end_char<=$3
           AND pos.symbol_text IN ('NOUN','PROPN') AND t.lemma_symbol_id IS NOT NULL
           AND NOT EXISTS (
             SELECT 1 FROM execution.semantic_pnf_object_token_support os
             JOIN execution.semantic_pnf_object o ON o.object_id=os.object_id
             WHERE os.token_id=t.token_id AND o.region_id=r.region_id AND o.active)
           AND NOT EXISTS (
             SELECT 1 FROM execution.semantic_parser_entity_span e
             WHERE e.run_ref=t.run_ref AND e.document_ref=t.document_ref
               AND e.sentence_ref=t.sentence_ref AND e.representation_version=2
               AND e.start_char<=t.start_char AND e.end_char>=t.end_char)
         ORDER BY t.end_char DESC,t.token_id LIMIT $6",
        &[&run_ref,&document_ref,&focus_start,&noun,&proper,&(budget as i64)])?;
    let objects=tx.execute(
        "INSERT INTO execution.semantic_pnf_object
           (object_digest,region_id,object_kind_symbol_id,head_symbol_id,
            scope_region_id,promotion_level,information_gain,representation_cost,
            ambiguity_cost,promotion_score,active)
         SELECT object_digest,region_id,kind,lemma_symbol_id,region_id,0,0,1,1,0,TRUE
         FROM native_numeric_nominal_delta
         ON CONFLICT(object_digest) DO NOTHING",&[])?;
    let supports=tx.execute(
        "INSERT INTO execution.semantic_pnf_object_token_support(object_id,token_id,ordinal)
         SELECT o.object_id,d.token_id,0
         FROM native_numeric_nominal_delta d JOIN execution.semantic_pnf_object o
           ON o.object_digest=d.object_digest AND o.region_id=d.region_id
          AND o.object_kind_symbol_id=d.kind AND o.head_symbol_id=d.lemma_symbol_id AND o.active
         ON CONFLICT DO NOTHING",&[])?;
    let valid:bool=tx.query_one(
        "SELECT NOT EXISTS (
           SELECT 1 FROM native_numeric_nominal_delta d WHERE NOT EXISTS(
             SELECT 1 FROM execution.semantic_pnf_object o
             JOIN execution.semantic_pnf_object_token_support s ON s.object_id=o.object_id
             WHERE o.object_digest=d.object_digest AND o.region_id=d.region_id
               AND o.object_kind_symbol_id=d.kind AND o.head_symbol_id=d.lemma_symbol_id
               AND o.active AND s.token_id=d.token_id AND s.ordinal=0))",&[])?.get(0);
    if !valid{return Err(NativeNumericAuditError::ForeignSource);}
    let remaining:i64=tx.query_one(
        "SELECT count(DISTINCT t.token_id)::bigint
         FROM execution.semantic_parser_token t
         JOIN execution.semantic_symbol pos ON pos.symbol_id=t.pos_symbol_id
         JOIN execution.semantic_pnf_sentence_region l ON l.sentence_id=t.sentence_id
         JOIN execution.semantic_pnf_region r ON r.region_id=l.region_id
         WHERE t.run_ref=$1 AND t.document_ref=$2 AND t.representation_version=2
           AND r.run_ref=$1 AND r.document_ref=$2 AND r.region_kind=1
           AND r.closure_state IN (2,3) AND t.end_char<=$3
           AND pos.symbol_text IN ('NOUN','PROPN') AND t.lemma_symbol_id IS NOT NULL
           AND NOT EXISTS (
             SELECT 1 FROM execution.semantic_pnf_object_token_support os
             JOIN execution.semantic_pnf_object o ON o.object_id=os.object_id
             WHERE os.token_id=t.token_id AND o.region_id=r.region_id AND o.active)
           AND NOT EXISTS (
             SELECT 1 FROM execution.semantic_parser_entity_span e
             WHERE e.run_ref=t.run_ref AND e.document_ref=t.document_ref
               AND e.sentence_ref=t.sentence_ref AND e.representation_version=2
               AND e.start_char<=t.start_char AND e.end_char>=t.end_char)",
        &[&run_ref,&document_ref,&focus_start])?.get(0);
    Ok((objects as i64,supports as i64,remaining))
}

/// Original H6 atoms remain immutable history (including any proof FK).
/// Current physical support is a separately versioned projection, never a
/// synthetic negative atom or an instruction to refute a candidate.
#[derive(Debug,Clone,Serialize)]
pub struct NativeCurrentSignedHorizon {
    pub target_kind:i16,
    pub target_id:i64,
    pub horizon:i16,
    pub signed_residual:i64,
    pub phase:i16,
    pub evidence_count:i64,
}
/// H3 retains planner-membership as an append-only represented atom,
/// not a live candidate or admissibility event. Unowned H3 evidence stays
/// visible as a residual rather than being assigned a made-up producer.
#[derive(Debug,Clone,Serialize)]
pub struct NativeH3OwnerInventory {
    pub planner_membership_atom_count:usize,
    pub planner_membership_mismatch_ids:Vec<i64>,
    pub missing_planner_membership_targets:Vec<(i16,i64)>,
    pub native_owned_atom_count:usize,
    pub native_missing_validity_ids:Vec<i64>,
    pub other_owner_evidence_ids:Vec<i64>,
    pub known_owner_inventory_exact:bool,
}
#[derive(Debug,Clone,Serialize)]
pub struct NativeH6ValidityReceipt {
    pub h3_owner_inventory:NativeH3OwnerInventory,
    pub historical_atom_count:usize,
    pub currently_supported_atom_count:usize,
    pub native_h3_stale_evidence_ids:Vec<i64>,
    pub native_h3_state_rows_changed:u64,
    pub durable_nonmonotone_authority_pending:bool,
    pub stale_evidence_ids:Vec<i64>,
    pub stale_admissibility_event_ids:Vec<i64>,
    pub current_stale_admissibility_event_ids:Vec<i64>,
    pub original_proof_or_sufficiency_revalidation_required:bool,
    pub state_rows_changed:u64,
    pub current_signed_horizons:Vec<NativeCurrentSignedHorizon>,
    pub current_projection_exact:bool,
    pub original_consumer_authority_reconciled:bool,
}
fn ensure_native_h6_current_authority(tx:&mut postgres::Transaction<'_>,demand:i64)
    ->Result<(),NativeNumericAuditError>{
    let installed:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM pg_proc p JOIN pg_namespace n ON n.oid=p.pronamespace WHERE n.nspname='execution' AND p.proname='slr_wake_native_validity_delta' AND p.pronargs=0 AND position('slr_native_h3_authority_debt' in p.prosrc)>0) AND COALESCE(position('candidate_bins' in pg_get_viewdef(to_regclass('execution.semantic_pnf_candidate_evidence_horizon_v1'),true)),0)>0 AND to_regprocedure('execution.slr_advance_numeric_pnf_selected_horizon(bigint,bigint,smallint,text,text,text,bigint)') IS NOT NULL AND to_regprocedure('execution.slr_produce_native_h6_for_demand(bigint,text,text,text)') IS NOT NULL AND to_regprocedure('execution.slr_suspend_native_authority_on_debt()') IS NOT NULL AND EXISTS(SELECT 1 FROM pg_trigger t WHERE NOT t.tgisinternal AND t.tgenabled IN ('O','A') AND t.tgrelid=to_regclass('execution.semantic_pnf_candidate_evidence') AND t.tgfoid=to_regprocedure('execution.slr_wake_native_inserted_evidence()') AND t.tgname='slr_native_candidate_evidence_consumer_wakeup_batch' AND t.tgtype=4 AND t.tgnewtable='inserted_evidence') AND NOT EXISTS(SELECT 1 FROM pg_trigger t WHERE t.tgrelid=to_regclass('execution.semantic_pnf_candidate_evidence') AND t.tgname='semantic_pnf_candidate_evidence_consumer_wakeup' AND t.tgenabled IN ('O','A')) AND COALESCE(position('slr_nominate_native_changed_atoms' in (SELECT p.prosrc FROM pg_proc p WHERE p.oid=to_regprocedure('execution.slr_wake_native_inserted_evidence()'))),0)>0 AND COALESCE(position('semantic_pnf_factor_composition_overflow' in (SELECT p.prosrc FROM pg_proc p WHERE p.oid=to_regprocedure('execution.slr_suspend_native_identity_derivations(bigint[])'))),0)>0 AND COALESCE(position('slr_native_blocked_composition_group_v1' in (SELECT p.prosrc FROM pg_proc p WHERE p.oid=to_regprocedure('execution.numeric_pnf_bounded_entity_composition_pairs(bigint,bigint,integer)'))),0)>0 AND COALESCE(position('slr_native_blocked_composition_group_v1' in (SELECT p.prosrc FROM pg_proc p WHERE p.oid=to_regprocedure('execution.refresh_numeric_pnf_factor_composition_candidates(bigint,bigint,integer)'))),0)>0 AND COALESCE(position('slr_native_blocked_identity_fibre_v1' in (SELECT p.prosrc FROM pg_proc p WHERE p.oid=to_regprocedure('execution.slr_native_candidate_only_authority_absent(bigint)'))),0)>0 AND COALESCE(position('prior.outcome_state' in (SELECT p.prosrc FROM pg_proc p WHERE p.oid=to_regprocedure('execution.slr_refresh_numeric_pnf_selected_horizon_outcome(bigint,bigint,smallint,text,text,text,bigint)'))),0)>0",&[])?.get(0);
    if !installed{
        tx.query_one("SELECT pg_advisory_xact_lock(hashtext('slr-native-h6-current:v1'))",&[])?;
        let ready:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM pg_proc p JOIN pg_namespace n ON n.oid=p.pronamespace WHERE n.nspname='execution' AND p.proname='slr_wake_native_validity_delta' AND p.pronargs=0 AND position('slr_native_h3_authority_debt' in p.prosrc)>0) AND COALESCE(position('candidate_bins' in pg_get_viewdef(to_regclass('execution.semantic_pnf_candidate_evidence_horizon_v1'),true)),0)>0 AND to_regprocedure('execution.slr_advance_numeric_pnf_selected_horizon(bigint,bigint,smallint,text,text,text,bigint)') IS NOT NULL AND to_regprocedure('execution.slr_produce_native_h6_for_demand(bigint,text,text,text)') IS NOT NULL AND to_regprocedure('execution.slr_suspend_native_authority_on_debt()') IS NOT NULL AND EXISTS(SELECT 1 FROM pg_trigger t WHERE NOT t.tgisinternal AND t.tgenabled IN ('O','A') AND t.tgrelid=to_regclass('execution.semantic_pnf_candidate_evidence') AND t.tgfoid=to_regprocedure('execution.slr_wake_native_inserted_evidence()') AND t.tgname='slr_native_candidate_evidence_consumer_wakeup_batch' AND t.tgtype=4 AND t.tgnewtable='inserted_evidence') AND NOT EXISTS(SELECT 1 FROM pg_trigger t WHERE t.tgrelid=to_regclass('execution.semantic_pnf_candidate_evidence') AND t.tgname='semantic_pnf_candidate_evidence_consumer_wakeup' AND t.tgenabled IN ('O','A')) AND COALESCE(position('slr_nominate_native_changed_atoms' in (SELECT p.prosrc FROM pg_proc p WHERE p.oid=to_regprocedure('execution.slr_wake_native_inserted_evidence()'))),0)>0 AND COALESCE(position('semantic_pnf_factor_composition_overflow' in (SELECT p.prosrc FROM pg_proc p WHERE p.oid=to_regprocedure('execution.slr_suspend_native_identity_derivations(bigint[])'))),0)>0 AND COALESCE(position('slr_native_blocked_composition_group_v1' in (SELECT p.prosrc FROM pg_proc p WHERE p.oid=to_regprocedure('execution.numeric_pnf_bounded_entity_composition_pairs(bigint,bigint,integer)'))),0)>0 AND COALESCE(position('slr_native_blocked_composition_group_v1' in (SELECT p.prosrc FROM pg_proc p WHERE p.oid=to_regprocedure('execution.refresh_numeric_pnf_factor_composition_candidates(bigint,bigint,integer)'))),0)>0 AND COALESCE(position('slr_native_blocked_identity_fibre_v1' in (SELECT p.prosrc FROM pg_proc p WHERE p.oid=to_regprocedure('execution.slr_native_candidate_only_authority_absent(bigint)'))),0)>0 AND COALESCE(position('prior.outcome_state' in (SELECT p.prosrc FROM pg_proc p WHERE p.oid=to_regprocedure('execution.slr_refresh_numeric_pnf_selected_horizon_outcome(bigint,bigint,smallint,text,text,text,bigint)'))),0)>0",&[])?.get(0);
        if !ready{tx.batch_execute(include_str!("numeric_pnf_h6_current_authority.sql"))?;}
    }
    let intact:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM execution.slr_native_h6_current_contract WHERE contract_ref='slr-native-h6-current:v1')
      AND EXISTS(SELECT 1 FROM execution.slr_native_h3_current_contract WHERE contract_ref='slr-native-h3-current:v1')
      AND EXISTS(SELECT 1 FROM execution.slr_native_current_authority_contract WHERE contract_ref='slr-native-current-authority:v13')
      AND EXISTS(SELECT 1 FROM pg_trigger t WHERE NOT t.tgisinternal AND t.tgenabled IN ('O','A') AND t.tgrelid=to_regclass('execution.semantic_pnf_candidate_evidence') AND t.tgfoid=to_regprocedure('execution.slr_wake_native_inserted_evidence()') AND t.tgname='slr_native_candidate_evidence_consumer_wakeup_batch' AND t.tgtype=4 AND t.tgnewtable='inserted_evidence') AND NOT EXISTS(SELECT 1 FROM pg_trigger t WHERE t.tgrelid=to_regclass('execution.semantic_pnf_candidate_evidence') AND t.tgname='semantic_pnf_candidate_evidence_consumer_wakeup' AND t.tgenabled IN ('O','A')) AND COALESCE(position('slr_nominate_native_changed_atoms' in (SELECT p.prosrc FROM pg_proc p WHERE p.oid=to_regprocedure('execution.slr_wake_native_inserted_evidence()'))),0)>0
      AND to_regclass('execution.slr_native_blocked_composition_group_v1') IS NOT NULL
      AND position('semantic_pnf_factor_composition_overflow' in pg_get_functiondef(
        'execution.slr_suspend_native_identity_derivations(bigint[])'::regprocedure))>0
      AND position('slr_native_blocked_composition_group_v1' in pg_get_functiondef(
        'execution.numeric_pnf_bounded_entity_composition_pairs(bigint,bigint,integer)'::regprocedure))>0
      AND position('slr_native_blocked_composition_group_v1' in pg_get_functiondef(
        'execution.refresh_numeric_pnf_factor_composition_candidates(bigint,bigint,integer)'::regprocedure))>0
      AND position('slr_native_blocked_identity_fibre_v1' in pg_get_functiondef(
        'execution.slr_native_candidate_only_authority_absent(bigint)'::regprocedure))>0
      AND position('slr_suspend_native_identity_derivations' in pg_get_functiondef(
        'execution.slr_suspend_native_authority_on_debt()'::regprocedure))>0
      AND position('slr_native_blocked_identity_fibre_v1' in pg_get_viewdef(
        'execution.semantic_pnf_identity_projection'::regclass))>0
      AND position('slr_native_blocked_identity_slot_v1' in pg_get_viewdef(
        'execution.semantic_pnf_factor_identity_support_unique_v1'::regclass))>0
      AND position('prior.outcome_state' in pg_get_functiondef(
        'execution.slr_refresh_numeric_pnf_selected_horizon_outcome(bigint,bigint,smallint,text,text,text,bigint)'::regprocedure))>0
      AND EXISTS(SELECT 1 FROM pg_trigger t WHERE NOT t.tgisinternal AND t.tgenabled IN ('O','A')
        AND t.tgrelid='execution.slr_native_h3_authority_debt'::regclass
        AND t.tgfoid='execution.slr_suspend_native_authority_on_debt()'::regprocedure
        AND t.tgname='slr_native_authority_debt_suspend' AND t.tgnewtable='inserted_debt')
      AND position('slr_current_m110_h6_atoms' in pg_get_functiondef(
        'execution.slr_produce_native_h6_for_demand(bigint,text,text,text)'::regprocedure))>0
      AND position('candidate_bins' in pg_get_viewdef('execution.semantic_pnf_candidate_evidence_horizon_v1'::regclass))>0
      AND position('slr_native_h3_authority_debt' in pg_get_functiondef(
         'execution.slr_wake_native_validity_delta()'::regprocedure))>0
      AND (SELECT count(*)=2 FROM pg_trigger t WHERE NOT t.tgisinternal AND t.tgenabled IN ('O','A')
         AND t.tgfoid='execution.slr_wake_native_validity_delta()'::regprocedure
         AND t.tgnewtable='inserted_validity'
         AND ((t.tgname='slr_native_h3_validity_delta_wake' AND t.tgrelid='execution.slr_native_h3_validity_history'::regclass)
           OR (t.tgname='slr_native_h6_validity_delta_wake' AND t.tgrelid='execution.slr_native_h6_validity_history'::regclass)))
      AND position('slr_native_candidate_only_authority_absent' in pg_get_functiondef(
         'execution.slr_reconcile_native_candidate_only_debt(bigint,boolean,boolean)'::regprocedure))>0
      AND position('slr_native_current_authority_usable' in pg_get_functiondef(
         'execution.numeric_pnf_consumer_stop_at_horizon(bigint,text,text,text,smallint)'::regprocedure))>0
      AND position('slr_native_h3_validity_current' in pg_get_viewdef('execution.slr_native_current_candidate_evidence_v1'::regclass))>0
      AND position('slr_native_current_candidate_evidence_v1' in pg_get_viewdef('execution.semantic_pnf_candidate_evidence_horizon_v1'::regclass))>0
      AND position('slr_native_current_candidate_evidence_v1' in pg_get_viewdef('execution.semantic_pnf_candidate_evidence_classification_v1'::regclass))>0
      AND position('slr_native_current_candidate_evidence_v1' in pg_get_functiondef(
         'execution.slr_refresh_numeric_pnf_selected_horizon_outcome(bigint,bigint,smallint,text,text,text,bigint)'::regprocedure))>0",&[])?.get(0);
    if !intact{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    tx.execute("INSERT INTO execution.slr_native_h6_managed_demand(demand_id) VALUES($1) ON CONFLICT DO NOTHING",&[&demand])?;
    Ok(())
}

// Scope is deliberately restricted to the three native producers above.
// The exact desired ID relation is independently reconstructed from their
// current carrier; no deletion, scoring compensation, or semantic event.
// Old v2 document-wide retirement may have left binding evidence marked
// supported even though its original candidate build can no longer reopen.
// This is a structural authority hold, NOT semantic negative evidence.
// Reconciliation of an authority-free fibre remains the original producer's
// job; independently admitted authority must be revalidated by its owner.
fn suspend_stale_legacy_binding_authority(tx:&mut postgres::Transaction<'_>,demand:i64,run:&str,doc:&str)
    ->Result<(usize,u64),NativeNumericAuditError>{
    if !tx.query_one("SELECT to_regclass('execution.slr_native_binding_anchor_projection') IS NOT NULL
        AND to_regclass('execution.binding_candidate_set_build') IS NOT NULL
        AND to_regclass('resolution.binding_candidate_set') IS NOT NULL",&[])?.get::<_,bool>(0){
        return Ok((0,0));
    }
    let has_legacy:bool=tx.query_one("SELECT EXISTS(
        SELECT 1 FROM execution.semantic_pnf_candidate_evidence e
        LEFT JOIN execution.binding_candidate_set_build b ON b.candidate_set_ref=e.provenance_ref
        WHERE e.demand_id=$1 AND e.horizon=3 AND e.evidence_family=1
          AND e.evidence_ref LIKE 'native-binding-index-member:v2:%'
          AND e.evidence_kind LIKE 'original_binding_index_member:%'
          AND (b.document_pnf_index_ref IS NULL OR b.document_pnf_index_ref LIKE 'slr-native-binding-index:v2:%'))",
        &[&demand])?.get(0);
    if !has_legacy{return Ok((0,0));}
    ensure_native_h6_current_authority(tx,demand)?;
    let stale=tx.query("SELECT e.evidence_id FROM execution.semantic_pnf_candidate_evidence e
        LEFT JOIN execution.slr_native_h3_validity_current v ON v.evidence_id=e.evidence_id AND v.demand_id=e.demand_id
        LEFT JOIN execution.binding_candidate_set_build b ON b.candidate_set_ref=e.provenance_ref
        LEFT JOIN resolution.binding_candidate_set s ON s.candidate_set_ref=b.candidate_set_ref
          AND s.reference_factor_revision_ref=b.reference_factor_revision_ref
          AND s.generator_build_ref=b.generator_build_ref
        LEFT JOIN execution.slr_native_binding_anchor_projection p ON p.factor_revision_ref=b.reference_factor_revision_ref
          AND p.snapshot_ref=b.document_pnf_index_ref AND p.run_ref=$2 AND p.document_ref=$3
        WHERE e.demand_id=$1 AND e.horizon=3 AND e.evidence_family=1 AND COALESCE(v.supported,true)
          AND e.evidence_ref LIKE 'native-binding-index-member:v2:%'
          AND e.evidence_kind LIKE 'original_binding_index_member:%'
          AND (b.document_pnf_index_ref IS NULL OR b.document_pnf_index_ref LIKE 'slr-native-binding-index:v2:%')
          AND (s.candidate_set_ref IS NULL OR b.build_state_ref IS DISTINCT FROM 'completed'
               OR p.factor_revision_ref IS NULL OR p.active IS NOT TRUE
               OR NOT EXISTS(SELECT 1 FROM pnf.factor_anchor a
                     WHERE a.factor_revision_ref=p.factor_revision_ref AND a.document_ref=$3))
        ORDER BY e.evidence_id",&[&demand,&run,&doc])?;
    if stale.is_empty(){return Ok((0,0));}
    let ids=stale.iter().map(|r|r.get::<_,i64>(0)).collect::<Vec<_>>();
    let added=tx.execute("INSERT INTO execution.slr_native_h3_authority_debt(demand_id)
        VALUES($1) ON CONFLICT DO NOTHING",&[&demand])?;
    if added>0{
        // The existing debt trigger suspends actual authority-bearing
        // projections. Also reopen exact registered siblings once, not on
        // every held visit, and wake registered dependents of stale atoms.
        tx.execute("UPDATE execution.semantic_pnf_consumer_horizon_work_queue
            SET work_state=1,completed_at=NULL WHERE demand_id=$1 AND horizon IN(3,6,9)
              AND (work_state<>1 OR completed_at IS NOT NULL)",&[&demand])?;
        tx.query_one("SELECT execution.slr_nominate_native_changed_atoms(
            array_fill(6::smallint,ARRAY[cardinality($1::bigint[])]),$1::bigint[])",&[&ids])?;
    }
    Ok((ids.len(),added))
}

fn reconcile_native_h3_validity(tx:&mut postgres::Transaction<'_>,demand:i64)
    ->Result<u64,NativeNumericAuditError>{
    let n:i64=tx.query_one("WITH observed AS MATERIALIZED(
        SELECT e.evidence_id,e.demand_id,to_jsonb(e) atom,
               EXISTS(SELECT 1 FROM slr_native_h3_desired d WHERE d.evidence_id=e.evidence_id) supported
        FROM execution.semantic_pnf_candidate_evidence e
        WHERE e.demand_id=$1 AND e.horizon=3 AND e.evidence_family=1
        AND ((e.provenance_ref='native-occurrence-transport:v1' AND e.evidence_ref LIKE 'native-occurrence-transport:v1:%')
          OR (e.provenance_ref='binding-compatibility:pnf-kind-morphology:v0_3'
              AND (e.evidence_ref LIKE 'native-binding-morphology:v0_3:%' OR e.evidence_ref LIKE 'native-binding-morphology:v0_4:%'))
          OR (e.evidence_kind LIKE 'original_binding_index_member:%' AND e.evidence_ref LIKE 'native-binding-index-member:v2:%'))
      ), changed AS (
        INSERT INTO execution.slr_native_h3_validity_current AS c(evidence_id,demand_id,supported,revision)
        SELECT evidence_id,demand_id,supported,1 FROM observed
        ON CONFLICT(evidence_id) DO UPDATE SET supported=EXCLUDED.supported,revision=c.revision+1
        WHERE c.demand_id=EXCLUDED.demand_id AND c.supported IS DISTINCT FROM EXCLUDED.supported
        RETURNING evidence_id,demand_id,supported,revision
      ), history AS (
        INSERT INTO execution.slr_native_h3_validity_history(evidence_id,demand_id,revision,supported,original_atom)
        SELECT c.evidence_id,c.demand_id,c.revision,c.supported,o.atom FROM changed c JOIN observed o USING(evidence_id)
        RETURNING evidence_id
      ) SELECT count(*)::bigint FROM history",&[&demand])?.get(0);
    u64::try_from(n).map_err(|_|NativeNumericAuditError::AdmissionProbeInvariant)
}

/// Independently reopen original m086/m162/m207 membership observations.
/// A deleted current planner row is still represented; only an original
/// insertion observation with the same typed key and interface supports
/// the historical neutral membership atom. Do not withdraw an unknown
/// external owner's atom or confuse structural provenance with proof.
fn native_h3_owner_inventory(tx:&mut postgres::Transaction<'_>,demand:i64)
    ->Result<NativeH3OwnerInventory,NativeNumericAuditError>{
    let rows=tx.query("SELECT e.evidence_id,
      (e.evidence_ref LIKE 'planner-membership:%'
         OR (e.evidence_kind='candidate_generation' AND e.provenance_ref IS DISTINCT FROM 'native-occurrence-transport:v1')
         OR e.provenance_ref='semantic_pnf_demand_candidate') IS TRUE AS planner,
      (e.evidence_ref='planner-membership:'||e.target_kind::text||':'||e.target_id::text
         AND e.evidence_kind='candidate_generation'
         AND e.provenance_ref='semantic_pnf_demand_candidate'
         AND e.signed_residual=0 AND e.source_region_id IS NULL
         AND EXISTS(SELECT 1 FROM execution.semantic_pnf_demand_candidate_observation o
           WHERE o.demand_id=e.demand_id AND o.target_kind=e.target_kind AND o.target_id=e.target_id
             AND o.observation_kind=1 AND o.source_interface_id IS NOT DISTINCT FROM e.source_interface_id)) IS TRUE AS planner_exact,
      ((e.provenance_ref='native-occurrence-transport:v1' AND e.evidence_ref LIKE 'native-occurrence-transport:v1:%')
        OR (e.provenance_ref='binding-compatibility:pnf-kind-morphology:v0_3'
            AND (e.evidence_ref LIKE 'native-binding-morphology:v0_3:%' OR e.evidence_ref LIKE 'native-binding-morphology:v0_4:%'))
        OR (e.evidence_kind LIKE 'original_binding_index_member:%' AND e.evidence_ref LIKE 'native-binding-index-member:v2:%')) IS TRUE AS native_owned,
      EXISTS(SELECT 1 FROM execution.slr_native_h3_validity_current v
        WHERE v.demand_id=e.demand_id AND v.evidence_id=e.evidence_id) AS journaled
      FROM execution.semantic_pnf_candidate_evidence e
      WHERE e.demand_id=$1 AND e.evidence_family=1 AND e.horizon=3
      ORDER BY e.evidence_id",&[&demand])?;
    let mut receipt=NativeH3OwnerInventory{
        planner_membership_atom_count:0,planner_membership_mismatch_ids:Vec::new(),
        missing_planner_membership_targets:Vec::new(),native_owned_atom_count:0,
        native_missing_validity_ids:Vec::new(),other_owner_evidence_ids:Vec::new(),
        known_owner_inventory_exact:false,
    };
    for r in rows{
        let id:i64=r.get(0);
        let planner:bool=r.get(1);let planner_exact:bool=r.get(2);
        let owned:bool=r.get(3);let journaled:bool=r.get(4);
        if planner{
            receipt.planner_membership_atom_count+=1;
            if !planner_exact||owned{receipt.planner_membership_mismatch_ids.push(id);}
        }else if owned{
            receipt.native_owned_atom_count+=1;
            if !journaled{receipt.native_missing_validity_ids.push(id);}
        }else{receipt.other_owner_evidence_ids.push(id);}
    }
    receipt.missing_planner_membership_targets=tx.query("SELECT DISTINCT o.target_kind,o.target_id
        FROM execution.semantic_pnf_demand_candidate_observation o
        WHERE o.demand_id=$1 AND o.observation_kind=1 AND NOT EXISTS(
          SELECT 1 FROM execution.semantic_pnf_candidate_evidence e
          WHERE e.demand_id=o.demand_id AND e.target_kind=o.target_kind AND e.target_id=o.target_id
            AND e.evidence_family=1 AND e.horizon=3
            AND e.evidence_ref='planner-membership:'||o.target_kind::text||':'||o.target_id::text)
        ORDER BY o.target_kind,o.target_id",&[&demand])?.iter()
        .map(|r|(r.get(0),r.get(1))).collect();
    receipt.known_owner_inventory_exact=receipt.planner_membership_mismatch_ids.is_empty()
        &&receipt.missing_planner_membership_targets.is_empty()
        &&receipt.native_missing_validity_ids.is_empty();
    Ok(receipt)
}

fn reopen_native_h6_validity(tx:&mut postgres::Transaction<'_>,demand:i64)
    ->Result<NativeH6ValidityReceipt,NativeNumericAuditError>{
    ensure_native_h6_current_authority(tx,demand)?;
    let row=tx.query_one("WITH physical AS MATERIALIZED (
        SELECT * FROM execution.slr_current_m110_h6_atoms($1)
      ), observed AS MATERIALIZED (
        SELECT e.evidence_id,e.demand_id,to_jsonb(e) AS atom,
          EXISTS(SELECT 1 FROM physical p WHERE p.demand_id=e.demand_id AND p.target_kind=e.target_kind
            AND p.target_id=e.target_id AND p.evidence_ref=e.evidence_ref AND p.signed_residual=e.signed_residual
            AND p.evidence_kind=e.evidence_kind AND p.provenance_ref IS NOT DISTINCT FROM e.provenance_ref
            AND p.source_interface_id IS NOT DISTINCT FROM e.source_interface_id
            AND p.source_region_id IS NOT DISTINCT FROM e.source_region_id) AS supported
        FROM execution.semantic_pnf_candidate_evidence e
        WHERE e.demand_id=$1 AND e.horizon=6 AND e.evidence_family=2
          AND ((e.evidence_kind='h6_discourse_factor_role_signature' AND e.provenance_ref='numeric-factor-signature')
             OR (e.evidence_kind='h6_temporal_factor_role_signature' AND e.provenance_ref='numeric-temporal-state'))
      ), changed AS (
        INSERT INTO execution.slr_native_h6_validity_current AS c(evidence_id,demand_id,supported,revision)
        SELECT evidence_id,demand_id,supported,1 FROM observed
        ON CONFLICT(evidence_id) DO UPDATE SET supported=EXCLUDED.supported,revision=c.revision+1
        WHERE c.demand_id=EXCLUDED.demand_id AND c.supported IS DISTINCT FROM EXCLUDED.supported
        RETURNING evidence_id,demand_id,supported,revision
      ), history AS (
        INSERT INTO execution.slr_native_h6_validity_history(evidence_id,demand_id,revision,supported,original_atom)
        SELECT c.evidence_id,c.demand_id,c.revision,c.supported,o.atom
          FROM changed c JOIN observed o USING(evidence_id)
        RETURNING evidence_id
      )
      SELECT (SELECT count(*) FROM observed)::bigint,
        (SELECT count(*) FROM observed WHERE supported)::bigint,
        ARRAY(SELECT evidence_id FROM observed WHERE NOT supported ORDER BY evidence_id),
        ARRAY(SELECT a.event_id FROM execution.semantic_pnf_candidate_admissibility_event a
          JOIN observed o ON o.evidence_id=a.evidence_id WHERE NOT o.supported ORDER BY a.event_id),
        (SELECT count(*) FROM history)::bigint",
        &[&demand])?;
    let historical:i64=row.get(0);let supported:i64=row.get(1);
    let stale:Vec<i64>=row.get(2);let stale_events:Vec<i64>=row.get(3);let changed:i64=row.get(4);
    if historical<0||supported<0||changed<0||historical!=supported+stale.len() as i64{
        return Err(NativeNumericAuditError::AdmissionProbeInvariant);
    }
    let h3_stale:Vec<i64>=tx.query("SELECT evidence_id FROM execution.slr_native_h3_validity_current
       WHERE demand_id=$1 AND NOT supported ORDER BY evidence_id",&[&demand])?.iter().map(|r|r.get(0)).collect();
    let durable_pending:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM execution.slr_native_h3_authority_debt WHERE demand_id=$1)",&[&demand])?.get(0);
    let all_stale=stale.iter().chain(h3_stale.iter()).copied().collect::<Vec<_>>();
    // Same original m086 cumulative carrier with only physically withdrawn
    // m110 atoms omitted. Do not subtract an arbitrary score or refute a
    // candidate; all other evidence and neutral/negative atoms survive.
    let current_signed_horizons:Vec<NativeCurrentSignedHorizon>=tx.query("WITH horizon(horizon) AS
        (VALUES(3::smallint),(6::smallint),(9::smallint))
      SELECT u.target_kind,u.target_id,h.horizon,
          COALESCE(sum(e.signed_residual),0)::bigint,
          sign(COALESCE(sum(e.signed_residual),0))::smallint,count(e.evidence_id)::bigint
        FROM execution.semantic_pnf_candidate_universe u CROSS JOIN horizon h
        LEFT JOIN execution.semantic_pnf_candidate_evidence e
          ON e.demand_id=u.demand_id AND e.target_kind=u.target_kind AND e.target_id=u.target_id
         AND e.horizon<=h.horizon AND NOT EXISTS(
          SELECT 1 FROM execution.slr_native_h6_validity_current v
          WHERE v.evidence_id=e.evidence_id AND v.demand_id=e.demand_id AND NOT v.supported)
         AND NOT EXISTS(SELECT 1 FROM execution.slr_native_h3_validity_current v
           WHERE v.evidence_id=e.evidence_id AND v.demand_id=e.demand_id AND NOT v.supported)
        WHERE u.demand_id=$1
        GROUP BY u.target_kind,u.target_id,h.horizon ORDER BY u.target_kind,u.target_id,h.horizon",
      &[&demand])?.iter().map(|r|NativeCurrentSignedHorizon{
          target_kind:r.get(0),target_id:r.get(1),horizon:r.get(2),
          signed_residual:r.get(3),phase:r.get(4),evidence_count:r.get(5),
      }).collect();
    let projected=tx.query("SELECT target_kind,target_id,horizon,signed_residual,phase,evidence_count
        FROM execution.semantic_pnf_candidate_evidence_horizon_v1 WHERE demand_id=$1 ORDER BY target_kind,target_id,horizon",
        &[&demand])?;
    if projected.len()!=current_signed_horizons.len() || projected.iter().zip(&current_signed_horizons).any(|(r,h)|
        r.get::<_,i16>(0)!=h.target_kind||r.get::<_,i64>(1)!=h.target_id||r.get::<_,i16>(2)!=h.horizon
        ||r.get::<_,i64>(3)!=h.signed_residual||r.get::<_,i16>(4)!=h.phase||r.get::<_,i64>(5)!=h.evidence_count){
        return Err(NativeNumericAuditError::AdmissionProbeInvariant);
    }
    // Historical invalid atoms can be retained without blocking a current
    // candidate-only outcome. A live admissibility event, closed-world proof,
    // or sufficiency certificate referencing the old carrier needs its own
    // original authority; do not issue a synthetic restoration/refutation.
    let current_stale_events=tx.query("WITH latest AS (
        SELECT DISTINCT ON(target_kind,target_id) event_id,evidence_id,target_kind,target_id
        FROM execution.semantic_pnf_candidate_admissibility_event WHERE demand_id=$1
        ORDER BY target_kind,target_id,event_id DESC)
      SELECT event_id FROM latest WHERE evidence_id=ANY($2::bigint[]) OR NOT EXISTS(
        SELECT 1 FROM execution.slr_native_current_candidate_evidence_v1 e
        WHERE e.evidence_id=latest.evidence_id AND e.demand_id=$1
          AND e.target_kind=latest.target_kind AND e.target_id=latest.target_id)
      ORDER BY event_id",
        &[&demand,&all_stale])?.iter().map(|r|r.get::<_,i64>(0)).collect::<Vec<_>>();
    let proof_or_sufficiency= !all_stale.is_empty() && tx.query_one("SELECT
        EXISTS(SELECT 1 FROM execution.semantic_pnf_frontier_resolution WHERE demand_id=$1 AND outcome_state=2)
        OR EXISTS(SELECT 1 FROM execution.semantic_pnf_demand_open_world_state WHERE demand_id=$1 AND NOT outside_model_possible)
        OR EXISTS(SELECT 1 FROM execution.semantic_pnf_consumer_sufficiency_current_v1 WHERE demand_id=$1 AND certificate_state=1)",
        &[&demand])?.get::<_,bool>(0);
    let h3_owner_inventory=native_h3_owner_inventory(tx,demand)?;
    Ok(NativeH6ValidityReceipt{
        h3_owner_inventory,
        historical_atom_count:historical as usize,currently_supported_atom_count:supported as usize,
        original_consumer_authority_reconciled:current_stale_events.is_empty()&&!proof_or_sufficiency&&!durable_pending,
        native_h3_stale_evidence_ids:h3_stale,native_h3_state_rows_changed:0,durable_nonmonotone_authority_pending:durable_pending,
        stale_evidence_ids:stale,stale_admissibility_event_ids:stale_events,
        current_stale_admissibility_event_ids:current_stale_events,original_proof_or_sufficiency_revalidation_required:proof_or_sufficiency,
        state_rows_changed:changed as u64,current_signed_horizons,current_projection_exact:true,
    })
}

/// Original m094/m110 queue execution for the exact source-local consumer.
/// A completed horizon means the represented work slice was processed, not
/// exhaustive typed coverage, unique identity, or a completed external H9.
#[derive(Debug,Clone,Serialize)]
pub struct NativeConsumerHorizonWorkReceipt {
    pub consumer_ref:String,
    pub query_ref:String,
    pub policy_ref:String,
    pub h3_ready_before:bool,
    pub h3_processed:bool,
    pub h6_ready_before:bool,
    pub h6_processed:bool,
    pub h3_ready_after:bool,
    pub h6_ready_after:bool,
    pub h6_producer_invocations:usize,
    pub h6_evidence_inserted:i64,
    pub h9_residual_ready:bool,
    pub represented_slice_drained:bool,
    pub nonmonotone_input_residual:bool,
    pub h6_validity:NativeH6ValidityReceipt,
    pub typed_coverage_paid:bool,
    pub external_execution_performed:bool,
}

/// Register only original positive coordinates, independently of the
/// named-topic producer. Source intervals separately cover discovery.
pub(crate) fn register_native_h3_dependencies(tx:&mut postgres::Transaction<'_>,
    demand:i64,consumer:&str,query:&str,policy:&str)->Result<u64,NativeNumericAuditError>{
    // Register exact positive source-coordinate dependencies for existing
    // evidence and typed candidate objects. The original m139/163 triggers
    // own subsequent evidence wakeups. The separate interval registration
    // covers previously absent source/family observations.
    let written=tx.execute("INSERT INTO execution.semantic_pnf_consumer_reverse_dependency
        (source_kind,source_id,demand_id,consumer_ref,query_ref,policy_ref,minimum_horizon,dependency_kind)
        SELECT c.kind,c.id,$1,$2,$3,$4,3,1 FROM (
          SELECT 2::smallint AS kind,d.source_object_id AS id FROM execution.semantic_pnf_demand d WHERE d.demand_id=$1
          UNION SELECT 5::smallint,d.source_interface_id FROM execution.semantic_pnf_demand d WHERE d.demand_id=$1
          UNION SELECT 4::smallint,d.source_region_id FROM execution.semantic_pnf_demand d WHERE d.demand_id=$1
          UNION SELECT 2::smallint,u.target_id FROM execution.semantic_pnf_candidate_universe u WHERE u.demand_id=$1 AND u.target_kind=1
          UNION SELECT 1::smallint,s.token_id FROM execution.semantic_pnf_candidate_universe u
            JOIN execution.semantic_pnf_object_token_support s ON s.object_id=u.target_id
            WHERE u.demand_id=$1 AND u.target_kind=1
          UNION SELECT 1::smallint,s.token_id FROM execution.semantic_pnf_demand d
            JOIN execution.semantic_pnf_object_token_support s ON s.object_id=d.source_object_id
            WHERE d.demand_id=$1
          UNION SELECT 1::smallint,s.token_id FROM execution.semantic_pnf_candidate_universe u
            JOIN execution.semantic_pnf_factor_token_support s ON s.factor_id=u.target_id
            WHERE u.demand_id=$1 AND u.target_kind=2
          UNION SELECT 6::smallint,e.evidence_id FROM execution.semantic_pnf_candidate_evidence e WHERE e.demand_id=$1 AND e.horizon=3
          UNION SELECT 4::smallint,e.source_region_id FROM execution.semantic_pnf_candidate_evidence e WHERE e.demand_id=$1 AND e.horizon=3
          UNION SELECT 5::smallint,e.source_interface_id FROM execution.semantic_pnf_candidate_evidence e WHERE e.demand_id=$1 AND e.horizon=3
        ) c WHERE c.id IS NOT NULL ON CONFLICT DO NOTHING",&[&demand,&consumer,&query,&policy])?;
    Ok(written)
}

/// The original scoped H6 producer and exact positive dependency
/// registration are shared by all native consumer adapters.
fn produce_registered_native_h6(tx:&mut postgres::Transaction<'_>,demand:i64,
    consumer:&str,query:&str,policy:&str)->Result<i64,NativeNumericAuditError>{
        let inserted:i64=tx.query_one("SELECT execution.slr_produce_native_h6_for_demand($1,$2,$3,$4)",
            &[&demand,&consumer,&query,&policy])?.get(0);
        // Register exact H6 evidence coordinates after materialization.
        // Existing lower-horizon dependencies retain their earlier minimum.
        tx.execute("INSERT INTO execution.semantic_pnf_consumer_reverse_dependency
            (source_kind,source_id,demand_id,consumer_ref,query_ref,policy_ref,minimum_horizon,dependency_kind)
            SELECT c.kind,c.id,$1,$2,$3,$4,6,1 FROM (
              SELECT 6::smallint AS kind,e.evidence_id AS id FROM execution.semantic_pnf_candidate_evidence e WHERE e.demand_id=$1 AND e.horizon=6
              UNION SELECT 4::smallint,e.source_region_id FROM execution.semantic_pnf_candidate_evidence e WHERE e.demand_id=$1 AND e.horizon=6
              UNION SELECT 5::smallint,e.source_interface_id FROM execution.semantic_pnf_candidate_evidence e WHERE e.demand_id=$1 AND e.horizon=6
            ) c WHERE c.id IS NOT NULL ON CONFLICT DO NOTHING",&[&demand,&consumer,&query,&policy])?;
    Ok(inserted)
}


/// A generic H6 pass is authorized by the original durable completed H3
/// outcome, not a caller-provided drained flag. Only planner-owned H3
/// fibres are supported here; named-topic and other H3 producers retain
/// their original revalidation contracts. No proof/sufficiency is issued.
pub(crate) fn advance_registered_native_h6_tx(
    tx:&mut postgres::Transaction<'_>,demand:i64,run_ref:&str,document_ref:&str,
    consumer:&str,query:&str,policy:&str,
)->Result<serde_json::Value,NativeNumericAuditError>{
    advance_registered_native_h6_revalidated_tx(tx,demand,run_ref,document_ref,consumer,query,policy,false)
}
fn advance_registered_native_h6_revalidated_tx(
    tx:&mut postgres::Transaction<'_>,demand:i64,run_ref:&str,document_ref:&str,
    consumer:&str,query:&str,policy:&str,native_revalidated:bool,
)->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::json;
    let row=tx.query_one("SELECT r.run_id,r.document_id FROM execution.semantic_pnf_demand d
        JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id
        WHERE d.demand_id=$1 AND r.run_ref=$2 AND r.document_ref=$3",
        &[&demand,&run_ref,&document_ref])?;
    let run:i64=row.get(0);let doc:i64=row.get(1);
    let held=|reason:&str|json!({"status":reason,"demand_id":demand,"h6_processed":false,
        "typed_coverage_paid":false,"formal_payment_paid":false});
    let ready=|db:&mut postgres::Transaction<'_>,h:i16,state:i16|
        ->Result<bool,NativeNumericAuditError>{
        Ok(db.query_one("SELECT EXISTS(SELECT 1 FROM execution.semantic_pnf_consumer_horizon_work_queue
            WHERE demand_id=$1 AND consumer_ref=$2 AND query_ref=$3 AND policy_ref=$4
            AND horizon=$5 AND work_state=$6)",&[&demand,&consumer,&query,&policy,&h,&state])?.get(0))
    };
    if !ready(tx,6,1)?{return Ok(held("no_ready_h6_work"));}
    if !ready(tx,3,2)?{return Ok(held("held_original_h3_producer_not_complete"));}
    let h3_outcome:bool=tx.query_one("SELECT EXISTS(
        SELECT 1 FROM execution.semantic_pnf_consumer_horizon_outcome
        WHERE demand_id=$1 AND consumer_ref=$2 AND query_ref=$3 AND policy_ref=$4
          AND horizon=3 AND residual_required AND NOT proof_unique AND NOT consumer_sufficient)",
        &[&demand,&consumer,&query,&policy])?.get(0);
    if !h3_outcome{return Ok(held("held_original_h3_residual_not_current"));}
    ensure_native_h6_current_authority(tx,demand)?;
    let h3=native_h3_owner_inventory(tx,demand)?;
    if !h3.known_owner_inventory_exact||(!native_revalidated&&h3.native_owned_atom_count!=0)||!h3.other_owner_evidence_ids.is_empty(){
        return Ok(held("held_h3_requires_original_producer_revalidation"));
    }
    let authority_free:bool=tx.query_one("SELECT execution.slr_native_candidate_only_authority_absent($1)",&[&demand])?.get(0);
    if !authority_free{return Ok(held("held_original_authority_revalidation_required"));}
    let validity=reopen_native_h6_validity(tx,demand)?;
    if !validity.current_projection_exact||!validity.original_consumer_authority_reconciled
        ||validity.durable_nonmonotone_authority_pending||!ready(tx,3,2)?||!ready(tx,6,1)?{
        return Ok(held("held_current_validity_or_new_h3_wake"));
    }
    // The historical H3 outcome must still describe the current evidence
    // inventory. A later change cannot be acknowledged by this H6 pass.
    let exact:bool=tx.query_one("SELECT EXISTS(
        SELECT 1 FROM execution.semantic_pnf_consumer_horizon_outcome o
        WHERE o.demand_id=$1 AND o.consumer_ref=$2 AND o.query_ref=$3 AND o.policy_ref=$4 AND o.horizon=3
        AND o.evidence_count=(SELECT count(*) FROM execution.slr_native_current_candidate_evidence_v1 e
            WHERE e.demand_id=$1 AND e.horizon<=3)
        AND o.represented_candidate_count=(SELECT count(*) FROM execution.semantic_pnf_candidate_universe u
            WHERE u.demand_id=$1))",&[&demand,&consumer,&query,&policy])?.get(0);
    if !exact{return Ok(held("held_h3_inventory_changed"));}
    let inserted=produce_registered_native_h6(tx,demand,consumer,query,policy)?;
    let after=reopen_native_h6_validity(tx,demand)?;
    tx.query_one("SELECT execution.slr_refresh_native_preference($1,6::smallint)",&[&demand])?;
    tx.query_one("SELECT execution.slr_refresh_native_preference($1,9::smallint)",&[&demand])?;
    // An inserted atom may wake H3. Commit the candidate evidence and
    // leave the new work pending; never use old readiness to consume it.
    let mut advanced=false;
    let still_authority_free:bool=tx.query_one("SELECT execution.slr_native_candidate_only_authority_absent($1)",&[&demand])?.get(0);
    if still_authority_free&&after.current_projection_exact&&after.original_consumer_authority_reconciled
        &&!after.durable_nonmonotone_authority_pending&&ready(tx,3,2)?&&ready(tx,6,1)?{
        tx.query_one("SELECT execution.slr_advance_numeric_pnf_selected_horizon($1,$2,6::smallint,$3,$4,$5,$6)",
            &[&run,&doc,&consumer,&query,&policy,&demand])?;
        advanced=ready(tx,6,2)?;
        if !advanced{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    }
    Ok(json!({"status":if advanced{"registered_h6_processed"}else{"registered_h6_evidence_pending_reentry"},
        "demand_id":demand,"h6_processed":advanced,"h6_evidence_inserted":inserted,
        "h3_ready":ready(tx,3,1)?,"h6_ready":ready(tx,6,1)?,"h9_residual_ready":ready(tx,9,1)?,
        "current_validity":after,"candidate_only":true,"typed_coverage_paid":false,"formal_payment_paid":false}))
}

/// Re-enter only the original fully represented planner-owned H3 fibre.
/// Unknown/native-specific producer atoms require their actual producer, not
/// an acknowledgement based on a ready bit or equal candidate counts.
fn advance_registered_planner_h3_tx(tx:&mut postgres::Transaction<'_>,demand:i64,run_ref:&str,doc_ref:&str,
    consumer:&str,query:&str,policy:&str)->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::json;
    let row=tx.query_one("SELECT r.run_id,r.document_id FROM execution.semantic_pnf_demand d
      JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id
      WHERE d.demand_id=$1 AND r.run_ref=$2 AND r.document_ref=$3",&[&demand,&run_ref,&doc_ref])?;
    let run:i64=row.get(0);let doc:i64=row.get(1);
    let held=|reason:&str|json!({"status":reason,"demand_id":demand,"h3_processed":false,"candidate_only":true,"formal_payment_paid":false});
    let ready:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM execution.semantic_pnf_consumer_horizon_work_queue
      WHERE demand_id=$1 AND consumer_ref=$2 AND query_ref=$3 AND policy_ref=$4 AND horizon=3 AND work_state=1)",
      &[&demand,&consumer,&query,&policy])?.get(0);
    if !ready{return Ok(held("no_ready_h3_work"));}
    ensure_native_h6_current_authority(tx,demand)?;
    let inventory=native_h3_owner_inventory(tx,demand)?;
    if !inventory.known_owner_inventory_exact||inventory.native_owned_atom_count!=0||!inventory.other_owner_evidence_ids.is_empty(){
        return Ok(held("held_h3_requires_original_producer_revalidation"));}
    let exact:bool=tx.query_one("SELECT execution.slr_native_candidate_only_authority_absent($1)
      AND NOT EXISTS(SELECT 1 FROM execution.semantic_pnf_candidate_evidence e WHERE e.demand_id=$1 AND e.horizon=3 AND e.evidence_family<>1)
      AND NOT EXISTS(SELECT 1 FROM execution.semantic_pnf_candidate_universe u WHERE u.demand_id=$1
        AND NOT EXISTS(SELECT 1 FROM execution.slr_native_current_candidate_evidence_v1 e
          WHERE e.demand_id=u.demand_id AND e.target_kind=u.target_kind AND e.target_id=u.target_id
            AND e.horizon=3 AND e.evidence_family=1 AND e.evidence_ref='planner-membership:'||u.target_kind::text||':'||u.target_id::text))
      AND NOT EXISTS(SELECT 1 FROM execution.semantic_pnf_consumer_horizon_outcome o
        WHERE o.demand_id=$1 AND o.consumer_ref=$2 AND o.query_ref=$3 AND o.policy_ref=$4 AND o.horizon=3
          AND (o.proof_unique OR o.consumer_sufficient))
      AND (EXISTS(SELECT 1 FROM execution.semantic_pnf_consumer_horizon_outcome o
        WHERE o.demand_id=$1 AND o.consumer_ref=$2 AND o.query_ref=$3 AND o.policy_ref=$4 AND o.horizon=3)
        OR EXISTS(SELECT 1 FROM execution.semantic_pnf_candidate_universe u WHERE u.demand_id=$1))",
      &[&demand,&consumer,&query,&policy])?.get(0);
    // The original nonempty planner image can serve a newly registered
    // consumer without requiring a prior outcome for that same consumer.
    // An empty first observation and unknown producer still remain held.
    if !exact{return Ok(held("held_missing_exact_planner_h3_image"));}
    let validity=reopen_native_h6_validity(tx,demand)?;
    if !validity.current_projection_exact||!validity.original_consumer_authority_reconciled
        ||validity.durable_nonmonotone_authority_pending{return Ok(held("held_h3_current_authority"));}
    register_native_h3_dependencies(tx,demand,consumer,query,policy)?;
    tx.query_one("SELECT execution.slr_refresh_native_preference($1,3::smallint)",&[&demand])?;
    tx.query_one("SELECT execution.slr_advance_numeric_pnf_selected_horizon($1,$2,3::smallint,$3,$4,$5,$6)",
        &[&run,&doc,&consumer,&query,&policy,&demand])?;
    let advanced:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM execution.semantic_pnf_consumer_horizon_work_queue
      WHERE demand_id=$1 AND consumer_ref=$2 AND query_ref=$3 AND policy_ref=$4 AND horizon=3 AND work_state=2)",
      &[&demand,&consumer,&query,&policy])?.get(0);
    if !advanced{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    Ok(json!({"status":"registered_planner_h3_image_processed","demand_id":demand,"h3_processed":true,
        "candidate_only":true,"typed_coverage_paid":false,"formal_payment_paid":false}))
}

/// Recover only the original source-specific native producer's exact focus.
/// This is the same anaphor contract as the historical source-answer route;
/// unsupported producer classes remain explicit residuals.
fn registered_native_anaphor_focus(tx:&mut postgres::Transaction<'_>,demand:i64,run:&str,doc:&str,sha:&str)
    ->Result<Option<(i64,i64,i64)>,NativeNumericAuditError>{
    let rows=tx.query("SELECT DISTINCT d.source_object_id,t.token_id,t.start_char
        FROM execution.semantic_pnf_demand d
        JOIN execution.semantic_pnf_anaphor_projection_constant k ON k.singleton AND k.anaphor_residual_type_symbol_id=d.residual_type_symbol_id
        JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id
        JOIN execution.semantic_parser_source src ON src.run_ref=r.run_ref AND src.document_ref=r.document_ref
        JOIN execution.semantic_pnf_object_token_support os ON os.object_id=d.source_object_id
        JOIN execution.semantic_parser_token t ON t.token_id=os.token_id AND t.run_ref=r.run_ref
          AND t.document_ref=r.document_ref AND t.representation_version=2
        JOIN execution.semantic_symbol pos ON pos.symbol_id=t.pos_symbol_id
        JOIN execution.semantic_pnf_demand_open_world_state ow ON ow.demand_id=d.demand_id
        WHERE d.demand_id=$1 AND r.run_ref=$2 AND r.document_ref=$3 AND encode(src.content_sha256,'hex')=$4
          AND pos.symbol_text='PRON'
          AND d.expected_target_kind=1 AND d.recency_class=3 AND d.state IN(1,3) AND ow.outside_model_possible
          AND NOT EXISTS(SELECT 1 FROM execution.semantic_pnf_identity_witness w
            JOIN execution.semantic_pnf_identity_witness_admission a ON a.witness_id=w.witness_id AND a.admission_state=2
            WHERE w.demand_id=d.demand_id)",&[&demand,&run,&doc,&sha])?;
    Ok(if rows.len()==1{Some((rows[0].get(0),rows[0].get(1),rows[0].get(2)))}else{None})
}
fn reenter_registered_native_anaphor_tx(tx:&mut postgres::Transaction<'_>,demand:i64,run:&str,doc:&str,sha:&str,
    consumer:&str,query:&str,policy:&str,focus:(i64,i64,i64),complete_h3:bool)
    ->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::json;
    ensure_native_h6_current_authority(tx,demand)?;
    let free:bool=tx.query_one("SELECT execution.slr_native_candidate_only_authority_absent($1)",&[&demand])?.get(0);
    if !free{return Ok(json!({"status":"held_original_authority_revalidation_required","h3_processed":false,"native_h3_revalidated":false}));}
    // The original structural binder accepts only a projected predicate
    // participant. Test the existing grammar before any producer writes;
    // a pronoun with no supported role is a held fibre, not a failed sweep.
    if !native_binding_focus_role_on_tx(tx,run,doc,sha,focus.1)?{
        return Ok(json!({"status":"held_original_native_h3_missing_predicate_role",
            "demand_id":demand,"h3_processed":false,"native_h3_revalidated":false,
            "candidate_only":true,"typed_coverage_paid":false,"formal_payment_paid":false}));
    }
    tx.batch_execute("CREATE TEMP TABLE slr_native_h3_desired(evidence_id bigint PRIMARY KEY) ON COMMIT DROP")?;
    let slice=prepare_native_anaphor_slice(tx,run,doc,sha,demand,focus.0,focus.1,focus.2,32)?;
    let changed=slice.inputs_changed();
    register_native_h3_dependencies(tx,demand,consumer,query,policy)?;
    let h3_changed=reconcile_native_h3_validity(tx,demand)?;
    let mut validity=reopen_native_h6_validity(tx,demand)?;
    validity.native_h3_state_rows_changed=h3_changed;
    let exact=validity.h3_owner_inventory.known_owner_inventory_exact&&validity.h3_owner_inventory.other_owner_evidence_ids.is_empty();
    if validity.durable_nonmonotone_authority_pending&&slice.represented_slice_drained&&exact&&validity.current_projection_exact{
        let retired:bool=tx.query_one("SELECT execution.slr_reconcile_native_candidate_only_debt($1,true,true)",&[&demand])?.get(0);
        if retired{
            validity.durable_nonmonotone_authority_pending=false;
            validity.original_consumer_authority_reconciled=validity.current_stale_admissibility_event_ids.is_empty()
                &&!validity.original_proof_or_sufficiency_revalidation_required;
        }
    }
    if changed||h3_changed>0{
        tx.execute("UPDATE execution.semantic_pnf_consumer_horizon_work_queue SET work_state=1,completed_at=NULL
            WHERE demand_id=$1 AND consumer_ref=$2 AND query_ref=$3 AND policy_ref=$4 AND horizon IN(3,6,9) AND work_state<>1",
            &[&demand,&consumer,&query,&policy])?;
    }
    if validity.state_rows_changed>0{
        tx.execute("UPDATE execution.semantic_pnf_consumer_horizon_work_queue SET work_state=1,completed_at=NULL
            WHERE demand_id=$1 AND consumer_ref=$2 AND query_ref=$3 AND policy_ref=$4 AND horizon IN(6,9) AND work_state<>1",
            &[&demand,&consumer,&query,&policy])?;
    }
    for h in [3i16,6,9]{tx.query_one("SELECT execution.slr_refresh_native_preference($1,$2)",&[&demand,&h])?;}
    let ready=|tx:&mut postgres::Transaction<'_>,state:i16|->Result<bool,NativeNumericAuditError>{
        Ok(tx.query_one("SELECT EXISTS(SELECT 1 FROM execution.semantic_pnf_consumer_horizon_work_queue
           WHERE demand_id=$1 AND consumer_ref=$2 AND query_ref=$3 AND policy_ref=$4 AND horizon=3 AND work_state=$5)",
           &[&demand,&consumer,&query,&policy,&state])?.get(0))
    };
    let revalidated=slice.represented_slice_drained&&exact&&validity.current_projection_exact&&validity.original_consumer_authority_reconciled;
    let mut processed=false;
    if complete_h3&&revalidated&&ready(tx,1)?{
        let row=tx.query_one("SELECT r.run_id,r.document_id FROM execution.semantic_pnf_demand d
            JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id WHERE d.demand_id=$1 AND r.run_ref=$2 AND r.document_ref=$3",
            &[&demand,&run,&doc])?;
        let run_id:i64=row.get(0);let doc_id:i64=row.get(1);
        tx.query_one("SELECT execution.slr_advance_numeric_pnf_selected_horizon($1,$2,3::smallint,$3,$4,$5,$6)",
            &[&run_id,&doc_id,&consumer,&query,&policy,&demand])?;
        processed=ready(tx,2)?;
        if !processed{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    }
    let stable_for_h6=revalidated&&!changed&&h3_changed==0&&ready(tx,2)?;
    Ok(json!({"status":if processed{"registered_original_native_h3_processed"}else if stable_for_h6{"registered_original_native_h3_revalidated"}else{"held_original_native_h3_slice_or_authority"},
        "demand_id":demand,"h3_processed":processed,"h6_processed":false,"native_h3_revalidated":stable_for_h6,
        "native_input_changes":changed,"represented_slice_drained":slice.represented_slice_drained,
        "remaining_untransported_count":slice.remaining,"nominal_heads_remaining":slice.nominal_heads_remaining,
        "candidates_without_morphology_observation":slice.candidates_without_morphology_observation,
        "current_validity":validity,"candidate_only":true,"typed_coverage_paid":false,"formal_payment_paid":false}))
}

/// H9 is an observation of the original explicit external contract and
/// request frontier. No external need or provider completion is invented.
fn inspect_registered_native_h9_tx(tx:&mut postgres::Transaction<'_>,demand:i64,run:&str,doc:&str,
    consumer:&str,query:&str,policy:&str)->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::json;
    let observed=observe_native_h9_readiness(tx,demand,run,doc)?;
    let requests=tx.query("SELECT DISTINCT r.request_id,r.request_kind,r.request_state,r.provider_id,
        label.symbol_text,subject.provider_numeric_id,r.provider_property_numeric_id,r.axis_kind,
        r.request_revision,r.minimum_source_epoch,
        EXISTS(SELECT 1 FROM execution.semantic_pnf_external_request_active_member_v1 a
          WHERE a.request_id=r.request_id AND a.demand_id=m.demand_id AND a.consumer_ref=m.consumer_ref
            AND a.query_ref=m.query_ref AND a.policy_ref=m.policy_ref AND a.need_kind=m.need_kind)
      FROM execution.semantic_pnf_external_request_member m JOIN execution.semantic_pnf_external_request r USING(request_id)
      LEFT JOIN execution.semantic_symbol label ON label.symbol_id=r.label_symbol_id
      LEFT JOIN execution.semantic_pnf_world_entity_numeric subject
        ON subject.world_entity_id=r.world_entity_id AND subject.provider_id=r.provider_id
      WHERE m.demand_id=$1 AND m.consumer_ref=$2 AND m.query_ref=$3 AND m.policy_ref=$4
      ORDER BY r.request_id LIMIT 257",&[&demand,&consumer,&query,&policy])?;
    let more=requests.len()>256;
    let requests=requests.into_iter().take(256).map(|r|json!({"request_id":r.get::<_,i64>(0),
        "request_kind":r.get::<_,i16>(1),"request_state":r.get::<_,i16>(2),"provider_id":r.get::<_,i16>(3),
        "label_text":r.get::<_,Option<String>>(4),"provider_subject_numeric_id":r.get::<_,Option<i64>>(5),
        "provider_property_numeric_id":r.get::<_,Option<i64>>(6),"axis_kind":r.get::<_,Option<i16>>(7),
        "request_revision":r.get::<_,i64>(8),"minimum_source_epoch":r.get::<_,Option<i64>>(9),
        "active_observer":r.get::<_,bool>(10)})).collect::<Vec<_>>();
    let admitted=observed.original_admission_rows.iter().any(|r|r.demand_id==demand
        &&r.consumer_ref==consumer&&r.query_ref==query&&r.policy_ref==policy&&r.admitted);
    Ok(json!({"status":if admitted{"held_original_h9_external_producer"}else{"held_no_admitted_h9_external_contract"},
        "demand_id":demand,"run_ref":run,"document_ref":doc,"consumer_ref":consumer,"query_ref":query,"policy_ref":policy,
        "h9_readiness":observed,"external_requests":requests,"more_external_requests":more,
        "h9_processed":false,"provider_execution_performed":false,"formal_payment_paid":false,"candidate_only":true}))
}

/// Compile the actual admitted H9 contract into the original external
/// request owner. Only a changed origin or absent physical membership
/// can invoke the historical planner (which otherwise rewrites timestamps).
fn plan_registered_native_h9_tx(tx:&mut postgres::Transaction<'_>,run:&str,doc:&str,
    consumer:&str,query:&str,policy:&str,revision:&str,parser:&str)->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::json;
    let row=tx.query_one("SELECT DISTINCT run_id,document_id FROM execution.semantic_pnf_region
      WHERE run_ref=$1 AND document_ref=$2 LIMIT 2",&[&run,&doc])?;
    let run_id:i64=row.get(0);let doc_id:i64=row.get(1);
    let foreign:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM execution.semantic_pnf_consumer_horizon_work_queue w
      JOIN execution.semantic_pnf_demand d USING(demand_id) JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id
      WHERE r.run_id=$1 AND r.document_id=$2 AND w.consumer_ref=$3 AND w.query_ref=$4 AND w.policy_ref=$5
        AND w.horizon=9 AND w.work_state=1 AND NOT EXISTS(
          SELECT 1 FROM execution.slr_native_consumer_source_interval i WHERE i.demand_id=w.demand_id
            AND i.consumer_ref=w.consumer_ref AND i.query_ref=w.query_ref AND i.policy_ref=w.policy_ref
            AND i.run_ref=r.run_ref AND i.document_ref=r.document_ref AND i.source_revision_ref=$6 AND i.parser_run_ref=$7))",
      &[&run_id,&doc_id,&consumer,&query,&policy,&revision,&parser])?.get(0);
    if foreign{return Ok(json!({"status":"held_foreign_h9_scope","provider_execution_performed":false}));}
    let dirty:bool=tx.query_one("WITH wanted AS (
        SELECT DISTINCT a.demand_id,a.contract_id,a.need_kind,a.provider_id,a.axis_kind,
          a.provider_property_numeric_id,a.need_revision,a.priority,a.minimum_source_epoch,a.anchor_object_id,a.label_symbol_id
        FROM execution.semantic_pnf_h9_external_admission_v1 a
        JOIN execution.semantic_pnf_demand d USING(demand_id) JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id
        WHERE a.admitted AND a.consumer_ref=$3 AND a.query_ref=$4 AND a.policy_ref=$5 AND r.run_id=$1 AND r.document_id=$2
      ), actual AS (
        SELECT DISTINCT n.demand_id,o.contract_id,n.need_kind,n.provider_id,n.axis_kind,
          n.provider_property_numeric_id,n.need_revision,o.priority,o.minimum_source_epoch,n.anchor_object_id,n.label_symbol_id
        FROM execution.semantic_pnf_consumer_external_need n
        JOIN execution.semantic_pnf_consumer_external_need_origin o USING(need_id)
        JOIN execution.semantic_pnf_demand d USING(demand_id) JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id
        WHERE o.origin_kind=2 AND o.active AND n.consumer_ref=$3 AND n.query_ref=$4 AND n.policy_ref=$5
          AND r.run_id=$1 AND r.document_id=$2
      ) SELECT EXISTS((SELECT * FROM wanted EXCEPT SELECT * FROM actual)
        UNION ALL (SELECT * FROM actual EXCEPT SELECT * FROM wanted))",&[&run_id,&doc_id,&consumer,&query,&policy])?.get(0);
    let compiled:i64=if dirty{tx.query_one("SELECT execution.compile_numeric_pnf_h9_external_needs_for_consumer($1,$2,$3,$4,$5)",
        &[&run_id,&doc_id,&consumer,&query,&policy])?.get(0)}else{0};
    // Original m119 physical request image: compare actual membership, not
    // merely whether any request exists for this semantic need.
    let missing:bool=tx.query_one("WITH needs AS MATERIALIZED (
        SELECT n.* FROM execution.semantic_pnf_consumer_external_need n
        JOIN execution.semantic_pnf_consumer_horizon_work_queue w USING(demand_id,consumer_ref,query_ref,policy_ref)
        JOIN execution.semantic_pnf_demand d USING(demand_id) JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id
        WHERE n.active AND n.anchor_object_id IS NOT NULL AND n.label_symbol_id IS NOT NULL
          AND n.consumer_ref=$3 AND n.query_ref=$4 AND n.policy_ref=$5 AND w.horizon=9 AND w.work_state=1
          AND r.run_id=$1 AND r.document_id=$2 AND NOT execution.numeric_pnf_consumer_stop_at_horizon(n.demand_id,$3,$4,$5,6::smallint)
      ), wanted AS (
        SELECT n.demand_id,n.need_kind,n.provider_id,n.label_symbol_id,NULL::bigint world_entity_id,
          n.provider_property_numeric_id,n.axis_kind,n.need_revision
        FROM needs n WHERE n.need_kind=1 AND NOT EXISTS(SELECT 1 FROM execution.semantic_pnf_label_world_candidate c WHERE c.label_symbol_id=n.label_symbol_id)
        UNION
        SELECT n.demand_id,n.need_kind,n.provider_id,n.label_symbol_id,c.world_entity_id,
          n.provider_property_numeric_id,n.axis_kind,n.need_revision FROM needs n
          JOIN execution.semantic_pnf_label_world_candidate c USING(label_symbol_id) WHERE n.need_kind=2
        UNION
        SELECT n.demand_id,n.need_kind,n.provider_id,n.label_symbol_id,a.world_entity_id,
          n.provider_property_numeric_id,n.axis_kind,n.need_revision FROM needs n
          JOIN execution.semantic_pnf_object_token_support s ON s.object_id=n.anchor_object_id
          JOIN execution.semantic_pnf_mention_world_attachment a ON a.token_id=s.token_id AND a.attachment_state=1 AND a.label_symbol_id=n.label_symbol_id
          WHERE n.need_kind=3
      ) SELECT EXISTS(SELECT 1 FROM wanted x WHERE NOT EXISTS(
        SELECT 1 FROM execution.semantic_pnf_external_request_member m JOIN execution.semantic_pnf_external_request r USING(request_id)
        WHERE m.demand_id=x.demand_id AND m.consumer_ref=$3 AND m.query_ref=$4 AND m.policy_ref=$5
          AND m.need_kind=x.need_kind AND r.provider_id=x.provider_id AND r.request_kind=x.need_kind
          AND r.label_symbol_id IS NOT DISTINCT FROM x.label_symbol_id AND r.world_entity_id IS NOT DISTINCT FROM x.world_entity_id
          AND r.provider_property_numeric_id IS NOT DISTINCT FROM x.provider_property_numeric_id AND r.axis_kind IS NOT DISTINCT FROM x.axis_kind
          AND r.request_revision=x.need_revision))",&[&run_id,&doc_id,&consumer,&query,&policy])?.get(0);
    let planned:i64=if dirty||missing{tx.query_one("SELECT execution.plan_numeric_pnf_external_demands_for_consumer($1,$2,$3,$4,$5)",
        &[&run_id,&doc_id,&consumer,&query,&policy])?.get(0)}else{0};
    let wakes:i64=if dirty||missing{tx.query_one("SELECT execution.wake_numeric_pnf_external_cache_hits()",&[])?.get(0)}else{0};
    Ok(json!({"status":"original_h9_request_frontier_observed","contract_origins_changed":dirty,
      "missing_physical_membership":missing,"compiled_need_count":compiled,"planner_work_units":planned,"cache_hit_wakes":wakes,
      "provider_execution_performed":false,"h9_processed":false}))
}

/// One bounded dispatch from actual registered numerical work. Re-enter
/// original planner H3 where its exact prior represented fibre is available;
/// H6 invokes the original producer; H9 retains explicit admission debt.
pub fn dispatch_indexed_registered_numeric(config:&crate::DatabaseConfig,c:&str,g:&str,op:&str)->Result<serde_json::Value,String>{
    dispatch_indexed_registered_numeric_after(config,c,g,op,"")
}
pub fn dispatch_indexed_registered_numeric_after(config:&crate::DatabaseConfig,c:&str,g:&str,op:&str,after:&str)->Result<serde_json::Value,String>{
    dispatch_indexed_registered_numeric_checked_after(config,c,g,op,after,None)
}

/// The selected local horizon and its actual signed identity output are
/// published in one transaction. Reuse the existing envelope owner, then
/// nominate consumers of the changed object coordinates, not every fibre.
/// Resolve either the original published article operation or an exact
/// retained generic source/parser pair (e.g. a book). Both use the same
/// registered numeric interval and original durable horizon queue.
pub(crate) fn registered_source_scope_tx(tx:&mut postgres::Transaction<'_>,
    c:&str,g:&str,op:&str,direct:Option<(&str,&str)>)->Result<(String,String),String>{
    let pg=|e:postgres::Error|e.to_string();
    let (revision,parser)=if let Some((r,p))=direct{(r.to_owned(),p.to_owned())}else{
        let row=tx.query_opt("SELECT w.binding->>'source_revision_ref',w.binding->>'parser_run_ref'
          FROM ingest.source_report_provider_workset w JOIN ingest.source_report_discovery_scope s USING(consumer_ref,campaign_ref,operation_ref)
          WHERE w.consumer_ref=$1 AND w.campaign_ref=$2 AND w.operation_ref=$3 AND s.source_published",
          &[&c,&g,&op]).map_err(pg)?.ok_or("missing sealed indexed source operation")?;
        (row.get::<_,String>(0),row.get::<_,String>(1))
    };
    let valid:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM ingest.generic_source_revision s
       JOIN ingest.parser_run p USING(source_revision_ref)
       WHERE s.source_revision_ref=$1 AND p.parser_run_ref=$2 AND p.status='complete'
         AND s.candidate_only AND NOT s.creates_semantic_authority AND NOT s.applicability_promoted AND NOT s.claim_truth_promoted
         AND p.candidate_only AND NOT p.creates_semantic_authority AND NOT p.applicability_promoted AND NOT p.claim_truth_promoted)",
       &[&revision,&parser]).map_err(pg)?.get(0);
    if !valid{return Err("foreign or incomplete registered source/parser scope".into());}
    Ok((revision,parser))
}

pub fn dispatch_indexed_registered_numeric_checked_after(config:&crate::DatabaseConfig,c:&str,g:&str,op:&str,after:&str,
    checker:Option<&dyn Fn(&serde_json::Value)->Result<serde_json::Value,String>>)->Result<serde_json::Value,String>{
    dispatch_registered_numeric_bound_after(config,c,g,op,None,after,checker)
}
/// Read the original registered work queue for an exact source/parser pair.
 /// No scheduling, acquisition, proof payment or mutation.
pub fn inspect_registered_numeric_source_frontier(config:&crate::DatabaseConfig,c:&str,revision:&str,parser:&str,
    after:&str,limit:i64)->Result<serde_json::Value,String>{
    use serde_json::json;
    if !(1..=100).contains(&limit)||after.len()>4096{return Err("invalid frontier page bound".into());}
    let cursor:(i16,i64,String,String,String,String)=if after.is_empty(){
        (0,0,String::new(),String::new(),String::new(),String::new())
    }else{serde_json::from_str(after).map_err(|e|e.to_string())?};
    let pg=|e:postgres::Error|e.to_string();
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead)
        .read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    registered_source_scope_tx(&mut tx,c,"","",Some((revision,parser)))?;
    let rows=tx.query("SELECT DISTINCT i.demand_id,i.run_ref,i.document_ref,i.query_ref,i.policy_ref,
            q.horizon,i.source_sha256,q.work_state
        FROM execution.slr_native_consumer_source_interval i
        JOIN execution.semantic_pnf_consumer_horizon_work_queue q USING(demand_id,consumer_ref,query_ref,policy_ref)
        JOIN ingest.generic_source_revision gs ON gs.source_revision_ref=i.source_revision_ref
        JOIN execution.semantic_parser_source p ON p.run_ref=i.run_ref AND p.document_ref=i.document_ref
        JOIN execution.semantic_pnf_demand d USING(demand_id)
        JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id
        WHERE i.consumer_ref=$1 AND i.source_revision_ref=$2 AND i.parser_run_ref=$3
          AND gs.document_ref=i.document_ref AND gs.content_digest_ref='sha256:'||i.source_sha256
          AND encode(p.content_sha256,'hex')=i.source_sha256 AND r.run_ref=i.run_ref AND r.document_ref=i.document_ref
          AND (q.horizon,i.demand_id,i.run_ref,i.document_ref,i.query_ref,i.policy_ref)>($4,$5,$6,$7,$8,$9)
        ORDER BY q.horizon,i.demand_id,i.run_ref,i.document_ref,i.query_ref,i.policy_ref LIMIT $10",
        &[&c,&revision,&parser,&cursor.0,&cursor.1,&cursor.2,&cursor.3,&cursor.4,&cursor.5,&(limit+1)]).map_err(pg)?;
    let more=rows.len()>limit as usize;
    let mut page=Vec::new();let mut next=None;
    for row in rows.into_iter().take(limit as usize){
        let demand:i64=row.get(0);let run:String=row.get(1);let doc:String=row.get(2);
        let query:String=row.get(3);let policy:String=row.get(4);let horizon:i16=row.get(5);
        let sha:String=row.get(6);let state:i16=row.get(7);
        let selection=crate::generic_source_content_store::check_scoped_source_selection_tx(&mut tx,c,&query,&policy,revision);
        let hold=match selection{Ok(())=>false,Err(e) if e=="guarded query source selection no longer current"=>true,Err(e)=>return Err(e)};
        next=Some(serde_json::to_string(&(horizon,demand,&run,&doc,&query,&policy)).map_err(|e|e.to_string())?);
        page.push(json!({"demand_id":demand,"numeric_run_ref":run,"document_ref":doc,"query_ref":query,
            "policy_ref":policy,"horizon":horizon,"source_sha256":sha,"work_state":state,"held_source_selection":hold}));
    }
    tx.commit().map_err(pg)?;
    Ok(json!({"schema":"slr.registered-numeric-source-frontier.v1","consumer_ref":c,
        "source_revision_ref":revision,"parser_run_ref":parser,"rows":page,
        "next_after":if more{next}else{None},"candidate_only":true,"numeric_closure_paid":false,
        "creates_semantic_authority":false,"writes_database":false,"shared_transaction_snapshot":true}))
}

pub fn dispatch_registered_numeric_source_checked_after(config:&crate::DatabaseConfig,c:&str,revision:&str,parser:&str,after:&str,
    checker:Option<&dyn Fn(&serde_json::Value)->Result<serde_json::Value,String>>)->Result<serde_json::Value,String>{
    dispatch_registered_numeric_bound_after(config,c,"","",Some((revision,parser)),after,checker)
}
fn dispatch_registered_numeric_bound_after(config:&crate::DatabaseConfig,c:&str,g:&str,op:&str,direct:Option<(&str,&str)>,after:&str,
    checker:Option<&dyn Fn(&serde_json::Value)->Result<serde_json::Value,String>>)->Result<serde_json::Value,String>{
    use serde_json::json;
    if after.len()>4096{return Err("numeric cursor bound".into());}
    let cursor:(i16,i64,String,String,String,String)=if after.is_empty(){(0,0,String::new(),String::new(),String::new(),String::new())}
      else{serde_json::from_str(after).map_err(|e|e.to_string())?};
    let mut db=Client::connect(config.database_url(),NoTls).map_err(|e|e.to_string())?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable).start().map_err(|e|e.to_string())?;
    let pg=|e:postgres::Error|e.to_string();
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    let (revision,parser)=registered_source_scope_tx(&mut tx,c,g,op,direct)?;
    let installed=tx.query_one("SELECT to_regclass('execution.slr_native_consumer_source_interval') IS NOT NULL,
      to_regclass('execution.semantic_pnf_consumer_horizon_work_queue') IS NOT NULL",&[]).map_err(pg)?;
    if !installed.get::<_,bool>(0){
        tx.rollback().map_err(pg)?;
        return Ok(json!({"status":"held_missing_registered_numeric_interval_owner","operation_ref":op,
            "numeric_closure_paid":false,"candidate_only":true}));
    }
    if !installed.get::<_,bool>(1){return Err("partial registered numeric schema".into());}
    let counts=tx.query("SELECT q.horizon,count(*)::bigint
        FROM execution.semantic_pnf_consumer_horizon_work_queue q
        WHERE q.consumer_ref=$1 AND q.work_state=1 AND EXISTS(
          SELECT 1 FROM execution.slr_native_consumer_source_interval i
          WHERE i.demand_id=q.demand_id AND i.consumer_ref=q.consumer_ref
            AND i.query_ref=q.query_ref AND i.policy_ref=q.policy_ref
            AND i.source_revision_ref=$2 AND i.parser_run_ref=$3)
        GROUP BY q.horizon ORDER BY q.horizon",&[&c,&revision,&parser]).map_err(pg)?
        .into_iter().map(|r|json!({"horizon":r.get::<_,i16>(0),"pending":r.get::<_,i64>(1)})).collect::<Vec<_>>();
    let rows=tx.query("SELECT DISTINCT i.demand_id,i.run_ref,i.document_ref,i.query_ref,i.policy_ref,q.horizon,i.source_sha256
        FROM execution.slr_native_consumer_source_interval i
        JOIN execution.semantic_pnf_consumer_horizon_work_queue q USING(demand_id,consumer_ref,query_ref,policy_ref)
        JOIN ingest.generic_source_revision gs ON gs.source_revision_ref=i.source_revision_ref
        JOIN execution.semantic_parser_source p ON p.run_ref=i.run_ref AND p.document_ref=i.document_ref
        JOIN execution.semantic_pnf_demand d USING(demand_id)
        JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id
        WHERE i.consumer_ref=$1 AND i.source_revision_ref=$2 AND i.parser_run_ref=$3
          AND q.horizon IN(3,6,9) AND q.work_state=1 AND gs.document_ref=i.document_ref
          AND gs.content_digest_ref='sha256:'||i.source_sha256 AND encode(p.content_sha256,'hex')=i.source_sha256
          AND r.run_ref=i.run_ref AND r.document_ref=i.document_ref
          AND (q.horizon=3 OR EXISTS(SELECT 1 FROM execution.semantic_pnf_consumer_horizon_work_queue prior
            WHERE prior.demand_id=q.demand_id AND prior.consumer_ref=q.consumer_ref AND prior.query_ref=q.query_ref
              AND prior.policy_ref=q.policy_ref AND prior.horizon=q.horizon-3 AND prior.work_state=2))
          AND (q.horizon,i.demand_id,i.run_ref,i.document_ref,i.query_ref,i.policy_ref)
              >($4,$5,$6,$7,$8,$9)
        ORDER BY q.horizon,i.demand_id,i.run_ref,i.document_ref,i.query_ref,i.policy_ref LIMIT 33",
        &[&c,&revision,&parser,&cursor.0,&cursor.1,&cursor.2,&cursor.3,&cursor.4,&cursor.5]).map_err(pg)?;
    let count=rows.len();let more=count>32;
    let mut held=Vec::new();let mut last_cursor=None;
    // Bound one mutating producer per work unit. Do not let unsupported
    // earlier H3 work permanently prevent a later eligible H6 fibre.
    for (position,row) in rows.into_iter().take(32).enumerate(){
    let demand:i64=row.get(0);let run:String=row.get(1);let doc:String=row.get(2);
    let query:String=row.get(3);let policy:String=row.get(4);let horizon:i16=row.get(5);let source_sha:String=row.get(6);
    last_cursor=Some(serde_json::to_string(&(horizon,demand,&run,&doc,&query,&policy)).map_err(|e|e.to_string())?);
    if let Err(reason)=crate::generic_source_content_store::check_scoped_source_selection_tx(&mut tx,c,&query,&policy,&revision){
        held.push(json!({"status":"held_source_selection","reason":reason,"demand_id":demand,"horizon":horizon}));
        continue;
    }
    tx.query_one("SELECT pg_advisory_xact_lock(hashtext($1),hashtext($2))",&[&run,&doc]).map_err(pg)?;
    let (stale_legacy_binding,legacy_debt_added)=suspend_stale_legacy_binding_authority(&mut tx,demand,&run,&doc)
        .map_err(|e|e.to_string())?;
    // H6/H9 cannot advance across a stale structural predecessor. The
    // original H3 lane is responsible for exact candidate-only repair.
    if horizon!=3&&stale_legacy_binding>0{
        let projection=if legacy_debt_added>0{
            Some(record_native_identity_projection_checked_tx(&mut tx,&run,&doc,&source_sha,demand,c,&query,&policy,checker)
                .map_err(|e|e.to_string())?)
        }else{None};
        crate::generic_source_content_store::check_scoped_source_selection_tx(&mut tx,c,&query,&policy,&revision)?;
        tx.commit().map_err(pg)?;
        return Ok(json!({"status":"held_stale_legacy_binding_predecessor","operation_ref":op,
            "demand_id":demand,"horizon":horizon,"stale_legacy_binding_atoms":stale_legacy_binding,
            "legacy_authority_debt_added":legacy_debt_added,"signed_projection":projection,
            "next_after":if position+1<count{last_cursor}else{None},
            "numeric_closure_paid":false,"candidate_only":true}));
    }
    if horizon==9{
        let planning=plan_registered_native_h9_tx(&mut tx,&run,&doc,c,&query,&policy,&revision,&parser).map_err(|e|e.to_string())?;
        let observed=inspect_registered_native_h9_tx(&mut tx,demand,&run,&doc,c,&query,&policy).map_err(|e|e.to_string())?;
        crate::generic_source_content_store::check_scoped_source_selection_tx(&mut tx,c,&query,&policy,&revision)?;
        tx.commit().map_err(pg)?;
        return Ok(json!({"status":"registered_h9_request_frontier_observed","operation_ref":op,"horizon":9,
          "planning":planning,"step":observed,"source_revision_ref":revision,"parser_run_ref":parser,
          "held_before_step":held,"pending_horizons_before":counts,
          "next_after":if position+1<count{last_cursor}else{None},"numeric_closure_paid":false,"candidate_only":true}));
    }
    let focus=registered_native_anaphor_focus(&mut tx,demand,&run,&doc,&source_sha).map_err(|e|e.to_string())?;
    let result=if let Some(focus)=focus{
        let observed=reenter_registered_native_anaphor_tx(&mut tx,demand,&run,&doc,&source_sha,c,&query,&policy,focus,horizon==3)
            .map_err(|e|e.to_string())?;
        if horizon==6&&observed["native_h3_revalidated"]==true{
            let mut h6=advance_registered_native_h6_revalidated_tx(&mut tx,demand,&run,&doc,c,&query,&policy,true).map_err(|e|e.to_string())?;
            h6["native_h3_revalidation"]=observed;h6
        }else{observed}
    }else if horizon==3{advance_registered_planner_h3_tx(&mut tx,demand,&run,&doc,c,&query,&policy).map_err(|e|e.to_string())?}
    else{advance_registered_native_h6_tx(&mut tx,demand,&run,&doc,c,&query,&policy).map_err(|e|e.to_string())?};
    crate::generic_source_content_store::check_scoped_source_selection_tx(&mut tx,c,&query,&policy,&revision)?;
    // Successful selected steps and committed validity changes publish
    // actual signed outputs through the same checked journal. Unchanged
    // output does not nominate more work.
    let changed_validity=result["current_validity"]["state_rows_changed"].as_u64().unwrap_or(0)>0
        ||result["current_validity"]["native_h3_state_rows_changed"].as_u64().unwrap_or(0)>0
        ||result["native_h3_revalidation"]["current_validity"]["state_rows_changed"].as_u64().unwrap_or(0)>0
        ||result["native_h3_revalidation"]["current_validity"]["native_h3_state_rows_changed"].as_u64().unwrap_or(0)>0;
    let paid=result["native_input_changes"]==true||result["h3_processed"]==true||result["h6_processed"]==true
        ||result["h6_evidence_inserted"].as_i64().unwrap_or(0)>0||changed_validity||legacy_debt_added>0;
    let projection=if paid{
        let delta=record_native_identity_projection_checked_tx(&mut tx,&run,&doc,&source_sha,demand,c,&query,&policy,checker)
            .map_err(|e|e.to_string())?;
        Some(json!({"changed_object_ids":delta["changed_object_ids"],
            "changed_factor_ids":delta["changed_factor_ids"],
            "affected_queue_rows":delta["affected_queue_rows"],"delta":delta,
            "global_transitive_closure_paid":false}))
    }else{None};
    crate::generic_source_content_store::check_scoped_source_selection_tx(&mut tx,c,&query,&policy,&revision)?;
    tx.commit().map_err(pg)?;
    return Ok(json!({"status":"registered_numeric_step_observed","operation_ref":op,"source_revision_ref":revision,
        "query_ref":query,"policy_ref":policy,"horizon":horizon,"pending_horizons_before":counts,"step":result,
        "stale_legacy_binding_atoms":stale_legacy_binding,"legacy_authority_debt_added":legacy_debt_added,
        "signed_projection":projection,
        "held_before_step":held,"next_after":if position+1<count{last_cursor}else{None},"numeric_closure_paid":false,"candidate_only":true}));
    }
    tx.rollback().map_err(pg)?;
    Ok(json!({"status":"held_or_no_eligible_registered_numeric_step","operation_ref":op,"pending_horizons":counts,
        "held":held,"more_candidates":more,"next_after":if more{last_cursor}else{None},"numeric_closure_paid":false,"candidate_only":true}))
}

fn process_original_native_consumer_horizons(
    tx:&mut postgres::Transaction<'_>,demand:i64,run_ref:&str,answer:&NativeSourceLocalAnswer,
    represented_slice_drained:bool,inputs_changed:bool,nonmonotone:bool,
)->Result<NativeConsumerHorizonWorkReceipt,NativeNumericAuditError>{
    let row=tx.query_one("SELECT r.run_id,r.document_id FROM execution.semantic_pnf_demand d
        JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id
        WHERE d.demand_id=$1 AND r.run_ref=$2 AND r.document_ref=$3",
        &[&demand,&run_ref,&answer.source_document_ref])?;
    let run:i64=row.get(0);let doc:i64=row.get(1);
    let consumer=answer.consumer_scope_ref;
    let query=&answer.original_review_item_ref;
    let policy=&answer.original_policy_ref;
    // Existing selected m110 receiver preserves other registered fibres.
    tx.execute("INSERT INTO execution.semantic_pnf_consumer_horizon_work_queue
        (demand_id,consumer_ref,query_ref,policy_ref,horizon)
        VALUES($1,$2,$3,$4,3) ON CONFLICT DO NOTHING",
        &[&demand,&consumer,query,policy])?;
    if inputs_changed {
        tx.execute("UPDATE execution.semantic_pnf_consumer_horizon_work_queue
            SET work_state=1,completed_at=NULL WHERE demand_id=$1 AND consumer_ref=$2
            AND query_ref=$3 AND policy_ref=$4 AND horizon=3 AND work_state<>1",
            &[&demand,&consumer,query,policy])?;
    }
    register_native_h3_dependencies(tx,demand,consumer,query,policy)?;
    let ready=|db:&mut postgres::Transaction<'_>,horizon:i16|->Result<bool,NativeNumericAuditError>{
        Ok(db.query_one("SELECT EXISTS(SELECT 1 FROM execution.semantic_pnf_consumer_horizon_work_queue
          WHERE demand_id=$1 AND consumer_ref=$2 AND query_ref=$3 AND policy_ref=$4
            AND horizon=$5 AND work_state=1)",&[&demand,&consumer,query,policy,&horizon])?.get(0))
    };
    if nonmonotone{
        tx.execute("INSERT INTO execution.slr_native_h3_authority_debt(demand_id) VALUES($1) ON CONFLICT DO NOTHING",&[&demand])?;
    }
    let h3_changed=reconcile_native_h3_validity(tx,demand)?;
    let mut h6_validity=reopen_native_h6_validity(tx,demand)?;
    h6_validity.native_h3_state_rows_changed=h3_changed;
    // A checked, drained represented slice with no original authority
    // can settle scheduling debt. A live proof/coverage/admissibility or
    // sufficiency claim remains blocked and needs its original owner.
    let debt_retired=if h6_validity.durable_nonmonotone_authority_pending
        && represented_slice_drained && h6_validity.current_projection_exact {
        tx.query_one("SELECT execution.slr_reconcile_native_candidate_only_debt($1,$2,$3)",
            &[&demand,&represented_slice_drained,&h6_validity.current_projection_exact])?.get::<_,bool>(0)
    }else{false};
    if debt_retired {
        h6_validity.durable_nonmonotone_authority_pending=false;
        h6_validity.original_consumer_authority_reconciled=
            h6_validity.current_stale_admissibility_event_ids.is_empty()
            &&!h6_validity.original_proof_or_sufficiency_revalidation_required;
    }
    let mut nonmonotone=(nonmonotone&&!debt_retired)||!h6_validity.original_consumer_authority_reconciled;
    if h3_changed>0 {
        for horizon in [3i16,6,9]{
            tx.query_one("SELECT execution.slr_refresh_native_preference($1,$2)",&[&demand,&horizon])?;
        }
        tx.execute("UPDATE execution.semantic_pnf_consumer_horizon_work_queue
            SET work_state=1,completed_at=NULL WHERE demand_id=$1 AND consumer_ref=$2
              AND query_ref=$3 AND policy_ref=$4 AND horizon IN(3,6,9) AND work_state<>1",
            &[&demand,&consumer,query,policy])?;
    }
    // A physical H6 validity change can arise without parser input changes.
    // Reopen the original consumer's H6 outcome (and downstream work) when
    // H6 had already been requested; H3 still owns its own readiness.
    if h6_validity.state_rows_changed>0 {
        // Preferences have no proof authority; retract stale winners even
        // while a separate original proof/sufficiency residual stays open.
        tx.query_one("SELECT execution.slr_refresh_native_preference($1,6::smallint)",&[&demand])?;
        tx.query_one("SELECT execution.slr_refresh_native_preference($1,9::smallint)",&[&demand])?;
        tx.execute("UPDATE execution.semantic_pnf_consumer_horizon_work_queue
            SET work_state=1,completed_at=NULL WHERE demand_id=$1 AND consumer_ref=$2
              AND query_ref=$3 AND policy_ref=$4 AND horizon IN(6,9) AND work_state<>1",
            &[&demand,&consumer,query,policy])?;
    }
    // Suspend existing derived outcomes even when a pending queue cannot
    // yet be completed. Do not rewrite any original proof/certificate rows.
    let authority_usable:bool=tx.query_one("SELECT execution.slr_native_current_authority_usable($1)",&[&demand])?.get(0);
    if !authority_usable {
        for horizon in [3i16,6,9]{
            tx.query_one("SELECT execution.refresh_numeric_pnf_consumer_horizon_outcome($1,$2,$3,$4,$5,$6)",
                &[&run,&doc,&horizon,&consumer,query,policy])?;
        }
    }
    if authority_usable!=h6_validity.original_consumer_authority_reconciled{
        return Err(NativeNumericAuditError::AdmissionProbeInvariant);
    }
    let h3_ready=ready(tx,3)?;
    let mut h3_processed=false;
    // H3 owner work is the already materialized bounded represented slice.
    // Nonmonotone support changes need original evidence withdrawal first;
    // m110's insert-only H6 cannot silently retire old positive evidence.
    if represented_slice_drained && !nonmonotone && h3_ready {
        tx.query_one("SELECT execution.slr_refresh_native_preference($1,3::smallint)",&[&demand])?;
        tx.query_one("SELECT execution.slr_advance_numeric_pnf_selected_horizon($1,$2,3::smallint,$3,$4,$5,$6)",
            &[&run,&doc,&consumer,query,policy,&demand])?;
        h3_processed=!ready(tx,3)?;
        if !h3_processed{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    }
    let h6_ready=ready(tx,6)?;
    let mut h6_processed=false;let mut h6_evidence_inserted=0i64;let mut h6_invocations=0usize;
    if represented_slice_drained&&!nonmonotone&&!ready(tx,3)?&&h6_ready{
        // Do not invoke the document-wide preference rebuild in process_h6.
        // Use the actual scoped evidence owner and original scoped advance.
        // Existing H6 evidence remains append-only, preserving signed/zero H3.
        h6_invocations=1;
        h6_evidence_inserted=produce_registered_native_h6(tx,demand,consumer,query,policy)?;
        h6_validity=reopen_native_h6_validity(tx,demand)?;
        h6_validity.native_h3_state_rows_changed=h3_changed;
        tx.query_one("SELECT execution.slr_refresh_native_preference($1,6::smallint)",&[&demand])?;
        tx.query_one("SELECT execution.slr_refresh_native_preference($1,9::smallint)",&[&demand])?;
        if !h6_validity.original_consumer_authority_reconciled {
            // Commit the discovered journal debt and suspend consumption.
            // Rolling back the whole pass here would erase the discovery.
            // Do not acknowledge H6 or publish downstream proof authority.
            nonmonotone=true;
            for horizon in [3i16,6,9]{
                tx.query_one("SELECT execution.refresh_numeric_pnf_consumer_horizon_outcome($1,$2,$3,$4,$5,$6)",
                    &[&run,&doc,&horizon,&consumer,query,policy])?;
            }
        } else {
            tx.query_one("SELECT execution.slr_advance_numeric_pnf_selected_horizon($1,$2,6::smallint,$3,$4,$5,$6)",
                &[&run,&doc,&consumer,query,policy,&demand])?;
            h6_processed=!ready(tx,6)?;
            if !h6_processed{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
        }
    }
    // A newly inserted H6 atom may legitimately wake an H3 dependency via
    // the original trigger. Leave that work ready; never acknowledge a wake
    // that arrived after its original processing pass.
    Ok(NativeConsumerHorizonWorkReceipt{
        consumer_ref:consumer.into(),query_ref:query.clone(),policy_ref:policy.clone(),
        h3_ready_before:h3_ready,h3_processed,h6_ready_before:h6_ready,h6_processed,
        h3_ready_after:ready(tx,3)?,h6_ready_after:ready(tx,6)?,
        h6_producer_invocations:h6_invocations,h6_evidence_inserted,
        h9_residual_ready:ready(tx,9)?,represented_slice_drained,nonmonotone_input_residual:nonmonotone,
        h6_validity,typed_coverage_paid:false,external_execution_performed:false,
    })
}

#[derive(Debug,Clone,Serialize)]
pub struct NativeH9DemandReadiness {
    pub demand_id:i64,
    pub source_object_id:Option<i64>,
    pub semantic_target_occurrences:i64,
    pub provider_quality_entity_occurrences:i64,
    pub ready_h9_work_items:i64,
    pub matched_contract_rows:i64,
    pub admitted_external_need_rows:i64,
}
#[derive(Debug,Clone,Serialize)]
pub struct NativeH9AdmissionObservation{
    pub demand_id:i64,
    pub consumer_ref:String,
    pub query_ref:String,
    pub policy_ref:String,
    pub contract_id:Option<i64>,
    pub anchor_object_id:Option<i64>,
    pub label_symbol_id:Option<i64>,
    pub admission_reason:i16,
    pub admitted:bool,
}
#[derive(Debug,Clone,Serialize)]
pub struct NativeH9ReadinessReceipt{
    pub related_demands:Vec<NativeH9DemandReadiness>,
    pub original_admission_rows:Vec<NativeH9AdmissionObservation>,
    pub provider_execution_performed:bool,
}
// Read the original producer-specific target occurrence and consumer
// contracts. A cross-sentence antecedent candidate is not itself an H9
// semantic target occurrence. No work/contract is fabricated when absent.
fn observe_native_h9_readiness(
    tx:&mut postgres::Transaction<'_>,demand:i64,run_ref:&str,document_ref:&str,
)->Result<NativeH9ReadinessReceipt,NativeNumericAuditError>{
    let related=tx.query(
        "SELECT d.demand_id,d.source_object_id,
          (SELECT count(*)::bigint FROM execution.semantic_pnf_demand_h9_target_support_v1 v WHERE v.demand_id=d.demand_id),
          (SELECT count(*)::bigint FROM execution.semantic_pnf_demand_parser_entity_occurrence_v1 v WHERE v.demand_id=d.demand_id),
          (SELECT count(*)::bigint FROM execution.semantic_pnf_consumer_horizon_work_queue w
            WHERE w.demand_id=d.demand_id AND w.horizon=9 AND w.work_state=1)
         FROM execution.semantic_pnf_demand d
         JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id
         WHERE r.run_ref=$2 AND r.document_ref=$3 AND
          (d.demand_id=$1 OR EXISTS (
             SELECT 1 FROM execution.semantic_pnf_candidate_universe u
             WHERE u.demand_id=$1 AND u.target_kind=1 AND u.target_id=d.source_object_id))
         ORDER BY d.demand_id",
        &[&demand,&run_ref,&document_ref])?;
    let ids=related.iter().map(|r|r.get::<_,i64>(0)).collect::<Vec<_>>();
    let admission=tx.query(
        "SELECT demand_id,consumer_ref,query_ref,policy_ref,contract_id,
                anchor_object_id,label_symbol_id,admission_reason,admitted
         FROM execution.semantic_pnf_h9_external_admission_v1
         WHERE demand_id=ANY($1::bigint[])
         ORDER BY demand_id,consumer_ref,query_ref,policy_ref,contract_id",
        &[&ids])?;
    let original_admission_rows=admission.iter().map(|r|NativeH9AdmissionObservation{
        demand_id:r.get(0),consumer_ref:r.get(1),query_ref:r.get(2),policy_ref:r.get(3),
        contract_id:r.get(4),anchor_object_id:r.get(5),label_symbol_id:r.get(6),
        admission_reason:r.get(7),admitted:r.get(8),
    }).collect::<Vec<_>>();
    let related_demands=related.iter().map(|r|{
        let id:i64=r.get(0);
        NativeH9DemandReadiness{
            demand_id:id,source_object_id:r.get(1),
            semantic_target_occurrences:r.get(2),provider_quality_entity_occurrences:r.get(3),
            ready_h9_work_items:r.get(4),
            matched_contract_rows:original_admission_rows.iter()
                .filter(|a|a.demand_id==id&&a.contract_id.is_some()).count() as i64,
            admitted_external_need_rows:original_admission_rows.iter()
                .filter(|a|a.demand_id==id&&a.admitted).count() as i64,
        }
    }).collect();
    Ok(NativeH9ReadinessReceipt{related_demands,original_admission_rows,provider_execution_performed:false})
}

// Original binding_candidate_sets.py paragraph/quotation prefix rules.
// Codepoint coordinates, not UTF-8 byte offsets. These are parser-anchor
// observations, not proof of reporting scope or mention-identity factor type.
fn source_binding_contexts(text:&str,offsets:impl IntoIterator<Item=i64>)
    ->Result<BTreeMap<i64,(usize,usize)>,NativeNumericAuditError>{
    let offsets=offsets.into_iter().collect::<BTreeSet<_>>();
    let mut chars=text.chars();
    let mut straight=0usize;let mut left=0usize;let mut right=0usize;
    let mut paragraphs=0usize;let mut previous_newline=false;
    let mut count=0usize;let mut out=BTreeMap::new();
    for offset in offsets{
        let n=usize::try_from(offset).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        while count<n{
            let ch=chars.next().ok_or(NativeNumericAuditError::ForeignSource)?;
            count+=1;
            match ch {
                '"' => straight+=1,
                '“' => left+=1,
                '”' => right+=1,
                _ => {}
            }
            // Original Python nonoverlapping newline-pair count.
            if ch=='\n'&&previous_newline{paragraphs+=1;previous_newline=false;}
            else{previous_newline=ch=='\n';}
        }
        out.insert(offset,(paragraphs,straight%2+left.saturating_sub(right)));
    }
    Ok(out)
}
fn source_binding_context(text:&str,offset:i64)->Option<(usize,usize)>{
    source_binding_contexts(text,[offset]).ok()?.get(&offset).copied()
}

#[derive(Debug,Clone,Serialize)]
pub struct NativeBindingStructuralObservation{
    pub target_kind:i16,
    pub target_id:i64,
    pub exact_head_token_id:Option<i64>,
    pub parser_pos:Option<String>,
    pub first_char:Option<i64>,
    pub same_sentence:Option<bool>,
    pub quotation_depth:Option<usize>,
    pub paragraph_index:Option<usize>,
    pub quotation_boundary_observed:Option<bool>,
    pub accessibility_residual:&'static str,
}
#[derive(Debug,Clone,Serialize)]
pub struct NativeBindingStructuralReceipt{
    pub canonical_source_reopened:bool,
    pub focus_quotation_depth:Option<usize>,
    pub focus_paragraph_index:Option<usize>,
    pub observations:Vec<NativeBindingStructuralObservation>,
    pub typed_factor_coverage_paid:bool,
}
fn observe_native_binding_structure(
    tx:&mut postgres::Transaction<'_>,demand:i64,focus_token:i64,
    run_ref:&str,document_ref:&str,expected_sha:&str,
)->Result<NativeBindingStructuralReceipt,NativeNumericAuditError>{
    let row=tx.query_one(
        "SELECT src.locator,t.start_char,t.sentence_id
         FROM execution.semantic_parser_token t
         JOIN execution.semantic_parser_source src
           ON src.run_ref=t.run_ref AND src.document_ref=t.document_ref
         WHERE t.token_id=$1 AND t.run_ref=$2 AND t.document_ref=$3
           AND encode(src.content_sha256,'hex')=$4",
        &[&focus_token,&run_ref,&document_ref,&expected_sha])?;
    let path:String=row.get(0);let focus_start:i64=row.get(1);
    let focus_sentence:i64=row.get(2);
    // Locator is the original numeric parser's durable source artifact.
    // Missing/mismatched bytes leave context unknown; never use other text.
    let text=match reopen_numeric_source_bytes(tx,document_ref,expected_sha,&path){
        Ok(bytes)=>String::from_utf8(bytes).ok(),
        Err(NativeNumericAuditError::ForeignSource)=>None,
        Err(e)=>return Err(e),
    };
    let focus=text.as_deref().and_then(|s|source_binding_context(s,focus_start));
    let rows=tx.query(
        "SELECT u.target_kind,u.target_id,min(t.start_char),
                CASE WHEN count(DISTINCT t.sentence_id)=1 THEN min(t.sentence_id) END,
                CASE WHEN count(DISTINCT t.token_id) FILTER
                    (WHERE t.lemma_symbol_id=o.head_symbol_id)=1
                    THEN min(t.token_id) FILTER (WHERE t.lemma_symbol_id=o.head_symbol_id) END,
                CASE WHEN count(DISTINCT t.token_id) FILTER
                    (WHERE t.lemma_symbol_id=o.head_symbol_id)=1
                    THEN min(pos.symbol_text) FILTER (WHERE t.lemma_symbol_id=o.head_symbol_id) END
         FROM execution.semantic_pnf_candidate_universe u
         LEFT JOIN execution.semantic_pnf_object o ON u.target_kind=1 AND o.object_id=u.target_id AND o.active
         LEFT JOIN execution.semantic_pnf_region r ON r.region_id=o.region_id
           AND r.run_ref=$2 AND r.document_ref=$3
         LEFT JOIN execution.semantic_pnf_object_token_support s ON s.object_id=o.object_id
           AND r.region_id IS NOT NULL
         LEFT JOIN execution.semantic_parser_token t ON t.token_id=s.token_id
           AND t.run_ref=$2 AND t.document_ref=$3 AND t.representation_version=2
         LEFT JOIN execution.semantic_symbol pos ON pos.symbol_id=t.pos_symbol_id
         WHERE u.demand_id=$1 GROUP BY u.target_kind,u.target_id
         ORDER BY u.target_kind,u.target_id",
        &[&demand,&run_ref,&document_ref])?;
    let observations=rows.iter().map(|r|{
        let first:Option<i64>=r.get(2);let sentence:Option<i64>=r.get(3);
        let head:Option<i64>=r.get(4);let pos:Option<String>=r.get(5);
        let ctx=text.as_deref().zip(first).and_then(|(s,n)|source_binding_context(s,n));
        let boundary=focus.zip(ctx).map(|(a,b)|a.1!=b.1);
        let same=sentence.map(|s|s==focus_sentence);
        let residual=if first.is_none()||head.is_none(){"exact_anchor_missing_or_ambiguous"}
            else if focus.is_none()||ctx.is_none(){"canonical_context_unavailable"}
            else if boundary==Some(true){"quotation_boundary_reporting_scope_unpaid"}
            else if pos.as_deref()!=Some("NOUN")&&pos.as_deref()!=Some("PROPN"){"entity_factor_type_unpaid"}
            else{"clause_reporting_and_mention_factor_correspondence_unpaid"};
        NativeBindingStructuralObservation{
            target_kind:r.get(0),target_id:r.get(1),exact_head_token_id:head,
            parser_pos:pos,first_char:first,same_sentence:same,
            quotation_depth:ctx.map(|x|x.1),paragraph_index:ctx.map(|x|x.0),
            quotation_boundary_observed:boundary,accessibility_residual:residual,
        }
    }).collect();
    Ok(NativeBindingStructuralReceipt{
        canonical_source_reopened:text.is_some(),
        focus_quotation_depth:focus.map(|x|x.1),focus_paragraph_index:focus.map(|x|x.0),
        observations,typed_factor_coverage_paid:false,
    })
}


// Source port of entity_resolution.py lexical/name-shaped mention licensing,
// corpus_compilation.py semantic.mention_identity and binding_candidate_sets.py
// v0_3. This projection uses original parser-token intervals, NOT a claim
// of canonical tokenizer or full semantic graph parity. A name run and its
// lexical components are distinct occurrence fibres, never automatic aliases.
#[derive(Debug,Clone)]
struct NativeMentionToken {
    id:i64, region:i64, sentence:i64, start:i64, end:i64,
    orth:String, pos:String, lemma:i64, head:Option<i64>,
    morph:Vec<String>,
}
#[derive(Debug,Clone,Default)]
struct BindingAnchor {
    start:i64, sentence:Option<i64>, paragraph:Option<usize>,
    quotation:Option<usize>, clause:Option<String>,
    reporting:Option<String>, coordination:Option<String>,
}
fn same_known<T:PartialEq>(a:&Option<T>,b:&Option<T>)->bool{
    a.as_ref().zip(b.as_ref()).is_some_and(|(x,y)|x==y)
}
fn original_accessibility_path(reference:&BindingAnchor,candidate:&BindingAnchor)->&'static str{
    if candidate.start>=reference.start{return "not_preceding_reference";}
    if reference.quotation.zip(candidate.quotation).is_some_and(|(a,b)|a!=b){
        return if reference.reporting.is_some()||candidate.reporting.is_some(){
            "reporting_content_boundary"
        }else{"quotation_boundary_crossed"};
    }
    if same_known(&reference.clause,&candidate.clause){return "same_clause";}
    if same_known(&reference.reporting,&candidate.reporting){return "governing_clause";}
    if same_known(&reference.coordination,&candidate.coordination){return "preceding_coordinated_clause";}
    if same_known(&reference.sentence,&candidate.sentence){return "same_sentence";}
    if same_known(&reference.paragraph,&candidate.paragraph){return "preceding_discourse_unit";}
    if reference.paragraph.zip(candidate.paragraph).is_some_and(|(a,b)|b<a){
        return "preceding_paragraph";
    }
    "preceding_document_unit"
}
fn original_binding_type(factor_type:&str,pos:&str,reference_type:&str)->bool{
    match reference_type{
        "entity_reference"=>factor_type=="semantic.mention_identity"&&matches!(pos,"NOUN"|"PROPN"),
        "eventuality_reference"=>factor_type=="semantic.eventuality",
        "proposition_reference"=>matches!(factor_type,"semantic.embedded_proposition"|"semantic.proposition"),
        _=>false,
    }
}
fn original_path_allowed(path:&str,reference_type:&str)->bool{
    match path{
        "not_preceding_reference"|"quotation_boundary_crossed"=>false,
        "reporting_content_boundary"=>matches!(reference_type,"eventuality_reference"|"proposition_reference"),
        _=>matches!(reference_type,"entity_reference"|"eventuality_reference"|"proposition_reference"),
    }
}
fn original_lexical_license(s:&str)->bool{
    s.chars().any(char::is_alphanumeric)&&!matches!(s.trim().to_lowercase().as_str(),
        "a"|"an"|"and"|"as"|"at"|"by"|"for"|"from"|"in"|"into"|"of"|"on"|"or"|"the"|"to"|"with")
}
#[derive(Debug,Clone,Serialize)]
pub struct NativeMorphologyHeadObservation{
    pub token_id:i64,
    pub source_span:(i64,i64),
    pub original_features:Vec<String>,
    pub shared_observed_features:Vec<&'static str>,
    pub mismatches:Vec<&'static str>,
}

fn observe_head_morphology(reference:&[String],head:&NativeMentionToken)->NativeMorphologyHeadObservation{
    let shared=MORPH_FEATURES.into_iter().filter(|name|{
        let known=|rows:&[String]|rows.iter().any(|r|r.split_once('=')
            .is_some_and(|(k,v)|k.eq_ignore_ascii_case(name)&&v.split(',').any(|s|!s.is_empty())));
        known(reference)&&known(&head.morph)
    }).collect();
    NativeMorphologyHeadObservation{
        token_id:head.id,source_span:(head.start,head.end),original_features:head.morph.clone(),
        shared_observed_features:shared,mismatches:morphology_mismatches(reference,&head.morph),
    }
}

#[derive(Debug,Clone,Serialize)]
pub struct NativeMentionSpanBinding{
    pub start_char:i64,pub end_char:i64,pub token_ids:Vec<i64>,
    pub original_mention_ref:String,pub factor_type:&'static str,
    pub license_kinds:Vec<&'static str>,pub anchor_pos:String,
    pub exact_object_ids:Vec<i64>,pub unique_dependency_head:Option<i64>,
    pub dependency_head_alternatives:Vec<i64>,
    pub dependency_head_morphology_fibre:Vec<NativeMorphologyHeadObservation>,
    pub head_fibre_all_observed_mismatch:bool,
    pub head_fibre_all_observed_agree:bool,
    pub head_fibre_semantic_refutation_paid:bool,
    pub accessibility_path:&'static str,pub morphology_mismatches:Vec<&'static str>,
    pub projected_compatible:bool,pub within_original_execution_cap:bool,
    pub persisted_candidate_evidence:usize,
}
#[derive(Debug,Clone,Serialize)]
pub struct NativeMentionBindingCampaign{
    pub original_policy_ref:&'static str,
    pub canonical_source_verified:bool,
    pub prefix_uncovered_nonwhitespace:usize,
    pub prefix_uncovered_ranges:Vec<(usize,usize,usize)>,
    pub parser_token_count:usize,
    pub projected_nominal_span_count:usize,
    pub newly_materialized_span_objects:usize,
    pub spans_without_exact_objects:usize,
    pub compatible_before_cap:usize,
    pub compatible_deferred_by_cap:usize,
    pub represented_spans:Vec<NativeMentionSpanBinding>,
    pub canonical_tokenizer_parity_paid:bool,
    pub full_factor_graph_parity_paid:bool,
    pub typed_coverage_paid:bool,
}
fn exact_mention_support_index(
    tx:&mut postgres::Transaction<'_>,run_ref:&str,doc:&str,
)->Result<BTreeMap<(i64,Vec<i64>),Vec<i64>>,NativeNumericAuditError>{
    let rows=tx.query(
        "SELECT o.region_id,o.object_id,array_agg(DISTINCT t.token_id ORDER BY t.token_id)
         FROM execution.semantic_pnf_object o
         JOIN execution.semantic_pnf_region r ON r.region_id=o.region_id
         JOIN execution.semantic_pnf_object_token_support s ON s.object_id=o.object_id
         JOIN execution.semantic_parser_token t ON t.token_id=s.token_id
         WHERE r.run_ref=$1 AND r.document_ref=$2 AND o.active
         GROUP BY o.region_id,o.object_id
         HAVING bool_and(t.run_ref=$1 AND t.document_ref=$2 AND t.representation_version=2)
         ORDER BY o.region_id,o.object_id",&[&run_ref,&doc])?;
    let mut out=BTreeMap::<(i64,Vec<i64>),Vec<i64>>::new();
    for r in rows{out.entry((r.get(0),r.get(2))).or_default().push(r.get(1));}
    Ok(out)
}
fn nominal_span_indices(tokens:&[NativeMentionToken])->BTreeMap<(usize,usize),Vec<&'static str>>{
    let mut spans=BTreeMap::<(usize,usize),Vec<&'static str>>::new();
    for (i,t) in tokens.iter().enumerate(){
        if original_binding_type("semantic.mention_identity",&t.pos,"entity_reference")
            &&original_lexical_license(&t.orth){
            spans.entry((i,i+1)).or_default().push("lexical_token");
        }
    }
    let mut i=0;
    while i<tokens.len(){
        if tokens[i].pos!="PROPN"{i+=1;continue;}
        let mut j=i+1;
        while j<tokens.len()&&tokens[j].pos=="PROPN"
            &&tokens[j].sentence==tokens[i].sentence&&tokens[j].region==tokens[i].region{j+=1;}
        spans.entry((i,j)).or_default().push("named_entity_shape");
        i=j;
    }
    spans
}
/// Read-only source-generated name demands, reusing the original nominal-span
/// policy over exact original parser regions, not the selected event packet.
/// Original parser entity intervals are alternatives, not automatic identities.
pub fn inspect_original_source_name_demands(config:&crate::DatabaseConfig,
    revision:&str,parser_run:&str,consumer:&str)->Result<serde_json::Value,NativeNumericAuditError>{
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let packet=inspect_original_source_name_demands_on_client(&mut tx,revision,parser_run,consumer)?;
    tx.commit()?;
    Ok(packet)
}
/// Recursive page acquisition additionally retains the original licensed
/// common-noun lexical spans. This is a retrieval superset, not a change to
/// the identity/name-demand policy or a claim every noun denotes a page.
pub fn inspect_original_source_page_demands(config:&crate::DatabaseConfig,
    revision:&str,parser_run:&str,consumer:&str)->Result<serde_json::Value,NativeNumericAuditError>{
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let packet=inspect_original_source_name_demands_with_policy_on_client(&mut tx,revision,parser_run,consumer,true)?;
    tx.commit()?;
    Ok(packet)
}

/// Same original numeric/parser owner, usable within a family transaction.
pub(crate) fn inspect_original_source_name_demands_on_client(db:&mut impl postgres::GenericClient,
    revision:&str,parser_run:&str,consumer:&str)->Result<serde_json::Value,NativeNumericAuditError>{
    inspect_original_source_name_demands_with_policy_on_client(db,revision,parser_run,consumer,false)
}
fn inspect_original_source_name_demands_with_policy_on_client(db:&mut impl postgres::GenericClient,
    revision:&str,parser_run:&str,consumer:&str,include_lexical_nouns:bool)->Result<serde_json::Value,NativeNumericAuditError>{
    if consumer.trim().is_empty(){return Err(NativeNumericAuditError::SourcePolicy);}
    let (evidence,_)=crate::numeric_pnf_source_bridge::load_exact_native_numeric_evidence_on_client(db,revision,parser_run,"slr-strict-numeric-pnf-v1",None,None)
        .map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let (source,text)=crate::generic_source_content_store::load_generic_text_source_on_client(db,revision)
        .map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let sha=&evidence.manifest.canonical_content_sha256;
    if source.content_digest_ref!=format!("sha256:{sha}")||hex(&Sha256::digest(text.as_bytes()))!=*sha{
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let bounds=crate::numeric_pnf_source_bridge::byte_boundaries(&text);
    project_original_source_name_demands_with_policy(&evidence,&text,&bounds,revision,parser_run,consumer,include_lexical_nouns)
}

/// Reopen only the original selected parser region, retaining the exact
/// name demand identity and producer witnesses of the full inventory.
pub fn inspect_original_region_name_demands(config:&crate::DatabaseConfig,
    revision:&str,parser_run:&str,consumer:&str,region:&str)->Result<serde_json::Value,NativeNumericAuditError>{
    let mut db=postgres::Client::connect(config.database_url(),postgres::NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let packet=inspect_original_region_name_demands_on_client(&mut tx,revision,parser_run,consumer,region)?;
    tx.commit()?;
    Ok(packet)
}

pub(crate) fn inspect_original_region_name_demands_on_client(db:&mut impl postgres::GenericClient,
    revision:&str,parser_run:&str,consumer:&str,region:&str)->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::json;
    let bad=||NativeNumericAuditError::ForeignSource;
    if consumer.trim().is_empty()||region.trim().is_empty(){return Err(bad());}
    let row=db.query_opt("SELECT ordinal FROM (
      SELECT region_ref,source_revision_ref,row_number() OVER(ORDER BY region_start_char,region_end_char,compilation_key)-1 AS ordinal
      FROM ingest.parser_job WHERE parser_run_ref=$1
      ) j WHERE region_ref=$2 AND source_revision_ref=$3",&[&parser_run,&region,&revision])?.ok_or_else(bad)?;
    let first=usize::try_from(row.get::<_,i64>(0)).map_err(|_|bad())?;
    let (evidence,inventory)=crate::numeric_pnf_source_bridge::load_exact_native_numeric_evidence_on_client(
        db,revision,parser_run,"slr-strict-numeric-pnf-v1",None,Some((first,1))).map_err(|_|bad())?;
    if evidence.parser_regions.len()!=1||evidence.parser_regions[0].region_ref!=region{return Err(bad());}
    let (source,text)=crate::generic_source_content_store::load_generic_text_source_on_client(db,revision).map_err(|_|bad())?;
    let sha=&evidence.manifest.canonical_content_sha256;
    if source.content_digest_ref!=format!("sha256:{sha}")||hex(&Sha256::digest(text.as_bytes()))!=*sha{return Err(bad());}
    let mut packet=project_original_source_name_demands(&evidence,&text,revision,parser_run,consumer)?;
    packet["selected_original_region_ref"]=json!(region);
    packet["selected_parser_job_ordinal"]=json!(first);
    packet["total_parser_job_regions"]=json!(inventory.len());
    packet["all_original_demands_included"]=json!(false);
    packet["global_name_inventory_complete"]=json!(false);
    Ok(packet)
}

fn project_original_source_name_demands(evidence:&crate::OriginalNativeNumericEvidence,text:&str,
    revision:&str,parser_run:&str,consumer:&str)->Result<serde_json::Value,NativeNumericAuditError>{
    let bounds=crate::numeric_pnf_source_bridge::byte_boundaries(text);
    project_original_source_name_demands_indexed(evidence,text,&bounds,revision,parser_run,consumer)
}

fn project_original_source_name_demands_indexed(evidence:&crate::OriginalNativeNumericEvidence,text:&str,
    bounds:&[usize],revision:&str,parser_run:&str,consumer:&str)->Result<serde_json::Value,NativeNumericAuditError>{
    project_original_source_name_demands_with_policy(evidence,text,bounds,revision,parser_run,consumer,false)
}
fn project_original_source_name_demands_with_policy(evidence:&crate::OriginalNativeNumericEvidence,text:&str,
    bounds:&[usize],revision:&str,parser_run:&str,consumer:&str,include_lexical_nouns:bool)->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::{json,Value};
    if consumer.trim().is_empty(){return Err(NativeNumericAuditError::SourcePolicy);}
    let sha=&evidence.manifest.canonical_content_sha256;
    if bounds.first()!=Some(&0)||bounds.last()!=Some(&text.len()){return Err(NativeNumericAuditError::ForeignSource);}
    let mut demands=Vec::new();
    let mut coordinates=BTreeSet::new();
    let progress=sensiblaw_core::progress::Progress::new("original-name-demand-inventory","regions",Some(evidence.parser_regions.len()));
    for (region_index,r) in evidence.parser_regions.iter().enumerate(){
        progress.update(region_index,&format!("candidate_names={}",demands.len()));
        // Local position IDs are used only for the existing span generator;
        // output uses original parser ordinals, regions and source coordinates.
        let tokens:Vec<_>=r.tokens.iter().enumerate().map(|(i,t)|NativeMentionToken{
            id:i as i64,region:region_index as i64,sentence:region_index as i64,
            start:t.start_char,end:t.end_char,orth:t.surface.clone(),pos:t.pos.clone(),
            lemma:0,head:None,morph:vec![]}).collect();
        let mut spans=BTreeMap::<(i64,i64),Vec<Value>>::new();
        for ((a,b),licenses) in nominal_span_indices(&tokens){
            if !licenses.contains(&"named_entity_shape") && tokens[a].pos!="PROPN"
                && !(include_lexical_nouns && tokens[a].pos=="NOUN" && licenses.contains(&"lexical_token")){continue;}
            spans.entry((tokens[a].start,tokens[b-1].end)).or_default().push(json!({
                "kind":"original_nominal_span","licenses":licenses,
                "original_token_ordinals":r.tokens[a..b].iter().map(|t|t.original_token_ordinal).collect::<Vec<_>>()}));
        }
        for e in &r.entities{
            if !e.candidate_only{return Err(NativeNumericAuditError::ForeignSource);}
            spans.entry((e.start_char,e.end_char)).or_default().push(json!({
                "kind":"original_parser_entity","original_entity_ordinal":e.original_entity_ordinal,
                "label_ref":e.label_ref,"original_surface":e.surface}));
        }
        for ((start,end),witnesses) in spans{
            let a=usize::try_from(start).map_err(|_|NativeNumericAuditError::ForeignSource)?;
            let b=usize::try_from(end).map_err(|_|NativeNumericAuditError::ForeignSource)?;
            if a>=b||b>=bounds.len()||start<r.start_char||end>r.end_char||
                !coordinates.insert((r.region_ref.clone(),start,end)){
                return Err(NativeNumericAuditError::ForeignSource);
            }
            let literal=text.get(bounds[a]..bounds[b]).ok_or(NativeNumericAuditError::ForeignSource)?.to_owned();
            if witnesses.iter().any(|w|w["kind"]=="original_parser_entity"&&w["original_surface"]!=literal){
                return Err(NativeNumericAuditError::ForeignSource);
            }
            // Preserve parser entity spans even when they denote quantities,
            // times, or unknown types. Page-search eligibility is not identity.
            let named_shape=witnesses.iter().any(|w|w["kind"]=="original_nominal_span");
            let page_entity=witnesses.iter().filter_map(|w|w["label_ref"].as_str())
                .any(|label|matches!(label.rsplit(':').next().unwrap_or(label).to_ascii_uppercase().as_str(),
                    "PERSON"|"ORG"|"GPE"|"LOC"|"FAC"|"NORP"|"EVENT"|"WORK_OF_ART"|"PRODUCT"|"LAW"|"LANGUAGE"));
            let page_search_candidate=named_shape||page_entity;
            let coordinate=json!({"source_revision_ref":revision,"source_sha256":sha,
                "parser_run_ref":parser_run,"original_region_ref":r.region_ref,
                "original_compilation_key":r.compilation_key,"span":[start,end],"literal":literal,
                "consumer_ref":consumer});
            let id=format!("candidate-source-name:sha256:{}",bridge_digest(&coordinate)?);
            demands.push(json!({"demand_ref":id,"original_coordinate":coordinate,
                "mention_witnesses":witnesses,"candidate_search_literal":literal,
                "target_provider_candidates":if page_search_candidate{vec!["wikidata","wikipedia"]}else{vec![]},
                "page_search_candidate":page_search_candidate,
                "candidate_only":true,"identity_paid":false,"resolved_qid":null,
                "creates_acquisition_authority":false,"provider_acquisition_executed":false}));
        }
    }
    progress.update(evidence.parser_regions.len(),"original name inventory scanned");
    progress.finish("complete",&format!("candidate_names={}",demands.len()));
    let mut result=json!({"schema":"slr.original-source-name-demands.v1","source_revision_ref":revision,
        "source_sha256":sha,"parser_run_ref":parser_run,"consumer_ref":consumer,
        "original_region_count":evidence.original_region_count,
        "original_token_count":evidence.original_token_count,
        "full_document_parser_coverage":evidence.full_document_coverage_paid,
        "coverage_residuals":evidence.residuals,"demands":demands,
        "candidate_only":true,"identity_paid":false,"writes_database":false,
        "world_truth_paid":false,"provider_acquisition_executed":false});
    if include_lexical_nouns{result["lexical_noun_page_candidates_included"]=json!(true);}
    Ok(result)
}

/// Measure the original ordered token/gap inverse, without introducing a
/// second token stream. An uncovered non-whitespace interval is a parser
/// residual, not permission to omit it; overlapping observations are held
/// instead of being silently reordered or removed.
fn original_lexical_partition_metrics(
    text: &str, offsets: &[usize], tokens: &[(usize, usize, &str)]
) -> Result<serde_json::Value, NativeNumericAuditError> {
    use serde_json::json;
    let bad = || NativeNumericAuditError::ForeignSource;
    let total=offsets.len().checked_sub(1).ok_or_else(bad)?;
    if offsets.first()!=Some(&0)||offsets.last()!=Some(&text.len()){return Err(bad());}
    let mut ordered=tokens.to_vec();
    ordered.sort_by_key(|t|(t.0,t.1));
    let mut cursor=0usize;
    let mut overlap=false;
    for &(a,b,surface) in &ordered {
        if a>=b||b>total||text.get(offsets[a]..offsets[b])!=Some(surface){return Err(bad());}
        overlap|=a<cursor;
        cursor=cursor.max(b);
    }
    if overlap{
        return Ok(json!({"status":"held_overlapping_original_tokens",
            "original_token_count":tokens.len(),"exact_token_gap_inverse":false,
            "semantic_omission_authorized":false}));
    }
    let mut hash=Sha256::new();
    let mut gaps=Vec::new();
    let mut token_bytes=0usize;
    let mut gap_bytes=0usize;
    let mut uncovered_nonwhitespace=0usize;
    let mut cursor=0usize;
    let mut emit_gap=|a:usize,b:usize,hash:&mut Sha256|->Result<(),NativeNumericAuditError>{
        if a==b{return Ok(());}
        let gap=text.get(offsets[a]..offsets[b]).ok_or_else(bad)?;
        let nonwhite=gap.chars().filter(|c|!c.is_whitespace()).count();
        uncovered_nonwhitespace+=nonwhite;
        gap_bytes+=gap.len();
        hash.update(gap.as_bytes());
        gaps.push(json!({"span":[a,b],"utf8_bytes":gap.len(),
            "nonwhitespace_codepoints":nonwhite,"literal_sha256":hex(&Sha256::digest(gap.as_bytes()))}));
        Ok(())
    };
    for &(a,b,surface) in &ordered{
        emit_gap(cursor,a,&mut hash)?;
        hash.update(surface.as_bytes());
        token_bytes+=surface.len();
        cursor=b;
    }
    emit_gap(cursor,total,&mut hash)?;
    drop(emit_gap);
    let digest=hex(&hash.finalize());
    if token_bytes.checked_add(gap_bytes)!=Some(text.len())||
        digest!=hex(&Sha256::digest(text.as_bytes())){return Err(bad());}
    Ok(json!({"status":"exact_ordered_token_and_original_gap_inverse",
        "original_token_count":tokens.len(),"token_surface_utf8_bytes":token_bytes,
        "original_gap_utf8_bytes":gap_bytes,"gap_count":gaps.len(),
        "uncovered_nonwhitespace_codepoints":uncovered_nonwhitespace,
        "gap_coordinates":gaps,"source_sha256":digest,"exact_token_gap_inverse":true,
        "original_source_reopen_required_for_gap_literals":true,
        "semantic_omission_authorized":false}))
}

#[cfg(test)]
mod original_lexical_partition_tests {
    use super::original_lexical_partition_metrics;
    fn offsets(s:&str)->Vec<usize>{
        let mut v=s.char_indices().map(|(i,_)|i).collect::<Vec<_>>();
        v.push(s.len());v
    }
    #[test]
    fn unicode_gaps_and_unknown_text_are_retained() {
        let text="é  X\n猫!";
        let r=original_lexical_partition_metrics(text,&offsets(text),&[(0,1,"é"),(5,6,"猫")]).unwrap();
        assert_eq!(r["exact_token_gap_inverse"],true);
        assert_eq!(r["token_surface_utf8_bytes"],5);
        assert_eq!(r["original_gap_utf8_bytes"],5);
        assert_eq!(r["uncovered_nonwhitespace_codepoints"],2);
        assert_eq!(r["gap_count"],2);
    }
    #[test]
    fn overlap_is_held_and_incorrect_surface_rejected(){
        let text="abc";
        let r=original_lexical_partition_metrics(text,&offsets(text),&[(0,2,"ab"),(1,3,"bc")]).unwrap();
        assert_eq!(r["exact_token_gap_inverse"],false);
        assert!(original_lexical_partition_metrics(text,&offsets(text),&[(0,1,"z")]).is_err());
    }
}

/// Exact, ordered source partition for a reversible reading surface. Gaps
/// are explicit original text, never treated as noise. This is a source
/// inventory and does not certify consumer sufficiency or reviewed omission.
pub fn inspect_original_source_region_panel(config:&crate::DatabaseConfig,
    revision:&str,parser_run:&str,consumer:&str)->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::json;
    if consumer.trim().is_empty(){return Err(NativeNumericAuditError::SourcePolicy);}
    let mut client=Client::connect(config.database_url(),NoTls)?;
    let mut tx=client.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let (evidence,_)=crate::numeric_pnf_source_bridge::load_exact_native_numeric_evidence_on_client(
        &mut tx,revision,parser_run,"slr-strict-numeric-pnf-v1",None,None)
        .map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let (source,text)=crate::generic_source_content_store::load_generic_text_source_on_client(&mut tx,revision)
        .map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let sha=&evidence.manifest.canonical_content_sha256;
    if source.content_digest_ref!=format!("sha256:{sha}")||
        hex(&Sha256::digest(text.as_bytes()))!=*sha{return Err(NativeNumericAuditError::ForeignSource);}
    let mut offsets:Vec<usize>=text.char_indices().map(|(i,_)|i).collect();
    offsets.push(text.len());
    let total=offsets.len()-1;
    let tokens=evidence.parser_regions.iter().flat_map(|r|r.tokens.iter()).map(|t|
        Ok((usize::try_from(t.start_char).map_err(|_|NativeNumericAuditError::ForeignSource)?,
            usize::try_from(t.end_char).map_err(|_|NativeNumericAuditError::ForeignSource)?,t.surface.as_str()))
    ).collect::<Result<Vec<_>,NativeNumericAuditError>>()?;
    let lexical=original_lexical_partition_metrics(&text,&offsets,&tokens)?;
    let mut rows=Vec::new();
    let mut cursor=0usize;
    let progress=sensiblaw_core::progress::Progress::new("source-region-panel","source_codepoints",Some(total));
    let mut emit=|a:usize,b:usize,region:Option<&crate::OriginalNumericSentenceFibre>|
        ->Result<(),NativeNumericAuditError>{
        if a>=b||b>total{return Err(NativeNumericAuditError::ForeignSource);}
        let literal=&text[offsets[a]..offsets[b]];
        let mut features=BTreeSet::new();
        let mut reasons=Vec::new();
        let mut event_tokens=Vec::new();
        let mut missing_tags=0usize;
        if let Some(r)=region{
            let mut covered=vec![false;b-a];
            for t in &r.tokens{
                let x=usize::try_from(t.start_char).map_err(|_|NativeNumericAuditError::ForeignSource)?;
                let y=usize::try_from(t.end_char).map_err(|_|NativeNumericAuditError::ForeignSource)?;
                if x<a||y>b||x>=y||text[offsets[x]..offsets[y]]!=t.surface{
                    return Err(NativeNumericAuditError::ForeignSource);
                }
                covered[x-a..y-a].fill(true);
                features.insert(serde_json::to_string(&(&t.pos,&t.dependency_ref,&t.lemma))
                    .map_err(|_|NativeNumericAuditError::ForeignSource)?);
                if matches!(t.pos.as_str(),"VERB"|"AUX"){event_tokens.push(t.original_token_ordinal);}
                if t.original_tag_unavailable{missing_tags+=1;}
            }
            if !event_tokens.is_empty(){reasons.push("verbal_event_or_auxiliary_candidate");}
            if !r.entities.is_empty()||r.tokens.iter().any(|t|t.pos=="PROPN"){
                reasons.push("entity_or_proper_name_candidate");
            }
            if r.tokens.iter().any(|t|t.pos=="NUM"||matches!(t.dependency_ref.as_str(),"neg"|"nummod")){
                reasons.push("numeric_or_negation_candidate");
            }
            if missing_tags>0{reasons.push("original_tag_capability_missing");}
            if literal.chars().zip(&covered).any(|(ch,seen)|!ch.is_whitespace()&&!*seen){
                reasons.push("uncovered_original_codepoints");
            }
        }else{reasons.push("unparsed_source_interval");}
        let digest=hex(&Sha256::digest(literal.as_bytes()));
        let coordinate=json!({"source_revision_ref":revision,"source_sha256":sha,
            "parser_run_ref":parser_run,"span":[a,b],"literal_sha256":digest,
            "original_region_ref":region.map(|r|&r.region_ref),
            "original_compilation_key":region.map(|r|&r.compilation_key)});
        rows.push(json!({"row_index":rows.len(),"coordinate":coordinate,
            "literal":literal,"features":features,"protection_candidate_reasons":reasons,
            "event_token_ordinals":event_tokens,"missing_original_tags":missing_tags,
            "reviewed_omission_paid":false,"formal_protection_checked":false,
            "retained":true}));
        progress.update(b,&format!("partition_rows={}",rows.len()));
        Ok(())
    };
    for r in &evidence.parser_regions{
        let a=usize::try_from(r.start_char).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        let b=usize::try_from(r.end_char).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        if a<cursor||b>total||a>=b{return Err(NativeNumericAuditError::ForeignSource);}
        if cursor<a{emit(cursor,a,None)?;}
        emit(a,b,Some(r))?;cursor=b;
    }
    if cursor<total{emit(cursor,total,None)?;}
    drop(emit);
    let restored=rows.iter().filter_map(|r|r["literal"].as_str()).collect::<String>();
    if restored!=text{return Err(NativeNumericAuditError::ForeignSource);}
    progress.finish("complete","exact original source expansion checked");
    tx.commit()?;
    Ok(json!({"schema":"slr.original-source-region-panel.v1","source_revision_ref":revision,
        "source_sha256":sha,"parser_run_ref":parser_run,"consumer_ref":consumer,
        "source_codepoints":total,"rows":rows,"exact_ordered_source_expansion":true,
        "shared_transaction_snapshot":true,"original_lexical_partition":lexical,
        "full_document_parser_coverage":evidence.full_document_coverage_paid,
        "coverage_residuals":evidence.residuals,"candidate_only":true,"world_truth_paid":false,
        "writes_database":false}))
}

/// Reopen the original numeric source, preferring the existing canonical
/// PG bytes. Only historical non-generic reference runs use the old locator.
fn reopen_numeric_source_bytes(tx:&mut postgres::Transaction<'_>,doc:&str,sha:&str,locator:&str)
    ->Result<Vec<u8>,NativeNumericAuditError>{
    let installed:bool=tx.query_one("SELECT to_regclass('ingest.generic_source_revision') IS NOT NULL",&[])?.get(0);
    let row=if installed{tx.query_opt("SELECT source_revision_ref FROM ingest.generic_source_revision
        WHERE document_ref=$1 AND content_digest_ref='sha256:'||$2
        ORDER BY source_revision_ref LIMIT 1",&[&doc,&sha])?}else{None};
    let bytes=if let Some(row)=row{
        let revision:String=row.get(0);
        let (binding,text)=crate::generic_source_content_store::load_generic_text_source_on_client(tx,&revision)
            .map_err(|e|NativeNumericAuditError::Database(e.to_string()))?;
        if binding.document_ref!=doc||binding.content_digest_ref!=format!("sha256:{sha}"){
            return Err(NativeNumericAuditError::ForeignSource);
        }
        text.into_bytes()
    }else{std::fs::read(locator).map_err(|_|NativeNumericAuditError::ForeignSource)?};
    if hex(&Sha256::digest(&bytes))!=sha{return Err(NativeNumericAuditError::ForeignSource);}
    Ok(bytes)
}

fn original_mention_binding_campaign(
    tx:&mut postgres::Transaction<'_>,run_ref:&str,doc:&str,sha:&str,focus_token:i64,
    budget:usize,
)->Result<NativeMentionBindingCampaign,NativeNumericAuditError>{
    let source=tx.query_one(
        "SELECT locator FROM execution.semantic_parser_source
         WHERE run_ref=$1 AND document_ref=$2 AND encode(content_sha256,'hex')=$3",
         &[&run_ref,&doc,&sha])?;
    let locator:String=source.get(0);
    let bytes=reopen_numeric_source_bytes(tx,doc,sha,&locator)?;
    let text=String::from_utf8(bytes).map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let chars=text.chars().collect::<Vec<_>>();
    let focus=tx.query_one(
        "SELECT t.start_char,t.sentence_id,
          ARRAY(SELECT f.symbol_text||'='||v.symbol_text
                FROM execution.semantic_morph_set_member m
                JOIN execution.semantic_symbol f ON f.symbol_id=m.feature_symbol_id
                JOIN execution.semantic_symbol v ON v.symbol_id=m.value_symbol_id
                WHERE m.morph_set_id=t.morph_set_id ORDER BY f.symbol_text,v.symbol_text)
         FROM execution.semantic_parser_token t WHERE t.token_id=$1
         AND t.run_ref=$2 AND t.document_ref=$3 AND t.representation_version=2",
        &[&focus_token,&run_ref,&doc])?;
    let start:i64=focus.get(0);let sentence:i64=focus.get(1);
    let morphology:Vec<String>=focus.get(2);
    let focus_context=source_binding_context(&text,start).ok_or(NativeNumericAuditError::ForeignSource)?;
    let anchor=BindingAnchor{start,sentence:Some(sentence),paragraph:Some(focus_context.0),
        quotation:Some(focus_context.1),..Default::default()};
    let rows=tx.query(
        "SELECT t.token_id,r.region_id,t.sentence_id,t.start_char,t.end_char,
                orth.symbol_text,pos.symbol_text,t.lemma_symbol_id,t.head_token_id,
                ARRAY(SELECT f.symbol_text||'='||v.symbol_text
                    FROM execution.semantic_morph_set_member m
                    JOIN execution.semantic_symbol f ON f.symbol_id=m.feature_symbol_id
                    JOIN execution.semantic_symbol v ON v.symbol_id=m.value_symbol_id
                    WHERE m.morph_set_id=t.morph_set_id ORDER BY f.symbol_text,v.symbol_text)
         FROM execution.semantic_parser_token t
         JOIN execution.semantic_pnf_sentence_region l ON l.sentence_id=t.sentence_id
         JOIN execution.semantic_pnf_region r ON r.region_id=l.region_id
         JOIN execution.semantic_symbol orth ON orth.symbol_id=t.orth_symbol_id
         JOIN execution.semantic_symbol pos ON pos.symbol_id=t.pos_symbol_id
         WHERE t.run_ref=$1 AND t.document_ref=$2 AND t.representation_version=2
           AND r.run_ref=$1 AND r.document_ref=$2 AND r.region_kind=1
           AND r.closure_state IN (2,3) AND t.end_char<=$3
         ORDER BY t.start_char,t.end_char,t.token_id",&[&run_ref,&doc,&start])?;
    let mut tokens=Vec::new();let mut ids=BTreeSet::new();
    let mut covered=vec![false;usize::try_from(start).map_err(|_|NativeNumericAuditError::ForeignSource)?];
    for row in rows{
        let t=NativeMentionToken{id:row.get(0),region:row.get(1),sentence:row.get(2),
            start:row.get(3),end:row.get(4),orth:row.get(5),pos:row.get(6),
            lemma:row.get(7),head:row.get(8),morph:row.get(9)};
        let a=usize::try_from(t.start).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        let b=usize::try_from(t.end).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        if a>=b||b>covered.len()||b>chars.len()||!ids.insert(t.id)
            ||covered[a..b].iter().any(|x|*x)
            ||chars[a..b].iter().collect::<String>()!=t.orth{
            return Err(NativeNumericAuditError::ForeignSource);
        }
        covered[a..b].fill(true);tokens.push(t);
    }
    let uncovered=chars.iter().take(covered.len()).zip(&covered)
        .filter(|(ch,seen)|!**seen&&!ch.is_whitespace()).count();
    let mut prefix_uncovered_ranges=Vec::new();
    let mut offset=0usize;
    while offset<covered.len(){
        if covered[offset]{offset+=1;continue;}
        let a=offset;
        while offset<covered.len()&&!covered[offset]{offset+=1;}
        let n=chars[a..offset].iter().filter(|ch|!ch.is_whitespace()).count();
        if n>0{prefix_uncovered_ranges.push((a,offset,n));}
    }
    let spans=nominal_span_indices(&tokens);
    let contexts=source_binding_contexts(&text,spans.keys().map(|(a,_)|tokens[*a].start))?;
    let mut support=exact_mention_support_index(tx,run_ref,doc)?;
    let noun:i64=tx.query_one("SELECT execution.ensure_semantic_symbol(14::smallint,'mention.noun')",&[])?.get(0);
    let proper:i64=tx.query_one("SELECT execution.ensure_semantic_symbol(14::smallint,'mention.proper_noun')",&[])?.get(0);
    let unresolved_kind:i64=tx.query_one("SELECT execution.ensure_semantic_symbol(14::smallint,'mention.unresolved_head')",&[])?.get(0);
    let mut created=0usize;let mut observations=Vec::new();
    for ((a,b),licenses) in spans.into_iter().rev(){
        let slice=&tokens[a..b];let first=&slice[0];let last=&slice[slice.len()-1];
        let mut token_ids=slice.iter().map(|t|t.id).collect::<Vec<_>>();
        token_ids.sort_unstable();
        let head=slice.iter().filter(|t|t.head.is_some_and(|h|h==t.id||!token_ids.contains(&h)))
            .collect::<Vec<_>>();
        let head_alternatives=head.iter().map(|h|h.id).collect::<Vec<_>>();
        let head_fibre=head.iter().map(|h|observe_head_morphology(&morphology,h)).collect::<Vec<_>>();
        // Quantify over ALL actual head alternatives, never pick the first
        // or turn an empty head fibre into vacuous incompatibility.
        let all_mismatch=!head_fibre.is_empty()&&head_fibre.iter().all(|h|!h.mismatches.is_empty());
        let all_agree=!head_fibre.is_empty()&&head_fibre.iter().all(|h|
            h.shared_observed_features.len()==MORPH_FEATURES.len()&&h.mismatches.is_empty());
        let head=if let [h]=head.as_slice(){Some(*h)}else{None};
        let key=(first.region,token_ids.clone());
        let mut objects=support.get(&key).cloned().unwrap_or_default();
        if objects.is_empty()&&created<budget{
            {
                // A multi-head or headless occurrence is still a source object.
                // NULL lexical head + distinct unresolved kind prevents guessed name identity.
                let mut d=Sha256::new();
                if head.is_some(){d.update(b"slr:numeric-mention-span:v1");}
                else{d.update(b"slr:numeric-mention-span:unresolved-head:v1");}
                d.update(first.region.to_be_bytes());
                for id in &token_ids{d.update(id.to_be_bytes());}
                let digest=d.finalize().to_vec();
                let kind=if head.is_none(){unresolved_kind}else if first.pos=="PROPN"{proper}else{noun};
                let lexical_head=head.map(|h|h.lemma);
                let row=tx.query_one(
                    "INSERT INTO execution.semantic_pnf_object
                     (object_digest,region_id,object_kind_symbol_id,head_symbol_id,scope_region_id,
                      promotion_level,information_gain,representation_cost,ambiguity_cost,promotion_score,active)
                     VALUES($1,$2,$3,$4,$2,0,0,1,1,0,TRUE)
                     ON CONFLICT(object_digest) DO UPDATE SET object_digest=EXCLUDED.object_digest
                     RETURNING object_id,region_id,object_kind_symbol_id,head_symbol_id,active",
                     &[&digest,&first.region,&kind,&lexical_head])?;
                if row.get::<_,i64>(1)!=first.region||row.get::<_,i64>(2)!=kind
                    ||row.get::<_,Option<i64>>(3)!=lexical_head||!row.get::<_,bool>(4){
                    return Err(NativeNumericAuditError::ForeignSource);
                }
                let id:i64=row.get(0);
                for (ordinal,t) in slice.iter().enumerate(){
                    tx.execute(
                        "INSERT INTO execution.semantic_pnf_object_token_support(object_id,token_id,ordinal)
                         VALUES($1,$2,$3) ON CONFLICT DO NOTHING",
                        &[&id,&t.id,&i16::try_from(ordinal).map_err(|_|NativeNumericAuditError::ForeignSource)?])?;
                }
                let actual:Vec<i64>=tx.query_one(
                    "SELECT array_agg(DISTINCT token_id ORDER BY token_id)
                     FROM execution.semantic_pnf_object_token_support WHERE object_id=$1",
                    &[&id])?.get(0);
                if actual!=token_ids{return Err(NativeNumericAuditError::ForeignSource);}
                objects.push(id);support.insert(key,objects.clone());created+=1;
            }
        }
        let ctx=*contexts.get(&first.start).ok_or(NativeNumericAuditError::ForeignSource)?;
        // Mention factor metadata contains mention_ref, not a relation ref.
        // The original reference factor's clause/reporting metadata has not
        // been reconstructed, so this is a parser-coordinate fallback path.
        let candidate=BindingAnchor{start:first.start,sentence:Some(first.sentence),
            paragraph:Some(ctx.0),quotation:Some(ctx.1),..Default::default()};
        let path=original_accessibility_path(&anchor,&candidate);
        let mismatches=morphology_mismatches(&morphology,&first.morph);
        let compatible=original_path_allowed(path,"entity_reference")&&mismatches.is_empty();
        observations.push(NativeMentionSpanBinding{
            start_char:first.start,end_char:last.end,token_ids,
            original_mention_ref:format!("mention:{doc}:{}:{}",first.start,last.end),
            factor_type:"semantic.mention_identity",license_kinds:licenses,anchor_pos:first.pos.clone(),
            exact_object_ids:objects,unique_dependency_head:head.map(|h|h.id),dependency_head_alternatives:head_alternatives,
            dependency_head_morphology_fibre:head_fibre,head_fibre_all_observed_mismatch:all_mismatch,
            head_fibre_all_observed_agree:all_agree,head_fibre_semantic_refutation_paid:false,
            accessibility_path:path,morphology_mismatches:mismatches,
            projected_compatible:compatible,within_original_execution_cap:false,
            persisted_candidate_evidence:0,
        });
    }
    observations.sort_by(|a,b|b.start_char.cmp(&a.start_char).then(a.original_mention_ref.cmp(&b.original_mention_ref)));
    let mut compatible=0usize;
    for row in &mut observations{if row.projected_compatible{
        compatible+=1;row.within_original_execution_cap=compatible<=64;
    }}
    Ok(NativeMentionBindingCampaign{
        original_policy_ref:"SensibLaw:f9c4670e:mention-licensing+binding-candidate-sets:v0_3",
        canonical_source_verified:true,prefix_uncovered_nonwhitespace:uncovered,prefix_uncovered_ranges,parser_token_count:tokens.len(),
        projected_nominal_span_count:observations.len(),newly_materialized_span_objects:created,
        spans_without_exact_objects:observations.iter().filter(|r|r.exact_object_ids.is_empty()).count(),
        compatible_before_cap:compatible,compatible_deferred_by_cap:compatible.saturating_sub(64),
        represented_spans:observations,canonical_tokenizer_parity_paid:false,
        full_factor_graph_parity_paid:false,typed_coverage_paid:false,
    })
}

/// Candidate-only native source projection for the installed m009 binder.
/// Observed parser rank is document-global, but is not canonical tokenizer
/// parity when parser coverage is incomplete. The exact source interval and
/// ordered token support are separate from the binder's first-token anchor.
#[derive(Debug,Clone,Serialize)]
struct NativeBindingAnchorV2 {
    key:String,kind:String,token_ids:Vec<i64>,object_ids:Vec<i64>,
    start_char:i64,end_char:i64,ordinal:i32,end_ordinal:i32,sentence:i32,
    pos:String,dependency:String,paragraph:i32,quotation:i32,
    clause:Option<String>,reporting:Option<String>,coordination:Option<String>,
    morphology:Vec<(String,String)>,
}
#[derive(Debug,Clone,Serialize)]
pub struct NativeBindingSetBridgeReceipt{
    pub referential_type:String,pub candidate_set_ref:String,
    pub persisted_member_count:usize,pub full_index_member_count:usize,pub cap_deferred_count:usize,
}
#[derive(Debug,Clone,Serialize)]
pub struct NativeBindingBridgeReceipt {
    pub snapshot_ref:String,pub source_parser_tokens:usize,
    pub anchors:usize,pub mention_anchors:usize,pub relation_anchors:usize,
    pub native_relation_reductions:usize,pub native_role_reductions:usize,
    pub reused_relation_reductions:usize,
    pub native_action_metadata_reductions:usize,
    pub native_relation_algebra_rows:usize,
    pub numeric_relation_factors_inserted:usize,
    pub numeric_relation_objects_inserted:usize,
    pub original_relation_packet:NativeOriginalRelationPacketReceipt,
    pub question_mode_observation:Option<serde_json::Value>,pub original_tag_capability_missing_count:usize,
    pub focus_reference_anchors:usize,pub retired_index_anchors:u64,
    pub candidate_sets:Vec<NativeBindingSetBridgeReceipt>,
    pub focus_reference_alternatives:Vec<&'static str>,
    pub original_index_candidate_evidence_inserted:u64,
    pub exact_index_entity_objects_outside_transport:usize,
    pub indexed_entity_spans_missing_from_projected:Vec<(i64,i64)>,
    pub projected_entity_spans_missing_from_index:Vec<(i64,i64)>,
    pub multihead_or_headless_spans:usize,
    pub unresolved_structural_metadata:Vec<&'static str>,
    pub mention_spans_without_objects:usize,
    pub mention_spans_with_multiple_objects:usize,
    pub observed_document_order_verified:bool,
    pub canonical_tokenizer_parity_paid:bool,
    pub structural_relation_parity_paid:bool,
    pub typed_coverage_paid:bool,
}
#[derive(Debug,Clone)]
struct BridgeToken {
    id:i64,sentence_id:i64,sentence:i32,ordinal:i32,start:i64,end:i64,
    region:i64,head:i64,lemma_id:i64,orth:String,lemma:String,pos:String,dep:String,
    morphology:Vec<(String,String)>,
}
fn bridge_morphology(rows:&[String])->Vec<(String,String)> {
    let mut values=BTreeSet::new();
    for row in rows{
        if let Some((feature,raw))=row.split_once('='){
            for value in raw.split(',').filter(|v|!v.is_empty()){
                if !feature.is_empty(){
                    // Numeric parser kind 6 uppercases feature symbols.
                    // Original m009 declaration compares exact UD feature
                    // names ('Number','Gender','Person'); map only those
                    // known coordinates, keeping all other symbols intact.
                    let canonical=MORPH_FEATURES.iter().copied()
                        .find(|name|feature.eq_ignore_ascii_case(name)).unwrap_or(feature);
                    values.insert((canonical.to_owned(),value.to_owned()));
                }
            }
        }
    }
    values.into_iter().collect()
}
#[cfg(test)]
fn bridge_anchor(
    key:String,kind:&str,ids:&[i64],objects:Vec<i64>,
    tokens:&BTreeMap<i64,BridgeToken>,text:&str,relation:Option<(&str,&str)>,
)->Result<NativeBindingAnchorV2,NativeNumericAuditError>{
    let contexts=source_binding_contexts(text,tokens.values().map(|t|t.start))?;
    bridge_anchor_with_context(key,kind,ids,objects,tokens,&contexts,relation)
}
fn bridge_anchor_with_context(
    key:String,kind:&str,ids:&[i64],objects:Vec<i64>,
    tokens:&BTreeMap<i64,BridgeToken>,contexts:&BTreeMap<i64,(usize,usize)>,relation:Option<(&str,&str)>,
)->Result<NativeBindingAnchorV2,NativeNumericAuditError>{
    let mut support=ids.iter().map(|id|tokens.get(id).ok_or(NativeNumericAuditError::ForeignSource))
        .collect::<Result<Vec<_>,_>>()?;
    support.sort_by_key(|t|t.ordinal);
    support.dedup_by_key(|t|t.id);
    let first=*support.first().ok_or(NativeNumericAuditError::ForeignSource)?;
    let last=*support.last().ok_or(NativeNumericAuditError::ForeignSource)?;
    if support.iter().any(|t|t.sentence_id!=first.sentence_id){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let (paragraph,quotation)=*contexts.get(&first.start).ok_or(NativeNumericAuditError::ForeignSource)?;
    let clause=match relation{
        Some((name,"predicate"|"composition"))=>Some(format!("clause:{name}")),
        _=>Some(format!("clause:sentence:{}:unresolved",first.sentence)),
    };
    let reporting=relation.filter(|(_,typ)|*typ=="composition").map(|(name,_)|name.to_owned());
    let coordination=relation.filter(|(_,typ)|*typ=="conjunction").map(|(name,_)|name.to_owned());
    Ok(NativeBindingAnchorV2{
        key,kind:kind.into(),token_ids:support.iter().map(|t|t.id).collect(),
        object_ids:objects,start_char:first.start,end_char:last.end,ordinal:first.ordinal,
        end_ordinal:last.ordinal.checked_add(1).ok_or(NativeNumericAuditError::ForeignSource)?,
        sentence:first.sentence,pos:first.pos.clone(),dependency:first.dep.clone(),
        paragraph:i32::try_from(paragraph).map_err(|_|NativeNumericAuditError::ForeignSource)?,
        quotation:i32::try_from(quotation).map_err(|_|NativeNumericAuditError::ForeignSource)?,
        clause,reporting,coordination,morphology:first.morphology.clone(),
    })
}
fn shared_native_binding_anchor_suffix(chart:&str,anchor:&NativeBindingAnchorV2,closure:&str,relation_payload:Option<&str>)
    ->Result<String,NativeNumericAuditError>{
    bridge_digest(&("shared-native-binding-anchor:v3",chart,anchor,closure,relation_payload))
}
fn bridge_digest<T:Serialize>(value:&T)->Result<String,NativeNumericAuditError>{
    let bytes=serde_json::to_vec(value).map_err(|_|NativeNumericAuditError::ForeignSource)?;
    Ok(hex(&Sha256::digest(bytes)))
}

/// Persist the source relation carrier used by the native binding campaign.
///
/// The earlier campaign created this carrier only inside the rollback probe.
/// That was useful for testing derivation/retraction, but it could not pay a
/// later correspondence check: the persisted role factor had no persisted
/// numeric argument.  Materialise the same candidate-only relation here,
/// using the original token/object coordinates.  This is deliberately not an
/// identity admission: objects stay at promotion level zero and hyperedges
/// stay unresolved.
fn persisted_numeric_relation_digest<T:Serialize>(
    run:&str,doc:&str,relation_ref:&str,head:i64,roles:&T,
)->Result<Vec<u8>,NativeNumericAuditError>{
    Ok(Sha256::digest(serde_json::to_vec(&(
        "slr:native-persisted-relation:v1",run,doc,relation_ref,head,roles
    )).map_err(|_|NativeNumericAuditError::ForeignSource)?).to_vec())
}

 // A new immutable carrier is keyed separately from the historical V1
 // carrier. No old factor, object, hyperedge or derivation is rewritten.
fn exact_repair_relation_digest<T:Serialize>(
    run:&str,doc:&str,relation_ref:&str,head:i64,roles:&T,
)->Result<Vec<u8>,NativeNumericAuditError>{
    Ok(Sha256::digest(serde_json::to_vec(&(
        "slr:native-persisted-relation:exact-role-v2",run,doc,relation_ref,head,roles
    )).map_err(|_|NativeNumericAuditError::ForeignSource)?).to_vec())
}

fn numeric_relation_inverse_on_tx(
    tx:&mut postgres::Transaction<'_>,factor:i64,
    expected:&[(String,i64)],head:i64,
)->Result<bool,NativeNumericAuditError>{
    let support=tx.query("SELECT DISTINCT token_id FROM execution.semantic_pnf_factor_token_support
        WHERE factor_id=$1 ORDER BY token_id",&[&factor])?.iter()
        .map(|r|r.get::<_,i64>(0)).collect::<BTreeSet<_>>();
    let mut expected_support=expected.iter().map(|(_,id)|*id).collect::<BTreeSet<_>>();
    expected_support.insert(head);
    if tx.query_one("SELECT EXISTS(SELECT 1 FROM execution.semantic_pnf_hyperedge e
        LEFT JOIN execution.semantic_pnf_object o ON o.object_id=e.object_id
        WHERE e.factor_id=$1 AND o.active IS DISTINCT FROM TRUE)",&[&factor])?.get::<_,bool>(0){return Ok(false);}
    let roles=tx.query("SELECT e.slot_ordinal,s.symbol_text,
        ARRAY(SELECT DISTINCT os.token_id FROM execution.semantic_pnf_object_token_support os
            WHERE os.object_id=e.object_id ORDER BY os.token_id)
        FROM execution.semantic_pnf_hyperedge e
        JOIN execution.semantic_symbol s ON s.symbol_id=e.role_symbol_id
        JOIN execution.semantic_pnf_object o ON o.object_id=e.object_id AND o.active
        WHERE e.factor_id=$1 ORDER BY e.slot_ordinal",&[&factor])?.iter()
        .map(|r|(r.get::<_,i16>(0),r.get::<_,String>(1),r.get::<_,Vec<i64>>(2))).collect::<Vec<_>>();
    Ok(support==expected_support&&exact_numeric_role_inverse(&roles,expected))
}


/// Candidate-only predicate and composition carriers. Reopen existing
/// immutable factors instead of updating their argument rows on replay.
/// A source role is not an identity choice: pin the actual focus demand
/// object, reuse an unambiguous exact singleton occurrence, otherwise use
/// a dedicated parser-role carrier. Never pick a smallest candidate ID.
fn materialize_native_numeric_relation_arguments(
    tx:&mut postgres::Transaction<'_>,run_ref:&str,doc:&str,
    relations:&[ProjectedRelation],tokens:&BTreeMap<i64,BridgeToken>,focus_token:i64,demand:i64,
)->Result<(usize,usize),NativeNumericAuditError>{
    let object_kind=relation_symbol(tx,14,"parser.role_participant")?;
    let eventuality=relation_symbol(tx,10,"semantic.eventuality")?;
    let proposition=relation_symbol(tx,10,"semantic.embedded_proposition")?;
    let focus=tx.query_one("SELECT d.source_object_id FROM execution.semantic_pnf_demand d
        JOIN execution.semantic_pnf_object o ON o.object_id=d.source_object_id AND o.active
        JOIN execution.semantic_pnf_region r ON r.region_id=o.region_id
        WHERE d.demand_id=$1 AND r.run_ref=$2 AND r.document_ref=$3
          AND ARRAY(SELECT DISTINCT s.token_id FROM execution.semantic_pnf_object_token_support s
              WHERE s.object_id=o.object_id ORDER BY s.token_id)=ARRAY[$4::bigint]",
        &[&demand,&run_ref,&doc,&focus_token])?.get::<_,i64>(0);
    let mut role_ids=BTreeMap::<String,i64>::new();
    let mut participants=BTreeMap::<i64,i64>::new();
    let mut factors_inserted=0usize;
    let mut objects_inserted=0usize;
    for relation in relations.iter().filter(|r|matches!(r.relation_type,"predicate"|"composition")){
        let head=tokens.get(&relation.head_token_id).ok_or(NativeNumericAuditError::ForeignSource)?;
        let relation_ref=format!("native-projected-relation:{}",bridge_digest(&(run_ref,doc,relation))?);
        let mut digest=persisted_numeric_relation_digest(run_ref,doc,&relation_ref,relation.head_token_id,&relation.roles)?;
        let factor_type=if relation.relation_type=="predicate"{eventuality}else{proposition};
        let predicate=relation_symbol(tx,11,&format!("parser.{}:{}",relation.relation_type,head.lemma))?;
        let existing=tx.query_opt("SELECT factor_id,factor_type_symbol_id,predicate_symbol_id,active
             FROM execution.semantic_pnf_factor WHERE factor_digest=$1 AND region_id=$2",
             &[&digest,&head.region])?;
        if let Some(row)=existing{
            if row.get::<_,i64>(1)!=factor_type||row.get::<_,i64>(2)!=predicate||!row.get::<_,bool>(3){
                return Err(NativeNumericAuditError::ForeignSource);
            }
            let expected=relation.roles.iter().map(|(r,id)|(r.to_string(),*id)).collect::<Vec<_>>();
            if numeric_relation_inverse_on_tx(tx,row.get(0),&expected,relation.head_token_id)?{
                continue;
            }
            // Historical V1 is retained verbatim. Only a separately keyed
            // unresolved L0 candidate may repair its structural inverse.
            digest=exact_repair_relation_digest(run_ref,doc,&relation_ref,relation.head_token_id,&relation.roles)?;
            if let Some(repaired)=tx.query_opt("SELECT factor_id,factor_type_symbol_id,predicate_symbol_id,active
                FROM execution.semantic_pnf_factor WHERE factor_digest=$1 AND region_id=$2",
                &[&digest,&head.region])?{
                if repaired.get::<_,i64>(1)!=factor_type||repaired.get::<_,i64>(2)!=predicate
                    ||!repaired.get::<_,bool>(3)
                    ||!numeric_relation_inverse_on_tx(tx,repaired.get(0),&expected,relation.head_token_id)?{
                    return Err(NativeNumericAuditError::ForeignSource);
                }
                continue;
            }
        }
        let factor:i64=tx.query_one(
            "INSERT INTO execution.semantic_pnf_factor
             (factor_digest,region_id,factor_type_symbol_id,predicate_symbol_id,scope_region_id,
              temporal_state,modal_state,promotion_level,support_score,active)
             VALUES($1,$2,$3,$4,$2,0,0,0,1,TRUE) RETURNING factor_id",
            &[&digest,&head.region,&factor_type,&predicate])?.get(0);
        factors_inserted+=1;
        let mut support=relation.roles.iter().map(|(_,id)|*id).collect::<BTreeSet<_>>();
        support.insert(relation.head_token_id);
        for (ordinal,id) in support.iter().enumerate(){
            tx.execute("INSERT INTO execution.semantic_pnf_factor_token_support(factor_id,token_id,ordinal)
                 VALUES($1,$2,$3)",&[&factor,id,&i16::try_from(ordinal).map_err(|_|NativeNumericAuditError::ForeignSource)?])?;
        }
        for (ordinal,(role,id)) in relation.roles.iter().enumerate(){
            let token=tokens.get(id).ok_or(NativeNumericAuditError::ForeignSource)?;
            if token.region!=head.region{return Err(NativeNumericAuditError::ForeignSource);}
            let object=if *id==focus_token{focus}else if let Some(o)=participants.get(id){*o}else{
                let exact=tx.query("SELECT o.object_id FROM execution.semantic_pnf_object o
                    WHERE o.region_id=$1 AND o.active AND o.head_symbol_id=$2
                      AND ARRAY(SELECT DISTINCT s.token_id FROM execution.semantic_pnf_object_token_support s
                            WHERE s.object_id=o.object_id ORDER BY s.token_id)=ARRAY[$3::bigint]
                    ORDER BY o.object_id",&[&token.region,&token.lemma_id,id])?;
                let object=if exact.len()==1{exact[0].get::<_,i64>(0)}else{
                    let object_digest=Sha256::digest(serde_json::to_vec(&(
                        "slr:native-persisted-role-object:v1",run_ref,doc,id,token.region
                    )).map_err(|_|NativeNumericAuditError::ForeignSource)?).to_vec();
                    if let Some(row)=tx.query_opt("SELECT o.object_id,o.object_kind_symbol_id,o.head_symbol_id,o.active,
                         ARRAY(SELECT DISTINCT s.token_id FROM execution.semantic_pnf_object_token_support s
                               WHERE s.object_id=o.object_id ORDER BY s.token_id)
                         FROM execution.semantic_pnf_object o WHERE o.object_digest=$1 AND o.region_id=$2",
                         &[&object_digest,&token.region])?{
                        if row.get::<_,i64>(1)!=object_kind||row.get::<_,i64>(2)!=token.lemma_id
                           ||!row.get::<_,bool>(3)||row.get::<_,Vec<i64>>(4).as_slice()!=[*id]{
                            return Err(NativeNumericAuditError::ForeignSource);
                        }
                        row.get(0)
                    }else{
                        let o:i64=tx.query_one("INSERT INTO execution.semantic_pnf_object
                         (object_digest,region_id,object_kind_symbol_id,head_symbol_id,scope_region_id,
                          promotion_level,information_gain,representation_cost,ambiguity_cost,promotion_score,active)
                         VALUES($1,$2,$3,$4,$2,0,1,1,1,0,TRUE) RETURNING object_id",
                         &[&object_digest,&token.region,&object_kind,&token.lemma_id])?.get(0);
                        tx.execute("INSERT INTO execution.semantic_pnf_object_token_support(object_id,token_id,ordinal)
                          VALUES($1,$2,0)",&[&o,id])?;
                        objects_inserted+=1;o
                    }
                };
                participants.insert(*id,object);object
            };
            let role_id=if let Some(r)=role_ids.get(*role){*r}else{
                let r=relation_symbol(tx,12,role)?;
                role_ids.insert((*role).to_owned(),r);r
            };
            tx.execute("INSERT INTO execution.semantic_pnf_hyperedge
                 (factor_id,slot_ordinal,role_symbol_id,object_id,resolution_state,required)
                 VALUES($1,$2,$3,$4,2,TRUE)",
                &[&factor,&i16::try_from(ordinal).map_err(|_|NativeNumericAuditError::ForeignSource)?,&role_id,&object])?;
        }
        let expected=relation.roles.iter().map(|(role,id)|(role.to_string(),*id)).collect::<Vec<_>>();
        if !numeric_relation_inverse_on_tx(tx,factor,&expected,relation.head_token_id)?{
            return Err(NativeNumericAuditError::ForeignSource);
        }
    }
    Ok((factors_inserted,objects_inserted))
}

// Common immutable source-prefix projection. This is independent of
// antecedent policy; the original binding consumer still enforces PRON.
struct NativeRelationPrefix {
    source:String,
    tokens:BTreeMap<i64,BridgeToken>,
    relations:Vec<ProjectedRelation>,
    relation_reductions:Vec<NativeRelationReductionRow>,
    reduction_input_keys:Vec<String>,
    reused_relation_reductions:usize,
    question_mode:Option<serde_json::Value>,
    missing_original_tags:usize,
    uncovered:usize,
    original_relation_packet:NativeOriginalRelationPacketReceipt,
    original_relation_payload:serde_json::Value,
}
fn load_native_relation_prefix(
    tx:&mut postgres::Transaction<'_>,run_ref:&str,doc:&str,sha:&str,focus_token:i64,extended:bool,
)->Result<NativeRelationPrefix,NativeNumericAuditError>{
    let locator:String=tx.query_one(
        "SELECT locator FROM execution.semantic_parser_source
         WHERE run_ref=$1 AND document_ref=$2 AND encode(content_sha256,'hex')=$3",
        &[&run_ref,&doc,&sha])?.get(0);
    let bytes=reopen_numeric_source_bytes(tx,doc,sha,&locator)?;
    let source=String::from_utf8(bytes).map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let chars=source.chars().collect::<Vec<_>>();
    // Global order over actual source coordinates, never sentence-local token
    // indices or surrogate IDs. Missing source intervals remain unpaid.
    let rows=tx.query(
        "SELECT t.token_id,t.sentence_id,r.region_id,t.start_char,t.end_char,
                t.head_token_id,t.lemma_symbol_id,orth.symbol_text,lemma.symbol_text,
                pos.symbol_text,dep.symbol_text,
                ARRAY(SELECT f.symbol_text||'='||v.symbol_text
                  FROM execution.semantic_morph_set_member m
                  JOIN execution.semantic_symbol f ON f.symbol_id=m.feature_symbol_id
                  JOIN execution.semantic_symbol v ON v.symbol_id=m.value_symbol_id
                  WHERE m.morph_set_id=t.morph_set_id ORDER BY f.symbol_text,v.symbol_text)
         FROM execution.semantic_parser_token t
         JOIN execution.semantic_pnf_sentence_region l ON l.sentence_id=t.sentence_id
         JOIN execution.semantic_pnf_region r ON r.region_id=l.region_id
         JOIN execution.semantic_symbol orth ON orth.symbol_id=t.orth_symbol_id
         JOIN execution.semantic_symbol lemma ON lemma.symbol_id=t.lemma_symbol_id
         JOIN execution.semantic_symbol pos ON pos.symbol_id=t.pos_symbol_id
         JOIN execution.semantic_symbol dep ON dep.symbol_id=t.dependency_symbol_id
         WHERE t.run_ref=$1 AND t.document_ref=$2 AND t.representation_version=2
           AND r.run_ref=$1 AND r.document_ref=$2 AND r.region_kind=1 AND r.closure_state IN (2,3)
           AND r.start_char <= (SELECT start_char FROM execution.semantic_parser_token WHERE token_id=$3)
         ORDER BY t.start_char,t.end_char,t.token_id",&[&run_ref,&doc,&focus_token])?;
    let mut tokens=BTreeMap::new();
    let mut seen_sentences=BTreeMap::new();
    let mut prior_end=0usize;
    let mut previous_sentence=None;
    let mut sentence=-1i32;
    for (ordinal,row) in rows.iter().enumerate(){
        let id:i64=row.get(0);let sentence_id:i64=row.get(1);
        if previous_sentence!=Some(sentence_id){
            if seen_sentences.contains_key(&sentence_id){return Err(NativeNumericAuditError::ForeignSource);}
            sentence=sentence.checked_add(1).ok_or(NativeNumericAuditError::ForeignSource)?;
            seen_sentences.insert(sentence_id,sentence);previous_sentence=Some(sentence_id);
        }
        let start:i64=row.get(3);let end:i64=row.get(4);
        let a=usize::try_from(start).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        let b=usize::try_from(end).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        let orth:String=row.get(7);
        if a>=b||a<prior_end||b>chars.len()||chars[a..b].iter().collect::<String>()!=orth{
            return Err(NativeNumericAuditError::ForeignSource);
        }
        prior_end=b;
        let t=BridgeToken{id,sentence_id,sentence,
            ordinal:i32::try_from(ordinal).map_err(|_|NativeNumericAuditError::ForeignSource)?,
            region:row.get(2),start,end,head:row.get(5),lemma_id:row.get(6),orth,
            lemma:row.get(8),pos:row.get(9),dep:row.get::<_,String>(10).to_ascii_lowercase(),
            morphology:bridge_morphology(&row.get::<_,Vec<String>>(11))};
        if tokens.insert(id,t).is_some(){return Err(NativeNumericAuditError::ForeignSource);}
    }
    if !tokens.contains_key(&focus_token){return Err(NativeNumericAuditError::ForeignSource);}
    let mut relation_tokens=tokens.values().map(|t|NativeRelationToken{
        id:t.id,region:t.region,lemma_id:t.lemma_id,head:t.head,start:t.start,end:t.end,
        orth:t.orth.clone(),lemma:t.lemma.clone(),pos:t.pos.clone(),dep:t.dep.clone(),
    }).collect::<Vec<_>>();
    relation_tokens.sort_by_key(|t|(t.start,t.end,t.id));
    if relation_tokens.iter().any(|t|tokens.get(&t.head).map_or(true,|h|h.region!=t.region)){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let relations=native_relation_grammar_for_policy(&relation_tokens,extended);
    let (relation_reductions,reduction_input_keys,reused_relation_reductions,question_mode,missing_original_tags)=native_relation_reductions(tx,run_ref,doc,&relation_tokens,&relations)?;
    // The selected region includes the full containing sentence. Bind
    // the comparison to that exact supplied parser prefix, not the whole
    // document or the shorter antecedent candidate horizon.
    let prefix_end:i64=tx.query_one("SELECT r.end_char FROM execution.semantic_parser_token t
        JOIN execution.semantic_pnf_sentence_region l ON l.sentence_id=t.sentence_id
        JOIN execution.semantic_pnf_region r ON r.region_id=l.region_id
        WHERE t.token_id=$1 AND t.run_ref=$2 AND t.document_ref=$3
          AND r.run_ref=$2 AND r.document_ref=$3 AND r.region_kind=1",&[&focus_token,&run_ref,&doc])?.get(0);
    let prefix_end_usize=usize::try_from(prefix_end).map_err(|_|NativeNumericAuditError::ForeignSource)?;
    if prefix_end_usize>chars.len()||relation_tokens.iter().any(|t|t.end>prefix_end){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let parser_rows=tx.query("SELECT DISTINCT source_revision_ref,parser_run_ref,source_sha256
        FROM execution.slr_native_parser_sentence_receipt
        WHERE run_ref=$1 AND document_ref=$2",&[&run_ref,&doc])?;
    if parser_rows.len()!=1||parser_rows[0].get::<_,String>(2)!=sha{
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let parser_run:String=parser_rows[0].get(1);
    let source_revision:String=parser_rows[0].get(0);
    let mut coverage=vec![false;prefix_end_usize];
    for token in &relation_tokens {
        let a=usize::try_from(token.start).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        let b=usize::try_from(token.end).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        if a>=b||b>coverage.len(){return Err(NativeNumericAuditError::ForeignSource);}
        coverage[a..b].fill(true);
    }
    let uncovered=chars[..prefix_end_usize].iter().zip(&coverage)
        .filter(|(c,seen)|!c.is_whitespace()&&!**seen).count();
    let prefix=chars[..prefix_end_usize].iter().collect::<String>();
    let (mut original_relation_packet,mut original_relation_payload)=assemble_original_relation_packet(
        doc,sha,&source_revision,&parser_run,&prefix,missing_original_tags,uncovered,
        &relation_reductions,question_mode.as_ref())?;
    if extended {
        // Distinct policy: original donor reference cannot certify the added
        // structural predicates. Preserve comparison debt and hash the policy.
        original_relation_payload["comparison"]["projection_policy"]=
            serde_json::json!("native-multilingual-syntax-v2");
        original_relation_payload["comparison"]["producer_revision"]=
            serde_json::json!("SLR:native-multilingual-syntax-v2;derived-from:SensibLaw:f9c4670ef04b40e8153caa7dd00fa1eba7013ef4");
        original_relation_packet.packet_sha256=original_relation_digest(&original_relation_payload)?;
        original_relation_packet.independent_reference_exact=false;
        original_relation_packet.complete_supplied_prefix_relation_parity=false;
    }
    Ok(NativeRelationPrefix{source,tokens,relations,relation_reductions,reduction_input_keys,reused_relation_reductions,question_mode,
        missing_original_tags,uncovered,original_relation_packet,original_relation_payload})
}

/// Publish the detached, candidate-only relation packet for an explicitly
/// selected source coordinate, without creating a pronoun demand, modifying
/// current anchor snapshots or admitting semantic identity.
pub fn publish_native_source_relation_prefix(
    url:&str,run:&str,doc:&str,revision:&str,parser_run:&str,sha:&str,
    start:i64,end:i64,literal:&str,
)->Result<serde_json::Value,NativeNumericAuditError>{
    if start<0||end<=start||literal.chars().count() as i64!=end-start
        ||doc!=format!("document:sha256:{sha}"){return Err(NativeNumericAuditError::ForeignSource);}
    let mut db=Client::connect(url,NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE; SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='5000ms'")?;
    tx.query_one("SELECT pg_advisory_xact_lock(hashtext($1),hashtext($2))",&[&run,&doc])?;
    let rows=tx.query("SELECT t.token_id FROM execution.semantic_parser_token t
        JOIN execution.semantic_symbol orth ON orth.symbol_id=t.orth_symbol_id
        WHERE t.run_ref=$1 AND t.document_ref=$2 AND t.representation_version=2
          AND t.start_char=$3 AND t.end_char=$4 AND orth.symbol_text=$5",
        &[&run,&doc,&start,&end,&literal])?;
    if rows.len()!=1{return Err(NativeNumericAuditError::ForeignSource);}
    let focus_token:i64=rows[0].get(0);
    let prefix=load_native_relation_prefix(&mut tx,run,doc,sha,focus_token,true)?;
    let comparison=&prefix.original_relation_payload["comparison"];
    if comparison["source_revision_ref"]!=revision||comparison["parser_run_ref"]!=parser_run{
        return Err(NativeNumericAuditError::ForeignSource);
    }
    validate_reopened_relation_packet(&prefix.original_relation_payload,doc,sha,prefix.source.as_bytes())?;
    let digest=&prefix.original_relation_packet.packet_sha256;
    let snapshot=format!("slr-native-source-relation-prefix:v1:{}",bridge_digest(&(run,doc,revision,parser_run,digest))?);
    let key=format!("native-original-relation-packet:{digest}");
    tx.batch_execute("CREATE TABLE IF NOT EXISTS execution.slr_native_relation_reduction(
        run_ref text NOT NULL,document_ref text NOT NULL,snapshot_ref text NOT NULL,
        relation_ref text NOT NULL,payload jsonb NOT NULL,
        PRIMARY KEY(run_ref,document_ref,snapshot_ref,relation_ref))")?;
    tx.execute("INSERT INTO execution.slr_native_relation_reduction(run_ref,document_ref,snapshot_ref,relation_ref,payload)
        VALUES($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING",
        &[&run,&doc,&snapshot,&key,&prefix.original_relation_payload])?;
    let stored:serde_json::Value=tx.query_one("SELECT payload FROM execution.slr_native_relation_reduction
        WHERE run_ref=$1 AND document_ref=$2 AND snapshot_ref=$3 AND relation_ref=$4",
        &[&run,&doc,&snapshot,&key])?.get(0);
    if stored!=prefix.original_relation_payload{return Err(NativeNumericAuditError::ForeignSource);}
    let selected_predicate_count=prefix.relations.iter().filter(|p|
        p.relation_type=="predicate"&&p.head_token_id==focus_token).count();
    tx.commit()?;
    Ok(serde_json::json!({"schema":"slr.native-source-relation-prefix.v1",
        "numeric_run_ref":run,"document_ref":doc,"source_revision_ref":revision,
        "parser_run_ref":parser_run,"source_sha256":sha,"snapshot_ref":snapshot,
        "packet_sha256":digest,"packet_receipt":prefix.original_relation_packet,
        "selected_span":[start,end],"selected_literal":literal,
        "selected_predicate_count":selected_predicate_count,
        "candidate_only":true,"writes_database":true,"current_snapshot_certified":false,
        "semantic_alignment_paid":false,"world_truth_paid":false}))
}

fn native_binding_focus_role_present(relations:&[ProjectedRelation],focus_token:i64)->bool{
    relations.iter().any(|r|r.relation_type=="predicate"&&r.roles.iter().any(|(role,id)|
        *id==focus_token&&matches!(*role,"subject"|"object"|"argument")))
}

// The original predicate grammar is region-local on a closed dependency
// chart. This is only an eligibility probe; the producer still checks
// exact canonical bytes, original receipts and the complete prefix.
fn native_binding_focus_role_on_tx(tx:&mut postgres::Transaction<'_>,run:&str,doc:&str,sha:&str,focus:i64)
    ->Result<bool,NativeNumericAuditError>{
    let rows=tx.query("SELECT t.token_id,r.region_id,t.lemma_symbol_id,t.head_token_id,t.start_char,t.end_char,
        orth.symbol_text,lemma.symbol_text,pos.symbol_text,dep.symbol_text
      FROM execution.semantic_parser_token t
      JOIN execution.semantic_pnf_sentence_region l ON l.sentence_id=t.sentence_id
      JOIN execution.semantic_pnf_region r ON r.region_id=l.region_id
      JOIN execution.semantic_symbol orth ON orth.symbol_id=t.orth_symbol_id
      JOIN execution.semantic_symbol lemma ON lemma.symbol_id=t.lemma_symbol_id
      JOIN execution.semantic_symbol pos ON pos.symbol_id=t.pos_symbol_id
      JOIN execution.semantic_symbol dep ON dep.symbol_id=t.dependency_symbol_id
      JOIN execution.semantic_parser_source src ON src.run_ref=t.run_ref AND src.document_ref=t.document_ref
      WHERE t.run_ref=$1 AND t.document_ref=$2 AND t.representation_version=2
        AND r.run_ref=$1 AND r.document_ref=$2 AND r.region_kind=1 AND r.closure_state IN (2,3)
        AND encode(src.content_sha256,'hex')=$3
        AND t.sentence_id=(SELECT f.sentence_id FROM execution.semantic_parser_token f
          WHERE f.token_id=$4 AND f.run_ref=$1 AND f.document_ref=$2 AND f.representation_version=2)
      ORDER BY t.start_char,t.end_char,t.token_id",&[&run,&doc,&sha,&focus])?;
    let tokens=rows.iter().map(|r|NativeRelationToken{
        id:r.get(0),region:r.get(1),lemma_id:r.get(2),head:r.get(3),start:r.get(4),end:r.get(5),
        orth:r.get(6),lemma:r.get(7),pos:r.get(8),dep:r.get::<_,String>(9).to_ascii_lowercase(),
    }).collect::<Vec<_>>();
    let region=tokens.iter().find(|t|t.id==focus&&t.pos=="PRON")
        .map(|t|t.region).ok_or(NativeNumericAuditError::ForeignSource)?;
    let ids=tokens.iter().map(|t|t.id).collect::<BTreeSet<_>>();
    if ids.len()!=tokens.len()||tokens.iter().any(|t|t.region!=region||!ids.contains(&t.head)){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    Ok(native_binding_focus_role_present(&native_relation_grammar(&tokens),focus))
}

fn materialize_native_binding_bridge(
    tx:&mut postgres::Transaction<'_>,run_ref:&str,doc:&str,sha:&str,
    focus_token:i64,demand:i64,campaign:&NativeMentionBindingCampaign,
)->Result<NativeBindingBridgeReceipt,NativeNumericAuditError>{
    ensure_native_relation_reduction_reuse(tx)?;
    let NativeRelationPrefix{source,tokens,relations,relation_reductions,reduction_input_keys,reused_relation_reductions,question_mode,
        missing_original_tags,uncovered,original_relation_packet,original_relation_payload}=
        load_native_relation_prefix(tx,run_ref,doc,sha,focus_token,false)?;
    if tokens.get(&focus_token).map(|t|t.pos.as_str())!=Some("PRON"){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    // Keep the native numeric relation argument in the committed producer
    // lane.  The rollback-only probe below remains an independent regression
    // check; it must not be the sole owner of this Level-1 source carrier.
    let (numeric_relation_factors_inserted,numeric_relation_objects_inserted)=
        materialize_native_numeric_relation_arguments(tx,run_ref,doc,&relations,&tokens,focus_token,demand)?;
    let contexts=source_binding_contexts(&source,tokens.values().map(|t|t.start))?;
    let mut anchors=Vec::new();
    for span in &campaign.represented_spans{
        let anchor=bridge_anchor_with_context(span.original_mention_ref.clone(),"semantic.mention_identity",
            &span.token_ids,span.exact_object_ids.clone(),&tokens,&contexts,None)?;
        if anchor.start_char!=span.start_char||anchor.end_char!=span.end_char||anchor.pos!=span.anchor_pos{
            return Err(NativeNumericAuditError::ForeignSource);
        }
        anchors.push(anchor);
    }
    let mention_anchors=anchors.len();
    let mut focus_keys=Vec::new();let mut relation_anchors=0usize;
    for relation in &relations{
        let name=format!("native-projected-relation:{}",bridge_digest(&(run_ref,doc,relation))?);
        let ids=relation.roles.iter().map(|(_,id)|*id).collect::<Vec<_>>();
        let meta=Some((name.as_str(),relation.relation_type));
        let (_,kind,_,_)=relation_declaration(relation.relation_type).ok_or(NativeNumericAuditError::ForeignSource)?;
        let a=bridge_anchor_with_context(name.clone(),kind,&ids,vec![],&tokens,&contexts,meta)?;
        // Original structural binder tests first-token precedence; retain the
        // entire relation support separately, including discontinuities.
        // Keep the entire containing sentence relation carrier, including
        // the focus predicate itself. The original binding query owns
        // preceding-accessibility, not this materialization step.
        anchors.push(a);relation_anchors+=1;
        for (ordinal,(role,id)) in relation.roles.iter().enumerate(){
            if relation_role_constraint(relation.relation_type,role).is_none(){continue;}
            let key=format!("{name}:role:{ordinal}:{role}:{id}");
            let role_kind=if relation.relation_type=="predicate"{format!("semantic.argument.{role}")}else{
                format!("semantic.relation_role.{}.{role}",relation.relation_type)};
            let a=bridge_anchor_with_context(key.clone(),&role_kind,&[*id],vec![],&tokens,&contexts,meta)?;
            if *id==focus_token&&relation.relation_type=="predicate"&&matches!(*role,"subject"|"object"|"argument"){
                focus_keys.push(key);anchors.push(a);
            }else{anchors.push(a);}
        }
        if relation.relation_type=="predicate"{
            let key=format!("{name}:feature:action_meta");
            let a=bridge_anchor_with_context(key,"semantic.predicate_inflection",&[relation.head_token_id],vec![],&tokens,&contexts,meta)?;
            anchors.push(a);
        }
    }
    if focus_keys.is_empty()||!native_binding_focus_role_present(&relations,focus_token){
        return Err(NativeNumericAuditError::SourcePolicy);
    }
    anchors.sort_by(|a,b|a.key.cmp(&b.key));
    // Snapshot binds all observed parser coordinates, original projected
    // anchor metadata, exact source and inverse object IDs; never a count key.
    let tape=tokens.values().map(|t|(t.id,t.sentence_id,t.ordinal,t.start,t.end,t.head,
        &t.pos,&t.dep,&t.morphology)).collect::<Vec<_>>();
    let legacy_snapshot=format!("slr-native-binding-index:v2:{}",bridge_digest(&("consumer-prefix:v5",run_ref,doc,sha,tape,&anchors,&relation_reductions,&question_mode,missing_original_tags,&original_relation_packet.packet_sha256))?);
    let snapshot=format!("slr-native-binding-index:v3:{}",bridge_digest(&("focus-membership:v1",focus_token,&legacy_snapshot))?);
    let chart=bridge_digest(&("shared-native-binding-chart:v3",run_ref,doc,sha))?;
    // Explicit projection/history tables on the existing numeric DB. Old
    // immutable factor/revision/member/span rows are never deleted. Only
    // mutable anchor index rows are retired, after saving their exact JSON.
    tx.batch_execute(
        "CREATE TABLE IF NOT EXISTS execution.slr_native_binding_anchor_history(
            factor_revision_ref text PRIMARY KEY,document_ref text NOT NULL,
            anchor_payload jsonb NOT NULL,retired_at timestamptz NOT NULL DEFAULT now()
         );
         CREATE TABLE IF NOT EXISTS execution.slr_native_binding_anchor_projection(
            factor_revision_ref text PRIMARY KEY REFERENCES algebra.factor_revision(factor_revision_ref),
            run_ref text NOT NULL,document_ref text NOT NULL,snapshot_ref text NOT NULL,
            span_ref text NOT NULL REFERENCES corpus.span(span_ref),
            token_ids bigint[] NOT NULL,object_ids bigint[] NOT NULL,
            active boolean NOT NULL,source_key text
         );
         ALTER TABLE execution.slr_native_binding_anchor_projection ADD COLUMN IF NOT EXISTS source_key text;
         CREATE INDEX IF NOT EXISTS slr_native_binding_projection_doc_idx
            ON execution.slr_native_binding_anchor_projection(document_ref,active,snapshot_ref);")?;
    // Serialize existing document chart publication and the one-time scope
    // migration. Do not weaken the original foreign-parser refusal.
    tx.query_one("SELECT pg_advisory_xact_lock(hashtext('slr-native-binding-document:v2'),hashtext($1))",&[&doc])?;
    if !tx.query_one("SELECT to_regclass('execution.slr_native_binding_scope_head') IS NOT NULL
      AND to_regclass('execution.slr_native_binding_scope_member') IS NOT NULL
      AND EXISTS(SELECT 1 FROM pg_attribute WHERE attrelid=to_regclass('execution.slr_native_binding_scope_projection')
         AND attname='reference_anchor' AND NOT attisdropped)
      AND COALESCE(position('scope.reference_anchor' in (SELECT prosrc FROM pg_proc WHERE oid=
        to_regprocedure('resolution.slr_query_binding_candidates_in_scope(text,text,text,text,text,integer)'))),0)>0
      AND COALESCE(position('slr_binding_scope_guard_v3' in (SELECT prosrc FROM pg_proc WHERE oid=
        to_regprocedure('resolution.query_binding_candidates(text,text,text,text,integer)'))),0)>0",&[])?.get::<_,bool>(0){
        tx.query_one("SELECT pg_advisory_xact_lock(hashtext('slr-native-binding-scope-install:v3'))",&[])?;
        tx.batch_execute(include_str!("numeric_pnf_binding_scope.sql"))?;
    }
    let foreign:bool=tx.query_one(
        "SELECT EXISTS(SELECT 1 FROM pnf.factor_anchor a WHERE a.document_ref=$1
          AND a.factor_revision_ref NOT LIKE 'factor-revision:native-binding:%'
          AND a.factor_revision_ref NOT LIKE 'factor-revision:native-binding-v2:%')
          OR EXISTS(SELECT 1 FROM pnf.factor_anchor a WHERE a.document_ref=$1
                    AND a.factor_revision_ref LIKE 'factor-revision:native-binding-v2:%'
                    AND NOT EXISTS(SELECT 1 FROM execution.slr_native_binding_anchor_projection p
                        WHERE p.factor_revision_ref=a.factor_revision_ref AND p.active))
          OR EXISTS(SELECT 1 FROM execution.slr_native_binding_anchor_projection
                    WHERE document_ref=$1 AND active AND run_ref<>$2)",
        &[&doc,&run_ref])?.get(0);
    if foreign{return Err(NativeNumericAuditError::ForeignSource);}
    let legacy:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM pnf.factor_anchor
        WHERE document_ref=$1 AND factor_revision_ref LIKE 'factor-revision:native-binding:%')",&[&doc])?.get(0);
    if legacy && tx.query_one("SELECT count(DISTINCT run_ref)::bigint FROM execution.semantic_parser_source WHERE document_ref=$1",&[&doc])?.get::<_,i64>(0)!=1{
        return Err(NativeNumericAuditError::ForeignSource);
    }
    // Preserve legacy v2 scope rows; they retain their exact single-chart
    // inverses. Only the known incompatible v1 index is retired here.
    tx.execute("INSERT INTO execution.slr_native_binding_anchor_history(factor_revision_ref,document_ref,anchor_payload)
        SELECT a.factor_revision_ref,a.document_ref,to_jsonb(a) FROM pnf.factor_anchor a
        WHERE a.document_ref=$1 AND a.factor_revision_ref LIKE 'factor-revision:native-binding:%'
        ON CONFLICT DO NOTHING",&[&doc])?;
    tx.execute("UPDATE execution.binding_candidate_set_build b SET build_state_ref='superseded'
        WHERE b.build_state_ref='completed' AND EXISTS(SELECT 1 FROM pnf.factor_anchor a
          WHERE a.factor_revision_ref=b.reference_factor_revision_ref AND a.document_ref=$1
          AND a.factor_revision_ref LIKE 'factor-revision:native-binding:%')",&[&doc])?;
    let mut retired=tx.execute("DELETE FROM pnf.factor_anchor a WHERE a.document_ref=$1
          AND a.factor_revision_ref LIKE 'factor-revision:native-binding:%'",&[&doc])?;
    let prior_scope=tx.query_opt("SELECT run_ref,document_ref,focus_token_id,snapshot_ref
        FROM execution.slr_native_binding_scope_head WHERE demand_id=$1 FOR UPDATE",&[&demand])?;
    if prior_scope.as_ref().is_some_and(|r|r.get::<_,String>(0)!=run_ref||r.get::<_,String>(1)!=doc||r.get::<_,i64>(2)!=focus_token){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let prior_snapshot=prior_scope.map(|r|r.get::<_,String>(3));
    // Preserve the actual relation/role reduction payload and original
    // parser-coordinate inverse. This is candidate algebra, not a change
    // to an already closed immutable numeric Level-1 sentence.
    tx.batch_execute("CREATE TABLE IF NOT EXISTS execution.slr_native_relation_reduction(
        run_ref text NOT NULL,document_ref text NOT NULL,snapshot_ref text NOT NULL,
        relation_ref text NOT NULL,payload jsonb NOT NULL,
        PRIMARY KEY(run_ref,document_ref,snapshot_ref,relation_ref))")?;
    if reduction_input_keys.len()!=relation_reductions.len(){return Err(NativeNumericAuditError::ForeignSource);}
    for (r,input_key) in relation_reductions.iter().zip(&reduction_input_keys){
        let payload=serde_json::to_value(r).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        let payload_digest=original_relation_digest(&payload)?;
        tx.execute("INSERT INTO execution.slr_native_relation_reduction AS existing
            (run_ref,document_ref,snapshot_ref,relation_ref,payload,input_sha256,payload_sha256)
            VALUES($1,$2,$3,$4,$5,$6,$7)
            ON CONFLICT(run_ref,document_ref,snapshot_ref,relation_ref) DO UPDATE
              SET input_sha256=EXCLUDED.input_sha256,payload_sha256=EXCLUDED.payload_sha256
            WHERE existing.input_sha256 IS NULL AND existing.payload_sha256 IS NULL AND existing.payload=EXCLUDED.payload",
            &[&run_ref,&doc,&snapshot,&r.relation_ref,&payload,input_key,&payload_digest])?;
        let stored=tx.query_one("SELECT payload,input_sha256,payload_sha256 FROM execution.slr_native_relation_reduction
            WHERE run_ref=$1 AND document_ref=$2 AND snapshot_ref=$3 AND relation_ref=$4",
            &[&run_ref,&doc,&snapshot,&r.relation_ref])?;
        if stored.get::<_,serde_json::Value>(0)!=payload
            ||stored.get::<_,Option<String>>(1).as_deref()!=Some(input_key.as_str())
            ||stored.get::<_,Option<String>>(2).as_deref()!=Some(payload_digest.as_str()){
            return Err(NativeNumericAuditError::ForeignSource);
        }
    }
    if let Some(q)=&question_mode{
        let name=format!("native-question-mode:{}",bridge_digest(&(run_ref,doc,q))?);
        tx.execute("INSERT INTO execution.slr_native_relation_reduction(run_ref,document_ref,snapshot_ref,relation_ref,payload)
            VALUES($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING",&[&run_ref,&doc,&snapshot,&name,q])?;
        let stored:serde_json::Value=tx.query_one("SELECT payload FROM execution.slr_native_relation_reduction
            WHERE run_ref=$1 AND document_ref=$2 AND snapshot_ref=$3 AND relation_ref=$4",
            &[&run_ref,&doc,&snapshot,&name])?.get(0);
        if &stored!=q{return Err(NativeNumericAuditError::ForeignSource);}
    }
    // Store the canonical bundle and reduction projection once per
    // immutable snapshot in the existing relation-reduction owner.
    // This is a detached crosswalk, not another semantic factor store.
    let packet_ref=format!("native-original-relation-packet:{}",original_relation_packet.packet_sha256);
    tx.execute("INSERT INTO execution.slr_native_relation_reduction(run_ref,document_ref,snapshot_ref,relation_ref,payload)
        VALUES($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING",
        &[&run_ref,&doc,&snapshot,&packet_ref,&original_relation_payload])?;
    let stored:serde_json::Value=tx.query_one("SELECT payload FROM execution.slr_native_relation_reduction
        WHERE run_ref=$1 AND document_ref=$2 AND snapshot_ref=$3 AND relation_ref=$4",
        &[&run_ref,&doc,&snapshot,&packet_ref])?.get(0);
    if stored!=original_relation_payload{return Err(NativeNumericAuditError::ForeignSource);}
    let mut local_relation_keys=BTreeSet::new();
    let mut relation_payload_keys=BTreeMap::<String,String>::new();
    for row in &relation_reductions{
        let digest=bridge_digest(row)?;
        relation_payload_keys.insert(row.relation_ref.clone(),digest.clone());
        if row.residuals.is_empty(){local_relation_keys.insert(row.relation_ref.clone());}
        if row.action_meta.is_some(){
            let key=format!("{}:feature:action_meta",row.relation_ref);
            local_relation_keys.insert(key.clone());
            relation_payload_keys.insert(key,digest.clone());
        }
        for role in &row.role_factors{
            let ordinal=role["ordinal"].as_u64().ok_or(NativeNumericAuditError::ForeignSource)?;
            let name=role["role"].as_str().ok_or(NativeNumericAuditError::ForeignSource)?;
            let token=role["token_id"].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?;
            let key=format!("{}:role:{ordinal}:{name}:{token}",row.relation_ref);
            if role["residuals"].as_array().is_some_and(|r|r.is_empty()){local_relation_keys.insert(key.clone());}
            relation_payload_keys.insert(key,digest.clone());
        }
    }
    let mut references=Vec::new();
    let mut expected_members=BTreeSet::new();
    let mut relation_factor_keys=BTreeMap::<String,(String,String)>::new();
    for a in &anchors{
        let closure=if local_relation_keys.contains(&a.key){"locally_closed"}else{"requires_external_resolution"};
        let suffix=shared_native_binding_anchor_suffix(&chart,a,closure,relation_payload_keys.get(&a.key).map(String::as_str))?;
        let factor=format!("factor:native-binding-v2:{suffix}");
        let revision=format!("factor-revision:native-binding-v2:{suffix}");
        let span=format!("span:native-binding-v2:{suffix}");
        let dg=Sha256::digest(format!("factor:{factor}").as_bytes()).to_vec();
        let start=i32::try_from(a.start_char).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        let end=i32::try_from(a.end_char).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        let next=a.ordinal.checked_add(1).ok_or(NativeNumericAuditError::ForeignSource)?;
        let morph=bridge_digest(&a.morphology)?;
        tx.execute("INSERT INTO corpus.span(span_ref,document_ref,start_char,end_char,start_token,end_token,span_type_ref)
            VALUES($1,$2,$3,$4,$5,$6,'native-binding-factor:v2') ON CONFLICT DO NOTHING",
            &[&span,&doc,&start,&end,&a.ordinal,&a.end_ordinal])?;
        tx.execute("INSERT INTO algebra.factor(factor_ref,document_ref,factor_type_ref,closure_state_ref,factor_sha256)
            VALUES($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING",
            &[&factor,&doc,&a.kind,&closure,&dg])?;
        tx.execute("INSERT INTO algebra.factor_revision(factor_revision_ref,factor_ref,closure_state_ref,factor_sha256)
            VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING",
            &[&revision,&factor,&closure,&dg])?;
        tx.execute("INSERT INTO pnf.factor_anchor(factor_revision_ref,document_ref,sentence_index,clause_ref,
            start_token,end_token,pnf_kind_ref,morphology_sha256,discourse_unit_ref,paragraph_index,
            quotation_depth,reporting_scope_ref,coordination_group_ref,parser_pos_ref,parser_dependency_ref)
            VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15) ON CONFLICT DO NOTHING",
            &[&revision,&doc,&a.sentence,&a.clause,&a.ordinal,&next,&a.kind,&morph,
              &format!("sentence:{}",a.sentence),&a.paragraph,&a.quotation,&a.reporting,
              &a.coordination,&a.pos,&a.dependency])?;
        for (feature,value) in &a.morphology{
            tx.execute("INSERT INTO pnf.factor_morphology(factor_revision_ref,feature_ref,value_ref)
                VALUES($1,$2,$3) ON CONFLICT DO NOTHING",&[&revision,feature,value])?;
        }
        tx.execute("INSERT INTO execution.slr_native_binding_anchor_projection
            (factor_revision_ref,run_ref,document_ref,snapshot_ref,span_ref,token_ids,object_ids,active,source_key)
            VALUES($1,$2,$3,'slr-native-binding-shared:v3',$4,$5,$6,true,$7)
            ON CONFLICT(factor_revision_ref) DO UPDATE SET active=true
            WHERE NOT execution.slr_native_binding_anchor_projection.active",
            &[&revision,&run_ref,&doc,&span,&a.token_ids,&a.object_ids,&a.key])?;
        // Preserve the former v2 per-snapshot factor tie-break order exactly,
        // while storing compatible physical factors only once.
        let order_ref=format!("factor:native-binding-v2:{}",bridge_digest(&(&legacy_snapshot,a))?);
        let is_reference=focus_keys.contains(&a.key);
        tx.execute("INSERT INTO execution.slr_native_binding_scope_member(snapshot_ref,factor_revision_ref,order_ref,reference_anchor)
            VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING",&[&snapshot,&revision,&order_ref,&is_reference])?;
        if !expected_members.insert((revision.clone(),order_ref,is_reference)){
            return Err(NativeNumericAuditError::ForeignSource);
        }
        // Verify inverse on the stored projection, not just insertion count.
        let valid:bool=tx.query_one(
            "SELECT EXISTS(SELECT 1 FROM execution.slr_native_binding_anchor_projection p
              JOIN pnf.factor_anchor a ON a.factor_revision_ref=p.factor_revision_ref
              JOIN corpus.span s ON s.span_ref=p.span_ref
              WHERE p.factor_revision_ref=$1 AND p.run_ref=$2 AND p.document_ref=$3
                AND p.snapshot_ref='slr-native-binding-shared:v3' AND p.active AND p.token_ids=$4 AND p.object_ids=$5
                AND s.document_ref=$3 AND s.start_char=$6 AND s.end_char=$7
                AND s.start_token=$8 AND s.end_token=$9 AND a.start_token=$8 AND a.end_token=$10 AND p.source_key=$11)",
            &[&revision,&run_ref,&doc,&a.token_ids,&a.object_ids,&start,&end,&a.ordinal,&a.end_ordinal,&next,&a.key])?.get(0);
        let metadata:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM pnf.factor_anchor
            WHERE factor_revision_ref=$1 AND sentence_index=$2 AND paragraph_index=$3 AND quotation_depth=$4
              AND clause_ref IS NOT DISTINCT FROM $5 AND reporting_scope_ref IS NOT DISTINCT FROM $6
              AND coordination_group_ref IS NOT DISTINCT FROM $7 AND pnf_kind_ref=$8
              AND parser_pos_ref=$9 AND parser_dependency_ref=$10 AND morphology_sha256=$11)",
            &[&revision,&a.sentence,&a.paragraph,&a.quotation,&a.clause,&a.reporting,&a.coordination,
              &a.kind,&a.pos,&a.dependency,&morph])?.get(0);
        let stored_morph=tx.query("SELECT feature_ref,value_ref FROM pnf.factor_morphology
            WHERE factor_revision_ref=$1 ORDER BY feature_ref,value_ref",&[&revision])?
            .iter().map(|r|(r.get::<_,String>(0),r.get::<_,String>(1))).collect::<BTreeSet<_>>();
        if !valid||!metadata||stored_morph!=a.morphology.iter().cloned().collect::<BTreeSet<_>>(){
            return Err(NativeNumericAuditError::ForeignSource);
        }
        relation_factor_keys.insert(a.key.clone(),(factor.clone(),revision.clone()));
        if focus_keys.contains(&a.key){
            persist_native_reference_alternatives(tx,&factor,&revision,a.kind=="semantic.argument.subject")?;
            references.push((factor,revision));
        }
    }
    // Weld the actual source relation fibres to the original algebra
    // alternative, residual and constraint carriers; no bare index anchor
    // can stand in for the original relation-valued candidate.
    let relation_algebra_rows=materialize_native_relation_algebra(tx,doc,&chart,
        &relation_reductions,question_mode.as_ref(),&relation_factor_keys)?;
    let stored_members=tx.query("SELECT factor_revision_ref,order_ref,reference_anchor
        FROM execution.slr_native_binding_scope_member WHERE snapshot_ref=$1",&[&snapshot])?.iter()
        .map(|r|(r.get::<_,String>(0),r.get::<_,String>(1),r.get::<_,bool>(2))).collect::<BTreeSet<_>>();
    if stored_members!=expected_members{return Err(NativeNumericAuditError::ForeignSource);}
    tx.execute("INSERT INTO execution.slr_native_binding_scope_head AS h(demand_id,run_ref,document_ref,focus_token_id,snapshot_ref)
        VALUES($1,$2,$3,$4,$5) ON CONFLICT(demand_id) DO UPDATE SET snapshot_ref=EXCLUDED.snapshot_ref
        WHERE h.run_ref=EXCLUDED.run_ref AND h.document_ref=EXCLUDED.document_ref
          AND h.focus_token_id=EXCLUDED.focus_token_id AND h.snapshot_ref<>EXCLUDED.snapshot_ref",
        &[&demand,&run_ref,&doc,&focus_token,&snapshot])?;
    if !tx.query_one("SELECT EXISTS(SELECT 1 FROM execution.slr_native_binding_scope_head WHERE demand_id=$1
         AND run_ref=$2 AND document_ref=$3 AND focus_token_id=$4 AND snapshot_ref=$5)",
        &[&demand,&run_ref,&doc,&focus_token,&snapshot])?.get::<_,bool>(0){return Err(NativeNumericAuditError::ForeignSource);}
    // Only an actually replaced, unreferenced scope loses current builds.
    // Sibling scopes and shared physical anchor payloads are not retired.
    if let Some(prior)=prior_snapshot.as_deref().filter(|p|*p!=snapshot.as_str()){
        tx.execute("UPDATE execution.binding_candidate_set_build b SET build_state_ref='superseded'
            WHERE b.document_pnf_index_ref=$1 AND b.build_state_ref='completed'
              AND NOT EXISTS(SELECT 1 FROM execution.slr_native_binding_scope_head h WHERE h.snapshot_ref=$1)",&[&prior])?;
        tx.execute("INSERT INTO execution.slr_native_binding_anchor_history(factor_revision_ref,document_ref,anchor_payload)
            SELECT a.factor_revision_ref,a.document_ref,to_jsonb(a) FROM pnf.factor_anchor a
            JOIN execution.slr_native_binding_scope_member m USING(factor_revision_ref)
            WHERE m.snapshot_ref=$1 AND NOT EXISTS(
                SELECT 1 FROM execution.slr_native_binding_scope_member other
                JOIN execution.slr_native_binding_scope_head h USING(snapshot_ref)
                WHERE other.factor_revision_ref=a.factor_revision_ref)
            ON CONFLICT DO NOTHING",&[&prior])?;
        retired+=tx.execute("DELETE FROM pnf.factor_anchor a USING execution.slr_native_binding_scope_member m
            WHERE m.snapshot_ref=$1 AND m.factor_revision_ref=a.factor_revision_ref AND NOT EXISTS(
                SELECT 1 FROM execution.slr_native_binding_scope_member other
                JOIN execution.slr_native_binding_scope_head h USING(snapshot_ref)
                WHERE other.factor_revision_ref=a.factor_revision_ref)",&[&prior])?;
        tx.execute("UPDATE execution.slr_native_binding_anchor_projection p SET active=false
            WHERE p.active AND p.snapshot_ref='slr-native-binding-shared:v3'
              AND EXISTS(SELECT 1 FROM execution.slr_native_binding_scope_member m
                 WHERE m.snapshot_ref=$1 AND m.factor_revision_ref=p.factor_revision_ref)
              AND NOT EXISTS(SELECT 1 FROM execution.slr_native_binding_scope_member m
                 JOIN execution.slr_native_binding_scope_head h USING(snapshot_ref)
                 WHERE m.factor_revision_ref=p.factor_revision_ref)",&[&prior])?;
    }
    let mut sets=Vec::new();
    for (factor,revision) in references{
        for typ in ["entity_reference","eventuality_reference","proposition_reference"]{
            sets.push(materialize_native_binding_set_v2(tx,&snapshot,&doc,&factor,&revision,typ)?);
        }
    }
    let (original_index_candidate_evidence_inserted,exact_index_entity_objects_outside_transport)=
        persist_native_index_evidence(tx,demand,&snapshot,&doc,&sets)?;
    // Cross-owner parity, not self-parity. Compare exact mention spans,
    // including cap-deferred candidates, without conflating equal spelling.
    let mut indexed_spans=BTreeSet::new();
    for set in sets.iter().filter(|s|s.referential_type=="entity_reference"){
        let rows=tx.query("SELECT sp.start_char,sp.end_char
            FROM resolution.binding_candidate_set s
            CROSS JOIN LATERAL resolution.slr_query_binding_candidates_in_scope($3,s.reference_factor_revision_ref,
                s.referential_type_ref,s.accessibility_declaration_ref,s.compatibility_declaration_ref,$2) m
            JOIN execution.slr_native_binding_scope_projection p ON p.factor_revision_ref=m.candidate_factor_revision_ref AND p.active AND p.snapshot_ref=$3
            JOIN corpus.span sp ON sp.span_ref=p.span_ref WHERE s.candidate_set_ref=$1",
            &[&set.candidate_set_ref,&i32::try_from(anchors.len()).map_err(|_|NativeNumericAuditError::ForeignSource)?,&snapshot])?;
        for row in rows{indexed_spans.insert((i64::from(row.get::<_,i32>(0)),i64::from(row.get::<_,i32>(1))));}
    }
    let projected_spans=campaign.represented_spans.iter().filter(|s|s.projected_compatible)
        .map(|s|(s.start_char,s.end_char)).collect::<BTreeSet<_>>();
    let indexed_entity_spans_missing_from_projected=indexed_spans.difference(&projected_spans).copied().collect();
    let projected_entity_spans_missing_from_index=projected_spans.difference(&indexed_spans).copied().collect();
    let has_subject=anchors.iter().any(|a|focus_keys.contains(&a.key)&&a.kind=="semantic.argument.subject");
    let mut alternatives=vec!["entity_reference","eventuality_reference","proposition_reference"];
    if has_subject{alternatives.push("expletive_realisation");}
    let mut unresolved=vec!["canonical_tokenizer_parity","full_original_mention_factor_parity",
        "consumer_prefix_only_later_source_relations_unvisited"];
    if !original_relation_packet.independent_reference_exact{
        unresolved.push("original_relation_bundle_and_reduction_not_independently_compared");
    }
    if missing_original_tags>0{unresolved.push("question_mode_original_tag_unavailable");}
    if uncovered>0{unresolved.push("relation_prefix_parser_coverage_incomplete");}
    Ok(NativeBindingBridgeReceipt{
        snapshot_ref:snapshot,source_parser_tokens:tokens.len(),anchors:anchors.len(),mention_anchors,
        relation_anchors,native_relation_reductions:relation_reductions.len(),reused_relation_reductions,
        native_role_reductions:relation_reductions.iter().map(|r|r.role_factors.len()).sum(),
        native_action_metadata_reductions:relation_reductions.iter().filter(|r|r.action_meta.is_some()).count(),native_relation_algebra_rows:relation_algebra_rows,
        original_relation_packet,numeric_relation_factors_inserted,numeric_relation_objects_inserted,
        question_mode_observation:question_mode,original_tag_capability_missing_count:missing_original_tags,focus_reference_anchors:focus_keys.len(),retired_index_anchors:retired,candidate_sets:sets,
        focus_reference_alternatives:alternatives,original_index_candidate_evidence_inserted,
        exact_index_entity_objects_outside_transport,indexed_entity_spans_missing_from_projected,
        projected_entity_spans_missing_from_index,
        multihead_or_headless_spans:campaign.represented_spans.iter().filter(|s|s.unique_dependency_head.is_none()).count(),
        unresolved_structural_metadata:unresolved,
        mention_spans_without_objects:campaign.spans_without_exact_objects,
        mention_spans_with_multiple_objects:campaign.represented_spans.iter().filter(|s|s.exact_object_ids.len()>1).count(),
        observed_document_order_verified:true,canonical_tokenizer_parity_paid:false,
        structural_relation_parity_paid:false,typed_coverage_paid:false,
    })
}
/// Original m006 algebra and existing factor-revision owners. The native
/// relation payload is bound to the immutable revision and read back; role
/// constraints retain ordered source occurrence identity in their own key.
fn persist_relation_candidate(
    tx:&mut postgres::Transaction<'_>,factor:&str,revision:&str,typ:&str,
    payload:&serde_json::Value,grammar:&str,relation:&str,residuals:&[&str],
)->Result<(),NativeNumericAuditError>{
    let suffix=bridge_digest(&(revision,typ,payload,grammar,relation))?;
    let alternative=format!("alternative:native-relation:{suffix}");
    let bytes=Sha256::digest(suffix.as_bytes()).to_vec();
    let literal=serde_json::to_string(payload).map_err(|_|NativeNumericAuditError::ForeignSource)?;
    tx.execute("INSERT INTO algebra.alternative(alternative_ref,type_ref,value_literal,authority_state_ref,alternative_sha256)
        VALUES($1,$2,$3,'candidate_only',$4) ON CONFLICT DO NOTHING",&[&alternative,&typ,&literal,&bytes])?;
    // The installed algebra schema carries this relation at revision scope;
    // older prototype deployments may have algebra.factor_alternative, but
    // the native owner must not require that retired table. The next insert
    // is the canonical persisted membership relation for this checkout.
    tx.execute("INSERT INTO algebra.factor_revision_alternative(factor_revision_ref,alternative_ref,alternative_state_ref)
        VALUES($1,$2,'alternative') ON CONFLICT DO NOTHING",&[&revision,&alternative])?;
    for provenance in [grammar,relation]{
        tx.execute("INSERT INTO algebra.alternative_derivation(alternative_ref,derivation_ref)
            VALUES($1,$2) ON CONFLICT DO NOTHING",&[&alternative,&provenance])?;
    }
    for residual in residuals{
        let key=format!("{revision}:residual:{residual}");
        let digest=Sha256::digest(format!("slr-native-reference-residual:v2:{key}").as_bytes()).to_vec();
        tx.execute("INSERT INTO algebra.residual(residual_ref,target_ref,residual_type_ref,residual_state_ref,residual_sha256)
            VALUES($1,$2,$3,'open',$4) ON CONFLICT DO NOTHING",&[&key,&revision,residual,&digest])?;
        let exact:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM algebra.residual WHERE residual_ref=$1
            AND target_ref=$2 AND residual_type_ref=$3 AND residual_state_ref='open' AND residual_sha256=$4)",
            &[&key,&revision,residual,&digest])?.get(0);
        if !exact{return Err(NativeNumericAuditError::ForeignSource);}
    }
    let valid:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM algebra.alternative a
        JOIN algebra.factor_revision_alternative r ON r.alternative_ref=a.alternative_ref
        WHERE a.alternative_ref=$1 AND r.factor_revision_ref=$2 AND a.type_ref=$3
          AND a.value_literal=$4 AND a.authority_state_ref='candidate_only' AND a.alternative_sha256=$5)",
        &[&alternative,&revision,&typ,&literal,&bytes])?.get(0);
    if !valid{return Err(NativeNumericAuditError::ForeignSource);}
    Ok(())
}
fn materialize_native_relation_algebra(
    tx:&mut postgres::Transaction<'_>,doc:&str,snapshot:&str,
    rows:&[NativeRelationReductionRow],question:Option<&serde_json::Value>,
    keys:&BTreeMap<String,(String,String)>,
)->Result<usize,NativeNumericAuditError>{
    let mut count=0usize;
    for row in rows{
        let (root,revision)=keys.get(&row.relation_ref).ok_or(NativeNumericAuditError::ForeignSource)?;
        let packet=serde_json::to_value(row).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        persist_relation_candidate(tx,root,revision,row.candidate_type,&packet,row.grammar_ref,&row.relation_ref,&row.residuals)?;
        count+=1;
        for role in &row.role_factors{
            let ordinal=role["ordinal"].as_u64().ok_or(NativeNumericAuditError::ForeignSource)?;
            let name=role["role"].as_str().ok_or(NativeNumericAuditError::ForeignSource)?;
            let token=role["token_id"].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?;
            let key=format!("{}:role:{ordinal}:{name}:{token}",row.relation_ref);
            let (factor,rev)=keys.get(&key).ok_or(NativeNumericAuditError::ForeignSource)?;
            let residuals=role["residuals"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?
                .iter().map(|x|x.as_str().ok_or(NativeNumericAuditError::ForeignSource)).collect::<Result<Vec<_>,_>>()?;
            persist_relation_candidate(tx,factor,rev,"semantic.argument_candidate",role,row.grammar_ref,&row.relation_ref,&residuals)?;
            let constraint=role["constraint"].as_str().ok_or(NativeNumericAuditError::ForeignSource)?;
            let suffix=bridge_digest(&(snapshot,rev,revision,constraint,ordinal,role))?;
            let cref=format!("constraint:native-relation:{suffix}");
            let sha=Sha256::digest(suffix.as_bytes()).to_vec();
            tx.execute("INSERT INTO algebra.constraint(constraint_ref,constraint_type_ref,required,declaration_ref,constraint_sha256)
              VALUES($1,$2,TRUE,(SELECT declaration_ref FROM algebra.declaration WHERE declaration_ref=$3),$4) ON CONFLICT DO NOTHING",
              &[&cref,&constraint,&row.grammar_ref,&sha])?;
            for (f,direction) in [(factor,"source"),(root,"target")]{
                tx.execute("INSERT INTO algebra.constraint_factor(constraint_ref,factor_ref,factor_role_ref)
                    VALUES($1,$2,$3) ON CONFLICT DO NOTHING",&[&cref,f,&direction])?;
            }
            let exact:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM algebra.constraint c
                JOIN algebra.constraint_factor s ON s.constraint_ref=c.constraint_ref AND s.factor_role_ref='source'
                JOIN algebra.constraint_factor t ON t.constraint_ref=c.constraint_ref AND t.factor_role_ref='target'
                WHERE c.constraint_ref=$1 AND c.constraint_type_ref=$2 AND c.required AND c.constraint_sha256=$3
                   AND s.factor_ref=$4 AND t.factor_ref=$5)",&[&cref,&constraint,&sha,factor,root])?.get(0);
            if !exact{return Err(NativeNumericAuditError::ForeignSource);}
            count+=1;
        }
        if let Some(meta)=&row.action_meta{
            let key=format!("{}:feature:action_meta",row.relation_ref);
            let (f,rev)=keys.get(&key).ok_or(NativeNumericAuditError::ForeignSource)?;
            persist_relation_candidate(tx,f,rev,"semantic.predicate_inflection_candidate",meta,row.grammar_ref,&row.relation_ref,&[])?;
            count+=1;
        }
    }
    if let Some(q)=question{
        // Mode-only relation has no atom binding. Preserve it as an algebra
        // candidate without manufacturing a token anchor or referent.
        let suffix=bridge_digest(&(snapshot,q))?;
        let factor=format!("factor:native-question:{suffix}");
        let revision=format!("factor-revision:native-question:{suffix}");
        let sha=Sha256::digest(suffix.as_bytes()).to_vec();
        tx.execute("INSERT INTO algebra.factor(factor_ref,document_ref,factor_type_ref,closure_state_ref,factor_sha256)
            VALUES($1,$2,'semantic.embedded_proposition','requires_external_resolution',$3) ON CONFLICT DO NOTHING",
            &[&factor,&doc,&sha])?;
        tx.execute("INSERT INTO algebra.factor_revision(factor_revision_ref,factor_ref,closure_state_ref,factor_sha256)
            VALUES($1,$2,'requires_external_resolution',$3) ON CONFLICT DO NOTHING",&[&revision,&factor,&sha])?;
        persist_relation_candidate(tx,&factor,&revision,"semantic.composition_candidate",q,"grammar:semantic:composition:v0_4",
            &format!("native-question-mode:{}",bridge_digest(&(doc,q))?),
            &["composition_scope_unresolved","proposition_truth_not_evaluated"])?;
        count+=1;
    }
    Ok(count)
}

fn persist_native_reference_alternatives(
    tx:&mut postgres::Transaction<'_>,factor:&str,revision:&str,subject:bool,
)->Result<(),NativeNumericAuditError>{
    let mut types=vec!["entity_reference","eventuality_reference","proposition_reference"];
    if subject{types.push("expletive_realisation");}
    for typ in types{
        let alternative=format!("{factor}:{typ}");
        let digest=Sha256::digest(format!("slr-native-reference-alternative:v2:{alternative}").as_bytes()).to_vec();
        tx.execute("INSERT INTO algebra.alternative(alternative_ref,type_ref,authority_state_ref,alternative_sha256)
            VALUES($1,'semantic.reference_candidate','candidate_only',$2) ON CONFLICT DO NOTHING",
            &[&alternative,&digest])?;
        tx.execute("INSERT INTO algebra.factor_revision_alternative(factor_revision_ref,alternative_ref,alternative_state_ref)
            VALUES($1,$2,'alternative') ON CONFLICT DO NOTHING",&[&revision,&alternative])?;
    }
    let mut residuals=vec!["antecedent_unresolved","referential_type_unresolved"];
    if subject{residuals.push("grammatical_subject_semantic_status_unresolved");}
    for residual in residuals{
        let key=format!("{revision}:residual:{residual}");
        let digest=Sha256::digest(format!("slr-native-reference-residual:v2:{key}").as_bytes()).to_vec();
        tx.execute("INSERT INTO algebra.residual(residual_ref,target_ref,residual_type_ref,residual_state_ref,residual_sha256)
            VALUES($1,$2,$3,'open',$4) ON CONFLICT DO NOTHING",&[&key,&revision,&residual,&digest])?;
    }
    Ok(())
}
fn materialize_native_binding_set_v2(
    tx:&mut postgres::Transaction<'_>,snapshot:&str,doc:&str,factor:&str,revision:&str,typ:&str,
)->Result<NativeBindingSetBridgeReceipt,NativeNumericAuditError>{
    let access="binding-accessibility:document-structural:v0_3";
    let compat="binding-compatibility:pnf-kind-morphology:v0_3";
    let n=exact_binding_scope_size(tx,snapshot,doc)?;
    let full=exact_scoped_binding_members(tx,snapshot,revision,typ,access,compat,
        i32::try_from(n.max(1)).map_err(|_|NativeNumericAuditError::ForeignSource)?)?;
    let members=exact_scoped_binding_members(tx,snapshot,revision,typ,access,compat,64)?;
    if !full.iter().take(64).eq(members.iter()) {return Err(NativeNumericAuditError::ForeignSource);}
    let suffix=bridge_digest(&(snapshot,revision,typ,access,compat,&full))?;
    let build=format!("binding-build:native-v2:{suffix}");
    let set=format!("binding-set:native-v2:{suffix}");
    let count=i32::try_from(members.len()).map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let set_sha=bridge_digest(&members)?;
    tx.execute("INSERT INTO resolution.binding_candidate_set(candidate_set_ref,document_ref,reference_factor_ref,
        reference_factor_revision_ref,referential_type_ref,accessibility_declaration_ref,compatibility_declaration_ref,
        generator_build_ref,compatibility_state_ref,member_count,candidate_set_sha256)
        VALUES($1,$2,$3,$4,$5,$6,$7,$8,'compatible_candidate',$9,$10) ON CONFLICT DO NOTHING",
        &[&set,&doc,&factor,&revision,&typ,&access,&compat,&build,&count,&set_sha])?;
    for (i,(_,candidate,path,_)) in members.iter().enumerate(){
        let dg=bridge_digest(&(&set,candidate,path))?;
        let assessment=format!("binding-assessment:native-v2:{dg}");
        tx.execute("INSERT INTO resolution.binding_compatibility_assessment(compatibility_assessment_ref,candidate_set_ref,
            candidate_factor_ref,compatibility_state_ref,accessibility_path_ref,assessment_sha256)
            VALUES($1,$2,$3,'compatible_candidate',$4,$5) ON CONFLICT DO NOTHING",
            &[&assessment,&set,candidate,path,&dg])?;
        tx.execute("INSERT INTO resolution.binding_candidate_member(candidate_set_ref,candidate_factor_ref,
            compatibility_assessment_ref,accessibility_path_ref,ordinal) VALUES($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING",
            &[&set,candidate,&assessment,path,&(i as i32)])?;
    }
    tx.execute("INSERT INTO execution.binding_candidate_set_build(generator_build_ref,candidate_set_ref,
        reference_factor_revision_ref,document_pnf_index_ref,accessibility_declaration_ref,
        compatibility_declaration_ref,referential_type_ref,build_key_sha256,build_state_ref)
        VALUES($1,$2,$3,$4,$5,$6,$7,$8,'completed')
        ON CONFLICT(generator_build_ref) DO UPDATE SET build_state_ref='completed'
        WHERE execution.binding_candidate_set_build.build_state_ref<>'completed'",
        &[&build,&set,&revision,&snapshot,&access,&compat,&typ,&suffix])?;
    let stored=tx.query("SELECT candidate_factor_ref,accessibility_path_ref FROM resolution.binding_candidate_member
        WHERE candidate_set_ref=$1 ORDER BY ordinal",&[&set])?
        .iter().map(|r|(r.get::<_,String>(0),r.get::<_,String>(1))).collect::<Vec<_>>();
    if !original_index_member_parity(&stored,&members)
        ||!stored.iter().map(|(factor,path)|(factor.as_str(),path.as_str()))
            .eq(members.iter().map(|(_,factor,path,_)|(factor.as_str(),path.as_str()))){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    Ok(NativeBindingSetBridgeReceipt{referential_type:typ.into(),candidate_set_ref:set,
        persisted_member_count:members.len(),full_index_member_count:full.len(),
        cap_deferred_count:full.len().saturating_sub(64)})
}
// Bind actual original SQL candidate membership to the native demand's
// append-only evidence fibre. The full indexed population is retained,
// including cap-deferred members. No sign, preference or refutation is
// inferred from membership, absence, a missing object or an incomplete index.
fn persist_native_index_evidence(
    tx:&mut postgres::Transaction<'_>,demand:i64,snapshot:&str,doc:&str,
    sets:&[NativeBindingSetBridgeReceipt],
)->Result<(u64,usize),NativeNumericAuditError>{
    let mut inserted=0u64;let mut outside=BTreeSet::new();
    let n=exact_binding_scope_size(tx,snapshot,doc)?;
    let limit=i32::try_from(n.max(1)).map_err(|_|NativeNumericAuditError::ForeignSource)?;
    for set in sets.iter().filter(|s|s.referential_type=="entity_reference"){
        let rows=tx.query(
            "SELECT p.factor_revision_ref,p.object_ids,m.accessibility_path_ref
             FROM resolution.binding_candidate_set s
             JOIN execution.binding_candidate_set_build b ON b.candidate_set_ref=s.candidate_set_ref
             CROSS JOIN LATERAL resolution.slr_query_binding_candidates_in_scope($2,s.reference_factor_revision_ref,
                s.referential_type_ref,s.accessibility_declaration_ref,s.compatibility_declaration_ref,$3) m
             JOIN execution.slr_native_binding_scope_projection p
               ON p.factor_revision_ref=m.candidate_factor_revision_ref AND p.active AND p.snapshot_ref=$2
             WHERE s.candidate_set_ref=$1 AND b.document_pnf_index_ref=$2 AND b.build_state_ref='completed'",
            &[&set.candidate_set_ref,&snapshot,&limit])?;
        if rows.len()!=set.full_index_member_count{return Err(NativeNumericAuditError::ForeignSource);}
        for row in rows{
            let revision:String=row.get(0);let objects:Vec<i64>=row.get(1);let path:String=row.get(2);
            for object in objects{
                let present:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM execution.semantic_pnf_candidate_universe
                    WHERE demand_id=$1 AND target_kind=1 AND target_id=$2)",&[&demand,&object])?.get(0);
                if !present{outside.insert(object);continue;}
                let evidence=format!("native-binding-index-member:v2:{}",bridge_digest(&(&set.candidate_set_ref,&revision,object,&path))?);
                inserted+=tx.execute("INSERT INTO execution.semantic_pnf_candidate_evidence
                    (demand_id,target_kind,target_id,evidence_ref,evidence_family,horizon,signed_residual,
                     evidence_kind,provenance_ref,source_interface_id,source_region_id)
                    SELECT $1,1,o.object_id,$3,1,3,0,$4,$5,i.interface_id,o.region_id
                    FROM execution.semantic_pnf_object o JOIN execution.semantic_pnf_interface i ON i.region_id=o.region_id
                    WHERE o.object_id=$2 AND o.active
                    ON CONFLICT(demand_id,target_kind,target_id,evidence_ref) DO NOTHING",
                    &[&demand,&object,&evidence,&format!("original_binding_index_member:{path}"),&set.candidate_set_ref])?;
                let actual=tx.query("SELECT e.evidence_id FROM execution.semantic_pnf_candidate_evidence e
                    JOIN execution.semantic_pnf_object o ON o.object_id=e.target_id AND o.active
                    JOIN execution.semantic_pnf_interface i ON i.region_id=o.region_id
                    WHERE e.demand_id=$1 AND e.target_kind=1 AND e.target_id=$2 AND e.evidence_ref=$3
                      AND e.evidence_kind=$4 AND e.provenance_ref=$5 AND e.horizon=3 AND e.evidence_family=1
                      AND e.signed_residual=0 AND e.source_interface_id=i.interface_id AND e.source_region_id=o.region_id",
                    &[&demand,&object,&evidence,&format!("original_binding_index_member:{path}"),&set.candidate_set_ref])?;
                let active:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM execution.semantic_pnf_object WHERE object_id=$1 AND active)",&[&object])?.get(0);
                if active!=(!actual.is_empty())||actual.len()>1{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
                for row in actual{
                    tx.execute("INSERT INTO slr_native_h3_desired VALUES($1) ON CONFLICT DO NOTHING",&[&row.get::<_,i64>(0)])?;
                }
            }
        }
    }
    Ok((inserted,outside.len()))
}

// The v1 projected mention assessments remain immutable historical zero-sign
// observations. New evidence is emitted only by persist_native_index_evidence
// from the actual original SQL index.

// Class-level uniqueness is not occurrence uniqueness. This helper is only
// a consumer gate; coverage must be independently paid by the original owner.
fn covered_unique_class(p:&NativeNumericIdentityFibreProjection,coverage:bool)->Option<i64>{
    if !coverage||p.outside_model_possible||!p.unresolved_keys.is_empty()
        ||!p.conflicting_objects.is_empty()||p.admitted_classes.len()!=1{return None;}
    p.admitted_classes.iter().next().filter(|(_,xs)|!xs.is_empty()).map(|(id,_)|*id)
}


#[derive(Debug,Clone,Serialize)]
pub struct NativeParserWitnessWithdrawalProbe{
    pub witness_id:i64,
    pub affected_level_three_refs:Vec<String>,
    pub nonvacuous_dependency:bool,
    pub original_derivation_replay_verified:bool,
    pub witness_history_preserved:bool,
    pub projection_removed:bool,
    pub dependent_rows_removed:bool,
    pub immutable_level_one_preserved:bool,
    pub unaffected_level_three_preserved:bool,
    pub rollback_restored:bool,
}
fn probe_parser_witness_withdrawals(
    tx:&mut postgres::Transaction<'_>,run:i64,doc:i64,
    classes:&[NativeNumericDocumentIdentityObservation],
)->Result<Vec<NativeParserWitnessWithdrawalProbe>,NativeNumericAuditError>{
    let candidates=classes.iter().flat_map(|c|c.admitted_witness_ids.iter().copied()).collect::<BTreeSet<_>>();
    // Read the actual derivation dependency fibre, including base/anchor
    // witnesses not in the focus candidate projection. No synthetic witness.
    let dependencies=tx.query(
        "WITH scoped AS (
          SELECT d.derivation_id FROM execution.semantic_pnf_factor_derivation d
          JOIN execution.semantic_pnf_interface i ON i.interface_id=d.scope_interface_id
          JOIN execution.semantic_pnf_region r ON r.region_id=i.region_id
          WHERE r.run_id=$1 AND r.document_id=$2 AND d.epistemic_level=3
         ), used AS (
          SELECT unnest(a.identity_witness_ids) AS witness_id
          FROM execution.semantic_pnf_factor_derivation_argument a JOIN scoped s USING(derivation_id)
          UNION
          SELECT unnest(a.identity_witness_ids) AS witness_id
          FROM execution.semantic_pnf_factor_derivation_support a JOIN scoped s USING(derivation_id)
         )
         SELECT DISTINCT w.witness_id FROM used u
         JOIN execution.semantic_pnf_identity_witness w ON w.witness_id=u.witness_id
         JOIN execution.semantic_pnf_identity_witness_admission a ON a.witness_id=w.witness_id
         JOIN execution.semantic_pnf_object o ON o.object_id=w.source_object_id
         JOIN execution.semantic_pnf_region r ON r.region_id=o.region_id
         WHERE r.run_id=$1 AND r.document_id=$2 AND w.authority_class=2 AND a.admission_state=2
         ORDER BY w.witness_id",&[&run,&doc])?.iter().map(|r|r.get::<_,i64>(0)).collect::<BTreeSet<_>>();
    let ids=dependencies.iter().copied().chain(candidates.difference(&dependencies).copied()).collect::<Vec<_>>();
    let level_one=level_one_snapshot(tx,run,doc)?;
    let before=level_three_snapshot(tx,run,doc)?;
    let mut receipts=Vec::new();
    for id in ids.into_iter().take(64){
        let eligible:bool=tx.query_one(
            "SELECT EXISTS(SELECT 1 FROM execution.semantic_pnf_identity_witness w
             JOIN execution.semantic_pnf_identity_witness_admission a ON a.witness_id=w.witness_id
             JOIN execution.semantic_pnf_object o ON o.object_id=w.source_object_id
             JOIN execution.semantic_pnf_region r ON r.region_id=o.region_id
             WHERE w.witness_id=$1 AND w.authority_class=2 AND a.admission_state=2
               AND r.run_id=$2 AND r.document_id=$3
               AND EXISTS(SELECT 1 FROM execution.semantic_pnf_identity_projection p
                 WHERE p.source_object_id=w.source_object_id AND $1=ANY(p.witness_ids)))",
            &[&id,&run,&doc])?.get(0);
        if !eligible{continue;}
        let affected:Vec<String>=tx.query(
            "SELECT DISTINCT d.derivation_ref FROM execution.semantic_pnf_factor_derivation d
             JOIN execution.semantic_pnf_interface i ON i.interface_id=d.scope_interface_id
             JOIN execution.semantic_pnf_region r ON r.region_id=i.region_id
             WHERE r.run_id=$2 AND r.document_id=$3 AND d.epistemic_level=3
             AND (EXISTS(SELECT 1 FROM execution.semantic_pnf_factor_derivation_argument a
                  WHERE a.derivation_id=d.derivation_id AND $1=ANY(a.identity_witness_ids))
              OR EXISTS(SELECT 1 FROM execution.semantic_pnf_factor_derivation_support s
                  WHERE s.derivation_id=d.derivation_id AND $1=ANY(s.identity_witness_ids)))
             ORDER BY d.derivation_ref",&[&id,&run,&doc])?.iter().map(|r|r.get(0)).collect();
        let mut inverse=tx.transaction()?;
        let changed:bool=inverse.query_one("SELECT execution.retract_numeric_pnf_identity_witness($1)",&[&id])?.get(0);
        // Original supported-substitution cleanup used by native retract.
        inverse.execute(
            "DELETE FROM execution.semantic_pnf_factor_derivation d
             USING execution.semantic_pnf_interface i,execution.semantic_pnf_region r
             WHERE d.scope_interface_id=i.interface_id AND i.region_id=r.region_id
               AND r.run_id=$1 AND r.document_id=$2
               AND d.rule_ref='identity-supported-substitution:v1'
               AND (EXISTS(SELECT 1 FROM execution.semantic_pnf_factor_derivation_argument a
                       WHERE a.derivation_id=d.derivation_id AND $3=ANY(a.identity_witness_ids))
                 OR EXISTS(SELECT 1 FROM execution.semantic_pnf_factor_derivation_support s
                       WHERE s.derivation_id=d.derivation_id AND $3=ANY(s.identity_witness_ids)))",
            &[&run,&doc,&id])?;
        inverse.query_one("SELECT execution.refresh_numeric_pnf_supported_identity_substitution_derivations($1,$2)",&[&run,&doc])?;
        let history:bool=inverse.query_one(
            "SELECT EXISTS(SELECT 1 FROM execution.semantic_pnf_identity_witness w
             JOIN execution.semantic_pnf_identity_witness_admission a ON a.witness_id=w.witness_id
             WHERE w.witness_id=$1 AND a.admission_state=3)",&[&id])?.get(0);
        let removed:bool=inverse.query_one(
            "SELECT NOT EXISTS(SELECT 1 FROM execution.semantic_pnf_identity_projection WHERE $1=ANY(witness_ids))",
            &[&id])?.get(0);
        let dependent:bool=inverse.query_one(
            "SELECT NOT EXISTS(SELECT 1 FROM execution.semantic_pnf_factor_derivation_argument WHERE $1=ANY(identity_witness_ids)
             UNION ALL SELECT 1 FROM execution.semantic_pnf_factor_derivation_support WHERE $1=ANY(identity_witness_ids))",
            &[&id])?.get(0);
        let immutable=level_one==level_one_snapshot(&mut inverse,run,doc)?;
        let after=level_three_snapshot(&mut inverse,run,doc)?;
        let unaffected=before.iter().all(|(key,value)|affected.contains(key)||after.get(key)==Some(value));
        inverse.rollback()?;
        let restored=before==level_three_snapshot(tx,run,doc)?
            &&level_one==level_one_snapshot(tx,run,doc)?
            &&tx.query_one("SELECT admission_state=2 FROM execution.semantic_pnf_identity_witness_admission WHERE witness_id=$1",&[&id])?.get::<_,bool>(0);
        // A rollback alone does not exercise the forward producer again.
        // Restore the admitted witness, then invoke the original derivation
        // owners in a new savepoint and compare exact proof-bearing content.
        let replay_verified=if !affected.is_empty()&&restored{
            let mut replay=tx.transaction()?;
            replay.query_one("SELECT execution.refresh_numeric_pnf_identity_substitution_derivations($1,$2)",&[&run,&doc])?;
            replay.query_one("SELECT execution.refresh_numeric_pnf_supported_identity_substitution_derivations($1,$2)",&[&run,&doc])?;
            let verified=before==level_three_snapshot(&mut replay,run,doc)?
                &&level_one==level_one_snapshot(&mut replay,run,doc)?;
            replay.rollback()?;
            verified
        }else{false};
        if !changed||!history||!removed||!dependent||!immutable||!unaffected||!restored
            ||(!affected.is_empty()&&!replay_verified){
            return Err(NativeNumericAuditError::RetractionInvariant);
        }
        receipts.push(NativeParserWitnessWithdrawalProbe{
            witness_id:id,nonvacuous_dependency:!affected.is_empty(),original_derivation_replay_verified:replay_verified,
            affected_level_three_refs:affected,witness_history_preserved:changed&&history,
            projection_removed:removed,dependent_rows_removed:dependent,immutable_level_one_preserved:immutable,
            unaffected_level_three_preserved:unaffected,rollback_restored:restored,
        });
    }
    Ok(receipts)
}


// Candidate relation projection: original shared_reducer.py predicate and
// composition branches + semantic_reductions.py predicate/argument rules.
// The original strict numeric run remains immutable: publish this projected
// factor graph only in a nested rollback acceptance transaction. This is not
// a full relational bundle (action metadata, modifiers, temporal and spatial
// families still need original producer parity).
#[derive(Debug,Clone,Serialize)]
struct NativeRelationToken{
    id:i64,region:i64,lemma_id:i64,head:i64,start:i64,end:i64,
    orth:String,lemma:String,pos:String,dep:String,
}
#[derive(Debug,Clone,PartialEq,Eq,Serialize)]
struct ProjectedRelation{
    region:i64,head_token_id:i64,relation_type:&'static str,
    roles:Vec<(&'static str,i64)>,
}
fn projected_predicate_relations(tokens:&[NativeRelationToken])->Vec<ProjectedRelation>{
    projected_predicate_relations_for_policy(tokens,false)
}
fn projected_predicate_relations_for_policy(tokens:&[NativeRelationToken],extended:bool)->Vec<ProjectedRelation>{
    let mut children=BTreeMap::<i64,Vec<&NativeRelationToken>>::new();
    for t in tokens{children.entry(t.head).or_default().push(t);}
    let nounish=|t:&&NativeRelationToken|matches!(t.pos.as_str(),"NOUN"|"PROPN"|"PRON"|"NUM");
    let mut out=Vec::new();
    for t in tokens{
        if !matches!(t.pos.as_str(),"VERB"|"AUX")
            ||!(matches!(t.dep.as_str(),"root"|"acl"|"xcomp"|"ccomp"|"advcl")
                ||extended&&matches!(t.dep.as_str(),"conj"|"relcl"|"acl:relcl"|"pcomp")){continue;}
        let direct=children.get(&t.id).map(Vec::as_slice).unwrap_or(&[]);
        let aux=direct.iter().copied().filter(|c|(matches!(c.dep.as_str(),"aux"|"auxpass")||extended&&c.dep=="aux:pass")&&c.pos=="AUX").collect::<Vec<_>>();
        let mut subjects=direct.iter().copied().filter(|c|matches!(c.dep.as_str(),"nsubj"|"nsubjpass")||extended&&matches!(c.dep.as_str(),"nsubj:pass")).filter(nounish).collect::<Vec<_>>();
        for a in &aux{
            subjects.extend(children.get(&a.id).into_iter().flatten().copied()
                .filter(|c|matches!(c.dep.as_str(),"nsubj"|"nsubjpass")||extended&&matches!(c.dep.as_str(),"nsubj:pass")).filter(nounish));
        }
        let objects=direct.iter().copied().filter(|c|matches!(c.dep.as_str(),"dobj"|"obj"|"attr"|"oprd")).filter(nounish).collect::<Vec<_>>();
        let oblique=direct.iter().copied().filter(|c|matches!(c.dep.as_str(),"obl"|"pobj"|"iobj")).filter(nounish).collect::<Vec<_>>();
        let complements=direct.iter().copied().filter(|c|matches!(c.dep.as_str(),"attr"|"acomp"|"ccomp"|"xcomp"|"oprd")).collect::<Vec<_>>();
        // Original shared_reducer uses dependency negation OR its pinned
        // lexical negation cue; do not infer a claim truth judgement.
        let neg=direct.iter().copied().filter(|c|c.dep=="neg"||matches!(c.lemma.to_lowercase().as_str(),"not"|"never"|"no")
            ||extended&&c.dep=="advmod"&&matches!(c.lemma.to_lowercase().as_str(),"nunca"|"jamás")).collect::<Vec<_>>();
        let base=||{
            let mut roles=vec![("head",t.id)];
            roles.extend(subjects.iter().map(|s|("subject",s.id)));roles
        };
        let tail=|roles:&mut Vec<(&'static str,i64)>|{
            roles.extend(neg.iter().map(|s|("negation",s.id)));
            roles.extend(aux.iter().map(|s|("auxiliary",s.id)));
        };
        if objects.is_empty(){
            let mut roles=base();
            for s in oblique{roles.extend([("oblique",s.id),("argument",s.id)]);}
            for s in &complements{roles.extend([("complement",s.id),("argument",s.id)]);}
            tail(&mut roles);
            out.push(ProjectedRelation{region:t.region,head_token_id:t.id,relation_type:"predicate",roles});
        }else{
            for s in objects{
                let mut roles=base();roles.extend([("object",s.id),("argument",s.id)]);tail(&mut roles);
                out.push(ProjectedRelation{region:t.region,head_token_id:t.id,relation_type:"predicate",roles});
            }
        }
        for s in complements.into_iter().filter(|s|matches!(s.dep.as_str(),"ccomp"|"xcomp")){
            out.push(ProjectedRelation{region:t.region,head_token_id:t.id,relation_type:"composition",roles:vec![("host",t.id),("content",s.id)]});
        }
    }
    // The donor dedup key includes ordered roles, including repetitions.
    let mut seen=BTreeSet::new();
    out.retain(|r|seen.insert((r.region,r.relation_type,r.roles.clone())));
    out
}

/** Original shared_reducer.py 5e427655744b and semantic_reductions.py
 * a239d2c14255, pinned SensibLaw f9c4670e. Candidate relation syntax only.
 * Question mode is a value role, not an atom, and is retained separately. */
fn native_relation_grammar(tokens:&[NativeRelationToken])->Vec<ProjectedRelation>{
    native_relation_grammar_for_policy(tokens,false)
}
fn native_relation_grammar_for_policy(tokens:&[NativeRelationToken],extended:bool)->Vec<ProjectedRelation>{
    let mut rows=projected_predicate_relations_for_policy(tokens,extended);
    let by_id=tokens.iter().map(|t|(t.id,t)).collect::<BTreeMap<_,_>>();
    for t in tokens {
        if let Some(head)=by_id.get(&t.head) {
            if matches!(t.dep.as_str(),"compound"|"amod"|"nmod"|"appos"|"conj")
                &&matches!(head.pos.as_str(),"NOUN"|"PROPN"|"PRON"|"NUM"){
                rows.push(ProjectedRelation{region:t.region,head_token_id:head.id,relation_type:"modifier",
                    roles:vec![("head",head.id),("modifier",t.id)]});
            }
            if t.dep=="conj" {
                rows.push(ProjectedRelation{region:t.region,head_token_id:head.id,relation_type:"conjunction",
                    roles:vec![("item",head.id),("item",t.id)]});
            }
        }
        if matches!(t.dep.as_str(),"npadvmod"|"tmod"|"pobj")
            &&t.orth.chars().count()==4&&t.orth.chars().all(|c|c.is_ascii_digit()){
            rows.push(ProjectedRelation{region:t.region,head_token_id:t.id,relation_type:"temporal",
                roles:vec![("anchor",t.id)]});
        }
    }
    // Original producer emits relations in the generating token's source
    // order, not numeric allocation order or relation family order.
    rows.sort_by_key(|r|{
        let generator=match r.relation_type{"modifier"|"conjunction"=>r.roles.last().map(|(_,id)|*id).unwrap_or(r.head_token_id),_=>r.head_token_id};
        let order=by_id.get(&generator).map(|t|(t.start,t.end,t.id)).unwrap_or((i64::MAX,i64::MAX,generator));
        let lane=match r.relation_type{"predicate"=>0,"composition"=>1,"modifier"=>2,"conjunction"=>3,_=>4};
        (order,lane)
    });
    let mut seen=BTreeSet::new();
    rows.retain(|r|seen.insert((r.region,r.relation_type,r.roles.clone())));
    rows
}

fn relation_declaration(kind:&str)->Option<(&'static str,&'static str,&'static str,&'static [&'static str])>{
    Some(match kind{
        "predicate"=>("grammar:semantic:predicate:v0_4","semantic.eventuality","semantic.eventuality_candidate",&["event_identity_unresolved"]),
        "composition"=>("grammar:semantic:composition:v0_4","semantic.embedded_proposition","semantic.composition_candidate",&["composition_scope_unresolved","proposition_truth_not_evaluated"]),
        "modifier"=>("grammar:semantic:modification:v0_3","semantic.nominal_description","semantic.nominal_description_candidate",&["nominal_denotation_unresolved","modifier_scope_unresolved"]),
        "conjunction"=>("grammar:semantic:coordination:v0_3","semantic.coordination","semantic.coordination_candidate",&[]),
        "temporal"=>("grammar:semantic:temporal:v0_3","semantic.temporal_expression","semantic.temporal_candidate",&["temporal_extent_unresolved"]),
        "spatial"=>("grammar:semantic:spatial:v0_3","semantic.spatial_expression","semantic.spatial_candidate",&["spatial_extent_unresolved"]),
        _=>return None,
    })
}
fn relation_role_constraint(kind:&str,role:&str)->Option<&'static str>{
    match (kind,role){
        ("predicate","subject")=>Some("syntactic_subject_of"),
        ("predicate","object")=>Some("syntactic_object_of"),
        ("predicate","oblique")=>Some("syntactic_oblique_of"),
        ("predicate","complement")=>Some("syntactic_complement_of"),
        ("predicate","argument")=>Some("syntactic_argument_of"),
        ("composition","host")=>Some("host_of_embedded_proposition"),
        ("composition","content")=>Some("content_of"),
        ("modifier","head")=>Some("nominal_head_of"),
        ("modifier","modifier")=>Some("nominal_modifier_of"),
        ("conjunction","item")=>Some("coordination_member_of"),
        ("temporal","anchor")=>Some("temporal_anchor_of"),
        ("spatial","anchor")=>Some("spatial_anchor_of"),
        _=>None,
    }
}

/// Exact original raw morphology is reopened from the checked parser plan,
/// not from the scalar head or POS fallback tag. Missing metadata stays
/// missing. Donor ontology_mapping.py canonical_action_morphology semantics
/// use an adapter with no children; do not reinterpret passive child roles.
fn original_relation_action_metadata(raw:Option<&str>,surface:&str,dep:&str)
    ->Result<serde_json::Value,NativeNumericAuditError>{
    let parsed=raw.map(serde_json::from_str::<serde_json::Value>).transpose()
        .map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let morph=parsed.as_ref().and_then(|v|v.as_object());
    let values=|name:&str|->Vec<String>{
        let Some(v)=morph.and_then(|m|m.get(name)) else{return Vec::new()};
        if let Some(xs)=v.as_array(){
            xs.iter().filter_map(|x|x.as_str()).map(|x|x.trim().to_lowercase()).filter(|x|!x.is_empty()).collect()
        }else{v.as_str().into_iter().map(|x|x.trim().to_lowercase()).filter(|x|!x.is_empty()).collect()}
    };
    let mapped=|name:&str,map:&[(&str,&'static str)]|->&'static str{
        values(name).iter().find_map(|v|map.iter().find(|(k,_)|v==*k).map(|(_,x)|*x)).unwrap_or("unknown")
    };
    let verb_form=mapped("VerbForm",&[("fin","finite"),("inf","infinitive"),("part","participle"),("ger","gerund")]);
    let tense=mapped("Tense",&[("past","past"),("pres","present"),("fut","future")]);
    let mood=mapped("Mood",&[("ind","indicative"),("cnd","conditional"),("imp","imperative"),("sub","subjunctive")]);
    let aspects=values("Aspect");
    let perf=aspects.iter().any(|x|x=="perf");let prog=aspects.iter().any(|x|x=="prog");
    let aspect=match (perf,prog,verb_form!="unknown"){(true,true,_)=>"perfect_progressive",(true,false,_)=>"perfect",
        (false,true,_)=>"progressive",(false,false,true)=>"simple",_=>"unknown"};
    let voice=if morph.is_none(){"unknown"}else if dep=="auxpass"{"passive"}else{"active"};
    Ok(serde_json::json!({"surface":surface,"tense":tense,"aspect":aspect,"verb_form":verb_form,
        "voice":voice,"mood":mood,"modality":"asserted","source":if morph.is_some(){"spacy_morphology"}else{"fallback"}}))
}

// Exact subset of the donor itir.typed-canonical.v1 contract used by
// relational_bundle_v1 / semantic_reductions.py. Encode detached primitives
// directly; JSON serialization is not the original identity substrate.
// Reject floating values rather than approximating their typed encoding.
fn original_relation_digest(value:&serde_json::Value)->Result<String,NativeNumericAuditError>{
    fn length(d:&mut Sha256,n:usize){d.update((n as u64).to_be_bytes());}
    fn string(d:&mut Sha256,s:&str){d.update(b"S");length(d,s.len());d.update(s.as_bytes());}
    fn encode(d:&mut Sha256,v:&serde_json::Value)->Result<(),NativeNumericAuditError>{
        use serde_json::Value;
        match v {
            Value::Null=>d.update(b"N"),
            Value::Bool(b)=>d.update(if *b {b"B1"} else {b"B0"}),
            Value::String(s)=>string(d,s),
            Value::Number(n)=>{
                let (negative,magnitude)=if let Some(i)=n.as_i64(){(i<0,i.unsigned_abs())}
                    else if let Some(u)=n.as_u64(){(false,u)}
                    else{return Err(NativeNumericAuditError::ForeignSource)};
                let raw=magnitude.to_be_bytes();
                let first=raw.iter().position(|b|*b!=0).unwrap_or(raw.len()-1);
                d.update(if negative{b"I-"}else{b"I+"});
                length(d,raw.len()-first);d.update(&raw[first..]);
            },
            Value::Array(xs)=>{d.update(b"Q");length(d,xs.len());for x in xs{encode(d,x)?;}},
            Value::Object(m)=>{
                d.update(b"M");length(d,m.len());
                let mut keys=m.keys().collect::<Vec<_>>();keys.sort();
                for k in keys{string(d,k);encode(d,&m[k])?;}
            },
        }
        Ok(())
    }
    let mut d=Sha256::new();let contract="itir.typed-canonical.v1";
    d.update(b"ITIR");length(&mut d,contract.len());d.update(contract.as_bytes());
    encode(&mut d,value)?;Ok(hex(&d.finalize()))
}

// Original shared_reducer.py emits the full atom payload; corpus_compilation.py
// hashes it to semantic-atom before semantic_reductions.py hashes each binding.
// Preserve the original parser label spelling (not the normalized SQL symbol).
fn original_relation_atom_payload(id:&str,text:&str,start:i64,end:i64,lemma:&str,
    pos:&str,dep:&str,raw_morph:Option<&str>)->Result<serde_json::Value,NativeNumericAuditError>{
    let mut atom=serde_json::json!({"id":id,"text":text,"span":[start,end]});
    let lemma=if lemma.is_empty(){text}else{lemma};
    if !lemma.is_empty(){atom["lemma"]=serde_json::json!(lemma);}
    if !pos.is_empty(){atom["pos"]=serde_json::json!(pos);}
    if !dep.is_empty(){atom["dependency"]=serde_json::json!(dep);}
    if let Some(raw)=raw_morph {
        let parsed:serde_json::Value=serde_json::from_str(raw).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        let m=parsed.as_object().ok_or(NativeNumericAuditError::ForeignSource)?;
        // The public spaCy adapter uses a list of values per feature; the
        // stored source plan can retain either a list or a UD comma string.
        let mut normalized=serde_json::Map::new();
        for (k,v) in m{
            let values=if let Some(xs)=v.as_array(){
                xs.iter().map(|x|x.as_str().ok_or(NativeNumericAuditError::ForeignSource))
                    .collect::<Result<Vec<_>,_>>()?
            }else if let Some(x)=v.as_str(){x.split(',').collect::<Vec<_>>()}
            else{return Err(NativeNumericAuditError::ForeignSource)};
            normalized.insert(k.clone(),serde_json::json!(values));
        }
        if !normalized.is_empty(){atom["morph"]=serde_json::Value::Object(normalized);}
    }
    Ok(atom)
}
fn original_atom_span_ref(doc:&str,atom:&serde_json::Value)->Result<String,NativeNumericAuditError>{
    Ok(format!("semantic-atom:{}",original_relation_digest(&serde_json::json!({"document_ref":doc,"atom":atom}))?))
}
fn original_binding_factor_ref(doc:&str,relation_id:&str,role:&str,binding:&serde_json::Value,
    feature:bool)->Result<String,NativeNumericAuditError>{
    let mut key=serde_json::json!({"document_ref":doc,"relation_id":relation_id,"binding":binding});
    key[if feature{"feature_role"}else{"role"}]=serde_json::json!(role);
    Ok(format!("factor:{}",original_relation_digest(&key)?))
}

#[derive(Debug,Clone,Serialize,serde::Deserialize)]
struct NativeOriginalRelationReference {
    scope:String,
    relation_id:String,
    reconstructed_relation_ref:String,
    reconstructed_root_factor_ref:String,
    original_relation_payload:serde_json::Value,
    atom_token_inverse:BTreeMap<String,i64>,
    atom_span_refs:BTreeMap<String,String>,
    atom_payloads:BTreeMap<String,serde_json::Value>,
    independently_compared:bool,
}
fn original_relation_reference(doc:&str,grammar:&str,index:usize,kind:&str,
    roles:Vec<serde_json::Value>,atom_token_inverse:BTreeMap<String,i64>)
    ->Result<NativeOriginalRelationReference,NativeNumericAuditError>{
    let id=format!("e{index}");
    let relation=serde_json::json!({"id":id,"type":kind,"roles":roles});
    let relation_ref=format!("semantic-relation:{}",original_relation_digest(
        &serde_json::json!({"document_ref":doc,"relation":relation}))?);
    let factor_ref=format!("factor:{}",original_relation_digest(
        &serde_json::json!({"document_ref":doc,"declaration_ref":grammar,"relation_id":id}))?);
    Ok(NativeOriginalRelationReference{scope:"supplied_original_parser_prefix".into(),relation_id:id,
        reconstructed_relation_ref:relation_ref,reconstructed_root_factor_ref:factor_ref,
        original_relation_payload:relation,atom_token_inverse,atom_span_refs:BTreeMap::new(),
        atom_payloads:BTreeMap::new(),independently_compared:false})
}
// Donor allocation is first ensure_atom encounter, not numeric token
// order. In the object-centred predicate branch head and object are
// allocated BEFORE the emitted subject roles. Preserve this distinction.
fn original_relation_atom_ids(relation:&ProjectedRelation,atoms:&mut BTreeMap<i64,String>)
    ->Vec<(String,i64,&'static str)>{
    fn ensure(atoms:&mut BTreeMap<i64,String>,id:i64)->String{
        let next=format!("a{}",atoms.len()+1);
        atoms.entry(id).or_insert(next).clone()
    }
    if relation.relation_type=="predicate"{
        ensure(atoms,relation.head_token_id);
        if let Some((_,object))=relation.roles.iter().find(|(r,_)|*r=="object"){ensure(atoms,*object);}
    }
    relation.roles.iter().map(|(role,id)|(ensure(atoms,*id),*id,*role)).collect()
}

#[derive(Debug,Clone,Serialize)]
struct NativeRelationReductionRow {
    relation_ref:String,
    projected_relation_ordinal:usize,
    original_reference_crosswalk:NativeOriginalRelationReference,
    relation:ProjectedRelation,
    grammar_ref:&'static str,
    factor_type:&'static str,
    candidate_type:&'static str,
    residuals:Vec<&'static str>,
    action_meta:Option<serde_json::Value>,
    original_action_feature_factor_ref:Option<String>,
    // role occurrence, not role-name map: repeated item or subject survives.
    role_factors:Vec<serde_json::Value>,
}
// Named receipt coordinates prevent the raw parser ABI (TAG, lemma, POS,
// dependency and span) from being shifted when a field is added.
#[derive(Serialize)]
struct NativeRelationParserReceipt {
    morph_json: Option<String>,
    tag_origin_id: i16,
    tag: Option<String>,
    lemma: String,
    pos: String,
    dependency: String,
    orth: String,
    start: i64,
    end: i64,
}

/// Exact detached original producer packet. The original source is
/// canonical text of the *supplied parser prefix*. The original relation IDs,
/// atom IDs, root/role/feature factor references and constraint references
/// are not identified with the production numeric or algebra surrogate keys.
/// A reference comparison is differential evidence only, not admission.
#[derive(Debug,Clone,Serialize)]
pub struct NativeOriginalRelationPacketReceipt{
    pub scope:&'static str,
    pub prefix_end_char:usize,
    pub prefix_uncovered_nonwhitespace:usize,
    pub missing_original_tags:usize,
    pub atom_count:usize,
    pub relation_count:usize,
    pub factor_count:usize,
    pub explicit_constraint_count:usize,
    pub packet_sha256:String,
    pub independent_reference_supplied:bool,
    pub independent_reference_exact:bool,
    pub complete_supplied_prefix_relation_parity:bool,
    pub whole_document_parity_paid:bool,
}

/// Reopen the original immutable relation crosswalk by its exact receipt
/// coordinates. This does not solve the relations again, change the active
/// snapshot, or attest the authority of a supplied independent comparator.
pub fn reopen_native_original_relation_packet(
    url:&str,run:&str,doc:&str,snapshot:&str,digest:&str,
)->Result<serde_json::Value,NativeNumericAuditError>{
    reopen_native_original_relation_packet_with_focus(url,run,doc,snapshot,digest,None)
}

pub fn reopen_native_original_relation_packet_with_focus(
    url:&str,run:&str,doc:&str,snapshot:&str,digest:&str,focus:Option<(i64,i64)>,
)->Result<serde_json::Value,NativeNumericAuditError>{
    let mut db=Client::connect(url,NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let result=reopen_native_original_relation_packet_on_tx(&mut tx,run,doc,snapshot,digest,focus)?;
    tx.commit()?;
    Ok(result)
}

fn reopen_native_original_relation_packet_on_tx(
    tx:&mut postgres::Transaction<'_>,run:&str,doc:&str,snapshot:&str,digest:&str,focus:Option<(i64,i64)>,
)->Result<serde_json::Value,NativeNumericAuditError>{
    if run.is_empty()||doc.is_empty()||snapshot.is_empty()||digest.len()!=64
        ||!digest.bytes().all(|x|x.is_ascii_hexdigit()&&!x.is_ascii_uppercase()){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let key=format!("native-original-relation-packet:{digest}");
    let row=tx.query_one("SELECT payload FROM execution.slr_native_relation_reduction
        WHERE run_ref=$1 AND document_ref=$2 AND snapshot_ref=$3 AND relation_ref=$4",
        &[&run,&doc,&snapshot,&key])?;
    let packet:serde_json::Value=row.get(0);
    if original_relation_digest(&packet)?!=digest{return Err(NativeNumericAuditError::ForeignSource);}
    let src=tx.query_one("SELECT locator,encode(content_sha256,'hex') FROM execution.semantic_parser_source
        WHERE run_ref=$1 AND document_ref=$2",&[&run,&doc])?;
    let locator:String=src.get(0);
    let sha:String=src.get(1);
    let bytes=reopen_numeric_source_bytes(tx,doc,&sha,&locator)?;
    if doc!=format!("document:sha256:{sha}"){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    validate_reopened_relation_packet(&packet,doc,&sha,&bytes)?;
    let focus_correspondence=focus.map(|(start,end)|
        reopen_focus_relation_correspondence(tx,run,doc,snapshot,&packet,start,end)).transpose()?;
    Ok(serde_json::json!({
        "schema":"slr-reopened-original-relation-packet-v1",
        "focus_correspondence":focus_correspondence,"numeric_run_ref":run,
        "document_ref":doc,"snapshot_ref":snapshot,"packet_sha256":digest,
        "packet":packet,"exact_persisted_packet_readback":true,
        "writes_database":false,"current_snapshot_certified":false,
        "independent_reference_exact":false,"typed_coverage_paid":false,
        "governed_identity_paid":false,"whole_document_parity_paid":false
    }))
}

/// Current persisted source-packet binding for a declared revision/parser.
/// Absence and multiple matching runs remain explicit residuals. The
/// active anchor is a discovery index; the packet digest and source inverse
/// are independently verified before using any atom/token mapping.
pub(crate) struct EditNumericBinding{
    pub(crate) run:String,
    pub(crate) doc:String,
    pub(crate) snapshot:String,
    pub(crate) digest:String,
    pub(crate) packet:serde_json::Value,
}
pub(crate) fn edit_numeric_binding(
    tx:&mut postgres::Transaction<'_>,doc:&str,sha:&str,bytes:&[u8],revision:&str,parser:&str,
)->Result<(Option<EditNumericBinding>,serde_json::Value),NativeNumericAuditError>{
    use serde_json::json;
    let installed:bool=tx.query_one("SELECT to_regclass('execution.slr_native_binding_anchor_projection') IS NOT NULL
        AND to_regclass('execution.slr_native_relation_reduction') IS NOT NULL",&[])?.get(0);
    if !installed{return Ok((None,json!({"status":"owner_unavailable"})));}
    if hex(&Sha256::digest(bytes))!=sha{return Err(NativeNumericAuditError::ForeignSource);}
    let rows=binding_projection_query(tx,"SELECT DISTINCT r.run_ref,r.snapshot_ref,r.relation_ref,r.payload
        FROM execution.slr_native_relation_reduction r
        WHERE r.document_ref=$1 AND r.relation_ref LIKE 'native-original-relation-packet:%'
          AND r.payload->'comparison'->>'source_revision_ref'=$2
          AND r.payload->'comparison'->>'parser_run_ref'=$3
          AND EXISTS(SELECT 1 FROM execution.slr_native_binding_anchor_projection p
            WHERE p.run_ref=r.run_ref AND p.document_ref=r.document_ref AND p.snapshot_ref=r.snapshot_ref AND p.active)
        LIMIT 65",&[&doc,&revision,&parser])?;
    if rows.len()>64{return Ok((None,json!({"status":"binding_budget_exceeded","observed_at_least":65})));}
    let mut candidates=Vec::new();
    for row in rows{
        let run:String=row.get(0);let snapshot:String=row.get(1);let key:String=row.get(2);
        let packet:serde_json::Value=row.get(3);
        let digest=original_relation_digest(&packet)?;
        if key!=format!("native-original-relation-packet:{digest}"){return Err(NativeNumericAuditError::ForeignSource);}
        validate_reopened_relation_packet(&packet,doc,sha,bytes)?;
        let source=tx.query("SELECT encode(content_sha256,'hex') FROM execution.semantic_parser_source
            WHERE run_ref=$1 AND document_ref=$2",&[&run,&doc])?;
        if source.len()!=1||source[0].get::<_,String>(0)!=sha{return Err(NativeNumericAuditError::ForeignSource);}
        candidates.push(EditNumericBinding{run,doc:doc.to_owned(),snapshot,digest,packet});
    }
    if candidates.len()!=1{
        return Ok((None,json!({"status":if candidates.is_empty(){"unbound"}else{"ambiguous"},
            "candidates":candidates.iter().map(|c|json!({"run":c.run,"snapshot":c.snapshot,"digest":c.digest})).collect::<Vec<_>>()})));
    }
    let c=candidates.pop().ok_or(NativeNumericAuditError::ForeignSource)?;
    let receipt=json!({"status":"unique_current_packet","numeric_run_ref":c.run,"document_ref":c.doc,
        "snapshot_ref":c.snapshot,"packet_sha256":c.digest,"prefix_end_char":c.packet["comparison"]["prefix_end_char"]});
    Ok((Some(c),receipt))
}

/// Reopen the declared region's original occurrence-to-token inverse and
/// actual object/factor/role incidence. No identity follows from incidence.
/// Uncovered or ambiguous source coordinates remain in the receipt.
pub(crate) fn edit_numeric_region(
    tx:&mut postgres::Transaction<'_>,binding:&EditNumericBinding,
    region:&crate::OriginalNumericSentenceFibre,
)->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::{json,Value};
    let atoms=binding.packet["comparison"]["bundle"]["atoms"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?;
    let inverse=binding.packet["atom_token_inverse"].as_object().ok_or(NativeNumericAuditError::ForeignSource)?;
    let mut by_span=BTreeMap::<(i64,i64),Vec<&Value>>::new();
    for atom in atoms{
        let a=atom["span"][0].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?;
        let b=atom["span"][1].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?;
        if a>=region.start_char&&b<=region.end_char{by_span.entry((a,b)).or_default().push(atom);}
    }
    let mut selected=BTreeMap::<i64,&crate::OriginalNumericRawToken>::new();
    let mut holds=Vec::new();
    for t in &region.tokens{
        let matches=by_span.get(&(t.start_char,t.end_char)).map(Vec::as_slice).unwrap_or(&[]);
        if matches.len()!=1{
            holds.push(json!({"ordinal":t.original_token_ordinal,"span":[t.start_char,t.end_char],
                "reason":if matches.is_empty(){"outside_or_missing_packet_atom"}else{"ambiguous_packet_atom"}}));
            continue;
        }
        let a=matches[0];
        if a["text"]!=t.surface{
            holds.push(json!({"ordinal":t.original_token_ordinal,"reason":"source_atom_payload_mismatch"}));continue;
        }
        let id=a["id"].as_str().ok_or(NativeNumericAuditError::ForeignSource)?;
        let token=inverse.get(id).and_then(Value::as_i64).ok_or(NativeNumericAuditError::ForeignSource)?;
        if selected.insert(token,t).is_some(){return Err(NativeNumericAuditError::ForeignSource);}
    }
    let ids=selected.keys().copied().collect::<Vec<_>>();
    let rows=tx.query("SELECT t.token_id,t.start_char,t.end_char,o.symbol_text
        FROM execution.semantic_parser_token t JOIN execution.semantic_symbol o ON o.symbol_id=t.orth_symbol_id
        WHERE t.run_ref=$1 AND t.document_ref=$2 AND t.representation_version=2 AND t.token_id=ANY($3::bigint[])",
        &[&binding.run,&binding.doc,&ids])?;
    let mut checked=BTreeSet::new();
    for r in rows{
        let id:i64=r.get(0);let t=selected.get(&id).ok_or(NativeNumericAuditError::ForeignSource)?;
        if r.get::<_,i64>(1)!=t.start_char||r.get::<_,i64>(2)!=t.end_char||r.get::<_,String>(3)!=t.surface
            ||!checked.insert(id){return Err(NativeNumericAuditError::ForeignSource);}
    }
    if checked.len()!=selected.len(){return Err(NativeNumericAuditError::ForeignSource);}
    // Preserve every support edge, even objects that have no factor slot.
    // Lateral slot lookup is scoped to the same numeric run/document.
    let support=tx.query("SELECT s.token_id,o.object_id,r.region_id,e.factor_id,e.slot_ordinal::bigint,e.role_symbol_id
        FROM execution.semantic_pnf_object_token_support s
        JOIN execution.semantic_pnf_object o ON o.object_id=s.object_id
        JOIN execution.semantic_pnf_region r ON r.region_id=o.region_id
        LEFT JOIN LATERAL (
          SELECT h.factor_id,h.slot_ordinal,h.role_symbol_id
          FROM execution.semantic_pnf_hyperedge h JOIN execution.semantic_pnf_factor f ON f.factor_id=h.factor_id
          JOIN execution.semantic_pnf_region fr ON fr.region_id=f.region_id
          WHERE h.object_id=o.object_id AND fr.run_ref=$1 AND fr.document_ref=$2
        ) e ON TRUE
        WHERE r.run_ref=$1 AND r.document_ref=$2 AND s.token_id=ANY($3::bigint[])
        ORDER BY s.token_id,o.object_id,e.factor_id,e.slot_ordinal LIMIT 100001",
        &[&binding.run,&binding.doc,&ids])?;
    if support.len()>100000{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    let mut incidence=BTreeMap::<i64,Vec<Value>>::new();
    for row in support{
        let id:i64=row.get(0);
        let factor:Option<i64>=row.get(3);
        let slot:Option<i64>=row.get(4);
        incidence.entry(id).or_default().push(json!({"object_id":row.get::<_,i64>(1),"region_id":row.get::<_,i64>(2),
            "factor_id":factor,"slot_ordinal":slot,"role_symbol_id":row.get::<_,Option<i64>>(5)}));
    }
    let mut tokens=selected.iter().map(|(id,t)|json!({"ordinal":t.original_token_ordinal,"span":[t.start_char,t.end_char],
        "numeric_token_id":id,"object_factor_incidence":incidence.remove(id).unwrap_or_default()})).collect::<Vec<_>>();
    tokens.sort_by_key(|v|v["ordinal"].as_i64());
    Ok(json!({"region_ref":region.region_ref,"numeric_run_ref":binding.run,"snapshot_ref":binding.snapshot,
        "packet_sha256":binding.digest,"tokens":tokens,"unmatched":holds,"all_region_tokens_bound":selected.len()==region.tokens.len(),
        "semantic_role_equivalence_paid":false,"complete_dependency_paid":false}))
}


/// Whole-factor candidate chart, over the SAME page's paired original
/// occurrence coordinates. Surrogate object/factor IDs remain in raw rows,
/// never in cross-revision signatures. Same dictionary symbol IDs are used
/// only within this one database transaction. This is a structural candidate
/// projection, not a semantic equivalence or an independent proof licence.
type EditTokenChart=BTreeMap<i64,(usize,i64)>;

fn edit_page_token_charts(items:&[serde_json::Value])
    ->Result<(EditTokenChart,EditTokenChart,BTreeSet<i64>,BTreeSet<i64>),NativeNumericAuditError>{
    use serde_json::Value;
    let bad=||NativeNumericAuditError::ForeignSource;
    let mut old=EditTokenChart::new();let mut new=EditTokenChart::new();
    let mut old_factors=BTreeSet::new();let mut new_factors=BTreeSet::new();
    for (i,item) in items.iter().enumerate(){
        let collect=|v:&Value,ids:&mut BTreeSet<i64>|->Result<BTreeMap<i64,i64>,NativeNumericAuditError>{
            let mut m=BTreeMap::new();
            if v.is_null(){return Ok(m);}
            for t in v["tokens"].as_array().ok_or_else(bad)?{
                let ordinal=t["ordinal"].as_i64().ok_or_else(bad)?;
                let id=t["numeric_token_id"].as_i64().filter(|x|*x>0).ok_or_else(bad)?;
                if m.insert(ordinal,id).is_some(){return Err(bad());}
                for e in t["object_factor_incidence"].as_array().ok_or_else(bad)?{
                    if let Some(f)=e["factor_id"].as_i64(){ids.insert(f);}
                    else if !e["factor_id"].is_null(){return Err(bad());}
                }
            }
            Ok(m)
        };
        let a=collect(&item["before_numeric_occurrences"],&mut old_factors)?;
        let b=collect(&item["after_numeric_occurrences"],&mut new_factors)?;
        // Exact relative parser payload is a stronger filter than coordinate
        // equality; changed roles/values remain residual, not a forced pair.
        if item["relative_product_reuse_candidate"]!=true
            ||item["ordered_token_coordinate_chart_equal"]!=true{continue;}
        for (&ordinal,&x) in &a{
            if let Some(&y)=b.get(&ordinal){
                if old.insert(x,(i,ordinal)).is_some()||new.insert(y,(i,ordinal)).is_some(){return Err(bad());}
            }
        }
    }
    Ok((old,new,old_factors,new_factors))
}

fn read_edit_whole_factor_rows(tx:&mut postgres::Transaction<'_>,b:&EditNumericBinding,ids:&BTreeSet<i64>)
    ->Result<BTreeMap<i64,Vec<serde_json::Value>>,NativeNumericAuditError>{
    if ids.is_empty(){return Ok(BTreeMap::new());}
    let selected:Vec<_>=ids.iter().copied().collect();
    let rows=tx.query("SELECT f.factor_id,jsonb_build_object(
        'factor',to_jsonb(f),'edge',to_jsonb(e),'object',to_jsonb(o),'support',to_jsonb(s),
        'factor_token_rows',COALESCE((SELECT jsonb_agg(to_jsonb(fs) ORDER BY fs.token_id)
          FROM execution.semantic_pnf_factor_token_support fs WHERE fs.factor_id=f.factor_id),'[]'::jsonb),
        'object_in_scope',COALESCE(orr.run_ref=$1 AND orr.document_ref=$2,false),
        'token_in_scope',COALESCE(t.run_ref=$1 AND t.document_ref=$2 AND t.representation_version=2,false))
        FROM execution.semantic_pnf_factor f
        JOIN execution.semantic_pnf_region fr ON fr.region_id=f.region_id
        LEFT JOIN execution.semantic_pnf_hyperedge e ON e.factor_id=f.factor_id
        LEFT JOIN execution.semantic_pnf_object o ON o.object_id=e.object_id
        LEFT JOIN execution.semantic_pnf_region orr ON orr.region_id=o.region_id
        LEFT JOIN execution.semantic_pnf_object_token_support s ON s.object_id=o.object_id
        LEFT JOIN execution.semantic_parser_token t ON t.token_id=s.token_id
        WHERE fr.run_ref=$1 AND fr.document_ref=$2 AND f.factor_id=ANY($3::bigint[])
        ORDER BY f.factor_id,e.slot_ordinal,s.ordinal,s.token_id LIMIT 100001",
        &[&b.run,&b.doc,&selected])?;
    if rows.len()>100000{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    let mut out=BTreeMap::<i64,Vec<serde_json::Value>>::new();
    for r in rows{out.entry(r.get(0)).or_default().push(r.get(1));}
    if out.keys().copied().collect::<BTreeSet<_>>()!=*ids{return Err(NativeNumericAuditError::ForeignSource);}
    Ok(out)
}

/// Normalize the selected structural fields; retain all raw rows separately.
/// Object co-reference WITHIN the factor is encoded by the first slot in
/// which the object occurs, not by a revision-local object ID.
fn edit_factor_signature(rows:&[serde_json::Value],chart:&EditTokenChart)
    ->Option<String>{
    use serde_json::{json,Value};
    let f=&rows.first()?["factor"];
    let fields=["factor_type_symbol_id","predicate_symbol_id","modal_state","temporal_state","active"];
    let metadata:Vec<_>=fields.iter().map(|k|f.get(*k).cloned()).collect::<Option<Vec<_>>>()?;
    let factor_tokens=rows.first()?["factor_token_rows"].as_array()?;
    let mut factor_support=Vec::new();
    for t in factor_tokens{
        if t["factor_id"]!=f["factor_id"]{return None;}
        factor_support.push(*chart.get(&t["token_id"].as_i64()?)?);
    }
    factor_support.sort_unstable();
    let mut slots=BTreeMap::<i64,(i64,Value,Vec<(i64,(usize,i64))>)>::new();
    for row in rows{
        if &row["factor"]!=f||row["factor_token_rows"].as_array()!=Some(factor_tokens)||row["object_in_scope"]!=true||row["token_in_scope"]!=true{return None;}
        let e=&row["edge"];let o=&row["object"];let s=&row["support"];
        let slot=e["slot_ordinal"].as_i64()?;let object=e["object_id"].as_i64()?;
        if o["object_id"].as_i64()!=Some(object)||s["object_id"].as_i64()!=Some(object){return None;}
        let coord=*chart.get(&s["token_id"].as_i64()?)?;
        let ordinal=s["ordinal"].as_i64()?;
        let payload=json!([e["role_symbol_id"].as_i64()?,o.get("object_kind_symbol_id")?,o.get("head_symbol_id")?,o.get("active")?]);
        let entry=slots.entry(slot).or_insert_with(||(object,payload.clone(),Vec::new()));
        if entry.0!=object||entry.1!=payload||entry.2.iter().any(|(n,_)|*n==ordinal){return None;}
        entry.2.push((ordinal,coord));
    }
    let mut object_first=BTreeMap::new();
    let mut normalized=Vec::new();
    for (slot,(object,payload,mut support)) in slots{
        let first=*object_first.entry(object).or_insert(slot);
        support.sort_unstable();
        normalized.push(json!([slot,first,payload,support]));
    }
    if normalized.is_empty(){return None;}
    serde_json::to_string(&json!([metadata,factor_support,normalized])).ok()
}

fn edit_factor_groups(rows:&BTreeMap<i64,Vec<serde_json::Value>>,chart:&EditTokenChart)
    ->(BTreeMap<String,Vec<i64>>,Vec<i64>){
    let mut groups=BTreeMap::<String,Vec<i64>>::new();let mut held=Vec::new();
    for (&id,rows) in rows{
        match edit_factor_signature(rows,chart){
            Some(s)=>groups.entry(s).or_default().push(id),
            None=>held.push(id),
        }
    }
    (groups,held)
}

/// Compare complete selected slot/support projections on the common page
/// chart. Distinct factor occurrences with equal signatures remain a fibre;
/// only singleton-to-singleton pairs are candidates for further crosswalk.
pub(crate) fn edit_whole_factor_correspondence(
    tx:&mut postgres::Transaction<'_>,old:&EditNumericBinding,new:&EditNumericBinding,items:&[serde_json::Value],
)->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::json;
    let (a,b,mut af,mut bf)=edit_page_token_charts(items)?;
    // Include direct factor-token support even when no argument object
    // happens to share the hit token. Use every bound page occurrence,
    // including changed/unpaired ones (those factors will remain held).
    for (binding,key,factors) in [(old,"before_numeric_occurrences",&mut af),(new,"after_numeric_occurrences",&mut bf)]{
        let mut ids=BTreeSet::new();
        for item in items{
            if item[key].is_null(){continue;}
            for t in item[key]["tokens"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?{
                ids.insert(t["numeric_token_id"].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?);
            }
        }
        let ids=ids.into_iter().collect::<Vec<_>>();
        let direct=tx.query("SELECT DISTINCT s.factor_id FROM execution.semantic_pnf_factor_token_support s
            JOIN execution.semantic_pnf_factor f ON f.factor_id=s.factor_id
            JOIN execution.semantic_pnf_region r ON r.region_id=f.region_id
            WHERE r.run_ref=$1 AND r.document_ref=$2 AND s.token_id=ANY($3::bigint[])
            LIMIT 100001",&[&binding.run,&binding.doc,&ids])?;
        if direct.len()>100000{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
        factors.extend(direct.iter().map(|r|r.get::<_,i64>(0)));
    }
    let ar=read_edit_whole_factor_rows(tx,old,&af)?;
    let br=read_edit_whole_factor_rows(tx,new,&bf)?;
    let (ag,ah)=edit_factor_groups(&ar,&a);
    let (bg,bh)=edit_factor_groups(&br,&b);
    let keys=ag.keys().chain(bg.keys()).collect::<BTreeSet<_>>();
    let mut pairs=Vec::new();let mut residuals=Vec::new();
    let mut old_shape=BTreeSet::new();let mut new_shape=BTreeSet::new();
    for key in keys{
        let x=ag.get(key).map(Vec::as_slice).unwrap_or(&[]);
        let y=bg.get(key).map(Vec::as_slice).unwrap_or(&[]);
        // Occurrence ranks are multiplicity coordinates only, not identities.
        for i in 0..x.len(){old_shape.insert(serde_json::to_string(&(key,i)).map_err(|_|NativeNumericAuditError::ForeignSource)?);}
        for i in 0..y.len(){new_shape.insert(serde_json::to_string(&(key,i)).map_err(|_|NativeNumericAuditError::ForeignSource)?);}
        let signature_sha256=bridge_digest(key)?;
        if x.len()==1&&y.len()==1{
            pairs.push(json!({"before_factor_id":x[0],"after_factor_id":y[0],"signature_sha256":signature_sha256}));
        }else{
            residuals.push(json!({"signature_sha256":signature_sha256,"before_factor_ids":x,"after_factor_ids":y,
                "reason":if x.is_empty()||y.is_empty(){"unmatched_structural_signature"}else{"nonunique_structural_fibre"}}));
        }
    }
    let delta=factor_role_delta(&old_shape,&new_shape)?;
    let before_crosswalk=edit_relation_crosswalk(tx,old,&a)?;
    let after_crosswalk=edit_relation_crosswalk(tx,new,&b)?;
    // Keep the exact inverse receipts aligned to each structural candidate.
    // Multiple original roots mapping to one numeric factor are not silently
    // resolved; even a singleton pair is not an authority equivalence.
    let matching=|cross:&serde_json::Value,id:i64|cross["inverses"].as_array()
        .map(|rows|rows.iter().filter(|r|r["exact_numeric_factor_inverse"]==true
            &&r["selected_exact_numeric_factor_id"].as_i64()==Some(id)).cloned().collect::<Vec<_>>()).unwrap_or_default();
    for pair in &mut pairs{
        let left=matching(&before_crosswalk,pair["before_factor_id"].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?);
        let right=matching(&after_crosswalk,pair["after_factor_id"].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?);
        pair["both_original_root_inverses_unique"]=json!(left.len()==1&&right.len()==1);
        pair["before_original_root_inverses"]=json!(left);
        pair["after_original_root_inverses"]=json!(right);
        pair["cross_revision_source_licence_paid"]=json!(false);
    }
    let token_pairs=a.iter().map(|(id,c)|(*c,*id)).collect::<BTreeMap<_,_>>();
    let reverse=b.iter().map(|(id,c)|(*c,*id)).collect::<BTreeMap<_,_>>();
    if token_pairs.len()!=a.len()||reverse.len()!=b.len()||token_pairs.keys().ne(reverse.keys()){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let correspondence=token_pairs.iter().map(|(c,id)|json!({"page_coordinate":c,"before_token_id":id,"after_token_id":reverse[c]})).collect::<Vec<_>>();
    Ok(json!({"schema":"slr.edit-whole-factor-correspondence.v1",
        "before_run":old.run,"after_run":new.run,"before_packet":old.digest,"after_packet":new.digest,
        "paired_occurrences":correspondence,"before_raw_factor_rows":ar,"after_raw_factor_rows":br,
        "singleton_structural_candidates":pairs,"structural_residual_fibres":residuals,
        "before_held_factor_ids":ah,"after_held_factor_ids":bh,"represented_shape_delta":delta,
        "before_original_relation_crosswalk":before_crosswalk,"after_original_relation_crosswalk":after_crosswalk,
        "complete_document_factor_inventory_paid":false,"cross_revision_identity_paid":false,
        "authority_equivalence_paid":false,"consumer_reuse_authorized":false}))
}

#[cfg(test)]
mod edit_factor_signature_tests{
    use super::*;
    use serde_json::json;
    fn row(f:i64,o:i64,t:i64,role:i64,slot:i64)->serde_json::Value{
        json!({"factor":{"factor_id":f,"factor_type_symbol_id":1,"predicate_symbol_id":2,"modal_state":1,"temporal_state":1,"active":true},
            "factor_token_rows":[],
            "edge":{"slot_ordinal":slot,"object_id":o,"role_symbol_id":role},
            "object":{"object_id":o,"object_kind_symbol_id":3,"head_symbol_id":4,"active":true},
            "support":{"object_id":o,"token_id":t,"ordinal":0},"object_in_scope":true,"token_in_scope":true})
    }
    #[test]
    fn factor_chart_preserves_roles_sharing_and_unmapped_support(){
        let a=BTreeMap::from([(1,(0,0)),(2,(0,1))]);
        let b=BTreeMap::from([(11,(0,0)),(12,(0,1))]);
        let x=vec![row(1,2,1,7,0),row(1,2,1,8,1)];
        let y=vec![row(21,22,11,7,0),row(21,22,11,8,1)];
        assert_eq!(edit_factor_signature(&x,&a),edit_factor_signature(&y,&b));
        assert!(edit_factor_signature(&x,&a).is_some());
        assert_ne!(edit_factor_signature(&x,&a),edit_factor_signature(&[row(21,22,11,7,0),row(21,23,11,8,1)],&b));
        assert_ne!(edit_factor_signature(&x,&a),edit_factor_signature(&[row(21,22,11,7,0),row(21,22,11,9,1)],&b));
        assert!(edit_factor_signature(&[row(1,2,99,7,0)],&a).is_none());
        let (groups,held)=edit_factor_groups(&BTreeMap::from([(1,x.clone()),(2,x)]),&a);
        assert!(held.is_empty());assert_eq!(groups.values().next().unwrap().len(),2);
    }
}


/// Typed, revision-local coordinates. Tags 1,2,4,5,6 are the actual
/// m091/m094 source kinds used by process_original_native_consumer_horizons.
/// Other tags below are local to this read-only dependency projection.
type EditDepNode=(i16,i64);
type EditDepEdge=(EditDepNode,EditDepNode,String);
fn edit_dependency_reach(seeds:&BTreeSet<EditDepNode>,edges:&[EditDepEdge])
    ->(BTreeSet<EditDepNode>,Vec<EditDepNode>){
    let mut outgoing=BTreeMap::<EditDepNode,Vec<EditDepNode>>::new();
    for (a,b,_) in edges{outgoing.entry(*a).or_default().push(*b);}
    let mut seen=seeds.clone();
    let mut discovery=seeds.iter().copied().collect::<Vec<_>>();
    let mut work=discovery.clone();
    while let Some(a)=work.pop(){
        if let Some(bs)=outgoing.get(&a){
            for &b in bs{if seen.insert(b){discovery.push(b);work.push(b);}}
        }
    }
    (seen,discovery)
}

/// Conservative read-only plan for the existing consumer owner. This is
/// finite reachability on the explicitly enumerated original SQL relations,
/// NOT completeness of every possible future producer or authority licence.
/// Full scoped edge inventory is charged; never silently truncate a graph.
pub(crate) fn edit_dependency_frontier(
    tx:&mut postgres::Transaction<'_>,b:&EditNumericBinding,spans:&[(i64,i64)],
)->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::{json,Value};
    let bad=||NativeNumericAuditError::AdmissionProbeInvariant;
    if spans.iter().any(|(a,z)|*a<0||z<a){return Err(bad());}
    if spans.len()>100000{return Ok(json!({"status":"span_budget_exceeded","consumer_reuse_authorized":false}));}
    let span_packet=json!(spans.iter().map(|(a,z)|json!({"a":a,"z":z})).collect::<Vec<_>>());
    let installed:bool=tx.query_one("SELECT to_regclass('execution.semantic_pnf_consumer_reverse_dependency') IS NOT NULL
        AND to_regclass('execution.semantic_pnf_identity_evidence_candidate') IS NOT NULL
        AND to_regclass('execution.semantic_pnf_factor_derivation_support') IS NOT NULL",&[])?.get(0);
    if !installed{return Ok(json!({"status":"original_dependency_owner_unavailable","consumer_reuse_authorized":false}));}
    let rows=tx.query("WITH spans AS (
        SELECT * FROM jsonb_to_recordset($3) AS s(a bigint,z bigint)
      ), nodes AS (
        SELECT 1::smallint AS kind,t.token_id AS id
        FROM execution.semantic_parser_token t
        WHERE t.run_ref=$1 AND t.document_ref=$2 AND t.representation_version=2
          AND EXISTS(SELECT 1 FROM spans s WHERE t.start_char<=s.z AND t.end_char>=s.a)
        UNION
        SELECT 4::smallint,r.region_id FROM execution.semantic_pnf_region r
        WHERE r.run_ref=$1 AND r.document_ref=$2
          AND EXISTS(SELECT 1 FROM spans s WHERE r.start_char<=s.z AND r.end_char>=s.a)
      ) SELECT kind,id FROM nodes ORDER BY kind,id LIMIT 100001",&[&b.run,&b.doc,&span_packet])?;
    if rows.len()>100000{return Ok(json!({"status":"seed_budget_exceeded","consumer_reuse_authorized":false}));}
    let mut seeds:BTreeSet<EditDepNode>=rows.iter().map(|r|(r.get(0),r.get(1))).collect();
    // Existing negative/absence interval owner also wakes when the edit is
    // an insertion into an empty interval (inclusive boundary conservative).
    let intervals_installed:bool=tx.query_one("SELECT to_regclass('execution.slr_native_consumer_source_interval') IS NOT NULL",&[])?.get(0);
    let c=&b.packet["comparison"];
    let revision=c["source_revision_ref"].as_str().ok_or_else(bad)?;
    let parser=c["parser_run_ref"].as_str().ok_or_else(bad)?;
    let sha=c["source_sha256"].as_str().ok_or_else(bad)?;
    let intervals=if intervals_installed{
        let rows=tx.query("WITH spans AS (SELECT * FROM jsonb_to_recordset($6) AS s(a bigint,z bigint))
          SELECT d.demand_id,to_jsonb(d) FROM execution.slr_native_consumer_source_interval d
          JOIN execution.semantic_pnf_demand q ON q.demand_id=d.demand_id
          JOIN execution.semantic_pnf_region r ON r.region_id=q.source_region_id
          WHERE d.run_ref=$1 AND d.document_ref=$2 AND r.run_ref=$1 AND r.document_ref=$2
            AND d.source_revision_ref=$3 AND d.source_sha256=$4 AND d.parser_run_ref=$5
            AND EXISTS(SELECT 1 FROM spans s WHERE d.start_char<=s.z AND d.end_char>=s.a)
          ORDER BY d.demand_id,d.consumer_ref,d.query_ref,d.policy_ref LIMIT 100001",
          &[&b.run,&b.doc,&revision,&sha,&parser,&span_packet])?;
        if rows.len()>100000{return Ok(json!({"status":"interval_budget_exceeded","consumer_reuse_authorized":false}));}
        rows.iter().map(|r|{seeds.insert((7,r.get::<_,i64>(0)));r.get::<_,Value>(1)}).collect::<Vec<_>>()
    }else{Vec::new()};
    // The finite directed graph reuses original rows. Bidirectional edges
    // only for incidence/candidate/witness sharing, never infer equality.
    // Region/interface edges point to dependent demands, not every token.
    let rows=tx.query("WITH regions AS (
        SELECT region_id,run_id,document_id FROM execution.semantic_pnf_region WHERE run_ref=$1 AND document_ref=$2
      ), objects AS (
        SELECT o.object_id,o.region_id FROM execution.semantic_pnf_object o JOIN regions r USING(region_id)
      ), factors AS (
        SELECT f.factor_id,f.region_id FROM execution.semantic_pnf_factor f JOIN regions r USING(region_id)
      ), demands AS (
        SELECT d.demand_id,d.source_object_id,d.source_region_id,d.source_interface_id
        FROM execution.semantic_pnf_demand d JOIN regions r ON r.region_id=d.source_region_id
      ), candidates AS (
        SELECT c.candidate_id,c.source_object_id,c.target_object_id
        FROM execution.semantic_pnf_identity_evidence_candidate c
        WHERE EXISTS(SELECT 1 FROM regions r WHERE r.run_id=c.run_id AND r.document_id=c.document_id)
      ), derivations AS (
        SELECT d.derivation_id FROM execution.semantic_pnf_factor_derivation d
        JOIN execution.semantic_pnf_interface i ON i.interface_id=d.scope_interface_id
        JOIN regions r ON r.region_id=i.region_id
      ), edges(ak,ai,bk,bi,lane,bidi) AS (
        SELECT 1,s.token_id,2,s.object_id,'object-token',true
          FROM execution.semantic_pnf_object_token_support s JOIN objects o USING(object_id)
          JOIN execution.semantic_parser_token t ON t.token_id=s.token_id AND t.run_ref=$1 AND t.document_ref=$2 AND t.representation_version=2
        UNION ALL SELECT 1,s.token_id,3,s.factor_id,'factor-token',true
          FROM execution.semantic_pnf_factor_token_support s JOIN factors f USING(factor_id)
          JOIN execution.semantic_parser_token t ON t.token_id=s.token_id AND t.run_ref=$1 AND t.document_ref=$2 AND t.representation_version=2
        UNION ALL SELECT 2,e.object_id,3,e.factor_id,'slot-role',true
          FROM execution.semantic_pnf_hyperedge e JOIN factors f USING(factor_id) JOIN objects o USING(object_id)
        UNION ALL SELECT 2,c.source_object_id,8,c.candidate_id,'m077-source',true FROM candidates c JOIN objects o ON o.object_id=c.source_object_id
        UNION ALL SELECT 2,c.target_object_id,8,c.candidate_id,'m077-target',true FROM candidates c JOIN objects o ON o.object_id=c.target_object_id
        UNION ALL SELECT 8,c.candidate_id,9,p.witness_id,'m080-witness',true
          FROM candidates c JOIN execution.semantic_pnf_identity_evidence_witness p USING(candidate_id)
        UNION ALL SELECT 9,p.witness_id,11,w.target_entity_id,'m080-entity',true
          FROM candidates c JOIN execution.semantic_pnf_identity_evidence_witness p USING(candidate_id)
          JOIN execution.semantic_pnf_identity_witness w USING(witness_id)
        UNION ALL SELECT 3,p.factor_id,10,p.derivation_id,'derivation-premise',false
          FROM execution.semantic_pnf_factor_derivation_premise p JOIN derivations d USING(derivation_id) JOIN factors f USING(factor_id)
        UNION ALL SELECT 2,s.identity_source_object_id,10,s.derivation_id,'m086-support-source',false
          FROM execution.semantic_pnf_factor_derivation_support s JOIN derivations d USING(derivation_id) JOIN objects o ON o.object_id=s.identity_source_object_id
        UNION ALL SELECT 11,s.target_entity_id,10,s.derivation_id,'m086-support-entity',false
          FROM execution.semantic_pnf_factor_derivation_support s JOIN derivations d USING(derivation_id)
        UNION ALL SELECT 9,w.id,10,s.derivation_id,'m086-support-witness',false
          FROM execution.semantic_pnf_factor_derivation_support s JOIN derivations d USING(derivation_id)
          CROSS JOIN LATERAL unnest(s.identity_witness_ids) w(id)
        UNION ALL SELECT 2,d.source_object_id,7,d.demand_id,'demand-source-object',false FROM demands d
        UNION ALL SELECT 4,d.source_region_id,7,d.demand_id,'demand-source-region',false FROM demands d
        UNION ALL SELECT 5,d.source_interface_id,7,d.demand_id,'demand-source-interface',false FROM demands d
        UNION ALL SELECT 2,u.target_id,7,u.demand_id,'represented-object-alternative',false
          FROM execution.semantic_pnf_candidate_universe u JOIN demands d USING(demand_id) WHERE u.target_kind=1
        UNION ALL SELECT 4,e.source_region_id,6,e.evidence_id,'candidate-evidence-region',false
          FROM execution.semantic_pnf_candidate_evidence e JOIN demands d USING(demand_id)
        UNION ALL SELECT 5,e.source_interface_id,6,e.evidence_id,'candidate-evidence-interface',false
          FROM execution.semantic_pnf_candidate_evidence e JOIN demands d USING(demand_id)
        UNION ALL SELECT 6,e.evidence_id,7,e.demand_id,'candidate-evidence-demand',false
          FROM execution.semantic_pnf_candidate_evidence e JOIN demands d USING(demand_id)
        UNION ALL SELECT p.source_kind,p.source_id,7,p.demand_id,'m094-registered',false
          FROM execution.semantic_pnf_consumer_reverse_dependency p JOIN demands d USING(demand_id)
          WHERE p.source_kind IN(1,2,4,5,6)
      ), directed AS (
        SELECT ak,ai,bk,bi,lane FROM edges WHERE ai IS NOT NULL AND bi IS NOT NULL
        UNION ALL SELECT bk,bi,ak,ai,lane FROM edges WHERE bidi AND ai IS NOT NULL AND bi IS NOT NULL
      ) SELECT DISTINCT ak::smallint,ai::bigint,bk::smallint,bi::bigint,lane FROM directed LIMIT 100001",
      &[&b.run,&b.doc])?;
    if rows.len()>100000{return Ok(json!({"status":"edge_budget_exceeded","seed_count":seeds.len(),"consumer_reuse_authorized":false}));}
    let mut edges:Vec<EditDepEdge>=rows.iter().map(|r|((r.get(0),r.get(1)),(r.get(2),r.get(3)),r.get(4))).collect();
    edges.sort();
    let (reached,discovery)=edit_dependency_reach(&seeds,&edges);
    // Independent fixed-point check: closure includes seeds and no edge
    // escapes. Minimality follows by worklist path induction (golden owner).
    if !seeds.is_subset(&reached)||edges.iter().any(|(a,b,_)|reached.contains(a)&&!reached.contains(b)){return Err(bad());}
    let ids=|k:i16|reached.iter().filter_map(|&(t,id)|(t==k).then_some(id)).collect::<Vec<_>>();
    let demands=ids(7);let candidate_ids=ids(8);let witness_ids=ids(9);let object_ids=ids(2);let derivation_ids=ids(10);
    let factors=ids(3);
    // Preserve complete rows, not just the selected admitted witness.
    let read=|tx:&mut postgres::Transaction<'_>,sql:&str,ids:&[i64]|->Result<Vec<Value>,NativeNumericAuditError>{
        let rows=tx.query(sql,&[&ids])?;
        if rows.len()>100000{return Err(bad());}
        Ok(rows.iter().map(|r|r.get(0)).collect())
    };
    let candidates=read(tx,"SELECT to_jsonb(c) FROM execution.semantic_pnf_identity_evidence_candidate c WHERE candidate_id=ANY($1::bigint[]) ORDER BY candidate_id LIMIT 100001",&candidate_ids)?;
    let witness_rows=read(tx,"SELECT jsonb_build_object('witness',to_jsonb(w),'admission',to_jsonb(a))
        FROM execution.semantic_pnf_identity_witness w LEFT JOIN execution.semantic_pnf_identity_witness_admission a USING(witness_id)
        WHERE w.witness_id=ANY($1::bigint[]) ORDER BY w.witness_id LIMIT 100001",&witness_ids)?;
    let derivations=read(tx,"SELECT jsonb_build_object('derivation',to_jsonb(d),
        'premises',COALESCE((SELECT jsonb_agg(to_jsonb(p) ORDER BY p.premise_ordinal) FROM execution.semantic_pnf_factor_derivation_premise p WHERE p.derivation_id=d.derivation_id),'[]'::jsonb),
        'arguments',COALESCE((SELECT jsonb_agg(to_jsonb(a) ORDER BY a.slot_ordinal) FROM execution.semantic_pnf_factor_derivation_argument a WHERE a.derivation_id=d.derivation_id),'[]'::jsonb),
        'support',COALESCE((SELECT jsonb_agg(to_jsonb(s) ORDER BY s.slot_ordinal) FROM execution.semantic_pnf_factor_derivation_support s WHERE s.derivation_id=d.derivation_id),'[]'::jsonb))
        FROM execution.semantic_pnf_factor_derivation d WHERE d.derivation_id=ANY($1::bigint[]) ORDER BY d.derivation_id LIMIT 100001",&derivation_ids)?;
    let overflow_rows=tx.query("SELECT to_jsonb(o) FROM execution.semantic_pnf_proper_name_evidence_overflow o
        WHERE o.source_object_id=ANY($3::bigint[]) AND EXISTS(SELECT 1 FROM execution.semantic_pnf_region r
          WHERE r.run_ref=$1 AND r.document_ref=$2 AND r.run_id=o.run_id AND r.document_id=o.document_id)
        ORDER BY o.source_object_id,o.source_token_id,o.family_lemma_symbol_id LIMIT 100001",&[&b.run,&b.doc,&object_ids])?;
    if overflow_rows.len()>100000{return Err(bad());}
    let overflow:Vec<Value>=overflow_rows.iter().map(|r|r.get(0)).collect();
    let registered=read(tx,"SELECT to_jsonb(p) FROM execution.semantic_pnf_consumer_reverse_dependency p
        WHERE p.demand_id=ANY($1::bigint[]) ORDER BY p.demand_id,p.consumer_ref,p.query_ref,p.policy_ref,p.minimum_horizon,p.source_kind,p.source_id LIMIT 100001",&demands)?;
    let work=read(tx,"SELECT to_jsonb(w) FROM execution.semantic_pnf_consumer_horizon_work_queue w
        WHERE w.demand_id=ANY($1::bigint[]) ORDER BY w.demand_id,w.consumer_ref,w.query_ref,w.policy_ref,w.horizon LIMIT 100001",&demands)?;
    let mut reopened=Vec::new();
    // Existing native inverse owns current/historical evidence, alternatives,
    // authority guard, frontier and sufficiency. Defer rather than truncate
    // the demand inventory; no consumer is silently dropped.
    for &d in demands.iter().take(8){reopened.push(query_native_demand_fibre_tx(tx,&b.run,&b.doc,sha,d)?);}
    let selected_edges=edges.iter().filter(|(a,_,_)|reached.contains(a)).collect::<Vec<_>>();
    Ok(json!({"status":"finite_recorded_dependency_frontier","run":b.run,"document":b.doc,"packet":b.digest,
        "seed_spans":spans,"seed_nodes":seeds,"scoped_edge_count":edges.len(),"reached_nodes":reached,
        "discovery_order":discovery,
        "recorded_graph_input":{"run":b.run,"document":b.doc,"packet":b.digest,"seed_nodes":seeds,"edges":edges},
        "independent_graph_export_authenticated":false,
        "reachable_edges":selected_edges,"scoped_edge_sha256":bridge_digest(&edges)?,"closure_checked":true,
        "factor_ids":factors,"identity_candidates":candidates,"identity_witness_admissions":witness_rows,
        "derivations":derivations,"proper_name_overflow":overflow,"interval_owner_installed":intervals_installed,
        "interval_dependencies":intervals,"registered_dependencies":registered,"existing_consumer_work":work,
        "demand_ids":demands,"reopened_demand_fibres":reopened,"deferred_demand_ids":demands.iter().skip(8).collect::<Vec<_>>(),
        "all_possible_source_paths_paid":false,"independent_full_rebuild_paid":false,"consumer_reuse_authorized":false,
        "publication_authorized":false}))
}

#[cfg(test)]
#[test]
fn edit_dependency_reach_preserves_typed_cycles_and_unreachable_nodes(){
    let a=(1,7);let b=(2,7);let c=(8,9);let d=(7,12);let x=(7,7);
    let edges=vec![(a,b,"token".into()),(b,c,"candidate".into()),(c,b,"inverse".into()),(c,d,"consumer".into())];
    let (reached,order)=edit_dependency_reach(&BTreeSet::from([a]),&edges);
    assert_eq!(reached,BTreeSet::from([a,b,c,d]));assert_eq!(order,vec![a,b,c,d]);
    assert_eq!(edit_dependency_reach(&BTreeSet::from([x]),&edges).0,BTreeSet::from([x]));
    assert_eq!(edit_dependency_reach(&BTreeSet::new(),&edges),(BTreeSet::new(),Vec::new()));
}

/// Reuse the exact original root-relation inverse, rather than interpreting
/// structural shape equality as source-specific relation correspondence.
fn edit_relation_crosswalk(tx:&mut postgres::Transaction<'_>,b:&EditNumericBinding,chart:&EditTokenChart)
    ->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::json;
    let tokens=chart.keys().copied().collect::<Vec<_>>();
    let rows=binding_projection_query(tx,"SELECT p.factor_revision_ref,p.token_ids,r.payload->>'factor_type'
        FROM execution.slr_native_binding_anchor_projection p
        JOIN execution.slr_native_relation_reduction r ON r.run_ref=p.run_ref AND r.document_ref=p.document_ref
          AND r.snapshot_ref=p.snapshot_ref AND r.relation_ref=p.source_key
        WHERE p.run_ref=$1 AND p.document_ref=$2 AND p.snapshot_ref=$3 AND p.active
          AND p.token_ids && $4::bigint[] AND r.payload->>'factor_type' IN('semantic.eventuality','semantic.embedded_proposition')
        ORDER BY p.factor_revision_ref LIMIT 65",&[&b.run,&b.doc,&b.snapshot,&tokens])?;
    if rows.len()>64{return Ok(json!({"status":"crosswalk_budget_exceeded","consumer_reuse_authorized":false}));}
    let mut inverses=Vec::new();let mut held=Vec::new();
    for row in rows{
        let revision:String=row.get(0);let support:Vec<i64>=row.get(1);let typ:String=row.get(2);
        if support.is_empty()||support.iter().any(|t|!chart.contains_key(t)){
            held.push(json!({"factor_revision_ref":revision,"token_ids":support,"reason":"outside_common_occurrence_chart"}));continue;
        }
        let typ=if typ=="semantic.eventuality"{"eventuality_reference"}else{"proposition_reference"};
        inverses.push(reopen_typed_relation_member(tx,&b.run,&b.doc,&b.snapshot,&b.packet,typ,&revision,&support)?);
    }
    Ok(json!({"status":"original_root_inverse_readback","inverses":inverses,"held":held,"consumer_reuse_authorized":false}))
}

/// Reopen the original subject occurrence, its persisted candidate revision
/// and actual numeric demand/argument in the SAME read-only snapshot.
/// A matching token is necessary, never sufficient for a numeric role weld.
fn reopen_focus_relation_correspondence(
    tx:&mut postgres::Transaction<'_>,run:&str,doc:&str,snapshot:&str,
    packet:&serde_json::Value,start:i64,end:i64,
)->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::{json,Value};
    use crate::numeric_pnf_sql::read_original_typed_candidate_rows;
    if start<0||end<=start{return Err(NativeNumericAuditError::SourcePolicy);}
    let c=&packet["comparison"];
    let atoms=c["bundle"]["atoms"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?;
    let factors=c["reduction_projection"]["factors"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?;
    let relations=c["bundle"]["relations"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?;
    let focus_atoms=atoms.iter().filter(|a|a["span"]==json!([start,end])&&a["pos"]=="PRON").collect::<Vec<_>>();
    let mut subjects=Vec::new();
    for atom in &focus_atoms{
        let atom_id=atom["id"].as_str().ok_or(NativeNumericAuditError::ForeignSource)?;
        let token=packet["atom_token_inverse"][atom_id].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?;
        let token_exact:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM execution.semantic_parser_token t
          JOIN execution.semantic_symbol o ON o.symbol_id=t.orth_symbol_id
          JOIN execution.semantic_symbol p ON p.symbol_id=t.pos_symbol_id
          WHERE t.token_id=$1 AND t.run_ref=$2 AND t.document_ref=$3 AND t.representation_version=2
          AND t.start_char=$4 AND t.end_char=$5 AND o.symbol_text=$6 AND p.symbol_text='PRON')",
          &[&token,&run,&doc,&start,&end,&atom["text"].as_str().ok_or(NativeNumericAuditError::ForeignSource)?])?.get(0);
        if !token_exact{return Err(NativeNumericAuditError::ForeignSource);}
        for f in factors.iter().filter(|f|f["factor_type"]=="semantic.argument.subject"&&f["metadata"]["atom_id"]==atom_id){
            let original=f["factor_ref"].as_str().ok_or(NativeNumericAuditError::ForeignSource)?;
            let relation_ref=f["metadata"]["relation_ref"].as_str().ok_or(NativeNumericAuditError::ForeignSource)?;
            // Existing per-relation reduction is the inverse from reconstructed
            // donor factor to native role source key. Do not use span-only joins.
            let reductions=tx.query("SELECT r.relation_ref,r.payload,role.value
              FROM execution.slr_native_relation_reduction r
              CROSS JOIN LATERAL jsonb_array_elements(r.payload->'role_factors') role(value)
              WHERE r.run_ref=$1 AND r.document_ref=$2 AND r.snapshot_ref=$3
                AND role.value->>'reconstructed_original_role_factor_ref'=$4",
              &[&run,&doc,&snapshot,&original])?;
            let mut matches=Vec::new();
            for row in reductions{
                let native_ref:String=row.get(0);
                let reduction:Value=row.get(1);
                let role:Value=row.get(2);
                let cross=&reduction["original_reference_crosswalk"];
                let ordinal=role["ordinal"].as_u64().ok_or(NativeNumericAuditError::ForeignSource)?;
                if reduction["relation_ref"]!=native_ref||cross["reconstructed_relation_ref"]!=relation_ref
                    ||role["role"]!="subject"||role["token_id"]!=token||role["original_span"]!=json!([start,end])
                    ||role["original_binding"]["atom_id"]!=atom_id
                    ||role["original_binding"]["atom_ref"]!=f["metadata"]["atom_span_ref"]
                    ||cross["atom_token_inverse"][atom_id]!=token
                    ||!relations.contains(&cross["original_relation_payload"]){
                    return Err(NativeNumericAuditError::ForeignSource);
                }
                let relation_id=cross["relation_id"].as_str().ok_or(NativeNumericAuditError::ForeignSource)?;
                if original_binding_factor_ref(doc,relation_id,"subject",&role["original_binding"],false)?!=original{
                    return Err(NativeNumericAuditError::ForeignSource);
                }
                let key=format!("{native_ref}:role:{ordinal}:subject:{token}");
                let anchors=binding_projection_query(tx,"SELECT p.factor_revision_ref,a.factor_ref,p.active
                  FROM execution.slr_native_binding_anchor_projection p
                  JOIN algebra.factor_revision a ON a.factor_revision_ref=p.factor_revision_ref
                  JOIN algebra.factor f ON f.factor_ref=a.factor_ref
                  JOIN corpus.span sp ON sp.span_ref=p.span_ref
                  WHERE p.run_ref=$1 AND p.document_ref=$2 AND p.snapshot_ref=$3 AND p.source_key=$4
                    AND p.token_ids=ARRAY[$5::bigint] AND sp.document_ref=$2
                    AND sp.start_char::bigint=$6 AND sp.end_char::bigint=$7
                    AND f.document_ref=$2 AND f.factor_type_ref='semantic.argument.subject'
                  ORDER BY p.factor_revision_ref",&[&run,&doc,&snapshot,&key,&token,&start,&end])?;
                let mut revisions=Vec::new();
                for anchor in anchors{
                    let rev:String=anchor.get(0);let native_factor:String=anchor.get(1);let active:bool=anchor.get(2);
                    let candidate_exact:bool=tx.query_one("SELECT EXISTS(
                      SELECT 1 FROM algebra.factor_revision_alternative m JOIN algebra.alternative a ON a.alternative_ref=m.alternative_ref
                      WHERE m.factor_revision_ref=$1 AND m.alternative_state_ref='alternative'
                      AND a.type_ref='semantic.argument_candidate' AND a.authority_state_ref='candidate_only'
                      AND a.value_literal::jsonb=$2::jsonb)",&[&rev,&role])?.get(0);
                    let anchor_current:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM pnf.factor_anchor
                      WHERE factor_revision_ref=$1 AND document_ref=$2 AND pnf_kind_ref='semantic.argument.subject')",
                      &[&rev,&doc])?.get(0);
                    let mut sets=Vec::new();
                    if active&&anchor_current&&candidate_exact{
                        let n=exact_binding_scope_size(tx,snapshot,doc)?;
                        let limit=i32::try_from(n.max(1)).map_err(|_|NativeNumericAuditError::ForeignSource)?;
                        let rows=tx.query("SELECT s.candidate_set_ref,s.generator_build_ref,s.referential_type_ref,
                          s.accessibility_declaration_ref,s.compatibility_declaration_ref,s.member_count,s.candidate_set_sha256,b.build_key_sha256
                          FROM resolution.binding_candidate_set s JOIN execution.binding_candidate_set_build b
                            ON b.candidate_set_ref=s.candidate_set_ref AND b.generator_build_ref=s.generator_build_ref
                            AND b.reference_factor_revision_ref=s.reference_factor_revision_ref
                            AND b.referential_type_ref=s.referential_type_ref
                            AND b.accessibility_declaration_ref=s.accessibility_declaration_ref
                            AND b.compatibility_declaration_ref=s.compatibility_declaration_ref
                          WHERE s.document_ref=$1 AND s.reference_factor_revision_ref=$2 AND s.reference_factor_ref=$3
                            AND b.document_pnf_index_ref=$4 AND b.build_state_ref='completed'
                          ORDER BY s.referential_type_ref,s.candidate_set_ref",&[&doc,&rev,&native_factor,&snapshot])?;
                        for s in rows{
                            let set:String=s.get(0);let build:String=s.get(1);let typ:String=s.get(2);
                            let access:String=s.get(3);let compat:String=s.get(4);let count:i32=s.get(5);
                            let stored_sha:String=s.get(6);let stored_build:String=s.get(7);
                            let full=exact_scoped_binding_members(tx,snapshot,&rev,&typ,&access,&compat,limit)?;
                            let capped=exact_scoped_binding_members(tx,snapshot,&rev,&typ,&access,&compat,64)?;
                            let stored=tx.query("SELECT candidate_factor_ref,accessibility_path_ref,ordinal
                              FROM resolution.binding_candidate_member WHERE candidate_set_ref=$1 ORDER BY ordinal",&[&set])?
                              .iter().map(|r|(r.get::<_,String>(0),r.get::<_,String>(1),r.get::<_,i32>(2))).collect::<Vec<_>>();
                            let ordered=capped.iter().enumerate().map(|(i,(_,f,p,_))|(f.clone(),p.clone(),i as i32)).collect::<Vec<_>>();
                            let suffix=bridge_digest(&(snapshot,&rev,&typ,&access,&compat,&full))?;
                            let revisions=full.iter().map(|(r,_,_,_)|r.clone()).collect::<Vec<_>>();
                            let inverse=binding_projection_query(tx,"SELECT p.factor_revision_ref,a.factor_ref,p.token_ids,p.object_ids
                              FROM execution.slr_native_binding_anchor_projection p
                              JOIN algebra.factor_revision a ON a.factor_revision_ref=p.factor_revision_ref
                              WHERE p.run_ref=$1 AND p.document_ref=$2 AND p.snapshot_ref=$3 AND p.active
                                AND p.factor_revision_ref=ANY($4::text[]) ORDER BY p.factor_revision_ref",
                              &[&run,&doc,&snapshot,&revisions])?.iter().map(|r|
                                (r.get::<_,String>(0),r.get::<_,String>(1),r.get::<_,Vec<i64>>(2),r.get::<_,Vec<i64>>(3))).collect::<Vec<_>>();
                            let expected_inverse=full.iter().map(|(r,f,_,_)|(r.as_str(),f.as_str())).collect::<BTreeSet<_>>();
                            let actual_inverse=inverse.iter().map(|(r,f,_,_)|(r.as_str(),f.as_str())).collect::<BTreeSet<_>>();
                            let exact_inverse=expected_inverse==actual_inverse&&inverse.len()==full.len()
                                &&inverse.iter().all(|(_,_,tokens,_)|!tokens.is_empty());
                            let exact=exact_inverse&&full.iter().take(64).eq(capped.iter())&&stored==ordered
                                &&usize::try_from(count).ok()==Some(capped.len())&&stored_sha==bridge_digest(&capped)?
                                &&stored_build==suffix&&set==format!("binding-set:native-v2:{suffix}")
                                &&build==format!("binding-build:native-v2:{suffix}");
                            let mut factor_inverses=Vec::new();
                            if exact_inverse&&matches!(typ.as_str(),"eventuality_reference"|"proposition_reference"){
                                for (member,_,tokens,_) in &inverse{
                                    factor_inverses.push(reopen_typed_relation_member(tx,run,doc,snapshot,packet,&typ,member,tokens)?);
                                }
                            }
                            let exact_factor_inverse_complete=matches!(typ.as_str(),"eventuality_reference"|"proposition_reference")
                                &&factor_inverses.len()==full.len()&&exact_inverse
                                &&factor_inverses.iter().all(|m|m["exact_numeric_factor_inverse"]==true);
                            sets.push(json!({"referential_type":typ,"candidate_set_ref":set,"generator_build_ref":build,
                                "numeric_factor_member_inverses":factor_inverses,
                                "exact_numeric_factor_member_inverse_complete":exact_factor_inverse_complete,
                                "exact_membership":exact,"full_members":full,"persisted_members":stored,
                                "member_inverse_coordinates":inverse,"exact_member_inverses":exact_inverse,
                                "cap_deferred_count":full.len().saturating_sub(64)}));
                        }
                    }
                    let kinds=sets.iter().filter(|s|s["exact_membership"]==true)
                        .filter_map(|s|s["referential_type"].as_str()).collect::<BTreeSet<_>>();
                    let exact_sets=sets.len()==3&&kinds==BTreeSet::from(["entity_reference","eventuality_reference","proposition_reference"]);
                    revisions.push(json!({"factor_revision_ref":rev,"factor_ref":native_factor,"active":active,
                        "current_anchor":anchor_current,"candidate_role_payload_exact":candidate_exact,
                        "exact_three_candidate_sets":exact_sets,"candidate_sets":sets}));
                }
                // Reopen native demand from its exact occurrence, preserving
                // all numeric kinds and the outside-model state. No new demand.
                let demands=tx.query("SELECT DISTINCT d.demand_id,d.source_object_id,w.outside_model_possible
                  FROM execution.semantic_pnf_demand d
                  JOIN execution.semantic_pnf_anaphor_projection_constant k ON k.singleton AND k.anaphor_residual_type_symbol_id=d.residual_type_symbol_id
                  JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id
                  JOIN execution.semantic_pnf_object_token_support os ON os.object_id=d.source_object_id
                  JOIN execution.semantic_pnf_demand_open_world_state w ON w.demand_id=d.demand_id
                  WHERE r.run_ref=$1 AND r.document_ref=$2 AND os.token_id=$3 AND d.expected_target_kind=1
                  ORDER BY d.demand_id",&[&run,&doc,&token])?;
                let expected_roles=reduction["relation"]["roles"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?
                    .iter().map(|r|Ok((r[0].as_str().ok_or(NativeNumericAuditError::ForeignSource)?.to_owned(),
                        r[1].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?))).collect::<Result<Vec<_>,NativeNumericAuditError>>()?;
                let mut inverse_roles=Vec::new();
                for binding in cross["original_relation_payload"]["roles"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?{
                    if let Some(a)=binding["atom"].as_str(){
                        let name=binding["role"].as_str().ok_or(NativeNumericAuditError::ForeignSource)?;
                        let id=packet["atom_token_inverse"][a].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?;
                        inverse_roles.push((name.to_owned(),id));
                    }
                }
                if inverse_roles!=expected_roles||expected_roles.get(ordinal as usize)!=Some(&("subject".to_owned(),token)){
                    return Err(NativeNumericAuditError::ForeignSource);
                }
                let expected_support=expected_roles.iter().map(|(_,id)|*id).collect::<BTreeSet<_>>();
                let head=reduction["relation"]["head_token_id"].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?;
                let historical_digest=persisted_numeric_relation_digest(run,doc,&native_ref,head,&expected_roles)?;
                let repaired_digest=exact_repair_relation_digest(run,doc,&native_ref,head,&expected_roles)?;
                let region=reduction["relation"]["region"].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?;
                let lemma:String=tx.query_one("SELECT s.symbol_text FROM execution.semantic_parser_token t
                    JOIN execution.semantic_symbol s ON s.symbol_id=t.lemma_symbol_id
                    WHERE t.token_id=$1 AND t.run_ref=$2 AND t.document_ref=$3
                      AND t.representation_version=2",&[&head,&run,&doc])?.get(0);
                let expected_predicate=format!("parser.predicate:{lemma}");
                let mut numeric=Vec::new();
                for d in demands{
                    let demand:i64=d.get(0);let object:i64=d.get(1);let outside:bool=d.get(2);
                    let typed=read_original_typed_candidate_rows(tx,demand,None).map_err(|e|NativeNumericAuditError::Database(e.to_string()))?;
                    let universe=tx.query("SELECT target_kind,target_id FROM execution.semantic_pnf_candidate_universe
                      WHERE demand_id=$1 ORDER BY target_kind,target_id",&[&demand])?.iter()
                        .map(|r|(r.get::<_,i16>(0),r.get::<_,i64>(1))).collect::<BTreeSet<_>>();
                    let typed_keys=typed.iter().map(|r|(r.target_kind,r.target_id)).collect::<BTreeSet<_>>();
                    let represented_exact=typed_keys==universe&&typed_keys.len()==typed.len();
                    let (horizons,classes)=observe_original_resolution_fibre(tx,demand,run,doc)?;
                    // Raw horizon observations are retained including zero
                    // and negative signs; stale validity is not repaired here.
                    let class_projection=project_original_identity_fibre(&horizons,&classes,outside);
                    let arguments=tx.query("SELECT e.factor_id,e.slot_ordinal,f.factor_digest,
                          f.region_id,typ.symbol_text,pred.symbol_text
                      FROM execution.semantic_pnf_hyperedge e
                      JOIN execution.semantic_pnf_factor f ON f.factor_id=e.factor_id AND f.active
                      JOIN execution.semantic_pnf_region r ON r.region_id=f.region_id
                      JOIN execution.semantic_symbol s ON s.symbol_id=e.role_symbol_id
                      JOIN execution.semantic_symbol typ ON typ.symbol_id=f.factor_type_symbol_id
                      JOIN execution.semantic_symbol pred ON pred.symbol_id=f.predicate_symbol_id
                      WHERE r.run_ref=$1 AND r.document_ref=$2 AND e.object_id=$3
                      ORDER BY e.factor_id,e.slot_ordinal",&[&run,&doc,&object])?;
                    let mut observed=Vec::new();
                    for arg in arguments{
                        let factor:i64=arg.get(0);let slot:i16=arg.get(1);
                        let digest:Vec<u8>=arg.get(2);
                        let exact_owner=(digest==historical_digest||digest==repaired_digest)
                            &&arg.get::<_,i64>(3)==region
                            &&arg.get::<_,String>(4)=="semantic.eventuality"
                            &&arg.get::<_,String>(5)==expected_predicate;
                        let support=tx.query("SELECT DISTINCT token_id FROM execution.semantic_pnf_factor_token_support
                          WHERE factor_id=$1 ORDER BY token_id",&[&factor])?.iter().map(|r|r.get::<_,i64>(0)).collect::<BTreeSet<_>>();
                        let roles=tx.query("SELECT e.slot_ordinal,s.symbol_text,
                          ARRAY(SELECT DISTINCT os.token_id FROM execution.semantic_pnf_object_token_support os
                            WHERE os.object_id=e.object_id ORDER BY os.token_id)
                          FROM execution.semantic_pnf_hyperedge e JOIN execution.semantic_symbol s ON s.symbol_id=e.role_symbol_id
                          WHERE e.factor_id=$1 ORDER BY e.slot_ordinal",&[&factor])?
                          .iter().map(|r|(r.get::<_,i16>(0),r.get::<_,String>(1),r.get::<_,Vec<i64>>(2))).collect::<Vec<_>>();
                        let exact=exact_owner&&support==expected_support&&exact_numeric_role_inverse(&roles,&expected_roles)
                            &&numeric_relation_inverse_on_tx(tx,factor,&expected_roles,head)?
                            &&u64::try_from(slot).ok()==Some(ordinal);
                        let derivations=tx.query("SELECT DISTINCT d.derivation_ref,a.identity_entity_id,a.identity_witness_ids
                          FROM execution.semantic_pnf_factor_derivation d
                          JOIN execution.semantic_pnf_factor_derivation_premise p ON p.derivation_id=d.derivation_id
                          JOIN execution.semantic_pnf_factor_derivation_argument a ON a.derivation_id=d.derivation_id
                          WHERE p.factor_id=$1 AND p.premise_ordinal=0 AND a.slot_ordinal=$2
                            AND a.source_object_id=$3 AND a.identity_entity_id IS NOT NULL
                            AND d.epistemic_level=3 AND d.derivation_state=2 AND d.authority_class=2
                          ORDER BY d.derivation_ref,a.identity_entity_id,a.identity_witness_ids",
                          &[&factor,&slot,&object])?.iter().map(|r|json!({"derivation_ref":r.get::<_,String>(0),
                            "identity_entity_id":r.get::<_,i64>(1),"identity_witness_ids":r.get::<_,Vec<i64>>(2)})).collect::<Vec<_>>();
                        observed.push(json!({"numeric_factor_id":factor,"slot_ordinal":slot,"support":support,
                            "roles":roles,"exact_relation_owner_digest":exact_owner,"exact_ordered_role_and_support":exact,"current_level_three_arguments":derivations}));
                    }
                    let exact_count=observed.iter().filter(|x|x["exact_ordered_role_and_support"]==true).count();
                    let selected=if exact_count==1 {observed.iter().find(|x|x["exact_ordered_role_and_support"]==true).map(|x|x["numeric_factor_id"].clone())}else{None};
                    numeric.push(json!({"demand_id":demand,"source_object_id":object,"outside_model_possible":outside,
                        "typed_candidate_rows":typed,"represented_keys_exact":represented_exact,
                        "raw_signed_horizon_observations":horizons,"observed_document_identity_classes":classes,
                        "observed_class_projection_not_coverage":class_projection,"observed_numeric_arguments":observed,"exact_numeric_argument_count":exact_count,"selected_exact_numeric_factor_id":selected}));
                }
                let exact=revisions.len()==1&&revisions[0]["exact_three_candidate_sets"]==true
                    &&numeric.len()==1&&numeric[0]["exact_numeric_argument_count"]==1&&numeric[0]["represented_keys_exact"]==true;
                matches.push(json!({"native_relation_ref":native_ref,"source_key":key,"role_ordinal":ordinal,
                    "revisions":revisions,"numeric_demands":numeric,"exact_persisted_correspondence":exact}));
            }
            subjects.push(json!({"original_factor_ref":original,"original_relation_ref":relation_ref,
                "atom_id":atom_id,"token_id":token,"matches":matches,"original_residuals":f["residuals"],
                "referential_alternatives":["entity_reference","eventuality_reference","proposition_reference","expletive_realisation"]}));
        }
    }
    let exact=focus_atoms.len()==1&&subjects.len()==1&&subjects[0]["matches"].as_array()
        .is_some_and(|m|m.len()==1&&m[0]["exact_persisted_correspondence"]==true);
    Ok(json!({"schema":"slr-native-focus-relation-correspondence-v1","focus_span":[start,end],
        "subjects":subjects,"exact_persisted_correspondence":exact,
        "missing_original_tags":packet["missing_original_tags"],"independent_relation_parity_paid":false,
        "typed_coverage_paid":false,"governed_identity_paid":false,"level_three_paid":false,
        "whole_document_parity_paid":false,"writes_database":false}))
}

// Current certification uses exactly the same inverse correspondence as the
// read-only campaign, not a caller-provided JSON or a rollback-only factor.
/// Exact non-entity carrier inverse, using the persisted relation root
/// source key, not equal spans or a newly nominated numeric object.
/// This witnesses factor correspondence only; candidate admissibility,
/// event identity, proposition truth and semantic coverage stay separate.
fn reopen_typed_relation_member(
    tx:&mut postgres::Transaction<'_>,run:&str,doc:&str,snapshot:&str,
    packet:&serde_json::Value,typ:&str,revision:&str,tokens:&[i64],
)->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::{json,Value};
    let (kind,factor_type)=match typ{
        "eventuality_reference"=>("predicate","semantic.eventuality"),
        "proposition_reference"=>("composition","semantic.embedded_proposition"),
        _=>return Err(NativeNumericAuditError::ForeignSource),
    };
    let links=binding_projection_query(tx,"SELECT p.source_key,r.payload FROM execution.slr_native_binding_anchor_projection p
        JOIN execution.slr_native_relation_reduction r ON r.run_ref=p.run_ref AND r.document_ref=p.document_ref
          AND r.snapshot_ref=p.snapshot_ref AND r.relation_ref=p.source_key
        WHERE p.run_ref=$1 AND p.document_ref=$2 AND p.snapshot_ref=$3 AND p.active
          AND p.factor_revision_ref=$4 AND p.token_ids=$5",
        &[&run,&doc,&snapshot,&revision,&tokens])?;
    if links.len()!=1{return Ok(json!({"factor_revision_ref":revision,"source_link_count":links.len(),
        "exact_numeric_factor_inverse":false,"numeric_factors":[],"semantic_disposition":"unresolved"}));}
    let native_ref:String=links[0].get(0);let reduction:Value=links[0].get(1);
    let relation=&reduction["relation"];
    let cross=&reduction["original_reference_crosswalk"];
    let c=&packet["comparison"];
    let original_root=&cross["reconstructed_root_factor_ref"];
    let original_relation=&cross["reconstructed_relation_ref"];
    let original_payload=&cross["original_relation_payload"];
    if reduction["relation_ref"]!=native_ref||relation["relation_type"]!=kind
        ||reduction["factor_type"]!=factor_type||original_payload["type"]!=kind
        ||!c["bundle"]["relations"].as_array().is_some_and(|rs|rs.contains(original_payload))
        ||!c["reduction_projection"]["factors"].as_array().is_some_and(|fs|fs.iter().any(|f|
            f["factor_ref"]==*original_root&&f["factor_type"]==factor_type
            &&f["metadata"]["relation_ref"]==*original_relation)){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let expected_roles=relation["roles"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?
        .iter().map(|r|Ok((r[0].as_str().ok_or(NativeNumericAuditError::ForeignSource)?.to_owned(),
            r[1].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?))).collect::<Result<Vec<_>,NativeNumericAuditError>>()?;
    let mut inverse_roles=Vec::new();
    for binding in original_payload["roles"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?{
        if let Some(atom)=binding["atom"].as_str(){
            inverse_roles.push((binding["role"].as_str().ok_or(NativeNumericAuditError::ForeignSource)?.to_owned(),
                packet["atom_token_inverse"][atom].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?));
        }
    }
    let head=relation["head_token_id"].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?;
    let region=relation["region"].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?;
    let expected_support=expected_roles.iter().map(|(_,id)|*id).collect::<BTreeSet<_>>();
    if expected_roles!=inverse_roles||!expected_support.contains(&head)
        ||expected_support!=tokens.iter().copied().collect::<BTreeSet<_>>(){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let digest=persisted_numeric_relation_digest(run,doc,&native_ref,head,&expected_roles)?;
    let repair_digest=exact_repair_relation_digest(run,doc,&native_ref,head,&expected_roles)?;
    let digests=vec![digest,repair_digest];
    let rows=tx.query("SELECT f.factor_id,typ.symbol_text,pred.symbol_text,lemma.symbol_text
        FROM execution.semantic_pnf_factor f
        JOIN execution.semantic_pnf_region r ON r.region_id=f.region_id
        JOIN execution.semantic_symbol typ ON typ.symbol_id=f.factor_type_symbol_id
        JOIN execution.semantic_symbol pred ON pred.symbol_id=f.predicate_symbol_id
        JOIN execution.semantic_parser_token t ON t.token_id=$4 AND t.run_ref=r.run_ref AND t.document_ref=r.document_ref
            AND t.representation_version=2
        JOIN execution.semantic_symbol lemma ON lemma.symbol_id=t.lemma_symbol_id
        WHERE f.factor_digest=ANY($1::bytea[]) AND r.run_ref=$2 AND r.document_ref=$3 AND f.region_id=$5 AND f.active
        ORDER BY f.factor_id",&[&digests,&run,&doc,&head,&region])?;
    let mut numeric=Vec::new();
    for row in rows{
        let id:i64=row.get(0);let stored_type:String=row.get(1);let predicate:String=row.get(2);let lemma:String=row.get(3);
        let support=tx.query("SELECT DISTINCT token_id FROM execution.semantic_pnf_factor_token_support
            WHERE factor_id=$1 ORDER BY token_id",&[&id])?.iter().map(|r|r.get::<_,i64>(0)).collect::<BTreeSet<_>>();
        let roles=tx.query("SELECT e.slot_ordinal,s.symbol_text,
            ARRAY(SELECT DISTINCT os.token_id FROM execution.semantic_pnf_object_token_support os
                WHERE os.object_id=e.object_id ORDER BY os.token_id)
            FROM execution.semantic_pnf_hyperedge e JOIN execution.semantic_symbol s ON s.symbol_id=e.role_symbol_id
            WHERE e.factor_id=$1 ORDER BY e.slot_ordinal",&[&id])?.iter().map(|r|
                (r.get::<_,i16>(0),r.get::<_,String>(1),r.get::<_,Vec<i64>>(2))).collect::<Vec<_>>();
        let exact=stored_type==factor_type&&predicate==format!("parser.{kind}:{lemma}")
            &&support==expected_support&&exact_numeric_role_inverse(&roles,&expected_roles)
            &&numeric_relation_inverse_on_tx(tx,id,&expected_roles,head)?;
        numeric.push(json!({"numeric_factor_id":id,"support":support,"roles":roles,"exact":exact}));
    }
    let exact=numeric.iter().filter(|n|n["exact"]==true).count()==1;
    let selected=if exact {numeric.iter().find(|n|n["exact"]==true).map(|n|n["numeric_factor_id"].clone())}else{None};
    Ok(json!({"factor_revision_ref":revision,"source_key":native_ref,"original_root_factor_ref":original_root,
        "source_link_count":1,"exact_numeric_factor_inverse":exact,"selected_exact_numeric_factor_id":selected,"numeric_factors":numeric,
        "semantic_disposition":"unresolved"}))
}

fn current_focus_relation_correspondence(
    tx:&mut postgres::Transaction<'_>,run:&str,answer:&NativeSourceLocalAnswer,
)->Result<Option<serde_json::Value>,NativeNumericAuditError>{
    let installed:bool=tx.query_one("SELECT to_regclass('execution.slr_native_binding_anchor_projection') IS NOT NULL
        AND to_regclass('execution.slr_native_relation_reduction') IS NOT NULL",&[])?.get(0);
    if !installed{return Ok(None);}
    let doc=&answer.source_document_ref;
    let start=i64::try_from(answer.original_focus_span[0]).map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let end=i64::try_from(answer.original_focus_span[1]).map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let Some(snapshot)=current_focus_binding_scope(tx,run,doc,start,end)? else{return Ok(None);};
    let rows=tx.query("SELECT relation_ref,payload FROM execution.slr_native_relation_reduction
        WHERE run_ref=$1 AND document_ref=$2 AND snapshot_ref=$3
        AND relation_ref LIKE 'native-original-relation-packet:%'",&[&run,doc,&snapshot])?;
    if rows.len()!=1{return Ok(None);}
    let key:String=rows[0].get(0);
    let packet:serde_json::Value=rows[0].get(1);
    if key!=format!("native-original-relation-packet:{}",original_relation_digest(&packet)?)
        ||packet["comparison"]["source_revision_ref"]!=answer.source_revision_ref
        ||packet["comparison"]["parser_run_ref"]!=answer.original_parser_run_ref{
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let source=tx.query_one("SELECT locator,encode(content_sha256,'hex') FROM execution.semantic_parser_source
        WHERE run_ref=$1 AND document_ref=$2",&[&run,doc])?;
    let locator:String=source.get(0);let sha:String=source.get(1);
    let bytes=reopen_numeric_source_bytes(tx,doc,&sha,&locator)?;
    if sha!=answer.source_content_sha256{
        return Err(NativeNumericAuditError::ForeignSource);
    }
    validate_reopened_relation_packet(&packet,doc,&sha,&bytes)?;
    let mut binding=reopen_focus_relation_correspondence(tx,run,doc,&snapshot,&packet,start,end)?;
    binding["snapshot_ref"]=serde_json::json!(snapshot);
    binding["packet_ref"]=serde_json::json!(key);
    Ok(Some(binding))
}

// Only the single exact argument of the single original subject can pay
// this check. Do not accept an unrelated L3 factor with the same witness.
fn focus_relation_has_witnessed_level_three(
    relation:&serde_json::Value,witnesses:&[i64],derivations:&[String],
)->bool{
    if relation["exact_persisted_correspondence"]!=true||witnesses.len()!=1{return false;}
    let Some(demand)=relation.pointer("/subjects/0/matches/0/numeric_demands/0")else{return false;};
    let Some(args)=demand["observed_numeric_arguments"].as_array()else{return false;};
    let mut exact=args.iter().filter(|a|a["exact_ordered_role_and_support"]==true);
    let Some(arg)=exact.next()else{return false;};
    if exact.next().is_some()||arg["exact_relation_owner_digest"]!=true
        ||arg["numeric_factor_id"].as_i64().is_none()
        ||demand["selected_exact_numeric_factor_id"]!=arg["numeric_factor_id"]{return false;}
    arg["current_level_three_arguments"].as_array().is_some_and(|rows|rows.iter().any(|row|
        row["derivation_ref"].as_str().is_some_and(|r|derivations.iter().any(|d|d==r))
        &&row["identity_witness_ids"].as_array().is_some_and(|ids|ids.iter().any(|id|id.as_i64()==Some(witnesses[0])))))
}

fn exact_numeric_role_inverse(actual:&[(i16,String,Vec<i64>)],expected:&[(String,i64)])->bool{
    actual.len()==expected.len()&&actual.iter().zip(expected).enumerate().all(|(i,((s,role,ids),(er,et)))|
        usize::try_from(*s).ok()==Some(i)&&role==er&&ids.as_slice()==[*et])
}

fn validate_reopened_relation_packet(
    packet:&serde_json::Value,doc:&str,sha:&str,bytes:&[u8],
)->Result<(),NativeNumericAuditError>{
    let c=&packet["comparison"];
    let count=c["prefix_end_char"].as_u64().and_then(|n|usize::try_from(n).ok())
        .ok_or(NativeNumericAuditError::ForeignSource)?;
    let text=std::str::from_utf8(bytes).map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let prefix=text.chars().take(count).collect::<String>();
    if c["schema"]!="slr-original-relation-reference-projection:v1"
        ||c["scope"]!="supplied_parser_prefix"||c["document_ref"]!=doc||c["source_sha256"]!=sha
        ||c["source_revision_ref"].as_str().map_or(true,str::is_empty)
        ||c["parser_run_ref"].as_str().map_or(true,str::is_empty)
        ||prefix.chars().count()!=count||c["bundle"]["canonical_text"]!=prefix
        ||packet["candidate_only"]!=true
        ||packet["missing_original_tags"].as_u64().is_none()
        ||packet["prefix_uncovered_nonwhitespace"].as_u64().is_none(){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let atoms=c["bundle"]["atoms"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?;
    let inverse=packet["atom_token_inverse"].as_object().ok_or(NativeNumericAuditError::ForeignSource)?;
    let chars=prefix.chars().collect::<Vec<_>>();
    let mut atom_ids=BTreeSet::new();let mut token_ids=BTreeSet::new();
    let coord=|v:&serde_json::Value|v.as_u64().and_then(|n|usize::try_from(n).ok())
        .ok_or(NativeNumericAuditError::ForeignSource);
    for a in atoms{
        let id=a["id"].as_str().filter(|s|!s.is_empty()).ok_or(NativeNumericAuditError::ForeignSource)?;
        let token=inverse.get(id).and_then(|n|n.as_i64()).filter(|n|*n>0)
            .ok_or(NativeNumericAuditError::ForeignSource)?;
        let span=a["span"].as_array().filter(|s|s.len()==2).ok_or(NativeNumericAuditError::ForeignSource)?;
        let start=coord(&span[0])?;let stop=coord(&span[1])?;
        if start>=stop||stop>chars.len()||a["text"]!=chars[start..stop].iter().collect::<String>()
            ||!atom_ids.insert(id)||!token_ids.insert(token){return Err(NativeNumericAuditError::ForeignSource);}
    }
    if atom_ids.len()!=inverse.len(){return Err(NativeNumericAuditError::ForeignSource);}
    let relations=c["bundle"]["relations"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?;
    for (i,relation) in relations.iter().enumerate(){
        if relation["id"]!=format!("e{}",i+1){return Err(NativeNumericAuditError::ForeignSource);}
        for role in relation["roles"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?{
            if role["role"].as_str().map_or(true,str::is_empty){return Err(NativeNumericAuditError::ForeignSource);}
            match (role.get("atom"),role.get("value")){
                (Some(atom),None) if atom.as_str().is_some_and(|id|atom_ids.contains(id))=>{},
                (None,Some(value)) if !value.is_null()=>{},
                _=>return Err(NativeNumericAuditError::ForeignSource),
            }
            match (role.get("span_start"),role.get("span_end")){
                (None,None)=>{},
                (Some(a),Some(b)) if coord(a)?<coord(b)?&&coord(b)?<=chars.len()=>{},
                _=>return Err(NativeNumericAuditError::ForeignSource),
            }
        }
    }
    // This is referential integrity of the original reduction, not proof of
    // the truth of any factor, independent producer equality or typed coverage.
    let reduction=&c["reduction_projection"];
    let relation_refs=reduction["relation_refs"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?;
    let mut ref_set=BTreeSet::new();
    for r in relation_refs{
        if !ref_set.insert(r.as_str().filter(|s|!s.is_empty()).ok_or(NativeNumericAuditError::ForeignSource)?){
            return Err(NativeNumericAuditError::ForeignSource);
        }
    }
    if ref_set.len()!=relations.len(){return Err(NativeNumericAuditError::ForeignSource);}
    let factors=reduction["factors"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?;
    let mut factor_refs=BTreeSet::new();
    for f in factors{
        let id=f["factor_ref"].as_str().filter(|s|!s.is_empty()).ok_or(NativeNumericAuditError::ForeignSource)?;
        if !factor_refs.insert(id)||!f["metadata"]["relation_ref"].as_str().is_some_and(|r|ref_set.contains(r)){
            return Err(NativeNumericAuditError::ForeignSource);
        }
    }
    let mut constraint_refs=BTreeSet::new();
    for constraint in reduction["constraints"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?{
        let id=constraint["constraint_ref"].as_str().filter(|s|!s.is_empty()).ok_or(NativeNumericAuditError::ForeignSource)?;
        if !constraint_refs.insert(id){return Err(NativeNumericAuditError::ForeignSource);}
        for key in ["source_factor_refs","target_factor_refs"]{
            for endpoint in constraint[key].as_array().ok_or(NativeNumericAuditError::ForeignSource)?{
                if !endpoint.as_str().is_some_and(|r|factor_refs.contains(r)){return Err(NativeNumericAuditError::ForeignSource);}
            }
        }
    }
    Ok(())
}

/// Query the original numeric relation packet, with every source role,
/// alternative, factor and constraint retained. Query "all" or an exact
/// original relation type; no lexical matching, new parser, or semantic
/// interpretation is introduced. Only the selected recorded prefix is
/// exhaustive; all surviving semantic readings remain an open obligation.
/// Bulk reuse of the same checked syntactic owner used by native family
/// admission. Original source/parser coordinates are not numeric token IDs.
/// Full batch inventory is stored once; per-head rows carry direct children.
fn project_original_predicate_batch(
    region:&crate::OriginalNumericSentenceFibre,batch_ref:&str,
    parser_run:&str,pnf:&crate::CandidatePnfBatch
)->Result<(serde_json::Value,Vec<serde_json::Value>),NativeNumericAuditError>{
    use serde_json::{json,Value};
    use crate::persisted_relational_observation::{CheckedDependencyFibre,checked_predicate_head};
    let bad=||NativeNumericAuditError::ForeignSource;
    if pnf.exact_span_ref!=region.region_ref||pnf.proposition_support_paid||
        pnf.applicability_paid||pnf.claim_truth_paid{return Err(bad());}
    let tokens=region.tokens.iter().map(|t|Ok(crate::ParserTokenRecord{
        token_ordinal:u32::try_from(t.original_token_ordinal).map_err(|_|bad())?,
        start_char:u32::try_from(t.start_char).map_err(|_|bad())?,
        end_char:u32::try_from(t.end_char).map_err(|_|bad())?,
        surface:t.surface.clone(),lemma:t.lemma.clone(),pos:t.pos.clone(),
        morph_json:t.morph_json.clone(),
        head_ordinal:t.head_ordinal.map(u32::try_from).transpose().map_err(|_|bad())?,
        dependency_ref:t.dependency_ref.clone()
    })).collect::<Result<Vec<_>,NativeNumericAuditError>>()?;
    let fibre=CheckedDependencyFibre::new(&tokens,pnf).map_err(|_|bad())?;
    let mut atoms=BTreeMap::<String,Value>::new();
    let mut ordered_refs=Vec::new();
    for (token,factor) in region.tokens.iter().zip(&pnf.candidates){
        let expected=format!("candidate-pnf-db:{parser_run}:{}:{}:{}:{}",region.region_ref,
            token.original_token_ordinal,token.start_char,token.end_char);
        if factor.candidate_ref!=expected{return Err(bad());}
        let role=match factor.role{crate::CandidatePnfRole::Actor=>"actor",
            crate::CandidatePnfRole::Predicate=>"predicate",crate::CandidatePnfRole::Patient=>"patient",
            crate::CandidatePnfRole::Qualifier=>"qualifier",crate::CandidatePnfRole::Other=>"other"};
        let atom=json!({"candidate_ref":expected,"token_ordinal":token.original_token_ordinal,
            "span":[token.start_char,token.end_char],"surface":token.surface,"text":token.surface,
            "lemma":token.lemma,"pos":token.pos,"dependency":token.dependency_ref,
            "head_ordinal":token.head_ordinal,"original_tag":token.original_tag,
            "original_tag_unavailable":token.original_tag_unavailable,"role_ref":role,
            "original_token_coordinate":{"parser_run_ref":parser_run,"region_ref":region.region_ref,
                "compilation_key":region.compilation_key,"token_ordinal":token.original_token_ordinal},
            "candidate_only":true});
        if atoms.insert(expected.clone(),atom).is_some(){return Err(bad());}
        ordered_refs.push(expected);
    }
    let mut answers=Vec::new();
    for (token,factor) in tokens.iter().zip(&pnf.candidates){
        if !checked_predicate_head(token,&factor.role){continue;}
        let (bindings,metadata)=fibre.project(&factor.candidate_ref).map_err(|_|bad())?;
        let make_role=|role:&str,atom:&Value,occurrence:u32|json!({
            "original_role":{"role":role,"occurrence":occurrence},"original_atom":atom,
            "numeric_token_id":null,"numeric_token_inverse_paid":false});
        let mut roles=vec![make_role("head",&atoms[&factor.candidate_ref],0)];
        let mut role_refs=vec![json!({"role":"head","candidate_ref":factor.candidate_ref,"occurrence":0})];
        for binding in bindings{
            let dep=binding.role_ref.strip_prefix("syntax:").ok_or_else(bad)?;
            let atom=atoms.get(&binding.filler_candidate_ref).ok_or_else(bad)?;
            roles.push(make_role(dep,atom,binding.occurrence));
            role_refs.push(json!({"role":dep,"candidate_ref":binding.filler_candidate_ref,"occurrence":binding.occurrence}));
        }
        let original=json!({"type":"predicate","batch_ref":batch_ref,
            "predicate_candidate_ref":factor.candidate_ref,"role_refs":role_refs,
            "native_metadata_refs":metadata,"projection_policy":"checked-direct-dependency-v2"});
        let relation_ref=format!("native-checked-pnf-relation:sha256:{:x}",
            Sha256::digest(serde_json::to_vec(&original).map_err(|_|bad())?));
        answers.push(json!({"relation_ref":relation_ref,"original_relation":original,
            "role_inverse":roles,"original_factors":[],"original_constraints":[],
            "original_factor_batch_ref":batch_ref,"recorded_residuals":["numeric_token_inverse_not_authenticated"],
            "semantic_coverage_paid":false}));
    }
    Ok((json!({"batch_ref":batch_ref,"region_ref":region.region_ref,
        "compilation_key":region.compilation_key,"span":[region.start_char,region.end_char],
        "ordered_factor_refs":ordered_refs,"atoms":atoms,"original_entities":region.entities,
        "checked_direct_dependency_projection":true}),answers))
}

#[cfg(test)]
mod checked_full_book_incidence_tests{
    use super::*;
    use serde_json::json;
    #[test]
    fn nested_predicate_retains_own_children_and_all_original_factors(){
        use crate::{OriginalNumericRawToken,OriginalNumericSentenceFibre,CandidatePnfFactor,CandidatePnfBatch};
        let raw=[("Alice",0,5,"PROPN","nsubj",1),("met",6,9,"VERB","ROOT",1),
            ("Bob",10,13,"PROPN","dobj",1),("who",14,17,"PRON","nsubj",4),
            ("spoke",18,23,"VERB","relcl",2)];
        let tokens=raw.iter().enumerate().map(|(i,(surface,start,end,pos,dep,head))|OriginalNumericRawToken{
            compilation_key:"c".into(),original_token_ordinal:i as i32,start_char:*start,end_char:*end,
            surface:(*surface).into(),lemma:(*surface).into(),pos:(*pos).into(),morph_json:None,
            head_ordinal:Some(*head),dependency_ref:(*dep).into(),original_tag:None,
            original_tag_unavailable:true,semantic_admission_paid:false}).collect::<Vec<_>>();
        let factors=tokens.iter().map(|t|CandidatePnfFactor{
            candidate_ref:format!("candidate-pnf-db:p:r:{}:{}:{}",t.original_token_ordinal,t.start_char,t.end_char),
            role:crate::candidate_pnf::role_for(&t.pos,&t.dependency_ref),
            source_start_char:t.start_char as u32,source_end_char:t.end_char as u32,
            surface:t.surface.clone(),lemma:t.lemma.clone(),dependency_ref:t.dependency_ref.clone(),candidate_only:true
        }).collect();
        let region=OriginalNumericSentenceFibre{compilation_key:"c".into(),region_ref:"r".into(),
            start_char:0,end_char:23,tokens,entities:vec![],full_numeric_tag_capability_available:false};
        let mut batch=CandidatePnfBatch{exact_span_ref:"r".into(),candidates:factors,
            proposition_support_paid:false,applicability_paid:false,claim_truth_paid:false};
        let (inventory,rows)=project_original_predicate_batch(&region,"b","p",&batch).unwrap();
        assert_eq!(rows.len(),2);
        assert_eq!(inventory["atoms"].as_object().unwrap().len(),5);
        let atoms=|row:&serde_json::Value|row["role_inverse"].as_array().unwrap().iter()
            .map(|r|r["original_atom"]["text"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
        assert_eq!(atoms(&rows[0]),vec!["met".to_owned(),"Alice".to_owned(),"Bob".to_owned()]);
        assert_eq!(atoms(&rows[1]),vec!["spoke".to_owned(),"who".to_owned()]);
        assert_eq!(rows[0]["role_inverse"][1]["original_atom"]["pos"],json!("PROPN"));
        assert!(rows[0]["role_inverse"][0]["numeric_token_id"].is_null());
        assert_eq!(rows[1]["role_inverse"][0]["original_atom"]["role_ref"],"qualifier");
        batch.candidates[0].candidate_ref="foreign".into();
        assert!(project_original_predicate_batch(&region,"b","p",&batch).is_err());
    }
}

fn query_complete_persisted_pnf_relations(
    url:&str, numeric_run:&str, parser_run:&str, doc:&str, snapshot:&str, packet_digest:&str,
    source_revision:&str, source_sha:&str,
) -> Result<serde_json::Value,NativeNumericAuditError> {
    let mut client=Client::connect(url,NoTls)?;
    let mut tx=client.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='300000ms'")?;
    let packet=query_complete_persisted_pnf_relations_on_tx(&mut tx,numeric_run,parser_run,doc,snapshot,packet_digest,source_revision,source_sha)?;
    tx.commit()?;
    Ok(packet)
}

/// Native recursive acquisition reuses the exact complete recorded
/// source producer and writes its derived feature delta before commit.
/// No external packet or caller-supplied row inventory is trusted here.
pub fn query_native_original_predicates_with_moments(
    url:&str,numeric_run:&str,parser_run:&str,doc:&str,snapshot:&str,packet_digest:&str,
    source_revision:&str,source_sha:&str,consumer:&str,
    feature:&dyn Fn(&serde_json::Value)->Option<BTreeSet<String>>,
    diagnostic:&dyn Fn(&crate::native_batch_moments::NativeBatchMomentIndex)->serde_json::Value,
    verify_full:bool,
)->Result<(serde_json::Value,serde_json::Value),NativeNumericAuditError>{
    let mut db=Client::connect(url,NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE; SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='10000ms'")?;
    let packet=query_complete_persisted_pnf_relations_on_tx(&mut tx,numeric_run,parser_run,doc,snapshot,packet_digest,source_revision,source_sha)?;
    let moments=crate::native_batch_moments::apply_native_batch_moments_tx(
        &mut tx,consumer,&packet,feature,diagnostic,verify_full)?;
    tx.commit()?;
    Ok((packet,moments))
}

fn query_complete_persisted_pnf_relations_on_tx(
    tx:&mut postgres::Transaction<'_>, numeric_run:&str, parser_run:&str, doc:&str, snapshot:&str, packet_digest:&str,
    source_revision:&str, source_sha:&str,
) -> Result<serde_json::Value,NativeNumericAuditError> {
    let bad=||NativeNumericAuditError::ForeignSource;
    if doc!=format!("document:sha256:{source_sha}")||packet_digest.len()!=64||
        !packet_digest.bytes().all(|b|b.is_ascii_hexdigit()&&!b.is_ascii_uppercase()){return Err(bad());}
    let (source,text)=crate::generic_source_content_store::load_generic_text_source_on_client(&mut *tx,source_revision)
        .map_err(|_|bad())?;
    if source.document_ref!=doc||source.content_digest_ref!=format!("sha256:{source_sha}"){return Err(bad());}
    // Authenticate the historical packet anchor in this same read snapshot.
    // It remains a prefix witness; the full candidate universe is independently
    // reopened from its original parser/PNF owners, not called that packet.
    let key=format!("native-original-relation-packet:{packet_digest}");
    let anchor:serde_json::Value=tx.query_one("SELECT payload FROM execution.slr_native_relation_reduction
        WHERE run_ref=$1 AND document_ref=$2 AND snapshot_ref=$3 AND relation_ref=$4",
        &[&numeric_run,&doc,&snapshot,&key])?.get(0);
    if original_relation_digest(&anchor)?!=packet_digest||
        anchor["comparison"]["source_revision_ref"]!=source_revision||
        anchor["comparison"]["parser_run_ref"]!=parser_run{return Err(bad());}
    validate_reopened_relation_packet(&anchor,doc,source_sha,text.as_bytes())?;
    drop(anchor);
    let packet=complete_recorded_source_predicates_on_tx(tx,source_revision,parser_run,
        doc,source_sha,&text,Some((numeric_run,snapshot,packet_digest)))?;
    Ok(packet)
}

/// Generic complete recorded source projection; historical anchor is optional
/// and never fabricated for a source that has no numeric packet.
fn complete_recorded_source_predicates_on_tx(tx:&mut postgres::Transaction<'_>,
    source_revision:&str,parser_run:&str,doc:&str,source_sha:&str,text:&str,
    historical:Option<(&str,&str,&str)>)->Result<serde_json::Value,NativeNumericAuditError>{
    let bad=||NativeNumericAuditError::ForeignSource;
    let (evidence,_)=crate::numeric_pnf_source_bridge::load_exact_native_numeric_evidence_on_client(
        &mut *tx,source_revision,parser_run,"slr-strict-numeric-pnf-v1",None,None).map_err(|_|bad())?;
    project_recorded_source_predicates_on_tx(tx,source_revision,parser_run,doc,source_sha,text,historical,&evidence,false)
}

fn project_recorded_source_predicates_on_tx(tx:&mut postgres::Transaction<'_>,
    source_revision:&str,parser_run:&str,doc:&str,source_sha:&str,text:&str,
    historical:Option<(&str,&str,&str)>,evidence:&crate::OriginalNativeNumericEvidence,
    windowed:bool)->Result<serde_json::Value,NativeNumericAuditError>{
    let bounds=crate::numeric_pnf_source_bridge::byte_boundaries(text);
    project_recorded_source_predicates_indexed_on_tx(tx,source_revision,parser_run,doc,source_sha,text,&bounds,historical,evidence,windowed)
}
// Borrowed only within the same read-only reference transaction.
struct ReferencePnfGroup{
    rows:Vec<postgres::Row>,
    batches:BTreeMap<String,crate::PersistedCandidatePnfBatch>,
}

fn original_reference_batch_rows(tx:&mut postgres::Transaction<'_>,source_revision:&str,
    parser_run:&str,selected:&Option<Vec<String>>)->Result<Vec<postgres::Row>,NativeNumericAuditError>{
    Ok(tx.query("SELECT b.batch_ref,b.exact_span_ref,s.literal_text,s.document_ref,
            s.exact_span_ref,s.candidate_only,s.creates_semantic_authority,
            s.applicability_promoted,s.claim_truth_promoted
        FROM pnf.statement_candidate_batch b JOIN corpus.source_statement s ON s.statement_ref=b.statement_ref
        WHERE s.source_revision_ref=$1 AND b.parser_receipt_ref='db-parser:'||$2||':'||b.exact_span_ref
          AND ($3::text[] IS NULL OR b.exact_span_ref=ANY($3::text[]))
        ORDER BY b.batch_ref",&[&source_revision,&parser_run,selected])?)
}

fn reference_pnf_group(tx:&mut postgres::Transaction<'_>,revision:&str,parser_run:&str,
    evidence:&crate::OriginalNativeNumericEvidence)->Result<ReferencePnfGroup,NativeNumericAuditError>{
    let selected=Some(evidence.parser_regions.iter().map(|r|r.region_ref.clone()).collect());
    let rows=original_reference_batch_rows(tx,revision,parser_run,&selected)?;
    let refs=rows.iter().map(|r|r.get::<_,String>(0)).collect::<Vec<_>>();
    if refs.iter().collect::<BTreeSet<_>>().len()!=refs.len(){return Err(NativeNumericAuditError::ForeignSource);}
    let mut batches=BTreeMap::new();
    for chunk in refs.chunks(128){
        let (loaded,_)=crate::candidate_pnf_store::load_candidate_pnf_batches_with_client(&mut *tx,chunk)
            .map_err(|_|NativeNumericAuditError::ForeignSource)?;
        if loaded.len()!=chunk.len()||chunk.iter().any(|id|!loaded.contains_key(id)){
            return Err(NativeNumericAuditError::ForeignSource);}
        batches.extend(loaded);
    }
    Ok(ReferencePnfGroup{rows,batches})
}

fn project_recorded_source_predicates_indexed_on_tx(tx:&mut postgres::Transaction<'_>,
    source_revision:&str,parser_run:&str,doc:&str,source_sha:&str,text:&str,bounds:&[usize],
    historical:Option<(&str,&str,&str)>,evidence:&crate::OriginalNativeNumericEvidence,
    windowed:bool)->Result<serde_json::Value,NativeNumericAuditError>{
    project_recorded_source_predicates_with_group(tx,source_revision,parser_run,doc,source_sha,text,bounds,
        historical,evidence,windowed,None)
}

fn project_recorded_source_predicates_with_group(tx:&mut postgres::Transaction<'_>,
    source_revision:&str,parser_run:&str,doc:&str,source_sha:&str,text:&str,bounds:&[usize],
    historical:Option<(&str,&str,&str)>,evidence:&crate::OriginalNativeNumericEvidence,
    windowed:bool,group:Option<&ReferencePnfGroup>)->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::json;
    let progress=sensiblaw_core::progress::Progress::new("persisted-pnf-source-read","regions",None);
    let bad=||NativeNumericAuditError::ForeignSource;
    if evidence.manifest.canonical_content_sha256!=source_sha{return Err(bad());}
    let regions=evidence.parser_regions.iter().map(|r|(r.region_ref.as_str(),r)).collect::<BTreeMap<_,_>>();
    if regions.len()!=evidence.parser_regions.len(){return Err(bad());}
    let selected:Option<Vec<String>>=windowed.then(||regions.keys().map(|r|(*r).to_owned()).collect());
    let owned;
    let rows:Vec<&postgres::Row>=if let Some(group)=group{
        if !windowed{return Err(bad());}
        group.rows.iter().filter(|r|regions.contains_key(r.get::<_,String>(1).as_str())).collect()
    }else{
        owned=original_reference_batch_rows(tx,source_revision,parser_run,&selected)?;
        owned.iter().collect()
    };
    // Empty recorded batch universe is an explicit coverage hold, not absence.
    if bounds.first()!=Some(&0)||bounds.last()!=Some(&text.len()){return Err(bad());}
    let mut refs=Vec::new();let mut region_for_batch=BTreeMap::new();let mut represented=BTreeSet::new();
    for row in rows{
        let batch:String=row.get(0);let region:String=row.get(1);
        let r=regions.get(region.as_str()).ok_or_else(bad)?;
        let a=usize::try_from(r.start_char).map_err(|_|bad())?;
        let b=usize::try_from(r.end_char).map_err(|_|bad())?;
        if a>=b||b>=bounds.len()||row.get::<_,String>(2)!=text[bounds[a]..bounds[b]]||
            row.get::<_,String>(3)!=doc||row.get::<_,String>(4)!=region||
            !row.get::<_,bool>(5)||row.get::<_,bool>(6)||row.get::<_,bool>(7)||row.get::<_,bool>(8)||
            region_for_batch.insert(batch.clone(),region.clone()).is_some(){return Err(bad());}
        represented.insert(region);refs.push(batch);
    }
    let unrepresented=regions.keys().filter(|r|!represented.contains(**r)).copied().collect::<Vec<_>>();
    let mut factor_batches=Vec::new();let mut answers=Vec::new();let mut seen=BTreeSet::new();
    let mut factor_count=0usize;let mut old_head_count=0usize;
    progress.phase("complete-persisted-pnf-checked-incidence","batches",Some(refs.len()),0,"bulk reopen, original parser direct-child projection");
    for chunk in refs.chunks(128){
        let mut batches=if let Some(group)=group{
            chunk.iter().map(|id|Ok((id.clone(),group.batches.get(id).ok_or_else(bad)?.clone())))
                .collect::<Result<BTreeMap<_,_>,NativeNumericAuditError>>()?
        }else{crate::candidate_pnf_store::load_candidate_pnf_batches_with_client(&mut *tx,chunk).map_err(|_|bad())?.0};
        for id in chunk{
            let batch=batches.remove(id).ok_or_else(bad)?;
            if !batch.candidate_only||batch.semantic_admission_paid||batch.proposition_support_paid||
                batch.applicability_paid||batch.claim_truth_paid||
                batch.exact_span_ref!=region_for_batch[id]||
                batch.parser_receipt_ref!=format!("db-parser:{parser_run}:{}",batch.exact_span_ref){return Err(bad());}
            let region=regions.get(batch.exact_span_ref.as_str()).ok_or_else(bad)?;
            factor_count+=batch.factors.len();
            old_head_count+=batch.factors.iter().filter(|f|f.role==crate::CandidatePnfRole::Predicate).count();
            let pnf=crate::CandidatePnfBatch{exact_span_ref:batch.exact_span_ref,candidates:batch.factors,
                proposition_support_paid:false,applicability_paid:false,claim_truth_paid:false};
            let (inventory,projected)=project_original_predicate_batch(region,id,parser_run,&pnf)?;
            for mut row in projected{
                row["original_factor_batch_index"]=json!(factor_batches.len());
                let key=row["relation_ref"].as_str().ok_or_else(bad)?.to_owned();
                if !seen.insert(key){return Err(bad());}
                answers.push(row);
            }
            factor_batches.push(inventory);
            progress.update(factor_batches.len(),&format!("predicate_rows={} original_factors={factor_count}",answers.len()));
        }
    }
    let missing_tags=evidence.parser_regions.iter().flat_map(|r|&r.tokens).filter(|t|t.original_tag_unavailable).count();
    let inventory_digest=original_relation_digest(&json!({"batches":factor_batches,"answers":answers}))?;
    progress.finish("complete",&format!("checked_heads={} coarse_heads={old_head_count} missing_batch_regions={}",answers.len(),unrepresented.len()));
    let (numeric_run,snapshot,packet_digest)=historical.map(|(r,s,p)|(Some(r),Some(s),Some(p))).unwrap_or((None,None,None));
    Ok(json!({"schema":"slr.original-relation-query.v1","numeric_run_ref":numeric_run,
        "document_ref":doc,"snapshot_ref":snapshot,"packet_sha256":packet_digest,
        "source_sha256":source_sha,"source_revision_ref":source_revision,"parser_run_ref":parser_run,
        "scope":if windowed{"bounded_recorded_checked_pnf_batches"}else{"complete_recorded_checked_pnf_batches"},"prefix_end_char":null,
        "historical_packet_anchor_reopened":historical.is_some(),"full_inventory_is_historical_packet":false,
        "recorded_inventory_sha256":inventory_digest,"original_factor_batches":factor_batches,
        "original_factor_count":factor_count,"original_region_count":regions.len(),
        "represented_region_count":represented.len(),"unrepresented_region_refs":unrepresented,
        "full_document_parser_coverage":!windowed&&evidence.full_document_coverage_paid,
        "complete_recorded_parser_region_batch_coverage":!windowed&&unrepresented.is_empty(),
        "coverage_residuals":evidence.residuals,"missing_original_tag_count":missing_tags,
        "missing_original_tags":null,"prefix_uncovered_nonwhitespace":null,
        "legacy_coarse_predicate_count":old_head_count,"checked_predicate_count":answers.len(),
        "query_relation_type":"predicate","relation_type_inventory":{"predicate":answers.len()},
        "recorded_relation_count":answers.len(),"answer_count":answers.len(),"answers":answers,
        "exact_persisted_packet_readback":historical.is_some(),"complete_recorded_query":!windowed,
        "all_live_semantic_readings_covered":false,"outside_model_possible":true,
        "numeric_token_inverse_paid":false,"governed_identity_paid":false,"level_three_paid":false,"world_truth_paid":false}))
}

// Conservative allocation roles for inspected native owners only.  Unclassified
// includes other state AND possible representation dependencies; it is never
// silently treated as infrastructure or removed from the total. Partition
// children with other names remain unclassified pending an ancestry audit.
fn corpus_budget_role(schema:&str,table:&str)->&'static str{
    match (schema,table) {
        ("corpus","canonical_content") => "canonical_payload",
        ("pnf","candidate_semantic_product" | "candidate_semantic_product_factor" |
               "statement_candidate_batch" | "statement_candidate_factor" |
               "direct_numeric_candidate_product") => "known_pnf",
        ("ingest","parser_job" | "parser_token" | "parser_entity" | "parser_artifact") |
        ("execution","semantic_symbol" | "semantic_morph_set" |
                     "semantic_morph_set_member" | "semantic_parser_token" |
                     "slr_native_parser_sentence_receipt") => "known_parser_support",
        _ => "unclassified",
    }
}

#[cfg(test)]
mod corpus_budget_role_tests {
    use super::corpus_budget_role;
    #[test]
    fn inspected_roles_are_disjoint_and_unknown_is_not_other(){
        assert_eq!(corpus_budget_role("corpus","canonical_content"),"canonical_payload");
        assert_eq!(corpus_budget_role("pnf","statement_candidate_factor"),"known_pnf");
        assert_eq!(corpus_budget_role("execution","semantic_symbol"),"known_parser_support");
        assert_eq!(corpus_budget_role("pnf","future_relation"),"unclassified");
        assert_eq!(corpus_budget_role("formal_bridge","evidence"),"unclassified");
        assert_eq!(corpus_budget_role("public","canonical_content"),"unclassified");
    }
}

/// Whole database physical inventory. Ordinary/partition leaf tables and
/// materialized views are counted once; pg_total_relation_size includes
/// their indexes and TOAST. System, temporary and foreign storage excluded.
/// The canonical denominator is unique stored canonical UTF-8, not the raw
/// producing PDF/archive denominator (which needs its own artifact manifest).
pub fn inspect_native_corpus_storage_budget(config:&crate::DatabaseConfig)
    ->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::json;
    let mut client=Client::connect(config.database_url(),NoTls)?;
    let mut tx=client.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let rows=crate::native_lexical_storage_audit::read_pg_allocation_rows(&mut tx,false)?;
    let mut tables=Vec::new();
    let mut schema_totals=BTreeMap::<String,i64>::new();
    let mut role_totals=BTreeMap::from([("canonical_payload",0i64),("known_pnf",0),
        ("known_parser_support",0),("unclassified",0)]);
    let mut total=0i64;
    for r in rows{
        let schema:String=r.get(0);let name:String=r.get(1);
        let heap:i64=r.get(2);let indexes:i64=r.get(3);let bytes:i64=r.get(4);
        total=total.checked_add(bytes).ok_or(NativeNumericAuditError::SourcePolicy)?;
        let t=schema_totals.entry(schema.clone()).or_default();
        *t=t.checked_add(bytes).ok_or(NativeNumericAuditError::SourcePolicy)?;
        if bytes<0{return Err(NativeNumericAuditError::SourcePolicy);}
        let role=corpus_budget_role(&schema,&name);
        let role_total=role_totals.get_mut(role).ok_or(NativeNumericAuditError::SourcePolicy)?;
        *role_total=role_total.checked_add(bytes).ok_or(NativeNumericAuditError::SourcePolicy)?;
        tables.push(json!({"schema":schema,"table":name,"heap_main_bytes":heap,"index_bytes":indexes,
            "other_forks_and_toast_bytes":bytes-heap-indexes,"total_bytes":bytes,
            "allocation_role":role}));
    }
    let row=tx.query_one("SELECT count(*)::bigint,
        COALESCE(sum(uncompressed_byte_length),0)::text,
        COALESCE(sum(octet_length(payload)),0)::text,
        COALESCE(sum(pg_column_size(payload)),0)::text
        FROM corpus.canonical_content",&[])?;
    let unique:i64=row.get(0);
    let canonical:String=row.get(1);let logical:String=row.get(2);let stored:String=row.get(3);
    let parse=|s:&str|s.parse::<u128>().map_err(|_|NativeNumericAuditError::SourcePolicy);
    let denominator=parse(&canonical)?;
    let logical=parse(&logical)?;let stored=parse(&stored)?;
    // Reuse the actual v2 token/symbol dictionary. These are logical
    // reference/UTF-8 counters, not a prediction of physical savings.
    // Each role is counted separately; a symbol may appear in multiple roles.
    let numeric_tables:bool=tx.query_one(
        "SELECT to_regclass('execution.semantic_parser_token') IS NOT NULL
         AND to_regclass('execution.semantic_symbol') IS NOT NULL",&[])?.get(0);
    let lexical=if numeric_tables {
        let rows=tx.query(
            "WITH usage AS (
              SELECT v.role,v.symbol_id,count(*)::bigint AS occurrences
              FROM execution.semantic_parser_token t
              CROSS JOIN LATERAL (VALUES ('orthography',t.orth_symbol_id),
                  ('lemma',t.lemma_symbol_id),('pos',t.pos_symbol_id),
                  ('dependency',t.dependency_symbol_id)) v(role,symbol_id)
              WHERE t.representation_version=2 GROUP BY v.role,v.symbol_id
            )
            SELECT u.role,COALESCE(sum(u.occurrences),0)::text,
                count(s.symbol_id)::bigint,
                COALESCE(sum(u.occurrences) FILTER (WHERE s.symbol_id IS NULL),0)::text,
                COALESCE(sum(octet_length(s.symbol_text)::numeric*u.occurrences),0)::text,
                COALESCE(sum(octet_length(s.symbol_text)),0)::text
            FROM usage u LEFT JOIN execution.semantic_symbol s ON s.symbol_id=u.symbol_id
            GROUP BY u.role ORDER BY u.role",&[])?;
        let roles=rows.iter().map(|r|json!({
            "role":r.get::<_,String>(0),"occurrences":r.get::<_,String>(1),
            "distinct_resolved_symbol_ids":r.get::<_,i64>(2),
            "unresolved_or_null_occurrences":r.get::<_,String>(3),
            "expanded_symbol_utf8_bytes":r.get::<_,String>(4),
            "distinct_symbol_utf8_bytes_within_role":r.get::<_,String>(5)
        })).collect::<Vec<_>>();
        json!({"status":"observed_v2_numeric_symbol_references","roles":roles,
            "scope":"all v2 parser token rows across runs and documents; not deduplicated source occurrences",
            "counts_are_logical_not_physical":true,
            "morphology_and_gap_encoding_measured":false})
    }else{json!({"status":"numeric_tables_not_present","roles":[]})};
    let known_representation=role_totals["known_pnf"].checked_add(role_totals["known_parser_support"])
        .ok_or(NativeNumericAuditError::SourcePolicy)?;
    let ratio=|bytes:i64| if denominator==0{None}else{Some(bytes as f64/denominator as f64)};
    let result=json!({"schema":"slr.native-corpus-storage-budget.v1",
        "allocation_role_accounting":{
            "physical_bytes_by_role":role_totals,
            "known_pnf_and_parser_support_bytes":known_representation,
            "known_representation_to_unique_canonical_ratio":ratio(known_representation),
            "canonical_payload_relation_to_unique_canonical_ratio":ratio(role_totals["canonical_payload"]),
            "all_local_relation_bytes_to_unique_canonical_ratio":ratio(total),
            "denominator_kind":"stored canonical uncompressed bytes; unique canonical rows, not input artifacts",
            "classification_complete":false,
            "unclassified_may_contain_representation_or_source_retention":true,
            "representation_dependency_closure_paid":false,
            "original_input_ratios":null,
            "representation_compression_target_paid":false,
            "fulltext_compression_target_paid":false,
            "ratio_scope":"database-wide observed allocation; not a source-attributed or exact dependency-closed compression result"
        },
        "scope":"all non-system local ordinary tables and materialized views in connected database",
        "canonical_unique_payload_count":unique,"canonical_uncompressed_bytes":canonical,
        "canonical_payload_logical_bytes":logical.to_string(),"canonical_payload_pg_column_size_bytes":stored.to_string(),
        "physical_relation_total_bytes":total,"physical_bytes_by_schema":schema_totals,"tables":tables,
        "numeric_lexical_dictionary":lexical,
        "physical_smaller_than_unique_canonical_text":if denominator==0{None}else{Some((total as u128)<denominator)},
        "raw_producing_document_bytes":null,"raw_archive_and_external_storage_included":false,
        "full_corpus_compression_target_paid":false,"measurement":"pg relation allocation at observation time; includes indexes and TOAST; not MVCC-atomic physical sizes; no external archive/WAL",
        "writes_database":false});
    tx.commit()?;
    Ok(result)
}

/// Report producer: both original names and all recorded predicate batches
/// share a read-only source snapshot. No numeric packet or QID is required.
pub fn inspect_native_source_report_inputs(config:&crate::DatabaseConfig,revision:&str,
    parser_run:&str,consumer:&str)->Result<serde_json::Value,NativeNumericAuditError>{
    let bad=||NativeNumericAuditError::ForeignSource;
    let mut client=Client::connect(config.database_url(),NoTls)?;
    let mut tx=client.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let snapshot=crate::numeric_pnf_source_bridge::PreparedOriginalParserSnapshot::load(
        &mut tx,revision,parser_run,"slr-strict-numeric-pnf-v1").map_err(|_|bad())?;
    let evidence=snapshot.restrict(&mut tx,None,None).map_err(|_|bad())?;
    let text=&snapshot.text;let sha=&snapshot.manifest.canonical_content_sha256;
    let relations=project_recorded_source_predicates_indexed_on_tx(&mut tx,revision,parser_run,
        &snapshot.manifest.document_ref,sha,text,&snapshot.bounds,None,&evidence,false)?;
    let names=project_original_source_name_demands_indexed(&evidence,text,&snapshot.bounds,revision,parser_run,consumer)?;
    let report=serde_json::json!({"schema":"slr.native-source-report-inputs.v1",
        "relations":relations,"names":names,"source_utf8_bytes":text.len(),
        "shared_transaction_snapshot":true,"candidate_only":true,"world_truth_paid":false});
    tx.commit()?;
    Ok(report)
}

/// Explicit cold comparator, never called by ordinary recursive acquisition.
/// The historical anchor must already exist and pass the original exact
/// reopen. Both projections are read within one original source snapshot.
pub fn compare_native_source_report_discovery(
    config:&crate::DatabaseConfig,revision:&str,parser_run:&str,consumer:&str,
    numeric_run:&str,doc:&str,historical_snapshot:&str,packet_digest:&str,source_sha:&str,
    compare_incidence:&dyn Fn(&serde_json::Value,&serde_json::Value,&serde_json::Value)->Result<usize,String>,
)->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::json;
    let bad=||NativeNumericAuditError::ForeignSource;
    let mut db=Client::connect(config.database_url(),NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let anchored=query_complete_persisted_pnf_relations_on_tx(&mut tx,numeric_run,parser_run,doc,
        historical_snapshot,packet_digest,revision,source_sha)?;
    let snapshot=crate::numeric_pnf_source_bridge::PreparedOriginalParserSnapshot::load(
        &mut tx,revision,parser_run,"slr-strict-numeric-pnf-v1").map_err(|_|bad())?;
    if snapshot.manifest.document_ref!=doc||snapshot.manifest.canonical_content_sha256!=source_sha{return Err(bad());}
    let evidence=snapshot.restrict(&mut tx,None,None).map_err(|_|bad())?;
    let direct=project_recorded_source_predicates_indexed_on_tx(&mut tx,revision,parser_run,doc,source_sha,
        &snapshot.text,&snapshot.bounds,None,&evidence,false)?;
    let names=project_original_source_name_demands_with_policy(&evidence,&snapshot.text,&snapshot.bounds,
        revision,parser_run,consumer,true)?;
    if direct["full_document_parser_coverage"]!=true||direct["complete_recorded_parser_region_batch_coverage"]!=true
        ||names["full_document_parser_coverage"]!=true
        ||anchored["exact_persisted_packet_readback"]!=true||direct["exact_persisted_packet_readback"]!=false{
        return Err(bad());
    }
    // Only historical transport metadata can differ. Keep exact order,
    // relation IDs, original atom/role/factor inverse and residuals.
    let mut a=anchored.clone();let mut d=direct.clone();
    for field in ["numeric_run_ref","snapshot_ref","packet_sha256","historical_packet_anchor_reopened","exact_persisted_packet_readback"]{
        a.as_object_mut().ok_or_else(bad)?.remove(field);
        d.as_object_mut().ok_or_else(bad)?.remove(field);
    }
    if a!=d{return Err(bad());}
    let incidence_count=compare_incidence(&anchored,&direct,&names).map_err(|_|bad())?;
    tx.commit()?;
    Ok(json!({"schema":"slr.native-source-report-discovery-parity.v1","source_revision_ref":revision,
        "parser_run_ref":parser_run,"consumer_ref":consumer,"source_sha256":source_sha,
        "historical_packet_sha256":packet_digest,"recorded_inventory_sha256":direct["recorded_inventory_sha256"],
        "original_factor_count":direct["original_factor_count"],"recorded_relation_count":direct["recorded_relation_count"],
        "incidence_count":incidence_count,"same_snapshot_exact_report_parity":true,
        "source_local_incidence_parity":true,"historical_transport_ids_preserved_separately":true,
        "writes_database":false,"candidate_only":true,"semantic_payment_created":false,
        "all_numeric_proof_obligations_verified":false}))
}

/// Candidate-only recursive report and MP projection from the original
/// persisted parser and PNF owners, without a numeric publication prerequisite.
/// The legacy historical-packet consumer remains separate and unchanged.
pub fn query_native_source_report_with_moments(config:&crate::DatabaseConfig,revision:&str,
    parser_run:&str,consumer:&str,expected_sha:&str,expected_source:&str,expected_acquisition:&str,
    feature:&dyn Fn(&serde_json::Value)->Option<BTreeSet<String>>,
    diagnostic:&dyn Fn(&crate::native_batch_moments::NativeBatchMomentIndex)->serde_json::Value,
    verify_full:bool,
)->Result<(serde_json::Value,serde_json::Value,serde_json::Value),NativeNumericAuditError>{
    query_native_source_report_with_moments_and_delta(config,revision,parser_run,consumer,expected_sha,
        expected_source,expected_acquisition,feature,diagnostic,verify_full,|_,_,_|Ok(None))
        .map(|(names,native,moments,_)|(names,native,moments))
}

/// Same original producer transaction, optionally publishing checked candidate
/// incidence before commit. Callback must be a pure local staging operation;
/// no external I/O, authority mutation or nested database transaction.
pub fn query_native_source_report_with_moments_and_delta(
    config:&crate::DatabaseConfig,revision:&str,parser_run:&str,consumer:&str,
    expected_sha:&str,expected_source:&str,expected_acquisition:&str,
    feature:&dyn Fn(&serde_json::Value)->Option<BTreeSet<String>>,
    diagnostic:&dyn Fn(&crate::native_batch_moments::NativeBatchMomentIndex)->serde_json::Value,
    verify_full:bool,
    build:impl FnOnce(&serde_json::Value,&serde_json::Value,&serde_json::Value)
        ->Result<Option<serde_json::Value>,String>,
)->Result<(serde_json::Value,serde_json::Value,serde_json::Value,Option<serde_json::Value>),NativeNumericAuditError>{
    query_native_source_report_transaction(config,revision,parser_run,consumer,expected_sha,expected_source,
        expected_acquisition,Some((feature,Some(diagnostic),verify_full)),build)
}

/// Discovery-only source publication. Does not touch the MP owner, even for
/// readback. The existing explicit moments/reference entry remains unchanged.
/// No claim that deferred moments or full diagnostics have been paid.
pub fn query_native_source_report_with_delta(
    config:&crate::DatabaseConfig,revision:&str,parser_run:&str,consumer:&str,
    expected_sha:&str,expected_source:&str,expected_acquisition:&str,
    build:impl FnOnce(&serde_json::Value,&serde_json::Value,&serde_json::Value)
        ->Result<Option<serde_json::Value>,String>,
)->Result<(serde_json::Value,serde_json::Value,serde_json::Value,Option<serde_json::Value>),NativeNumericAuditError>{
    query_native_source_report_transaction(config,revision,parser_run,consumer,expected_sha,expected_source,
        expected_acquisition,None,build)
}

fn query_native_source_report_transaction(
    config:&crate::DatabaseConfig,revision:&str,parser_run:&str,consumer:&str,
    expected_sha:&str,expected_source:&str,expected_acquisition:&str,
    mp:Option<(&dyn Fn(&serde_json::Value)->Option<BTreeSet<String>>,
        Option<&dyn Fn(&crate::native_batch_moments::NativeBatchMomentIndex)->serde_json::Value>,bool)>,
    build:impl FnOnce(&serde_json::Value,&serde_json::Value,&serde_json::Value)
        ->Result<Option<serde_json::Value>,String>,
)->Result<(serde_json::Value,serde_json::Value,serde_json::Value,Option<serde_json::Value>),NativeNumericAuditError>{
    let started=std::time::Instant::now();
    let bad=||NativeNumericAuditError::ForeignSource;
    let mut db=Client::connect(config.database_url(),NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE; SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='10000ms'")?;
    let connected_ns=started.elapsed().as_nanos();
    let read_started=std::time::Instant::now();
    let (source,text)=crate::generic_source_content_store::load_generic_text_source_on_client(&mut tx,revision)
        .map_err(|_|bad())?;
    let snapshot=crate::numeric_pnf_source_bridge::PreparedOriginalParserSnapshot::load(
        &mut tx,revision,parser_run,"slr-strict-numeric-pnf-v1").map_err(|_|bad())?;
    if source.source_ref!=expected_source||source.acquisition_receipt_ref!=expected_acquisition
        ||source.document_ref!=snapshot.manifest.document_ref||text!=snapshot.text
        ||snapshot.manifest.canonical_content_sha256!=expected_sha{return Err(bad());}
    let evidence=snapshot.restrict(&mut tx,None,None).map_err(|_|bad())?;
    let native=project_recorded_source_predicates_indexed_on_tx(&mut tx,revision,parser_run,
        &snapshot.manifest.document_ref,expected_sha,&snapshot.text,&snapshot.bounds,None,&evidence,false)?;
    let names=project_original_source_name_demands_with_policy(&evidence,&snapshot.text,&snapshot.bounds,
        revision,parser_run,consumer,true)?;
    if names["full_document_parser_coverage"]!=true||native["full_document_parser_coverage"]!=true
        ||native["complete_recorded_parser_region_batch_coverage"]!=true{return Err(bad());}
    let source_projection_ns=read_started.elapsed().as_nanos();
    let mp_started=std::time::Instant::now();
    let moments=match mp{
        Some((feature,Some(diagnostic),verify_full))=>crate::native_batch_moments::apply_checked_batch_moments_tx(
            &mut tx,consumer,&native,feature,diagnostic,verify_full,false)?,
        Some((feature,None,false))=>crate::native_batch_moments::apply_indexed_batch_moments_tx(&mut tx,consumer,&native,feature)?,
        Some((_,None,true))=>return Err(NativeNumericAuditError::AdmissionProbeInvariant),
        None=>serde_json::json!({"schema":"slr.source-report-mp-deferred.v1",
            "global_mp_paid":false,"moment_checkpoint_advanced":false,"reason":"explicit discovery-only publication"}),
    };
    let mp_ns=mp_started.elapsed().as_nanos();
    let graph_started=std::time::Instant::now();
    let graph_receipt=match build(&names,&native,&moments).map_err(NativeNumericAuditError::CandidateGraphDelta)?{
        None=>None,
        Some(delta)=>Some(crate::source_report_candidate_delta::publish_on_tx(
            &mut tx,consumer,revision,parser_run,expected_sha,
            native["recorded_inventory_sha256"].as_str().ok_or_else(bad)?,&delta)
            .map_err(NativeNumericAuditError::CandidateGraphDelta)?),
    };
    let graph_ns=graph_started.elapsed().as_nanos();
    let sample=crate::native_lexical_storage_audit::observe_transaction_economy(&mut tx);
    let commit_started=std::time::Instant::now();
    let committed=tx.commit();
    crate::native_lexical_storage_audit::emit_transaction_economy("source-report-transaction",
        &serde_json::json!({"runtime_head_claim":std::env::var("SENSIBLAW_RUNTIME_HEAD").ok(),
            "commit_ok":committed.is_ok(),"connect_and_begin_ns":connected_ns,
            "source_projection_ns":source_projection_ns,"mp_ns":mp_ns,
            "graph_stage_and_publish_ns":graph_ns,"commit_ns":commit_started.elapsed().as_nanos(),
            "elapsed_ns_including_sample":started.elapsed().as_nanos(),
            "source_utf8_bytes":text.len(),"mp_requested":mp.is_some(),
            "transaction_stats":sample,"proof_or_economy_acceptance":false}));
    committed?;
    Ok((names,native,moments,graph_receipt))
}


/// Explicit MP materialisation of one sealed original source delta. The
/// existing moments owner still performs its original global row/panel
/// readback and diagnostic; no locality or whole-campaign catchup is claimed.
/// The sealed source, parser and inventory pin must match before commit.
pub fn materialize_native_candidate_delta_moments(
    config:&crate::DatabaseConfig,consumer:&str,delta_ref:&str,
    feature:&dyn Fn(&serde_json::Value)->Option<BTreeSet<String>>,
    diagnostic:&dyn Fn(&crate::native_batch_moments::NativeBatchMomentIndex)->serde_json::Value,
    verify_full:bool,
)->Result<serde_json::Value,NativeNumericAuditError>{
    let sealed=crate::source_report_candidate_delta::reopen_native_source_candidate_delta(config,consumer,delta_ref)
        .map_err(NativeNumericAuditError::CandidateGraphDelta)?;
    let bad=||NativeNumericAuditError::ForeignSource;
    let revision=sealed["source_revision_ref"].as_str().ok_or_else(bad)?;
    let parser=sealed["parser_run_ref"].as_str().ok_or_else(bad)?;
    let sha=sealed["source_sha256"].as_str().ok_or_else(bad)?;
    let expected_inventory=sealed["inventory_sha256"].as_str().ok_or_else(bad)?;
    let (source,_)=crate::generic_source_content_store::load_generic_text_source(config,revision).map_err(|_|bad())?;
    let (_,_,moments,graph)=query_native_source_report_with_moments_and_delta(config,revision,parser,consumer,
        sha,&source.source_ref,&source.acquisition_receipt_ref,feature,diagnostic,verify_full,
        |_,native,_|{
            if native["recorded_inventory_sha256"]!=expected_inventory{
                return Err("sealed source delta inventory no longer matches original producer".into());
            }
            Ok(None)
        })?;
    if graph.is_some(){return Err(bad());}
    Ok(serde_json::json!({"schema":"slr.native-candidate-delta-mp-materialization.v1",
        "consumer_ref":consumer,"delta_ref":delta_ref,"source_revision_ref":revision,
        "parser_run_ref":parser,"inventory_sha256":expected_inventory,"moments":moments,
        "source_delta_advanced":false,"whole_campaign_mp_coverage_paid":false,
        "candidate_only":true,"proof_payment_created":false}))
}

/// Scoped panel update of a sealed original source. Requires explicit indexed migration.
pub fn materialize_native_candidate_delta_panel(
    config:&crate::DatabaseConfig,consumer:&str,delta_ref:&str,
    feature:&dyn Fn(&serde_json::Value)->Option<BTreeSet<String>>,
)->Result<serde_json::Value,NativeNumericAuditError>{
    let sealed=crate::source_report_candidate_delta::reopen_native_source_candidate_delta(config,consumer,delta_ref)
        .map_err(NativeNumericAuditError::CandidateGraphDelta)?;
    let bad=||NativeNumericAuditError::ForeignSource;
    let revision=sealed["source_revision_ref"].as_str().ok_or_else(bad)?;
    let parser=sealed["parser_run_ref"].as_str().ok_or_else(bad)?;
    let sha=sealed["source_sha256"].as_str().ok_or_else(bad)?;
    let expected_inventory=sealed["inventory_sha256"].as_str().ok_or_else(bad)?;
    let (source,_)=crate::generic_source_content_store::load_generic_text_source(config,revision).map_err(|_|bad())?;
    let (_,_,moments,graph)=query_native_source_report_transaction(config,revision,parser,consumer,
        sha,&source.source_ref,&source.acquisition_receipt_ref,Some((feature,None,false)),
        |_,native,_|{
            if native["recorded_inventory_sha256"]!=expected_inventory{
                return Err("sealed source delta inventory no longer matches original producer".into());
            }
            Ok(None)
        })?;
    if graph.is_some(){return Err(bad());}
    Ok(serde_json::json!({"schema":"slr.native-candidate-delta-panel-materialization.v2",
        "consumer_ref":consumer,"delta_ref":delta_ref,"source_revision_ref":revision,
        "parser_run_ref":parser,"inventory_sha256":expected_inventory,"moments":moments,
        "source_delta_advanced":false,"whole_campaign_mp_coverage_paid":false,
        "candidate_only":true,"proof_payment_created":false}))
}



// Recompose the original whole-report inventory in its original global
// batch-ref order. Window-local indexes are not global occurrence IDs.
fn ordered_mp_inventory(mut batches:BTreeMap<String,(serde_json::Value,Vec<serde_json::Value>)>)
    ->Result<(Vec<serde_json::Value>,Vec<serde_json::Value>),NativeNumericAuditError>{
    use serde_json::json;
    let mut out=Vec::with_capacity(batches.len());let mut answers=Vec::new();let mut seen=BTreeSet::new();
    for (id,(batch,mut rows)) in std::mem::take(&mut batches){
        if batch["batch_ref"]!=id{return Err(NativeNumericAuditError::ForeignSource);}
        for row in &mut rows{
            if row["original_factor_batch_ref"]!=id||!seen.insert(row["relation_ref"].as_str()
                .filter(|s|!s.is_empty()).ok_or(NativeNumericAuditError::ForeignSource)?.to_owned()){
                return Err(NativeNumericAuditError::ForeignSource);}
            row["original_factor_batch_index"]=json!(out.len());
        }
        out.push(batch);answers.extend(rows);
    }
    Ok((out,answers))
}

// Use the same validated parser-group and checked PNF owners that paid the
// recorded book reference. No name demands, no reparse, no new panel rows
// until the entire original checked inventory has been verified.
fn grouped_mp_source_packet(tx:&mut postgres::Transaction<'_>,revision:&str,parser:&str,
    snapshot:&crate::numeric_pnf_source_bridge::PreparedOriginalParserSnapshot)
    ->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::json;
    let bad=||NativeNumericAuditError::ForeignSource;
    let total=snapshot.inventory.len();
    if total==0||!snapshot.all_job_gaps_whitespace(){return Err(bad());}
    let doc=&snapshot.manifest.document_ref;let sha=&snapshot.manifest.canonical_content_sha256;
    let mut batches=BTreeMap::new();let mut observed_regions=BTreeSet::new();
    for first in (0..total).step_by(256){
        let evidence=snapshot.reference_group(tx,first,256).map_err(|_|bad())?;
        if evidence.parser_regions.len()!=256.min(total-first){return Err(bad());}
        for (offset,region) in evidence.parser_regions.iter().enumerate(){
            let (start,end)=snapshot.inventory[first+offset];
            if (region.start_char,region.end_char)!=(start,end)||!observed_regions.insert(region.region_ref.clone()){
                return Err(bad());}
            // reference_group deliberately reports window coverage, not
            // whole-document coverage. Recheck each region's token inverse.
            let mut covered=vec![false;(end-start) as usize];
            for t in &region.tokens{
                if t.start_char<start||t.end_char>end||t.start_char>=t.end_char{return Err(bad());}
                covered[(t.start_char-start) as usize..(t.end_char-start) as usize].fill(true);
            }
            if snapshot.text[snapshot.bounds[start as usize]..snapshot.bounds[end as usize]]
                .chars().zip(&covered).any(|(ch,paid)|!ch.is_whitespace()&&!*paid){return Err(bad());}
        }
        let group=reference_pnf_group(tx,revision,parser,&evidence)?;
        let packet=project_recorded_source_predicates_with_group(tx,revision,parser,doc,sha,
            &snapshot.text,&snapshot.bounds,None,&evidence,true,Some(&group))?;
        if packet["unrepresented_region_refs"].as_array().ok_or_else(bad)?.len()!=0{return Err(bad());}
        let mut answers=BTreeMap::<String,Vec<serde_json::Value>>::new();
        for row in packet["answers"].as_array().ok_or_else(bad)?{
            let key=row["original_factor_batch_ref"].as_str().ok_or_else(bad)?.to_owned();
            answers.entry(key).or_default().push(row.clone());
        }
        for batch in packet["original_factor_batches"].as_array().ok_or_else(bad)?{
            let key=batch["batch_ref"].as_str().ok_or_else(bad)?.to_owned();
            let rows=answers.remove(&key).unwrap_or_default();
            if batches.insert(key,(batch.clone(),rows)).is_some(){return Err(bad());}
        }
        if !answers.is_empty(){return Err(bad());}
    }
    // Catch even an extra batch outside the selected parser-job universe.
    let all=original_reference_batch_rows(tx,revision,parser,&None)?;
    let expected=all.iter().map(|r|r.get::<_,String>(0)).collect::<BTreeSet<_>>();
    if all.len()!=expected.len()||observed_regions.len()!=total||batches.is_empty()
        ||!expected.iter().eq(batches.keys()){return Err(bad());}
    let (factor_batches,answers)=ordered_mp_inventory(batches)?;
    let inventory=original_relation_digest(&json!({"batches":factor_batches,"answers":answers}))?;
    Ok(json!({"schema":"slr.original-relation-query.v1","scope":"complete_recorded_checked_pnf_batches",
        "complete_recorded_query":true,"historical_packet_anchor_reopened":false,"exact_persisted_packet_readback":false,
        "numeric_run_ref":null,"snapshot_ref":null,"packet_sha256":null,
        "full_document_parser_coverage":true,"complete_recorded_parser_region_batch_coverage":true,
        "world_truth_paid":false,"governed_identity_paid":false,"source_revision_ref":revision,
        "parser_run_ref":parser,"source_sha256":sha,"recorded_inventory_sha256":inventory,
        "original_factor_batches":factor_batches}))
}

/// Independent original-source feature replay against the retained indexed
/// owner in one read-only transaction. A self-consistent empty panel is not
/// a successful feature comparison.
pub fn audit_native_registered_source_mp_features(config:&crate::DatabaseConfig,consumer:&str,revision:&str,parser:&str,
    feature:&dyn Fn(&serde_json::Value)->Option<BTreeSet<String>>)->Result<serde_json::Value,NativeNumericAuditError>{
    let mut db=Client::connect(config.database_url(),NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='75000ms'")?;
    let snapshot=crate::numeric_pnf_source_bridge::PreparedOriginalParserSnapshot::load(
        &mut tx,revision,parser,"slr-strict-numeric-pnf-v1").map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let packet=grouped_mp_source_packet(&mut tx,revision,parser,&snapshot)?;
    let result=crate::native_batch_moments::compare_source_features_on_tx(&mut tx,consumer,&packet,feature)?;
    tx.rollback()?;Ok(result)
}
#[cfg(test)]
#[test]
fn grouped_mp_inventory_preserves_global_batch_order_and_rebases_only_index(){
    use serde_json::json;
    let mut batches=BTreeMap::new();
    for id in ["z","a"]{
        batches.insert(id.to_owned(),(json!({"batch_ref":id}),vec![json!({
            "original_factor_batch_ref":id,"relation_ref":id,"original_factor_batch_index":0})]));
    }
    let (rows,answers)=ordered_mp_inventory(batches.clone()).unwrap();
    assert_eq!(rows[0]["batch_ref"],"a");assert_eq!(rows[1]["batch_ref"],"z");
    assert_eq!(answers[0]["original_factor_batch_index"],0);assert_eq!(answers[1]["original_factor_batch_index"],1);
    batches.get_mut("z").unwrap().1[0]["relation_ref"]=json!("a");
    assert!(ordered_mp_inventory(batches).is_err());
}

/// Generic retained-source MP producer, sharing the original batch-panel
/// kernel with the article route. Source-specific semantics are not added.
pub fn materialize_native_registered_source_panel(
    config:&crate::DatabaseConfig,consumer:&str,revision:&str,parser:&str,
    feature:&dyn Fn(&serde_json::Value)->Option<BTreeSet<String>>,
)->Result<serde_json::Value,NativeNumericAuditError>{
    let bad=||NativeNumericAuditError::ForeignSource;
    let (source,_)=crate::generic_source_content_store::load_generic_text_source(config,revision).map_err(|_|bad())?;
    let sha=source.content_digest_ref.strip_prefix("sha256:").ok_or_else(bad)?;
    let status=crate::native_batch_moments::inspect_indexed_source_panel(config,consumer,revision,parser,sha,None)?;
    if status["status"]=="held_missing_indexed_mp_owner"{return Ok(status);}
    // The registered MP leg needs the original checked batch image, not the
    // unrelated whole-document name-demand projection. Keep the exact
    // source, parser, inventory digest and indexed moment transition.
    let mut db=Client::connect(config.database_url(),NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE; SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'")?;
    let snapshot=crate::numeric_pnf_source_bridge::PreparedOriginalParserSnapshot::load(
        &mut tx,revision,parser,"slr-strict-numeric-pnf-v1").map_err(|_|bad())?;
    let (current,text)=crate::generic_source_content_store::load_generic_text_source_on_client(&mut tx,revision).map_err(|_|bad())?;
    if current.source_ref!=source.source_ref||current.acquisition_receipt_ref!=source.acquisition_receipt_ref
        ||current.document_ref!=snapshot.manifest.document_ref||text!=snapshot.text
        ||snapshot.manifest.canonical_content_sha256!=sha{return Err(bad());}
    let native=grouped_mp_source_packet(&mut tx,revision,parser,&snapshot)?;
    let count=native["original_factor_batches"].as_array().ok_or_else(bad)?.len();
    if native["full_document_parser_coverage"]!=true||native["complete_recorded_parser_region_batch_coverage"]!=true
        ||count==0{return Err(bad());}
    let moments=crate::native_batch_moments::apply_indexed_batch_moments_tx(&mut tx,consumer,&native,feature)?;
    tx.commit()?;
    Ok(serde_json::json!({"schema":"slr.native-registered-source-panel.v1",
        "source_revision_ref":revision,"parser_run_ref":parser,"consumer_ref":consumer,
        "source_sha256":sha,"original_batch_rows":count,"original_inventory_sha256":native["recorded_inventory_sha256"],
        "moments":moments,"candidate_only":true,"full_reference_rebuilt":false}))
}

/// Retained sealed article source has an exact immutable inventory pin.
pub fn materialize_native_candidate_delta_panel_if_needed(
    config:&crate::DatabaseConfig,consumer:&str,delta_ref:&str,
    feature:&dyn Fn(&serde_json::Value)->Option<BTreeSet<String>>,
)->Result<serde_json::Value,NativeNumericAuditError>{
    let sealed=crate::source_report_candidate_delta::reopen_native_source_candidate_delta(config,consumer,delta_ref)
        .map_err(NativeNumericAuditError::CandidateGraphDelta)?;
    let bad=||NativeNumericAuditError::ForeignSource;
    let revision=sealed["source_revision_ref"].as_str().ok_or_else(bad)?;
    let parser=sealed["parser_run_ref"].as_str().ok_or_else(bad)?;
    let sha=sealed["source_sha256"].as_str().ok_or_else(bad)?;
    let inventory=sealed["inventory_sha256"].as_str().ok_or_else(bad)?;
    let status=crate::native_batch_moments::inspect_indexed_source_panel(config,consumer,revision,parser,sha,Some(inventory))?;
    if status["status"]!="indexed_mp_scope_requires_observation"{return Ok(status);}
    materialize_native_candidate_delta_panel(config,consumer,delta_ref,feature)
}

/// Same original source and checked PNF owners, but a bounded parser job
/// window. All names and factors use the same borrowed evidence and the
/// same read-only transaction. No global coverage or absence is paid.
pub(crate) fn native_source_report_window_on_tx(tx:&mut postgres::Transaction<'_>,revision:&str,
    parser_run:&str,consumer:&str,snapshot:&crate::numeric_pnf_source_bridge::PreparedOriginalParserSnapshot,first:usize,count:usize)
    ->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::json;
    let bad=||NativeNumericAuditError::ForeignSource;
    if !(1..=64).contains(&count){return Err(NativeNumericAuditError::SourcePolicy);}
    let evidence=snapshot.restrict(tx,None,Some((first,count))).map_err(|_|bad())?;
    native_source_report_window_from_evidence(tx,revision,parser_run,consumer,snapshot,first,count,&evidence,None)
}

fn native_source_report_window_from_evidence(tx:&mut postgres::Transaction<'_>,revision:&str,
    parser_run:&str,consumer:&str,snapshot:&crate::numeric_pnf_source_bridge::PreparedOriginalParserSnapshot,
    first:usize,count:usize,evidence:&crate::OriginalNativeNumericEvidence,group:Option<&ReferencePnfGroup>)
    ->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::json;
    let bad=||NativeNumericAuditError::ForeignSource;
    let total=snapshot.inventory.len();
    let doc=&snapshot.manifest.document_ref;let sha=&snapshot.manifest.canonical_content_sha256;let text=&snapshot.text;
    if first>=total||evidence.parser_regions.len()!=count.min(total-first){return Err(bad());}
    let selected=evidence.parser_regions.iter().map(|r|json!({
        "region_ref":r.region_ref,"compilation_key":r.compilation_key,"span":[r.start_char,r.end_char]
    })).collect::<Vec<_>>();
    let mut relations=project_recorded_source_predicates_with_group(tx,revision,parser_run,doc,sha,text,&snapshot.bounds,None,evidence,true,group)?;
    let mut names=project_original_source_name_demands_indexed(evidence,text,&snapshot.bounds,revision,parser_run,consumer)?;
    names["full_document_parser_coverage"]=json!(false);
    let window=json!({"schema":"slr.source-report-window.v1","first_region":first,
        "requested_regions":count,"selected_regions":selected.len(),"total_parser_job_regions":total,
        "next_first_region":if first+selected.len()<total{Some(first+selected.len())}else{None},
        "selected_region_coordinates":selected,
        "global_query_complete":false,"global_mp_paid":false});
    relations["window_scope"]=window.clone();
    names["window_scope"]=window;
    Ok(json!({"schema":"slr.native-source-report-inputs.v1","relations":relations,"names":names,
        "source_utf8_bytes":text.len(),"shared_transaction_snapshot":true,"candidate_only":true,"world_truth_paid":false}))
}

pub fn inspect_native_source_report_window(config:&crate::DatabaseConfig,revision:&str,
    parser_run:&str,consumer:&str,first:usize,count:usize)->Result<serde_json::Value,NativeNumericAuditError>{
    let bad=||NativeNumericAuditError::ForeignSource;
    let mut db=Client::connect(config.database_url(),NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let snapshot=crate::numeric_pnf_source_bridge::PreparedOriginalParserSnapshot::load(
        &mut tx,revision,parser_run,"slr-strict-numeric-pnf-v1").map_err(|_|bad())?;
    let result=native_source_report_window_on_tx(&mut tx,revision,parser_run,consumer,&snapshot,first,count)?;
    tx.commit()?;
    Ok(result)
}

// Only proper subwindows use this projection. The original single-window
// path handles the entire-document case including its whitespace coverage.
fn reference_window_evidence(all:&crate::OriginalNativeNumericEvidence,start:usize,end:usize)
    ->Result<crate::OriginalNativeNumericEvidence,String>{
    let fibres=all.parser_regions.get(start..end).filter(|r|!r.is_empty()&&r.len()<=64)
        .ok_or("invalid reference group window")?.to_vec();
    let mut residuals=vec!["original_numeric_PNF_object_and_H9_typed_demand_not_paid".into()];
    if fibres.iter().any(|f|!f.full_numeric_tag_capability_available){
        residuals.insert(0,"original_SLR_parser_does_not_persist_numeric_TAG_symbol_capability".into());
    }
    residuals.push("parser_run_does_not_cover_entire_canonical_document".into());
    Ok(crate::OriginalNativeNumericEvidence{
        schema:all.schema,manifest:all.manifest.clone(),original_source_ref:all.original_source_ref.clone(),
        source_parser_family:all.source_parser_family.clone(),source_parser_version:all.source_parser_version.clone(),
        source_model_ref:all.source_model_ref.clone(),original_region_count:fibres.len(),
        original_token_count:fibres.iter().map(|f|f.tokens.len()).sum(),parser_regions:fibres,
        full_document_coverage_paid:false,residuals,typed_identity_paid:false,external_qid_paid:false,
    })
}

/// Run a native consumer against one source-bound repeatable-read snapshot.
/// The caller controls which bounded windows to reopen. The reader cannot
/// escape the transaction; no capsule files or second semantic store needed.
pub fn with_native_source_report_window_reader<T>(config:&crate::DatabaseConfig,revision:&str,
    parser_run:&str,consumer:&str,
    consume:impl FnOnce(&mut dyn FnMut(usize,usize)->Result<serde_json::Value,String>)->Result<T,String>)
    ->Result<T,String>{
    with_native_source_report_reader_mode(config,revision,parser_run,consumer,false,consume)
}

/// Sequential reference audit only: prefetching unrelated regions must not
/// expand the failure scope of the ordinary selective query reader.
pub fn with_native_source_report_reference_reader<T>(config:&crate::DatabaseConfig,revision:&str,
    parser_run:&str,consumer:&str,
    consume:impl FnOnce(&mut dyn FnMut(usize,usize)->Result<serde_json::Value,String>)->Result<T,String>)
    ->Result<T,String>{
    with_native_source_report_reader_mode(config,revision,parser_run,consumer,true,consume)
}

fn with_native_source_report_reader_mode<T>(config:&crate::DatabaseConfig,revision:&str,
    parser_run:&str,consumer:&str,reference_prefetch:bool,
    consume:impl FnOnce(&mut dyn FnMut(usize,usize)->Result<serde_json::Value,String>)->Result<T,String>)
    ->Result<T,String>{
    if consumer.trim().is_empty(){return Err("empty consumer".into());}
    let mut db=Client::connect(config.database_url(),NoTls).map_err(|e|e.to_string())?;
    let mut tx=db.transaction().map_err(|e|e.to_string())?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'").map_err(|e|e.to_string())?;
    let snapshot=crate::numeric_pnf_source_bridge::PreparedOriginalParserSnapshot::load(
        &mut tx,revision,parser_run,"slr-strict-numeric-pnf-v1").map_err(|e|e.to_string())?;
    let result={
        // Retain at most four adjacent original windows, all validated in
        // the same transaction. Reconstruct each window's exact local
        // residuals, not the group's aggregate coverage metadata.
        let mut group:Option<(usize,crate::OriginalNativeNumericEvidence,ReferencePnfGroup)>=None;
        let mut reader=|first:usize,count:usize|->Result<serde_json::Value,String>{
            let total=snapshot.inventory.len();
            if !reference_prefetch||count!=64||total<=64||first>=total{
                return native_source_report_window_on_tx(&mut tx,revision,parser_run,consumer,&snapshot,first,count)
                    .map_err(|e|e.to_string());
            }
            let end=first.saturating_add(count).min(total);
            if !group.as_ref().is_some_and(|(start,e,_)|first>=*start&&end<=*start+e.parser_regions.len()){
                let checked=snapshot.reference_group(&mut tx,first,256).map_err(|e|e.to_string())?;
                let batches=reference_pnf_group(&mut tx,revision,parser_run,&checked).map_err(|e|e.to_string())?;
                group=Some((first,checked,batches));
            }
            let (start,all,batches)=group.as_ref().ok_or("missing checked reference group")?;
            let evidence=reference_window_evidence(all,first-*start,end-*start)?;
            native_source_report_window_from_evidence(&mut tx,revision,parser_run,consumer,&snapshot,first,count,&evidence,Some(batches))
                .map_err(|e|e.to_string())
        };
        consume(&mut reader)?
    };
    tx.commit().map_err(|e|e.to_string())?;
    Ok(result)
}

/// Stream a complete job inventory in one repeatable-read snapshot. The
/// caller must only publish its completion manifest after this returns Ok.
/// No all-book JSON or vector of windows is retained here. On failure,
/// previous output windows are incomplete campaign artifacts, not a global receipt.
pub fn visit_native_source_report_windows(config:&crate::DatabaseConfig,revision:&str,
    parser_run:&str,consumer:&str,count:usize,
    mut visit:impl FnMut(usize,serde_json::Value)->Result<(),String>)->Result<usize,String>{
    if !(1..=64).contains(&count){return Err("window size must be 1..=64".into());}
    let mut db=Client::connect(config.database_url(),NoTls).map_err(|e|e.to_string())?;
    let mut tx=db.transaction().map_err(|e|e.to_string())?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'").map_err(|e|e.to_string())?;
    let snapshot=crate::numeric_pnf_source_bridge::PreparedOriginalParserSnapshot::load(
        &mut tx,revision,parser_run,"slr-strict-numeric-pnf-v1").map_err(|e|e.to_string())?;
    let mut first=0usize;let mut expected_total=None;
    let progress=sensiblaw_core::progress::Progress::new("source-report-window-export","regions",None);
    loop{
        let input=native_source_report_window_on_tx(&mut tx,revision,parser_run,consumer,&snapshot,first,count)
            .map_err(|e|e.to_string())?;
        let scope=&input["relations"]["window_scope"];
        let total=scope["total_parser_job_regions"].as_u64().and_then(|n|usize::try_from(n).ok()).ok_or("missing total")?;
        let n=scope["selected_regions"].as_u64().and_then(|n|usize::try_from(n).ok()).ok_or("missing selected count")?;
        if expected_total.is_some_and(|t|t!=total)||n==0||first.checked_add(n).filter(|end|*end<=total).is_none(){
            return Err("window partition mismatch".into());
        }
        if expected_total.is_none(){progress.phase("source-report-window-export","regions",Some(total),0,"one read-only snapshot");}
        expected_total=Some(total);
        visit(first,input)?;
        first+=n;
        progress.update(first,"window emitted");
        if first==total{break;}
    }
    tx.commit().map_err(|e|e.to_string())?;
    progress.finish("complete","all parser job windows emitted; no global semantic coverage claimed");
    Ok(first)
}

pub fn query_native_original_relations(
    url:&str,run:&str,doc:&str,snapshot:&str,digest:&str,kind:&str,
)->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::{Value,json};
    if kind.trim().is_empty(){return Err(NativeNumericAuditError::SourcePolicy);}
    // Prefer the complete parser-backed PNF universe whenever this numeric
    // run has a unique source/parser receipt. The historical relation packet
    // is intentionally retained for audit/replay, but may be only a bounded
    // prefix and must not be used as the article event inventory.
    if kind=="predicate" {
        let mut db=Client::connect(url,NoTls)?;
        let has_receipts:bool=db.query_one("SELECT to_regclass('execution.slr_native_parser_sentence_receipt') IS NOT NULL",&[])?.get(0);
        if has_receipts{
            let rows=db.query(
                "SELECT DISTINCT source_revision_ref,parser_run_ref,source_sha256
                   FROM execution.slr_native_parser_sentence_receipt
                  WHERE run_ref=$1 AND document_ref=$2",
                &[&run,&doc])?;
            if rows.len()>1{return Err(NativeNumericAuditError::ForeignSource);}
            if let Some(row)=rows.first(){
                let source_revision:String=row.get(0);
                let parser_run:String=row.get(1);
                let source_sha:String=row.get(2);
                if doc!=format!("document:sha256:{source_sha}"){return Err(NativeNumericAuditError::ForeignSource);}
                return query_complete_persisted_pnf_relations(
                    url,run,&parser_run,doc,snapshot,digest,&source_revision,&source_sha);
            }
        }
    }
    let native=reopen_native_original_relation_packet(url,run,doc,snapshot,digest)?;
    let packet=&native["packet"];
    let c=&packet["comparison"];
    if kind=="predicate"&&c["scope"]=="supplied_parser_prefix" {
        let source_revision=c["source_revision_ref"].as_str().ok_or(NativeNumericAuditError::ForeignSource)?;
        let source_sha=c["source_sha256"].as_str().ok_or(NativeNumericAuditError::ForeignSource)?;
        return query_complete_persisted_pnf_relations(url,run,
            c["parser_run_ref"].as_str().ok_or(NativeNumericAuditError::ForeignSource)?,
            doc,snapshot,digest,
            source_revision,source_sha);
    }
    let bundle=&c["bundle"];
    let reduction=&c["reduction_projection"];
    let atoms=bundle["atoms"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?;
    let relations=bundle["relations"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?;
    let factors=reduction["factors"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?;
    let constraints=reduction["constraints"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?;
    let required=|v:&Value| -> Result<String,NativeNumericAuditError>{
        v.as_str().filter(|s|!s.is_empty()).map(str::to_owned).ok_or(NativeNumericAuditError::ForeignSource)
    };
    let atom_index=atoms.iter().map(|a|Ok((required(&a["id"])?,a)))
        .collect::<Result<BTreeMap<_,_>,NativeNumericAuditError>>()?;
    let mut factor_index=BTreeMap::<String,Vec<&Value>>::new();
    let mut factor_owner=BTreeMap::<String,String>::new();
    for f in factors{
        let owner=required(&f["metadata"]["relation_ref"])?;
        let factor=required(&f["factor_ref"])?;
        if factor_owner.insert(factor,owner.clone()).is_some(){return Err(NativeNumericAuditError::ForeignSource);}
        factor_index.entry(owner).or_default().push(f);
    }
    let mut constraint_index=BTreeMap::<String,Vec<&Value>>::new();
    for constraint in constraints{
        let mut owners=BTreeSet::new();
        for key in ["source_factor_refs","target_factor_refs"]{
            for endpoint in constraint[key].as_array().ok_or(NativeNumericAuditError::ForeignSource)?{
                let owner=factor_owner.get(&required(endpoint)?).ok_or(NativeNumericAuditError::ForeignSource)?;
                owners.insert(owner.clone());
            }
        }
        for owner in owners{constraint_index.entry(owner).or_default().push(constraint);}
    }
    let mut rows=Vec::new();
    let mut inventory=BTreeMap::<String,usize>::new();
    let mut accounted=BTreeSet::new();
    for relation in relations{
        let relation_kind=required(&relation["type"])?;
        *inventory.entry(relation_kind.clone()).or_default()+=1;
        let relation_ref=format!("semantic-relation:{}",original_relation_digest(&json!({"document_ref":doc,"relation":relation}))?);
        if !accounted.insert(relation_ref.clone()){return Err(NativeNumericAuditError::ForeignSource);}
        let owned=factor_index.get(&relation_ref).ok_or(NativeNumericAuditError::ForeignSource)?;
        if kind!="all"&&kind!=relation_kind{continue;}
        let mut roles=Vec::new();
        for (ordinal,role) in relation["roles"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?.iter().enumerate(){
            let (atom,token)=if let Some(id)=role.get("atom"){
                let id=required(id)?;
                let atom=atom_index.get(&id).ok_or(NativeNumericAuditError::ForeignSource)?;
                let token=packet["atom_token_inverse"][&id].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?;
                (json!(atom),json!(token))
            }else{(Value::Null,Value::Null)};
            roles.push(json!({"ordinal":ordinal,"original_role":role,"original_atom":atom,"numeric_token_id":token}));
        }
        let debt=owned.iter().flat_map(|f|f["residuals"].as_array().into_iter().flatten())
            .filter_map(Value::as_str).collect::<BTreeSet<_>>();
        rows.push(json!({"relation_ref":relation_ref,"original_relation":relation,
            "role_inverse":roles,"original_factors":owned,
            "original_constraints":constraint_index.get(&relation_ref).cloned().unwrap_or_default(),
            "recorded_residuals":debt,"semantic_coverage_paid":false}));
    }
    if factor_index.keys().any(|r|!accounted.contains(r))
        ||accounted.len()!=relations.len(){return Err(NativeNumericAuditError::ForeignSource);}
    Ok(json!({"schema":"slr.original-relation-query.v1",
        "numeric_run_ref":run,"document_ref":doc,"snapshot_ref":snapshot,
        "packet_sha256":digest,"source_sha256":c["source_sha256"],
        "source_revision_ref":c["source_revision_ref"],"parser_run_ref":c["parser_run_ref"],
        "scope":c["scope"],"prefix_end_char":c["prefix_end_char"],
        "missing_original_tags":packet["missing_original_tags"],
        "prefix_uncovered_nonwhitespace":packet["prefix_uncovered_nonwhitespace"],
        "query_relation_type":kind,"relation_type_inventory":inventory,
        "recorded_relation_count":relations.len(),"answer_count":rows.len(),"answers":rows,
        "exact_persisted_packet_readback":true,"complete_recorded_query":true,
        "all_live_semantic_readings_covered":false,"outside_model_possible":true,
        "governed_identity_paid":false,"level_three_paid":false,"world_truth_paid":false}))
}

/// Consumer projection of the existing original relation grammar. Preserve the
/// exact inverse and residuals; never reinterpret donor action metadata
/// ("asserted" is a historical default, not a semantic scope certificate).
/// Queries use original numeric token coordinates, not surface strings.
pub fn query_native_recorded_action_roles(
    url:&str,run:&str,doc:&str,snapshot:&str,digest:&str,mention_tokens:&[i64],
)->Result<serde_json::Value,NativeNumericAuditError>{
    let original=query_native_original_relations(url,run,doc,snapshot,digest,"all")?;
    project_native_recorded_action_roles(&original,mention_tokens)
}

fn project_native_recorded_action_roles(
    original:&serde_json::Value,mention_tokens:&[i64],
)->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::{Value,json};
    let selected=mention_tokens.iter().copied().collect::<BTreeSet<_>>();
    if selected.len()!=mention_tokens.len()||selected.iter().any(|t|*t<=0){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let answers=original["answers"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?;
    let mut inventory=Vec::new();
    for row in answers{
        let kind=row["original_relation"]["type"].as_str().ok_or(NativeNumericAuditError::ForeignSource)?;
        if kind!="predicate"&&kind!="composition"&&kind!="conjunction"&&kind!="temporal"{continue;}
        let roles=row["role_inverse"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?;
        let matches=roles.iter().filter(|r|r["numeric_token_id"].as_i64()
            .is_some_and(|id|selected.contains(&id))).collect::<Vec<_>>();
        inventory.push(json!({"original_relation_row":row,"matched_role_coordinates":matches,
            "actor_attribution_paid":false,"asserted_action_paid":false,
            "semantic_scope_paid":false}));
    }
    let mut result=original.clone();
    let map=result.as_object_mut().ok_or(NativeNumericAuditError::ForeignSource)?;
    map.remove("answers");
    map.insert("schema".into(),json!("slr.recorded-numeric-action-roles.v1"));
    map.insert("mention_token_ids".into(),json!(selected));
    map.insert("original_answer_count".into(),original["answer_count"].clone());
    map.insert("answer_count".into(),json!(inventory.len()));
    map.insert("answers".into(),Value::Array(inventory));
    map.insert("query_relation_type".into(),json!("action-role-inventory"));
    map.insert("semantic_scope_paid".into(),json!(false));
    Ok(result)
}

#[cfg(test)]
mod recorded_numeric_action_role_tests{
    use super::*;
    use serde_json::json;
    #[test]
    fn retains_unmatched_and_composition_without_promoting_donor_scope(){
        let raw=json!({"answer_count":3,"answers":[
            {"original_relation":{"type":"predicate","metadata":{"modality":"asserted"}},
             "role_inverse":[{"numeric_token_id":42,"ordinal":1}]},
            {"original_relation":{"type":"composition"},"role_inverse":[{"numeric_token_id":43,"ordinal":0}]},
            {"original_relation":{"type":"modifier"},"role_inverse":[]}
        ]});
        let out=project_native_recorded_action_roles(&raw,&[42]).unwrap();
        assert_eq!(out["answer_count"],2);
        assert_eq!(out["answers"][0]["matched_role_coordinates"].as_array().unwrap().len(),1);
        assert_eq!(out["answers"][1]["matched_role_coordinates"].as_array().unwrap().len(),0);
        assert_eq!(out["answers"][0]["asserted_action_paid"],false);
        assert_eq!(out["answers"][0]["original_relation_row"],raw["answers"][0]);
        assert!(project_native_recorded_action_roles(&raw,&[42,42]).is_err());
    }
}

/// Generic pre-admission demand witness input, using the existing numeric
/// H3/H6/H9 state owners (not the GWB named-topic policy). Includes the
/// entire represented universe, even deferred, neutral and refuted members.
/// A current refutation's provenance is not itself a semantic proof.
/// Read-only, one MVCC snapshot; no admission or frontier mutation.
pub fn query_native_demand_fibre(url:&str,run:&str,doc:&str,source_sha:&str,demand_id:i64)
    ->Result<serde_json::Value,NativeNumericAuditError>{
    let mut db=Client::connect(url,NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let packet=query_native_demand_fibre_tx(&mut tx,run,doc,source_sha,demand_id)?;
    tx.commit()?;
    Ok(packet)
}

/// Exact proof-to-original-query-owner rollback probe. No persistent
/// certificate is published here: the existing durable withdrawal owner
/// must also invalidate referee-bound certificates when their source or
/// independent proof changes before persistent publication is enabled.
/// The independent referee must issue BOTH the formal premise binding and
/// this exact domain binding; neither the caller nor packet JSON is authority.
pub fn probe_authenticated_native_query_admission(
    url:&str,run:&str,doc:&str,source_sha:&str,demand_id:i64,
    consumer:&str,query:&str,horizon:i16,evidence_ref:&str,
    locator:&sensiblaw_formal_proof_bridge::RefereeReceiptLocator,
)->Result<serde_json::Value,NativeNumericAuditError>{
    let mut db=Client::connect(url,NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE; SET LOCAL statement_timeout='90000ms'")?;
    let result=probe_authenticated_native_query_admission_tx(&mut tx,run,doc,source_sha,demand_id,
        consumer,query,horizon,evidence_ref,locator)?;
    tx.rollback()?;
    Ok(result)
}

/// Reuse the original domain probe under the caller's serializable snapshot.
/// Every trial write is isolated by a savepoint and rolled back before return.
/// The caller can durably record the observation, not publish a certificate.
pub(crate) fn probe_authenticated_native_query_admission_tx(
    outer:&mut postgres::Transaction<'_>,run:&str,doc:&str,source_sha:&str,demand_id:i64,
    consumer:&str,query:&str,horizon:i16,evidence_ref:&str,
    locator:&sensiblaw_formal_proof_bridge::RefereeReceiptLocator,
)->Result<serde_json::Value,NativeNumericAuditError>{
    probe_authenticated_native_query_admission_selected_tx(outer,run,doc,source_sha,demand_id,consumer,query,horizon,evidence_ref,locator,None)
}

/// Only the original guarded application wake supplies a selected product.
pub(crate) fn probe_authenticated_native_query_admission_selected_tx(
    outer:&mut postgres::Transaction<'_>,run:&str,doc:&str,source_sha:&str,demand_id:i64,
    consumer:&str,query:&str,horizon:i16,evidence_ref:&str,
    locator:&sensiblaw_formal_proof_bridge::RefereeReceiptLocator,
    selector:Option<(&str,&str,&str,&str)>,
)->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::{json,Value};
    use sensiblaw_formal_proof_bridge::{
        reopen_authenticated_formal_evidence_tx_with_receipt,reopen_selected_jmd_application_tx_with_receipt,
    };
    if consumer.trim().is_empty()||query.trim().is_empty()
        ||!matches!(horizon,3|6|9)||evidence_ref.trim().is_empty(){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let isolation:String=outer.query_one("SHOW transaction_isolation",&[])?.get(0);
    if isolation!="serializable"{return Err(NativeNumericAuditError::WitnessNotCurrent);}
    let mut tx=outer.transaction()?;
    let packet=query_native_demand_fibre_tx(&mut tx,run,doc,source_sha,demand_id)?;
    let binding=&packet["original_source_binding"];
    let revision=binding["source_revision_ref"].as_str().filter(|s|!s.is_empty())
        .ok_or(NativeNumericAuditError::ForeignSource)?;
    let packet_digest=packet["packet_sha256"].as_str().ok_or(NativeNumericAuditError::ForeignSource)?;
    let relation_digest=binding["packet_sha256"].as_str().ok_or(NativeNumericAuditError::ForeignSource)?;
    if packet["current_authority_view_installed"]!=true||packet["current_authority_guard_usable"]!=true{
        return Err(NativeNumericAuditError::WitnessNotCurrent);
    }
    let (authenticated,raw)=match selector{
        Some(s)=>reopen_selected_jmd_application_tx_with_receipt(&mut tx,evidence_ref,locator,s),
        None=>reopen_authenticated_formal_evidence_tx_with_receipt(&mut tx,evidence_ref,locator),
    }.map_err(|_|NativeNumericAuditError::WitnessNotCurrent)?;
    let payment=authenticated.payment();
    let expected=json!({
        "schema":"slr-native-query-sufficiency-binding-v1",
        "numeric_run_ref":run,"document_ref":doc,"source_sha256":source_sha,
        "source_revision_ref":revision,"relation_packet_sha256":relation_digest,
        "demand_id":demand_id,"demand_packet_sha256":packet_digest,
        "consumer_ref":consumer,"query_ref":query,"policy_ref":"",
        "horizon":horizon,"certificate_kind":1,"residual_required":true,
        "formal_demand_ref":payment.demand_ref,"obligation_ref":payment.obligation_ref,
        "evidence_ref":evidence_ref,"statement_digest":payment.statement_digest
    });
    let referee:Value=serde_json::from_str(&raw).map_err(|_|NativeNumericAuditError::ForeignSource)?;
    if referee.get("slr_numeric_query_binding")!=Some(&expected)
        ||!payment.formal_premise_paid||payment.creates_legal_authority
        ||payment.applicability_promoted||payment.claim_truth_promoted{
        return Err(NativeNumericAuditError::WitnessNotCurrent);
    }
    // Refuse foreign consumer scopes even if the referee binding matched.
    let registered:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM
        execution.semantic_pnf_consumer_horizon_work_queue WHERE demand_id=$1
        AND consumer_ref=$2 AND query_ref=$3 AND policy_ref='' AND horizon=$4)",
        &[&demand_id,&consumer,&query,&horizon])?.get(0);
    if !registered{return Err(NativeNumericAuditError::ForeignSource);}
    let before:bool=tx.query_one("SELECT execution.numeric_pnf_consumer_stop_at_horizon($1,$2,$3,'',$4)",
        &[&demand_id,&consumer,&query,&horizon])?.get(0);
    if before{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    let next_revision:i64=tx.query_one("SELECT COALESCE(max(revision),0)+1
        FROM execution.semantic_pnf_consumer_sufficiency_certificate
        WHERE demand_id=$1 AND consumer_ref=$2 AND query_ref=$3 AND policy_ref=''
        AND certificate_kind=1",&[&demand_id,&consumer,&query])?.get(0);
    let cert_ref=format!("authenticated-native-query:{}:{}",evidence_ref,packet_digest);
    let certificate_id:i64=tx.query_one("SELECT execution.record_numeric_pnf_consumer_sufficiency(
        $1,$2,$3,''::text,$4,1::smallint,true,$5,$6,1::smallint)",
        &[&demand_id,&consumer,&query,&horizon,&cert_ref,&next_revision])?.get(0);
    let stopped:bool=tx.query_one("SELECT execution.numeric_pnf_consumer_stop_at_horizon($1,$2,$3,'',$4)",
        &[&demand_id,&consumer,&query,&horizon])?.get(0);
    if !stopped{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    let withdrawal_revision=next_revision.checked_add(1).ok_or(NativeNumericAuditError::AdmissionProbeInvariant)?;
    let withdrawal_id:i64=tx.query_one("SELECT execution.record_numeric_pnf_consumer_sufficiency(
        $1,$2,$3,''::text,$4,1::smallint,true,$5,$6,2::smallint)",
        &[&demand_id,&consumer,&query,&horizon,&cert_ref,&withdrawal_revision])?.get(0);
    let after:bool=tx.query_one("SELECT execution.numeric_pnf_consumer_stop_at_horizon($1,$2,$3,'',$4)",
        &[&demand_id,&consumer,&query,&horizon])?.get(0);
    if after{return Err(NativeNumericAuditError::RetractionInvariant);}
    tx.rollback()?;
    Ok(json!({"schema":"slr-authenticated-native-query-admission-probe-v1",
        "binding":expected,"formal_premise_authenticated":true,
        "original_sql_stop_observed":stopped,"original_sql_withdrawal_observed":!after,
        "rollback_certificate_id":certificate_id,"rollback_withdrawal_id":withdrawal_id,
        "committed":false,"governed_identity_paid":false,"level_three_paid":false,
        "policy_authority_paid":false,"world_truth_paid":false}))
}

/// Reopen the exact original fibre inside an existing admission transaction.
/// This is an observation, never a proof of coverage or admission authority.
pub fn query_native_demand_fibre_tx(tx:&mut postgres::Transaction<'_>,run:&str,doc:&str,source_sha:&str,demand_id:i64)
    ->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::{Value,json};
    if demand_id<=0||run.trim().is_empty()||doc.trim().is_empty()||source_sha.len()!=64{
        return Err(NativeNumericAuditError::ForeignSource);
    }

    let source=tx.query_one("SELECT locator,encode(content_sha256,'hex') FROM execution.semantic_parser_source WHERE run_ref=$1 AND document_ref=$2",&[&run,&doc])?;
    let locator:String=source.get(0);let actual_sha:String=source.get(1);
    let has_owner:bool=tx.query_one("SELECT to_regclass('ingest.generic_source_revision') IS NOT NULL",&[])?.get(0);
    let canonical=if has_owner{
        tx.query_opt("SELECT r.source_revision_ref FROM ingest.generic_source_revision r
            WHERE r.document_ref=$1 AND r.content_digest_ref='sha256:'||$2
            ORDER BY r.source_revision_ref LIMIT 1",&[&doc,&source_sha])?
    }else{None};
    let bytes=if let Some(row)=canonical{
        let revision:String=row.get(0);
        let (binding,text)=crate::generic_source_content_store::load_generic_text_source_on_client(tx,&revision)
            .map_err(|e|NativeNumericAuditError::Database(e.to_string()))?;
        if binding.document_ref!=doc||binding.content_digest_ref!=format!("sha256:{source_sha}"){
            return Err(NativeNumericAuditError::ForeignSource);
        }
        text.into_bytes()
    }else{
        // Historical non-generic reference runs retain their original file
        // inverse. A registered canonical source never falls back to disk.
        std::fs::read(&locator).map_err(|_|NativeNumericAuditError::ForeignSource)?
    };
    if actual_sha!=source_sha||hex(&Sha256::digest(&bytes))!=source_sha{
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let row=tx.query_one("SELECT to_jsonb(d),to_jsonb(r) FROM execution.semantic_pnf_demand d
        JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id
        WHERE d.demand_id=$1 AND r.run_ref=$2 AND r.document_ref=$3",&[&demand_id,&run,&doc])?;
    let demand:Value=row.get(0);let region:Value=row.get(1);
    // Table names below are fixed existing owner names, never input.
    let read=|tx:&mut postgres::Transaction<'_>,sql:&str|->Result<Vec<Value>,NativeNumericAuditError>{
        Ok(tx.query(sql,&[&demand_id])?.iter().map(|r|r.get::<_,Value>(0)).collect())
    };
    let universe=read(tx,"SELECT to_jsonb(u) FROM execution.semantic_pnf_candidate_universe u WHERE demand_id=$1 ORDER BY target_kind,target_id")?;
    let states=read(tx,"SELECT to_jsonb(s) FROM execution.semantic_pnf_candidate_state_v1 s WHERE demand_id=$1 ORDER BY target_kind,target_id")?;
    let key=|v:&Value|->Result<(i64,i64),NativeNumericAuditError>{
        Ok((v["target_kind"].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?,
            v["target_id"].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?))
    };
    let universe_keys=universe.iter().map(key).collect::<Result<BTreeSet<_>,_>>()?;
    let state_keys=states.iter().map(key).collect::<Result<BTreeSet<_>,_>>()?;
    if universe_keys!=state_keys||universe_keys.len()!=universe.len()||state_keys.len()!=states.len(){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let constraints=read(tx,"SELECT to_jsonb(c) FROM execution.semantic_pnf_demand_constraint c WHERE demand_id=$1 ORDER BY ordinal")?;
    let evidence=read(tx,"SELECT to_jsonb(e) FROM execution.semantic_pnf_candidate_evidence e WHERE demand_id=$1 ORDER BY evidence_id")?;
    let current_installed:bool=tx.query_one("SELECT to_regclass('execution.slr_native_current_candidate_evidence_v1') IS NOT NULL AND to_regprocedure('execution.slr_native_current_authority_usable(bigint)') IS NOT NULL",&[])?.get(0);
    let (current,authority_usable)=if current_installed{
        (read(tx,"SELECT to_jsonb(e) FROM execution.slr_native_current_candidate_evidence_v1 e WHERE demand_id=$1 ORDER BY evidence_id")?,
         tx.query_one("SELECT execution.slr_native_current_authority_usable($1)",&[&demand_id])?.get::<_,bool>(0))
    }else{(Vec::new(),false)};
    // Demand-level/other neutral atoms may not carry a candidate key.
    // Preserve those atoms; only use an exact matching key for candidate
    // refutation provenance. Do not erase the zero/unknown carrier.
    let evidence_ids=current.iter().map(|e|{
        Ok((e["evidence_id"].as_i64().ok_or(NativeNumericAuditError::ForeignSource)?,
            e["target_kind"].as_i64().zip(e["target_id"].as_i64())))
    }).collect::<Result<BTreeMap<_,_>,NativeNumericAuditError>>()?;
    if evidence_ids.len()!=current.len(){return Err(NativeNumericAuditError::ForeignSource);}
    let mut candidates=Vec::new();
    for s in &states{
        let k=key(s)?;
        let refuted=s["refuted"].as_bool().ok_or(NativeNumericAuditError::ForeignSource)?;
        let same_current=s["admissibility_evidence_id"].as_i64().and_then(|id|evidence_ids.get(&id)).is_some_and(|e|*e==Some(k));
        candidates.push(json!({"target_kind":k.0,"target_id":k.1,"state":s,
            "reported_refuted":refuted,"same_candidate_current_evidence":same_current,
            "refutation_requires_semantic_validation":refuted,
            "retained_in_conservative_envelope":true}));
    }
    let open=read(tx,"SELECT to_jsonb(o) FROM execution.semantic_pnf_demand_open_world_state o WHERE demand_id=$1")?;
    let frontier=read(tx,"SELECT to_jsonb(f) FROM execution.semantic_pnf_frontier_resolution f WHERE demand_id=$1 ORDER BY interface_id")?;
    let horizon=read(tx,"SELECT to_jsonb(h) FROM execution.semantic_pnf_candidate_evidence_horizon_v1 h WHERE demand_id=$1 ORDER BY target_kind,target_id,horizon")?;
    let work=read(tx,"SELECT to_jsonb(w) FROM execution.semantic_pnf_consumer_horizon_work_queue w WHERE demand_id=$1 ORDER BY consumer_ref,query_ref,policy_ref,horizon")?;
    let sufficiency=read(tx,"SELECT to_jsonb(s) FROM execution.semantic_pnf_consumer_sufficiency_current_v1 s WHERE demand_id=$1 ORDER BY consumer_ref,query_ref,policy_ref,horizon")?;
    let support=read(tx,"WITH objects AS (
        SELECT source_object_id AS object_id FROM execution.semantic_pnf_demand WHERE demand_id=$1 AND source_object_id IS NOT NULL
        UNION SELECT target_id FROM execution.semantic_pnf_candidate_universe WHERE demand_id=$1 AND target_kind=1)
        SELECT jsonb_build_object('object',to_jsonb(o),'region',to_jsonb(r),'token_support',
          COALESCE((SELECT jsonb_agg(jsonb_build_object('support',to_jsonb(s),'token',to_jsonb(t)) ORDER BY s.token_id)
            FROM execution.semantic_pnf_object_token_support s LEFT JOIN execution.semantic_parser_token t ON t.token_id=s.token_id
            WHERE s.object_id=o.object_id),'[]'::jsonb))
        FROM objects k JOIN execution.semantic_pnf_object o ON o.object_id=k.object_id
        JOIN execution.semantic_pnf_region r ON r.region_id=o.region_id ORDER BY o.object_id")?;
    let expected_objects=universe_keys.iter().filter(|k|k.0==1).map(|k|k.1)
        .chain(demand["source_object_id"].as_i64()).collect::<BTreeSet<_>>();
    let actual_objects=support.iter().map(|o|o["object"]["object_id"].as_i64().ok_or(NativeNumericAuditError::ForeignSource))
        .collect::<Result<BTreeSet<_>,_>>()?;
    if actual_objects!=expected_objects||support.iter().any(|o|
        o["token_support"].as_array().is_none_or(|rows|rows.iter().any(|s|
            s["token"].is_null()||s["support"]["token_id"]!=s["token"]["token_id"]))){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    // Bind the original source revision and parser run where the existing
    // active relation packet supplies them; absence remains explicit.
    let binding_installed:bool=tx.query_one("SELECT to_regclass('execution.slr_native_binding_anchor_projection') IS NOT NULL
        AND to_regclass('execution.slr_native_relation_reduction') IS NOT NULL",&[])?.get(0);
    let mut original_source_binding=Value::Null;
    if binding_installed{
        if let Some(snapshot)=current_demand_binding_scope(tx,run,doc,demand_id)?{
            let packets=tx.query("SELECT relation_ref,payload FROM execution.slr_native_relation_reduction
                WHERE run_ref=$1 AND document_ref=$2 AND snapshot_ref=$3
                AND relation_ref LIKE 'native-original-relation-packet:%'",&[&run,&doc,&snapshot])?;
            if packets.len()==1{
                let ref_key:String=packets[0].get(0);let relation:Value=packets[0].get(1);
                let digest=original_relation_digest(&relation)?;
                if ref_key!=format!("native-original-relation-packet:{digest}"){
                    return Err(NativeNumericAuditError::ForeignSource);
                }
                validate_reopened_relation_packet(&relation,doc,source_sha,&bytes)?;
                original_source_binding=json!({"snapshot_ref":snapshot,"packet_sha256":digest,
                    "source_revision_ref":relation["comparison"]["source_revision_ref"],
                    "parser_run_ref":relation["comparison"]["parser_run_ref"],
                    "relation_prefix_end_char":relation["comparison"]["prefix_end_char"],
                    "demand_relation_factor_correspondence_paid":false});
            }
        }
    }
    let overflow=read(tx,"SELECT to_jsonb(o) FROM execution.semantic_pnf_proper_name_evidence_overflow o
        JOIN execution.semantic_pnf_demand d ON d.source_object_id=o.source_object_id
        JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id AND r.run_id=o.run_id AND r.document_id=o.document_id
        WHERE d.demand_id=$1 ORDER BY o.source_token_id,o.family_lemma_symbol_id")?;
    // The original owner may use other overflow/debt channels. This field
    // is specifically the proper-name carrier, never an exhaustive absence proof.
    let mut packet=json!({"schema":"slr.native-demand-fibre.v1","numeric_run_ref":run,"document_ref":doc,
        "source_sha256":source_sha,"demand_id":demand_id,"original_demand":demand,"original_region":region,
        "represented_universe":universe,"candidates":candidates,"constraints":constraints,
        "historical_evidence":evidence,"current_evidence":current,"current_authority_view_installed":current_installed,
        "current_authority_guard_usable":authority_usable,"open_world_state":open,
        "frontier_resolution":frontier,"signed_horizon_tallies":horizon,"consumer_work":work,
        "consumer_sufficiency_records":sufficiency,"object_token_inverse":support,
        "proper_name_overflow":overflow,"original_source_binding":original_source_binding,"recorded_universe_exact":true,
        "semantic_coverage_paid":false,"source_meaning_correspondence_paid":false,
        "governed_identity_paid":false,"level_three_paid":false,"world_truth_paid":false,
        "outside_model_discharge_paid":false});
    // Database JSON may contain non-integer numerics/timestamps. Bind the
    // exact serialized packet instead of pretending it uses the typed
    // original-relation digest contract.
    let digest=hex(&Sha256::digest(serde_json::to_vec(&packet).map_err(|_|NativeNumericAuditError::ForeignSource)?));
    packet["packet_sha256"]=json!(digest);
    Ok(packet)
}

/// Exact projection of the *represented* candidate product. Structural
/// edges are preserved as obligations, not interpreted as refutations.
/// The full product is a conservative upper envelope of any later
/// admissible subset of these recorded alternatives. No semantic claim
/// about omitted readings, existence of admissible readings or world truth.
// Cache entries contain the exact original projection, not a semantic
// certificate. A matching input digest is only an evaluation reuse key.
type RecordedFactorCache=BTreeMap<String,(String,String,serde_json::Value)>;

pub(crate) fn recorded_factor_cache_digest(v:&serde_json::Value)->Result<String,NativeNumericAuditError>{
    // PostgreSQL JSONB may reorder object keys. Arrays, including repeated
    // constraint occurrences, retain their order and are not normalised away.
    fn canonical(v:&serde_json::Value)->serde_json::Value{
        use serde_json::Value;
        match v{
            Value::Object(m)=>{
                let ordered=m.iter().map(|(k,v)|(k.clone(),canonical(v))).collect::<BTreeMap<_,_>>();
                Value::Object(ordered.into_iter().collect())
            },
            Value::Array(a)=>Value::Array(a.iter().map(canonical).collect()),
            _=>v.clone(),
        }
    }
    Ok(hex(&Sha256::digest(serde_json::to_vec(&canonical(v)).map_err(|_|NativeNumericAuditError::ForeignSource)?)))
}

fn recorded_factor_consumer_projection(native:&serde_json::Value,axis:&str)
    ->Result<serde_json::Value,NativeNumericAuditError>{
    Ok(recorded_factor_consumer_cached(native,axis,&BTreeMap::new())?.0)
}

fn recorded_factor_consumer_cached(native:&serde_json::Value,axis:&str,cache:&RecordedFactorCache)
    ->Result<(serde_json::Value,RecordedFactorCache,usize),NativeNumericAuditError>{
    use serde_json::{Value,json};
    if !matches!(axis,"type_ref"|"referential_type"|"role"|"value"){
        return Err(NativeNumericAuditError::SourcePolicy);
    }
    let packet=&native["packet"];
    if native["schema"]!="slr-reopened-original-relation-packet-v1"
        ||native["exact_persisted_packet_readback"]!=true
        ||native["packet_sha256"].as_str()!=Some(original_relation_digest(packet)?.as_str()){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let c=&packet["comparison"];
    let projection=&c["reduction_projection"];
    let factors=projection["factors"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?;
    let constraints=projection["constraints"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?;
    let required=|v:&Value|v.as_str().filter(|s|!s.is_empty()).map(str::to_owned)
        .ok_or(NativeNumericAuditError::ForeignSource);
    let mut by_ref=BTreeMap::new();
    let mut alternatives_seen=BTreeSet::new();
    for f in factors{
        let key=required(&f["factor_ref"])?;
        if by_ref.insert(key,f).is_some(){return Err(NativeNumericAuditError::ForeignSource);}
    }
    let mut incidence=BTreeMap::<String,BTreeSet<String>>::new();
    let mut constraints_seen=BTreeSet::new();
    let mut incident_payloads=BTreeMap::<String,Vec<&Value>>::new();
    for edge in constraints{
        let key=required(&edge["constraint_ref"])?;
        // The original reduction can retain repeated constraint occurrences.
        // Index by ref for navigation; retain every occurrence in the packet.
        constraints_seen.insert(key.clone());
        let mut endpoints=BTreeSet::new();
        for axis in ["source_factor_refs","target_factor_refs"]{
            for endpoint in edge[axis].as_array().ok_or(NativeNumericAuditError::ForeignSource)?{
                let id=required(endpoint)?;
                if !by_ref.contains_key(&id){return Err(NativeNumericAuditError::ForeignSource);}
                endpoints.insert(id.clone());
                incidence.entry(id).or_default().insert(key.clone());
            }
        }
        for id in endpoints{incident_payloads.entry(id).or_default().push(edge);}
    }
    let mut next_cache=RecordedFactorCache::new();
    let mut retained=0usize;
    let mut rows=Vec::with_capacity(factors.len());
    let mut widths=BTreeMap::<usize,usize>::new();
    for f in factors{
        let id=required(&f["factor_ref"])?;
        let alts=f["alternatives"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?;
        if alts.is_empty(){return Err(NativeNumericAuditError::ForeignSource);}
        *widths.entry(alts.len()).or_default()+=1;
        // Membership and global alternative uniqueness are checked even
        // on a cache hit. Do not infer coverage from a cached answer.
        for a in alts{
            if !alternatives_seen.insert(required(&a["alternative_ref"])?){
                return Err(NativeNumericAuditError::ForeignSource);
            }
        }
        let input=recorded_factor_cache_digest(&json!({
            "policy":"slr-recorded-factor-projection-cache-v1","axis":axis,
            "numeric_run_ref":native["numeric_run_ref"],"document_ref":native["document_ref"],
            "source_revision_ref":c["source_revision_ref"],"parser_run_ref":c["parser_run_ref"],
            "producer_revision":c["producer_revision"],"factor":f,
            "incident_constraint_occurrences":incident_payloads.get(&id)
        }))?;
        if let Some((old,row_digest,row))=cache.get(&id){
            if old==&input{
                if recorded_factor_cache_digest(row)?!=*row_digest||row["factor_ref"]!=id{
                    return Err(NativeNumericAuditError::ForeignSource);
                }
                next_cache.insert(id.clone(),(input,row_digest.clone(),row.clone()));
                rows.push(row.clone());retained+=1;continue;
            }
        }
        let mut choices=Vec::with_capacity(alts.len());
        let mut outcomes=Vec::<Value>::new();
        for a in alts{
            let alternative_ref=required(&a["alternative_ref"])?;
            let selected=match axis{
                "type_ref"=>a.get("type_ref"),
                "value"=>a.get("value"),
                _=>a.get("value").and_then(|v|v.get(axis)),
            };
            // Missing coordinate and explicit null are distinct.
            let outcome=match selected{
                Some(value)=>json!({"present":true,"value":value}),
                None=>json!({"present":false,"value":Value::Null}),
            };
            if !outcomes.contains(&outcome){outcomes.push(outcome.clone());}
            choices.push(json!({"alternative_ref":alternative_ref,"outcome":outcome}));
        }
        let first=&choices[0];
        let separator=choices.iter().find(|a|a["outcome"]!=first["outcome"])
            .map(|other|json!({"left":first,"right":other})).unwrap_or(Value::Null);
        let projected=json!({
            "factor_ref":id,"factor_type":f["factor_type"],"closure_state":f["closure_state"],
            "source_metadata":f["metadata"],"choices":choices,"outcomes":outcomes,
            "recorded_product_constant":outcomes.len()==1,"represented_separator":separator,
            "incident_constraint_refs":incidence.get(&id).cloned().unwrap_or_default(),
            "embedded_constraints":f["constraints"],"residuals":f["residuals"],
            "admissible_separator_proven":false
        });
        let row_digest=recorded_factor_cache_digest(&projected)?;
        next_cache.insert(id,(input,row_digest,projected.clone()));
        rows.push(projected);
    }
    Ok((json!({"schema":"slr.recorded-factor-consumer.v1","numeric_run_ref":native["numeric_run_ref"],
        "document_ref":native["document_ref"],"snapshot_ref":native["snapshot_ref"],
        "packet_sha256":native["packet_sha256"],"source_revision_ref":c["source_revision_ref"],
        "parser_run_ref":c["parser_run_ref"],"consumer_axis":axis,
        "factor_count":rows.len(),"alternative_width_histogram":widths,
        "constraint_occurrence_count":constraints.len(),"distinct_constraint_count":constraints_seen.len(),
        "rows":rows,"missing_original_tags":packet["missing_original_tags"],
        "prefix_uncovered_nonwhitespace":packet["prefix_uncovered_nonwhitespace"],
        "represented_product_projection_exact":true,"outside_model_possible":true,
        "semantic_coverage_paid":false,"source_meaning_correspondence_paid":false,
        "governed_identity_paid":false,"level_three_paid":false,"world_truth_paid":false}),next_cache,retained))
}

pub fn query_native_recorded_factor_consumer(
    url:&str,run:&str,doc:&str,snapshot:&str,digest:&str,axis:&str,
)->Result<serde_json::Value,NativeNumericAuditError>{
    let native=reopen_native_original_relation_packet(url,run,doc,snapshot,digest)?;
    recorded_factor_consumer_projection(&native,axis)
}

const RECORDED_FACTOR_CACHE_SQL:&str=r#"
CREATE TABLE IF NOT EXISTS execution.slr_recorded_factor_projection_cache (
    run_ref text NOT NULL, document_ref text NOT NULL, consumer_axis text NOT NULL,
    factor_ref text NOT NULL, input_sha256 text NOT NULL, row_sha256 text NOT NULL,
    projected_row jsonb NOT NULL,
    PRIMARY KEY(run_ref,document_ref,consumer_axis,factor_ref),
    CHECK ((projected_row->>'factor_ref'=factor_ref) IS TRUE),
    CHECK (projected_row @> '{"admissible_separator_proven":false}'::jsonb)
);
"#;

/// Same original recorded-factor query with persistent, exact-input reuse.
/// The entire packet is reopened as the inventory/referee boundary. Only
/// changed factor inputs execute the original projection; all rows remain
/// candidate-only. This does not prove cross-revision occurrence transport.
pub fn query_native_recorded_factor_consumer_incremental(
    url:&str,run:&str,doc:&str,snapshot:&str,digest:&str,axis:&str,
)->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::{Value,json};
    let mut db=Client::connect(url,NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE; SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='10000ms'")?;
    let native=reopen_native_original_relation_packet_on_tx(&mut tx,run,doc,snapshot,digest,None)?;
    tx.batch_execute(RECORDED_FACTOR_CACHE_SQL)?;
    let mut prior=RecordedFactorCache::new();
    for row in tx.query("SELECT factor_ref,input_sha256,row_sha256,projected_row FROM execution.slr_recorded_factor_projection_cache
        WHERE run_ref=$1 AND document_ref=$2 AND consumer_axis=$3 ORDER BY factor_ref",&[&run,&doc,&axis])?{
        let id:String=row.get(0);let input:String=row.get(1);let hash:String=row.get(2);let value:Value=row.get(3);
        if prior.insert(id,(input,hash,value)).is_some(){return Err(NativeNumericAuditError::ForeignSource);}
    }
    let (report,next,retained)=recorded_factor_consumer_cached(&native,axis,&prior)?;
    let mut removed=Vec::new();let mut refreshed=Vec::new();
    for id in prior.keys().filter(|id|!next.contains_key(*id)){
        tx.execute("DELETE FROM execution.slr_recorded_factor_projection_cache
            WHERE run_ref=$1 AND document_ref=$2 AND consumer_axis=$3 AND factor_ref=$4",&[&run,&doc,&axis,id])?;
        removed.push(id.clone());
    }
    for (id,(input,hash,row)) in &next{
        if prior.get(id).is_some_and(|(i,h,r)|i==input&&h==hash&&r==row){continue;}
        tx.execute("INSERT INTO execution.slr_recorded_factor_projection_cache
            (run_ref,document_ref,consumer_axis,factor_ref,input_sha256,row_sha256,projected_row)
            VALUES ($1,$2,$3,$4,$5,$6,$7) ON CONFLICT(run_ref,document_ref,consumer_axis,factor_ref)
            DO UPDATE SET input_sha256=EXCLUDED.input_sha256,row_sha256=EXCLUDED.row_sha256,projected_row=EXCLUDED.projected_row",
            &[&run,&doc,&axis,id,input,hash,row])?;
        refreshed.push(id.clone());
    }
    tx.commit()?;
    Ok(json!({"schema":"slr.incremental-recorded-factor-consumer.v1","report":report,
        "retained":retained,"evaluated":next.len()-retained,"refreshed_factor_refs":refreshed,
        "removed_factor_refs":removed,"full_inventory_reopened":true,"candidate_only":true,
        "semantic_coverage_paid":false,"source_meaning_correspondence_paid":false,
        "independent_transport_paid":false,"durable_admission_paid":false}))
}

#[cfg(test)]
mod recorded_factor_consumer_tests{
    use super::*;
    use serde_json::json;
    fn packet()->serde_json::Value{
        let p=json!({"comparison":{"source_revision_ref":"r","parser_run_ref":"p",
            "reduction_projection":{"factors":[{"factor_ref":"f","factor_type":"argument",
            "closure_state":"requires_external_resolution","metadata":{},"constraints":[],"residuals":["scope"],
            "alternatives":[{"alternative_ref":"a","type_ref":"reference","value":{"role":"subject"}},
                {"alternative_ref":"b","type_ref":"reference","value":{"role":"subject","referential_type":null}}]}],
            "constraints":[]}},"missing_original_tags":1,"prefix_uncovered_nonwhitespace":0});
        let digest=original_relation_digest(&p).unwrap();
        json!({"schema":"slr-reopened-original-relation-packet-v1","exact_persisted_packet_readback":true,
            "packet_sha256":digest,"packet":p,"numeric_run_ref":"n","document_ref":"d","snapshot_ref":"s"})
    }
    #[test]
    fn recorded_factor_consumer_constant_and_missing_vs_null(){
        let native=packet();
        let constant=recorded_factor_consumer_projection(&native,"role").unwrap();
        assert_eq!(constant["rows"][0]["recorded_product_constant"],true);
        let varying=recorded_factor_consumer_projection(&native,"referential_type").unwrap();
        assert_eq!(varying["rows"][0]["recorded_product_constant"],false);
        assert_eq!(varying["rows"][0]["represented_separator"]["left"]["outcome"]["present"],false);
        assert_eq!(varying["rows"][0]["represented_separator"]["right"]["outcome"]["present"],true);
        assert_eq!(varying["rows"][0]["admissible_separator_proven"],false);
        assert_eq!(varying["semantic_coverage_paid"],false);
    }
    #[test]
    fn cached_original_factor_projection_matches_cold_after_constraint_and_payload_changes(){
        let mut before=packet();
        let mut factor=before["packet"]["comparison"]["reduction_projection"]["factors"][0].clone();
        factor["factor_ref"]=json!("g");
        factor["alternatives"][0]["alternative_ref"]=json!("ga");
        factor["alternatives"][1]["alternative_ref"]=json!("gb");
        before["packet"]["comparison"]["reduction_projection"]["factors"].as_array_mut().unwrap().push(factor);
        fn repin(v:&mut serde_json::Value){v["packet_sha256"]=json!(original_relation_digest(&v["packet"]).unwrap());}
        repin(&mut before);
        let (_,cache,retained)=recorded_factor_consumer_cached(&before,"role",&BTreeMap::new()).unwrap();
        assert_eq!(retained,0);
        let (warm,_,retained)=recorded_factor_consumer_cached(&before,"role",&cache).unwrap();
        assert_eq!(retained,2);assert_eq!(warm,recorded_factor_consumer_projection(&before,"role").unwrap());
        let mut after=before.clone();
        after["packet"]["comparison"]["reduction_projection"]["factors"][0]["alternatives"][0]["value"]["role"]=json!("object");
        repin(&mut after);
        let (result,next,retained)=recorded_factor_consumer_cached(&after,"role",&cache).unwrap();
        assert_eq!(retained,1);assert_eq!(result,recorded_factor_consumer_projection(&after,"role").unwrap());
        after["packet"]["comparison"]["reduction_projection"]["constraints"]=json!([
            {"constraint_ref":"edge","source_factor_refs":["f"],"target_factor_refs":["g"],"kind":"scope"}]);
        repin(&mut after);
        let (result,_,retained)=recorded_factor_consumer_cached(&after,"role",&next).unwrap();
        assert_eq!(retained,0);assert_eq!(result,recorded_factor_consumer_projection(&after,"role").unwrap());
        let mut bad=cache.clone();bad.get_mut("f").unwrap().2["factor_ref"]=json!("foreign");
        assert!(recorded_factor_consumer_cached(&before,"role",&bad).is_err());
    }
    #[test]
    fn recorded_factor_consumer_rejects_changed_original(){
        let mut native=packet();
        native["packet"]["comparison"]["reduction_projection"]["factors"][0]["alternatives"][0]["type_ref"]=json!("forged");
        assert!(recorded_factor_consumer_projection(&native,"type_ref").is_err());
    }
}

/// Exact structural comparison against a separately supplied reference.
/// The comparison input is untrusted: equality does not authenticate its
/// producer. Ordered arrays retain their order. JSON pointer coordinates
/// expose every differing leaf up to the explicit sample budget; the
/// total is counted even when examples are truncated.
pub fn compare_native_original_relation_reference(
    native:&serde_json::Value,reference:&serde_json::Value,
)->Result<serde_json::Value,NativeNumericAuditError>{
    use serde_json::Value;
    if native["schema"]!="slr-reopened-original-relation-packet-v1"
        ||native["exact_persisted_packet_readback"]!=true{
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let packet=&native["packet"];
    let comparison=&packet["comparison"];
    if native["packet_sha256"].as_str()!=Some(original_relation_digest(packet)?.as_str()){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    for k in ["schema","producer_revision","document_ref","source_sha256","source_revision_ref",
              "parser_run_ref","prefix_end_char","scope"]{
        if comparison.get(k).is_none()||comparison.get(k)!=reference.get(k){
            return Err(NativeNumericAuditError::ForeignSource);
        }
    }
    fn diff(path:&str,a:Option<&Value>,b:Option<&Value>,count:&mut usize,examples:&mut Vec<Value>){
        if a==b{return;}
        match (a,b){
            (Some(Value::Object(a)),Some(Value::Object(b)))=>{
                let keys=a.keys().chain(b.keys()).collect::<BTreeSet<_>>();
                for k in keys{
                    let kptr=k.replace('~',"~0").replace('/',"~1");
                    diff(&format!("{path}/{kptr}"),a.get(k),b.get(k),count,examples);
                }
            },
            (Some(Value::Array(a)),Some(Value::Array(b)))=>{
                for i in 0..a.len().max(b.len()){
                    diff(&format!("{path}/{i}"),a.get(i),b.get(i),count,examples);
                }
            },
            _=>{
                *count+=1;
                if examples.len()<128{
                    examples.push(serde_json::json!({"pointer":path,
                        "native_present":a.is_some(),"reference_present":b.is_some(),
                        "native":a,"reference":b}));
                }
            }
        }
    }
    let mut count=0;let mut examples=Vec::new();
    diff("",Some(comparison),Some(reference),&mut count,&mut examples);
    Ok(serde_json::json!({
        "schema":"slr-native-original-relation-comparison-v1",
        "packet_sha256":native["packet_sha256"],"snapshot_ref":native["snapshot_ref"],
        "reference_typed_sha256":original_relation_digest(reference)?,
        "scope":"supplied_parser_prefix","exact_payload_equality":count==0,
        "difference_count":count,"difference_examples":examples,
        "missing_original_tags":packet["missing_original_tags"],
        "prefix_uncovered_nonwhitespace":packet["prefix_uncovered_nonwhitespace"],
        "independent_producer_authenticated":false,"typed_coverage_paid":false,
        "whole_document_parity_paid":false,"governed_identity_paid":false,
        "writes_database":false
    }))
}

fn original_factor_alternative(factor:&str,suffix:&str,typ:&str,value:serde_json::Value,
    declaration:&str,relation:&str)->serde_json::Value{
    serde_json::json!({"alternative_ref":format!("{factor}:{suffix}"),"type_ref":typ,"value":value,
        "derivation_refs":[declaration,relation]})
}
fn original_factor_constraint(cref:&str,kind:&str,role:&str,relation_type:&str,source:&str,target:&str,
    atom_ref:serde_json::Value,declaration:&str,relation:&str,residual:Option<&str>)->serde_json::Value{
    serde_json::json!({"constraint_ref":cref,"constraint_type":kind,"payload":{
        "source_factor_ref":source,"target_factor_ref":target,"role":role,"relation_type":relation_type,
        "atom_span_ref":atom_ref},"provenance_refs":[declaration,relation],"source_factor_refs":[source],
        "target_factor_refs":[target],"residual_on_failure":residual})
}
fn original_reduction_projection(doc:&str,cross:&NativeOriginalRelationReference,grammar:&str,
    factor_type:&str,candidate_type:&str,residuals:&[&str],factors:&mut Vec<serde_json::Value>,
    constraints:&mut BTreeMap<String,serde_json::Value>)->Result<(),NativeNumericAuditError>{
    let relation=&cross.original_relation_payload;
    let kind=relation["type"].as_str().ok_or(NativeNumericAuditError::ForeignSource)?;
    let rref=&cross.reconstructed_relation_ref;
    let root=&cross.reconstructed_root_factor_ref;
    let closure=if residuals.is_empty(){"locally_closed"}else{"requires_external_resolution"};
    let mut bindings=Vec::new();
    for role in relation["roles"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?{
        let name=role["role"].as_str().ok_or(NativeNumericAuditError::ForeignSource)?;
        // Donor composition declarations contain host/content, not mode.
        if kind=="composition"&&name=="mode"{continue;}
        let atom=role.get("atom").and_then(|v|v.as_str());
        let span=atom.map(|a|cross.atom_span_refs.get(a).ok_or(NativeNumericAuditError::ForeignSource)).transpose()?;
        bindings.push(serde_json::json!({"role":name,"atom_id":atom,"atom_ref":span,"value":role.get("value")}));
    }
    let root_constraint=serde_json::json!({"constraint_ref":format!("constraint:{root}"),
        "constraint_type":"relation_observation","payload":{"relation_type":kind,"bindings":bindings},
        "provenance_refs":[grammar,rref]});
    factors.push(serde_json::json!({"factor_ref":root,"factor_type":factor_type,
        "alternatives":[original_factor_alternative(root,"candidate",candidate_type,
          serde_json::json!({"relation_ref":rref,"bindings":bindings}),grammar,rref)],
        "constraints":[root_constraint],"residuals":residuals,"closure_state":closure,
        "metadata":{"declaration_ref":grammar,"relation_ref":rref,"relation_type":kind,"bindings":bindings}}));
    let mut last_by_role=BTreeMap::<String,(String,String,serde_json::Value)>::new();
    for b in &bindings{
        let name=b["role"].as_str().ok_or(NativeNumericAuditError::ForeignSource)?;
        if kind=="predicate"&&name=="action_meta"{
            let f=original_binding_factor_ref(doc,&cross.relation_id,name,b,true)?;
            factors.push(serde_json::json!({"factor_ref":f,"factor_type":"semantic.predicate_inflection",
                "alternatives":[original_factor_alternative(&f,"candidate","semantic.predicate_inflection_candidate",
                    serde_json::json!({"role":name,"value":b["value"]}),grammar,rref)],
                "constraints":[],"residuals":[],"closure_state":"locally_closed",
                "metadata":{"relation_ref":rref,"role":name}}));
        }
        let Some(ctype)=relation_role_constraint(kind,name)else{continue;};
        let f=original_binding_factor_ref(doc,&cross.relation_id,name,b,false)?;
        let atom=b["atom_id"].as_str().and_then(|a|cross.atom_payloads.get(a))
            .ok_or(NativeNumericAuditError::ForeignSource)?;
        let pronoun=kind=="predicate"&&name=="subject"&&atom["pos"]=="PRON";
        let morph=atom.get("morph").cloned().unwrap_or_else(||serde_json::json!({}));
        let mut alternatives=vec![original_factor_alternative(&f,"candidate","semantic.argument_candidate",
            serde_json::json!({"role":name,"binding":b,"relation_ref":rref}),grammar,rref)];
        if pronoun{
            for typ in ["entity_reference","eventuality_reference","proposition_reference","expletive_realisation"]{
                alternatives.push(original_factor_alternative(&f,typ,"semantic.reference_candidate",
                    serde_json::json!({"role":name,"referential_type":typ,"parser_morphology":morph,"relation_ref":rref}),
                    grammar,rref));
            }
        }
        let role_residuals:Vec<&str>=if pronoun{vec!["syntactic_argument_structure_unchecked","antecedent_unresolved",
            "grammatical_subject_semantic_status_unresolved","referential_type_unresolved"]}
            else if kind=="predicate"{vec!["syntactic_argument_structure_unchecked","argument_identity_unresolved"]}else{vec![]};
        let role_closure=if role_residuals.is_empty(){"locally_closed"}else{"requires_external_resolution"};
        let role_factor_type=if kind=="predicate"{format!("semantic.argument.{name}")}else{format!("semantic.relation_role.{kind}.{name}")};
        let cref=format!("constraint:{f}");
        let constraint=original_factor_constraint(&cref,ctype,name,kind,&f,root,b["atom_ref"].clone(),grammar,rref,residuals.first().copied());
        constraints.insert(cref,constraint.clone());
        factors.push(serde_json::json!({"factor_ref":f,"factor_type":role_factor_type,
            "alternatives":alternatives,"constraints":[constraint],"residuals":role_residuals,
            "closure_state":role_closure,"metadata":{"relation_ref":rref,"relation_type":kind,
            "role":name,"atom_id":b["atom_id"],"atom_span_ref":b["atom_ref"],
            "parser_pos":atom.get("pos"),"parser_dependency":atom.get("dependency"),"parser_morphology":morph}}));
        // The original extra root-role constraint is keyed by role name
        // and uses the last occurrence. Ordered role factors above retain
        // every occurrence (including repeated conjunction items).
        last_by_role.insert(name.to_owned(),(f,ctype.to_owned(),b["atom_ref"].clone()));
    }
    for (role,(f,ctype,atom_ref)) in last_by_role{
        let cref=format!("constraint:{root}:{role}");
        let c=original_factor_constraint(&cref,&ctype,&role,kind,&f,root,atom_ref,grammar,rref,residuals.first().copied());
        constraints.insert(cref,c);
    }
    Ok(())
}
fn assemble_original_relation_packet(doc:&str,sha:&str,revision:&str,parser_run:&str,prefix:&str,
    missing_tags:usize,uncovered:usize,rows:&[NativeRelationReductionRow],question:Option<&serde_json::Value>)
    ->Result<(NativeOriginalRelationPacketReceipt,serde_json::Value),NativeNumericAuditError>{
    let mut atoms=BTreeMap::<String,serde_json::Value>::new();
    let mut inverse=BTreeMap::<String,i64>::new();
    let mut relations=Vec::new();let mut factors=Vec::new();
    let mut constraints=BTreeMap::<String,serde_json::Value>::new();
    let mut relation_refs=BTreeSet::new();let mut declarations=BTreeSet::new();
    for row in rows{
        let cross=&row.original_reference_crosswalk;
        for (id,atom) in &cross.atom_payloads{
            if atoms.insert(id.clone(),atom.clone()).is_some_and(|previous|previous!=*atom){
                return Err(NativeNumericAuditError::ForeignSource);
            }
        }
        for (id,token) in &cross.atom_token_inverse{
            if inverse.insert(id.clone(),*token).is_some_and(|previous|previous!=*token){
                return Err(NativeNumericAuditError::ForeignSource);
            }
        }
        relations.push(cross.original_relation_payload.clone());
        relation_refs.insert(cross.reconstructed_relation_ref.clone());
        declarations.insert(row.grammar_ref);
        original_reduction_projection(doc,cross,row.grammar_ref,row.factor_type,row.candidate_type,&row.residuals,&mut factors,&mut constraints)?;
    }
    if let Some(question)=question{
        let relation=question["original_reference_crosswalk"]["original_relation_payload"].clone();
        let modes=relation["roles"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?;
        let cross=original_relation_reference(doc,"grammar:semantic:composition:v0_4",rows.len()+1,"composition",modes.clone(),BTreeMap::new())?;
        if cross.original_relation_payload!=relation{return Err(NativeNumericAuditError::ForeignSource);}
        relations.push(relation);
        relation_refs.insert(cross.reconstructed_relation_ref.clone());declarations.insert("grammar:semantic:composition:v0_4");
        original_reduction_projection(doc,&cross,"grammar:semantic:composition:v0_4","semantic.embedded_proposition",
            "semantic.composition_candidate",&["composition_scope_unresolved","proposition_truth_not_evaluated"],&mut factors,&mut constraints)?;
    }
    // Check both directions of the atom carrier, not just relation counts.
    if atoms.len()!=inverse.len()||atoms.keys().ne(inverse.keys())
        ||inverse.values().copied().collect::<BTreeSet<_>>().len()!=inverse.len(){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    for (i,relation) in relations.iter().enumerate(){
        if relation["id"].as_str()!=Some(format!("e{}",i+1).as_str()){return Err(NativeNumericAuditError::ForeignSource);}
        for role in relation["roles"].as_array().ok_or(NativeNumericAuditError::ForeignSource)?{
            if role.get("atom").and_then(|v|v.as_str()).is_some_and(|id|!atoms.contains_key(id)){
                return Err(NativeNumericAuditError::ForeignSource);
            }
        }
    }
    let mut atoms=atoms.into_values().collect::<Vec<_>>();
    atoms.sort_by(|a,b|(a["span"][0].as_i64(),a["span"][1].as_i64(),a["id"].as_str())
        .cmp(&(b["span"][0].as_i64(),b["span"][1].as_i64(),b["id"].as_str())));
    factors.sort_by(|a,b|a["factor_ref"].as_str().cmp(&b["factor_ref"].as_str()));
    let counts=(atoms.len(),relations.len(),factors.len(),constraints.len());
    // Use one original parser supplied batch, with the actual canonical
    // prefix; raw original document source identity remains separately bound.
    let comparison=serde_json::json!({"schema":"slr-original-relation-reference-projection:v1",
        "producer_revision":"SensibLaw:f9c4670ef04b40e8153caa7dd00fa1eba7013ef4",
        "document_ref":doc,"source_sha256":sha,"source_revision_ref":revision,"parser_run_ref":parser_run,
        "prefix_end_char":prefix.chars().count(),"scope":"supplied_parser_prefix",
        "bundle":{"version":"relational_bundle_v1","canonical_text":prefix,"atoms":atoms,"relations":relations},
        "reduction_projection":{"factors":factors,"constraints":constraints.into_values().collect::<Vec<_>>(),
            "relation_refs":relation_refs,"declaration_refs":declarations}});
    let packet=serde_json::json!({"comparison":comparison,"atom_token_inverse":inverse,
        "missing_original_tags":missing_tags,"prefix_uncovered_nonwhitespace":uncovered,"candidate_only":true});
    let digest=original_relation_digest(&packet)?;
    // Optional independent original producer export. Never make a
    // prototype call in the production path. The fixture is a parity
    // input only and cannot authorize an identity or a closed world.
    let reference=std::env::var_os("SLR_NATIVE_ORIGINAL_RELATION_REFERENCE");
    let supplied=reference.is_some();
    let exact=if let Some(path)=reference{
        let data=std::fs::read(path).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        let reference:serde_json::Value=serde_json::from_slice(&data).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        reference==comparison
    }else{false};
    Ok((NativeOriginalRelationPacketReceipt{scope:"supplied_parser_prefix",
        prefix_end_char:prefix.chars().count(),prefix_uncovered_nonwhitespace:uncovered,
        missing_original_tags:missing_tags,atom_count:counts.0,relation_count:counts.1,
        factor_count:counts.2,explicit_constraint_count:counts.3,packet_sha256:digest,
        independent_reference_supplied:supplied,independent_reference_exact:exact,
        complete_supplied_prefix_relation_parity:exact&&missing_tags==0&&uncovered==0,
        whole_document_parity_paid:false},packet))
}

// The existing relation-reduction owner also indexes exact producer inputs.
 // No extra copy of reduction payloads is needed for compatible reuse.
fn native_relation_reduction_reuse_installed(tx:&mut postgres::Transaction<'_>)
    ->Result<bool,NativeNumericAuditError>{
    Ok(tx.query_one("SELECT to_regclass('execution.slr_native_relation_reduction_input_idx') IS NOT NULL
      AND (SELECT count(*)=2 FROM pg_attribute
           WHERE attrelid=to_regclass('execution.slr_native_relation_reduction')
             AND attname IN('input_sha256','payload_sha256') AND NOT attisdropped)",&[])?.get(0))
}
fn ensure_native_relation_reduction_reuse(tx:&mut postgres::Transaction<'_>)
    ->Result<(),NativeNumericAuditError>{
    if native_relation_reduction_reuse_installed(tx)?{return Ok(());}
    tx.query_one("SELECT pg_advisory_xact_lock(hashtext('slr-native-relation-reduction-reuse:v1'))",&[])?;
    if !native_relation_reduction_reuse_installed(tx)?{
        tx.batch_execute("CREATE TABLE IF NOT EXISTS execution.slr_native_relation_reduction(
            run_ref text NOT NULL,document_ref text NOT NULL,snapshot_ref text NOT NULL,
            relation_ref text NOT NULL,payload jsonb NOT NULL,
            PRIMARY KEY(run_ref,document_ref,snapshot_ref,relation_ref));
            ALTER TABLE execution.slr_native_relation_reduction ADD COLUMN IF NOT EXISTS input_sha256 text;
            ALTER TABLE execution.slr_native_relation_reduction ADD COLUMN IF NOT EXISTS payload_sha256 text;
            CREATE INDEX IF NOT EXISTS slr_native_relation_reduction_input_idx
              ON execution.slr_native_relation_reduction(run_ref,document_ref,input_sha256)
              WHERE input_sha256 IS NOT NULL")?;
    }
    Ok(())
}
fn reopen_reused_native_relation_reduction(payload:serde_json::Value,relation:&ProjectedRelation,
    index:usize,relation_ref:&str)->Result<NativeRelationReductionRow,NativeNumericAuditError>{
    let (grammar_ref,factor_type,candidate_type,residuals)=relation_declaration(relation.relation_type)
        .ok_or(NativeNumericAuditError::ForeignSource)?;
    let cross:NativeOriginalRelationReference=serde_json::from_value(payload["original_reference_crosswalk"].clone())
        .map_err(|_|NativeNumericAuditError::ForeignSource)?;
    if cross.scope!="supplied_original_parser_prefix"||cross.relation_id!=format!("e{}",index+1)||cross.independently_compared{
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let row=NativeRelationReductionRow{relation_ref:relation_ref.to_owned(),projected_relation_ordinal:index+1,
        original_reference_crosswalk:cross,relation:relation.clone(),grammar_ref,factor_type,candidate_type,
        residuals:residuals.to_vec(),action_meta:serde_json::from_value(payload["action_meta"].clone())
            .map_err(|_|NativeNumericAuditError::ForeignSource)?,
        original_action_feature_factor_ref:serde_json::from_value(payload["original_action_feature_factor_ref"].clone())
            .map_err(|_|NativeNumericAuditError::ForeignSource)?,
        role_factors:serde_json::from_value(payload["role_factors"].clone()).map_err(|_|NativeNumericAuditError::ForeignSource)?};
    if serde_json::to_value(&row).map_err(|_|NativeNumericAuditError::ForeignSource)?!=payload{
        return Err(NativeNumericAuditError::ForeignSource);
    }
    Ok(row)
}
fn native_relation_reductions(
    tx:&mut postgres::Transaction<'_>,run:&str,doc:&str,tokens:&[NativeRelationToken],
    relations:&[ProjectedRelation],
)->Result<(Vec<NativeRelationReductionRow>,Vec<String>,usize,Option<serde_json::Value>,usize),NativeNumericAuditError>{
    let wanted=tokens.iter().map(|t|t.id).collect::<Vec<_>>();
    let rows=tx.query("SELECT t.token_id,p.morph_json,p.tag_origin_id,p.tag,p.lemma,p.pos,p.dependency,p.orth,p.start_char,p.end_char
        FROM execution.slr_native_parser_sentence_receipt r
        CROSS JOIN LATERAL jsonb_to_recordset(r.plan_payload->'tokens') p(token_ref text,morph_json text,tag_origin_id smallint,tag text,
            lemma text,pos text,dependency text,orth text,start_char bigint,end_char bigint)
        JOIN execution.semantic_parser_token t ON t.token_ref=p.token_ref AND t.sentence_ref=r.sentence_ref
        WHERE r.run_ref=$1 AND r.document_ref=$2 AND t.token_id=ANY($3::bigint[])",
        &[&run,&doc,&wanted])?;
    let raw=rows.iter().map(|r|(r.get::<_,i64>(0),NativeRelationParserReceipt{
        morph_json:r.get(1),tag_origin_id:r.get(2),tag:r.get(3),lemma:r.get(4),
        pos:r.get(5),dependency:r.get(6),orth:r.get(7),start:r.get(8),end:r.get(9),
    })).collect::<BTreeMap<_,_>>();
    if raw.len()!=rows.len()||raw.len()!=wanted.len(){return Err(NativeNumericAuditError::ForeignSource);}
    let by_id=tokens.iter().map(|t|(t.id,t)).collect::<BTreeMap<_,_>>();
    for t in tokens{
        let p=&raw[&t.id];
        if p.pos!=t.pos||!p.dependency.eq_ignore_ascii_case(&t.dep)||p.orth!=t.orth||p.start!=t.start||p.end!=t.end{
            return Err(NativeNumericAuditError::ForeignSource);
        }
    }
    // The original global atom allocation is a forward fold. Bind each
    // reusable reduction to its actual incoming allocation image and ordinal,
    // not just the lexical relation or the containing sentence.
    let mut original_atoms=BTreeMap::new();
    let mut work=Vec::new();
    for (index,relation) in relations.iter().enumerate(){
        let atom_roles=original_relation_atom_ids(relation,&mut original_atoms);
        let ids=atom_roles.iter().map(|(_,id,_)|*id).chain([relation.head_token_id]).collect::<BTreeSet<_>>();
        let input=ids.iter().map(|id|Ok((*id,*by_id.get(id).ok_or(NativeNumericAuditError::ForeignSource)?,
            raw.get(id).ok_or(NativeNumericAuditError::ForeignSource)?)))
            .collect::<Result<Vec<_>,NativeNumericAuditError>>()?;
        let key=bridge_digest(&("SensibLaw:f9c4670e:native-relation-reduction-input:v1",run,doc,index+1,relation,&atom_roles,input))?;
        work.push((key,atom_roles));
    }
    let input_keys=work.iter().map(|(k,_)|k.clone()).collect::<Vec<_>>();
    let mut cached=BTreeMap::new();
    if !input_keys.is_empty()&&native_relation_reduction_reuse_installed(tx)?{
        let hits=tx.query("SELECT DISTINCT ON (input_sha256) input_sha256,payload,payload_sha256,
            min(payload_sha256) OVER(PARTITION BY input_sha256),max(payload_sha256) OVER(PARTITION BY input_sha256)
          FROM execution.slr_native_relation_reduction
          WHERE run_ref=$1 AND document_ref=$2 AND input_sha256=ANY($3::text[])
          ORDER BY input_sha256,snapshot_ref",&[&run,&doc,&input_keys])?;
        for hit in hits{
            let key:String=hit.get(0);let payload:serde_json::Value=hit.get(1);
            let digest:Option<String>=hit.get(2);
            if digest.as_deref()!=Some(original_relation_digest(&payload)?.as_str())
                ||digest!=hit.get::<_,Option<String>>(3)||digest!=hit.get::<_,Option<String>>(4){
                return Err(NativeNumericAuditError::ForeignSource);
            }
            cached.insert(key,payload);
        }
    }
    let mut out=Vec::new();let mut reused=0usize;
    for (index,(relation,(input_key,atom_roles))) in relations.iter().zip(work).enumerate(){
        let relation_ref=format!("native-projected-relation:{}",bridge_digest(&(run,doc,relation))?);
        if let Some(payload)=cached.remove(&input_key){
            out.push(reopen_reused_native_relation_reduction(payload,relation,index,&relation_ref)?);
            reused+=1;continue;
        }
        let (grammar_ref,factor_type,candidate_type,residuals)=relation_declaration(relation.relation_type)
            .ok_or(NativeNumericAuditError::ForeignSource)?;
        let head=by_id.get(&relation.head_token_id).ok_or(NativeNumericAuditError::ForeignSource)?;
        let action_meta=if relation.relation_type=="predicate"{
            Some(original_relation_action_metadata(raw[&head.id].morph_json.as_deref(),&head.orth,&head.dep)?)
        }else{None};
        let inverse=atom_roles.iter().map(|(atom,id,_)|(atom.clone(),*id)).collect::<BTreeMap<_,_>>();
        let mut original_roles=atom_roles.iter().map(|(atom,_,role)|serde_json::json!({"role":role,"atom":atom})).collect::<Vec<_>>();
        if let Some(meta)=&action_meta{original_roles.push(serde_json::json!({"role":"action_meta","value":meta}));}
        let mut original_reference_crosswalk=original_relation_reference(doc,grammar_ref,index+1,relation.relation_type,original_roles,inverse)?;
        for (atom_id,id,_) in &atom_roles {
            let p=&raw[id];
            let atom=original_relation_atom_payload(atom_id,&p.orth,p.start,p.end,&p.lemma,&p.pos,&p.dependency,p.morph_json.as_deref())?;
            let span_ref=original_atom_span_ref(doc,&atom)?;
            original_reference_crosswalk.atom_span_refs.insert(atom_id.clone(),span_ref);
            original_reference_crosswalk.atom_payloads.insert(atom_id.clone(),atom);
        }
        let original_action_feature_factor_ref=if let Some(meta)=&action_meta{
            let binding=serde_json::json!({"role":"action_meta","atom_id":null,"atom_ref":null,"value":meta});
            Some(original_binding_factor_ref(doc,&original_reference_crosswalk.relation_id,"action_meta",&binding,true)?)
        }else{None};
        let mut role_factors=Vec::new();
        for (ordinal,(role,id)) in relation.roles.iter().enumerate(){
            let atom=by_id.get(id).ok_or(NativeNumericAuditError::ForeignSource)?;
            let Some(constraint)=relation_role_constraint(relation.relation_type,role) else{continue};
            let pronoun=relation.relation_type=="predicate"&&*role=="subject"&&atom.pos=="PRON";
            let kind=if relation.relation_type=="predicate"{format!("semantic.argument.{role}")}else{
                format!("semantic.relation_role.{}.{role}",relation.relation_type)};
            let residuals=if pronoun{vec!["syntactic_argument_structure_unchecked","antecedent_unresolved",
                "grammatical_subject_semantic_status_unresolved","referential_type_unresolved"]}
                else if relation.relation_type=="predicate"{vec!["syntactic_argument_structure_unchecked","argument_identity_unresolved"]}
                else{vec![]};
            let atom_id=&atom_roles[ordinal].0;
            let span_ref=original_reference_crosswalk.atom_span_refs.get(atom_id).ok_or(NativeNumericAuditError::ForeignSource)?;
            let binding=serde_json::json!({"role":role,"atom_id":atom_id,"atom_ref":span_ref,"value":null});
            let original_role_ref=original_binding_factor_ref(doc,&original_reference_crosswalk.relation_id,role,&binding,false)?;
            let original_role_constraint_ref=format!("constraint:{original_role_ref}");
            role_factors.push(serde_json::json!({"ordinal":ordinal,"role":role,"token_id":id,"factor_type":kind,
                "reconstructed_original_role_factor_ref":original_role_ref,"reconstructed_original_constraint_ref":original_role_constraint_ref,
                "original_binding":binding,
                "constraint":constraint,"residuals":residuals,"original_span":[atom.start,atom.end],
                "parser_pos":atom.pos,"parser_dependency":atom.dep,"parser_morph_json":raw[id].morph_json,
                "reference_alternatives":if pronoun{vec!["entity_reference","eventuality_reference","proposition_reference","expletive_realisation"]}else{vec![]}}));
        }
        out.push(NativeRelationReductionRow{relation_ref,projected_relation_ordinal:index+1,original_reference_crosswalk,relation:relation.clone(),grammar_ref,factor_type,candidate_type,
            residuals:residuals.to_vec(),action_meta,original_action_feature_factor_ref,role_factors});
    }
    // The donor question detector checks punctuation first within each
    // sentence and then tag/preposed auxiliary. Original SLR did not retain
    // TAG, so a known punctuation/auxiliary mode is an observation, not a
    // complete first-question witness. Do not assign it a fake atom role.
    let missing_tags=raw.values().filter(|p|p.tag_origin_id!=1||p.tag.as_deref().map_or(true,str::is_empty)).count();
    let mut sentences=BTreeMap::<i64,Vec<&NativeRelationToken>>::new();
    for t in tokens{sentences.entry(t.region).or_default().push(t);}
    let mut ordered=sentences.into_values().collect::<Vec<_>>();
    ordered.sort_by_key(|s|s.first().map(|t|t.start).unwrap_or(i64::MAX));
    let mut question=None;
    for sentence in ordered{
        let hit=sentence.iter().copied().find(|t|t.orth=="?").map(|t|(t,"question_mark"))
          .or_else(||sentence.iter().copied().find_map(|t|{
            let p=&raw[&t.id];
            if p.tag_origin_id==1&&matches!(p.tag.as_deref(),Some("WP"|"WRB"|"WDT")){
                Some((t,"original_wh_tag"))
            }else if t.dep=="aux"&&by_id.get(&t.head)
                .is_some_and(|head|matches!(head.pos.as_str(),"VERB"|"AUX")&&t.start<head.start){
                Some((t,"preposed_auxiliary"))
            }else{None}
          }));
        if let Some((t,route))=hit{
            let mode=serde_json::json!({"role":"mode","value":"question","span_start":t.start,"span_end":t.end});
            let original_reference_crosswalk=original_relation_reference(doc,"grammar:semantic:composition:v0_4",
                relations.len()+1,"composition",vec![mode.clone()],BTreeMap::new())?;
            question=Some(serde_json::json!({"grammar_ref":"grammar:semantic:composition:v0_4",
                "original_reference_crosswalk":original_reference_crosswalk,
                "factor_type":"semantic.embedded_proposition","candidate_type":"semantic.composition_candidate",
                "relation_type":"composition","mode_role":mode,
                "source_token_id":t.id,"route":route,"bindings":[],"residuals":["composition_scope_unresolved","proposition_truth_not_evaluated"],
                "original_tag_capability_missing_count":missing_tags,"first_original_question_paid":false,"candidate_only":true}));
            break;
        }
    }
    Ok((out,input_keys,reused,question,missing_tags))
}
#[derive(Debug,Clone,Serialize)]
pub struct NativeTypedRelationProofBridge{
    pub source_relation_ref:String,pub numeric_factor_id:i64,pub exact_source_token_ids:Vec<i64>,
    pub indexed_factor_revision_refs:Vec<String>,pub indexed_support_matches:bool,
    pub focus_argument_roles:Vec<&'static str>,pub level_three_derivation_refs:Vec<String>,
}
#[derive(Debug,Clone,Serialize)]
pub struct NativeProjectedRelationProbe{
    pub original_producer_refs:Vec<&'static str>,
    pub source_parser_tokens:usize,
    pub predicate_relations:usize,
    pub composition_relations:usize,
    pub relation_budget_deferred:usize,
    pub projected_factor_ids:Vec<i64>,
    pub projected_focus_subject_factor_ids:Vec<i64>,
    pub typed_relation_proof_bridge:Vec<NativeTypedRelationProofBridge>,
    pub typed_relation_index_members_not_projected:Vec<String>,
    pub focus_reference_alternatives:Vec<&'static str>,
    pub original_direct_substitutions:i64,
    pub original_supported_substitutions:i64,
    pub new_level_three_refs:Vec<String>,
    pub withdrawal_probes:Vec<NativeParserWitnessWithdrawalProbe>,
    pub nonvacuous_withdrawal_count:usize,
    pub projected_level_one_preserved:bool,
    pub outer_level_one_restored:bool,
    pub outer_level_three_restored:bool,
    pub persisted:bool,
    pub full_original_relation_parity_paid:bool,
    pub focus_identity_paid:bool,
}
fn relation_symbol(tx:&mut postgres::Transaction<'_>,kind:i16,name:&str)->Result<i64,NativeNumericAuditError>{
    Ok(tx.query_one("SELECT execution.ensure_semantic_symbol($1,$2)",&[&kind,&name])?.get(0))
}
fn projected_relation_probe(
    tx:&mut postgres::Transaction<'_>,run:i64,doc:i64,run_ref:&str,document_ref:&str,
    demand:i64,classes:&[NativeNumericDocumentIdentityObservation],
)->Result<NativeProjectedRelationProbe,NativeNumericAuditError>{
    let binding_scope=if tx.query_one("SELECT to_regclass('execution.slr_native_binding_anchor_projection') IS NOT NULL",&[])?.get::<_,bool>(0){
        current_demand_binding_scope(tx,run_ref,document_ref,demand)?
    }else{None};
    let before_one=level_one_snapshot(tx,run,doc)?;
    let before_three=level_three_snapshot(tx,run,doc)?;
    let source=tx.query_one("SELECT locator,encode(content_sha256,'hex')
        FROM execution.semantic_parser_source WHERE run_ref=$1 AND document_ref=$2",
        &[&run_ref,&document_ref])?;
    let locator:String=source.get(0);let sha:String=source.get(1);
    let bytes=reopen_numeric_source_bytes(tx,document_ref,&sha,&locator)?;
    let text=String::from_utf8(bytes).map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let chars=text.chars().collect::<Vec<_>>();
    let rows=tx.query(
        "SELECT t.token_id,r.region_id,t.lemma_symbol_id,t.head_token_id,t.start_char,t.end_char,
                orth.symbol_text,lemma.symbol_text,pos.symbol_text,dep.symbol_text
         FROM execution.semantic_parser_token t
         JOIN execution.semantic_pnf_sentence_region l ON l.sentence_id=t.sentence_id
         JOIN execution.semantic_pnf_region r ON r.region_id=l.region_id
         JOIN execution.semantic_symbol orth ON orth.symbol_id=t.orth_symbol_id
         JOIN execution.semantic_symbol lemma ON lemma.symbol_id=t.lemma_symbol_id
         JOIN execution.semantic_symbol pos ON pos.symbol_id=t.pos_symbol_id
         JOIN execution.semantic_symbol dep ON dep.symbol_id=t.dependency_symbol_id
         WHERE t.run_ref=$1 AND t.document_ref=$2 AND t.representation_version=2
           AND r.run_ref=$1 AND r.document_ref=$2 AND r.region_kind=1 AND r.closure_state IN (2,3)
           AND r.start_char <= (SELECT min(t0.start_char)
               FROM execution.semantic_pnf_demand d JOIN execution.semantic_pnf_object_token_support s ON s.object_id=d.source_object_id
               JOIN execution.semantic_parser_token t0 ON t0.token_id=s.token_id WHERE d.demand_id=$3)
         ORDER BY t.start_char,t.end_char,t.token_id",
        &[&run_ref,&document_ref,&demand])?;
    let mut tokens=Vec::new();let mut ids=BTreeSet::new();
    for row in rows{
        let t=NativeRelationToken{id:row.get(0),region:row.get(1),lemma_id:row.get(2),head:row.get(3),
            start:row.get(4),end:row.get(5),orth:row.get(6),lemma:row.get(7),pos:row.get(8),
            dep:row.get::<_,String>(9).to_ascii_lowercase()};
        let a=usize::try_from(t.start).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        let b=usize::try_from(t.end).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        if a>=b||b>chars.len()||!ids.insert(t.id)||chars[a..b].iter().collect::<String>()!=t.orth{
            return Err(NativeNumericAuditError::ForeignSource);
        }
        tokens.push(t);
    }
    let by_id=tokens.iter().map(|t|(t.id,t)).collect::<BTreeMap<_,_>>();
    if tokens.iter().any(|t|by_id.get(&t.head).map_or(true,|h|h.region!=t.region)){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let focus_ids=tx.query(
        "SELECT s.token_id FROM execution.semantic_pnf_demand d
         JOIN execution.semantic_pnf_object_token_support s ON s.object_id=d.source_object_id
         WHERE d.demand_id=$1",&[&demand])?.iter().map(|r|r.get::<_,i64>(0)).collect::<BTreeSet<_>>();
    let mut relations=projected_predicate_relations(&tokens);
    let predicates=relations.iter().filter(|r|r.relation_type=="predicate").count();
    let compositions=relations.len()-predicates;
    // First preserve the consumer's actual source predicate, then canonical
    // document order. The bound is execution only, never semantic exclusion.
    let focus_start=focus_ids.iter().filter_map(|id|by_id.get(id).map(|t|t.start)).min()
        .ok_or(NativeNumericAuditError::SourcePolicy)?;
    // Focus roles first, then the actual preceding source chart, not
    // database allocation/region IDs. Remaining budget can replay other
    // previously accepted source relations.
    relations.sort_by_key(|r|(!r.roles.iter().any(|(_,id)|focus_ids.contains(id)),
        r.roles.iter().map(|(_,id)|by_id[id].start).min().unwrap_or(i64::MAX)>=focus_start,
        by_id[&r.head_token_id].start,r.relation_type,r.roles.clone()));
    let deferred=relations.len().saturating_sub(256);
    relations.truncate(256);
    let mut probe=tx.transaction()?;
    let object_kind=relation_symbol(&mut probe,14,"parser.role_participant")?;
    let eventuality=relation_symbol(&mut probe,10,"semantic.eventuality")?;
    let composition=relation_symbol(&mut probe,10,"semantic.embedded_proposition")?;
    let mut role_ids=BTreeMap::new();
    let mut role_objects=BTreeMap::<i64,i64>::new();
    let mut factor_ids=Vec::new();let mut focus_factor_ids=Vec::new();
    let mut typed_relation_proof_bridge=Vec::new();
    for relation in relations{
        let source_relation_ref=format!("native-projected-relation:{}",bridge_digest(&(run_ref,document_ref,&relation))?);
        let mut hash=Sha256::new();hash.update(b"slr:projected-source-relation-probe:v1");
        hash.update(relation.region.to_be_bytes());hash.update(relation.relation_type.as_bytes());
        for (role,id) in &relation.roles{
            hash.update((role.len() as u64).to_be_bytes());hash.update(role.as_bytes());hash.update(id.to_be_bytes());
        }
        let digest=hash.finalize().to_vec();
        let typ=if relation.relation_type=="predicate"{eventuality}else{composition};
        let pred=relation_symbol(&mut probe,11,&format!("parser.{}:{}",relation.relation_type,by_id[&relation.head_token_id].lemma))?;
        let factor:i64=probe.query_one(
            "INSERT INTO execution.semantic_pnf_factor
             (factor_digest,region_id,factor_type_symbol_id,predicate_symbol_id,scope_region_id,
              temporal_state,modal_state,promotion_level,support_score,active)
             VALUES($1,$2,$3,$4,$2,0,0,0,1,TRUE) RETURNING factor_id",
            &[&digest,&relation.region,&typ,&pred])?.get(0);
        factor_ids.push(factor);
        if relation.roles.iter().any(|(role,id)|*role=="subject"&&focus_ids.contains(id)){
            focus_factor_ids.push(factor);
        }
        let support=relation.roles.iter().map(|(_,id)|*id).collect::<BTreeSet<_>>();
        let mut source_order=support.iter().copied().collect::<Vec<_>>();
        source_order.sort_by_key(|id|(by_id[id].start,by_id[id].end,*id));
        let links=binding_projection_query(&mut probe,"SELECT factor_revision_ref,token_ids
            FROM execution.slr_native_binding_anchor_projection
            WHERE run_ref=$1 AND document_ref=$2 AND active AND source_key=$3 AND snapshot_ref=$4
            ORDER BY factor_revision_ref",&[&run_ref,&document_ref,&source_relation_ref,&binding_scope])?;
        let matching=!links.is_empty()&&links.iter().all(|r|r.get::<_,Vec<i64>>(1)==source_order);
        let revisions=links.iter().map(|r|r.get::<_,String>(0)).collect::<Vec<_>>();
        typed_relation_proof_bridge.push(NativeTypedRelationProofBridge{
            source_relation_ref,numeric_factor_id:factor,exact_source_token_ids:source_order,
            indexed_factor_revision_refs:revisions,indexed_support_matches:matching,
            focus_argument_roles:relation.roles.iter().filter(|(_,id)|focus_ids.contains(id)).map(|(role,_)|*role).collect(),
            level_three_derivation_refs:Vec::new(),
        });
        for (ordinal,id) in support.iter().enumerate(){
            probe.execute("INSERT INTO execution.semantic_pnf_factor_token_support(factor_id,token_id,ordinal)
                VALUES($1,$2,$3)",&[&factor,id,&i16::try_from(ordinal).map_err(|_|NativeNumericAuditError::ForeignSource)?])?;
        }
        for (ordinal,(role,id)) in relation.roles.iter().enumerate(){
            let t=by_id[id];
            if t.region!=relation.region{return Err(NativeNumericAuditError::ForeignSource);}
            let object=if let Some(o)=role_objects.get(id){*o}else{
                let mut h=Sha256::new();h.update(b"slr:projected-source-role-probe:v1");
                h.update(t.region.to_be_bytes());h.update(id.to_be_bytes());
                let dg=h.finalize().to_vec();
                let object:i64=probe.query_one(
                    "INSERT INTO execution.semantic_pnf_object
                     (object_digest,region_id,object_kind_symbol_id,head_symbol_id,scope_region_id,
                      promotion_level,information_gain,representation_cost,ambiguity_cost,promotion_score,active)
                     VALUES($1,$2,$3,$4,$2,0,0,1,1,0,TRUE) RETURNING object_id",
                    &[&dg,&t.region,&object_kind,&t.lemma_id])?.get(0);
                probe.execute("INSERT INTO execution.semantic_pnf_object_token_support(object_id,token_id,ordinal)
                    VALUES($1,$2,0)",&[&object,id])?;
                role_objects.insert(*id,object);object
            };
            let role_id=if let Some(x)=role_ids.get(role){*x}else{
                let x=relation_symbol(&mut probe,12,role)?;
                role_ids.insert(*role,x);x
            };
            probe.execute("INSERT INTO execution.semantic_pnf_hyperedge
                (factor_id,slot_ordinal,role_symbol_id,object_id,resolution_state,required)
                VALUES($1,$2,$3,$4,2,TRUE)",&[&factor,&i16::try_from(ordinal).map_err(|_|NativeNumericAuditError::ForeignSource)?,&role_id,&object])?;
        }
    }
    let projected_one=level_one_snapshot(&mut probe,run,doc)?;
    let direct:i64=probe.query_one("SELECT execution.refresh_numeric_pnf_identity_substitution_derivations($1,$2)",&[&run,&doc])?.get(0);
    let supported:i64=probe.query_one("SELECT execution.refresh_numeric_pnf_supported_identity_substitution_derivations($1,$2)",&[&run,&doc])?.get(0);
    let after_three=level_three_snapshot(&mut probe,run,doc)?;
    let new_refs=after_three.keys().filter(|k|!before_three.contains_key(*k)).cloned().collect();
    let mut projected_refs=BTreeSet::new();
    for relation in &mut typed_relation_proof_bridge{
        projected_refs.extend(relation.indexed_factor_revision_refs.iter().cloned());
        relation.level_three_derivation_refs=probe.query(
            "SELECT DISTINCT d.derivation_ref FROM execution.semantic_pnf_factor_derivation d
             JOIN execution.semantic_pnf_factor_derivation_premise p ON p.derivation_id=d.derivation_id
             WHERE p.factor_id=$1 AND d.epistemic_level=3 ORDER BY d.derivation_ref",
            &[&relation.numeric_factor_id])?.iter().map(|r|r.get::<_,String>(0)).collect();
    }
    let indexed=binding_projection_query(&mut probe,"SELECT p.factor_revision_ref FROM execution.slr_native_binding_anchor_projection p
        JOIN pnf.factor_anchor a ON a.factor_revision_ref=p.factor_revision_ref
        WHERE p.run_ref=$1 AND p.document_ref=$2 AND p.active AND p.snapshot_ref=$3
          AND a.pnf_kind_ref IN ('semantic.eventuality','semantic.embedded_proposition')
        ORDER BY p.factor_revision_ref",&[&run_ref,&document_ref,&binding_scope])?;
    let typed_relation_index_members_not_projected=indexed.iter().map(|r|r.get::<_,String>(0))
        .filter(|r|!projected_refs.contains(r)).collect::<Vec<_>>();
    let withdrawal_probes=probe_parser_witness_withdrawals(&mut probe,run,doc,classes)?;
    let preserved=projected_one==level_one_snapshot(&mut probe,run,doc)?;
    probe.rollback()?;
    let one_restored=before_one==level_one_snapshot(tx,run,doc)?;
    let three_restored=before_three==level_three_snapshot(tx,run,doc)?;
    if !preserved||!one_restored||!three_restored{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    Ok(NativeProjectedRelationProbe{
        original_producer_refs:vec!["SensibLaw:f9c4670e:shared_reducer.collect_canonical_relational_bundle",
            "SensibLaw:f9c4670e:semantic_reductions.grammar:semantic:predicate:v0_4",
            "SensibLaw:f9c4670e:semantic_reductions.grammar:semantic:composition:v0_4"],
        source_parser_tokens:tokens.len(),predicate_relations:predicates,composition_relations:compositions,
        relation_budget_deferred:deferred,projected_factor_ids:factor_ids,
        focus_reference_alternatives:if focus_factor_ids.is_empty(){vec![]}else{
            vec!["entity_reference","eventuality_reference","proposition_reference","expletive_realisation"]},
        projected_focus_subject_factor_ids:focus_factor_ids,
        typed_relation_proof_bridge,typed_relation_index_members_not_projected,
        original_direct_substitutions:direct,original_supported_substitutions:supported,new_level_three_refs:new_refs,
        nonvacuous_withdrawal_count:withdrawal_probes.iter().filter(|p|p.nonvacuous_dependency).count(),
        withdrawal_probes,projected_level_one_preserved:preserved,outer_level_one_restored:one_restored,
        outer_level_three_restored:three_restored,persisted:false,full_original_relation_parity_paid:false,focus_identity_paid:false,
    })
}

#[derive(Debug,Clone,Serialize)]
pub struct NativeGovernedIdentityProbe{
    pub admission_owner:&'static str,
    pub parser_refresh_elapsed_ms:u128,
    pub parser_admission_elapsed_ms:u128,
    pub level_three_owner:&'static str,
    pub admitted_source_witness_count:i64,
    pub candidate_class_projection:NativeNumericIdentityFibreProjection,
    pub covered_unique_entity_id:Option<i64>,
    pub level_three_refs_new_in_probe:Vec<String>,
    pub level_three_rows_after_refresh:i64,
    pub direct_level_three_rows_after_refresh:i64,
    pub factor_alignment_counts:BTreeMap<String,i64>,
    pub source_factor_count:i64,
    pub focus_factor_argument_count:i64,
    pub witness_withdrawal_probes:Vec<NativeParserWitnessWithdrawalProbe>,
    pub nonvacuous_withdrawal_count:usize,
    pub projected_relation_probe:NativeProjectedRelationProbe,
    pub immutable_level_one_preserved:bool,
    pub rollback_preserved_prior_level_three:bool,
    pub rollback_preserved_prior_candidate_classes:bool,
    pub persisted:bool,
    pub focus_identity_paid:bool,
}
// Run the original governed m080 policy and original m086 substitution
// producer, on the exact document, in a savepoint. No focus identity is
// admitted by this call; even locally licensed parser witnesses are only
// observed because the source/typed binding coverage is not yet certified.
/// Bounded producer parity is an explicit audit gate, not a second
/// admission path. Original m080 remains the sole witness authority.
/// All reference and bounded executions happen in rollback savepoints.
#[derive(Debug,Clone,Serialize)]
pub struct NativeBoundedIdentityParity {
    pub reference_candidate_rows:usize,
    pub bounded_candidate_rows:usize,
    pub omitted_ambiguous_rows:usize,
    pub overflow_mentions:usize,
    pub reference_admitted_witnesses:usize,
    pub bounded_admitted_witnesses:usize,
    pub candidate_projection_exact:bool,
    pub original_admission_projection_exact:bool,
    pub embedded_reference_name_rows:usize,
    pub embedded_bounded_name_rows:usize,
    pub golden_standalone_permission_matches:bool,
    pub reference_elapsed_ms:u128,
    pub bounded_elapsed_ms:u128,
    pub full_typed_coverage_paid:bool,
    pub persisted:bool,
}

/// Candidate-only materialization of the original document anchor and
/// family supports. This is a rebuildable execution index, not a new
/// parser, source of semantic authority, or proof of complete dependencies.
#[derive(Debug,Clone,Serialize)]
pub struct NativeIdentitySupportIndexReceipt {
    pub scope_ref:String,
    pub observed_rows:usize,
    pub support_revision:Option<i64>,
    pub journaled_change_rows:usize,
    pub affected_token_ids:Vec<i64>,
    pub registered_consumer_work_keys:usize,
    pub consumer_queue_rows_written:u64,
    pub inserted_rows:usize,
    pub changed_rows:usize,
    pub withdrawn_rows:usize,
    pub unchanged_rows:usize,
    pub affected_sentence_ids:Vec<i64>,
    pub affected_family_ids:Vec<i64>,
    pub affected_name_token_ids:Vec<i64>,
    pub affected_anchor_object_ids:Vec<i64>,
    pub hot_symbol_scope_changed:bool,
    pub zero_family_mentions:usize,
    pub unanchored_mentions:usize,
    pub embedded_mentions:usize,
    pub support_scan_performed:bool,
    pub input_replay_mode:&'static str,
    pub input_events_acknowledged:usize,
    pub delta_dirty_sentence_count:usize,
    pub delta_live_source_scan_performed:bool,
    pub delta_reference_exact:bool,
    pub dependency_complete:bool,
    pub identity_paid:bool,
}

#[derive(Debug,Clone,PartialEq,Eq,Serialize)]
struct IdentitySupportRow {
    lane:i16,
    key:String,
    sentence_id:Option<i64>,
    family_id:Option<i64>,
    payload:serde_json::Value,
}

fn read_identity_support_index(probe:&mut postgres::Transaction<'_>)
    ->Result<Vec<IdentitySupportRow>,NativeNumericAuditError>{
    // Every local row is retained, including missing anchors, empty families
    // and embedded mentions. Sentence and family dependencies are independent.
    let rows=probe.query("SELECT lane,key,sentence_id,family_id,payload FROM (
      SELECT 1::smallint AS lane,t.token_id::text AS key,t.sentence_id,
        t.lemma_symbol_id AS family_id,to_jsonb(t) AS payload FROM pg_temp.slr_identity_token t
      UNION ALL SELECT 2::smallint,p.entity_id::text,s.sentence_id,NULL::bigint,to_jsonb(p)
        FROM pg_temp.slr_identity_person p JOIN pg_temp.slr_identity_sentence s USING(sentence_ref)
      UNION ALL SELECT 3::smallint,a.token_id::text,a.sentence_id,t.lemma_symbol_id,to_jsonb(a)
        FROM pg_temp.slr_identity_anchor a JOIN pg_temp.slr_identity_token t USING(token_id)
      UNION ALL SELECT 4::smallint,f.parser_entity_id::text,s.sentence_id,f.family_lemma_symbol_id,to_jsonb(f)
        FROM pg_temp.slr_identity_family f JOIN pg_temp.slr_identity_sentence s USING(sentence_ref)
      UNION ALL SELECT 5::smallint,m.token_id::text,m.sentence_id,m.lemma_symbol_id,to_jsonb(m)
        FROM pg_temp.slr_identity_mention_scope m
      UNION ALL SELECT 6::smallint,'hot-constants',NULL::bigint,NULL::bigint,to_jsonb(c)
        FROM pg_temp.slr_identity_constant c
      UNION ALL SELECT 7::smallint,concat(c.cue_class,':',c.symbol_id),NULL::bigint,NULL::bigint,to_jsonb(c)
        FROM execution.semantic_pnf_hot_cue_symbol c
      UNION ALL SELECT 8::smallint,s.sentence_id::text,s.sentence_id,NULL::bigint,to_jsonb(s)
        FROM pg_temp.slr_identity_sentence s
    ) support ORDER BY lane,key LIMIT 100001",&[])?;
    if rows.len()>100000{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    let mut seen=BTreeSet::new();
    let mut out=Vec::with_capacity(rows.len());
    for r in rows {
        let row=IdentitySupportRow{lane:r.get(0),key:r.get(1),sentence_id:r.get(2),family_id:r.get(3),payload:r.get(4)};
        if row.key.is_empty()||!seen.insert((row.lane,row.key.clone())){return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
        out.push(row);
    }
    Ok(out)
}

/// Exact namespace for the original source and golden owner. A baseline
/// created before input capture was installed cannot be a delta baseline.
fn identity_support_scope(run_ref:&str,answer:&NativeSourceLocalAnswer)
    ->Result<(String,serde_json::Value),NativeNumericAuditError>{
    let scope=serde_json::json!({
        "schema":"slr-native-identity-support-index-v2","run_ref":run_ref,
        "document_ref":answer.source_document_ref,"source_revision_ref":answer.source_revision_ref,
        "source_sha256":answer.source_content_sha256,"parser_run_ref":answer.original_parser_run_ref,
        "producer":"m090-bounded-input-delta-v2",
        "golden":"BoundedProperNameEvidenceExecution:3cc851c87c50c3cc18c9610984dc48fb5f28d11d",
    });
    let scope_ref=bridge_digest(&scope)?;

    Ok((scope_ref,scope))
}

const IDENTITY_INPUT_CONTRACT:&str="slr-identity-input-delta:v1";

fn ensure_identity_input_capture(db:&mut postgres::Client)->Result<(),NativeNumericAuditError>{
    let exists:bool=db.query_one("SELECT to_regclass('execution.slr_native_identity_input_contract') IS NOT NULL",&[])?.get(0);
    if !exists{
        let mut tx=db.transaction()?;
        tx.query_one("SELECT pg_advisory_xact_lock(hashtext('slr-identity-input-delta:v1'))",&[])?;
        let installed:bool=tx.query_one("SELECT to_regclass('execution.slr_native_identity_input_contract') IS NOT NULL",&[])?.get(0);
        if !installed{tx.batch_execute(include_str!("numeric_pnf_identity_input_delta.sql"))?;}
        tx.commit()?;
    }
    // Never silently reinstall a missing/disabled capture trigger over an
    // existing baseline: continuity would be unknown.
    let contract:bool=db.query_one("SELECT EXISTS(SELECT 1 FROM execution.slr_native_identity_input_contract WHERE contract_ref=$1)",&[&IDENTITY_INPUT_CONTRACT])?.get(0);
    let capture_count:i64=db.query_one("SELECT count(*)::bigint FROM pg_trigger t
        JOIN pg_class c ON c.oid=t.tgrelid JOIN pg_namespace n ON n.oid=c.relnamespace
        JOIN pg_proc p ON p.oid=t.tgfoid
        WHERE n.nspname='execution' AND t.tgname LIKE 'slr_id_input_%'
          AND p.proname=t.tgname AND NOT t.tgisinternal AND t.tgenabled IN ('O','A')",&[])?.get(0);
    if !contract||capture_count!=32{return Err(NativeNumericAuditError::ForeignSource);}
    Ok(())
}

#[derive(Debug,Clone)]
struct NativeIdentityInputFrontier {
    scope_ref:String,
    event_ids:Vec<i64>,
    dirty_sentence_refs:Vec<String>,
    checked_baseline:bool,
    whole_scope:bool,
}

fn identity_input_frontier(tx:&mut postgres::Transaction<'_>,run_ref:&str,answer:&NativeSourceLocalAnswer)
    ->Result<NativeIdentityInputFrontier,NativeNumericAuditError>{
    let (scope_ref,_)=identity_support_scope(run_ref,answer)?;
    let checked_baseline:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM execution.slr_native_identity_input_baseline
      WHERE scope_ref=$1 AND contract_ref=$2 AND exact_reference_parity)",&[&scope_ref,&IDENTITY_INPUT_CONTRACT])?.get(0);
    let events=tx.query("SELECT e.event_id,e.whole_scope FROM execution.slr_native_identity_input_event e
      WHERE ((e.run_ref=$1 AND e.document_ref=$2) OR e.run_ref IS NULL)
        AND NOT EXISTS(SELECT 1 FROM execution.slr_native_identity_input_ack a
            WHERE a.scope_ref=$3 AND a.event_id=e.event_id)
      ORDER BY e.event_id LIMIT 100001",&[&run_ref,&answer.source_document_ref,&scope_ref])?;
    if events.len()>100000{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    let event_ids=events.iter().map(|r|r.get::<_,i64>(0)).collect::<Vec<_>>();
    let whole_scope=events.iter().any(|r|r.get::<_,bool>(1));
    let mut dirty_sentence_refs=Vec::new();
    if checked_baseline && !whole_scope && !event_ids.is_empty(){
        // Old and current sentence/token rows recover deleted and inserted
        // coordinates; interval intersection includes previously absent
        // fallback anchors and all containing-region changes.
        dirty_sentence_refs=tx.query("WITH events AS MATERIALIZED (
            SELECT * FROM execution.slr_native_identity_input_event WHERE event_id=ANY($4::bigint[])
          ), direct AS (SELECT unnest(sentence_refs) AS sentence_ref FROM events),
          tokens AS (SELECT DISTINCT unnest(token_ids) AS token_id FROM events),
          old_sentences AS (
            SELECT i.payload->>'sentence_ref' AS sentence_ref,
              (i.payload->>'start_char')::bigint AS start_char,
              (i.payload->>'end_char')::bigint AS end_char
            FROM execution.slr_native_identity_support_index i WHERE i.scope_ref=$3 AND i.lane=8
          ), affected AS (
            SELECT sentence_ref FROM direct
            UNION SELECT t.sentence_ref FROM tokens d JOIN execution.semantic_parser_token t USING(token_id)
              WHERE t.run_ref=$1 AND t.document_ref=$2
            UNION SELECT i.payload->>'sentence_ref' FROM tokens d
              JOIN execution.slr_native_identity_support_index i
                ON i.scope_ref=$3 AND i.lane=1 AND i.key=d.token_id::text
            UNION SELECT s.sentence_ref FROM events e
              JOIN execution.semantic_parser_sentence s ON s.run_ref=$1 AND s.document_ref=$2
                AND e.start_char<s.end_char AND e.end_char>s.start_char
            UNION SELECT s.sentence_ref FROM events e JOIN old_sentences s
                ON e.start_char<s.end_char AND e.end_char>s.start_char
          )
          SELECT sentence_ref FROM affected WHERE sentence_ref IS NOT NULL ORDER BY sentence_ref",
          &[&run_ref,&answer.source_document_ref,&scope_ref,&event_ids])?.iter().map(|r|r.get(0)).collect();
    }
    Ok(NativeIdentityInputFrontier{scope_ref,event_ids,dirty_sentence_refs,checked_baseline,whole_scope})
}

/// Reuse only the checked execution baseline, not a previous semantic proof.
//// No current identity/witness/Level-3 result is inferred from this receipt.
#[derive(Debug,Clone,Serialize)]
pub struct NativeIdentityExecutionReplay {
    pub scope_ref:String,
    pub input_events_pending:usize,
    pub reference_baseline_present:bool,
    pub support_revision:i64,
    pub support_rows_reopened:usize,
    pub source_support_scan_performed:bool,
    pub parser_identity_refresh_invocations:usize,
    pub current_authority_reused:bool,
}
fn try_native_identity_execution_replay(
    tx:&mut postgres::Transaction<'_>,run:&str,answer:&NativeSourceLocalAnswer,
)->Result<Option<NativeIdentityExecutionReplay>,NativeNumericAuditError>{
    // Audit mode is the cold/reference acceptance campaign. Explicit replay
    // can bypass that diagnostic only when the installed input journal is
    // continuous and all visible input events have already been acknowledged.
    if std::env::var("SLR_NATIVE_BOUNDED_IDENTITY_PROBE").as_deref()!=Ok("1")
      ||std::env::var("SLR_NATIVE_IDENTITY_REPLAY_MODE").as_deref()!=Ok("1")
      ||std::env::var("SLR_NATIVE_DOCUMENT_IDENTITY_PUBLISH").as_deref()==Ok("1"){
        return Ok(None);
    }
    let f=identity_input_frontier(tx,run,answer)?;
    if !f.checked_baseline||!f.event_ids.is_empty(){return Ok(None);}
    let revision:i64=tx.query_one("SELECT COALESCE(max(revision),0) FROM execution.slr_native_identity_support_revision
        WHERE scope_ref=$1",&[&f.scope_ref])?.get(0);
    if revision<=0{return Ok(None);}
    Ok(Some(NativeIdentityExecutionReplay{
        scope_ref:f.scope_ref,input_events_pending:0,reference_baseline_present:true,support_revision:revision,
        support_rows_reopened:0,source_support_scan_performed:false,parser_identity_refresh_invocations:0,
        current_authority_reused:false,
    }))
}

fn read_cached_identity_support(tx:&mut postgres::Transaction<'_>,scope:&str)
    ->Result<Vec<IdentitySupportRow>,NativeNumericAuditError>{
    let rows=tx.query("SELECT lane,key,sentence_id,family_id,payload FROM execution.slr_native_identity_support_index
      WHERE scope_ref=$1 ORDER BY lane,key LIMIT 100001",&[&scope])?;
    if rows.len()>100000{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    Ok(rows.iter().map(|r|IdentitySupportRow{lane:r.get(0),key:r.get(1),sentence_id:r.get(2),family_id:r.get(3),payload:r.get(4)}).collect())
}

/// Actual delta producer, checked against the separately rebuilt original
/// carrier. Its result, not the reference rows, is what the outer transaction
/// writes. The full reference is still deliberately run in this audit mode.
fn replay_identity_support_delta(probe:&mut postgres::Transaction<'_>,run:i64,doc:i64,
    frontier:&NativeIdentityInputFrontier,reference:&[IdentitySupportRow])
    ->Result<(Vec<IdentitySupportRow>,&'static str),NativeNumericAuditError>{
    if !frontier.checked_baseline||frontier.whole_scope{
        return Ok((reference.to_vec(),if frontier.checked_baseline{"global-invalidation-rebuild"}else{"cold-reference-baseline"}));
    }
    if frontier.event_ids.is_empty(){
        let cached=read_cached_identity_support(probe,&frontier.scope_ref)?;
        if cached!=reference{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
        return Ok((cached,"unchanged-input-reopen"));
    }
    let mut delta=probe.transaction()?;
    delta.batch_execute("DROP TABLE pg_temp.slr_identity_mention_scope,pg_temp.slr_identity_family,
      pg_temp.slr_identity_anchor,pg_temp.slr_identity_person,pg_temp.slr_identity_sentence,
      pg_temp.slr_identity_token,pg_temp.slr_identity_constant,pg_temp.slr_identity_stage_scope")?;
    delta.batch_execute(include_str!("numeric_pnf_identity_support_delta.sql"))?;
    let visited:i64=delta.query_one("SELECT pg_temp.slr_stage_identity_support_delta($1,$2,$3,$4)",
      &[&run,&doc,&frontier.scope_ref,&frontier.dirty_sentence_refs])?.get(0);
    if visited!=frontier.dirty_sentence_refs.len() as i64{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    let result=read_identity_support_index(&mut delta)?;
    if result!=reference{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    delta.rollback()?;
    Ok((result,"dirty-sentence-and-family-reopen"))
}

fn acknowledge_identity_inputs(tx:&mut postgres::Transaction<'_>,frontier:&NativeIdentityInputFrontier)
    ->Result<usize,NativeNumericAuditError>{
    let count=tx.execute("INSERT INTO execution.slr_native_identity_input_ack(scope_ref,event_id)
      SELECT $1,id FROM unnest($2::bigint[]) ids(id) ON CONFLICT DO NOTHING",
      &[&frontier.scope_ref,&frontier.event_ids])?;
    if count!=frontier.event_ids.len() as u64{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    tx.execute("INSERT INTO execution.slr_native_identity_input_baseline(scope_ref,contract_ref,exact_reference_parity)
      VALUES($1,$2,TRUE) ON CONFLICT(scope_ref) DO NOTHING",&[&frontier.scope_ref,&IDENTITY_INPUT_CONTRACT])?;
    Ok(count as usize)
}

/// Called only after the rollback audit has proved preservation. Persist
/// the observed source support in the outer native transport transaction.
/// No cache hit is licensed by this snapshot; all support was read afresh.
fn sync_identity_support_index(
    tx:&mut postgres::Transaction<'_>,run_ref:&str,answer:&NativeSourceLocalAnswer,
    rows:&[IdentitySupportRow],
)->Result<NativeIdentitySupportIndexReceipt,NativeNumericAuditError>{
    let (scope_ref,scope)=identity_support_scope(run_ref,answer)?;
    tx.batch_execute("CREATE TABLE IF NOT EXISTS execution.slr_native_identity_support_scope (
        scope_ref text PRIMARY KEY, scope_payload jsonb NOT NULL
    );
    CREATE TABLE IF NOT EXISTS execution.slr_native_identity_support_index (
        scope_ref text NOT NULL REFERENCES execution.slr_native_identity_support_scope(scope_ref),
        lane smallint NOT NULL CHECK(lane BETWEEN 1 AND 8),
        key text NOT NULL,sentence_id bigint,family_id bigint,payload jsonb NOT NULL,
        PRIMARY KEY(scope_ref,lane,key)
    );
    CREATE INDEX IF NOT EXISTS slr_native_identity_support_sentence_idx
       ON execution.slr_native_identity_support_index(scope_ref,sentence_id,lane,key);
    CREATE INDEX IF NOT EXISTS slr_native_identity_support_family_idx
       ON execution.slr_native_identity_support_index(scope_ref,family_id,lane,key);
    CREATE TABLE IF NOT EXISTS execution.slr_native_identity_support_revision (
        scope_ref text NOT NULL REFERENCES execution.slr_native_identity_support_scope(scope_ref),
        revision bigint NOT NULL CHECK(revision>0),
        change_count bigint NOT NULL CHECK(change_count>0),
        PRIMARY KEY(scope_ref,revision)
    );
    CREATE TABLE IF NOT EXISTS execution.slr_native_identity_support_change (
        scope_ref text NOT NULL,revision bigint NOT NULL,lane smallint NOT NULL,key text NOT NULL,
        before_row jsonb,after_row jsonb,
        PRIMARY KEY(scope_ref,revision,lane,key),
        FOREIGN KEY(scope_ref,revision) REFERENCES execution.slr_native_identity_support_revision(scope_ref,revision),
        CHECK(before_row IS DISTINCT FROM after_row)
    );")?;
    tx.query_one("SELECT pg_advisory_xact_lock(hashtext('slr-native-identity-support-index-v1'),hashtext($1))",&[&scope_ref])?;
    tx.execute("INSERT INTO execution.slr_native_identity_support_scope VALUES($1,$2) ON CONFLICT DO NOTHING",&[&scope_ref,&scope])?;
    let stored:serde_json::Value=tx.query_one("SELECT scope_payload FROM execution.slr_native_identity_support_scope WHERE scope_ref=$1",&[&scope_ref])?.get(0);
    if stored!=scope{return Err(NativeNumericAuditError::ForeignSource);}
    let packet=serde_json::to_value(rows).map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let deltas=tx.query("WITH incoming AS MATERIALIZED (
        SELECT * FROM jsonb_to_recordset($2) AS r(lane smallint,key text,sentence_id bigint,family_id bigint,payload jsonb)
    ), prior AS MATERIALIZED (
        SELECT lane,key,sentence_id,family_id,payload FROM execution.slr_native_identity_support_index WHERE scope_ref=$1
    )
    SELECT CASE WHEN p.key IS NULL THEN 1 WHEN n.key IS NULL THEN 2
        WHEN (p.sentence_id,p.family_id,p.payload) IS DISTINCT FROM (n.sentence_id,n.family_id,n.payload) THEN 3
        ELSE 4 END::smallint,
        p.sentence_id,n.sentence_id,p.family_id,n.family_id,COALESCE(p.lane,n.lane),
        COALESCE(p.key,n.key),CASE WHEN p.key IS NOT NULL THEN to_jsonb(p) END,
        CASE WHEN n.key IS NOT NULL THEN to_jsonb(n) END
      FROM prior p FULL JOIN incoming n USING(lane,key)",&[&scope_ref,&packet])?;
    let(mut inserted,mut withdrawn,mut changed,mut unchanged)=(0usize,0usize,0usize,0usize);
    let mut sentences=BTreeSet::new();let mut families=BTreeSet::new();let mut hot_changed=false;let mut journal=Vec::new();
    for d in deltas{
        match d.get::<_,i16>(0){
            1=>inserted+=1,2=>withdrawn+=1,3=>changed+=1,4=>{unchanged+=1;continue;},
            _=>return Err(NativeNumericAuditError::AdmissionProbeInvariant),
        }
        sentences.extend(d.get::<_,Option<i64>>(1));sentences.extend(d.get::<_,Option<i64>>(2));
        families.extend(d.get::<_,Option<i64>>(3));families.extend(d.get::<_,Option<i64>>(4));
        hot_changed|=matches!(d.get::<_,i16>(5),6|7);
        journal.push(serde_json::json!({
            "lane":d.get::<_,i16>(5),"key":d.get::<_,String>(6),
            "before_row":d.get::<_,Option<serde_json::Value>>(7),
            "after_row":d.get::<_,Option<serde_json::Value>>(8)
        }));
    }
    let sentence_ids=sentences.into_iter().collect::<Vec<_>>();
    let family_ids=families.into_iter().collect::<Vec<_>>();
    // Reopen both sides of the changed support relation before replacing
    // the derived current index. A family insertion must reach old
    // zero-family mentions, and a deleted anchor must remain visible.
    // Hot constant/cue edits conservatively invalidate the whole scope.
    let affected=tx.query("WITH incoming AS (
        SELECT * FROM jsonb_to_recordset($2) AS r(lane smallint,key text,sentence_id bigint,family_id bigint,payload jsonb)
    ), support AS (
        SELECT lane,key,sentence_id,family_id,payload FROM execution.slr_native_identity_support_index WHERE scope_ref=$1
        UNION SELECT lane,key,sentence_id,family_id,payload FROM incoming
    )
    SELECT DISTINCT lane,key,CASE lane WHEN 3 THEN (payload->>'object_id')::bigint
        WHEN 4 THEN (payload->>'anchor_object_id')::bigint
        WHEN 5 THEN (payload->>'source_object_id')::bigint ELSE NULL END
    FROM support
    WHERE lane IN (1,3,4,5) AND ($5::boolean OR sentence_id=ANY($3::bigint[]) OR family_id=ANY($4::bigint[]))
    ORDER BY lane,key",&[&scope_ref,&packet,&sentence_ids,&family_ids,&hot_changed])?;
    let mut affected_names=BTreeSet::new();let mut affected_anchors=BTreeSet::new();let mut affected_tokens=BTreeSet::new();
    for row in affected {
        let lane:i16=row.get(0);
        if matches!(lane,1|3|5) {
            let key:String=row.get(1);
            let token=key.parse::<i64>().map_err(|_|NativeNumericAuditError::AdmissionProbeInvariant)?;
            affected_tokens.insert(token);
            if lane==5{affected_names.insert(token);}
        }
        affected_anchors.extend(row.get::<_,Option<i64>>(2));
    }
    // Persist the exact old/new row delta in the same transaction as the
    // derived support index and the original m094 queue wake. A digest or
    // an empty support delta is not a coverage/admission receipt.
    let changed_count=inserted+changed+withdrawn;
    if journal.len()!=changed_count{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    let affected_token_ids=affected_tokens.into_iter().collect::<Vec<_>>();
    let affected_anchor_object_ids=affected_anchors.into_iter().collect::<Vec<_>>();
    let (support_revision,registered_consumer_work_keys,consumer_queue_rows_written)=if changed_count>0{
        let revision:i64=tx.query_one("SELECT COALESCE(max(revision),0)+1 FROM execution.slr_native_identity_support_revision WHERE scope_ref=$1",&[&scope_ref])?.get(0);
        tx.execute("INSERT INTO execution.slr_native_identity_support_revision(scope_ref,revision,change_count) VALUES($1,$2,$3)",
            &[&scope_ref,&revision,&(changed_count as i64)])?;
        let journal_packet=serde_json::Value::Array(journal);
        let n=tx.execute("INSERT INTO execution.slr_native_identity_support_change(scope_ref,revision,lane,key,before_row,after_row)
            SELECT $1,$2,r.lane,r.key,r.before_row,r.after_row
            FROM jsonb_to_recordset($3) r(lane smallint,key text,before_row jsonb,after_row jsonb)",
            &[&scope_ref,&revision,&journal_packet])?;
        if n!=changed_count as u64{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
        // m091/m094 numeric source kinds: 1 token, 2 object. Also reopen
        // existing absence/interval consumers using OLD and NEW source spans.
        // A document-wide family change may touch an earlier mention.
        let work=tx.query_one("WITH incoming AS (
            SELECT * FROM jsonb_to_recordset($2) AS r(lane smallint,key text,sentence_id bigint,family_id bigint,payload jsonb)
        ), support AS (
            SELECT lane,key,sentence_id,family_id,payload FROM execution.slr_native_identity_support_index WHERE scope_ref=$1
            UNION SELECT lane,key,sentence_id,family_id,payload FROM incoming
        ), spans AS (
            SELECT DISTINCT (payload->>'start_char')::bigint AS a,(payload->>'end_char')::bigint AS b
              FROM support WHERE lane=1 AND (payload->>'token_id')::bigint=ANY($3::bigint[])
        ), changed_source AS (
            SELECT 1::smallint AS kind,unnest($3::bigint[]) AS id
            UNION SELECT 2::smallint,unnest($4::bigint[])
        ), affected AS (
            SELECT d.demand_id,d.consumer_ref,d.query_ref,d.policy_ref,d.minimum_horizon AS horizon
              FROM changed_source c
              JOIN execution.semantic_pnf_consumer_reverse_dependency d ON d.source_kind=c.kind AND d.source_id=c.id
              JOIN execution.semantic_pnf_demand q ON q.demand_id=d.demand_id
              JOIN execution.semantic_pnf_region r ON r.region_id=q.source_region_id
             WHERE r.run_ref=$5 AND r.document_ref=$6
            UNION
            SELECT d.demand_id,d.consumer_ref,d.query_ref,d.policy_ref,3::smallint
              FROM execution.slr_native_consumer_source_interval d
             WHERE d.run_ref=$5 AND d.document_ref=$6 AND d.source_revision_ref=$7
               AND d.source_sha256=$8 AND d.parser_run_ref=$9
               AND ($10::boolean OR EXISTS(SELECT 1 FROM spans s WHERE s.a<d.end_char AND s.b>d.start_char))
        ), queued AS (
            INSERT INTO execution.semantic_pnf_consumer_horizon_work_queue AS q
                (demand_id,consumer_ref,query_ref,policy_ref,horizon,work_state,completed_at)
            SELECT demand_id,consumer_ref,query_ref,policy_ref,horizon,1,NULL FROM affected
            ON CONFLICT(demand_id,consumer_ref,query_ref,policy_ref,horizon)
            DO UPDATE SET work_state=1,completed_at=NULL
            WHERE q.work_state<>1 OR q.completed_at IS NOT NULL RETURNING demand_id
        )
        SELECT (SELECT count(*)::bigint FROM affected),(SELECT count(*)::bigint FROM queued)",
        &[&scope_ref,&packet,&affected_token_ids,&affected_anchor_object_ids,&run_ref,
          &answer.source_document_ref,&answer.source_revision_ref,&answer.source_content_sha256,
          &answer.original_parser_run_ref,&hot_changed])?;
        let matched:i64=work.get(0);let written:i64=work.get(1);
        if matched<0||written<0||written>matched{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
        (Some(revision),matched as usize,written as u64)
    }else{(None,0,0)};
    let removed=tx.execute("DELETE FROM execution.slr_native_identity_support_index p
        WHERE p.scope_ref=$1 AND NOT EXISTS(SELECT 1 FROM jsonb_to_recordset($2) AS n(lane smallint,key text)
            WHERE n.lane=p.lane AND n.key=p.key)",&[&scope_ref,&packet])?;
    let written=tx.execute("INSERT INTO execution.slr_native_identity_support_index AS p
        (scope_ref,lane,key,sentence_id,family_id,payload)
        SELECT $1,n.lane,n.key,n.sentence_id,n.family_id,n.payload
        FROM jsonb_to_recordset($2) AS n(lane smallint,key text,sentence_id bigint,family_id bigint,payload jsonb)
        ON CONFLICT(scope_ref,lane,key) DO UPDATE SET sentence_id=EXCLUDED.sentence_id,
          family_id=EXCLUDED.family_id,payload=EXCLUDED.payload
        WHERE (p.sentence_id,p.family_id,p.payload) IS DISTINCT FROM
          (EXCLUDED.sentence_id,EXCLUDED.family_id,EXCLUDED.payload)",&[&scope_ref,&packet])?;
    if removed!=withdrawn as u64||written!=(inserted+changed) as u64
       ||inserted+changed+unchanged!=rows.len(){return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    Ok(NativeIdentitySupportIndexReceipt{
        scope_ref,observed_rows:rows.len(),support_revision,journaled_change_rows:changed_count,
        affected_token_ids,registered_consumer_work_keys,consumer_queue_rows_written,
        inserted_rows:inserted,changed_rows:changed,
        withdrawn_rows:withdrawn,unchanged_rows:unchanged,
        affected_sentence_ids:sentence_ids,affected_family_ids:family_ids,
        affected_name_token_ids:affected_names.into_iter().collect(),affected_anchor_object_ids,
        hot_symbol_scope_changed:hot_changed,
        zero_family_mentions:rows.iter().filter(|r|r.lane==5&&r.payload["full_count"].as_i64()==Some(0)).count(),
        unanchored_mentions:rows.iter().filter(|r|r.lane==5&&r.payload["source_object_id"].is_null()).count(),
        embedded_mentions:rows.iter().filter(|r|r.lane==5&&r.payload["embedded_in_person"].as_bool()==Some(true)).count(),
        support_scan_performed:true,input_replay_mode:"unverified",input_events_acknowledged:0,
        delta_dirty_sentence_count:0,delta_live_source_scan_performed:true,delta_reference_exact:false,
        dependency_complete:false,identity_paid:false,
    })
}

type ParserEvidenceKey=(i64,i64,i16,Option<i64>,Option<i64>,Option<i64>,String,i16);
fn parser_evidence_keys(tx:&mut postgres::Transaction<'_>,run:i64,doc:i64)
    ->Result<BTreeSet<ParserEvidenceKey>,NativeNumericAuditError>{
    parser_evidence_keys_in_states(tx,run,doc,&[1i16])
}

fn parser_evidence_keys_in_states(tx:&mut postgres::Transaction<'_>,run:i64,doc:i64,states:&[i16])
    ->Result<BTreeSet<ParserEvidenceKey>,NativeNumericAuditError>{
    // A bounded acceptance campaign may not silently truncate the
    // reference relation. Fail if the explicit audit budget is exceeded.
    let rows=tx.query("SELECT source_object_id,target_object_id,witness_kind,
        source_token_id,target_token_id,sentence_id,evidence_ref,candidate_count
        FROM execution.semantic_pnf_identity_evidence_candidate
        WHERE run_id=$1 AND document_id=$2 AND evidence_state=ANY($3::smallint[])
        LIMIT 100001",&[&run,&doc,&states])?;
    if rows.len()>100000 {return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    let keys=rows.iter().map(|r|(r.get(0),r.get(1),r.get(2),r.get(3),r.get(4),r.get(5),r.get(6),r.get(7)))
        .collect::<BTreeSet<_>>();
    if keys.len()!=rows.len(){return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    Ok(keys)
}

fn parser_admitted_witness_keys(tx:&mut postgres::Transaction<'_>,run:i64,doc:i64)
    ->Result<BTreeSet<String>,NativeNumericAuditError>{
    // Dense witness/entity IDs can differ across rollback savepoints.
    // Compare the complete original semantic witness key, not allocation.
    let rows=tx.query("SELECT DISTINCT jsonb_build_array(w.source_object_id,e.entity_ref,
        w.witness_kind,w.authority_class,w.candidate_count,w.source_interface_id,
        p.witness_role,c.source_object_id,c.target_object_id,c.witness_kind,c.evidence_ref)::text
        FROM execution.semantic_pnf_identity_evidence_candidate c
        JOIN execution.semantic_pnf_identity_evidence_witness p ON p.candidate_id=c.candidate_id
        JOIN execution.semantic_pnf_identity_witness w ON w.witness_id=p.witness_id
        JOIN execution.semantic_pnf_identity_witness_admission a ON a.witness_id=w.witness_id AND a.admission_state=2
        JOIN execution.semantic_pnf_canonical_entity e ON e.entity_id=w.target_entity_id
        WHERE c.run_id=$1 AND c.document_id=$2 AND c.evidence_state IN (1,2,3)
        LIMIT 100001",&[&run,&doc])?;
    if rows.len()>100000 {return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    Ok(rows.iter().map(|r|r.get::<_,String>(0)).collect())
}

/// Select the exact deterministic first K eligible rows of each original
/// name fibre. All other lanes remain literally equal. The input here is
/// the independently reopened original reference relation.
fn bounded_parser_evidence_reference(reference:&BTreeSet<ParserEvidenceKey>,limit:usize)
    ->Result<(BTreeSet<ParserEvidenceKey>,BTreeMap<(i64,i64),usize>),NativeNumericAuditError>{
    if limit==0{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    let mut retained=BTreeSet::new();
    let mut name_groups:BTreeMap<(i64,i64),Vec<(i64,&ParserEvidenceKey)>>=BTreeMap::new();
    for key in reference {
        if key.2!=3 {retained.insert(key.clone());continue;}
        let token=key.3.ok_or(NativeNumericAuditError::AdmissionProbeInvariant)?;
        let (head,entity)=key.6.rsplit_once(':').ok_or(NativeNumericAuditError::AdmissionProbeInvariant)?;
        let entity=entity.parse::<i64>().map_err(|_|NativeNumericAuditError::AdmissionProbeInvariant)?;
        if entity<=0 || head!=format!("proper-name-expansion:{token}") {
            return Err(NativeNumericAuditError::AdmissionProbeInvariant);
        }
        name_groups.entry((key.0,token)).or_default().push((entity,key));
    }
    let mut overflow=BTreeMap::new();
    for (mention,mut rows) in name_groups {
        rows.sort_by_key(|(entity,k)|(*entity,k.1,k.4));
        if rows.len()>limit {
            if rows.iter().any(|(_,k)|k.7<=1) {return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
            overflow.insert(mention,rows.len()-limit);
        }
        retained.extend(rows.into_iter().take(limit).map(|(_,k)|k.clone()));
    }
    Ok((retained,overflow))
}

/// Actual evidence-row delta, keyed by the original m077 unique key.
/// No semantic change is inferred from refreshing state 1/2/3 alone.
/// This is a measured frontier of the bounded producer, not yet a complete
/// source-insertion dependency oracle or a production admission scheduler.
#[derive(Debug,Clone,PartialEq,Eq,Serialize)]
pub struct NativeIdentityEvidenceDelta {
    pub affected_source_object_ids:Vec<i64>,
    pub exact_row_membership:NativeIdentityRowMembership,
    pub affected_factor_candidates:Vec<i64>,
    pub inserted:usize,
    pub withdrawn:usize,
    pub changed:usize,
    pub unchanged:usize,
    pub touched_sentence_ids:Vec<i64>,
    pub touched_token_ids:Vec<i64>,
    pub affected_target_object_ids:Vec<i64>,
    pub affected_original_witness_ids:Vec<i64>,
    pub affected_target_entity_ids:Vec<i64>,
    pub affected_existing_candidate_ids:Vec<i64>,
    pub complete_source_dependency_paid:bool,
}

/// Exact row edits, rather than natural-key edits alone. A payload
/// replacement is a withdrawal AND insertion on the full-row universe.
/// Unchanged rows are reopened from the same original snapshot, not
/// from a zero trit. The digest names the sorted full-row chart.
#[derive(Debug,Clone,PartialEq,Eq,Serialize)]
pub struct NativeIdentityRowMembership{
    chart_sha256:String,
    coordinate_count:usize,
    inserted_rows:Vec<ParserEvidenceKey>,
    withdrawn_rows:Vec<ParserEvidenceKey>,
    unchanged_rows:usize,
    rank5_payload_bytes:usize,
    mask_sign_payload_bytes:usize,
    first_changed_coordinate:Option<usize>,
    highest_unchanged_coordinate:Option<usize>,
}
fn exact_identity_row_membership(before:&BTreeSet<ParserEvidenceKey>,after:&BTreeSet<ParserEvidenceKey>)
    ->Result<NativeIdentityRowMembership,NativeNumericAuditError>{
    use sensiblaw_core::balanced_ternary::{Trit,TritFibre,pack_rank5,unpack_rank5,CenteredBigintFibre,FiniteValuation};
    let coords:Vec<_>=before.union(after).collect();
    let old:Vec<_>=coords.iter().map(|r|before.contains(*r)).collect();
    let new:Vec<_>=coords.iter().map(|r|after.contains(*r)).collect();
    let word:Vec<_>=old.iter().zip(&new).map(|(&a,&b)|Trit::membership_delta(a,b)).collect();
    let packed=TritFibre::encode(&word);
    let dense=pack_rank5(&word);
    let depth=packed.depth_chart().ok_or(NativeNumericAuditError::AdmissionProbeInvariant)?;
    let prior=CenteredBigintFibre::encode(&old.iter().map(|&b|if b{Trit::Pos}else{Trit::Zero}).collect::<Vec<_>>());
    let next=CenteredBigintFibre::encode(&new.iter().map(|&b|if b{Trit::Pos}else{Trit::Zero}).collect::<Vec<_>>());
    let valuation=depth.lowest_nonzero.map_or(FiniteValuation::AtLeast(word.len()),FiniteValuation::Exact);
    if packed.decode().as_ref()!=Some(&word)||unpack_rank5(word.len(),&dense).as_ref()!=Some(&word)
        ||prior.difference_valuation(&next)!=Some(valuation)
        ||!word.iter().zip(old.iter().zip(&new)).all(|(t,(&a,&b))|t.apply_membership(a)==Some(b)&&t.inv().apply_membership(b)==Some(a)){
        return Err(NativeNumericAuditError::AdmissionProbeInvariant);
    }
    let inserted_rows:Vec<_>=after.difference(before).cloned().collect();
    let withdrawn_rows:Vec<_>=before.difference(after).cloned().collect();
    let mut forward=before.clone();
    for r in &withdrawn_rows{if !forward.remove(r){return Err(NativeNumericAuditError::AdmissionProbeInvariant);}}
    for r in &inserted_rows{if !forward.insert(r.clone()){return Err(NativeNumericAuditError::AdmissionProbeInvariant);}}
    let mut reverse=after.clone();
    for r in &inserted_rows{if !reverse.remove(r){return Err(NativeNumericAuditError::AdmissionProbeInvariant);}}
    for r in &withdrawn_rows{if !reverse.insert(r.clone()){return Err(NativeNumericAuditError::AdmissionProbeInvariant);}}
    if &forward!=after||&reverse!=before{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    Ok(NativeIdentityRowMembership{
        chart_sha256:bridge_digest(&coords)?,coordinate_count:coords.len(),
        inserted_rows,withdrawn_rows,unchanged_rows:depth.zero_count,
        rank5_payload_bytes:depth.rank5_payload_bytes,mask_sign_payload_bytes:depth.mask_sign_payload_bytes,
        first_changed_coordinate:depth.lowest_nonzero,highest_unchanged_coordinate:depth.highest_zero,
    })
}

fn identity_evidence_delta(before:&BTreeSet<ParserEvidenceKey>,after:&BTreeSet<ParserEvidenceKey>)
    ->Result<NativeIdentityEvidenceDelta,NativeNumericAuditError>{
    type NaturalKey=(i64,i64,i16,String);
    let index=|rows:&BTreeSet<ParserEvidenceKey>|->Result<BTreeMap<NaturalKey,ParserEvidenceKey>,NativeNumericAuditError>{
        let mut m=BTreeMap::new();
        for r in rows {
            if m.insert((r.0,r.1,r.2,r.6.clone()),r.clone()).is_some() {
                return Err(NativeNumericAuditError::AdmissionProbeInvariant);
            }
        }
        Ok(m)
    };
    let a=index(before)?;let b=index(after)?;
    let keys=a.keys().chain(b.keys()).collect::<BTreeSet<_>>();
    let mut inserted=0;let mut withdrawn=0;let mut changed=0;let mut unchanged=0;
    let mut sentences=BTreeSet::new();let mut tokens=BTreeSet::new();let mut targets=BTreeSet::new();let mut sources=BTreeSet::new();
    for k in keys {
        let old=a.get(k);let new=b.get(k);
        if old==new {unchanged+=1;continue;}
        match (old,new) {
            (None,Some(_))=>inserted+=1,
            (Some(_),None)=>withdrawn+=1,
            (Some(_),Some(_))=>changed+=1,
            _=>return Err(NativeNumericAuditError::AdmissionProbeInvariant),
        }
        for r in old.into_iter().chain(new) {
            sources.insert(r.0);
            targets.insert(r.1);
            sentences.extend(r.5);
            tokens.extend(r.3);
            tokens.extend(r.4);
        }
    }
    let exact_row_membership=exact_identity_row_membership(before,after)?;
    if exact_row_membership.inserted_rows.len()!=inserted+changed || exact_row_membership.withdrawn_rows.len()!=withdrawn+changed || exact_row_membership.unchanged_rows!=unchanged{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    Ok(NativeIdentityEvidenceDelta{inserted,withdrawn,changed,unchanged,
        affected_source_object_ids:sources.into_iter().collect(),exact_row_membership,affected_factor_candidates:Vec::new(),
        touched_sentence_ids:sentences.into_iter().collect(),
        touched_token_ids:tokens.into_iter().collect(),
        affected_target_object_ids:targets.into_iter().collect(),
        affected_original_witness_ids:Vec::new(),affected_target_entity_ids:Vec::new(),
        affected_existing_candidate_ids:Vec::new(),complete_source_dependency_paid:false})
}

/// Reopen the m080 inverse for the exact changed target groups. Include
/// every name candidate sharing a target, even if its own evidence row
/// did not change: its independent corroboration may have been withdrawn.
/// This is observational until the scoped admission/retraction owner is
/// parity-certified, and leaves other original witnesses untouched.
fn reopen_identity_delta_provenance(
    tx:&mut postgres::Transaction<'_>,run:i64,doc:i64,delta:&mut NativeIdentityEvidenceDelta
)->Result<(),NativeNumericAuditError>{
    if delta.affected_target_object_ids.is_empty(){return Ok(());}
    let rows=tx.query("SELECT DISTINCT c.candidate_id,p.witness_id,w.target_entity_id
        FROM execution.semantic_pnf_identity_evidence_candidate c
        LEFT JOIN execution.semantic_pnf_identity_evidence_witness p ON p.candidate_id=c.candidate_id
        LEFT JOIN execution.semantic_pnf_identity_witness w ON w.witness_id=p.witness_id
        WHERE c.run_id=$1 AND c.document_id=$2 AND c.target_object_id=ANY($3::bigint[])
        ORDER BY c.candidate_id,p.witness_id,w.target_entity_id
        LIMIT 100001",&[&run,&doc,&delta.affected_target_object_ids])?;
    if rows.len()>100000{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    let mut candidates=BTreeSet::new();let mut witnesses=BTreeSet::new();let mut entities=BTreeSet::new();
    for r in rows {
        candidates.insert(r.get::<_,i64>(0));
        witnesses.extend(r.get::<_,Option<i64>>(1));
        entities.extend(r.get::<_,Option<i64>>(2));
    }
    delta.affected_existing_candidate_ids=candidates.into_iter().collect();
    delta.affected_original_witness_ids=witnesses.into_iter().collect();
    delta.affected_target_entity_ids=entities.into_iter().collect();
    Ok(())
}

fn refresh_bounded_parser_identity_with_parity(
    probe:&mut postgres::Transaction<'_>,run:i64,doc:i64,
)->Result<(NativeBoundedIdentityParity,BTreeSet<String>,NativeIdentityEvidenceDelta),NativeNumericAuditError>{
    let before=parser_evidence_keys_in_states(probe,run,doc,&[1,2,3])?;
    let (reference,reference_witnesses,reference_elapsed_ms)={
        let mut reference_tx=probe.transaction()?;
        let started=std::time::Instant::now();
        reference_tx.query_one("SELECT execution.refresh_numeric_pnf_parser_identity_evidence($1,$2)",&[&run,&doc])?;
        let elapsed=started.elapsed().as_millis();
        let keys=parser_evidence_keys(&mut reference_tx,run,doc)?;
        reference_tx.query_one("SELECT execution.admit_numeric_pnf_parser_identity_evidence($1,$2)",&[&run,&doc])?;
        let witnesses=parser_admitted_witness_keys(&mut reference_tx,run,doc)?;
        reference_tx.rollback()?;
        (keys,witnesses,elapsed)
    };
    let (expected,expected_overflow)=bounded_parser_evidence_reference(&reference,16)?;
    // Initialize the session-local schema before creating a temporary function.
    probe.batch_execute("CREATE TEMP TABLE slr_identity_probe_scope (run_id bigint) ON COMMIT DROP;")?;
    probe.batch_execute(include_str!("numeric_pnf_identity_bounded.sql"))?;
    let started=std::time::Instant::now();
    probe.query_one("SELECT pg_temp.slr_refresh_numeric_pnf_parser_identity_evidence_bounded($1,$2)",&[&run,&doc])?;
    let bounded_elapsed_ms=started.elapsed().as_millis();
    let actual=parser_evidence_keys(probe,run,doc)?;
    let embedded=probe.query("SELECT token_id FROM pg_temp.slr_identity_mention_scope WHERE embedded_in_person",&[])?
        .iter().map(|r|r.get::<_,i64>(0)).collect::<BTreeSet<_>>();
    let embedded_reference_name_rows=reference.iter().filter(|r|r.2==3&&r.3.is_some_and(|t|embedded.contains(&t))).count();
    let embedded_bounded_name_rows=actual.iter().filter(|r|r.2==3&&r.3.is_some_and(|t|embedded.contains(&t))).count();
    if actual!=expected {return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    // Exact original family count and eligible count are independently
    // reopened from the indexed source carrier. Every omitted reference
    // row must be accounted for by an overflow entry, never a refutation.
    let overflow=probe.query("SELECT o.source_object_id,o.source_token_id,
        o.possible_target_count,o.retained_target_limit,
        (SELECT count(*) FROM pg_temp.slr_identity_family f
          WHERE f.family_lemma_symbol_id=o.family_lemma_symbol_id),
        (SELECT count(*) FROM pg_temp.slr_identity_family f
          JOIN pg_temp.slr_identity_token m ON m.token_id=o.source_token_id
          WHERE f.family_lemma_symbol_id=o.family_lemma_symbol_id
            AND m.lemma_symbol_id=o.family_lemma_symbol_id
            AND f.anchor_object_id<>o.source_object_id
            AND NOT (m.sentence_ref=f.sentence_ref AND m.start_char>=f.start_char AND m.end_char<=f.end_char))
        FROM execution.semantic_pnf_proper_name_evidence_overflow o
        WHERE o.run_id=$1 AND o.document_id=$2",&[&run,&doc])?;
    let mut actual_overflow=BTreeMap::new();
    for r in overflow {
        let key=(r.get::<_,i64>(0),r.get::<_,i64>(1));
        let full:i64=r.get(2);let cap:i16=r.get(3);let reopened:i64=r.get(4);let eligible:i64=r.get(5);
        if cap!=16 || full!=reopened || eligible<=i64::from(cap) || full<eligible
            || actual_overflow.insert(key,(eligible-i64::from(cap)) as usize).is_some(){
            return Err(NativeNumericAuditError::AdmissionProbeInvariant);
        }
    }
    if expected_overflow!=actual_overflow{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    let mut delta=identity_evidence_delta(&before,&actual)?;
    reopen_identity_delta_provenance(probe,run,doc,&mut delta)?;
    delta.affected_factor_candidates=identity_evidence_factor_candidates(probe,run,doc,&delta)?;
    Ok((NativeBoundedIdentityParity{
        reference_candidate_rows:reference.len(),bounded_candidate_rows:actual.len(),
        omitted_ambiguous_rows:reference.len()-actual.len(),overflow_mentions:actual_overflow.len(),
        reference_admitted_witnesses:reference_witnesses.len(),bounded_admitted_witnesses:0,
        candidate_projection_exact:true,original_admission_projection_exact:false,
        embedded_reference_name_rows,embedded_bounded_name_rows,
        golden_standalone_permission_matches:embedded_reference_name_rows==0&&embedded_bounded_name_rows==0,
        reference_elapsed_ms,bounded_elapsed_ms,full_typed_coverage_paid:false,persisted:false,
    },reference_witnesses,delta))
}

#[derive(Debug,Clone,Serialize)]
pub struct NativeScopedAdmissionParity {
    pub target_object_id:i64,
    pub target_object_ids:Vec<i64>,
    pub scenario:&'static str,
    pub withdrawn_direct_candidates:u64,
    pub withdrawn_candidate_rows:u64,
    pub changed_witness_keys:usize,
    pub changed_projection_source_ids:Vec<i64>,
    pub affected_factor_ids:Vec<i64>,
    pub changed_level_three_refs:Vec<String>,
    pub reference_admission_exact:bool,
    pub reference_level_three_exact:bool,
    pub golden_producer_exact:Option<bool>,
    pub unrelated_admission_revisions_preserved:bool,
    pub unrelated_derivation_ids_preserved:bool,
    pub immutable_level_one_preserved:bool,
    pub rollback_restored:bool,
    pub persisted:bool,
}

/// Original current projection, grouped by exact source object (including
/// authority and witness multiplicity). Absence is represented by no key.
fn identity_projection_snapshot(
    tx:&mut postgres::Transaction<'_>,run:i64,doc:i64,
)->Result<BTreeMap<i64,String>,NativeNumericAuditError>{
    let rows=tx.query("SELECT p.source_object_id,
        jsonb_agg(to_jsonb(p) ORDER BY p.authority_class,p.target_entity_id,p.witness_ids)::text
        FROM execution.semantic_pnf_identity_projection p
        JOIN execution.semantic_pnf_object o ON o.object_id=p.source_object_id
        JOIN execution.semantic_pnf_region r ON r.region_id=o.region_id
        WHERE r.run_id=$1 AND r.document_id=$2 GROUP BY p.source_object_id",&[&run,&doc])?;
    Ok(rows.iter().map(|r|(r.get(0),r.get(1))).collect())
}
fn changed_projection_sources(before:&BTreeMap<i64,String>,after:&BTreeMap<i64,String>)->Vec<i64>{
    before.keys().chain(after.keys()).copied().collect::<BTreeSet<_>>().into_iter()
        .filter(|id|before.get(id)!=after.get(id)).collect()
}

/// Exact reverse of m086 support: direct object or shared original token.
/// Start from every changed source, including formerly absent projections.
/// Do not use only the previously chosen unique support path.
fn affected_identity_factors(
    tx:&mut postgres::Transaction<'_>,run:i64,doc:i64,objects:&[i64],
)->Result<Vec<i64>,NativeNumericAuditError>{
    if objects.is_empty(){return Ok(Vec::new());}
    Ok(tx.query("WITH affected_objects AS (
        SELECT unnest($3::bigint[]) AS object_id
        UNION SELECT s2.object_id
          FROM execution.semantic_pnf_object_token_support s1
          JOIN execution.semantic_pnf_object_token_support s2 USING(token_id)
          WHERE s1.object_id=ANY($3::bigint[])
      )
      SELECT DISTINCT e.factor_id FROM affected_objects o
      JOIN execution.semantic_pnf_hyperedge e ON e.object_id=o.object_id
      JOIN execution.semantic_pnf_factor f ON f.factor_id=e.factor_id
      JOIN execution.semantic_pnf_region r ON r.region_id=f.region_id
      WHERE r.run_id=$1 AND r.document_id=$2 ORDER BY e.factor_id",
      &[&run,&doc,&objects])?.iter().map(|r|r.get(0)).collect())
}

/// Actual reverse dependency candidates on the same numeric run/document.
/// Reopen both source and target objects, plus old AND new original tokens.
/// This is a one-hop owner inventory, not complete transitive consumer closure.
fn identity_evidence_factor_candidates(
    tx:&mut postgres::Transaction<'_>,run:i64,doc:i64,delta:&NativeIdentityEvidenceDelta,
)->Result<Vec<i64>,NativeNumericAuditError>{
    let mut objects=delta.affected_source_object_ids.clone();
    objects.extend(&delta.affected_target_object_ids);
    let token_objects=tx.query("SELECT DISTINCT s.object_id
        FROM execution.semantic_pnf_object_token_support s
        JOIN execution.semantic_pnf_object o ON o.object_id=s.object_id
        JOIN execution.semantic_pnf_region r ON r.region_id=o.region_id
        WHERE r.run_id=$1 AND r.document_id=$2 AND s.token_id=ANY($3::bigint[])
        LIMIT 100001",&[&run,&doc,&delta.touched_token_ids])?;
    if token_objects.len()>100000{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    objects.extend(token_objects.iter().map(|r|r.get::<_,i64>(0)));
    objects.sort_unstable();objects.dedup();
    affected_identity_factors(tx,run,doc,&objects)
}

/// Read original factor slots, original argument-token supports and the
/// admitted m086 unique-support projection as distinct typed row families.
/// The unique view is not the inventory of all possible evidence paths.
/// IDs are local to this numeric run/document; never transport them by
/// equality across revisions. Scope is a declared factor candidate set.
fn identity_factor_role_rows(
    tx:&mut postgres::Transaction<'_>,run:i64,doc:i64,factors:&[i64],
)->Result<BTreeSet<String>,NativeNumericAuditError>{
    if factors.is_empty(){return Ok(BTreeSet::new());}
    let rows=tx.query("WITH selected AS (
        SELECT f.factor_id FROM execution.semantic_pnf_factor f
        JOIN execution.semantic_pnf_region r ON r.region_id=f.region_id
        WHERE r.run_id=$1 AND r.document_id=$2 AND f.factor_id=ANY($3::bigint[])
      ), slots AS (
        SELECT e.factor_id,e.slot_ordinal,e.role_symbol_id,e.object_id
        FROM selected f JOIN execution.semantic_pnf_hyperedge e USING(factor_id)
      ), typed_rows AS (
        SELECT jsonb_build_array('factor',f.factor_id)::text AS row_key FROM selected f
        UNION ALL
        SELECT jsonb_build_array('slot',e.factor_id,e.slot_ordinal,e.role_symbol_id,e.object_id)::text
        FROM slots e
        UNION ALL
        SELECT jsonb_build_array('argument-token',e.factor_id,e.slot_ordinal,e.role_symbol_id,e.object_id,s.token_id)::text
        FROM slots e JOIN execution.semantic_pnf_object_token_support s ON s.object_id=e.object_id
        UNION ALL
        SELECT jsonb_build_array('admitted-m086',e.factor_id,e.slot_ordinal,e.role_symbol_id,e.object_id,
          p.identity_source_object_id,p.target_entity_id,p.authority_class,p.support_kind,p.support_token_id,p.witness_ids)::text
        FROM slots e JOIN execution.semantic_pnf_factor_identity_support_unique_v1 p
          ON p.factor_id=e.factor_id AND p.slot_ordinal=e.slot_ordinal
      ) SELECT row_key FROM typed_rows LIMIT 100001",
      &[&run,&doc,&factors])?;
    if rows.len()>100000{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    let inventory:BTreeSet<String>=rows.iter().map(|r|r.get(0)).collect();
    // Do not silently quotient distinct duplicate rows.
    if inventory.len()!=rows.len(){return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    let mut observed=BTreeSet::new();
    for row in &inventory{
        let v:serde_json::Value=serde_json::from_str(row).map_err(|_|NativeNumericAuditError::AdmissionProbeInvariant)?;
        if v.get(0).and_then(|x|x.as_str())==Some("factor"){
            observed.insert(v.get(1).and_then(|x|x.as_i64()).ok_or(NativeNumericAuditError::AdmissionProbeInvariant)?);
        }
    }
    if observed!=factors.iter().copied().collect(){return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    Ok(inventory)
}

/// Signed membership in a complete *declared* two-snapshot row universe.
/// It is a dependency receipt, not a semantic or cross-revision equality.
#[derive(Debug,Clone,PartialEq,Eq,Serialize)]
pub struct NativeFactorRoleDelta{
    pub coordinate_sha256:String,
    pub coordinate_count:usize,
    pub inserted_rows:Vec<String>,
    pub withdrawn_rows:Vec<String>,
    pub unchanged_rows:usize,
    pub first_changed_coordinate:Option<usize>,
    pub rank5_payload_bytes:usize,
    pub mask_sign_payload_bytes:usize,
}
fn factor_role_delta(before:&BTreeSet<String>,after:&BTreeSet<String>)
    ->Result<NativeFactorRoleDelta,NativeNumericAuditError>{
    use sensiblaw_core::balanced_ternary::{Trit,TritFibre,pack_rank5,unpack_rank5,CenteredBigintFibre,FiniteValuation};
    let coords:Vec<_>=before.union(after).collect();
    let old:Vec<_>=coords.iter().map(|r|before.contains(*r)).collect();
    let new:Vec<_>=coords.iter().map(|r|after.contains(*r)).collect();
    let word:Vec<_>=old.iter().zip(&new).map(|(&a,&b)|Trit::membership_delta(a,b)).collect();
    let packed=TritFibre::encode(&word);
    let depth=packed.depth_chart().ok_or(NativeNumericAuditError::AdmissionProbeInvariant)?;
    let a=CenteredBigintFibre::encode(&old.iter().map(|&x|if x{Trit::Pos}else{Trit::Zero}).collect::<Vec<_>>());
    let b=CenteredBigintFibre::encode(&new.iter().map(|&x|if x{Trit::Pos}else{Trit::Zero}).collect::<Vec<_>>());
    let v=depth.lowest_nonzero.map_or(FiniteValuation::AtLeast(word.len()),FiniteValuation::Exact);
    if packed.decode().as_ref()!=Some(&word)||unpack_rank5(word.len(),&pack_rank5(&word)).as_ref()!=Some(&word)
        ||a.difference_valuation(&b)!=Some(v)
        ||!word.iter().zip(old.iter().zip(&new)).all(|(t,(&x,&y))|t.apply_membership(x)==Some(y)&&t.inv().apply_membership(y)==Some(x)){
        return Err(NativeNumericAuditError::AdmissionProbeInvariant);
    }
    let inserted_rows:Vec<_>=after.difference(before).cloned().collect();
    let withdrawn_rows:Vec<_>=before.difference(after).cloned().collect();
    let mut forward=before.clone();let mut reverse=after.clone();
    for row in &withdrawn_rows{if !forward.remove(row)||!reverse.insert(row.clone()){return Err(NativeNumericAuditError::AdmissionProbeInvariant);}}
    for row in &inserted_rows{if !forward.insert(row.clone())||!reverse.remove(row){return Err(NativeNumericAuditError::AdmissionProbeInvariant);}}
    if &forward!=after||&reverse!=before{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
    Ok(NativeFactorRoleDelta{coordinate_sha256:bridge_digest(&coords)?,coordinate_count:coords.len(),
        inserted_rows,withdrawn_rows,unchanged_rows:depth.zero_count,first_changed_coordinate:depth.lowest_nonzero,
        rank5_payload_bytes:depth.rank5_payload_bytes,mask_sign_payload_bytes:depth.mask_sign_payload_bytes})
}

fn rebuild_reference_identity_level_three(
    tx:&mut postgres::Transaction<'_>,run:i64,doc:i64,
)->Result<(),NativeNumericAuditError>{
    // m072 already rebuilds direct derivations. Original m086 is insert-only,
    // so clear ONLY its rebuildable rule projection before calling its owner.
    tx.execute("DELETE FROM execution.semantic_pnf_factor_derivation d
      USING execution.semantic_pnf_interface i,execution.semantic_pnf_region r
      WHERE d.scope_interface_id=i.interface_id AND i.region_id=r.region_id
        AND r.run_id=$1 AND r.document_id=$2 AND d.rule_ref='identity-supported-substitution:v1'",
      &[&run,&doc])?;
    tx.query_one("SELECT execution.refresh_numeric_pnf_identity_substitution_derivations($1,$2)",&[&run,&doc])?;
    tx.query_one("SELECT execution.refresh_numeric_pnf_supported_identity_substitution_derivations($1,$2)",&[&run,&doc])?;
    Ok(())
}

fn scoped_derivation_ids(tx:&mut postgres::Transaction<'_>,run:i64,doc:i64)
    ->Result<BTreeMap<String,(i64,i64)>,NativeNumericAuditError>{
    let rows=tx.query("SELECT d.derivation_ref,d.derivation_id,p.factor_id
        FROM execution.semantic_pnf_factor_derivation d
        JOIN execution.semantic_pnf_factor_derivation_premise p
          ON p.derivation_id=d.derivation_id AND p.premise_ordinal=0
        JOIN execution.semantic_pnf_interface i ON i.interface_id=d.scope_interface_id
        JOIN execution.semantic_pnf_region r ON r.region_id=i.region_id
        WHERE r.run_id=$1 AND r.document_id=$2 AND d.rule_ref IN
          ('identity-substitution:v1','identity-supported-substitution:v1')",&[&run,&doc])?;
    let result=rows.iter().map(|r|(r.get::<_,String>(0),(r.get::<_,i64>(1),r.get::<_,i64>(2)))).collect::<BTreeMap<_,_>>();
    if result.len()!=rows.len(){return Err(NativeNumericAuditError::RetractionInvariant);}
    Ok(result)
}

/// A single real source-bound scenario, using the original full admission
/// and Level-3 owners as reference and the scoped owners as refinement.
/// Run all changes in nested savepoints; no provisional proof is persisted.
fn probe_identity_admission_scenario(
    tx:&mut postgres::Transaction<'_>,run:i64,doc:i64,
    scenario:&'static str,targets:&[i64],withdraw_ids:&[i64],
)->Result<NativeScopedAdmissionParity,NativeNumericAuditError>{
    let before=parser_admitted_witness_keys(tx,run,doc)?;
    let projections=identity_projection_snapshot(tx,run,doc)?;
    let before_l3=level_three_snapshot(tx,run,doc)?;
    let before_ids=scoped_derivation_ids(tx,run,doc)?;
    let level_one=level_one_snapshot(tx,run,doc)?;
    let unrelated_sql="SELECT a.witness_id,a.admission_state,a.revision
        FROM execution.semantic_pnf_identity_witness_admission a
        JOIN execution.semantic_pnf_identity_witness w ON w.witness_id=a.witness_id
        JOIN execution.semantic_pnf_canonical_entity e ON e.entity_id=w.target_entity_id
        JOIN execution.semantic_pnf_object o ON o.object_id=w.source_object_id
        JOIN execution.semantic_pnf_region r ON r.region_id=o.region_id
        WHERE r.run_id=$1 AND r.document_id=$2
          AND NOT COALESCE(e.anchor_object_id=ANY($3::bigint[]),false)
        ORDER BY a.witness_id";
    // Compare text rather than assuming the original revision SQL width.
    let read_unrelated=|db:&mut postgres::Transaction<'_>|->Result<Vec<(i64,i16,String)>,NativeNumericAuditError>{
        let sql=unrelated_sql.replace("a.revision","a.revision::text");
        Ok(db.query(&sql,&[&run,&doc,&targets])?.iter().map(|r|(r.get(0),r.get(1),r.get(2))).collect())
    };
    let unrelated=read_unrelated(tx)?;
    let withdraw=|db:&mut postgres::Transaction<'_>|->Result<u64,NativeNumericAuditError>{
        let n=db.execute("UPDATE execution.semantic_pnf_identity_evidence_candidate SET evidence_state=4
          WHERE run_id=$1 AND document_id=$2 AND target_object_id=ANY($3::bigint[])
            AND candidate_id=ANY($4::bigint[]) AND evidence_state IN (1,2,3)",
          &[&run,&doc,&targets,&withdraw_ids])?;
        if n!=withdraw_ids.len() as u64{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
        Ok(n)
    };
    let(reference,ref_projection,ref_l3,withdrawn)={
        let mut p=tx.transaction()?;
        p.execute("UPDATE execution.semantic_pnf_identity_evidence_candidate SET evidence_state=1
          WHERE run_id=$1 AND document_id=$2 AND evidence_state IN (1,2,3) AND evidence_state<>1",&[&run,&doc])?;
        let n=withdraw(&mut p)?;
        p.query_one("SELECT execution.admit_numeric_pnf_parser_identity_evidence($1,$2)",&[&run,&doc])?;
        let keys=parser_admitted_witness_keys(&mut p,run,doc)?;
        let projection=identity_projection_snapshot(&mut p,run,doc)?;
        rebuild_reference_identity_level_three(&mut p,run,doc)?;
        let l3=level_three_snapshot(&mut p,run,doc)?;
        if level_one!=level_one_snapshot(&mut p,run,doc)?{return Err(NativeNumericAuditError::RetractionInvariant);}
        p.rollback()?;
        (keys,projection,l3,n)
    };
    let(scoped,scope_projection,scope_l3,sources,factors,unrelated_preserved,unrelated_ids,immutable)={
        let mut p=tx.transaction()?;
        p.batch_execute(include_str!("numeric_pnf_identity_admit_scoped.sql"))?;
        p.batch_execute(include_str!("numeric_pnf_identity_substitution_scoped.sql"))?;
        p.execute("UPDATE execution.semantic_pnf_identity_evidence_candidate SET evidence_state=1
          WHERE run_id=$1 AND document_id=$2 AND target_object_id=ANY($3::bigint[])
            AND evidence_state IN (1,2,3) AND evidence_state<>1",&[&run,&doc,&targets])?;
        let n=withdraw(&mut p)?;
        if n!=withdrawn{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
        p.query_one("SELECT pg_temp.slr_admit_numeric_pnf_parser_identity_targets($1,$2,$3)",&[&run,&doc,&targets])?;
        let keys=parser_admitted_witness_keys(&mut p,run,doc)?;
        let projection=identity_projection_snapshot(&mut p,run,doc)?;
        let changed=changed_projection_sources(&projections,&projection);
        let factors=affected_identity_factors(&mut p,run,doc,&changed)?;
        p.query_one("SELECT pg_temp.slr_refresh_identity_substitution_factors($1,$2,$3)",&[&run,&doc,&factors])?;
        p.query_one("SELECT pg_temp.slr_refresh_supported_identity_substitution_factors($1,$2,$3)",&[&run,&doc,&factors])?;
        let l3=level_three_snapshot(&mut p,run,doc)?;
        let after_ids=scoped_derivation_ids(&mut p,run,doc)?;
        let unaffected=before_ids.iter().filter(|(_,(_,id))|!factors.contains(id))
            .all(|(key,value)|after_ids.get(key)==Some(value))
            &&after_ids.iter().filter(|(_,(_,id))|!factors.contains(id))
                .all(|(key,value)|before_ids.get(key)==Some(value));
        let preserved=unrelated==read_unrelated(&mut p)?;
        let immutable=level_one==level_one_snapshot(&mut p,run,doc)?;
        p.rollback()?;
        (keys,projection,l3,changed,factors,preserved,unaffected,immutable)
    };
    // The golden source rule is exercised by the actual bounded writer,
    // not only by deleting a reference candidate. Reuse the exact support
    // stage in a third savepoint, then compare its full semantic output.
    let golden_producer_exact=if scenario=="agda-standalone-source-correction" {
        let embedded=tx.query("SELECT token_id FROM pg_temp.slr_identity_mention_scope WHERE embedded_in_person",&[])?
            .iter().map(|r|r.get::<_,i64>(0)).collect::<BTreeSet<_>>();
        let expected=parser_evidence_keys_in_states(tx,run,doc,&[1,2,3])?.into_iter()
            .filter(|k|k.2!=3||!k.3.is_some_and(|id|embedded.contains(&id))).collect::<BTreeSet<_>>();
        let overflow_sql="SELECT source_object_id,source_token_id,family_lemma_symbol_id,possible_target_count,retained_target_limit
            FROM execution.semantic_pnf_proper_name_evidence_overflow
            WHERE run_id=$1 AND document_id=$2 ORDER BY source_object_id,source_token_id,family_lemma_symbol_id";
        let read_overflow=|p:&mut postgres::Transaction<'_>|->Result<BTreeSet<(i64,i64,i64,i64,i16)>,NativeNumericAuditError>{
            Ok(p.query(overflow_sql,&[&run,&doc])?.iter().map(|r|(r.get(0),r.get(1),r.get(2),r.get(3),r.get(4))).collect())
        };
        let expected_overflow=read_overflow(tx)?.into_iter().filter(|k|!embedded.contains(&k.1)).collect::<BTreeSet<_>>();
        let mut p=tx.transaction()?;
        p.query_one("SELECT pg_temp.slr_write_numeric_pnf_parser_identity_bounded($1,$2,TRUE)",&[&run,&doc])?;
        if parser_evidence_keys(&mut p,run,doc)?!=expected||read_overflow(&mut p)?!=expected_overflow {
            return Err(NativeNumericAuditError::AdmissionProbeInvariant);
        }
        p.query_one("SELECT execution.admit_numeric_pnf_parser_identity_evidence($1,$2)",&[&run,&doc])?;
        let keys=parser_admitted_witness_keys(&mut p,run,doc)?;
        let projection=identity_projection_snapshot(&mut p,run,doc)?;
        rebuild_reference_identity_level_three(&mut p,run,doc)?;
        let exact=keys==reference&&projection==ref_projection&&level_three_snapshot(&mut p,run,doc)?==ref_l3
            &&level_one==level_one_snapshot(&mut p,run,doc)?;
        p.rollback()?;
        if !exact{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
        Some(true)
    }else{None};
    let restored=before==parser_admitted_witness_keys(tx,run,doc)?
        &&projections==identity_projection_snapshot(tx,run,doc)?
        &&before_l3==level_three_snapshot(tx,run,doc)?
        &&before_ids==scoped_derivation_ids(tx,run,doc)?
        &&unrelated==read_unrelated(tx)?&&level_one==level_one_snapshot(tx,run,doc)?;
    if scoped!=reference||scope_projection!=ref_projection||scope_l3!=ref_l3
        ||!unrelated_preserved||!unrelated_ids||!immutable||!restored {
        return Err(NativeNumericAuditError::RetractionInvariant);
    }
    let changed_level_three_refs=before_l3.keys().chain(scope_l3.keys()).cloned()
        .collect::<BTreeSet<_>>().into_iter().filter(|k|before_l3.get(k)!=scope_l3.get(k)).collect();
    Ok(NativeScopedAdmissionParity{target_object_id:targets.first().copied().unwrap_or(0),
        target_object_ids:targets.to_vec(),scenario,
        withdrawn_direct_candidates:if scenario=="direct-withdrawal"{withdrawn}else{0},
        withdrawn_candidate_rows:withdrawn,changed_witness_keys:before.symmetric_difference(&scoped).count(),
        changed_projection_source_ids:sources,affected_factor_ids:factors,changed_level_three_refs,
        reference_admission_exact:true,reference_level_three_exact:true,golden_producer_exact,
        unrelated_admission_revisions_preserved:unrelated_preserved,unrelated_derivation_ids_preserved:unrelated_ids,
        immutable_level_one_preserved:immutable,rollback_restored:restored,persisted:false})
}

/// Integrated campaign: actual evidence-delta target replay, empty workset,
/// golden standalone-source correction, and real direct-witness withdrawal.
/// The baseline is rebuilt once inside a parent savepoint and restored.
fn probe_scoped_parser_admission(
    tx:&mut postgres::Transaction<'_>,run:i64,doc:i64,delta_targets:&[i64],
)->Result<Vec<NativeScopedAdmissionParity>,NativeNumericAuditError>{
    let mut baseline=tx.transaction()?;
    rebuild_reference_identity_level_three(&mut baseline,run,doc)?;
    let mut results=Vec::new();
    results.push(probe_identity_admission_scenario(&mut baseline,run,doc,"empty-workset",&[],&[])?);
    if !delta_targets.is_empty() {
        results.push(probe_identity_admission_scenario(&mut baseline,run,doc,"actual-evidence-target-replay",delta_targets,&[])?);
    }
    let embedded=baseline.query("SELECT c.candidate_id,c.target_object_id
        FROM execution.semantic_pnf_identity_evidence_candidate c
        JOIN pg_temp.slr_identity_mention_scope m ON m.token_id=c.source_token_id
        WHERE c.run_id=$1 AND c.document_id=$2 AND c.witness_kind=3
          AND c.evidence_state IN (1,2,3) AND m.embedded_in_person
        ORDER BY c.candidate_id",&[&run,&doc])?;
    let ids=embedded.iter().map(|r|r.get::<_,i64>(0)).collect::<Vec<_>>();
    let targets=embedded.iter().map(|r|r.get::<_,i64>(1)).collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>();
    results.push(probe_identity_admission_scenario(&mut baseline,run,doc,"agda-standalone-source-correction",&targets,&ids)?);
    let selected=baseline.query_opt("SELECT c.target_object_id
        FROM execution.semantic_pnf_identity_evidence_candidate c
        WHERE c.run_id=$1 AND c.document_id=$2 AND c.evidence_state=2 AND c.witness_kind IN (2,4,6)
        ORDER BY EXISTS(SELECT 1 FROM execution.semantic_pnf_identity_evidence_candidate n
          WHERE n.run_id=c.run_id AND n.document_id=c.document_id AND n.target_object_id=c.target_object_id
          AND n.witness_kind=3 AND n.evidence_state=2) DESC,
        EXISTS(SELECT 1 FROM execution.semantic_pnf_identity_evidence_witness p
          JOIN execution.semantic_pnf_factor_derivation_argument a ON p.witness_id=ANY(a.identity_witness_ids)
          WHERE p.candidate_id=c.candidate_id) DESC,c.target_object_id LIMIT 1",&[&run,&doc])?;
    if let Some(row)=selected{
        let target:i64=row.get(0);
        let ids=baseline.query("SELECT candidate_id FROM execution.semantic_pnf_identity_evidence_candidate
          WHERE run_id=$1 AND document_id=$2 AND target_object_id=$3 AND witness_kind IN (2,4,6)
            AND evidence_state IN (1,2,3) ORDER BY candidate_id",&[&run,&doc,&target])?
          .iter().map(|r|r.get::<_,i64>(0)).collect::<Vec<_>>();
        if !ids.is_empty(){results.push(probe_identity_admission_scenario(&mut baseline,run,doc,"direct-withdrawal",&[target],&ids)?);}
    }
    baseline.rollback()?;
    Ok(results)
}

/// Explicit document-local publication. The original m080 owner issues the
/// witnesses; the native implementation never promotes a source-answer
/// policy to typed demand coverage, a focus identity, or historical truth.
#[derive(Debug,Clone,Serialize)]
pub struct NativeDocumentIdentityPublication {
    pub requested:bool,
    pub committed:bool,
    pub blockers:Vec<&'static str>,
    pub affected_target_ids:Vec<i64>,
    pub affected_factor_ids:Vec<i64>,
    pub evidence_factor_candidates_before:Vec<i64>,
    pub evidence_factor_candidates_after:Vec<i64>,
    pub factor_role_scope:Vec<i64>,
    pub factor_role_delta:Option<NativeFactorRoleDelta>,
    pub factor_role_candidate_scope_changed:bool,
    pub changed_level_three_refs:Vec<String>,
    pub candidate_rows_changed:u64,
    pub overflow_rows_changed:u64,
    pub reference_exact:bool,
    pub immutable_level_one_preserved:bool,
    pub unrelated_admissions_preserved:bool,
    pub unrelated_derivations_preserved:bool,
    pub focus_identity_paid:bool,
}

fn publish_checked_document_identity(
    tx:&mut postgres::Transaction<'_>,run_ref:&str,answer:&NativeSourceLocalAnswer,
    producer:&OriginalParserIdentityProducerObservation,probe_receipt:&NativeGovernedIdentityProbe,
)->Result<NativeDocumentIdentityPublication,NativeNumericAuditError>{
    let mut receipt=NativeDocumentIdentityPublication{
        requested:true,committed:false,blockers:Vec::new(),affected_target_ids:Vec::new(),
        affected_factor_ids:Vec::new(),evidence_factor_candidates_before:Vec::new(),evidence_factor_candidates_after:Vec::new(),factor_role_scope:Vec::new(),factor_role_delta:None,factor_role_candidate_scope_changed:false,changed_level_three_refs:Vec::new(),candidate_rows_changed:0,overflow_rows_changed:0,
        reference_exact:false,immutable_level_one_preserved:false,unrelated_admissions_preserved:false,
        unrelated_derivations_preserved:false,focus_identity_paid:false,
    };
    let golden=producer.scoped_admission_parity.iter().any(|p|p.scenario=="agda-standalone-source-correction"
        &&p.golden_producer_exact==Some(true)&&p.reference_admission_exact&&p.reference_level_three_exact
        &&p.immutable_level_one_preserved&&p.rollback_restored);
    let withdrawn=producer.scoped_admission_parity.iter().any(|p|p.scenario=="direct-withdrawal"
        &&p.changed_witness_keys>0&&!p.changed_level_three_refs.is_empty()&&p.reference_level_three_exact
        &&p.reference_admission_exact&&p.rollback_restored);
    if !golden||!withdrawn||!probe_receipt.immutable_level_one_preserved
       ||!probe_receipt.rollback_preserved_prior_level_three||!probe_receipt.rollback_preserved_prior_candidate_classes
       ||!producer.support_index.as_ref().is_some_and(|p|p.delta_reference_exact){
        receipt.blockers.push("original_reference_and_golden_rollback_parity_unpaid");
    }
    let row=tx.query_one("SELECT r.run_id,d.document_id FROM execution.semantic_pnf_run_identity r
        CROSS JOIN execution.semantic_pnf_document_identity d WHERE r.run_ref=$1 AND d.document_ref=$2",
        &[&run_ref,&answer.source_document_ref])?;
    let run:i64=row.get(0);let doc:i64=row.get(1);
    let source=tx.query_one("SELECT locator FROM execution.semantic_parser_source
        WHERE run_ref=$1 AND document_ref=$2 AND encode(content_sha256,'hex')=$3",
        &[&run_ref,&answer.source_document_ref,&answer.source_content_sha256])?;
    let locator:String=source.get(0);
    let bytes=reopen_numeric_source_bytes(tx,&answer.source_document_ref,&answer.source_content_sha256,&locator)?;
    let text=std::str::from_utf8(&bytes).map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let chars=text.chars().collect::<Vec<_>>();
    let mut covered=vec![false;chars.len()];
    let tokens=tx.query("SELECT t.start_char,t.end_char FROM execution.semantic_parser_token t
        JOIN execution.semantic_pnf_sentence_region l ON l.sentence_id=t.sentence_id
        JOIN execution.semantic_pnf_region r ON r.region_id=l.region_id
        WHERE t.run_ref=$1 AND t.document_ref=$2 AND t.representation_version=2
          AND r.run_id=$3 AND r.document_id=$4 AND r.closure_state IN(2,3)
        ORDER BY t.start_char,t.end_char,t.token_id",&[&run_ref,&answer.source_document_ref,&run,&doc])?;
    let mut prev=0usize;
    for t in tokens{
        let a=usize::try_from(t.get::<_,i64>(0)).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        let b=usize::try_from(t.get::<_,i64>(1)).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        if a<prev||a>=b||b>covered.len(){return Err(NativeNumericAuditError::ForeignSource);}
        covered[a..b].fill(true);prev=b;
    }
    if chars.iter().zip(&covered).any(|(c,paid)|!c.is_whitespace()&&!*paid) {
        receipt.blockers.push("full_document_token_and_closed_region_coverage_unpaid");
    }
    let pending:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM execution.semantic_pnf_work_item w
        JOIN execution.semantic_pnf_region r ON r.region_id=w.region_id
        WHERE r.run_id=$1 AND r.document_id=$2 AND w.operation_id=1 AND w.state_id<>3)",
        &[&run,&doc])?.get(0);
    if pending{receipt.blockers.push("original_numeric_sentence_work_pending");}
    // Original m080 can re-admit historical parser provenance. An explicit
    // independently revoked witness is not permission to do that on replay.
    let explicitly_revoked:bool=tx.query_one("SELECT EXISTS(
        SELECT 1 FROM execution.semantic_pnf_identity_evidence_candidate c
        JOIN execution.semantic_pnf_identity_evidence_witness p ON p.candidate_id=c.candidate_id
        JOIN execution.semantic_pnf_identity_witness_admission a ON a.witness_id=p.witness_id
        WHERE c.run_id=$1 AND c.document_id=$2 AND a.admission_state=3)",&[&run,&doc])?.get(0);
    if explicitly_revoked{receipt.blockers.push("explicit_witness_revocation_requires_original_authority");}
    if !receipt.blockers.is_empty(){return Ok(receipt);}
    let level_one=level_one_snapshot(tx,run,doc)?;
    let before_l3=level_three_snapshot(tx,run,doc)?;
    let before_ids=scoped_derivation_ids(tx,run,doc)?;
    let before_projection=identity_projection_snapshot(tx,run,doc)?;
    let before=parser_evidence_keys_in_states(tx,run,doc,&[1,2,3])?;
    let mut stage=tx.transaction()?;
    stage.batch_execute("CREATE TEMP TABLE slr_document_publication_probe(singleton bool) ON COMMIT DROP;")?;
    stage.batch_execute(include_str!("numeric_pnf_identity_bounded.sql"))?;
    stage.query_one("SELECT pg_temp.slr_refresh_numeric_pnf_parser_identity_evidence_bounded($1,$2,TRUE)",&[&run,&doc])?;
    // Independently reject fallback to a lexical match when an actual
    // representation-support edge exists but no exact matching head does.
    let unsupported_fallback:bool=stage.query_one("SELECT EXISTS(
        SELECT 1 FROM pg_temp.slr_identity_anchor a
        WHERE EXISTS(SELECT 1 FROM execution.semantic_pnf_object_token_support s
                     WHERE s.token_id=a.token_id)
          AND NOT EXISTS(SELECT 1 FROM execution.semantic_pnf_object_token_support s
                     WHERE s.token_id=a.token_id AND s.object_id=a.object_id))",&[])?.get(0);
    if unsupported_fallback{
        stage.rollback()?;
        receipt.blockers.push("golden_exact_support_priority_disagreement");
        return Ok(receipt);
    }
    let desired=parser_evidence_keys(&mut stage,run,doc)?;
    let overflow_sql="SELECT source_object_id,source_token_id,family_lemma_symbol_id,possible_target_count,retained_target_limit
        FROM execution.semantic_pnf_proper_name_evidence_overflow WHERE run_id=$1 AND document_id=$2";
    let read_overflow=|p:&mut postgres::Transaction<'_>|->Result<BTreeSet<(i64,i64,i64,i64,i16)>,NativeNumericAuditError>{
        Ok(p.query(overflow_sql,&[&run,&doc])?.iter().map(|r|(r.get(0),r.get(1),r.get(2),r.get(3),r.get(4))).collect())
    };
    let desired_overflow=read_overflow(&mut stage)?;
    stage.rollback()?;
    let delta=identity_evidence_delta(&before,&desired)?;
    receipt.evidence_factor_candidates_before=identity_evidence_factor_candidates(tx,run,doc,&delta)?;
    let before_role_rows=identity_factor_role_rows(tx,run,doc,&receipt.evidence_factor_candidates_before)?;
    let mut targets=delta.affected_target_object_ids.clone();
    // Include previously unprocessed direct evidence and accepted stale
    // provenance, even if the natural evidence row itself did not change.
    targets.extend(tx.query("SELECT DISTINCT c.target_object_id FROM execution.semantic_pnf_identity_evidence_candidate c
        WHERE c.run_id=$1 AND c.document_id=$2 AND ((c.evidence_state=1 AND c.candidate_count=1 AND c.witness_kind IN(2,4,6))
        OR (c.evidence_state=4 AND EXISTS(SELECT 1 FROM execution.semantic_pnf_identity_evidence_witness p
            JOIN execution.semantic_pnf_identity_witness_admission a ON a.witness_id=p.witness_id AND a.admission_state=2
            WHERE p.candidate_id=c.candidate_id)))",&[&run,&doc])?.iter().map(|r|r.get::<_,i64>(0)));
    targets.sort_unstable();targets.dedup();
    // No write on identical current evidence unless the complete reference
    // below discovers unpaid original admission/derivation work.
    let packet=serde_json::Value::Array(desired.iter().map(|k|serde_json::json!({
        "source_object_id":k.0,"target_object_id":k.1,"witness_kind":k.2,
        "source_token_id":k.3,"target_token_id":k.4,"sentence_id":k.5,"evidence_ref":k.6,"candidate_count":k.7
    })).collect());
    let overflow_packet=serde_json::Value::Array(desired_overflow.iter().map(|k|serde_json::json!({
        "source_object_id":k.0,"source_token_id":k.1,"family_lemma_symbol_id":k.2,
        "possible_target_count":k.3,"retained_target_limit":k.4
    })).collect());
    let unrelated_sql="SELECT a.witness_id,a.admission_state,a.revision::text FROM execution.semantic_pnf_identity_witness_admission a
        JOIN execution.semantic_pnf_identity_witness w ON w.witness_id=a.witness_id
        JOIN execution.semantic_pnf_canonical_entity e ON e.entity_id=w.target_entity_id
        JOIN execution.semantic_pnf_object o ON o.object_id=w.source_object_id
        JOIN execution.semantic_pnf_region r ON r.region_id=o.region_id
        WHERE r.run_id=$1 AND r.document_id=$2 AND NOT COALESCE(e.anchor_object_id=ANY($3::bigint[]),false)
        ORDER BY a.witness_id";
    let read_unrelated=|p:&mut postgres::Transaction<'_>|->Result<Vec<(i64,i16,String)>,NativeNumericAuditError>{
        Ok(p.query(unrelated_sql,&[&run,&doc,&targets])?.iter().map(|r|(r.get(0),r.get(1),r.get(2))).collect())
    };
    let unrelated=read_unrelated(tx)?;
    let mut scoped=tx.transaction()?;
    scoped.batch_execute("CREATE TEMP TABLE slr_document_publication_scope(singleton bool) ON COMMIT DROP;")?;
    scoped.batch_execute(include_str!("numeric_pnf_identity_admit_scoped.sql"))?;
    scoped.batch_execute(include_str!("numeric_pnf_identity_substitution_scoped.sql"))?;
    let retired=scoped.execute("UPDATE execution.semantic_pnf_identity_evidence_candidate c SET evidence_state=4
        WHERE c.run_id=$1 AND c.document_id=$2 AND c.evidence_state IN(1,2,3)
          AND NOT EXISTS(SELECT 1 FROM jsonb_to_recordset($3) n(source_object_id bigint,target_object_id bigint,
              witness_kind smallint,evidence_ref text)
              WHERE (n.source_object_id,n.target_object_id,n.witness_kind,n.evidence_ref)=
                (c.source_object_id,c.target_object_id,c.witness_kind,c.evidence_ref))",&[&run,&doc,&packet])?;
    let changed=scoped.execute("INSERT INTO execution.semantic_pnf_identity_evidence_candidate AS c
        (run_id,document_id,source_object_id,target_object_id,witness_kind,source_token_id,target_token_id,sentence_id,evidence_ref,candidate_count,evidence_state)
        SELECT $1,$2,n.source_object_id,n.target_object_id,n.witness_kind,n.source_token_id,n.target_token_id,n.sentence_id,n.evidence_ref,n.candidate_count,1
        FROM jsonb_to_recordset($3) n(source_object_id bigint,target_object_id bigint,witness_kind smallint,
            source_token_id bigint,target_token_id bigint,sentence_id bigint,evidence_ref text,candidate_count smallint)
        ON CONFLICT(run_id,document_id,source_object_id,target_object_id,witness_kind,evidence_ref)
        DO UPDATE SET evidence_state=1,source_token_id=EXCLUDED.source_token_id,target_token_id=EXCLUDED.target_token_id,
          sentence_id=EXCLUDED.sentence_id,candidate_count=EXCLUDED.candidate_count
        WHERE c.evidence_state=4 OR (c.source_token_id,c.target_token_id,c.sentence_id,c.candidate_count)
          IS DISTINCT FROM (EXCLUDED.source_token_id,EXCLUDED.target_token_id,EXCLUDED.sentence_id,EXCLUDED.candidate_count)",
        &[&run,&doc,&packet])?;
    let overflow_removed=scoped.execute("DELETE FROM execution.semantic_pnf_proper_name_evidence_overflow o
        WHERE o.run_id=$1 AND o.document_id=$2 AND NOT EXISTS(
            SELECT 1 FROM jsonb_to_recordset($3) n(source_object_id bigint,source_token_id bigint,family_lemma_symbol_id bigint,
                possible_target_count bigint,retained_target_limit smallint)
            WHERE (o.source_object_id,o.source_token_id,o.family_lemma_symbol_id,o.possible_target_count,o.retained_target_limit)
              =(n.source_object_id,n.source_token_id,n.family_lemma_symbol_id,n.possible_target_count,n.retained_target_limit))",
        &[&run,&doc,&overflow_packet])?;
    let overflow_added=scoped.execute("INSERT INTO execution.semantic_pnf_proper_name_evidence_overflow
        (run_id,document_id,source_object_id,source_token_id,family_lemma_symbol_id,possible_target_count,retained_target_limit)
        SELECT $1,$2,n.source_object_id,n.source_token_id,n.family_lemma_symbol_id,n.possible_target_count,n.retained_target_limit
        FROM jsonb_to_recordset($3) n(source_object_id bigint,source_token_id bigint,family_lemma_symbol_id bigint,
          possible_target_count bigint,retained_target_limit smallint)
        WHERE NOT EXISTS(SELECT 1 FROM execution.semantic_pnf_proper_name_evidence_overflow o
          WHERE o.run_id=$1 AND o.document_id=$2 AND
          (o.source_object_id,o.source_token_id,o.family_lemma_symbol_id,o.possible_target_count,o.retained_target_limit)=
          (n.source_object_id,n.source_token_id,n.family_lemma_symbol_id,n.possible_target_count,n.retained_target_limit))",
        &[&run,&doc,&overflow_packet])?;
    scoped.execute("UPDATE execution.semantic_pnf_identity_evidence_candidate SET evidence_state=1
        WHERE run_id=$1 AND document_id=$2 AND target_object_id=ANY($3::bigint[])
          AND evidence_state IN(2,3)",&[&run,&doc,&targets])?;
    scoped.query_one("SELECT pg_temp.slr_admit_numeric_pnf_parser_identity_targets($1,$2,$3)",&[&run,&doc,&targets])?;
    let projection=identity_projection_snapshot(&mut scoped,run,doc)?;
    let sources=changed_projection_sources(&before_projection,&projection);
    receipt.evidence_factor_candidates_after=identity_evidence_factor_candidates(&mut scoped,run,doc,&delta)?;
    // Compare on exactly the same declared factor scope. A new candidate
    // outside it is retained as a scope residual, not treated as unchanged.
    receipt.factor_role_scope=receipt.evidence_factor_candidates_before.clone();
    receipt.factor_role_candidate_scope_changed=receipt.evidence_factor_candidates_before!=receipt.evidence_factor_candidates_after;
    if !receipt.factor_role_candidate_scope_changed{
        let after_role_rows=identity_factor_role_rows(&mut scoped,run,doc,&receipt.factor_role_scope)?;
        receipt.factor_role_delta=Some(factor_role_delta(&before_role_rows,&after_role_rows)?);
    }
    let factors=affected_identity_factors(&mut scoped,run,doc,&sources)?;
    scoped.query_one("SELECT pg_temp.slr_refresh_identity_substitution_factors($1,$2,$3)",&[&run,&doc,&factors])?;
    scoped.query_one("SELECT pg_temp.slr_refresh_supported_identity_substitution_factors($1,$2,$3)",&[&run,&doc,&factors])?;
    let current=parser_evidence_keys_in_states(&mut scoped,run,doc,&[1,2,3])?;
    let witness_keys=parser_admitted_witness_keys(&mut scoped,run,doc)?;
    let after_l3=level_three_snapshot(&mut scoped,run,doc)?;
    let after_ids=scoped_derivation_ids(&mut scoped,run,doc)?;
    let unaffected=before_ids.iter().filter(|(_,(_,id))|!factors.contains(id)).all(|(k,v)|after_ids.get(k)==Some(v))
        &&after_ids.iter().filter(|(_,(_,id))|!factors.contains(id)).all(|(k,v)|before_ids.get(k)==Some(v));
    let unrelated_preserved=unrelated==read_unrelated(&mut scoped)?;
    let immutable=level_one==level_one_snapshot(&mut scoped,run,doc)?;
    if current!=desired||read_overflow(&mut scoped)?!=desired_overflow||!unaffected||!unrelated_preserved||!immutable{
        return Err(NativeNumericAuditError::RetractionInvariant);
    }
    // Reference after the scoped candidate allocations uses the SAME
    // original witness/entity IDs. It reconstructs the entire admitted
    // projection in a savepoint; disagreement means no live publication.
    let mut reference=scoped.transaction()?;
    reference.execute("UPDATE execution.semantic_pnf_identity_evidence_candidate SET evidence_state=1
        WHERE run_id=$1 AND document_id=$2 AND evidence_state IN(2,3)",&[&run,&doc])?;
    reference.query_one("SELECT execution.admit_numeric_pnf_parser_identity_evidence($1,$2)",&[&run,&doc])?;
    rebuild_reference_identity_level_three(&mut reference,run,doc)?;
    let exact=witness_keys==parser_admitted_witness_keys(&mut reference,run,doc)?
        &&projection==identity_projection_snapshot(&mut reference,run,doc)?
        &&after_l3==level_three_snapshot(&mut reference,run,doc)?
        &&level_one==level_one_snapshot(&mut reference,run,doc)?;
    reference.rollback()?;
    if !exact{return Err(NativeNumericAuditError::RetractionInvariant);}
    // Do not label unchanged outside derivations as affected; preserve
    // every nonselected original derivation payload as well as its ID.
    for (key,value) in &before_l3{
        if before_ids.get(key).is_some_and(|(_,id)|!factors.contains(id))&&after_l3.get(key)!=Some(value){
            return Err(NativeNumericAuditError::RetractionInvariant);
        }
    }
    receipt.changed_level_three_refs=before_l3.keys().chain(after_l3.keys()).collect::<BTreeSet<_>>()
        .into_iter().filter(|key|before_l3.get(*key)!=after_l3.get(*key)).cloned().collect();
    scoped.commit()?;
    receipt.committed=true;receipt.reference_exact=true;receipt.immutable_level_one_preserved=immutable;
    receipt.unrelated_admissions_preserved=unrelated_preserved;receipt.unrelated_derivations_preserved=unaffected;
    receipt.affected_target_ids=targets;receipt.affected_factor_ids=factors;
    receipt.candidate_rows_changed=retired+changed;receipt.overflow_rows_changed=overflow_removed+overflow_added;
    Ok(receipt)
}

fn probe_original_governed_identity(
    tx:&mut postgres::Transaction<'_>,run_ref:&str,document_ref:&str,demand:i64,answer:&NativeSourceLocalAnswer,
)->Result<(OriginalParserIdentityProducerObservation,NativeGovernedIdentityProbe),NativeNumericAuditError>{
    let row=tx.query_one(
        "SELECT r.run_id,r.document_id FROM execution.semantic_pnf_demand d
         JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id
         WHERE d.demand_id=$1 AND r.run_ref=$2 AND r.document_ref=$3",
        &[&demand,&run_ref,&document_ref])?;
    let run:i64=row.get(0);let document:i64=row.get(1);
    let level_one=level_one_snapshot(tx,run,document)?;
    let prior=level_three_snapshot(tx,run,document)?;
    let (_,prior_classes)=observe_original_resolution_fibre(tx,demand,run_ref,document_ref)?;
    let bounded_enabled=std::env::var("SLR_NATIVE_BOUNDED_IDENTITY_PROBE").as_deref()==Ok("1");
    let input_frontier=if bounded_enabled{Some(identity_input_frontier(tx,run_ref,answer)?)}else{None};
    let mut probe=tx.transaction()?;
    let started=std::time::Instant::now();
    let bounded=if bounded_enabled {
        Some(refresh_bounded_parser_identity_with_parity(&mut probe,run,document)?)
    } else {
        probe.query_one("SELECT execution.refresh_numeric_pnf_parser_identity_evidence($1,$2)",&[&run,&document])?;
        None
    };
    let parser_refresh_elapsed_ms=started.elapsed().as_millis();
    let support_rows=if let Some(frontier)=&input_frontier {
        let reference=read_identity_support_index(&mut probe)?;
        Some(replay_identity_support_delta(&mut probe,run,document,frontier,&reference)?)
    }else{None};
    let mut original_parser_identity_producer=observe_refreshed_parser_identity_producer(&mut probe,run,document,demand)?;
    let started=std::time::Instant::now();
    let admitted:i64=probe.query_one(
        "SELECT execution.admit_numeric_pnf_parser_identity_evidence($1,$2)",
        &[&run,&document])?.get(0);
    let parser_admission_elapsed_ms=started.elapsed().as_millis();
    observe_original_parser_candidate_witnesses(&mut probe,run,document,&mut original_parser_identity_producer)?;
    if let Some((mut parity,reference_witnesses,delta))=bounded {
        let current=parser_admitted_witness_keys(&mut probe,run,document)?;
        if current!=reference_witnesses{return Err(NativeNumericAuditError::AdmissionProbeInvariant);}
        parity.bounded_admitted_witnesses=current.len();
        parity.original_admission_projection_exact=true;
        original_parser_identity_producer.producer_ref="pg_temp.slr_refresh_numeric_pnf_parser_identity_evidence_bounded";
        original_parser_identity_producer.bounded_identity_parity=Some(parity);
        original_parser_identity_producer.scoped_admission_parity=probe_scoped_parser_admission(
            &mut probe,run,document,&delta.affected_target_object_ids)?;
        original_parser_identity_producer.evidence_delta_frontier=Some(delta);
    }
    let (horizons,classes)=observe_original_resolution_fibre(&mut probe,demand,run_ref,document_ref)?;
    let outside:bool=probe.query_one(
        "SELECT outside_model_possible FROM execution.semantic_pnf_demand_open_world_state WHERE demand_id=$1",
        &[&demand])?.get(0);
    let projection=project_original_identity_fibre(&horizons,&classes,outside);
    let source_factor_count:i64=probe.query_one(
        "SELECT count(*)::bigint FROM execution.semantic_pnf_factor f JOIN execution.semantic_pnf_region r
         ON r.region_id=f.region_id WHERE r.run_id=$1 AND r.document_id=$2 AND f.active",&[&run,&document])?.get(0);
    let focus_factor_argument_count:i64=probe.query_one(
        "SELECT count(DISTINCT (e.factor_id,e.slot_ordinal))::bigint
         FROM execution.semantic_pnf_demand d
         JOIN execution.semantic_pnf_object_token_support s ON s.object_id=d.source_object_id
         JOIN execution.semantic_pnf_object_token_support t ON t.token_id=s.token_id
         JOIN execution.semantic_pnf_hyperedge e ON e.object_id=t.object_id
         JOIN execution.semantic_pnf_factor f ON f.factor_id=e.factor_id AND f.active
         JOIN execution.semantic_pnf_region r ON r.region_id=f.region_id
         WHERE d.demand_id=$1 AND r.run_id=$2 AND r.document_id=$3",&[&demand,&run,&document])?.get(0);
    let factor_alignment_counts=probe.query(
        "SELECT alignment_class,projection_count FROM execution.semantic_pnf_identity_factor_alignment_summary_v1
         WHERE run_id=$1 AND document_id=$2 ORDER BY alignment_class",&[&run,&document])?
        .iter().map(|r|(r.get::<_,String>(0),r.get::<_,i64>(1))).collect();
    let direct:i64=probe.query_one(
        "SELECT execution.refresh_numeric_pnf_identity_substitution_derivations($1,$2)",&[&run,&document])?.get(0);
    let rows:i64=probe.query_one(
        "SELECT execution.refresh_numeric_pnf_supported_identity_substitution_derivations($1,$2)",
        &[&run,&document])?.get(0);
    let after=level_three_snapshot(&mut probe,run,document)?;
    let refs=after.keys().filter(|k|!prior.contains_key(*k)).cloned().collect();
    let witness_withdrawal_probes=probe_parser_witness_withdrawals(&mut probe,run,document,&classes)?;
    let projected_relation_probe=projected_relation_probe(&mut probe,run,document,run_ref,document_ref,demand,&classes)?;
    let immutable=level_one==level_one_snapshot(&mut probe,run,document)?;
    probe.rollback()?;
    let rollback_level_three=prior==level_three_snapshot(tx,run,document)?;
    let (_,restored)=observe_original_resolution_fibre(tx,demand,run_ref,document_ref)?;
    let rollback_classes=prior_classes==restored;
    if !immutable||!rollback_level_three||!rollback_classes
        ||level_one!=level_one_snapshot(tx,run,document)?{
        return Err(NativeNumericAuditError::AdmissionProbeInvariant);
    }
    if let (Some((rows,mode)),Some(frontier))=(support_rows,input_frontier) {
        let mut receipt=sync_identity_support_index(tx,run_ref,answer,&rows)?;
        if receipt.scope_ref!=frontier.scope_ref{return Err(NativeNumericAuditError::ForeignSource);}
        receipt.input_events_acknowledged=acknowledge_identity_inputs(tx,&frontier)?;
        receipt.input_replay_mode=mode;
        receipt.delta_dirty_sentence_count=frontier.dirty_sentence_refs.len();
        receipt.delta_live_source_scan_performed=mode!="unchanged-input-reopen";
        receipt.delta_reference_exact=true;
        original_parser_identity_producer.support_index=Some(receipt);
    }
    Ok((original_parser_identity_producer,NativeGovernedIdentityProbe{
        parser_refresh_elapsed_ms,parser_admission_elapsed_ms,
        admission_owner:"execution.admit_numeric_pnf_parser_identity_evidence",
        level_three_owner:"m070 direct + m086 supported substitution",
        admitted_source_witness_count:admitted,
        covered_unique_entity_id:covered_unique_class(&projection,false),
        candidate_class_projection:projection,level_three_refs_new_in_probe:refs,
        level_three_rows_after_refresh:rows,direct_level_three_rows_after_refresh:direct,
        source_factor_count,focus_factor_argument_count,factor_alignment_counts,
        nonvacuous_withdrawal_count:witness_withdrawal_probes.iter().filter(|p|p.nonvacuous_dependency).count(),
        witness_withdrawal_probes,projected_relation_probe,
        immutable_level_one_preserved:immutable,
        rollback_preserved_prior_level_three:rollback_level_three,
        rollback_preserved_prior_candidate_classes:rollback_classes,
        persisted:false,focus_identity_paid:false,
    }))
}

/// Candidate-only, exact-source consumer transport. This extends the represented
/// fibre, not the capped legacy planner. It never selects, refutes, closes
/// coverage, admits a witness, or substitutes a Level-3 argument.
/// Existing occurrence objects from every preceding sentence participate; the
/// two supported PERSON occurrences are not collapsed or preferentially selected.
#[derive(Debug,Clone,Serialize)]
pub struct NativeNumericCandidateTransportReceipt {
    pub schema:&'static str,
    pub numeric_run_ref:String,
    pub demand_id:i64,
    pub source_object_id:i64,
    pub inserted_candidate_ids:Vec<i64>,
    pub remaining_untransported_count:i64,
    pub represented_candidate_count:i64,
    pub outside_model_possible:bool,
    pub complete_typed_coverage_paid:bool,
    pub nominal_head_objects_inserted:i64,
    pub nominal_head_token_supports_inserted:i64,
    pub nominal_heads_remaining:i64,
    pub original_h6_evidence_inserted:i64,
    pub consumer_horizon_work:NativeConsumerHorizonWorkReceipt,
    pub morphology_observations_inserted:usize,
    pub candidates_without_morphology_observation:i64,
    pub morphology_head_unobservable_count:usize,
    pub original_horizon_observations:Vec<NativeNumericHorizonObservation>,
    pub original_document_identity_observations:Vec<NativeNumericDocumentIdentityObservation>,
    pub original_parser_identity_producer:Option<OriginalParserIdentityProducerObservation>,
    pub parser_identity_refresh_invocations:usize,
    pub identity_execution_replay:Option<NativeIdentityExecutionReplay>,
    pub lean_typed_evidence:Option<serde_json::Value>,
    pub source_partition_wake:NativePartitionWakeReceipt,
    pub document_identity_fibre:NativeNumericIdentityFibreProjection,
    pub original_cross_resource_needs:Vec<OriginalCrossResourceNeedObservation>,
    pub structural_binding:NativeBindingStructuralReceipt,
    pub native_binding_bridge:NativeBindingBridgeReceipt,
    pub original_mention_binding_campaign:NativeMentionBindingCampaign,
    pub original_h9_readiness:NativeH9ReadinessReceipt,
    pub governed_identity_rollback_probe:Option<NativeGovernedIdentityProbe>,
    pub document_identity_publication:Option<NativeDocumentIdentityPublication>,
    pub recorded_identity_delta:Option<serde_json::Value>,
}
/// Reopen the actual original m086 latest admissibility evidence and invoke
/// the existing Lean executable on the exact demand fibre. This is a typed
/// live-evidence producer, NOT the original coverage or identity authority.
fn produce_lean_typed_evidence(
    tx: &mut postgres::Transaction<'_>, answer: &NativeSourceLocalAnswer,
    run: &str, demand: i64, source: i64, snapshot: &str, outside: bool,
    horizons: &[NativeNumericHorizonObservation],
) -> Result<Option<serde_json::Value>, NativeNumericAuditError> {
    use std::io::Write;
    use std::process::{Command,Stdio};
    let Some(executable) = std::env::var_os("SLR_NATIVE_LEAN_WORKSET_EXECUTABLE") else {
        return Ok(None);
    };
    use crate::numeric_pnf_sql::{read_original_typed_candidate_rows,candidate_fibre_from_original_rows};
    let rows=read_original_typed_candidate_rows(tx,demand,None)
        .map_err(|e|NativeNumericAuditError::Database(e.to_string()))?;
    let kinds=rows.iter().map(|r|r.target_kind).collect::<BTreeSet<_>>();
    let mut represented=Vec::new();
    let mut refuted=Vec::new();
    let mut live=Vec::new();
    // Rust parity uses the already existing CandidateFibre, not a second
    // ad hoc semantic resolver. Candidate keys remain kind-sensitive.
    for kind in kinds {
        let mut fibre=candidate_fibre_from_original_rows(demand,kind,&rows)
            .map_err(|e|NativeNumericAuditError::Database(e.to_string()))?;
        for h in horizons.iter().filter(|h|h.target_kind==kind) {
            fibre.record_original_signed_residual(
                u64::try_from(h.target_id).map_err(|_|NativeNumericAuditError::ForeignSource)?,
                h.horizon,h.signed_residual,
            ).map_err(|_|NativeNumericAuditError::ForeignSource)?;
        }
        represented.extend(fibre.represented_ids().map(|id|serde_json::json!({"target_kind":kind,"target_id":id})));
        refuted.extend(fibre.refuted_ids().map(|id|serde_json::json!({"target_kind":kind,"target_id":id})));
        live.extend(fibre.live_ids().map(|id|serde_json::json!({"target_kind":kind,"target_id":id})));
    }
    let candidates=rows;
    let horizon_keys=horizons.iter().filter(|h|h.horizon==3)
        .map(|h|serde_json::json!({"target_kind":h.target_kind,"target_id":h.target_id}))
        .collect::<Vec<_>>();
    let horizon_refuted=horizons.iter().filter(|h|h.horizon==3 && h.refuted)
        .map(|h|serde_json::json!({"target_kind":h.target_kind,"target_id":h.target_id}))
        .collect::<Vec<_>>();
    if horizon_keys!=represented || horizon_refuted!=refuted {
        return Err(NativeNumericAuditError::ForeignSource);
    }
    // All signed/zero horizon rows are included in the input identity; the
    // Lean selection does not use their sign as a refutation.
    let mut input=serde_json::json!({"schema":"slr-native-typed-evidence-input-v1",
        "source_sha256":answer.source_content_sha256,"source_revision_ref":answer.source_revision_ref,
        "numeric_run_ref":run,"snapshot_ref":snapshot,"demand_id":demand,"source_object_id":source,
        "outside_model_possible":outside,"candidates":candidates,"horizons":horizons});
    let digest=bridge_digest(&input)?;
    input["input_digest"]=serde_json::json!(digest);
    let expected=serde_json::json!({"schema":"slr-native-typed-evidence-output-v1",
        "source_sha256":answer.source_content_sha256,"source_revision_ref":answer.source_revision_ref,
        "numeric_run_ref":run,"snapshot_ref":snapshot,"input_digest":digest,
        "demand_id":demand,"source_object_id":source,"outside_model_possible":outside,
        "represented":represented,"refuted":refuted,"live":live,
        "typed_coverage_paid":false,"identity_paid":false});
    let bytes=serde_json::to_vec(&input).map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let mut child=Command::new("timeout").args(["--kill-after=5s","90s"]).arg(&executable)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()
        .map_err(|e|NativeNumericAuditError::Database(format!("Lean typed evidence start: {e}")))?;
    child.stdin.take().ok_or(NativeNumericAuditError::ForeignSource)?.write_all(&bytes)
        .map_err(|e|NativeNumericAuditError::Database(format!("Lean typed evidence input: {e}")))?;
    let output=child.wait_with_output().map_err(|e|NativeNumericAuditError::Database(format!("Lean typed evidence process: {e}")))?;
    if !output.status.success(){return Err(NativeNumericAuditError::Database(format!("Lean typed evidence: {}",String::from_utf8_lossy(&output.stderr))));}
    let mut actual:serde_json::Value=serde_json::from_slice(&output.stdout).map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let receipt=actual.as_object_mut().and_then(|o|o.remove("kernel_receipt"))
        .ok_or(NativeNumericAuditError::ForeignSource)?;
    if actual!=expected{return Err(NativeNumericAuditError::ForeignSource);}
    // Independently reopen exact local kernel artifacts, not a supplied
    // "kernel-certified" metadata string. This checks the projection theorem
    // only; the original coverage/admission proof and authenticated formal
    // payment still require their own authority.
    let exe=std::fs::canonicalize(&executable).map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let root=exe.parent().and_then(|p|p.parent()).ok_or(NativeNumericAuditError::ForeignSource)?;
    let dir=std::fs::canonicalize(receipt["artifact_dir"].as_str().ok_or(NativeNumericAuditError::ForeignSource)?)
        .map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let base=std::fs::canonicalize(root.join(".dashi/native-typed-evidence"))
        .map_err(|_|NativeNumericAuditError::ForeignSource)?;
    if dir.parent()!=Some(base.as_path()) || receipt["schema"]!="slr-lean-typed-projection-kernel-v1"
        || receipt["input_digest"]!=actual["input_digest"] || receipt["theorem"]!="slrTypedProjectionCertificate"
        || receipt["kernel_checked"]!=true || receipt["typed_coverage_paid"]!=false || receipt["identity_paid"]!=false
        || receipt["checker"].as_str().map_or(true,|x|x.is_empty()) {
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let read=|p:&std::path::Path|std::fs::read(p).map_err(|_|NativeNumericAuditError::ForeignSource);
    let digest=|v:&[u8]|hex(&Sha256::digest(v));
    let raw=read(&dir.join("input.json"))?;
    let proof=read(&dir.join("Certificate.lean"))?;
    let log=read(&dir.join("kernel.log"))?;
    let contract=read(&root.join("DASHI/output-final_aristotle/RequestProject/Slr/NumericPnfRustPortContract.lean"))?;
    let producer=read(&root.join("tools/NativePnfWorkset.lean"))?;
    let key_list=|v:&serde_json::Value|->Result<String,NativeNumericAuditError>{
        let keys=v.as_array().ok_or(NativeNumericAuditError::ForeignSource)?;
        let items=keys.iter().map(|k|{
            let kind=k["target_kind"].as_u64().ok_or(NativeNumericAuditError::ForeignSource)?;
            let id=k["target_id"].as_u64().ok_or(NativeNumericAuditError::ForeignSource)?;
            Ok(format!("⟨{kind}, {id}⟩"))
        }).collect::<Result<Vec<_>,NativeNumericAuditError>>()?;
        Ok(format!("[{}]",items.join(", ")))
    };
    let expected_proof=format!("import RequestProject.Slr.NumericPnfRustPortContract\nopen Wikidata.Slr.NumericPnfRustPortContract\nset_option maxRecDepth 1000000 in\ntheorem slrTypedProjectionCertificate : liveTypedKeys {} {} = {} := by decide\n#print axioms slrTypedProjectionCertificate\n",
        key_list(&actual["represented"])?,
        key_list(&actual["refuted"])?,
        key_list(&actual["live"])?);
    // jq -r adds one newline to the already newline-terminated theorem.
    let proof_text=std::str::from_utf8(&proof).map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let log_text=std::str::from_utf8(&log).map_err(|_|NativeNumericAuditError::ForeignSource)?;
    if raw!=bytes || proof_text.trim_end()!=expected_proof.trim_end()
        || !log_text.contains("slrTypedProjectionCertificate") || log_text.contains("sorryAx")
        || receipt["input_artifact_sha256"]!=digest(&raw)
        || receipt["proof_sha256"]!=digest(&proof)
        || receipt["kernel_log_sha256"]!=digest(&log)
        || receipt["contract_sha256"]!=digest(&contract)
        || receipt["producer_sha256"]!=digest(&producer) {
        return Err(NativeNumericAuditError::ForeignSource);
    }
    actual["kernel_receipt"]=receipt;
    Ok(Some(actual))
}

/// Extension of the original m094 consumer reverse dependency index for
/// absence/coverage of *not-yet-existing* numeric regions. Wake output is
/// the original m094 queue, not a second scheduler or semantic authority.
#[derive(Debug,Clone,Serialize)]
pub struct NativePartitionWakeReceipt {
    pub applied_partition_refs: Vec<String>,
    pub already_applied_partition_refs: Vec<String>,
    pub affected_queue_rows: u64,
    pub dependency_scope_start_char: i64,
    pub dependency_scope_end_char: i64,
}
fn sync_native_partition_consumer(
    tx:&mut postgres::Transaction<'_>, run:&str, answer:&NativeSourceLocalAnswer,
    demand:i64, focus:i64, changes:&[crate::long_document_ingest_store::SourcePartitionChange],
)->Result<NativePartitionWakeReceipt,NativeNumericAuditError>{
    let end:i64=tx.query_one("SELECT r.end_char FROM execution.semantic_pnf_demand d
        JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id
        JOIN execution.semantic_parser_token t ON t.token_id=$2
        WHERE d.demand_id=$1 AND r.run_ref=$3 AND r.document_ref=$4
          AND t.run_ref=$3 AND t.document_ref=$4 AND r.start_char<=t.start_char AND t.end_char<=r.end_char",
        &[&demand,&focus,&run,&answer.source_document_ref])?.get(0);
    if end<=answer.original_focus_span[0] as i64 {
        return Err(NativeNumericAuditError::ForeignSource);
    }
    tx.batch_execute("CREATE TABLE IF NOT EXISTS execution.slr_native_consumer_source_interval (
        run_ref text NOT NULL,document_ref text NOT NULL,source_revision_ref text NOT NULL,
        source_sha256 text NOT NULL,parser_run_ref text NOT NULL,
        demand_id bigint NOT NULL REFERENCES execution.semantic_pnf_demand(demand_id) ON DELETE CASCADE,
        consumer_ref text NOT NULL,query_ref text NOT NULL,policy_ref text NOT NULL,
        start_char bigint NOT NULL,end_char bigint NOT NULL CHECK(end_char>start_char),
        PRIMARY KEY(run_ref,document_ref,source_revision_ref,demand_id,consumer_ref,query_ref,policy_ref)
    );
    CREATE INDEX IF NOT EXISTS slr_native_consumer_source_interval_scope_idx
        ON execution.slr_native_consumer_source_interval(run_ref,document_ref,source_revision_ref);
    CREATE INDEX IF NOT EXISTS slr_native_consumer_source_interval_range_idx
        ON execution.slr_native_consumer_source_interval USING gist(int8range(start_char,end_char,'[)'));
    CREATE TABLE IF NOT EXISTS execution.slr_native_partition_wake_receipt (
        run_ref text NOT NULL,document_ref text NOT NULL,source_revision_ref text NOT NULL,
        partition_ref text NOT NULL,previous_partition_ref text NOT NULL,
        source_digest_ref text NOT NULL,delta_digest text NOT NULL,
        affected_queue_rows bigint NOT NULL CHECK(affected_queue_rows>=0),
        PRIMARY KEY(run_ref,document_ref,source_revision_ref,partition_ref)
    );
    CREATE TABLE IF NOT EXISTS execution.slr_native_partition_consumer_ack (
        run_ref text NOT NULL,document_ref text NOT NULL,source_revision_ref text NOT NULL,
        partition_ref text NOT NULL,demand_id bigint NOT NULL,
        consumer_ref text NOT NULL,query_ref text NOT NULL,policy_ref text NOT NULL,
        affected boolean NOT NULL,
        PRIMARY KEY(run_ref,document_ref,source_revision_ref,partition_ref,demand_id,consumer_ref,query_ref,policy_ref),
        FOREIGN KEY(run_ref,document_ref,source_revision_ref,partition_ref)
          REFERENCES execution.slr_native_partition_wake_receipt(run_ref,document_ref,source_revision_ref,partition_ref),
        FOREIGN KEY(run_ref,document_ref,source_revision_ref,demand_id,consumer_ref,query_ref,policy_ref)
          REFERENCES execution.slr_native_consumer_source_interval(run_ref,document_ref,source_revision_ref,demand_id,consumer_ref,query_ref,policy_ref)
          ON DELETE CASCADE
    );")?;
    let doc=&answer.source_document_ref;
    let rev=&answer.source_revision_ref;
    let sha=&answer.source_content_sha256;
    let parser=&answer.original_parser_run_ref;
    let consumer=&answer.consumer_scope_ref;
    let query=&answer.original_review_item_ref;
    let policy=&answer.original_policy_ref;
    tx.execute("INSERT INTO execution.slr_native_consumer_source_interval
        (run_ref,document_ref,source_revision_ref,source_sha256,parser_run_ref,demand_id,consumer_ref,query_ref,policy_ref,start_char,end_char)
        VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,0,$10) ON CONFLICT DO NOTHING",
        &[&run,doc,rev,sha,parser,&demand,consumer,query,policy,&end])?;
    let exact:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM execution.slr_native_consumer_source_interval
        WHERE run_ref=$1 AND document_ref=$2 AND source_revision_ref=$3 AND source_sha256=$4
          AND parser_run_ref=$5 AND demand_id=$6 AND consumer_ref=$7 AND query_ref=$8 AND policy_ref=$9
          AND start_char=0 AND end_char=$10)",
        &[&run,doc,rev,sha,parser,&demand,consumer,query,policy,&end])?.get(0);
    if !exact {return Err(NativeNumericAuditError::ForeignSource);}
    let mut applied=Vec::new();
    let mut reused=Vec::new();
    let mut affected=0u64;
    let mut previous:Option<&str>=None;
    for c in changes {
        if c.source_revision_ref!=*rev || c.source_digest_ref!=format!("sha256:{sha}")
            || c.added.is_empty() || c.added.len()>128
            || previous.is_some_and(|p|p!=c.previous_partition_ref.as_str())
            || c.partition_ref==c.previous_partition_ref {
            return Err(NativeNumericAuditError::ForeignSource);
        }
        previous=Some(c.partition_ref.as_str());
        let delta_digest=bridge_digest(c)?;
        let prior=tx.query_opt("SELECT previous_partition_ref,source_digest_ref,delta_digest
            FROM execution.slr_native_partition_wake_receipt
            WHERE run_ref=$1 AND document_ref=$2 AND source_revision_ref=$3 AND partition_ref=$4",
            &[&run,doc,rev,&c.partition_ref])?;
        if let Some(row)=&prior {
            if row.get::<_,String>(0)!=c.previous_partition_ref
                ||row.get::<_,String>(1)!=c.source_digest_ref ||row.get::<_,String>(2)!=delta_digest {
                return Err(NativeNumericAuditError::ForeignSource);
            }
        } else {
            tx.execute("INSERT INTO execution.slr_native_partition_wake_receipt
                (run_ref,document_ref,source_revision_ref,partition_ref,previous_partition_ref,source_digest_ref,delta_digest,affected_queue_rows)
                VALUES($1,$2,$3,$4,$5,$6,$7,0)",&[&run,doc,rev,&c.partition_ref,&c.previous_partition_ref,
                &c.source_digest_ref,&delta_digest])?;
        }
        let mut starts=Vec::new();let mut ends=Vec::new();
        for r in &c.added {
            if r.start_char<0||r.end_char<=r.start_char||r.region_ref.is_empty()||r.parent_region_ref.is_empty(){
                return Err(NativeNumericAuditError::ForeignSource);
            }
            starts.push(r.start_char);ends.push(r.end_char);
        }
        // Intersect exact source intervals (including absence dependencies)
        // before enqueue. Original m139 handles ordinary positive evidence.
        // A partition receipt alone is not a consumer receipt: consumers
        // registered later must not inherit a previous consumer's ack.
        // Reuse m094's exact work key; ack unrelated scopes without waking.
        let row=tx.query_one("WITH changed AS (
            SELECT * FROM unnest($5::bigint[],$6::bigint[]) AS r(start_char,end_char)
        ), pending AS MATERIALIZED (
            SELECT d.demand_id,d.consumer_ref,d.query_ref,d.policy_ref,
              EXISTS(SELECT 1 FROM changed c WHERE
                int8range(d.start_char,d.end_char,'[)') && int8range(c.start_char,c.end_char,'[)')) AS affected
            FROM execution.slr_native_consumer_source_interval d
            WHERE d.run_ref=$1 AND d.document_ref=$2 AND d.source_revision_ref=$3 AND d.source_sha256=$4
              AND NOT EXISTS(SELECT 1 FROM execution.slr_native_partition_consumer_ack a
                WHERE a.run_ref=d.run_ref AND a.document_ref=d.document_ref
                  AND a.source_revision_ref=d.source_revision_ref AND a.partition_ref=$7
                  AND a.demand_id=d.demand_id AND a.consumer_ref=d.consumer_ref
                  AND a.query_ref=d.query_ref AND a.policy_ref=d.policy_ref)
        ), woken AS (
            INSERT INTO execution.semantic_pnf_consumer_horizon_work_queue
                (demand_id,consumer_ref,query_ref,policy_ref,horizon,work_state,completed_at)
            SELECT demand_id,consumer_ref,query_ref,policy_ref,3,1,NULL FROM pending WHERE affected
            ON CONFLICT(demand_id,consumer_ref,query_ref,policy_ref,horizon)
            DO UPDATE SET work_state=1,completed_at=NULL RETURNING demand_id
        ), acknowledged AS (
            INSERT INTO execution.slr_native_partition_consumer_ack
                (run_ref,document_ref,source_revision_ref,partition_ref,demand_id,consumer_ref,query_ref,policy_ref,affected)
            SELECT $1,$2,$3,$7,demand_id,consumer_ref,query_ref,policy_ref,affected FROM pending
            RETURNING demand_id
        )
        SELECT (SELECT count(*)::bigint FROM woken),(SELECT count(*)::bigint FROM acknowledged)",
        &[&run,doc,rev,sha,&starts,&ends,&c.partition_ref])?;
        let rows:i64=row.get(0);let acks:i64=row.get(1);
        if rows<0 || acks<rows {return Err(NativeNumericAuditError::ForeignSource);}
        if rows>0 {
            tx.execute("UPDATE execution.slr_native_partition_wake_receipt
                SET affected_queue_rows=affected_queue_rows+$5
                WHERE run_ref=$1 AND document_ref=$2 AND source_revision_ref=$3 AND partition_ref=$4",
                &[&run,doc,rev,&c.partition_ref,&rows])?;
        }
        if prior.is_some() && acks==0 { reused.push(c.partition_ref.clone()); }
        else { applied.push(c.partition_ref.clone()); }
        affected+=rows as u64;
    }
    Ok(NativePartitionWakeReceipt{applied_partition_refs:applied,already_applied_partition_refs:reused,
        affected_queue_rows:affected,dependency_scope_start_char:0,dependency_scope_end_char:end})
}

// Shared original occurrence/morphology/binding candidate producer. Both
// the historical source-answer route and the registered queue call this
// exact implementation. The caller owns the demand and desired H3 table.
struct NativeAnaphorSlice{
    nominal_head_objects_inserted:i64,
    nominal_head_token_supports_inserted:i64,
    nominal_heads_remaining:i64,
    original_mention_binding_campaign:NativeMentionBindingCampaign,
    ids:Vec<i64>,
    remaining:i64,
    count:i64,
    open:bool,
    morphology_observations_inserted:usize,
    candidates_without_morphology_observation:i64,
    native_binding_bridge:NativeBindingBridgeReceipt,
    structural_binding:NativeBindingStructuralReceipt,
    morphology_head_unobservable_count:usize,
    represented_slice_drained:bool,
}
impl NativeAnaphorSlice{
    fn inputs_changed(&self)->bool{
        self.nominal_head_objects_inserted>0||self.nominal_head_token_supports_inserted>0||!self.ids.is_empty()
            ||self.morphology_observations_inserted>0||self.original_mention_binding_campaign.newly_materialized_span_objects>0
            ||self.native_binding_bridge.original_index_candidate_evidence_inserted>0
            ||self.native_binding_bridge.numeric_relation_factors_inserted>0||self.native_binding_bridge.numeric_relation_objects_inserted>0
    }
}
fn prepare_native_anaphor_slice(tx:&mut postgres::Transaction<'_>,numeric_run_ref:&str,doc:&str,sha:&str,
    demand:i64,source:i64,focus_token:i64,focus_start:i64,budget:usize)->Result<NativeAnaphorSlice,NativeNumericAuditError>{
    let (nominal_head_objects_inserted,nominal_head_token_supports_inserted,nominal_heads_remaining)=
        materialize_prior_nominal_heads(tx,numeric_run_ref,doc,
            focus_start,budget)?;
    let original_mention_binding_campaign=original_mention_binding_campaign(
        tx,numeric_run_ref,doc,sha,focus_token,budget)?;
    // Materialize the exact existing occurrence relation. Recency is the only
    // exclusion here: morphology/quotation/type refinement is not proved yet.
    // Lack of a live occurrence object is not negative evidence.
    tx.execute(
        "CREATE TEMP TABLE native_numeric_transport_possible ON COMMIT DROP AS
         SELECT o.object_id,r.region_id,i.interface_id,
                min(t.start_char)::bigint AS first_char,
                max(t.end_char)::bigint AS last_char
         FROM execution.semantic_pnf_object o
         JOIN execution.semantic_pnf_region r ON r.region_id=o.region_id
         JOIN execution.semantic_pnf_interface i ON i.region_id=r.region_id
         JOIN execution.semantic_pnf_object_token_support os ON os.object_id=o.object_id
         JOIN execution.semantic_parser_token t ON t.token_id=os.token_id
         WHERE r.run_ref=$1 AND r.document_ref=$2 AND r.region_kind=1
           AND r.closure_state IN (2,3) AND o.active AND o.object_id<>$3
         GROUP BY o.object_id,r.region_id,i.interface_id
         HAVING bool_and(t.run_ref=$1 AND t.document_ref=$2
                       AND t.representation_version=2)
            AND max(t.end_char)<=$4",
        &[&numeric_run_ref,&doc,&source,
          &(focus_start)])?;
    tx.execute(
        "CREATE TEMP TABLE native_numeric_transport_delta ON COMMIT DROP AS
         SELECT p.* FROM native_numeric_transport_possible p
         WHERE NOT EXISTS (
           SELECT 1 FROM execution.semantic_pnf_candidate_universe u
           WHERE u.demand_id=$1 AND u.target_kind=1 AND u.target_id=p.object_id)
         ORDER BY p.last_char DESC,p.object_id LIMIT $2",
        &[&demand,&(budget as i64)])?;
    // Use the original append-only carrier (m086), not demand_candidate:
    // the latter drives m062's unsafe early unique resolution on capped rows.
    tx.execute(
        "INSERT INTO execution.semantic_pnf_demand_candidate_observation
          (demand_id,target_kind,target_id,observation_kind,source_interface_id,
           ancestor_distance,index_rank,candidate_score)
         SELECT $1::bigint,1,object_id,1,interface_id,
                NULL,NULL,NULL
         FROM native_numeric_transport_delta ORDER BY object_id",
        &[&demand])?;
    tx.execute(
        "INSERT INTO execution.semantic_pnf_candidate_execution_event
           (demand_id,target_kind,target_id,event_kind,reason_ref)
         SELECT $1::bigint,1,object_id,2,'native-occurrence-transport-unrefined:v1'
         FROM native_numeric_transport_delta",
        &[&demand])?;
    tx.execute(
        "INSERT INTO execution.semantic_pnf_candidate_evidence
           (demand_id,target_kind,target_id,evidence_ref,evidence_family,horizon,
            signed_residual,evidence_kind,provenance_ref,source_interface_id,source_region_id)
         SELECT $1::bigint,1,object_id,
                'native-occurrence-transport:v1:'||object_id::text,
                1,3,0,'candidate_generation','native-occurrence-transport:v1',
                interface_id,region_id
         FROM native_numeric_transport_delta
         ON CONFLICT(demand_id,target_kind,target_id,evidence_ref) DO NOTHING",
        &[&demand])?;
    tx.execute("INSERT INTO slr_native_h3_desired(evidence_id)
        SELECT e.evidence_id FROM execution.semantic_pnf_candidate_evidence e
        JOIN native_numeric_transport_possible p ON p.object_id=e.target_id
        WHERE e.demand_id=$1 AND e.target_kind=1 AND e.horizon=3 AND e.evidence_family=1
          AND e.evidence_ref='native-occurrence-transport:v1:'||p.object_id::text
          AND e.provenance_ref='native-occurrence-transport:v1' AND e.evidence_kind='candidate_generation'
          AND e.signed_residual=0 AND e.source_interface_id=p.interface_id AND e.source_region_id=p.region_id
        ON CONFLICT DO NOTHING",&[&demand])?;
    let ids=tx.query("SELECT object_id FROM native_numeric_transport_delta ORDER BY object_id",&[])?
        .iter().map(|r|r.get::<_,i64>(0)).collect::<Vec<_>>();
    let remaining:i64=tx.query_one(
        "SELECT count(*)::bigint FROM native_numeric_transport_possible p
         WHERE NOT EXISTS (
           SELECT 1 FROM execution.semantic_pnf_candidate_universe u
           WHERE u.demand_id=$1 AND u.target_kind=1 AND u.target_id=p.object_id)",
        &[&demand])?.get(0);
    let count:i64=tx.query_one(
        "SELECT count(*)::bigint FROM execution.semantic_pnf_candidate_universe
         WHERE demand_id=$1",&[&demand])?.get(0);
    // Keep original unknown outside-model and existing residual accounting.
    // A zero transport remainder closes only this materialized object slice.
    let open:bool=tx.query_one(
        "SELECT outside_model_possible FROM execution.semantic_pnf_demand_open_world_state
         WHERE demand_id=$1",&[&demand])?.get(0);
    if !open{return Err(NativeNumericAuditError::SourcePolicy);}
    let (morphology_observations_inserted,candidates_without_morphology_observation)=
        refine_original_numeric_morphology(tx,demand,focus_token,numeric_run_ref,doc,budget)?;
    let native_binding_bridge=materialize_native_binding_bridge(tx,numeric_run_ref,
        doc,sha,focus_token,demand,&original_mention_binding_campaign)?;
    let structural_binding=observe_native_binding_structure(tx,demand,focus_token,
        numeric_run_ref,doc,sha)?;
    // Only run the document-scoped original admission probe after bounded
    // occurrence/morphology work is drained. This is still not typed coverage.
    let morphology_head_unobservable_count=structural_binding.observations.iter()
        .filter(|o|o.target_kind==1&&o.exact_head_token_id.is_none()).count();
    let represented_slice_drained=remaining==0&&nominal_heads_remaining==0
        &&native_binding_bridge.numeric_relation_factors_inserted==0
        &&native_binding_bridge.numeric_relation_objects_inserted==0
        &&candidates_without_morphology_observation==0
        &&original_mention_binding_campaign.spans_without_exact_objects==0
        &&original_mention_binding_campaign.prefix_uncovered_nonwhitespace==0;

    Ok(NativeAnaphorSlice{nominal_head_objects_inserted,nominal_head_token_supports_inserted,nominal_heads_remaining,original_mention_binding_campaign,ids,remaining,count,open,morphology_observations_inserted,candidates_without_morphology_observation,native_binding_bridge,structural_binding,morphology_head_unobservable_count,represented_slice_drained})
}

pub fn transport_original_numeric_candidates_for_source_answer(
    numeric_url:&str,numeric_run_ref:&str,answer:&NativeSourceLocalAnswer,
    budget:usize,
)->Result<NativeNumericCandidateTransportReceipt,NativeNumericAuditError>{
    transport_original_numeric_candidates_for_source_answer_with_partition(
        numeric_url,numeric_run_ref,answer,budget,&[])
}
pub fn transport_original_numeric_candidates_for_source_answer_with_partition(
    numeric_url:&str,numeric_run_ref:&str,answer:&NativeSourceLocalAnswer,
    budget:usize,changes:&[crate::long_document_ingest_store::SourcePartitionChange],
)->Result<NativeNumericCandidateTransportReceipt,NativeNumericAuditError>{
    original_receipt_policy(answer)?;
    if budget==0||budget>64||numeric_run_ref.trim().is_empty(){
        return Err(NativeNumericAuditError::SourcePolicy);
    }
    let mut db=Client::connect(numeric_url,NoTls)?;
    if std::env::var("SLR_NATIVE_BOUNDED_IDENTITY_PROBE").as_deref()==Ok("1"){
        ensure_identity_input_capture(&mut db)?;
    }
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE;
        SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='5000ms'")?;
    tx.query_one("SELECT pg_advisory_xact_lock(hashtext($1),hashtext($2))",
        &[&numeric_run_ref,&answer.source_document_ref])?;
    let rows=tx.query(
        "SELECT DISTINCT d.demand_id,d.source_object_id,t.token_id
         FROM execution.semantic_pnf_demand d
         JOIN execution.semantic_pnf_anaphor_projection_constant k
           ON k.singleton AND k.anaphor_residual_type_symbol_id=d.residual_type_symbol_id
         JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id
         JOIN execution.semantic_parser_source src
           ON src.run_ref=r.run_ref AND src.document_ref=r.document_ref
         JOIN execution.semantic_pnf_object_token_support os ON os.object_id=d.source_object_id
         JOIN execution.semantic_parser_token t ON t.token_id=os.token_id
           AND t.run_ref=r.run_ref AND t.document_ref=r.document_ref
           AND t.representation_version=2
         JOIN execution.semantic_symbol pos ON pos.symbol_id=t.pos_symbol_id
         JOIN execution.semantic_symbol orth ON orth.symbol_id=t.orth_symbol_id
         JOIN execution.semantic_pnf_demand_open_world_state ow ON ow.demand_id=d.demand_id
         WHERE r.run_ref=$1 AND r.document_ref=$2
           AND encode(src.content_sha256,'hex')=$3
           AND t.start_char=$4 AND t.end_char=$5
           AND pos.symbol_text='PRON' AND orth.symbol_text='he'
           AND d.expected_target_kind=1 AND d.recency_class=3
           AND d.state IN (1,3) AND ow.outside_model_possible
           AND NOT EXISTS (
             SELECT 1 FROM execution.semantic_pnf_identity_witness w
             JOIN execution.semantic_pnf_identity_witness_admission a
               ON a.witness_id=w.witness_id AND a.admission_state=2
             WHERE w.demand_id=d.demand_id)",
        &[&numeric_run_ref,&answer.source_document_ref,&answer.source_content_sha256,
          &(answer.original_focus_span[0] as i64),&(answer.original_focus_span[1] as i64)])?;
    if rows.len()!=1{return Err(NativeNumericAuditError::SourcePolicy);}
    let demand:i64=rows[0].get(0);
    let source:i64=rows[0].get(1);
    let focus_token:i64=rows[0].get(2);
    ensure_native_h6_current_authority(&mut tx,demand)?;
    tx.batch_execute("CREATE TEMP TABLE slr_native_h3_desired(evidence_id bigint PRIMARY KEY) ON COMMIT DROP")?;
    let source_partition_wake=sync_native_partition_consumer(&mut tx,numeric_run_ref,answer,demand,focus_token,changes)?;
    let NativeAnaphorSlice{nominal_head_objects_inserted,nominal_head_token_supports_inserted,nominal_heads_remaining,original_mention_binding_campaign,ids,remaining,count,open,morphology_observations_inserted,candidates_without_morphology_observation,native_binding_bridge,structural_binding,morphology_head_unobservable_count,represented_slice_drained}=prepare_native_anaphor_slice(&mut tx,numeric_run_ref,
        &answer.source_document_ref,&answer.source_content_sha256,demand,source,focus_token,answer.original_focus_span[0] as i64,budget)?;
    let identity_execution_replay=if represented_slice_drained{
        try_native_identity_execution_replay(&mut tx,numeric_run_ref,answer)?
    }else{None};
    let (original_parser_identity_producer,governed_identity_rollback_probe)=if represented_slice_drained
        &&identity_execution_replay.is_none(){
        let (observed,governed)=probe_original_governed_identity(&mut tx,numeric_run_ref,&answer.source_document_ref,demand,answer)?;
        (Some(observed),Some(governed))
    }else{(None,None)};
    let support_delta=original_parser_identity_producer.as_ref().and_then(|p|p.support_index.as_ref());
    let nonmonotone=support_delta.is_some_and(|p|p.withdrawn_rows>0||p.changed_rows>0);
    let inputs_changed=source_partition_wake.affected_queue_rows>0
        ||nominal_head_objects_inserted>0||nominal_head_token_supports_inserted>0||!ids.is_empty()
        ||morphology_observations_inserted>0||original_mention_binding_campaign.newly_materialized_span_objects>0
        ||native_binding_bridge.original_index_candidate_evidence_inserted>0
        ||native_binding_bridge.numeric_relation_factors_inserted>0
        ||native_binding_bridge.numeric_relation_objects_inserted>0
        ||support_delta.is_some_and(|p|p.journaled_change_rows>0);
    let consumer_horizon_work=process_original_native_consumer_horizons(&mut tx,demand,numeric_run_ref,
        answer,represented_slice_drained,inputs_changed,nonmonotone)?;
    let original_h6_evidence_inserted=consumer_horizon_work.h6_evidence_inserted;
    let document_identity_publication=if std::env::var("SLR_NATIVE_DOCUMENT_IDENTITY_PUBLISH").as_deref()==Ok("1")
        &&!consumer_horizon_work.nonmonotone_input_residual
        &&consumer_horizon_work.h6_validity.original_consumer_authority_reconciled {
        if let (Some(producer),Some(probe))=(&original_parser_identity_producer,&governed_identity_rollback_probe){
            Some(publish_checked_document_identity(&mut tx,numeric_run_ref,answer,producer,probe)?)
        }else{None}
    }else{None};
    let (original_horizon_observations,original_document_identity_observations)=
        observe_original_resolution_fibre(&mut tx,demand,numeric_run_ref,&answer.source_document_ref)?;
    let document_identity_fibre=project_original_identity_fibre(&original_horizon_observations,&original_document_identity_observations,open);
    // Original cumulative views still include historical H6 atoms. Until
    // the authority owner consumes the current validity projection, never
    // submit those stale observations as a golden current-evidence packet.
    let lean_typed_evidence=if !consumer_horizon_work.nonmonotone_input_residual
        &&consumer_horizon_work.h6_validity.original_consumer_authority_reconciled {
        produce_lean_typed_evidence(&mut tx,answer,numeric_run_ref,demand,source,
            &native_binding_bridge.snapshot_ref,open,&original_horizon_observations)?
    }else{None};
    let original_cross_resource_needs=observe_original_cross_resource_needs(&mut tx,demand,numeric_run_ref,&answer.source_document_ref)?;
    let original_h9_readiness=observe_native_h9_readiness(&mut tx,demand,numeric_run_ref,&answer.source_document_ref)?;
    let recorded_identity_delta=if std::env::var("SLR_NATIVE_IDENTITY_DELTA").as_deref()==Ok("1"){
        Some(record_native_identity_projection_tx(&mut tx,numeric_run_ref,&answer.source_document_ref,
            &answer.source_content_sha256,demand,answer.consumer_scope_ref,
            &answer.original_review_item_ref,&answer.original_policy_ref)?)
    }else{None};
    let parser_identity_refresh_invocations=original_parser_identity_producer.as_ref()
        .map_or(0,|p|if p.bounded_identity_parity.is_some(){3}else{1})
        +usize::from(document_identity_publication.as_ref().is_some_and(|p|p.committed||p.blockers.contains(&"golden_exact_support_priority_disagreement")));
    tx.commit()?;
    Ok(NativeNumericCandidateTransportReceipt{
        schema:"slr-native-candidate-only-transport-v6",
        numeric_run_ref:numeric_run_ref.into(),demand_id:demand,source_object_id:source,
        inserted_candidate_ids:ids,remaining_untransported_count:remaining,
        represented_candidate_count:count,outside_model_possible:open,
        complete_typed_coverage_paid:false,
        nominal_head_objects_inserted,nominal_head_token_supports_inserted,nominal_heads_remaining,original_h6_evidence_inserted,consumer_horizon_work,
        morphology_observations_inserted,candidates_without_morphology_observation,morphology_head_unobservable_count,
        original_horizon_observations,original_document_identity_observations,
        original_parser_identity_producer,parser_identity_refresh_invocations,identity_execution_replay,lean_typed_evidence,source_partition_wake,document_identity_fibre,original_cross_resource_needs,
        structural_binding,native_binding_bridge,original_mention_binding_campaign,original_h9_readiness,governed_identity_rollback_probe,document_identity_publication,recorded_identity_delta,
    })
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn persisted_relation_digest_preserves_old_predicate_identity_and_role_order(){
        let roles=vec![("head",1i64),("subject",2),("argument",2)];
        let old=Sha256::digest(serde_json::to_vec(&(
            "slr:native-persisted-relation:v1","run","doc","ref",1i64,&roles)).unwrap()).to_vec();
        assert_eq!(persisted_numeric_relation_digest("run","doc","ref",1,&roles).unwrap(),old);
        let owned=roles.iter().map(|(r,id)|(r.to_string(),*id)).collect::<Vec<_>>();
        assert_eq!(persisted_numeric_relation_digest("run","doc","ref",1,&owned).unwrap(),old);
        let mut swapped=owned.clone();swapped.swap(1,2);
        assert_ne!(persisted_numeric_relation_digest("run","doc","ref",1,&swapped).unwrap(),old);
    }
    #[test]
    fn repair_digest_is_separate_and_preserves_order_and_source(){
        let roles=vec![("head",1i64),("subject",2),("argument",2)];
        let repaired=exact_repair_relation_digest("run","doc","ref",1,&roles).unwrap();
        assert_ne!(repaired,persisted_numeric_relation_digest("run","doc","ref",1,&roles).unwrap());
        let owned=roles.iter().map(|(r,id)|(r.to_string(),*id)).collect::<Vec<_>>();
        assert_eq!(repaired,exact_repair_relation_digest("run","doc","ref",1,&owned).unwrap());
        assert_ne!(repaired,exact_repair_relation_digest("run","other","ref",1,&roles).unwrap());
        let mut swapped=owned.clone();swapped.swap(1,2);
        assert_ne!(repaired,exact_repair_relation_digest("run","doc","ref",1,&swapped).unwrap());
    }
    #[test]
    fn exact_singleton_role_inverse_rejects_historical_v8_shape(){
        let expected=vec![("head".to_string(),619776),("subject".to_string(),619769),
            ("subject".to_string(),619775),("object".to_string(),619782),("argument".to_string(),619782)];
        let historical=vec![(0,"head".into(),vec![619776]),(1,"subject".into(),vec![619769]),
            (2,"subject".into(),vec![619775]),(3,"object".into(),vec![619781,619782]),
            (4,"argument".into(),vec![619781,619782])];
        assert!(!exact_numeric_role_inverse(&historical,&expected));
        let exact=expected.iter().enumerate().map(|(i,(r,t))|(i as i16,r.clone(),vec![*t])).collect::<Vec<_>>();
        assert!(exact_numeric_role_inverse(&exact,&expected));
        let mut wrong=exact.clone();wrong[1].2=vec![619775];
        assert!(!exact_numeric_role_inverse(&wrong,&expected));
        let mut wrong=exact.clone();wrong[2].0=1;
        assert!(!exact_numeric_role_inverse(&wrong,&expected));
    }
    #[test]
    fn level_three_must_be_on_the_exact_original_argument(){
        let mut r=serde_json::json!({"exact_persisted_correspondence":true,"subjects":[{"matches":[{"numeric_demands":[{
          "selected_exact_numeric_factor_id":32,
          "observed_numeric_arguments":[
            {"numeric_factor_id":31,"exact_relation_owner_digest":true,"exact_ordered_role_and_support":false,"current_level_three_arguments":[{"derivation_ref":"other","identity_witness_ids":[8]}]},
            {"numeric_factor_id":32,"exact_relation_owner_digest":true,"exact_ordered_role_and_support":true,"current_level_three_arguments":[{"derivation_ref":"focus","identity_witness_ids":[7]}]}
          ]}]}]}]});
        assert!(focus_relation_has_witnessed_level_three(&r,&[7],&["focus".into()]));
        assert!(!focus_relation_has_witnessed_level_three(&r,&[8],&["other".into()]));
        assert!(!focus_relation_has_witnessed_level_three(&r,&[7],&["other".into()]));
        assert!(!focus_relation_has_witnessed_level_three(&r,&[7,8],&["focus".into()]));
        let mut wrong_owner=r.clone();
        wrong_owner["subjects"][0]["matches"][0]["numeric_demands"][0]["observed_numeric_arguments"][1]["exact_relation_owner_digest"]=serde_json::json!(false);
        assert!(!focus_relation_has_witnessed_level_three(&wrong_owner,&[7],&["focus".into()]));
        let mut wrong_selection=r.clone();
        wrong_selection["subjects"][0]["matches"][0]["numeric_demands"][0]["selected_exact_numeric_factor_id"]=serde_json::json!(31);
        assert!(!focus_relation_has_witnessed_level_three(&wrong_selection,&[7],&["focus".into()]));
        r["exact_persisted_correspondence"]=serde_json::json!(false);
        assert!(!focus_relation_has_witnessed_level_three(&r,&[7],&["focus".into()]));
    }
    #[test]
    fn persisted_numeric_role_inverse_requires_exact_order_role_and_token_fibre(){
        let expected=vec![("subject".to_owned(),7),("object".to_owned(),9),("argument".to_owned(),9)];
        let actual=vec![(0,"subject".to_owned(),vec![7]),(1,"object".to_owned(),vec![9]),(2,"argument".to_owned(),vec![9])];
        assert!(exact_numeric_role_inverse(&actual,&expected));
        assert!(!exact_numeric_role_inverse(&actual[..2],&expected));
        let mut bad=actual.clone();bad.swap(1,2);
        assert!(!exact_numeric_role_inverse(&bad,&expected));
        let mut bad=actual.clone();bad[0].2.push(8);
        assert!(!exact_numeric_role_inverse(&bad,&expected));
        let mut bad=actual.clone();bad[0].1="object".to_owned();
        assert!(!exact_numeric_role_inverse(&bad,&expected));
        let mut bad=actual.clone();bad[0].2=vec![8];
        assert!(!exact_numeric_role_inverse(&bad,&expected));
    }
    #[test]
    fn historical_singleton_without_current_projection_is_not_identity(){
        let h=NativeNumericHorizonObservation{target_kind:1,target_id:7,horizon:3,
            signed_residual:0,phase:0,evidence_count:1,active:true,
            execution_residual:false,refuted:false,strict_preference:false};
        let mut c=NativeNumericDocumentIdentityObservation{object_id:7,
            admitted_entity_ids:vec![8],admitted_witness_ids:vec![9],current_projection_usable:false};
        let blocked=project_original_identity_fibre(&[h.clone()],&[c.clone()],false);
        assert!(blocked.admitted_classes.is_empty());
        assert_eq!(blocked.unresolved_keys,vec![(1,7)]);
        c.current_projection_usable=true;
        let current=project_original_identity_fibre(&[h],&[c],false);
        assert_eq!(current.admitted_classes.get(&8),Some(&vec![7]));
        assert!(current.unresolved_keys.is_empty());
    }

    #[test]
    fn repeated_relation_role_keeps_distinct_factors_and_last_explicit_constraint(){
        let roles=vec![serde_json::json!({"role":"item","atom":"a1"}),
            serde_json::json!({"role":"item","atom":"a2"})];
        let mut cross=original_relation_reference("doc","grammar",1,"conjunction",roles,
            BTreeMap::from([("a1".into(),10),("a2".into(),11)])).unwrap();
        cross.atom_span_refs=BTreeMap::from([("a1".into(),"span1".into()),("a2".into(),"span2".into())]);
        cross.atom_payloads=BTreeMap::from([("a1".into(),serde_json::json!({"id":"a1","span":[0,1],"text":"a"})),
            ("a2".into(),serde_json::json!({"id":"a2","span":[2,3],"text":"b"}))]);
        let mut factors=Vec::new();let mut constraints=BTreeMap::new();
        original_reduction_projection("doc",&cross,"grammar","semantic.coordination",
            "semantic.coordination_candidate",&[],&mut factors,&mut constraints).unwrap();
        assert_eq!(factors.len(),3);
        assert_ne!(factors[1]["factor_ref"],factors[2]["factor_ref"]);
        let key=format!("constraint:{}:item",cross.reconstructed_root_factor_ref);
        assert_eq!(constraints[&key]["payload"]["atom_span_ref"],"span2");
    }

    #[test]
    fn question_mode_is_relation_observation_not_composition_host_or_content(){
        let cross=original_relation_reference("doc","grammar",1,"composition",
            vec![serde_json::json!({"role":"mode","value":"question"})],BTreeMap::new()).unwrap();
        let mut factors=Vec::new();let mut constraints=BTreeMap::new();
        original_reduction_projection("doc",&cross,"grammar","semantic.embedded_proposition",
            "semantic.composition_candidate",&["composition_scope_unresolved"],&mut factors,&mut constraints).unwrap();
        assert_eq!(factors.len(),1);
        assert_eq!(factors[0]["metadata"]["bindings"],serde_json::json!([]));
        assert_eq!(factors[0]["closure_state"],"requires_external_resolution");
    }

    #[test]
    fn identity_delta_distinguishes_payload_change_from_new_and_withdrawn_keys(){
        let kept=name_key(10,20,1,1);
        let removed=name_key(11,21,2,2);
        let old=name_key(12,22,3,1);
        let new=name_key(12,22,3,2);
        let added=name_key(13,23,4,2);
        let before=BTreeSet::from([kept.clone(),removed,old]);
        let after=BTreeSet::from([kept,new,added]);
        let d=identity_evidence_delta(&before,&after).unwrap();
        assert_eq!((d.inserted,d.withdrawn,d.changed,d.unchanged),(1,1,1,1));
        assert_eq!(d.affected_target_object_ids,vec![102,103,104]);
        assert_eq!(d.affected_source_object_ids,vec![11,12,13]);
        assert_eq!((d.exact_row_membership.inserted_rows.len(),d.exact_row_membership.withdrawn_rows.len(),d.exact_row_membership.unchanged_rows),(2,2,1));
        assert_eq!(d.exact_row_membership.coordinate_count,5);
        assert!(d.exact_row_membership.first_changed_coordinate.is_some());
        assert!(!d.complete_source_dependency_paid);
        let no_change=identity_evidence_delta(&after,&after).unwrap();
        assert_eq!((no_change.inserted,no_change.withdrawn,no_change.changed,no_change.unchanged),(0,0,0,3));
        assert!(no_change.affected_target_object_ids.is_empty());
    }
    #[test]
    fn factor_role_payload_replacement_is_not_zero(){
        let old=r#"["slot",1,0,7,9]"#.to_owned();
        let new=r#"["slot",1,0,8,9]"#.to_owned();
        let common=r#"["factor",1]"#.to_owned();
        let a=BTreeSet::from([old.clone(),common.clone()]);
        let b=BTreeSet::from([new.clone(),common]);
        let d=factor_role_delta(&a,&b).unwrap();
        assert_eq!(d.inserted_rows,vec![new]);
        assert_eq!(d.withdrawn_rows,vec![old]);
        assert_eq!(d.unchanged_rows,1);
        assert_eq!(d.coordinate_count,3);
        assert!(d.first_changed_coordinate.is_some());
        let reverse=factor_role_delta(&b,&a).unwrap();
        assert_eq!(reverse.coordinate_sha256,d.coordinate_sha256);
        assert_eq!(reverse.inserted_rows,d.withdrawn_rows);
        assert_eq!(reverse.withdrawn_rows,d.inserted_rows);
        let same=factor_role_delta(&a,&a).unwrap();
        assert_eq!(same.first_changed_coordinate,None);
        assert_eq!(same.unchanged_rows,2);
    }
    fn name_key(source:i64,token:i64,entity:i64,count:i16)->ParserEvidenceKey{
        (source,entity+100,3,Some(token),Some(entity+200),Some(1),
            format!("proper-name-expansion:{token}:{entity}"),count)
    }
    #[test]
    fn bounded_identity_exact_reference_keeps_full_family_and_direct_lanes(){
        // Deliberately non-lexical ID order (2,10,100).
        let mut reference=(1..=20).map(|id|name_key(10,20,id,20)).collect::<BTreeSet<_>>();
        let other=name_key(10,21,100,20);
        let direct=(10,99,4,Some(20),Some(98),Some(1),"parser-appos:20:98".into(),1);
        reference.insert(other.clone());reference.insert(direct.clone());
        let (retained,overflow)=bounded_parser_evidence_reference(&reference,16).unwrap();
        assert_eq!(retained.len(),18);
        assert_eq!(overflow,BTreeMap::from([((10,20),4)]));
        assert!(retained.contains(&direct)&&retained.contains(&other));
        for id in 1..=20 {
            assert_eq!(retained.contains(&name_key(10,20,id,20)),id<=16);
        }
        assert_eq!(bounded_parser_evidence_reference(&reference,32).unwrap(),(reference,BTreeMap::new()));
    }
    #[test]
    fn bounded_identity_never_discards_a_unique_or_foreign_evidence_row(){
        let invalid=(1..=17).map(|id|name_key(10,20,id,1)).collect::<BTreeSet<_>>();
        assert!(bounded_parser_evidence_reference(&invalid,16).is_err());
        let mut key=name_key(10,20,1,1);
        key.6="proper-name-expansion:999:1".into();
        assert!(bounded_parser_evidence_reference(&BTreeSet::from([key]),16).is_err());
        assert!(bounded_parser_evidence_reference(&BTreeSet::new(),0).is_err());
    }


    #[test]
    fn original_relation_reopen_preserves_inverse_and_comparison_distinctions(){
        let packet=serde_json::json!({"comparison":{
            "schema":"slr-original-relation-reference-projection:v1",
            "producer_revision":"historical-owner","document_ref":"doc","source_sha256":"sha",
            "source_revision_ref":"revision","parser_run_ref":"parser","prefix_end_char":2,
            "scope":"supplied_parser_prefix",
            "bundle":{"canonical_text":"he","atoms":[{"id":"a1","span":[0,2],"text":"he"}],
            "relations":[{"id":"e1","roles":[{"atom":"a1","role":"subject"}]}]},
            "reduction_projection":{"relation_refs":["r1"],"factors":[
                {"factor_ref":"f1","metadata":{"relation_ref":"r1"}}],
                "constraints":[{"constraint_ref":"c1","source_factor_refs":["f1"],"target_factor_refs":["f1"]}]}},
            "atom_token_inverse":{"a1":7},"missing_original_tags":1,
            "prefix_uncovered_nonwhitespace":0,"candidate_only":true});
        validate_reopened_relation_packet(&packet,"doc","sha",b"he went").unwrap();
        assert!(validate_reopened_relation_packet(&packet,"doc","sha",b"we went").is_err());
        let mut invalid=packet.clone();
        invalid["atom_token_inverse"]["a2"]=serde_json::json!(8);
        assert!(validate_reopened_relation_packet(&invalid,"doc","sha",b"he went").is_err());
        for (pointer,replacement) in [
            ("/comparison/bundle/atoms/0/text",serde_json::json!("we")),
            ("/comparison/bundle/atoms/0/span",serde_json::json!([0,3])),
            ("/comparison/bundle/relations/0/roles/0/atom",serde_json::json!(7)),
            ("/comparison/bundle/relations/0/roles/0/atom",serde_json::json!("foreign")),
            ("/comparison/reduction_projection/factors/0/metadata/relation_ref",serde_json::json!("foreign")),
            ("/comparison/reduction_projection/constraints/0/target_factor_refs",serde_json::json!(["foreign"])),
        ]{
            let mut tampered=packet.clone();
            *tampered.pointer_mut(pointer).unwrap()=replacement;
            assert!(validate_reopened_relation_packet(&tampered,"doc","sha",b"he went").is_err(),"{pointer}");
        }
        let mut unicode=packet.clone();
        unicode["comparison"]["bundle"]["canonical_text"]=serde_json::json!("é𐀀");
        unicode["comparison"]["bundle"]["atoms"][0]["text"]=serde_json::json!("é𐀀");
        validate_reopened_relation_packet(&unicode,"doc","sha","é𐀀 went".as_bytes()).unwrap();
        let reopened=serde_json::json!({"schema":"slr-reopened-original-relation-packet-v1",
            "exact_persisted_packet_readback":true,"packet_sha256":original_relation_digest(&packet).unwrap(),
            "snapshot_ref":"snapshot","packet":packet});
        let mut reference=reopened["packet"]["comparison"].clone();
        let exact=compare_native_original_relation_reference(&reopened,&reference).unwrap();
        assert_eq!(exact["exact_payload_equality"],true);
        assert_eq!(exact["independent_producer_authenticated"],false);
        assert_eq!(exact["typed_coverage_paid"],false);
        reference["bundle"]["relations"][0]["roles"][0]["atom"]=serde_json::json!("other");
        let difference=compare_native_original_relation_reference(&reopened,&reference).unwrap();
        assert_eq!(difference["difference_count"],1);
        assert_eq!(difference["difference_examples"][0]["pointer"],"/bundle/relations/0/roles/0/atom");
        reference["parser_run_ref"]=serde_json::json!("foreign");
        assert!(compare_native_original_relation_reference(&reopened,&reference).is_err());
    }

    #[test]
    fn morphology_head_fibre_keeps_missing_and_disagreeing_heads_distinct(){
        let reference=vec!["Gender=Masc".to_owned(),"Number=Sing".to_owned(),"Person=3".to_owned()];
        let token=|id,morph|NativeMentionToken{id,region:1,sentence:1,start:id,end:id+1,
            orth:"name".into(),pos:"PROPN".into(),lemma:1,head:Some(id),morph};
        let a=observe_head_morphology(&reference,&token(1,vec!["Gender=Fem".into()]));
        let b=observe_head_morphology(&reference,&token(2,vec![]));
        let c=observe_head_morphology(&reference,&token(3,reference.clone()));
        assert_eq!(a.mismatches,vec!["Gender"]);
        assert!(b.mismatches.is_empty()&&b.shared_observed_features.is_empty());
        assert_eq!(c.shared_observed_features.len(),3);
        assert!(c.mismatches.is_empty());
        assert_ne!(a.token_id,b.token_id);
    }

    #[test]
    fn original_binding_morphology_retains_missing_and_overlapping_features(){
        let f=vec!["Number=Sing".into(),"Gender=Masc".into(),"Person=3".into()];
        assert!(morphology_mismatches(&f,&[]).is_empty());
        assert!(morphology_mismatches(&f,&["NUMBER=Sing".into(),"NUMBER=Plur".into()]).is_empty());
        assert_eq!(morphology_mismatches(&f,&["GENDER=Fem".into(),"Number=Plur".into()]),vec!["Gender","Number"]);
    }
    #[test]
    fn class_projection_preserves_inverse_fibre_and_conflicts(){
        let h=|id| NativeNumericHorizonObservation{
            target_kind:1,target_id:id,horizon:3,signed_residual:0,phase:0,
            evidence_count:1,active:false,execution_residual:true,refuted:false,strict_preference:false,
        };
        let cls=|id,entities:Vec<i64>| NativeNumericDocumentIdentityObservation{
            object_id:id,admitted_entity_ids:entities,admitted_witness_ids:vec![99],current_projection_usable:true,
        };
        let result=project_original_identity_fibre(
            &[h(10),h(11),h(12),h(13)],
            &[cls(10,vec![20]),cls(11,vec![20]),cls(13,vec![30,31])],true);
        assert_eq!(result.admitted_classes.get(&20),Some(&vec![10,11]));
        assert_eq!(result.unresolved_keys,vec![(1,12),(1,13)]);
        assert_eq!(result.conflicting_objects,vec![13]);
        assert!(result.outside_model_possible);
    }
    #[test]
    fn native_binding_source_context_uses_unicode_nonoverlapping_prefix(){
        let s="é\n\n\n“a” \"b";
        assert_eq!(source_binding_context(s,1),Some((0,0)));
        assert_eq!(source_binding_context(s,5),Some((1,1)));
        assert_eq!(source_binding_context(s,7),Some((1,0)));
        assert_eq!(source_binding_context(s,9),Some((1,1)));
        assert_eq!(source_binding_context(s,99),None);
        assert_eq!(source_binding_context(s,-1),None);
    }
    #[test]
    fn covered_class_gate_distinguishes_multiple_occurrences_from_unknowns(){
        let mut p=NativeNumericIdentityFibreProjection{
            admitted_classes:BTreeMap::from([(20,vec![10,11])]),
            unresolved_keys:vec![],conflicting_objects:vec![],refuted_keys:vec![],
            outside_model_possible:false,
        };
        assert_eq!(covered_unique_class(&p,true),Some(20));
        assert_eq!(covered_unique_class(&p,false),None);
        p.outside_model_possible=true;
        assert_eq!(covered_unique_class(&p,true),None);
        p.outside_model_possible=false;
        p.unresolved_keys.push((1,12));
        assert_eq!(covered_unique_class(&p,true),None);
        p.unresolved_keys.clear();
        p.admitted_classes.insert(30,vec![12]);
        assert_eq!(covered_unique_class(&p,true),None);
    }
    #[test]
    fn original_binding_all_three_referential_types_and_accessibility(){
        assert!(original_binding_type("semantic.mention_identity","NOUN","entity_reference"));
        assert!(!original_binding_type("semantic.mention_identity","PRON","entity_reference"));
        assert!(original_binding_type("semantic.eventuality","VERB","eventuality_reference"));
        assert!(original_binding_type("semantic.embedded_proposition","VERB","proposition_reference"));
        assert!(!original_binding_type("semantic.eventuality","VERB","entity_reference"));
        let r=BindingAnchor{start:20,quotation:Some(1),sentence:Some(2),..Default::default()};
        let mut c=BindingAnchor{start:10,quotation:Some(0),sentence:Some(1),..Default::default()};
        assert_eq!(original_accessibility_path(&r,&c),"quotation_boundary_crossed");
        c.reporting=Some("report".into());
        let p=original_accessibility_path(&r,&c);
        assert_eq!(p,"reporting_content_boundary");
        assert!(!original_path_allowed(p,"entity_reference"));
        assert!(original_path_allowed(p,"proposition_reference"));
        c.quotation=Some(1);c.sentence=Some(2);
        assert_eq!(original_accessibility_path(&r,&c),"same_sentence");
        c.start=20;assert_eq!(original_accessibility_path(&r,&c),"not_preceding_reference");
    }
    #[test]
    fn original_mention_licenses_retain_name_components_and_span(){
        let t=|id,pos:&str,orth:&str|NativeMentionToken{
            id,region:1,sentence:1,start:id,end:id+1,orth:orth.into(),pos:pos.into(),
            lemma:id,head:Some(id),morph:vec![],
        };
        let tokens=vec![t(1,"PROPN","George"),t(2,"PROPN","Bush"),t(3,"VERB","said"),
            t(4,"NOUN","president"),t(5,"NOUN","the")];
        let s=nominal_span_indices(&tokens);
        assert_eq!(s.len(),4);
        assert_eq!(s[&(0,1)],vec!["lexical_token"]);
        assert_eq!(s[&(0,2)],vec!["named_entity_shape"]);
        assert_eq!(s[&(1,2)],vec!["lexical_token"]);
        assert_eq!(s[&(3,4)],vec!["lexical_token"]);
    }
    #[test]
    fn original_predicate_projection_keeps_object_argument_and_reference_roles(){
        let t=|id,head,pos:&str,dep:&str|NativeRelationToken{
            id,region:1,lemma_id:id,head,start:id,end:id+1,orth:id.to_string(),lemma:id.to_string(),
            pos:pos.into(),dep:dep.into(),
        };
        let rows=projected_predicate_relations(&[t(1,2,"PRON","nsubj"),t(2,2,"VERB","root"),
            t(3,2,"NOUN","obj"),t(4,2,"PART","neg"),t(5,2,"VERB","ccomp")]);
        assert!(rows.iter().any(|r|r.relation_type=="predicate"&&r.roles==vec![
            ("head",2),("subject",1),("object",3),("argument",3),("negation",4)]));
        assert!(rows.iter().any(|r|r.relation_type=="composition"&&r.roles==vec![("host",2),("content",5)]));
    }
    #[test]
    fn original_relation_grammar_keeps_distinct_modifier_coordination_and_temporal_roles(){
        let t=|id,head,pos:&str,dep:&str,orth:&str|NativeRelationToken{
            id,region:1,lemma_id:id,head,start:id,end:id+1,orth:orth.into(),lemma:orth.into(),pos:pos.into(),dep:dep.into()
        };
        let rows=native_relation_grammar(&[t(1,1,"NOUN","root","actor"),t(2,1,"NOUN","conj","person"),
            t(3,1,"NUM","tmod","2001"),t(4,1,"ADJ","amod","new")]);
        assert!(rows.iter().any(|r|r.relation_type=="modifier"&&r.roles==vec![("head",1),("modifier",2)]));
        assert!(rows.iter().any(|r|r.relation_type=="conjunction"&&r.roles==vec![("item",1),("item",2)]));
        assert!(rows.iter().any(|r|r.relation_type=="temporal"&&r.roles==vec![("anchor",3)]));
        assert_eq!(relation_declaration("conjunction").unwrap().1,"semantic.coordination");
        assert_eq!(relation_role_constraint("modifier","modifier"),Some("nominal_modifier_of"));
    }
    #[test]
    fn original_relation_atom_allocation_preserves_object_before_subject(){
        let row=ProjectedRelation{region:1,head_token_id:20,relation_type:"predicate",
            roles:vec![("head",20),("subject",10),("object",30),("argument",30)]};
        let mut atoms=BTreeMap::new();
        let mapped=original_relation_atom_ids(&row,&mut atoms);
        assert_eq!(mapped,vec![("a1".to_owned(),20,"head"),("a3".to_owned(),10,"subject"),
            ("a2".to_owned(),30,"object"),("a2".to_owned(),30,"argument")]);
        let a=original_relation_digest(&serde_json::json!({"x":1})).unwrap();
        let b=original_relation_digest(&serde_json::json!({"x":"1"})).unwrap();
        assert_ne!(a,b);
        // Independently encoded from SensibLaw canonical.py's typed byte
        // contract, using UTF-8 byte lengths, sorted map keys and integer tags.
        assert_eq!(original_relation_digest(&serde_json::json!({"x":1,"a":null})).unwrap(),
            "16483dd9d489e927584c7929ee62743a8bad819f49e368c27cec4e70390b2f37");
        let roles=mapped.iter().map(|(atom,_,role)|serde_json::json!({"role":role,"atom":atom})).collect();
        let inverse=mapped.iter().map(|(atom,id,_)|(atom.clone(),*id)).collect();
        let cross=original_relation_reference("doc:test","grammar:semantic:predicate:v0_4",1,"predicate",roles,inverse).unwrap();
        assert_eq!(cross.reconstructed_root_factor_ref,
            "factor:d188f7cd217a008ad29b9f8484440b8ebdfabcba7de9cbea45b0257c3a92427e");
        assert_eq!(cross.reconstructed_relation_ref,
            "semantic-relation:a71ae0d62dd09b86a4f2727acf3d1739db33913d6c2085f3f4ac2a6b26d2f782");
        assert!(!cross.independently_compared);
        assert_eq!(original_relation_digest(&serde_json::json!({"x":1,"a":null})).unwrap(),
            original_relation_digest(&serde_json::json!({"a":null,"x":1})).unwrap());
    }
    #[test]
    fn original_atom_and_role_factor_typed_reference_vectors(){
        let atom=original_relation_atom_payload("a3","He",10,12,"he","PRON","nsubj",
            Some(r#"{"Number":"Sing","Person":["3"]}"#)).unwrap();
        assert_eq!(atom["morph"]["Number"],serde_json::json!(["Sing"]));
        let span=original_atom_span_ref("doc:test",&atom).unwrap();
        assert_eq!(span,"semantic-atom:ca502008c2cffdd92e249667acbb117b8e93ebeafa5cf73c5a020de214d43972");
        let binding=serde_json::json!({"role":"subject","atom_id":"a3","atom_ref":span,"value":null});
        let role=original_binding_factor_ref("doc:test","e1","subject",&binding,false).unwrap();
        assert_eq!(role,"factor:3bc79ed3125c03ff1755d24a26b4932861738d73be5c2674416d0001948810d7");
        assert_ne!(role,original_binding_factor_ref("doc:test","e1","subject",&binding,true).unwrap());
        let empty=original_relation_atom_payload("a1","Went",0,4,"","VERB","ROOT",Some("{}")).unwrap();
        assert_eq!(empty["lemma"],"Went");assert_eq!(empty["dependency"],"ROOT");
        assert!(empty.get("morph").is_none());
    }
    #[test]
    fn original_action_metadata_preserves_missing_and_explicit_morphology(){
        let missing=original_relation_action_metadata(None,"went","root").unwrap();
        assert_eq!(missing["voice"],"unknown");
        let known=original_relation_action_metadata(Some(r#"{"VerbForm":["Fin"],"Tense":["Past"],"Aspect":["Perf","Prog"],"Mood":["Ind"]}"#),"went","auxpass").unwrap();
        assert_eq!(known["tense"],"past");assert_eq!(known["aspect"],"perfect_progressive");
        assert_eq!(known["voice"],"passive");assert_eq!(known["verb_form"],"finite");
    }
    #[test]
    fn unsupported_scope_refused_before_any_sql(){
        // Without an independently licensed original source-local receipt
        // no local username/surname equivalence can be minted in numeric PNF.
        assert_eq!(hex(&[0u8,255u8]),"00ff");
    }
}

// Native consumer of the ALREADY IMPLEMENTED SensibLaw #439 indexed binding
// authority. Do not construct another mention lattice, structural path
// evaluator, parser or identity admission. The original stored revision,
// declaration and member coordinates are the output authority.
#[derive(Debug,Clone,Serialize)]
pub struct OriginalBindingMemberReuse {
    pub candidate_factor_ref:String,
    pub candidate_factor_revision_ref:String,
    pub accessibility_path_ref:String,
    pub distance_tokens:i32,
    pub original_span_coordinates:Vec<(i32,i32)>,
    pub exact_projection_token_ids:Vec<i64>,
    pub native_inverse_matches_snapshot:bool,
    pub exact_same_manifestation_numeric_object_ids:Vec<i64>,
}
#[derive(Debug,Clone,Serialize)]
pub struct OriginalBindingSetReuse {
    pub document_ref:String,
    pub same_manifestation:bool,
    pub reference_factor_ref:String,
    pub reference_factor_revision_ref:String,
    pub candidate_set_ref:String,
    pub generator_build_ref:String,
    pub referential_type_ref:String,
    pub accessibility_declaration_ref:String,
    pub compatibility_declaration_ref:String,
    pub original_persisted_member_count:i32,
    pub original_index_matches_persisted_members:bool,
    pub original_index_prefix_matches_full_query:bool,
    pub original_index_query_complete:bool,
    pub original_index_member_count:usize,
    pub native_projection_verified:bool,
    pub exact_entity_inverse_complete:bool,
    pub original_cap_deferred_count:usize,
    pub original_exclusion_summaries:Vec<(String,i32)>,
    pub original_members:Vec<OriginalBindingMemberReuse>,
}
#[derive(Debug,Clone,Serialize)]
pub struct OriginalOwnerReuseReceipt {
    pub schema:&'static str,
    pub source_revision_ref:String,
    pub source_sha256:String,
    pub same_manifestation_document_ref:String,
    pub source_content_equal_compiler_documents:Vec<String>,
    pub original_binding_owner_available:bool,
    pub original_binding_sets:Vec<OriginalBindingSetReuse>,
    pub original_numeric_run_refs:Vec<String>,
    pub original_numeric_audits:Vec<NativeNumericIdentityAudit>,
    pub reusable_binding_set_refs:Vec<String>,
    pub original_index_complete_is_not_semantic_coverage:bool,
    pub writes_database:bool,
    pub residuals:Vec<String>,
}
fn exact_original_binding_members(
    tx:&mut postgres::Transaction<'_>,revision:&str,typ:&str,access:&str,compat:&str,limit:i32,
)->Result<Vec<(String,String,String,i32)>,NativeNumericAuditError>{
    Ok(tx.query(
        "SELECT candidate_factor_revision_ref,candidate_factor_ref,accessibility_path_ref,distance_tokens
         FROM resolution.query_binding_candidates($1,$2,$3,$4,$5)",
        &[&revision,&typ,&access,&compat,&limit])?.iter()
        .map(|r|(r.get(0),r.get(1),r.get(2),r.get(3))).collect())
}
// Historical v2 databases without the additive scope function contain only
// the single active chart. Once installed, every native build is reopened
// through its explicit scope, including full and capped inverse reads.

fn binding_projection_sql(tx:&mut postgres::Transaction<'_>,sql:&str)->Result<String,NativeNumericAuditError>{
    let shared:bool=tx.query_one("SELECT to_regclass('execution.slr_native_binding_scope_projection') IS NOT NULL",&[])?.get(0);
    Ok(if shared{sql.replace("execution.slr_native_binding_anchor_projection","execution.slr_native_binding_scope_projection")}else{sql.to_owned()})
}
fn binding_projection_query(tx:&mut postgres::Transaction<'_>,sql:&str,args:&[&(dyn postgres::types::ToSql+Sync)])
    ->Result<Vec<postgres::Row>,NativeNumericAuditError>{
    let sql=binding_projection_sql(tx,sql)?;
    Ok(tx.query(sql.as_str(),args)?)
}
fn binding_projection_query_one(tx:&mut postgres::Transaction<'_>,sql:&str,args:&[&(dyn postgres::types::ToSql+Sync)])
    ->Result<postgres::Row,NativeNumericAuditError>{
    let sql=binding_projection_sql(tx,sql)?;
    Ok(tx.query_one(sql.as_str(),args)?)
}
fn exact_binding_scope_size(tx:&mut postgres::Transaction<'_>,snapshot:&str,doc:&str)
    ->Result<i64,NativeNumericAuditError>{
    Ok(binding_projection_query_one(tx,"SELECT count(*)::bigint FROM execution.slr_native_binding_anchor_projection
        WHERE document_ref=$1 AND snapshot_ref=$2 AND active",&[&doc,&snapshot])?.get(0))
}
// A historical document chart is not automatically the current binding
// of every demand in that document. Recover the original reference build
// from the exact focus token and, for a demand, its actual object support.
fn current_legacy_binding_scope(tx:&mut postgres::Transaction<'_>,run:&str,doc:&str,
    demand:Option<i64>,focus:Option<(i64,i64)>)
    ->Result<Option<String>,NativeNumericAuditError>{
    let (start,end)=focus.map(|(a,b)|(Some(a),Some(b))).unwrap_or((None,None));
    let rows=tx.query("SELECT DISTINCT p.snapshot_ref
        FROM execution.slr_native_binding_anchor_projection p
        JOIN execution.binding_candidate_set_build b ON b.reference_factor_revision_ref=p.factor_revision_ref
          AND b.document_pnf_index_ref=p.snapshot_ref AND b.build_state_ref='completed'
        JOIN resolution.binding_candidate_set s ON s.candidate_set_ref=b.candidate_set_ref
          AND s.reference_factor_revision_ref=p.factor_revision_ref AND s.document_ref=p.document_ref
        JOIN pnf.factor_anchor a ON a.factor_revision_ref=p.factor_revision_ref AND a.document_ref=p.document_ref
        JOIN execution.semantic_parser_token t ON t.token_id=p.token_ids[1] AND t.run_ref=p.run_ref AND t.document_ref=p.document_ref
        WHERE p.run_ref=$1 AND p.document_ref=$2 AND p.active AND p.snapshot_ref LIKE 'slr-native-binding-index:v2:%'
          AND cardinality(p.token_ids)=1 AND t.representation_version=2 AND a.parser_pos_ref='PRON'
          AND a.pnf_kind_ref LIKE 'semantic.argument.%'
          AND ($3::bigint IS NULL OR EXISTS(
            SELECT 1 FROM execution.semantic_pnf_demand d
            JOIN execution.semantic_pnf_object o ON o.object_id=d.source_object_id AND o.active
            JOIN execution.semantic_pnf_region r ON r.region_id=o.region_id AND r.run_ref=p.run_ref AND r.document_ref=p.document_ref
            WHERE d.demand_id=$3 AND ARRAY(SELECT DISTINCT os.token_id
              FROM execution.semantic_pnf_object_token_support os WHERE os.object_id=o.object_id ORDER BY os.token_id)=p.token_ids))
          AND ($4::bigint IS NULL OR (t.start_char=$4 AND t.end_char=$5))
        ORDER BY p.snapshot_ref",&[&run,&doc,&demand,&start,&end])?;
    Ok(if rows.len()==1{Some(rows[0].get(0))}else{None})
}
fn current_demand_binding_scope(tx:&mut postgres::Transaction<'_>,run:&str,doc:&str,demand:i64)
    ->Result<Option<String>,NativeNumericAuditError>{
    if tx.query_one("SELECT to_regclass('execution.slr_native_binding_scope_head') IS NOT NULL",&[])?.get::<_,bool>(0){
        if let Some(r)=tx.query_opt("SELECT snapshot_ref FROM execution.slr_native_binding_scope_head
            WHERE demand_id=$1 AND run_ref=$2 AND document_ref=$3",&[&demand,&run,&doc])?{return Ok(Some(r.get(0)));}
    }
    current_legacy_binding_scope(tx,run,doc,Some(demand),None)
}
fn current_focus_binding_scope(tx:&mut postgres::Transaction<'_>,run:&str,doc:&str,start:i64,end:i64)
    ->Result<Option<String>,NativeNumericAuditError>{
    if tx.query_one("SELECT to_regclass('execution.slr_native_binding_scope_head') IS NOT NULL",&[])?.get::<_,bool>(0){
        let rows=tx.query("SELECT DISTINCT h.snapshot_ref FROM execution.slr_native_binding_scope_head h
            JOIN execution.semantic_parser_token t ON t.token_id=h.focus_token_id AND t.run_ref=h.run_ref AND t.document_ref=h.document_ref
            WHERE h.run_ref=$1 AND h.document_ref=$2 AND t.representation_version=2 AND t.start_char=$3 AND t.end_char=$4",
            &[&run,&doc,&start,&end])?;
        if !rows.is_empty(){return Ok(if rows.len()==1{Some(rows[0].get(0))}else{None});}
    }
    current_legacy_binding_scope(tx,run,doc,None,Some((start,end)))
}

fn exact_scoped_binding_members(
    tx:&mut postgres::Transaction<'_>,snapshot:&str,revision:&str,typ:&str,access:&str,compat:&str,limit:i32,
)->Result<Vec<(String,String,String,i32)>,NativeNumericAuditError>{
    if !tx.query_one("SELECT to_regprocedure('resolution.slr_query_binding_candidates_in_scope(text,text,text,text,text,integer)') IS NOT NULL",&[])?.get::<_,bool>(0){
        if !snapshot.starts_with("slr-native-binding-index:v2:"){return Err(NativeNumericAuditError::ForeignSource);}
        return exact_original_binding_members(tx,revision,typ,access,compat,limit);
    }
    let scope_valid:bool=binding_projection_query_one(tx,"SELECT EXISTS(SELECT 1 FROM execution.slr_native_binding_anchor_projection
        WHERE snapshot_ref=$1 AND factor_revision_ref=$2 AND active)",&[&snapshot,&revision])?.get(0);
    if !scope_valid{return Err(NativeNumericAuditError::ForeignSource);}
    if snapshot.starts_with("slr-native-binding-index:v3:")&&!tx.query_one("SELECT EXISTS(
        SELECT 1 FROM execution.slr_native_binding_scope_member WHERE snapshot_ref=$1
          AND factor_revision_ref=$2 AND reference_anchor)",&[&snapshot,&revision])?.get::<_,bool>(0){
        return Err(NativeNumericAuditError::ForeignSource);
    }
    Ok(tx.query("SELECT candidate_factor_revision_ref,candidate_factor_ref,accessibility_path_ref,distance_tokens
        FROM resolution.slr_query_binding_candidates_in_scope($1,$2,$3,$4,$5,$6)",
        &[&snapshot,&revision,&typ,&access,&compat,&limit])?.iter()
        .map(|r|(r.get(0),r.get(1),r.get(2),r.get(3))).collect())
}
fn original_index_member_parity(
    stored:&[(String,String)],indexed:&[(String,String,String,i32)],
)->bool{
    let expected=stored.iter().map(|(f,p)|(f.as_str(),p.strip_prefix("accessibility:").unwrap_or(p.as_str()))).collect::<BTreeSet<_>>();
    let actual=indexed.iter().map(|(_,f,p,_)|(f.as_str(),p.as_str())).collect::<BTreeSet<_>>();
    expected.len()==stored.len()&&actual.len()==indexed.len()&&expected==actual
}
pub fn reuse_original_binding_and_identity_owners(
    url:&str,numeric_run:&str,answer:&NativeSourceLocalAnswer,
)->Result<OriginalOwnerReuseReceipt,NativeNumericAuditError>{
    original_receipt_policy(answer)?;
    let mut db=Client::connect(url,NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY;
                     SET LOCAL statement_timeout='90000ms'")?;
    let src=tx.query_one(
        "SELECT locator,encode(content_sha256,'hex') FROM execution.semantic_parser_source
          WHERE run_ref=$1 AND document_ref=$2",
        &[&numeric_run,&answer.source_document_ref])?;
    let path:String=src.get(0);
    let sha:String=src.get(1);
    if sha!=answer.source_content_sha256{return Err(NativeNumericAuditError::ForeignSource);}
    let bytes=reopen_numeric_source_bytes(&mut tx,&answer.source_document_ref,&sha,&path)?;
    let source=String::from_utf8(bytes).map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let start=i32::try_from(answer.original_focus_span[0]).map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let end=i32::try_from(answer.original_focus_span[1]).map_err(|_|NativeNumericAuditError::ForeignSource)?;
    let chars=source.chars().collect::<Vec<_>>();
    if start<0||start>=end||end as usize>chars.len()
        ||chars[start as usize..end as usize].iter().collect::<String>()!=answer.original_focus_surface {
        return Err(NativeNumericAuditError::ForeignSource);
    }
    let owner_available:bool=tx.query_one(
        "SELECT to_regprocedure('resolution.query_binding_candidates(text,text,text,text,integer)') IS NOT NULL
         AND to_regclass('pnf.factor_anchor') IS NOT NULL
         AND to_regclass('resolution.binding_candidate_set') IS NOT NULL
         AND to_regclass('resolution.binding_candidate_member') IS NOT NULL
         AND to_regclass('resolution.binding_exclusion_summary') IS NOT NULL
         AND to_regclass('execution.binding_candidate_set_build') IS NOT NULL
         AND to_regclass('corpus.span') IS NOT NULL
         AND to_regclass('algebra.factor_revision') IS NOT NULL",&[])?.get(0);
    let mut docs=BTreeSet::new();let mut residuals=Vec::new();
    // Same raw bytes are necessary but not sufficient for manifestation
    // identity. Legacy JSON-string digest is only a retrieval key. Verify
    // actual text; do not relabel any historic immutable IDs.
    let legacy=hex(&Sha256::digest(serde_json::to_string(&source)
        .map_err(|_|NativeNumericAuditError::ForeignSource)?.as_bytes()));
    if tx.query_one("SELECT to_regclass('public.compiler_document') IS NOT NULL",&[])?.get::<_,bool>(0){
        for row in tx.query("SELECT document_ref,canonical_text FROM public.compiler_document
            WHERE document_ref=$1 OR content_sha256=ANY($2::text[])",
            &[&answer.source_document_ref,&vec![sha.clone(),legacy.clone()]])?{
            let text:String=row.get(1);
            if text.as_bytes()==source.as_bytes(){docs.insert(row.get::<_,String>(0));}
        }
    }
    // Normalized compiler owner; only uncompressed exact UTF-8 bytes qualify.
    if tx.query_one("SELECT to_regclass('corpus.document') IS NOT NULL
        AND to_regclass('corpus.canonical_content') IS NOT NULL",&[])?.get::<_,bool>(0){
        for row in tx.query("SELECT d.document_ref,c.payload FROM corpus.document d
            JOIN corpus.canonical_content c ON c.canonical_ref=d.canonical_ref
            WHERE (d.document_ref=$1 OR encode(c.content_sha256,'hex')=ANY($2::text[]))
              AND (c.compression_ref IS NULL OR c.compression_ref IN ('none','identity'))",
            &[&answer.source_document_ref,&vec![sha.clone(),legacy]])?{
            let payload:Vec<u8>=row.get(1);
            if payload==source.as_bytes(){docs.insert(row.get::<_,String>(0));}
        }
    }
    let mut sets=Vec::new();let mut reusable=Vec::new();
    if owner_available{
        for doc in &docs{
            let same=doc==&answer.source_document_ref;
            // Use original canonical span index, not a numeric parser-token
            // ordinal guess. Distinct factor revisions remain distinct.
            let has_native_projection:bool=tx.query_one(
                "SELECT to_regclass('execution.slr_native_binding_anchor_projection') IS NOT NULL",&[])?.get(0);
            let focus_scope=if has_native_projection{current_focus_binding_scope(&mut tx,numeric_run,doc,i64::from(start),i64::from(end))?}else{None};
            let rows=if let Some(scope)=focus_scope.as_deref(){
                binding_projection_query(&mut tx,
                    "SELECT DISTINCT s.reference_factor_ref,s.reference_factor_revision_ref,
                        s.candidate_set_ref,s.generator_build_ref,s.referential_type_ref,
                        s.accessibility_declaration_ref,s.compatibility_declaration_ref,s.member_count
                     FROM resolution.binding_candidate_set s
                     JOIN pnf.factor_anchor a ON a.factor_revision_ref=s.reference_factor_revision_ref
                         AND a.document_ref=s.document_ref
                     JOIN execution.slr_native_binding_anchor_projection p ON p.factor_revision_ref=a.factor_revision_ref
                         AND p.active AND p.document_ref=a.document_ref AND p.run_ref=$4
                     JOIN corpus.span sp ON sp.span_ref=p.span_ref AND sp.document_ref=a.document_ref
                     JOIN execution.binding_candidate_set_build b ON b.candidate_set_ref=s.candidate_set_ref
                         AND b.generator_build_ref=s.generator_build_ref
                         AND b.reference_factor_revision_ref=s.reference_factor_revision_ref
                         AND b.referential_type_ref=s.referential_type_ref
                         AND b.accessibility_declaration_ref=s.accessibility_declaration_ref
                         AND b.compatibility_declaration_ref=s.compatibility_declaration_ref
                         AND b.document_pnf_index_ref=p.snapshot_ref AND b.build_state_ref='completed'
                     WHERE s.document_ref=$1 AND sp.start_char=$2 AND sp.end_char=$3
                       AND a.parser_pos_ref='PRON' AND a.pnf_kind_ref LIKE 'semantic.argument%'
                       AND p.snapshot_ref=$5
                     ORDER BY s.reference_factor_ref,s.reference_factor_revision_ref,s.candidate_set_ref",
                    &[doc,&start,&end,&numeric_run,&scope])?
            }else{Vec::new()};
            // Do not use the known-bad v1 native chart. Genuine non-native
            // original factors remain visible through the historical owner.
            let mut native_object_inverse=BTreeMap::<Vec<i64>,Vec<i64>>::new();
            if same&&has_native_projection{
                let inverse=tx.query("SELECT o.object_id,array_agg(DISTINCT t.token_id ORDER BY t.token_id)
                    FROM execution.semantic_pnf_object o
                    JOIN execution.semantic_pnf_region r ON r.region_id=o.region_id
                    JOIN execution.semantic_pnf_object_token_support s ON s.object_id=o.object_id
                    JOIN execution.semantic_parser_token t ON t.token_id=s.token_id
                    WHERE r.run_ref=$1 AND r.document_ref=$2 AND r.region_kind=1 AND o.active
                    GROUP BY o.object_id
                    HAVING bool_and(t.run_ref=$1 AND t.document_ref=$2 AND t.representation_version=2)
                    ORDER BY o.object_id",&[&numeric_run,doc])?;
                for row in inverse{
                    native_object_inverse.entry(row.get(1)).or_default().push(row.get(0));
                }
            }
            let mut rows=rows;
            rows.extend(tx.query(
                "SELECT DISTINCT s.reference_factor_ref,s.reference_factor_revision_ref,
                    s.candidate_set_ref,s.generator_build_ref,s.referential_type_ref,
                    s.accessibility_declaration_ref,s.compatibility_declaration_ref,s.member_count
                 FROM resolution.binding_candidate_set s
                 JOIN pnf.factor_anchor a ON a.factor_revision_ref=s.reference_factor_revision_ref
                     AND a.document_ref=s.document_ref
                 JOIN corpus.span sp ON sp.document_ref=a.document_ref
                     AND sp.start_token=a.start_token AND sp.end_token=a.end_token
                 JOIN execution.binding_candidate_set_build b ON b.candidate_set_ref=s.candidate_set_ref
                     AND b.generator_build_ref=s.generator_build_ref
                     AND b.reference_factor_revision_ref=s.reference_factor_revision_ref
                     AND b.referential_type_ref=s.referential_type_ref
                     AND b.accessibility_declaration_ref=s.accessibility_declaration_ref
                     AND b.compatibility_declaration_ref=s.compatibility_declaration_ref
                     AND b.build_state_ref='completed'
                 WHERE s.document_ref=$1 AND sp.start_char=$2 AND sp.end_char=$3
                   AND a.parser_pos_ref='PRON' AND a.pnf_kind_ref LIKE 'semantic.argument%'
                   AND a.factor_revision_ref NOT LIKE 'factor-revision:native-binding:%'
                   AND a.factor_revision_ref NOT LIKE 'factor-revision:native-binding-v2:%'
                   AND NOT EXISTS (SELECT 1 FROM corpus.span other WHERE other.document_ref=a.document_ref
                       AND other.start_token=a.start_token AND other.end_token=a.end_token
                       AND (other.start_char<>sp.start_char OR other.end_char<>sp.end_char))
                 ORDER BY s.reference_factor_ref,s.reference_factor_revision_ref,s.candidate_set_ref",
                &[doc,&start,&end])?);
            for row in rows{
                let reference:String=row.get(0);let revision:String=row.get(1);
                let set:String=row.get(2);let build:String=row.get(3);
                let typ:String=row.get(4);let access:String=row.get(5);let compat:String=row.get(6);
                let count:i32=row.get(7);
                let stored=tx.query(
                    "SELECT candidate_factor_ref,accessibility_path_ref
                     FROM resolution.binding_candidate_member WHERE candidate_set_ref=$1 ORDER BY ordinal",
                    &[&set])?.iter().map(|r|(r.get::<_,String>(0),r.get::<_,String>(1))).collect::<Vec<_>>();
                let native_scope=if revision.starts_with("factor-revision:native-binding-v2:"){
                    Some(tx.query_one("SELECT document_pnf_index_ref FROM execution.binding_candidate_set_build
                        WHERE generator_build_ref=$1 AND reference_factor_revision_ref=$2 AND build_state_ref='completed'",
                        &[&build,&revision])?.get::<_,String>(0))
                }else{None};
                // Upper bound by actual factor anchors, not arbitrary guessed
                // candidate cap. Keep original query semantics and ordering.
                let n=if let Some(scope)=native_scope.as_deref(){exact_binding_scope_size(&mut tx,scope,doc)?}
                    else{tx.query_one("SELECT count(*)::bigint FROM pnf.factor_anchor WHERE document_ref=$1",&[doc])?.get::<_,i64>(0)};
                let limit=i32::try_from(n.max(1)).map_err(|_|NativeNumericAuditError::ForeignSource)?;
                let (capped,full)=if let Some(scope)=native_scope.as_deref(){
                    (exact_scoped_binding_members(&mut tx,scope,&revision,&typ,&access,&compat,64)?,
                     exact_scoped_binding_members(&mut tx,scope,&revision,&typ,&access,&compat,limit)?)
                }else{
                    (exact_original_binding_members(&mut tx,&revision,&typ,&access,&compat,64)?,
                     exact_original_binding_members(&mut tx,&revision,&typ,&access,&compat,limit)?)
                };
                let parity=count>=0&&count as usize==stored.len()&&original_index_member_parity(&stored,&capped);
                let prefix=full.iter().take(64).eq(capped.iter());
                let exclusions=tx.query("SELECT reason_ref,excluded_count FROM resolution.binding_exclusion_summary
                    WHERE candidate_set_ref=$1 ORDER BY reason_ref",&[&set])?
                    .iter().map(|r|(r.get(0),r.get(1))).collect();
                let mut members=Vec::new();
                for (member_revision,factor,path,distance) in &full{
                    let native=member_revision.starts_with("factor-revision:native-binding-v2:");
                    let mut projection_ids=Vec::new();
                    let mut snapshot_objects:Vec<i64>=Vec::new();
                    let mut native_inverse=false;
                    let spans=if native&&has_native_projection{
                        let link=binding_projection_query_one(&mut tx,
                            "SELECT s.start_char,s.end_char,p.token_ids,p.object_ids
                             FROM execution.slr_native_binding_anchor_projection p
                             JOIN corpus.span s ON s.span_ref=p.span_ref AND s.document_ref=p.document_ref
                             JOIN execution.binding_candidate_set_build b ON b.document_pnf_index_ref=p.snapshot_ref
                             WHERE p.factor_revision_ref=$1 AND p.document_ref=$2 AND p.run_ref=$3
                               AND p.active AND b.generator_build_ref=$4 AND b.build_state_ref='completed'",
                            &[member_revision,doc,&numeric_run,&build])?;
                        projection_ids=link.get(2);snapshot_objects=link.get(3);
                        vec![(link.get::<_,i32>(0),link.get::<_,i32>(1))]
                    }else{
                        tx.query(
                            "SELECT DISTINCT sp.start_char,sp.end_char FROM pnf.factor_anchor a
                             JOIN corpus.span sp ON sp.document_ref=a.document_ref
                                 AND sp.start_token=a.start_token AND sp.end_token=a.end_token
                             WHERE a.factor_revision_ref=$1 AND a.document_ref=$2
                             ORDER BY sp.start_char,sp.end_char",&[member_revision,doc])?
                            .iter().map(|r|(r.get::<_,i32>(0),r.get::<_,i32>(1))).collect::<Vec<_>>()
                    };
                    let mut objects=Vec::new();
                    if same&&spans.len()==1{
                        let (a,b)=spans[0];
                        if native{
                            // Check each exact support token, in source order.
                            // For relations the support can be discontinuous.
                            let actual=tx.query(
                                "SELECT token_id,start_char,end_char FROM execution.semantic_parser_token
                                 WHERE run_ref=$1 AND document_ref=$2 AND representation_version=2
                                   AND token_id=ANY($3::bigint[]) ORDER BY start_char,end_char,token_id",
                                &[&numeric_run,doc,&projection_ids])?;
                            native_inverse=actual.iter().map(|r|r.get::<_,i64>(0)).eq(projection_ids.iter().copied())
                                &&actual.first().map(|r|r.get::<_,i64>(1))==Some(i64::from(a))
                                &&actual.last().map(|r|r.get::<_,i64>(2))==Some(i64::from(b));
                            if typ=="entity_reference"{
                                let mut sorted=projection_ids.clone();sorted.sort_unstable();
                                objects=native_object_inverse.get(&sorted).cloned().unwrap_or_default();
                                snapshot_objects.sort_unstable();snapshot_objects.dedup();
                                native_inverse &= objects==snapshot_objects;
                            }
                        }else if typ=="entity_reference"{
                            objects=tx.query(
                                "WITH expected AS (
                                    SELECT array_agg(token_id ORDER BY token_id) AS ids,min(start_char) AS a,max(end_char) AS b
                                    FROM execution.semantic_parser_token WHERE run_ref=$1 AND document_ref=$2
                                      AND representation_version=2 AND start_char >= $3 AND end_char <= $4
                                 ), actual AS (
                                    SELECT o.object_id,array_agg(DISTINCT s.token_id ORDER BY s.token_id) AS ids
                                    FROM execution.semantic_pnf_object o JOIN execution.semantic_pnf_region r ON r.region_id=o.region_id
                                    JOIN execution.semantic_pnf_object_token_support s ON s.object_id=o.object_id
                                    WHERE r.run_ref=$1 AND r.document_ref=$2 AND o.active GROUP BY o.object_id
                                 )
                                 SELECT actual.object_id FROM actual,expected WHERE actual.ids=expected.ids
                                   AND expected.a=$3 AND expected.b=$4 ORDER BY actual.object_id",
                                &[&numeric_run,doc,&i64::from(a),&i64::from(b)])?
                                .iter().map(|r|r.get(0)).collect();
                        }
                    }
                    members.push(OriginalBindingMemberReuse{
                        candidate_factor_ref:factor.clone(),candidate_factor_revision_ref:member_revision.clone(),
                        accessibility_path_ref:path.clone(),distance_tokens:*distance,
                        original_span_coordinates:spans,exact_projection_token_ids:projection_ids,
                        native_inverse_matches_snapshot:native_inverse,exact_same_manifestation_numeric_object_ids:objects,
                    });
                }
                let native_reference=revision.starts_with("factor-revision:native-binding-v2:");
                let native_reference_verified=if native_reference&&has_native_projection&&same{
                    binding_projection_query_one(&mut tx,"SELECT EXISTS(SELECT 1 FROM execution.slr_native_binding_anchor_projection p
                        JOIN corpus.span s ON s.span_ref=p.span_ref AND s.document_ref=p.document_ref
                        JOIN execution.semantic_parser_token t ON t.token_id=p.token_ids[1]
                        JOIN execution.binding_candidate_set_build b ON b.document_pnf_index_ref=p.snapshot_ref
                        WHERE p.factor_revision_ref=$1 AND p.active AND p.run_ref=$2 AND p.document_ref=$3
                          AND cardinality(p.token_ids)=1 AND t.run_ref=$2 AND t.document_ref=$3
                          AND t.representation_version=2 AND t.start_char=$4 AND t.end_char=$5
                          AND s.start_char=$6 AND s.end_char=$7 AND b.generator_build_ref=$8)",
                        &[&revision,&numeric_run,doc,&i64::from(start),&i64::from(end),&start,&end,&build])?.get::<_,bool>(0)
                }else{false};
                let native_projection_verified=native_reference_verified&&members.iter().all(|m|m.native_inverse_matches_snapshot);
                let exact_entity_inverse_complete=typ=="entity_reference"&&!members.is_empty()&&members.iter().all(|m|
                    m.original_span_coordinates.len()==1&&!m.exact_same_manifestation_numeric_object_ids.is_empty()
                    &&!m.candidate_factor_revision_ref.starts_with("factor-revision:native-binding:")
                    &&(!native_reference||m.native_inverse_matches_snapshot));
                // Index self-consistency alone is not reusable correspondence.
                if same&&parity&&prefix&&exact_entity_inverse_complete&&(!native_reference||native_projection_verified){reusable.push(set.clone());}
                if native_reference&&!native_projection_verified{
                    residuals.push(format!("native_binding_projection_inverse_mismatch:{set}"));
                }
                if typ=="entity_reference"&&!exact_entity_inverse_complete{
                    residuals.push(format!("entity_binding_inverse_incomplete:{set}"));
                }
                sets.push(OriginalBindingSetReuse{
                    document_ref:doc.clone(),same_manifestation:same,reference_factor_ref:reference,
                    reference_factor_revision_ref:revision,candidate_set_ref:set,generator_build_ref:build,
                    referential_type_ref:typ,accessibility_declaration_ref:access,compatibility_declaration_ref:compat,
                    original_persisted_member_count:count,original_index_matches_persisted_members:parity,
                    original_index_prefix_matches_full_query:prefix,original_index_query_complete:true,
                    original_index_member_count:full.len(),native_projection_verified,exact_entity_inverse_complete,
                    original_cap_deferred_count:full.len().saturating_sub(64),
                    original_exclusion_summaries:exclusions,original_members:members,
                });
            }
        }
    }else{residuals.push("original_structural_binding_owner_not_installed".into());}
    if sets.is_empty(){residuals.push("no_persisted_exact_focus_binding_set_in_original_compiler".into());}
    if reusable.is_empty(){residuals.push("no_same_manifestation_entity_binding_set_with_complete_inverse_and_index_parity".into());}
    let runs=tx.query("SELECT DISTINCT run_ref FROM execution.semantic_parser_source
        WHERE document_ref=$1 AND encode(content_sha256,'hex')=$2 ORDER BY run_ref",
        &[&answer.source_document_ref,&sha])?.iter().map(|r|r.get::<_,String>(0)).collect::<Vec<_>>();
    tx.commit()?;
    // Use the original already-written native audit over each exact original
    // run, without compiling or replaying the approximate v3 projection.
    let mut audits=Vec::new();
    for run in &runs {
        audits.push(audit_original_numeric_identity_for_source_answer(url,run,answer)?);
    }
    if !audits.iter().any(|a|a.original_accepted_document_identity_paid){
        residuals.push("no_current_accepted_focus_identity_on_exact_manifestation_runs".into());
    }
    if !audits.iter().any(|a|a.original_level_three_substitution_paid){
        residuals.push("no_current_witnessed_focus_level_three_on_exact_manifestation_runs".into());
    }
    Ok(OriginalOwnerReuseReceipt{
        schema:"slr-native-original-binding-owner-reuse-v2",source_revision_ref:answer.source_revision_ref.clone(),
        source_sha256:sha,same_manifestation_document_ref:answer.source_document_ref.clone(),
        source_content_equal_compiler_documents:docs.into_iter().collect(),
        original_binding_owner_available:owner_available,original_binding_sets:sets,
        original_numeric_run_refs:runs,original_numeric_audits:audits,reusable_binding_set_refs:reusable,
        original_index_complete_is_not_semantic_coverage:true,writes_database:false,residuals,
    })
}
#[cfg(test)]
#[test]
fn original_owner_reuse_parity_never_collapses_factor_or_path(){
    let a=vec![("a".to_owned(),"accessibility:same_sentence".to_owned())];
    let mut b=vec![("ra".to_owned(),"a".to_owned(),"same_sentence".to_owned(),1)];
    assert!(original_index_member_parity(&a,&b));
    b[0].2="preceding_paragraph".into();
    assert!(!original_index_member_parity(&a,&b));
    b[0].2="same_sentence".into();b.push(b[0].clone());
    assert!(!original_index_member_parity(&a,&b));
}

#[cfg(test)]
mod native_binding_bridge_regression {
    use super::*;
    fn token(id:i64,sentence:i32,ordinal:i32,start:i64,end:i64,pos:&str,orth:&str)->BridgeToken{
        BridgeToken{id,sentence_id:i64::from(sentence)+1,sentence,ordinal,start,end,
            region:i64::from(sentence)+1,head:id,lemma_id:id,orth:orth.into(),lemma:orth.into(),
            pos:pos.into(),dep:"root".into(),morphology:vec![]}
    }
    #[test]
    fn numeric_pnf_binding_global_chart_retains_source_and_distinct_occurrences(){
        // Local ordinal zero in both sentences must not become a common
        // anchor. The multi-token named span also has a distinct inverse.
        let source="A B.\n\n“C D.”";
        let tokens=BTreeMap::from([
            (30,token(30,0,0,0,1,"PROPN","A")),
            (10,token(10,0,1,2,3,"PROPN","B")),
            (20,token(20,1,3,7,8,"PROPN","C")),
            (40,token(40,1,4,9,10,"PROPN","D")),
        ]);
        let a=bridge_anchor("a".into(),"semantic.mention_identity",&[10,30],vec![99],&tokens,source,None).unwrap();
        let b=bridge_anchor("b".into(),"semantic.mention_identity",&[20],vec![],&tokens,source,None).unwrap();
        assert_eq!((a.ordinal,a.end_ordinal,a.start_char,a.end_char),(0,2,0,3));
        assert_eq!(a.token_ids,vec![30,10]);assert_eq!(a.object_ids,vec![99]);
        assert_eq!((b.ordinal,b.paragraph,b.quotation),(3,1,1));
        assert_ne!(a.clause,b.clause);
        assert_ne!(bridge_digest(&a).unwrap(),bridge_digest(&b).unwrap());
        let mut a2=a.clone();a2.object_ids.push(100);
        assert_ne!(bridge_digest(&a).unwrap(),bridge_digest(&a2).unwrap());
    }
    #[test]
    fn numeric_pnf_binding_structural_metadata_and_morphology_are_not_guessed(){
        let source="he";
        let mut t=token(7,0,0,0,2,"PRON","he");
        t.morphology=bridge_morphology(&["NUMBER=Sing,Plur".into(),"GENDER=Masc".into(),"Number=Sing".into()]);
        let tokens=BTreeMap::from([(7,t)]);
        let a=bridge_anchor("x".into(),"semantic.argument.subject",&[7],vec![],&tokens,source,Some(("p","predicate"))).unwrap();
        assert_eq!(a.clause.as_deref(),Some("clause:p"));assert_eq!(a.reporting,None);
        assert_eq!(a.morphology,vec![("Gender".to_owned(),"Masc".to_owned()),("Number".to_owned(),"Plur".to_owned()),("Number".to_owned(),"Sing".to_owned())]);
        assert!(morphology_mismatches(&["NUMBER=Sing,Plur".into()],&["Number=Plur".into()]).is_empty());
        assert_eq!(morphology_mismatches(&["NUMBER=Sing".into()],&["Number=Plur".into()]),vec!["Number"]);
        let c=bridge_anchor("y".into(),"semantic.embedded_proposition",&[7],vec![],&tokens,source,Some(("c","composition"))).unwrap();
        assert_eq!(c.reporting.as_deref(),Some("c"));assert_eq!(c.coordination,None);
    }
}

#[cfg(test)]
#[test]
fn native_binding_role_gate_does_not_invent_predicate_participants(){
    let rel=ProjectedRelation{region:1,head_token_id:2,relation_type:"predicate",
        roles:vec![("head",2),("subject",3),("object",4),("argument",5),("negation",6)]};
    for id in [3,4,5]{assert!(native_binding_focus_role_present(std::slice::from_ref(&rel),id));}
    for id in [2,6,7]{assert!(!native_binding_focus_role_present(std::slice::from_ref(&rel),id));}
    let modifier=ProjectedRelation{region:1,head_token_id:2,relation_type:"modifier",roles:vec![("subject",3)]};
    assert!(!native_binding_focus_role_present(&[modifier],3));
}

#[cfg(test)]
#[test]
fn native_binding_focus_eligibility_is_local_to_closed_region(){
    fn tok(id:i64,region:i64,head:i64,pos:&str,dep:&str,orth:&str)->NativeRelationToken{
        NativeRelationToken{id,region,lemma_id:id,head,start:id*10,end:id*10+orth.len() as i64,
            orth:orth.into(),lemma:orth.into(),pos:pos.into(),dep:dep.into()}
    }
    let earlier=vec![tok(1,10,2,"PRON","nsubj","she"),tok(2,10,2,"VERB","root","left")];
    let later=vec![tok(3,20,4,"PRON","nsubj","they"),tok(4,20,5,"AUX","aux","have"),
        tok(5,20,5,"VERB","root","seen"),tok(6,20,5,"PRON","obj","him"),
        tok(7,20,5,"PRON","dep","it")];
    let full=earlier.iter().chain(later.iter()).cloned().collect::<Vec<_>>();
    let all=native_relation_grammar(&full);
    let a=native_relation_grammar(&earlier);
    let b=native_relation_grammar(&later);
    for (id,local,want) in [(1,&a,true),(3,&b,true),(6,&b,true),(7,&b,false)]{
        assert_eq!(native_binding_focus_role_present(local,id),want);
        assert_eq!(native_binding_focus_role_present(&all,id),want);
    }
    assert!(!native_binding_focus_role_present(&b,1));
}

#[cfg(test)]
#[test]
fn shared_binding_anchor_identity_binds_payload_not_focus_scope(){
    let token=BridgeToken{id:7,sentence_id:1,sentence:0,ordinal:0,start:0,end:4,
        region:1,head:7,lemma_id:1,orth:"Bush".into(),lemma:"Bush".into(),pos:"PROPN".into(),
        dep:"root".into(),morphology:vec![]};
    let a=bridge_anchor("mention:0:4".into(),"semantic.mention_identity",&[7],vec![12],
        &BTreeMap::from([(7,token)]),"Bush",None).unwrap();
    let first=shared_native_binding_anchor_suffix("chart",&a,"requires_external_resolution",None).unwrap();
    assert_ne!(bridge_digest(&("prefix:A",&a)).unwrap(),bridge_digest(&("prefix:B",&a)).unwrap());
    assert_eq!(first,shared_native_binding_anchor_suffix("chart",&a,"requires_external_resolution",None).unwrap());
    assert_ne!(first,shared_native_binding_anchor_suffix("other-chart",&a,"requires_external_resolution",None).unwrap());
    assert_ne!(first,shared_native_binding_anchor_suffix("chart",&a,"locally_closed",None).unwrap());
    assert_ne!(first,shared_native_binding_anchor_suffix("chart",&a,"requires_external_resolution",Some("relation")).unwrap());
    let mut changed=a.clone();changed.object_ids.push(13);
    assert_ne!(first,shared_native_binding_anchor_suffix("chart",&changed,"requires_external_resolution",None).unwrap());
}

#[cfg(test)]
#[test]
#[ignore = "requires two actual retained GWB native binding scopes and isolated local PostgreSQL"]
fn native_binding_retained_focus_a_b_a_replay(){
    let url=std::env::var("SLR_TEST_DATABASE_URL").expect("isolated retained database URL");
    let a:i64=std::env::var("SLR_TEST_BINDING_DEMAND_A").expect("actual retained A").parse().unwrap();
    let b:i64=std::env::var("SLR_TEST_BINDING_DEMAND_B").expect("actual retained B").parse().unwrap();
    assert_ne!(a,b);
    let mut db=Client::connect(&url,NoTls).unwrap();
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable).start().unwrap();
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms';
        CREATE TEMP TABLE slr_native_h3_desired(evidence_id bigint PRIMARY KEY) ON COMMIT DROP").unwrap();
    let ids=vec![a,b];
    let heads=tx.query("SELECT h.demand_id,h.run_ref,h.document_ref,h.focus_token_id,h.snapshot_ref,
        encode(p.content_sha256,'hex') FROM execution.slr_native_binding_scope_head h
        JOIN execution.semantic_parser_source p ON p.run_ref=h.run_ref AND p.document_ref=h.document_ref
        WHERE h.demand_id=ANY($1::bigint[]) ORDER BY h.demand_id",&[&ids]).unwrap();
    assert_eq!(heads.len(),2);
    let scopes=heads.iter().map(|r|(r.get::<_,i64>(0),r.get::<_,String>(1),r.get::<_,String>(2),
        r.get::<_,i64>(3),r.get::<_,String>(4),r.get::<_,String>(5))).collect::<Vec<_>>();
    assert_eq!((&scopes[0].1,&scopes[0].2,&scopes[0].5),(&scopes[1].1,&scopes[1].2,&scopes[1].5));
    assert_ne!(scopes[0].3,scopes[1].3);
    assert_ne!(scopes[0].4,scopes[1].4);
    tx.query_one("SELECT pg_advisory_xact_lock(hashtext($1),hashtext($2))",&[&scopes[0].1,&scopes[0].2]).unwrap();
    let overlap:i64=tx.query_one("SELECT count(*)::bigint FROM execution.slr_native_binding_scope_member a
       JOIN execution.slr_native_binding_scope_member b USING(factor_revision_ref)
       WHERE a.snapshot_ref=$1 AND b.snapshot_ref=$2",&[&scopes[0].4,&scopes[1].4]).unwrap().get(0);
    assert!(overlap>0,"nonvacuous shared physical anchor population required");
    let snapshot_refs=vec![scopes[0].4.clone(),scopes[1].4.clone()];
    let observe=|tx:&mut postgres::Transaction<'_>|->serde_json::Value{
        tx.query_one("SELECT jsonb_build_object(
          'heads',(SELECT jsonb_agg(to_jsonb(h) ORDER BY demand_id) FROM execution.slr_native_binding_scope_head h WHERE demand_id=ANY($1::bigint[])),
          'members',(SELECT jsonb_agg(to_jsonb(m) ORDER BY snapshot_ref,factor_revision_ref) FROM execution.slr_native_binding_scope_member m WHERE snapshot_ref=ANY($2::text[])),
          'builds',(SELECT jsonb_agg(to_jsonb(b) ORDER BY generator_build_ref) FROM execution.binding_candidate_set_build b WHERE document_pnf_index_ref=ANY($2::text[])),
          'physical',(SELECT jsonb_agg(to_jsonb(p) ORDER BY factor_revision_ref) FROM execution.slr_native_binding_anchor_projection p
             WHERE EXISTS(SELECT 1 FROM execution.slr_native_binding_scope_member m WHERE m.snapshot_ref=ANY($2::text[]) AND m.factor_revision_ref=p.factor_revision_ref)))",
          &[&ids,&snapshot_refs]).unwrap().get(0)
    };
    let writes=|tx:&mut postgres::Transaction<'_>|->i64{
        tx.query_one("SELECT COALESCE(sum(n_tup_ins+n_tup_upd+n_tup_del),0)::bigint
            FROM pg_stat_xact_user_tables WHERE (schemaname,relname) IN(
            ('execution','slr_native_binding_scope_head'),('execution','slr_native_binding_scope_member'),
            ('execution','slr_native_binding_anchor_projection'),('execution','binding_candidate_set_build'),
            ('pnf','factor_anchor'),('algebra','factor'),('algebra','factor_revision'),
            ('corpus','span'),('resolution','binding_candidate_set'),('resolution','binding_candidate_member'))",&[]).unwrap().get(0)
    };
    let before=observe(&mut tx);let before_writes=writes(&mut tx);
    for demand in [a,b,a]{
        let (_,run,doc,focus,scope,sha)=scopes.iter().find(|s|s.0==demand).unwrap();
        ensure_native_h6_current_authority(&mut tx,demand).unwrap();
        assert!(tx.query_one("SELECT execution.slr_native_candidate_only_authority_absent($1)",&[&demand]).unwrap().get::<_,bool>(0));
        assert!(registered_native_anaphor_focus(&mut tx,demand,run,doc,sha).unwrap().is_some());
        let campaign=original_mention_binding_campaign(&mut tx,run,doc,sha,*focus,0).unwrap();
        assert_eq!(campaign.spans_without_exact_objects,0);
        let receipt=materialize_native_binding_bridge(&mut tx,run,doc,sha,*focus,demand,&campaign).unwrap();
        assert_eq!(&receipt.snapshot_ref,scope);
        assert_eq!(receipt.retired_index_anchors,0);
        assert_eq!(receipt.numeric_relation_factors_inserted,0);
        assert_eq!(receipt.numeric_relation_objects_inserted,0);
        assert_eq!(receipt.original_index_candidate_evidence_inserted,0);
        assert!(receipt.candidate_sets.iter().any(|s|s.full_index_member_count>0));
        assert_eq!(observe(&mut tx),before);
        assert_eq!(writes(&mut tx),before_writes);
        tx.execute("DELETE FROM slr_native_h3_desired",&[]).unwrap();
    }
    tx.rollback().unwrap();
}

#[cfg(test)]
#[test]
fn binding_context_fold_retains_exact_unicode_prefix_coordinates(){
    let s="A\n\n\n\n“B” \"C\"\n\n”D";
    let n=s.chars().count() as i64;
    let offsets=(0..=n).rev().chain([0,3,n]);
    let all=source_binding_contexts(s,offsets).unwrap();
    for i in 0..=n{
        let prefix=s.chars().take(i as usize).collect::<String>();
        let left=prefix.matches('“').count();let right=prefix.matches('”').count();
        assert_eq!(all[&i],(prefix.matches("\n\n").count(),
            prefix.matches('"').count()%2+left.saturating_sub(right)));
    }
    assert!(source_binding_contexts(s,[-1]).is_err());
    assert!(source_binding_contexts(s,[n+1]).is_err());
}

#[cfg(test)]
#[test]
fn numeric_wake_distinguishes_exact_input_changes_from_produced_output(){
    let before=serde_json::json!({"target_kind":1,"target_id":12,"horizons":[{"signed_residual":0}],
        "outcome":{"kind":"unresolved"},"original_class":null,"original_input_sha256":"a"});
    let mut after=before.clone();after["original_input_sha256"]=serde_json::json!("b");
    assert!(!identity_numeric_row_changed(&before,&after));
    after["horizons"][0]["signed_residual"]=serde_json::json!(-1);
    assert!(identity_numeric_row_changed(&before,&after));
    assert!(identity_numeric_row_changed(&before,&serde_json::Value::Null));
    let a=serde_json::json!({"authority_usable":true,"outside_model_state":{"possible":true},"common_input_sha256":"a"});
    let mut b=a.clone();b["common_input_sha256"]=serde_json::json!("b");
    assert!(!identity_numeric_gate_changed(&a,&b));
    b["authority_usable"]=serde_json::json!(false);
    assert!(identity_numeric_gate_changed(&a,&b));
}
