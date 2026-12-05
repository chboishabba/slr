//! Empirical-source bridges into the relational interlingua.
//!
//! Acceptance observations are reconstructed from durable parser/native
//! products. Callers may choose an already-persisted predicate/statement and
//! supply consumer context, but may not author role/filler structure in the
//! acceptance packet.

use thiserror::Error;
use postgres::{Client,GenericClient,NoTls};
use serde::Serialize;
use sha2::{Digest,Sha256};
use std::collections::{BTreeMap,BTreeSet};

use crate::{
    load_candidate_pnf_batch, load_source_statement,
    observation_from_candidate_pnf, observation_from_native_wikidata, CandidatePnfBatch,
    CandidatePnfRole, DatabaseConfig, ObservationContext, RelationalComparisonError,
    RelationalObservation, RelationalSourceFamily, ParserTokenRecord, RoleBinding,
    Polarity, PersistedCandidatePnfBatch, PersistedSourceStatement,
    ExactSourceSpan, audit_candidate_pnf_evidence,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistedRelationalObservationRequest {
    pub batch_ref: String,
    pub selected_predicate_candidate_ref: String,
    pub observation_ref: String,
    pub source_family: RelationalSourceFamily,
    pub context: ObservationContext,
    pub provenance_refs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistedWikidataObservationRequest {
    pub diagnostic_ref: String,
    pub native_statement_ref: String,
    pub observation_ref: String,
    pub context: ObservationContext,
    pub provenance_refs: Vec<String>,
}

#[derive(Debug, Error)]
pub enum PersistedRelationalObservationError {
    #[error(transparent)]
    CandidateStore(#[from] crate::CandidatePnfStoreError),
    #[error(transparent)]
    StatementStore(#[from] crate::StatementTraceStoreError),
    #[error(transparent)]
    OntologyStore(#[from] crate::OntologyReviewError),
    #[error(transparent)]
    Relational(#[from] RelationalComparisonError),
    #[error("persisted candidate batch does not exist")]
    MissingBatch,
    #[error("persisted candidate batch owner statement does not exist")]
    MissingStatement,
    #[error("persisted candidate batch and source statement disagree on exact span")]
    WrongSpanOwner,
    #[error("persisted candidate/native source crossed candidate/non-promotion boundary")]
    PromotionBoundary,
    #[error("selected predicate is not a persisted predicate candidate in this batch")]
    MissingPredicate,
    #[error("selected native Wikidata statement is absent from the persisted diagnostic packet")]
    MissingNativeStatement,
    #[error("persisted native Wikidata diagnostic does not exist")]
    MissingDiagnostic,
    #[error("checked relational projection requires the original native DB parser receipt")]
    MissingNativeParserReceipt,
    #[error("original source bytes, parser product, or predicate dependency inverse disagree")]
    CheckedSourceMismatch,
    #[error(transparent)]
    Parser(#[from] crate::DbNativeParserError),
    #[error(transparent)]
    PnfEvidence(#[from] crate::CandidatePnfError),
    #[error(transparent)]
    GenericSource(#[from] crate::GenericSourceContentStoreError),
    #[error(transparent)]
    Encoding(#[from] serde_json::Error),
    #[error(transparent)] Pg(#[from] postgres::Error),
}

fn load_candidate_and_statement(
    config: &DatabaseConfig,
    batch_ref: &str,
) -> Result<(PersistedCandidatePnfBatch, PersistedSourceStatement), PersistedRelationalObservationError> {
    let batch = load_candidate_pnf_batch(config, batch_ref)?
        .ok_or(PersistedRelationalObservationError::MissingBatch)?;
    let statement = load_source_statement(config, &batch.statement_ref)?
        .ok_or(PersistedRelationalObservationError::MissingStatement)?;
    validate_candidate_and_statement(batch,statement)
}

fn validate_candidate_and_statement(batch:PersistedCandidatePnfBatch,statement:PersistedSourceStatement)
    ->Result<(PersistedCandidatePnfBatch,PersistedSourceStatement),PersistedRelationalObservationError>{
    if statement.exact_span_ref != batch.exact_span_ref {
        return Err(PersistedRelationalObservationError::WrongSpanOwner);
    }
    if !statement.candidate_only
        || statement.creates_semantic_authority
        || statement.applicability_promoted
        || statement.claim_truth_promoted
        || !batch.candidate_only
        || batch.semantic_admission_paid
        || batch.proposition_support_paid
        || batch.applicability_paid
        || batch.claim_truth_paid
    {
        return Err(PersistedRelationalObservationError::PromotionBoundary);
    }
    Ok((batch, statement))
}

pub fn relational_observation_from_persisted_pnf(
    config: &DatabaseConfig,
    request: &PersistedRelationalObservationRequest,
) -> Result<RelationalObservation, PersistedRelationalObservationError> {
    let (batch, statement) = load_candidate_and_statement(config, &request.batch_ref)?;
    if !batch.factors.iter().any(|factor| {
        factor.candidate_ref == request.selected_predicate_candidate_ref
            && factor.role == CandidatePnfRole::Predicate
            && factor.candidate_only
    }) {
        return Err(PersistedRelationalObservationError::MissingPredicate);
    }
    let reconstructed = CandidatePnfBatch {
        exact_span_ref: batch.exact_span_ref.clone(),
        candidates: batch.factors.clone(),
        proposition_support_paid: false,
        applicability_paid: false,
        claim_truth_paid: false,
    };
    let mut provenance = request.provenance_refs.clone();
    provenance.extend([request.batch_ref.clone(), batch.parser_receipt_ref.clone()]);
    provenance.sort();
    provenance.dedup();
    Ok(observation_from_candidate_pnf(
        &statement.source_revision_ref,
        request.source_family,
        &request.observation_ref,
        &batch.parser_receipt_ref,
        &request.selected_predicate_candidate_ref,
        &reconstructed,
        request.context.clone(),
        provenance,
    )?)
}

pub fn relational_observation_from_persisted_wikidata(
    config: &DatabaseConfig,
    request: &PersistedWikidataObservationRequest,
) -> Result<RelationalObservation, PersistedRelationalObservationError> {
    let mut client=Client::connect(config.database_url(),NoTls)?;
    let mut tx=client.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let observation=relational_observation_from_persisted_wikidata_on_client(&mut tx,request)?;
    tx.commit()?;
    Ok(observation)
}

pub(crate) fn relational_observation_from_persisted_wikidata_on_client(
    client:&mut impl GenericClient,request:&PersistedWikidataObservationRequest,
)->Result<RelationalObservation,PersistedRelationalObservationError>{
    let read = crate::wikidata_ontology_review::load_ontology_diagnostic_on_client(client,&request.diagnostic_ref)?
        .ok_or(PersistedRelationalObservationError::MissingDiagnostic)?;
    if read.creates_semantic_authority
        || read.grants_wikidata_edit_authority
        || !read.packet.candidate_only
        || read.packet.creates_semantic_authority
        || read.packet.claim_truth_promoted
        || read.packet.grants_wikidata_edit_authority
    {
        return Err(PersistedRelationalObservationError::PromotionBoundary);
    }
    let statement = read
        .packet
        .witnesses
        .iter()
        .flat_map(|w| w.native_statements.iter())
        .find(|s| s.statement_ref == request.native_statement_ref)
        .ok_or(PersistedRelationalObservationError::MissingNativeStatement)?;
    let mut provenance = request.provenance_refs.clone();
    provenance.extend([
        request.diagnostic_ref.clone(),
        read.packet.producer_receipt_ref.clone(),
        read.packet.source_snapshot_digest_ref.clone(),
        statement.statement_revision_ref.clone(),
    ]);
    provenance.sort();
    provenance.dedup();
    Ok(observation_from_native_wikidata(
        &read.packet.source_revision_ref,
        statement,
        &read.packet.producer_receipt_ref,
        provenance,
        request.context.clone(),
    )?)
}

// The legacy batch adapter remains replay-compatible. The checked path below
// is the production-facing native parser projection: one predicate occurrence
// owns only its direct original dependency children, never all sentence roles.
// Roles are syntactic coordinates (not asserted semantic actor/patient roles).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CheckedRelationalBatch {
    pub batch_ref: String,
    pub source_revision_ref: String,
    pub source_content_digest_ref: String,
    pub original_parser_run_ref: String,
    pub original_region_ref: String,
    pub original_compilation_key: String,
    pub original_token_count: usize,
    pub predicate_candidate_refs: Vec<String>,
    pub observations: Vec<RelationalObservation>,
    pub candidate_only: bool,
    pub semantic_coverage_paid: bool,
}

// The persisted M12 role is an original coordinate, not an exhaustive
// predicate inventory. Relative/clausal modifier verbs can be qualifiers
// in M12 and heads in the independently checked dependency projection.
// Preserve legacy predicate members and admit only the explicit extended
// syntactic heads from original parser evidence; never relabel the factor.
pub(crate) fn checked_predicate_head(token:&ParserTokenRecord,role:&CandidatePnfRole)->bool {
    *role==CandidatePnfRole::Predicate ||
        (matches!(token.pos.as_str(),"VERB"|"AUX") &&
         matches!(token.dependency_ref.as_str(),"ROOT"|"conj"|"ccomp"|"xcomp"|
             "advcl"|"acl"|"relcl"|"pcomp"|"acl:relcl"))
}

pub(crate) struct CheckedDependencyFibre<'a> {
    tokens: &'a [ParserTokenRecord],
    batch: &'a CandidatePnfBatch,
    index: BTreeMap<&'a str, usize>,
    children: BTreeMap<u32, Vec<usize>>,
    by_ordinal: BTreeMap<u32, usize>,
}

impl<'a> CheckedDependencyFibre<'a> {
    pub(crate) fn new(tokens: &'a [ParserTokenRecord], batch: &'a CandidatePnfBatch)
        -> Result<Self, PersistedRelationalObservationError>
    {
        if tokens.len() != batch.candidates.len() {
            return Err(PersistedRelationalObservationError::CheckedSourceMismatch);
        }
        let mut index = BTreeMap::new();
        let mut by_ordinal = BTreeMap::new();
        let mut children: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for (i, (token, factor)) in tokens.iter().zip(&batch.candidates).enumerate() {
            if token.start_char != factor.source_start_char
                || token.end_char != factor.source_end_char
                || token.surface != factor.surface || token.lemma != factor.lemma
                || token.dependency_ref != factor.dependency_ref
                || factor.role != crate::candidate_pnf::role_for(&token.pos, &token.dependency_ref)
                || !factor.candidate_only
                || index.insert(factor.candidate_ref.as_str(), i).is_some()
                || by_ordinal.insert(token.token_ordinal, i).is_some()
            {
                return Err(PersistedRelationalObservationError::CheckedSourceMismatch);
            }
            if let Some(head) = token.head_ordinal {
                if head != token.token_ordinal {
                    children.entry(head).or_default().push(i);
                }
            }
        }
        if children.keys().any(|id| !by_ordinal.contains_key(id)) {
            return Err(PersistedRelationalObservationError::CheckedSourceMismatch);
        }
        // Validate ancestor chains without confusing parser-root self heads
        // with cross-token cycles. No semantic interpretation is inferred.
        let mut finished = BTreeSet::new();
        for token in tokens {
            let mut path = BTreeSet::new();
            let mut current = token.token_ordinal;
            loop {
                if finished.contains(&current) { break; }
                if !path.insert(current) {
                    return Err(PersistedRelationalObservationError::CheckedSourceMismatch);
                }
                let t = &tokens[*by_ordinal.get(&current)
                    .ok_or(PersistedRelationalObservationError::CheckedSourceMismatch)?];
                match t.head_ordinal {
                    Some(head) if head != current => current = head,
                    _ => break,
                }
            }
            finished.extend(path);
        }
        Ok(Self { tokens, batch, index, children, by_ordinal })
    }

    pub(crate) fn project(&self, selected: &str)
        -> Result<(Vec<RoleBinding>, Vec<String>), PersistedRelationalObservationError>
    {
        let i = *self.index.get(selected)
            .ok_or(PersistedRelationalObservationError::MissingPredicate)?;
        if !checked_predicate_head(&self.tokens[i],&self.batch.candidates[i].role) {
            return Err(PersistedRelationalObservationError::MissingPredicate);
        }
        let predicate = &self.tokens[i];
        let mut metadata = vec![
            format!("syntax:predicate-ordinal:{}", predicate.token_ordinal),
            format!("syntax:predicate-span:{}:{}", predicate.start_char, predicate.end_char),
            format!("syntax:predicate-dependency:{}", predicate.dependency_ref),
        ];
        // Do not change existing predicate observation identities. A newly
        // recovered head retains its original stored coarse role explicitly.
        if self.batch.candidates[i].role != CandidatePnfRole::Predicate {
            metadata.push("syntax:predicate-projection:extended-head-v2".into());
            metadata.push(format!("syntax:original-coarse-role:{:?}",self.batch.candidates[i].role));
        }
        if let Some(head) = predicate.head_ordinal.filter(|h| *h != predicate.token_ordinal) {
            let parent = &self.batch.candidates[self.by_ordinal[&head]];
            metadata.push(format!("syntax:parent-factor:{}", parent.candidate_ref));
        }
        let mut positions = BTreeMap::<String,u32>::new();
        let mut roles = Vec::new();
        for &j in self.children.get(&predicate.token_ordinal).into_iter().flatten() {
            let token = &self.tokens[j];
            let factor = &self.batch.candidates[j];
            // The original dependency relation is retained even when the
            // coarse PNF role would classify both active/passive as Actor.
            let role_ref = format!("syntax:{}", token.dependency_ref);
            let occurrence = positions.entry(role_ref.clone()).or_default();
            roles.push(RoleBinding {
                role_ref,
                filler_candidate_ref: factor.candidate_ref.clone(),
                occurrence: *occurrence,
            });
            *occurrence += 1;
            if token.dependency_ref == "neg" {
                metadata.push(format!("syntax:literal-negation-factor:{}", factor.candidate_ref));
            }
        }
        Ok((roles, metadata))
    }
}

/// Reopen the original native source bytes, persisted PNF batch and its
/// checked parser product, then enumerate *every* predicate candidate.
/// Caller-provided context remains candidate context, not a reviewed licence.
/// Neither missing negation nor a syntax child is a truth/polarity proof.
pub fn relational_observations_from_checked_persisted_batch(
    config: &DatabaseConfig,
    batch_ref: &str,
    source_family: RelationalSourceFamily,
    context: &ObservationContext,
    provenance_refs: &[String],
) -> Result<CheckedRelationalBatch, PersistedRelationalObservationError> {
    let mut client=Client::connect(config.database_url(),NoTls)?;
    let mut tx=client.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let result=relational_observations_from_checked_batch_on_client(&mut tx,batch_ref,source_family,context,provenance_refs)?;
    tx.commit()?;
    Ok(result)
}

pub(crate) fn relational_observations_from_checked_batch_on_client(
    client:&mut impl GenericClient,batch_ref:&str,source_family:RelationalSourceFamily,
    context:&ObservationContext,provenance_refs:&[String],
)->Result<CheckedRelationalBatch,PersistedRelationalObservationError>{
    let batch=crate::candidate_pnf_store::load_candidate_pnf_batch_with_client(client,batch_ref)?
        .ok_or(PersistedRelationalObservationError::MissingBatch)?;
    let statement=crate::statement_trace_store::load_source_statement_with_client(client,&batch.statement_ref)?
        .ok_or(PersistedRelationalObservationError::MissingStatement)?;
    let (batch,statement)=validate_candidate_and_statement(batch,statement)?;
    let suffix = format!(":{}", batch.exact_span_ref);
    let run = batch.parser_receipt_ref.strip_prefix("db-parser:")
        .and_then(|s| s.strip_suffix(suffix.as_str()))
        .filter(|s| !s.is_empty())
        .ok_or(PersistedRelationalObservationError::MissingNativeParserReceipt)?;
    let evidence = crate::db_native_parser::load_parser_evidence_region_on_client(client, run, &batch.exact_span_ref)?;
    let (start_char, end_char) = evidence.span();
    if end_char<=start_char {return Err(PersistedRelationalObservationError::CheckedSourceMismatch);}
    let (source, text) = crate::generic_source_content_store::load_generic_text_source_on_client(client, &statement.source_revision_ref)?;
    let source_literal = text.chars().skip(start_char as usize)
        .take((end_char-start_char) as usize).collect::<String>();
    if source.document_ref != statement.document_ref
        || evidence.source_revision_ref() != statement.source_revision_ref.as_str()
        || source_literal != statement.literal_text
        || !evidence.matches_source_literal(&source_literal)
        || !evidence.matches_observation_coverage(&source_literal)
    {
        return Err(PersistedRelationalObservationError::CheckedSourceMismatch);
    }
    let pnf = CandidatePnfBatch {
        exact_span_ref: batch.exact_span_ref.clone(), candidates: batch.factors.clone(),
        proposition_support_paid:false, applicability_paid:false, claim_truth_paid:false,
    };
    let span = ExactSourceSpan { span_ref: batch.exact_span_ref.clone(), start_char, end_char };
    audit_candidate_pnf_evidence(&span, &statement.source_revision_ref, &pnf, &evidence)?;
    let fibre = CheckedDependencyFibre::new(evidence.tokens(), &pnf)?;
    let mut provenance = provenance_refs.to_vec();
    provenance.extend([batch_ref.to_owned(), batch.parser_receipt_ref.clone(),
        statement.statement_ref.clone(), source.acquisition_receipt_ref.clone(),
        source.content_digest_ref.clone()]);
    provenance.sort(); provenance.dedup();
    let predicate_candidate_refs = evidence.tokens().iter().zip(&pnf.candidates)
        .filter(|(t,f)| checked_predicate_head(t,&f.role))
        .map(|(_,f)| f.candidate_ref.clone()).collect::<Vec<_>>();
    let mut observations = Vec::with_capacity(predicate_candidate_refs.len());
    for predicate in &predicate_candidate_refs {
        let (role_bindings, mut native_metadata_refs) = fibre.project(predicate)?;
        native_metadata_refs.extend([
            format!("native-source-family:{}", source.source_family_ref),
            format!("native-source-provider:{}", source.provider_ref),
            format!("native-parser-compilation:{}", evidence.compilation_key()),
        ]);
        let mut observation = RelationalObservation {
            observation_ref: String::new(),
            source_revision_ref: statement.source_revision_ref.clone(), source_family,
            source_span_ref: batch.exact_span_ref.clone(),
            parser_or_producer_ref: batch.parser_receipt_ref.clone(),
            predicate_candidate_ref: predicate.clone(), role_bindings,
            role_type_hypotheses: vec![], context: context.clone(),
            candidate_type_refs:vec![], provenance_refs:provenance.clone(),
            native_metadata_refs, polarity:Polarity::Undetermined,
            candidate_only:true, creates_semantic_authority:false, claim_truth_promoted:false,
        };
        // A checked syntax observation must not collide with the legacy
        // whole-sentence role projection or a changed candidate context.
        observation.observation_ref = format!("checked-pnf-observation:sha256:{:x}",
            Sha256::digest(serde_json::to_vec(&observation)?));
        observations.push(observation);
    }
    Ok(CheckedRelationalBatch {
        batch_ref: batch_ref.into(), source_revision_ref:statement.source_revision_ref,
        source_content_digest_ref:source.content_digest_ref,
        original_parser_run_ref:run.into(), original_region_ref:batch.exact_span_ref.clone(),
        original_compilation_key:evidence.compilation_key().into(),
        original_token_count:evidence.tokens().len(), predicate_candidate_refs,
        observations, candidate_only:true, semantic_coverage_paid:false,
    })
}

pub fn relational_observation_from_checked_persisted_pnf(
    config: &DatabaseConfig,
    request: &PersistedRelationalObservationRequest,
) -> Result<RelationalObservation, PersistedRelationalObservationError> {
    let batch = relational_observations_from_checked_persisted_batch(config,
        &request.batch_ref, request.source_family, &request.context, &request.provenance_refs)?;
    batch.observations.into_iter()
        .find(|o| o.predicate_candidate_ref == request.selected_predicate_candidate_ref)
        .ok_or(PersistedRelationalObservationError::MissingPredicate)
}


/// Source-local query over checked predicate occurrences. The caller supplies
/// exact mention factors, not resolved person identifiers. Keep every predicate
/// in the answer (including unlinked ones): absence of a direct role is not
/// evidence that the person did not act.
pub fn recorded_action_inventory(batch: &CheckedRelationalBatch, mentions: &[String])
    -> serde_json::Value {
    let selected: BTreeSet<&str> = mentions.iter().map(String::as_str).collect();
    let rows: Vec<_> = batch.observations.iter().map(|o| {
        let matched: Vec<_> = o.role_bindings.iter().filter(|r|
            selected.contains(r.filler_candidate_ref.as_str())).collect();
        let active: Vec<_> = matched.iter().filter(|r|
            matches!(r.role_ref.as_str(), "syntax:nsubj" | "syntax:csubj")).collect();
        let passive: Vec<_> = matched.iter().filter(|r|
            matches!(r.role_ref.as_str(), "syntax:nsubjpass" | "syntax:nsubj:pass" |
                "syntax:csubjpass" | "syntax:csubj:pass")).collect();
        let embedded = o.native_metadata_refs.iter().any(|m|
            m.starts_with("syntax:parent-factor:"));
        let local_negation = o.native_metadata_refs.iter().any(|m|
            m.starts_with("syntax:literal-negation-factor:"));
        serde_json::json!({
            "original_observation": o,
            "matched_roles": matched,
            "active_subject_candidates": active,
            "passive_subject_candidates": passive,
            "embedded_predicate": embedded,
            "local_negation_recorded": local_negation,
            "actor_attribution_paid": false,
            "asserted_action_paid": false
        })
    }).collect();
    serde_json::json!({
        "schema": "slr.recorded-action-inventory.v1",
        "batch_ref": batch.batch_ref,
        "source_revision_ref": batch.source_revision_ref,
        "source_content_digest_ref": batch.source_content_digest_ref,
        "original_parser_run_ref": batch.original_parser_run_ref,
        "original_region_ref": batch.original_region_ref,
        "mention_factor_refs": selected,
        "predicate_count": rows.len(),
        "rows": rows,
        "all_live_semantic_readings_covered": false,
        "governed_identity_paid": false,
        "world_truth_paid": false
    })
}

/// Reopen a whole list of checked source regions in one snapshot. Reject
/// revision mixing and duplicate regions rather than silently merging charts.
/// This is an inventory of recorded syntax, not proof of article completeness.
pub fn read_recorded_article_actions(config: &DatabaseConfig, revision: &str,
    batches: &[String], mentions: &[String])
    -> Result<serde_json::Value, PersistedRelationalObservationError> {
    if revision.trim().is_empty() || batches.is_empty()
        || batches.iter().collect::<BTreeSet<_>>().len() != batches.len()
        || mentions.iter().any(|m| m.trim().is_empty()) {
        return Err(PersistedRelationalObservationError::CheckedSourceMismatch);
    }
    let mut client = Client::connect(config.database_url(), NoTls)?;
    let mut tx = client.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let (source,_)=crate::generic_source_content_store::load_generic_text_source_on_client(&mut tx,revision)?;
    let source_family=crate::workbench_projection::acceptance_control_store::relational_family_for_ingest(&source.source_family_ref);
    let mut regions = BTreeSet::new();
    let mut rows = Vec::new();
    let mut digest = None;
    for batch_ref in batches {
        let batch = relational_observations_from_checked_batch_on_client(&mut tx,
            batch_ref, source_family, &ObservationContext::default(), &[])?;
        if batch.source_revision_ref != revision || !regions.insert(batch.original_region_ref.clone())
            || digest.as_ref().is_some_and(|d| d != &batch.source_content_digest_ref) {
            return Err(PersistedRelationalObservationError::CheckedSourceMismatch);
        }
        digest = Some(batch.source_content_digest_ref.clone());
        rows.push(recorded_action_inventory(&batch, mentions));
    }
    tx.commit()?;
    Ok(serde_json::json!({
        "schema": "slr.recorded-article-actions.v1",
        "source_revision_ref": revision,
        "source_content_digest_ref": digest,
        "regions": rows,
        "article_region_coverage_paid": false,
        "source_family_verified": true,
        "native_source_family":source.source_family_ref,
        "semantic_coverage_paid": false,
        "world_truth_paid": false
    }))
}

/// Original factor and numeric atom occurrences meet on exact character
/// span and literal. Parser identities remain distinct; this is not a
/// semantic role alignment or a claim of equal parser products.
type SourceCoordinate = (u64,u64,String);

fn coordinate_meet(left:&[(SourceCoordinate,serde_json::Value)],
    right:&[(SourceCoordinate,serde_json::Value)]) -> Vec<serde_json::Value> {
    let mut groups:BTreeMap<&SourceCoordinate,(Vec<&serde_json::Value>,Vec<&serde_json::Value>)>=BTreeMap::new();
    for (key,row) in left {groups.entry(key).or_default().0.push(row);}
    for (key,row) in right {groups.entry(key).or_default().1.push(row);}
    groups.into_iter().map(|(key,(l,r))|{
        let status=match (l.len(),r.len()){
            (1,1)=>"unique_coordinate_match",
            (_,0)=>"checked_only",
            (0,_)=>"numeric_only",
            _=>"ambiguous_coordinate_match",
        };
        serde_json::json!({"span":[key.0,key.1],"literal":key.2,
            "checked":l,"numeric":r,"status":status,"semantic_alignment_paid":false})
    }).collect()
}

/// Both source owners are reopened, not accepted from caller JSON. The
/// numeric packet is immutable/content-addressed; the checked region read
/// is a separate snapshot. No common current-authority snapshot is claimed.
pub fn read_article_numeric_coordinate_meet(config:&DatabaseConfig,
    revision:&str,batches:&[String],run:&str,doc:&str,snapshot:&str,digest:&str)
    ->Result<serde_json::Value,PersistedRelationalObservationError>{
    use serde_json::{json,Value};
    let numeric_url=std::env::var("SENSIBLAW_DATABASE_URL")
        .unwrap_or_else(|_|config.database_url().to_owned());
    let numeric=crate::query_native_original_relations(&numeric_url,run,doc,snapshot,digest,"all")
        .map_err(|_|PersistedRelationalObservationError::CheckedSourceMismatch)?;
    let sha=numeric["source_sha256"].as_str().ok_or(PersistedRelationalObservationError::CheckedSourceMismatch)?;
    if numeric["source_revision_ref"]!=revision || doc!=format!("document:sha256:{sha}")
        || batches.is_empty() || batches.iter().collect::<BTreeSet<_>>().len()!=batches.len(){
        return Err(PersistedRelationalObservationError::CheckedSourceMismatch);
    }
    let expected_digest=format!("sha256:{sha}");
    let mut client=Client::connect(config.database_url(),NoTls)?;
    let mut tx=client.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let (source,_)=crate::generic_source_content_store::load_generic_text_source_on_client(&mut tx,revision)?;
    if source.document_ref!=doc||source.content_digest_ref!=expected_digest{
        return Err(PersistedRelationalObservationError::CheckedSourceMismatch);
    }
    let source_family=crate::workbench_projection::acceptance_control_store::relational_family_for_ingest(&source.source_family_ref);
    let mut left=Vec::new();
    let mut checked_batches=Vec::new();
    let mut regions=BTreeSet::new();
    for batch_ref in batches{
        let checked=relational_observations_from_checked_batch_on_client(&mut tx,batch_ref,
            source_family,&ObservationContext::default(),&[])?;
        if checked.source_revision_ref!=revision || checked.source_content_digest_ref!=expected_digest
            || numeric["parser_run_ref"]!=checked.original_parser_run_ref
            || !regions.insert(checked.original_region_ref.clone()){
            return Err(PersistedRelationalObservationError::CheckedSourceMismatch);
        }
        let batch=crate::candidate_pnf_store::load_candidate_pnf_batch_with_client(&mut tx,batch_ref)?
            .ok_or(PersistedRelationalObservationError::MissingBatch)?;
        for factor in &batch.factors{
            let key=(u64::from(factor.source_start_char),u64::from(factor.source_end_char),factor.surface.clone());
            if key.0>=key.1{return Err(PersistedRelationalObservationError::CheckedSourceMismatch);}
            left.push((key,json!({"batch_ref":batch_ref,"region_ref":checked.original_region_ref,
                "parser_run_ref":checked.original_parser_run_ref,"factor_ref":factor.candidate_ref,
                "dependency":factor.dependency_ref,"lemma":factor.lemma})));
        }
        checked_batches.push(checked);
    }
    tx.commit()?;
    let mut atoms:BTreeMap<i64,(SourceCoordinate,Value,Vec<Value>)>=BTreeMap::new();
    for row in numeric["answers"].as_array().ok_or(PersistedRelationalObservationError::CheckedSourceMismatch)?{
        for role in row["role_inverse"].as_array().ok_or(PersistedRelationalObservationError::CheckedSourceMismatch)?{
            if role["numeric_token_id"].is_null(){continue;}
            let token=role["numeric_token_id"].as_i64().ok_or(PersistedRelationalObservationError::CheckedSourceMismatch)?;
            let atom=&role["original_atom"];
            let start=atom["span"][0].as_u64().ok_or(PersistedRelationalObservationError::CheckedSourceMismatch)?;
            let end=atom["span"][1].as_u64().ok_or(PersistedRelationalObservationError::CheckedSourceMismatch)?;
            let literal=atom["text"].as_str().ok_or(PersistedRelationalObservationError::CheckedSourceMismatch)?;
            let key=(start,end,literal.to_owned());
            if token<=0||start>=end{return Err(PersistedRelationalObservationError::CheckedSourceMismatch);}
            let entry=atoms.entry(token).or_insert_with(||(key.clone(),atom.clone(),Vec::new()));
            if entry.0!=key||entry.1!=*atom{return Err(PersistedRelationalObservationError::CheckedSourceMismatch);}
            entry.2.push(json!({"relation_ref":row["relation_ref"],"role":role}));
        }
    }
    let right=atoms.into_iter().map(|(token,(key,atom,incidence))|
        (key,json!({"numeric_token_id":token,"atom":atom,"relation_incidence":incidence}))).collect::<Vec<_>>();
    let meet=coordinate_meet(&left,&right);
    Ok(json!({"schema":"slr.article-numeric-coordinate-meet.v1","source_revision_ref":revision,
        "source_content_digest_ref":expected_digest,"native_source_family":source.source_family_ref,
        "checked_factor_count":left.len(),
        "numeric_atom_count":right.len(),"coordinates":meet,"checked_batches":checked_batches,
        "numeric_original":numeric,"common_current_authority_snapshot":false,
        "parser_identity_paid":false,"semantic_coverage_paid":false,"world_truth_paid":false}))
}

/// Transport incidence, not isolated participant tokens. A checked child
/// may match a numeric role only within a relation whose head independently
/// matches the checked predicate. Keep all numeric relation alternatives.
fn predicate_role_transport(meet:&serde_json::Value)
    ->Result<serde_json::Value,PersistedRelationalObservationError>{
    use serde_json::json;
    let bad=||PersistedRelationalObservationError::CheckedSourceMismatch;
    let groups=meet["coordinates"].as_array().ok_or_else(bad)?;
    let batches=meet["checked_batches"].as_array().ok_or_else(bad)?;
    let numeric=meet["numeric_original"]["answers"].as_array().ok_or_else(bad)?;
    let mut forward=BTreeMap::<(String,String),i64>::new();
    for group in groups{
        if group["status"]!="unique_coordinate_match"{continue;}
        let c=&group["checked"][0];let n=&group["numeric"][0];
        let key=(c["batch_ref"].as_str().ok_or_else(bad)?.to_owned(),
            c["factor_ref"].as_str().ok_or_else(bad)?.to_owned());
        let token=n["numeric_token_id"].as_i64().ok_or_else(bad)?;
        if forward.insert(key,token).is_some(){return Err(bad());}
    }
    let mut heads=BTreeMap::<i64,Vec<usize>>::new();
    for (i,row) in numeric.iter().enumerate(){
        if row["original_relation"]["type"]!="predicate"{continue;}
        let roles=row["role_inverse"].as_array().ok_or_else(bad)?;
        let ids=roles.iter().filter(|r|r["original_role"]["role"]=="head")
            .map(|r|r["numeric_token_id"].as_i64().ok_or_else(bad))
            .collect::<Result<Vec<_>,_>>()?;
        if ids.len()!=1{return Err(bad());}
        heads.entry(ids[0]).or_default().push(i);
    }
    let mut rows=Vec::new();
    let mut used=BTreeSet::new();
    for batch in batches{
        let batch_ref=batch["batch_ref"].as_str().ok_or_else(bad)?;
        for obs in batch["observations"].as_array().ok_or_else(bad)?{
            let predicate=obs["predicate_candidate_ref"].as_str().ok_or_else(bad)?;
            let head=forward.get(&(batch_ref.to_owned(),predicate.to_owned()));
            let alternatives=head.and_then(|h|heads.get(h)).cloned().unwrap_or_default();
            let mut transported=Vec::new();
            for i in &alternatives{
                used.insert(*i);
                let relation=&numeric[*i];
                let roles=relation["role_inverse"].as_array().ok_or_else(bad)?;
                let mut matched_numeric=BTreeSet::new();
                let mut incidence=Vec::new();
                for child in obs["role_bindings"].as_array().ok_or_else(bad)?{
                    let filler=child["filler_candidate_ref"].as_str().ok_or_else(bad)?;
                    let token=forward.get(&(batch_ref.to_owned(),filler.to_owned()));
                    let matches=roles.iter().enumerate().filter(|(_,r)|
                        r["original_role"]["role"]!="head" && token.is_some()
                        && r["numeric_token_id"].as_i64().as_ref()==token)
                        .map(|(j,r)|{matched_numeric.insert(j);r}).collect::<Vec<_>>();
                    let status=match matches.len(){0=>"checked_role_only",1=>"coordinate_incidence_match",
                        _=>"multiple_numeric_role_incidences"};
                    incidence.push(json!({"checked_role":child,"numeric_roles":matches,
                        "status":status,"semantic_role_alignment_paid":false}));
                }
                let unmatched=roles.iter().enumerate().filter(|(j,r)|
                    r["original_role"]["role"]!="head"&&!matched_numeric.contains(j))
                    .map(|(_,r)|r).collect::<Vec<_>>();
                transported.push(json!({"numeric_relation":relation,"role_incidence":incidence,
                    "numeric_only_roles":unmatched,"semantic_scope_paid":false}));
            }
            rows.push(json!({"batch_ref":batch_ref,"checked_observation":obs,
                "numeric_head_token":head,"predicate_transport_status":
                    match alternatives.len(){0=>"checked_predicate_only",1=>"one_numeric_relation",
                        _=>"multiple_numeric_relations"},
                "numeric_alternatives":transported,"semantic_attribution_paid":false}));
        }
    }
    let unmatched=numeric.iter().enumerate().filter(|(i,r)|
        r["original_relation"]["type"]=="predicate"&&!used.contains(i))
        .map(|(_,r)|r).collect::<Vec<_>>();
    let context=numeric.iter().filter(|r|r["original_relation"]["type"]!="predicate")
        .collect::<Vec<_>>();
    Ok(json!({"schema":"slr.predicate-role-transport.v1","checked_predicates":rows,
        "numeric_only_predicates":unmatched,"numeric_context_relations":context,
        "source_coordinate_meet":meet,"semantic_coverage_paid":false,
        "outside_model_possible":true,"world_truth_paid":false}))
}

/// Port the existing Agda SpacyDependencyToCandidateLogicalPNFExact
/// constructors, as candidates only. Every emitted fragment retains the
/// original dependency witness; no syntax implies an asserted world fact.
fn candidate_semantic_fragments(transport:&serde_json::Value)
    ->Result<serde_json::Value,PersistedRelationalObservationError>{
    use serde_json::json;
    let bad=||PersistedRelationalObservationError::CheckedSourceMismatch;
    let mut rows=Vec::new();
    for item in transport["checked_predicates"].as_array().ok_or_else(bad)?{
        let obs=&item["checked_observation"];
        let event=obs["predicate_candidate_ref"].as_str().ok_or_else(bad)?;
        let mut fragments=Vec::new();
        for role in obs["role_bindings"].as_array().ok_or_else(bad)?{
            let dep=role["role_ref"].as_str().ok_or_else(bad)?;
            let filler=role["filler_candidate_ref"].as_str().ok_or_else(bad)?;
            let (kind,formula)=match dep{
                "syntax:nsubj"|"syntax:csubj"=>("actor_fragment","Actor"),
                "syntax:nsubjpass"|"syntax:nsubj:pass"|"syntax:csubjpass"|"syntax:csubj:pass"|
                "syntax:obj"|"syntax:dobj"=>("patient_fragment","Patient"),
                "syntax:ccomp"|"syntax:xcomp"=>("content_clause_fragment","ContentClause"),
                "syntax:advcl"|"syntax:acl"|"syntax:relcl"=>("clause_attachment_fragment","ClauseAttachment"),
                "syntax:conj"=>("conjunction_fragment","Conjunction"),
                "syntax:neg"=>("negation_fragment","ScopedNegationCandidate"),
                "syntax:aux"|"syntax:auxpass"|"syntax:aux:pass"=>("modality_fragment","AuxiliaryCandidate"),
                "syntax:tmod"|"syntax:npadvmod"=>("temporal_fragment","TemporalCandidate"),
                _=>("unresolved_fragment","UnresolvedDependency"),
            };
            fragments.push(json!({"kind":kind,"formula_candidate":{"predicate":formula,
                "event_factor_ref":event,"dependent_factor_ref":filler},
                "forward_witness":{"observation_ref":obs["observation_ref"],"role":role},
                "candidate_only":true,"scope_resolved":false,"world_identity_paid":false}));
        }
        rows.push(json!({"original_predicate_transport":item,"fragments":fragments,
            "referent_alternatives":["entity","eventuality","proposition","expletive","outside"],
            "scope_alternatives":["asserted","reported","predicted","hypothetical","mentioned","unknown"],
            "signed_alternatives":[-1,0,1],"outside_model_possible":true,
            "live_coverage_paid":false,"source_factorisation_paid":false}));
    }
    Ok(json!({"schema":"slr.source-semantic-candidate-fragments.v1",
        "golden_donor":"DASHI.Reasoning.SpacyDependencyToCandidateLogicalPNFExact",
        "rows":rows,"original_transport":transport,"semantic_coverage_paid":false,
        "world_truth_paid":false}))
}

pub fn read_article_semantic_candidates(config:&DatabaseConfig,
    revision:&str,batches:&[String],run:&str,doc:&str,snapshot:&str,digest:&str)
    ->Result<serde_json::Value,PersistedRelationalObservationError>{
    let transport=read_article_numeric_predicate_transport(config,revision,batches,run,doc,snapshot,digest)?;
    candidate_semantic_fragments(&transport)
}

pub fn read_article_numeric_predicate_transport(config:&DatabaseConfig,
    revision:&str,batches:&[String],run:&str,doc:&str,snapshot:&str,digest:&str)
    ->Result<serde_json::Value,PersistedRelationalObservationError>{
    let meet=read_article_numeric_coordinate_meet(config,revision,batches,run,doc,snapshot,digest)?;
    predicate_role_transport(&meet)
}

#[cfg(test)]
mod coordinate_meet_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn predicate_owned_transport_and_fragments_preserve_scope_debt(){
        let coordinate=|factor:&str,token:i64|json!({
            "status":"unique_coordinate_match",
            "checked":[{"batch_ref":"b","factor_ref":factor}],
            "numeric":[{"numeric_token_id":token}]
        });
        let role=|name:&str,token:i64|json!({
            "original_role":{"role":name},"numeric_token_id":token
        });
        let meet=json!({
            "coordinates":[coordinate("p",1),coordinate("f",2),coordinate("q",3)],
            "checked_batches":[{"batch_ref":"b","observations":[{
                "observation_ref":"o","predicate_candidate_ref":"p",
                "role_bindings":[{"role_ref":"syntax:nsubj:pass","filler_candidate_ref":"f"},
                                 {"role_ref":"syntax:ccomp","filler_candidate_ref":"q"}]
            }]}],
            "numeric_original":{"answers":[
                {"relation_ref":"r1","original_relation":{"type":"predicate"},
                 "role_inverse":[role("head",1),role("subject",2),role("content",3)]},
                {"relation_ref":"r2","original_relation":{"type":"predicate"},
                 "role_inverse":[role("head",3),role("subject",2)]},
                {"relation_ref":"r3","original_relation":{"type":"composition"},
                 "role_inverse":[role("governor",1),role("content",3)]}
            ]}
        });
        let out=predicate_role_transport(&meet).unwrap();
        assert_eq!(out["checked_predicates"][0]["numeric_alternatives"].as_array().unwrap().len(),1);
        assert_eq!(out["numeric_only_predicates"][0]["relation_ref"],"r2");
        assert_eq!(out["numeric_context_relations"][0]["relation_ref"],"r3");
        let fragments=candidate_semantic_fragments(&out).unwrap();
        assert_eq!(fragments["rows"][0]["fragments"][0]["kind"],"patient_fragment");
        assert_eq!(fragments["rows"][0]["fragments"][1]["kind"],"content_clause_fragment");
        assert_eq!(fragments["rows"][0]["fragments"][1]["scope_resolved"],false);
        assert_eq!(fragments["rows"][0]["signed_alternatives"],json!([-1,0,1]));
        assert_eq!(fragments["rows"][0]["outside_model_possible"],true);
    }

    #[test]
    fn retains_both_residual_directions_and_ambiguity(){
        let k=|n| (n,n+1,format!("t{n}"));
        let left=vec![(k(1),json!("a")),(k(2),json!("b")),(k(3),json!("c")),(k(3),json!("d"))];
        let right=vec![(k(1),json!(11)),(k(3),json!(13)),(k(4),json!(14))];
        let rows=coordinate_meet(&left,&right);
        assert_eq!(rows.iter().map(|r|r["status"].as_str().unwrap()).collect::<Vec<_>>(),
            vec!["unique_coordinate_match","checked_only","ambiguous_coordinate_match","numeric_only"]);
        assert_eq!(rows[2]["checked"].as_array().unwrap().len(),2);
        assert_eq!(rows[2]["numeric"].as_array().unwrap().len(),1);
    }
}

/// Exact source-local inverse of the existing checked predicate projection.
/// No QID, title, surface string or grammatical subject establishes identity.
/// All roles survive; callers can select active-subject candidates separately
/// from passive patients, mentions and unresolved syntax.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PredicateParticipantIncidence {
    pub batch_ref: String,
    pub source_revision_ref: String,
    pub source_span_ref: String,
    pub observation_ref: String,
    pub predicate_candidate_ref: String,
    pub role: RoleBinding,
    pub provenance_refs: Vec<String>,
}

impl CheckedRelationalBatch {
    /// Enumerate the original incidence, retaining occurrence and role.
    pub fn participant_incidence(&self) -> Vec<PredicateParticipantIncidence> {
        self.observations.iter().flat_map(|o| {
            o.role_bindings.iter().map(move |role| PredicateParticipantIncidence {
                batch_ref: self.batch_ref.clone(),
                source_revision_ref: o.source_revision_ref.clone(),
                source_span_ref: o.source_span_ref.clone(),
                observation_ref: o.observation_ref.clone(),
                predicate_candidate_ref: o.predicate_candidate_ref.clone(),
                role: role.clone(),
                provenance_refs: o.provenance_refs.clone(),
            })
        }).collect()
    }

    /// Reverse traversal by an exact persisted factor, not by spelling.
    pub fn predicates_for_participant(&self, factor_ref: &str)
        -> Vec<PredicateParticipantIncidence>
    {
        self.participant_incidence().into_iter()
            .filter(|i| i.role.filler_candidate_ref == factor_ref).collect()
    }
}

#[cfg(test)]
mod checked_dependency_tests {
    use super::*;
    use crate::CandidatePnfFactor;

    fn fixture() -> (Vec<ParserTokenRecord>, CandidatePnfBatch) {
        // Alice said Bob did not leave: subjects and negation belong to
        // distinct predicate occurrences; no reporting-verb dictionary.
        let rows = [
            ("Alice","PROPN","nsubj",1), ("said","VERB","ROOT",1),
            ("Bob","PROPN","nsubj",5), ("did","AUX","aux",5),
            ("not","PART","neg",5), ("leave","VERB","ccomp",1),
        ];
        let tokens = rows.iter().enumerate().map(|(i,(word,pos,dep,head))|
            ParserTokenRecord { token_ordinal:i as u32,start_char:i as u32,
                end_char:i as u32+1,surface:(*word).into(),lemma:(*word).into(),
                pos:(*pos).into(),morph_json:None,head_ordinal:Some(*head),
                dependency_ref:(*dep).into() }).collect::<Vec<_>>();
        let candidates = tokens.iter().map(|t| CandidatePnfFactor {
            candidate_ref:format!("factor:{}",t.token_ordinal),
            role:crate::candidate_pnf::role_for(&t.pos,&t.dependency_ref),
            source_start_char:t.start_char, source_end_char:t.end_char,
            surface:t.surface.clone(),lemma:t.lemma.clone(),
            dependency_ref:t.dependency_ref.clone(),candidate_only:true,
        }).collect();
        (tokens,CandidatePnfBatch{exact_span_ref:"span:1".into(),candidates,
            proposition_support_paid:false,applicability_paid:false,claim_truth_paid:false})
    }

    #[test]
    fn relative_clause_head_reuses_original_qualifier_factor_without_relabel(){
        let (mut tokens,mut batch)=fixture();
        tokens[5].dependency_ref="relcl".into();
        batch.candidates[5].dependency_ref="relcl".into();
        batch.candidates[5].role=crate::candidate_pnf::role_for("VERB","relcl");
        assert_eq!(batch.candidates[5].role,CandidatePnfRole::Qualifier);
        let f=CheckedDependencyFibre::new(&tokens,&batch).unwrap();
        let (roles,metadata)=f.project("factor:5").unwrap();
        assert_eq!(roles.iter().map(|r|r.filler_candidate_ref.as_str()).collect::<Vec<_>>(),
            vec!["factor:2","factor:3","factor:4"]);
        assert!(metadata.contains(&"syntax:predicate-projection:extended-head-v2".into()));
        assert!(metadata.contains(&"syntax:original-coarse-role:Qualifier".into()));
        assert!(metadata.contains(&"syntax:parent-factor:factor:1".into()));
        assert_eq!(batch.candidates[5].role,CandidatePnfRole::Qualifier);
        assert!(f.project("factor:0").is_err());
        assert!(!f.project("factor:1").unwrap().1.iter().any(|m|m.contains("extended-head-v2")));
    }

    #[test]
    fn nominal_modifier_cannot_become_extended_predicate(){
        let (mut tokens,mut batch)=fixture();
        tokens[5].pos="NOUN".into();
        tokens[5].dependency_ref="acl".into();
        batch.candidates[5].dependency_ref="acl".into();
        batch.candidates[5].role=crate::candidate_pnf::role_for("NOUN","acl");
        let f=CheckedDependencyFibre::new(&tokens,&batch).unwrap();
        assert!(f.project("factor:5").is_err());
    }

    #[test]
    fn nested_predicate_and_local_negation_do_not_share_all_sentence_roles() {
        let (tokens,batch)=fixture();
        let f=CheckedDependencyFibre::new(&tokens,&batch).unwrap();
        let (outer,outer_meta)=f.project("factor:1").unwrap();
        let (inner,inner_meta)=f.project("factor:5").unwrap();
        assert_eq!(outer.iter().map(|r|r.filler_candidate_ref.as_str()).collect::<Vec<_>>(),
            vec!["factor:0","factor:5"]);
        assert_eq!(inner.iter().map(|r|r.filler_candidate_ref.as_str()).collect::<Vec<_>>(),
            vec!["factor:2","factor:3","factor:4"]);
        assert!(!outer_meta.iter().any(|s|s.contains("literal-negation")));
        assert!(inner_meta.contains(&"syntax:literal-negation-factor:factor:4".into()));
        assert!(inner_meta.contains(&"syntax:parent-factor:factor:1".into()));
    }

    #[test]
    fn article_action_inventory_preserves_unmatched_and_embedded_predicates() {
        let (tokens,pnf)=fixture();
        let fibre=CheckedDependencyFibre::new(&tokens,&pnf).unwrap();
        let observations=["factor:1","factor:5"].iter().map(|predicate|{
            let (role_bindings,native_metadata_refs)=fibre.project(predicate).unwrap();
            RelationalObservation {
                observation_ref:format!("obs:{predicate}"),source_revision_ref:"rev".into(),
                source_family:RelationalSourceFamily::Wikipedia,source_span_ref:"span:1".into(),
                parser_or_producer_ref:"parser".into(),predicate_candidate_ref:(*predicate).into(),
                role_bindings,role_type_hypotheses:vec![],context:ObservationContext::default(),
                candidate_type_refs:vec![],provenance_refs:vec![],native_metadata_refs,
                polarity:Polarity::Undetermined,candidate_only:true,creates_semantic_authority:false,
                claim_truth_promoted:false,
            }
        }).collect();
        let batch=CheckedRelationalBatch {
            batch_ref:"batch".into(),source_revision_ref:"rev".into(),
            source_content_digest_ref:"digest".into(),original_parser_run_ref:"run".into(),
            original_region_ref:"span:1".into(),original_compilation_key:"key".into(),
            original_token_count:tokens.len(),predicate_candidate_refs:vec!["factor:1".into(),"factor:5".into()],
            observations,candidate_only:true,semantic_coverage_paid:false,
        };
        let result=recorded_action_inventory(&batch,&["factor:0".into()]);
        assert_eq!(result["predicate_count"],2);
        let rows=result["rows"].as_array().unwrap();
        assert_eq!(rows[0]["active_subject_candidates"].as_array().unwrap().len(),1);
        assert_eq!(rows[1]["matched_roles"].as_array().unwrap().len(),0);
        assert_eq!(rows[1]["embedded_predicate"],true);
        assert_eq!(rows[1]["local_negation_recorded"],true);
        assert!(rows.iter().all(|r| r["actor_attribution_paid"]==false
            && r["asserted_action_paid"]==false));
    }

    #[test]
    fn foreign_head_cycle_and_non_predicate_fail_closed() {
        let (mut tokens,batch)=fixture();
        assert!(CheckedDependencyFibre::new(&tokens,&batch).unwrap().project("factor:0").is_err());
        tokens[1].head_ordinal=Some(5);
        assert!(CheckedDependencyFibre::new(&tokens,&batch).is_err());
        tokens[1].head_ordinal=Some(999);
        assert!(CheckedDependencyFibre::new(&tokens,&batch).is_err());
    }
}


/// Reverse-solve an original literal predicate occurrence to existing checked
/// parser products. SQL only nominates coordinates; the established checked
/// batch owner independently reconstructs their dependency inverse. Never
/// choose the first alternative or manufacture a batch if the source is absent.
pub fn discover_checked_predicate(config:&DatabaseConfig,revision:&str,sha:&str,
    start:u32,end:u32,literal:&str,parser_run:Option<&str>)
    ->Result<serde_json::Value,PersistedRelationalObservationError>{
    use serde_json::json;
    if revision.trim().is_empty()||sha.len()!=64||!sha.bytes().all(|b|b.is_ascii_hexdigit())
        ||start>=end||literal.is_empty()||literal.chars().count()!=((end-start) as usize){
        return Err(PersistedRelationalObservationError::CheckedSourceMismatch);
    }
    let mut client=Client::connect(config.database_url(),NoTls)?;
    let mut tx=client.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let (source,text)=crate::generic_source_content_store::load_generic_text_source_on_client(&mut tx,revision)?;
    if source.content_digest_ref!=format!("sha256:{sha}")
        ||text.chars().skip(start as usize).take((end-start) as usize).collect::<String>()!=literal{
        return Err(PersistedRelationalObservationError::CheckedSourceMismatch);
    }
    let start64=i64::from(start);let end64=i64::from(end);
    let rows=tx.query("SELECT DISTINCT b.batch_ref,f.candidate_ref
        FROM pnf.statement_candidate_batch b
        JOIN corpus.source_statement s ON s.statement_ref=b.statement_ref
        JOIN pnf.statement_candidate_factor f ON f.batch_ref=b.batch_ref AND f.statement_ref=b.statement_ref
        WHERE s.source_revision_ref=$1 AND s.exact_span_ref=b.exact_span_ref
        AND f.source_start_char=$2 AND f.source_end_char=$3 AND f.surface=$4
        AND b.parser_receipt_ref LIKE 'db-parser:%'
        AND ($5::text IS NULL OR b.parser_receipt_ref='db-parser:'||$5||':'||b.exact_span_ref)
        ORDER BY b.batch_ref,f.candidate_ref LIMIT 65",
        &[&revision,&start64,&end64,&literal,&parser_run])?;
    // New native SCALE-1 products retain the same checked batch owner, but
    // store factors in candidate_semantic_product_factor.  Reopen that owner
    // too; do not synthesize a candidate ref or choose a first row.  The
    // candidate reference is exactly the one produced by
    // load_candidate_pnf_batch_with_client for product-backed batches.
    // Both storage representations must be searched even if one returns
    // a match. SQL nominates exact factors, not predicate meaning.
    let product_rows=tx.query("SELECT DISTINCT b.batch_ref,
                format('candidate-pnf-db:%s:%s:%s:%s:%s',
                    j.parser_run_ref, b.exact_span_ref,
                    pf.token_ordinal,
                    j.region_start_char + pf.start_offset,
                    j.region_start_char + pf.end_offset)
            FROM pnf.statement_candidate_batch b
            JOIN corpus.source_statement s ON s.statement_ref=b.statement_ref
            JOIN pnf.candidate_semantic_product_factor pf
              ON pf.product_ref=b.candidate_product_ref
            JOIN ingest.parser_job j
              ON j.source_revision_ref=s.source_revision_ref
             AND j.region_ref=b.exact_span_ref
             AND ('db-parser:' || j.parser_run_ref || ':' || j.region_ref)=b.parser_receipt_ref
             AND j.status='succeeded'
            WHERE s.source_revision_ref=$1 AND s.exact_span_ref=b.exact_span_ref
              AND j.region_start_char + pf.start_offset=$2
              AND j.region_start_char + pf.end_offset=$3
              AND pf.surface=$4
              AND ($5::text IS NULL OR j.parser_run_ref=$5)
            ORDER BY b.batch_ref,2 LIMIT 65",
            &[&revision,&start64,&end64,&literal,&parser_run])?;
    let lane_truncated=rows.len()>64||product_rows.len()>64;
    let nominations:BTreeSet<(String,String)>=rows.iter().chain(product_rows.iter())
        .map(|r|(r.get(0),r.get(1))).collect();
    let truncated=lane_truncated||nominations.len()>64;
    let family=crate::workbench_projection::acceptance_control_store::relational_family_for_ingest(&source.source_family_ref);
    let mut candidates=Vec::new();
    let mut excluded=Vec::new();
    for (batch,predicate) in nominations.iter().take(64){
        let checked=relational_observations_from_checked_batch_on_client(&mut tx,batch,family.clone(),
            &ObservationContext::default(),&[])?;
        if checked.source_revision_ref!=revision || checked.source_content_digest_ref!=source.content_digest_ref
            || parser_run.is_some_and(|r|checked.original_parser_run_ref!=r){
            return Err(PersistedRelationalObservationError::CheckedSourceMismatch);
        }
        // Confirm that even an excluded nomination is an original persisted
        // factor rather than a fabricated reference from a join.
        let original=crate::candidate_pnf_store::load_candidate_pnf_batch_with_client(&mut tx,batch)?
            .ok_or(PersistedRelationalObservationError::MissingBatch)?;
        let factor=original.factors.iter().find(|f|&f.candidate_ref==predicate)
            .ok_or(PersistedRelationalObservationError::CheckedSourceMismatch)?;
        if factor.source_start_char!=start||factor.source_end_char!=end||factor.surface!=literal{
            return Err(PersistedRelationalObservationError::CheckedSourceMismatch);
        }
        let Some(inverse)=checked.observations.iter().find(|o|&o.predicate_candidate_ref==predicate)else{
            excluded.push(json!({"batch_ref":batch,"factor_ref":predicate,
                "original_role":format!("{:?}",factor.role),"dependency":factor.dependency_ref,
                "status":"original_factor_not_checked_predicate_head"}));
            continue
        };
        candidates.push(json!({"batch_ref":batch,"predicate_candidate_ref":predicate,
            "original_role":format!("{:?}",factor.role),"original_dependency":factor.dependency_ref,
            "parser_run_ref":checked.original_parser_run_ref,"region_ref":checked.original_region_ref,
            "observation":inverse}));
    }
    tx.commit()?;
    let status=if truncated{"held_truncated"}else if candidates.is_empty(){"held_missing"}
        else if candidates.len()==1{"unique_checked_candidate"}else{"held_ambiguous"};
    Ok(json!({"schema":"slr.checked-predicate-occurrence-discovery.v1","source_revision_ref":revision,
        "source_sha256":sha,"source_start_char":start,"source_end_char":end,"literal":literal,
        "parser_run_constraint":parser_run,"status":status,"truncated":truncated,"candidates":candidates,
        "exact_factor_nominations":nominations.len(),"excluded_nonpredicate_factors":excluded,
        "predicate_projection_policy":"legacy-plus-original-extended-head-v2",
        "candidate_only":true,"semantic_coverage_paid":false,"world_truth_paid":false,"writes_database":false}))
}
