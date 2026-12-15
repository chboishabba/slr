//! SCALE-1 DB-native long-document compiler.
//!
//! Production flow:
//!   canonical text -> persistent source revision + structural manifest
//!   -> deterministic parser run + region jobs
//!   -> distributed workers lease jobs and persist outputs/residuals
//!   -> M12 consumes a DB snapshot
//!   -> durable exhaustive compilation receipt.
//!
//! No TSV/JSON file is required as a runtime handoff. TSV/JSON remain optional
//! parser import/export/debug formats.

use std::time::Instant;

use postgres::{Client, NoTls};
use sensiblaw_core::source_ingest::{DocumentRegionKind, SourceFamily};
use thiserror::Error;

use crate::candidate_pnf_store::{
    load_candidate_persistence_stage_receipt_with_client,
    load_candidate_pnf_batches_with_client,
    persist_candidate_persistence_stage_receipt_with_client,
    persist_statement_candidate_pnf_in_scope,
};
use crate::statement_trace_store::persist_source_statement_with_client_detailed;
pub const DEFAULT_CANDIDATE_COMMIT_BATCH_SIZE: usize = 128;

#[must_use]
pub const fn bounded_candidate_commit_count(candidate_count: usize, batch_size: usize) -> usize {
    if candidate_count == 0 || batch_size == 0 {
        0
    } else {
        1 + (candidate_count - 1) / batch_size
    }
}

use crate::{
    build_plain_text_long_source_with_family, canonical_candidate_pnf_batch_ref,
    canonical_statement_ref, compile_initial_intake_statement,
    compile_long_document_lossless_for_document_ref, complete_parser_run,
    discover_scale1_auto_event_proposals, enqueue_parser_regions_with_content_reuse,
    enqueue_reconciliation_review_items_for_parser_run, install_candidate_pnf_schema,
    install_statement_trace_schema, load_generic_source_envelope, load_generic_text_source,
    load_long_document_regions, load_long_document_structure, persist_generic_text_source,
    persist_long_document_compilation, persist_long_document_structure,
    reconcile_source_candidate_semantics, start_parser_run, CandidatePnfError,
    CandidatePnfStoreError, CorpusReconciliationError, CorpusReconciliationReceipt, DatabaseConfig,
    DbNativeParserError, DbNativeParserSnapshot, ExactSourceSpan, GenericSourceCompilerError,
    GenericSourceContentStoreError, LongDocumentIngestStoreError, ParserRegionJobSpec,
    ParserRunReceipt, ParserRunState, PersistedGenericSourceContent,
    PersistedLongDocumentIngestReceipt, PersistedLongDocumentRegion, PlainTextDocumentAdapterError,
    PlainTextSegmentationReceipt, ReconciliationReviewError, ReconciliationReviewReceipt,
    Scale1AutoEventError, Scale1AutoEventReceipt, SourceStatementEnvelope, StatementOrigin,
    StatementPnfSpineError, StatementTraceStoreError,
};

#[derive(Debug, Error)]
pub enum DbNativeLongDocumentError {
    #[error("plain-text structural adapter error: {0}")]
    Adapter(#[from] PlainTextDocumentAdapterError),
    #[error("source persistence error: {0}")]
    SourceStore(#[from] GenericSourceContentStoreError),
    #[error("long-document persistence error: {0}")]
    DocumentStore(#[from] LongDocumentIngestStoreError),
    #[error("DB-native parser error: {0}")]
    Parser(#[from] DbNativeParserError),
    #[error("M12 compilation error: {0}")]
    Compiler(#[from] GenericSourceCompilerError),
    #[error("statement/PNF compile error: {0}")]
    StatementCompiler(#[from] StatementPnfSpineError),
    #[error("statement trace persistence error: {0}")]
    StatementStore(#[from] StatementTraceStoreError),
    #[error("candidate PNF persistence error: {0}")]
    CandidatePnfStore(#[from] CandidatePnfStoreError),
    #[error("corpus reconciliation error: {0}")]
    Reconciliation(#[from] CorpusReconciliationError),
    #[error("reconciliation review projection error: {0}")]
    ReconciliationReview(#[from] ReconciliationReviewError),
    #[error("automatic event discovery error: {0}")]
    AutoEvent(#[from] Scale1AutoEventError),
    #[error("persisted source is not a document content source")]
    NotDocumentContentSource,
    #[error("parser run did not attempt every semantic-eligible region")]
    IncompleteSemanticAttemptCoverage,
    #[error("reopened literal source differs from persisted canonical source")]
    LiteralReloadMismatch,
    #[error("final durable region partition is incomplete")]
    IncompleteDurablePartition,
    #[error("final durable region partition is incomplete: {0}")]
    IncompleteDurablePartitionDetail(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedDbNativeLongDocument {
    pub structural: PlainTextSegmentationReceipt,
    pub source: PersistedGenericSourceContent,
    pub parser_run: ParserRunReceipt,
    pub semantic_region_count: usize,
    pub structural_region_count: usize,
    pub newly_enqueued_job_count: usize,
    pub reused_existing_job_count: usize,
    pub same_revision_reused_job_count: usize,
    pub cross_revision_reused_job_count: usize,
    pub candidate_only: bool,
    pub creates_semantic_authority: bool,
    pub applicability_promoted: bool,
    pub claim_truth_promoted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbNativeLongDocumentTimings {
    pub candidate_persistence_reused: bool,
    pub load_and_validate_ns: u128,
    pub m12_compile_ns: u128,
    pub candidate_persist_ns: u128,
    pub candidate_precommit_write_ns: u128,
    pub candidate_commit_wait_ns: u128,
    pub candidate_postcommit_reopen_ns: u128,
    pub reconciliation_ns: u128,
    pub review_projection_ns: u128,
    pub auto_event_ns: u128,
    pub compilation_persist_ns: u128,
    pub reload_verify_ns: u128,
    pub finalize_total_ns: u128,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbNativeLongDocumentReceipt {
    pub source: PersistedGenericSourceContent,
    pub parser_run_ref: String,
    pub parser_state: ParserRunState,
    pub total_structural_regions: usize,
    pub semantic_eligible_regions: usize,
    pub parser_success_regions: usize,
    pub parser_residual_regions: usize,
    pub unattempted_semantic_regions: usize,
    pub compiled_statement_count: usize,
    pub candidate_pnf_count: usize,
    pub persisted_statement_count: usize,
    pub persisted_candidate_batch_count: usize,
    pub persisted_candidate_factor_count: usize,
    pub candidate_pnf_reopen_complete: bool,
    pub candidate_persistence_reused: bool,
    pub candidate_product_reuse_hits_this_run: usize,
    pub candidate_product_new_this_run: usize,
    pub candidate_product_factor_rows_inserted_this_run: usize,
    pub source_statement_rows_inserted_this_run: usize,
    pub candidate_batch_rows_inserted_this_run: usize,
    pub candidate_commit_batch_size: usize,
    pub candidate_commit_count: usize,
    pub candidate_postcommit_reopen_query_count: usize,
    pub reconciliation: CorpusReconciliationReceipt,
    pub reconciliation_review: ReconciliationReviewReceipt,
    pub auto_event: Scale1AutoEventReceipt,
    pub timings: DbNativeLongDocumentTimings,
    pub structural_only_regions: usize,
    pub source_region_loss_count: usize,
    pub reloaded_regions: Vec<PersistedLongDocumentRegion>,
    pub persisted_compilation: PersistedLongDocumentIngestReceipt,
    pub canonical_bytes_reload_identically: bool,
    pub every_region_reloaded: bool,
    pub candidate_only: bool,
    pub creates_semantic_authority: bool,
    pub applicability_promoted: bool,
    pub claim_truth_promoted: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn prepare_db_native_long_document(
    config: &DatabaseConfig,
    source_ref: &str,
    source_revision_ref: &str,
    provider_ref: &str,
    acquisition_receipt_ref: &str,
    title: Option<String>,
    edition_ref: Option<String>,
    canonical_text: &str,
    parser_family: &str,
    parser_version: &str,
    model_ref: &str,
    parser_config_json: &str,
) -> Result<PreparedDbNativeLongDocument, DbNativeLongDocumentError> {
    prepare_db_native_long_source(
        config,
        source_ref,
        source_revision_ref,
        provider_ref,
        acquisition_receipt_ref,
        SourceFamily::Document,
        title,
        edition_ref,
        canonical_text,
        parser_family,
        parser_version,
        model_ref,
        parser_config_json,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn prepare_db_native_long_source(
    config: &DatabaseConfig,
    source_ref: &str,
    source_revision_ref: &str,
    provider_ref: &str,
    acquisition_receipt_ref: &str,
    source_family: SourceFamily,
    title: Option<String>,
    edition_ref: Option<String>,
    canonical_text: &str,
    parser_family: &str,
    parser_version: &str,
    model_ref: &str,
    parser_config_json: &str,
) -> Result<PreparedDbNativeLongDocument, DbNativeLongDocumentError> {
    let (document, structural) = build_plain_text_long_source_with_family(
        source_ref,
        source_revision_ref,
        provider_ref,
        acquisition_receipt_ref,
        source_family,
        title,
        edition_ref,
        canonical_text,
    )?;

    let source = persist_generic_text_source(config, &document.ingest, canonical_text)?;
    persist_long_document_structure(config, &document)?;

    let parser_run = start_parser_run(
        config,
        source_revision_ref,
        parser_family,
        parser_version,
        model_ref,
        parser_config_json,
    )?;

    let semantic_jobs = document
        .regions
        .iter()
        .filter(|region| region.kind == DocumentRegionKind::Sentence)
        .map(|region| ParserRegionJobSpec {
            region_ref: region.region_ref.clone(),
            start_char: region.start_char,
            end_char: region.end_char,
        })
        .collect::<Vec<_>>();

    let enqueue = enqueue_parser_regions_with_content_reuse(
        config,
        &parser_run,
        &semantic_jobs,
        canonical_text,
    )?;
    let newly_enqueued_job_count = enqueue.queued_new_job_count;
    let reused_existing_job_count = enqueue.reused_job_count();

    Ok(PreparedDbNativeLongDocument {
        structural,
        source,
        parser_run,
        semantic_region_count: semantic_jobs.len(),
        structural_region_count: document.regions.len().saturating_sub(semantic_jobs.len()),
        newly_enqueued_job_count,
        reused_existing_job_count,
        same_revision_reused_job_count: enqueue.same_revision_reused_job_count,
        cross_revision_reused_job_count: enqueue.cross_revision_reused_job_count,
        candidate_only: true,
        creates_semantic_authority: false,
        applicability_promoted: false,
        claim_truth_promoted: false,
    })
}

pub fn finalize_db_native_long_document(
    config: &DatabaseConfig,
    parser_run_ref: &str,
) -> Result<DbNativeLongDocumentReceipt, DbNativeLongDocumentError> {
    finalize_db_native_long_document_with_candidate_commit_batch_size(
        config,
        parser_run_ref,
        DEFAULT_CANDIDATE_COMMIT_BATCH_SIZE,
    )
}

pub fn finalize_db_native_long_document_with_candidate_commit_batch_size(
    config: &DatabaseConfig,
    parser_run_ref: &str,
    candidate_commit_batch_size: usize,
) -> Result<DbNativeLongDocumentReceipt, DbNativeLongDocumentError> {
    if candidate_commit_batch_size == 0 {
        return Err(DbNativeLongDocumentError::IncompleteDurablePartitionDetail(
            "candidate commit batch size must be positive".into(),
        ));
    }
    let finalize_started = Instant::now();
    let load_started = Instant::now();
    let parser_state = complete_parser_run(config, parser_run_ref)?;
    let snapshot = DbNativeParserSnapshot::load(config, parser_run_ref)?;
    let source_revision_ref = snapshot.source_revision_ref().to_owned();

    let (source, canonical_text) = load_generic_text_source(config, &source_revision_ref)?;
    let envelope = load_generic_source_envelope(config, &source_revision_ref)?;
    if !envelope.semantic_text_allowed() {
        return Err(DbNativeLongDocumentError::NotDocumentContentSource);
    }

    let (legacy_document, mut structural) = build_plain_text_long_source_with_family(
        &envelope.source_ref,
        &envelope.source_revision_ref,
        &envelope.provider_ref,
        &envelope.acquisition_receipt_ref,
        envelope.family,
        None,
        None,
        &canonical_text,
    )?;

    let persisted_structure = load_long_document_structure(config, &source_revision_ref)?;
    let document = crate::long_document_ingest_store::reopen_heading_repaired_structure(
        &legacy_document, &canonical_text, &persisted_structure,
    )?;
    structural.sentence_count = document.regions.iter()
        .filter(|r| r.kind == DocumentRegionKind::Sentence).count();
    structural.structural_region_count = document.regions.len();

    let attempted_regions = parser_state.succeeded + parser_state.residual;
    if attempted_regions != structural.sentence_count
        || parser_state.unattempted_semantic_regions != 0
        || snapshot.compiled_region_count() != parser_state.succeeded
        || snapshot.residual_region_count() != parser_state.residual
    {
        return Err(DbNativeLongDocumentError::IncompleteSemanticAttemptCoverage);
    }

    let load_and_validate_ns = load_started.elapsed().as_nanos();

    let candidate_persist_started = Instant::now();
    install_statement_trace_schema(config)?;
    install_candidate_pnf_schema(config)?;
    let mut persistence_client =
        Client::connect(config.database_url(), NoTls).map_err(CandidatePnfStoreError::from)?;

    let existing_stage = load_candidate_persistence_stage_receipt_with_client(
        &mut persistence_client,
        &source_revision_ref,
        parser_run_ref,
    )?;
    let candidate_persistence_reused = existing_stage.as_ref().is_some_and(|receipt| {
        receipt.statement_count == parser_state.succeeded
            && receipt.batch_count == parser_state.succeeded
            && receipt.exact_reopen_validated
            && receipt.candidate_only
            && !receipt.creates_semantic_authority
            && !receipt.applicability_promoted
            && !receipt.claim_truth_promoted
    });
    // A completed candidate stage already carries the exact factor count and
    // reopen proof.  Do not reconstruct M12 on the warm path merely to learn
    // metadata that is already persisted.  The cold path remains the original
    // compiler and is still checked below before any publication.
    let (compilation, m12_compile_ns, candidate_pnf_count, compiled_statement_count) =
        if candidate_persistence_reused {
            let stage = existing_stage.as_ref().expect("reuse requires stage");
            (None, 0, stage.factor_count, parser_state.succeeded)
        } else {
            let m12_started = Instant::now();
            let compilation = compile_long_document_lossless_for_document_ref(
                &snapshot,
                &document,
                &source.document_ref,
                &canonical_text,
                &format!("db-parser:{parser_run_ref}"),
            )?;
            let m12_compile_ns = m12_started.elapsed().as_nanos();
            let candidate_pnf_count = compilation.candidate_pnf_count;
            (Some(compilation), m12_compile_ns, candidate_pnf_count, parser_state.succeeded)
        };
    let existing_statement_count = existing_stage
        .as_ref()
        .map_or(0, |receipt| receipt.statement_count);
    let existing_batch_count = existing_stage
        .as_ref()
        .map_or(0, |receipt| receipt.batch_count);
    let existing_factor_count = existing_stage
        .as_ref()
        .map_or(0, |receipt| receipt.factor_count);

    let mut persisted_statement_count = if candidate_persistence_reused {
        existing_statement_count
    } else {
        0
    };
    let mut persisted_candidate_batch_count = if candidate_persistence_reused {
        existing_batch_count
    } else {
        0
    };
    let mut persisted_candidate_factor_count = if candidate_persistence_reused {
        existing_factor_count
    } else {
        0
    };
    // A materialisation pass proves reopenability batch by batch.  It must
    // start from the identity of conjunction; starting at `false` makes a
    // cold pass fail even when every reopened batch matches exactly.
    let mut candidate_pnf_reopen_complete = true;

    let mut candidate_product_reuse_hits_this_run = 0usize;
    let mut candidate_product_new_this_run = 0usize;
    let mut candidate_product_factor_rows_inserted_this_run = 0usize;
    let mut source_statement_rows_inserted_this_run = 0usize;
    let mut candidate_batch_rows_inserted_this_run = 0usize;

    let mut candidate_commit_count = 0usize;
    let mut candidate_precommit_write_ns = 0u128;
    let mut candidate_commit_wait_ns = 0u128;
    let mut candidate_postcommit_reopen_ns = 0u128;
    let mut candidate_postcommit_reopen_query_count = 0usize;

    if !candidate_persistence_reused {
        let compilation = compilation.as_ref().expect("cold path has compilation");
        let mut candidates = Vec::with_capacity(parser_state.succeeded);
        // Reuse one character-coordinate view for the complete source. The
        // previous iterator chain restarted at byte zero for every sentence,
        // turning article-scale finalization into quadratic work.
        let canonical_chars = canonical_text.chars().collect::<Vec<_>>();
        for region in document
            .regions
            .iter()
            .filter(|region| region.kind == DocumentRegionKind::Sentence)
        {
            let start = usize::try_from(region.start_char)
                .map_err(|_| DbNativeLongDocumentError::IncompleteDurablePartition)?;
            let end = usize::try_from(region.end_char)
                .map_err(|_| DbNativeLongDocumentError::IncompleteDurablePartition)?;
            let literal_text = canonical_chars
                .get(start..end)
                .ok_or(DbNativeLongDocumentError::IncompleteDurablePartition)?
                .iter()
                .collect::<String>();
            let start_char = u32::try_from(region.start_char)
                .map_err(|_| DbNativeLongDocumentError::IncompleteDurablePartition)?;
            let end_char = u32::try_from(region.end_char)
                .map_err(|_| DbNativeLongDocumentError::IncompleteDurablePartition)?;

            let mut statement = SourceStatementEnvelope {
                statement_ref: String::new(),
                document_ref: source.document_ref.clone(),
                source_revision_ref: source_revision_ref.clone(),
                span: ExactSourceSpan {
                    span_ref: region.region_ref.clone(),
                    start_char,
                    end_char,
                },
                literal_text,
                origin: StatementOrigin::InitialIntake,
                candidate_only: true,
                creates_semantic_authority: false,
                applicability_promoted: false,
                claim_truth_promoted: false,
            };
            statement.statement_ref = canonical_statement_ref(&statement);

            let parser_receipt_ref = format!("db-parser:{parser_run_ref}:{}", region.region_ref);
            match compile_initial_intake_statement(&snapshot, statement, parser_receipt_ref) {
                Ok(candidate) => candidates.push(candidate),
                Err(StatementPnfSpineError::CandidatePnf(
                    CandidatePnfError::PersistedParserResidual { .. },
                )) => {
                    // Attempted parser residuals remain durable in parser_job and
                    // intentionally do not manufacture empty statement/PNF rows.
                }
                Err(error) => return Err(error.into()),
            }
        }

        for chunk in candidates.chunks(candidate_commit_batch_size) {
            for candidate in chunk {
                candidate
                    .validate()
                    .map_err(|_| CandidatePnfStoreError::InvalidCandidate)?;
            }

            let precommit_started = Instant::now();
            let mut tx = persistence_client
                .transaction()
                .map_err(CandidatePnfStoreError::from)?;
            let mut committed = Vec::with_capacity(chunk.len());
            let mut chunk_source_statement_rows_inserted = 0usize;
            let mut chunk_candidate_product_reuse_hits = 0usize;
            let mut chunk_candidate_product_new = 0usize;
            let mut chunk_candidate_product_factor_rows_inserted = 0usize;
            let mut chunk_candidate_batch_rows_inserted = 0usize;

            for candidate in chunk {
                let (_, statement_inserted) =
                    persist_source_statement_with_client_detailed(
                        &mut tx,
                        &candidate.statement,
                    )?;
                chunk_source_statement_rows_inserted += usize::from(statement_inserted);

                let (batch_ref, product_work) =
                    persist_statement_candidate_pnf_in_scope(&mut tx, candidate)?;
                if product_work.product_backed {
                    if product_work.reused_product {
                        chunk_candidate_product_reuse_hits += 1;
                    } else {
                        chunk_candidate_product_new += 1;
                    }
                    chunk_candidate_product_factor_rows_inserted +=
                        product_work.product_factor_rows_inserted;
                }
                chunk_candidate_batch_rows_inserted +=
                    usize::from(product_work.batch_row_inserted);
                committed.push((batch_ref, candidate));
            }
            candidate_precommit_write_ns += precommit_started.elapsed().as_nanos();

            let commit_started = Instant::now();
            tx.commit().map_err(CandidatePnfStoreError::from)?;
            candidate_commit_wait_ns += commit_started.elapsed().as_nanos();

            let reopen_started = Instant::now();
            // A batch only counts as durably committed after every individual
            // product reopens and equals its exact expected candidate.  The
            // physical read is set-wise, but equality remains per product.
            let batch_refs = committed
                .iter()
                .map(|(batch_ref, _)| batch_ref.clone())
                .collect::<Vec<_>>();
            let (mut reopened_by_ref, reopen_query_count) =
                load_candidate_pnf_batches_with_client(
                    &mut persistence_client,
                    &batch_refs,
                )?;
            candidate_postcommit_reopen_query_count += reopen_query_count;

            for (batch_ref, candidate) in &committed {
                let reopened = reopened_by_ref
                    .remove(batch_ref)
                    .ok_or(CandidatePnfStoreError::ExistingBatchConflict)?;

                let mut expected_factors = candidate.pnf.candidates.clone();
                expected_factors.sort_by(|left, right| {
                    (
                        left.source_start_char,
                        left.source_end_char,
                        left.candidate_ref.as_str(),
                    )
                        .cmp(&(
                            right.source_start_char,
                            right.source_end_char,
                            right.candidate_ref.as_str(),
                        ))
                });
                let mut reopened_factors = reopened.factors.clone();
                reopened_factors.sort_by(|left, right| {
                    (
                        left.source_start_char,
                        left.source_end_char,
                        left.candidate_ref.as_str(),
                    )
                        .cmp(&(
                            right.source_start_char,
                            right.source_end_char,
                            right.candidate_ref.as_str(),
                        ))
                });

                let exact_match =
                    reopened.statement_ref == candidate.statement.statement_ref
                        && reopened.exact_span_ref == candidate.statement.span.span_ref
                        && reopened.parser_receipt_ref == candidate.parser_receipt_ref
                        && reopened_factors == expected_factors
                        && reopened.candidate_only
                        && !reopened.semantic_admission_paid
                        && !reopened.proposition_support_paid
                        && !reopened.applicability_paid
                        && !reopened.claim_truth_paid;
                if !exact_match {
                    return Err(CandidatePnfStoreError::ExistingBatchConflict.into());
                }

                persisted_statement_count += 1;
                persisted_candidate_batch_count += 1;
                persisted_candidate_factor_count += reopened.factors.len();
            }
            if !reopened_by_ref.is_empty() {
                return Err(CandidatePnfStoreError::ExistingBatchConflict.into());
            }
            candidate_postcommit_reopen_ns += reopen_started.elapsed().as_nanos();

            source_statement_rows_inserted_this_run +=
                chunk_source_statement_rows_inserted;
            candidate_product_reuse_hits_this_run +=
                chunk_candidate_product_reuse_hits;
            candidate_product_new_this_run += chunk_candidate_product_new;
            candidate_product_factor_rows_inserted_this_run +=
                chunk_candidate_product_factor_rows_inserted;
            candidate_batch_rows_inserted_this_run +=
                chunk_candidate_batch_rows_inserted;
            candidate_commit_count += 1;
        }
    }

    if persisted_statement_count != parser_state.succeeded
        || persisted_candidate_batch_count != parser_state.succeeded
        || persisted_candidate_factor_count != candidate_pnf_count
        || !candidate_pnf_reopen_complete
    {
        return Err(DbNativeLongDocumentError::IncompleteDurablePartitionDetail(
            format!(
                "candidate persistence statements={persisted_statement_count}/{} batches={persisted_candidate_batch_count}/{} factors={persisted_candidate_factor_count}/{} exact_reopen={candidate_pnf_reopen_complete}",
                parser_state.succeeded,
                parser_state.succeeded,
                candidate_pnf_count,
            ),
        ));
    }

    if !candidate_persistence_reused {
        let expected_candidate_commit_count = bounded_candidate_commit_count(
            parser_state.succeeded,
            candidate_commit_batch_size,
        );
        if candidate_commit_count != expected_candidate_commit_count {
            return Err(DbNativeLongDocumentError::IncompleteDurablePartitionDetail(
                format!(
                    "candidate commit count={candidate_commit_count} expected={expected_candidate_commit_count} batch_size={candidate_commit_batch_size}"
                ),
            ));
        }

        let max_reopen_queries = candidate_commit_count.saturating_mul(3);
        if candidate_postcommit_reopen_query_count > max_reopen_queries {
            return Err(DbNativeLongDocumentError::IncompleteDurablePartitionDetail(
                format!(
                    "candidate reopen queries={candidate_postcommit_reopen_query_count} exceed bounded maximum={max_reopen_queries} commits={candidate_commit_count}"
                ),
            ));
        }
        let product_backed_count =
            candidate_product_reuse_hits_this_run + candidate_product_new_this_run;
        if product_backed_count == persisted_candidate_batch_count {
            let expected_reopen_queries = candidate_commit_count.saturating_mul(2);
            if candidate_postcommit_reopen_query_count != expected_reopen_queries {
                return Err(DbNativeLongDocumentError::IncompleteDurablePartitionDetail(
                    format!(
                        "product-backed candidate reopen queries={candidate_postcommit_reopen_query_count} expected={expected_reopen_queries} commits={candidate_commit_count}"
                    ),
                ));
            }
        }

        let stage = persist_candidate_persistence_stage_receipt_with_client(
            &mut persistence_client,
            &source_revision_ref,
            parser_run_ref,
            persisted_statement_count,
            persisted_candidate_batch_count,
            persisted_candidate_factor_count,
        )?;
        if stage.statement_count != persisted_statement_count
            || stage.batch_count != persisted_candidate_batch_count
            || stage.factor_count != persisted_candidate_factor_count
            || !stage.exact_reopen_validated
        {
            return Err(DbNativeLongDocumentError::IncompleteDurablePartition);
        }
    }

    let candidate_persist_ns = candidate_persist_started.elapsed().as_nanos();

    let reconciliation_started = Instant::now();
    let reconciliation =
        reconcile_source_candidate_semantics(config, &source_revision_ref, parser_run_ref)?;
    let reconciliation_ns = reconciliation_started.elapsed().as_nanos();

    let review_projection_started = Instant::now();
    let reconciliation_review =
        enqueue_reconciliation_review_items_for_parser_run(
            config,
            &source_revision_ref,
            parser_run_ref,
            vec![],
        )?;
    let review_projection_ns = review_projection_started.elapsed().as_nanos();

    let auto_event_started = Instant::now();
    let auto_event =
        discover_scale1_auto_event_proposals(config, &source_revision_ref, parser_run_ref, vec![])?;
    let auto_event_ns = auto_event_started.elapsed().as_nanos();

    let compilation_persist_started = Instant::now();
    let persisted_compilation = if let Some(compilation) = compilation.as_ref() {
        persist_long_document_compilation(config, &document, compilation)?
    } else {
        crate::load_long_document_ingest_receipt(config, &source_revision_ref)?
    };
    let compilation_persist_ns = compilation_persist_started.elapsed().as_nanos();

    let reload_verify_started = Instant::now();

    let reloaded_regions = load_long_document_regions(config, &source_revision_ref)?;
    let (reloaded_source, reloaded_text) = load_generic_text_source(config, &source_revision_ref)?;
    if source != reloaded_source || reloaded_text != canonical_text {
        return Err(DbNativeLongDocumentError::LiteralReloadMismatch);
    }
    if reloaded_regions.len() != structural.structural_region_count
        || persisted_compilation.assignment_count != structural.structural_region_count
        || persisted_compilation.region_count != structural.structural_region_count
        || persisted_compilation.source_region_loss_count != 0
        || persisted_compilation.source_region_loss_count != 0
    {
        return Err(DbNativeLongDocumentError::IncompleteDurablePartition);
    }
    let reload_verify_ns = reload_verify_started.elapsed().as_nanos();
    let finalize_total_ns = finalize_started.elapsed().as_nanos();
    let timings = DbNativeLongDocumentTimings {
        candidate_persistence_reused,
        load_and_validate_ns,
        m12_compile_ns,
        candidate_persist_ns,
        candidate_precommit_write_ns,
        candidate_commit_wait_ns,
        candidate_postcommit_reopen_ns,
        reconciliation_ns,
        review_projection_ns,
        auto_event_ns,
        compilation_persist_ns,
        reload_verify_ns,
        finalize_total_ns,
    };

    Ok(DbNativeLongDocumentReceipt {
        source,
        parser_run_ref: parser_run_ref.to_owned(),
        parser_state: parser_state.clone(),
        total_structural_regions: structural.structural_region_count,
        semantic_eligible_regions: structural.sentence_count,
        parser_success_regions: parser_state.succeeded,
        parser_residual_regions: parser_state.residual,
        unattempted_semantic_regions: parser_state.unattempted_semantic_regions,
        compiled_statement_count,
        candidate_pnf_count,
        persisted_statement_count,
        persisted_candidate_batch_count,
        persisted_candidate_factor_count,
        candidate_pnf_reopen_complete,
        candidate_persistence_reused,
        candidate_product_reuse_hits_this_run,
        candidate_product_new_this_run,
        candidate_product_factor_rows_inserted_this_run,
        source_statement_rows_inserted_this_run,
        candidate_batch_rows_inserted_this_run,
        candidate_commit_batch_size,
        candidate_commit_count,
        candidate_postcommit_reopen_query_count,
        reconciliation,
        reconciliation_review,
        auto_event,
        timings,
        structural_only_regions: persisted_compilation.transport_count,
        source_region_loss_count: persisted_compilation.source_region_loss_count,
        reloaded_regions,
        persisted_compilation,
        canonical_bytes_reload_identically: true,
        every_region_reloaded: true,
        candidate_only: true,
        creates_semantic_authority: false,
        applicability_promoted: false,
        claim_truth_promoted: false,
    })
}

// Match the original lossless compiler's retained error representation,
// not the bare parser job error. No candidate compiler call is needed.
fn retained_parser_residual_error(region:&str,error:Option<&str>)->String{
    GenericSourceCompilerError::from(StatementPnfSpineError::CandidatePnf(
        CandidatePnfError::PersistedParserResidual{span_ref:region.to_owned(),
            error_ref:error.unwrap_or("parser-residual:unspecified").to_owned()})).to_string()
}

/// Strict historical product reopening. All reads share one MVCC snapshot;
/// no installer, completion update, compiler, producer or repair fallback.
/// This is not an assertion of current consumer semantic authority.
pub fn reopen_db_native_long_document_read_only(
    config:&DatabaseConfig,parser_run_ref:&str,
)->Result<serde_json::Value,DbNativeLongDocumentError>{
    use crate::generic_source_content_store::{load_generic_text_source_on_client,envelope_from_retained_content};
    use crate::long_document_ingest_store::{load_structure_with_client,load_regions_on_client,load_ingest_receipt_on_client,reopen_heading_repaired_structure};
    use crate::RegionCompilationDisposition as D;
    use serde_json::json;
    use std::collections::{BTreeMap,BTreeSet};
    let held=|s:&str|DbNativeLongDocumentError::IncompleteDurablePartitionDetail(format!("strict warm held: {s}"));
    let started=Instant::now();
    let mut db=Client::connect(config.database_url(),NoTls).map_err(DbNativeParserError::from)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead)
        .read_only(true).start().map_err(DbNativeParserError::from)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'")
        .map_err(DbNativeParserError::from)?;
    let run=tx.query_opt("SELECT source_revision_ref,status,completed_at IS NOT NULL,
        candidate_only AND NOT creates_semantic_authority AND NOT applicability_promoted AND NOT claim_truth_promoted
        FROM ingest.parser_run WHERE parser_run_ref=$1",&[&parser_run_ref])
        .map_err(DbNativeParserError::from)?.ok_or_else(||held("missing parser run"))?;
    let revision:String=run.get(0);
    if run.get::<_,String>(1)!="complete"||!run.get::<_,bool>(2)||!run.get::<_,bool>(3){
        return Err(held("parser run not durably completed or candidate-only"));
    }
    let (source,text)=load_generic_text_source_on_client(&mut tx,&revision)?;
    let envelope=envelope_from_retained_content(source.clone())?;
    if !envelope.semantic_text_allowed(){return Err(held("not a document content source"));}
    let (legacy,_)=build_plain_text_long_source_with_family(&envelope.source_ref,&envelope.source_revision_ref,
        &envelope.provider_ref,&envelope.acquisition_receipt_ref,envelope.family,None,None,&text)?;
    let structure=load_structure_with_client(&mut tx,&revision)?;
    let document=reopen_heading_repaired_structure(&legacy,&text,&structure)?;
    let regions=load_regions_on_client(&mut tx,&revision)?;
    let compilation=load_ingest_receipt_on_client(&mut tx,&revision)?;
    let snapshot=DbNativeParserSnapshot::load_on_client(&mut tx,parser_run_ref)?;
    if snapshot.source_revision_ref()!=revision||compilation.source_ref!=source.source_ref
        ||regions.len()!=document.regions.len()||compilation.region_count!=regions.len(){
        return Err(held("structural partition or parser source mismatch"));
    }
    let mut jobs=BTreeMap::new();
    for row in tx.query("SELECT region_ref,region_start_char,region_end_char,status,error_ref,
        source_revision_ref=$2 AND candidate_only AND NOT creates_semantic_authority
        AND NOT applicability_promoted AND NOT claim_truth_promoted
        FROM ingest.parser_job WHERE parser_run_ref=$1",&[&parser_run_ref,&revision])
        .map_err(DbNativeParserError::from)?{
        let k:String=row.get(0);
        if !row.get::<_,bool>(5)||jobs.insert(k,(row.get::<_,i64>(1),row.get::<_,i64>(2),
            row.get::<_,String>(3),row.get::<_,Option<String>>(4))).is_some(){return Err(held("foreign parser job"));}
    }
    let stage=load_candidate_persistence_stage_receipt_with_client(&mut tx,&revision,parser_run_ref)?
        .ok_or_else(||held("missing candidate persistence receipt"))?;
    let mut expected=BTreeMap::new();
    let mut residual=0usize;
    let mut sentence_count=0usize;
    let mut seen=BTreeSet::new();
    let chars=text.chars().collect::<Vec<_>>();
    let by_ref=document.regions.iter().map(|r|(r.region_ref.as_str(),r)).collect::<BTreeMap<_,_>>();
    for region in &regions{
        let original=by_ref.get(region.region_ref.as_str()).ok_or_else(||held("foreign assignment"))?;
        if !seen.insert(region.region_ref.as_str())||region.source_ref!=source.source_ref
            ||region.start_char!=original.start_char||region.end_char!=original.end_char
            ||region.parent_region_ref!=original.parent_region_ref{return Err(held("changed assignment coordinates"));}
        if original.kind!=DocumentRegionKind::Sentence{
            if jobs.contains_key(&region.region_ref)||!matches!(&region.disposition,D::StructuralOnly|D::TransportOnly){
                return Err(held("non-sentence semantic assignment"));
            }
            continue;
        }
        sentence_count+=1;
        let (start,end,status,error)=jobs.remove(&region.region_ref).ok_or_else(||held("missing sentence job"))?;
        if u64::try_from(start).ok()!=Some(region.start_char)||u64::try_from(end).ok()!=Some(region.end_char){
            return Err(held("parser span changed"));
        }
        let parser_receipt=format!("db-parser:{parser_run_ref}:{}",region.region_ref);
        match (&region.disposition,status.as_str()){
            (D::CompiledCandidate{statement_ref},"succeeded")=>{
                let start_char=u32::try_from(start).map_err(|_|held("span overflow"))?;
                let end_char=u32::try_from(end).map_err(|_|held("span overflow"))?;
                let literal=chars.get(start_char as usize..end_char as usize).ok_or_else(||held("invalid literal span"))?.iter().collect::<String>();
                let statement=SourceStatementEnvelope{statement_ref:String::new(),document_ref:source.document_ref.clone(),
                    source_revision_ref:revision.clone(),span:ExactSourceSpan{span_ref:region.region_ref.clone(),start_char,end_char},
                    literal_text:literal.clone(),origin:StatementOrigin::InitialIntake,candidate_only:true,
                    creates_semantic_authority:false,applicability_promoted:false,claim_truth_promoted:false};
                if canonical_statement_ref(&statement)!=*statement_ref
                    ||expected.insert(region.region_ref.clone(),(statement_ref.clone(),parser_receipt,literal)).is_some(){
                    return Err(held("changed canonical statement identity"));
                }
            },
            (D::ParserResidual{parser_receipt_ref,error_ref},"residual")=>{
                // Preserve the original recorded residual rather than invent a candidate.
                if parser_receipt_ref!=&parser_receipt||retained_parser_residual_error(&region.region_ref,error.as_deref())!=*error_ref{
                    return Err(held("changed parser residual"));
                }
                residual+=1;
            },
            _=>return Err(held("parser outcome incompatible with assignment")),
        }
    }
    let success=expected.len();
    if !jobs.is_empty()||snapshot.compiled_region_count()!=success||snapshot.residual_region_count()!=residual
        ||compilation.compiled_count!=success||compilation.residual_count!=residual
        ||stage.statement_count!=success||stage.batch_count!=success||sentence_count!=success+residual{
        return Err(held("incomplete exact region coverage"));
    }
    let mut batch_refs=Vec::new();
    let mut expected_batches=BTreeMap::new();
    for row in tx.query("SELECT b.batch_ref,b.statement_ref,b.exact_span_ref,b.parser_receipt_ref,
        s.literal_text,s.document_ref,s.exact_span_ref,
        s.candidate_only AND NOT s.creates_semantic_authority AND NOT s.applicability_promoted AND NOT s.claim_truth_promoted
        FROM pnf.statement_candidate_batch b JOIN corpus.source_statement s USING(statement_ref)
        WHERE s.source_revision_ref=$1 AND b.parser_receipt_ref='db-parser:'||$2||':'||b.exact_span_ref",
        &[&revision,&parser_run_ref]).map_err(DbNativeParserError::from)?{
        let batch:String=row.get(0);let statement:String=row.get(1);let span:String=row.get(2);
        let receipt:String=row.get(3);let literal:String=row.get(4);
        if expected.remove(&span)!=Some((statement.clone(),receipt.clone(),literal))
            ||row.get::<_,String>(5)!=source.document_ref||row.get::<_,String>(6)!=span||!row.get::<_,bool>(7)
            ||expected_batches.insert(batch.clone(),(statement,span,receipt)).is_some(){
            return Err(held("foreign or duplicate candidate batch"));
        }
        batch_refs.push(batch);
    }
    if !expected.is_empty()||batch_refs.len()!=success{return Err(held("missing candidate batches"));}
    let mut factors=0usize;
    // Reuse the actual product/legacy factor inverse; bounded chunks, not M12.
    for chunk in batch_refs.chunks(DEFAULT_CANDIDATE_COMMIT_BATCH_SIZE){
        let (batches,_)=load_candidate_pnf_batches_with_client(&mut tx,chunk)?;
        if batches.len()!=chunk.len(){return Err(held("missing candidate product"));}
        for (key,b) in batches{
            if expected_batches.remove(&key)!=Some((b.statement_ref,b.exact_span_ref,b.parser_receipt_ref))
                ||!b.candidate_only||b.semantic_admission_paid||b.proposition_support_paid||b.applicability_paid||b.claim_truth_paid{
                return Err(held("foreign candidate factor inverse"));
            }
            factors=factors.checked_add(b.factors.len()).ok_or_else(||held("factor count overflow"))?;
        }
    }
    if !expected_batches.is_empty()||factors!=stage.factor_count{return Err(held("candidate factor count differs"));}
    let reconciliation=crate::corpus_reconciliation_store::load_reconciliation_stage_receipt(&mut tx,&revision,parser_run_ref)?
        .ok_or_else(||held("missing retained reconciliation"))?;
    let review=crate::reconciliation_review_store::reopen_default_review_projection(&mut tx,&revision,parser_run_ref)?
        .ok_or_else(||held("missing or incompatible retained review projection"))?;
    let auto=crate::scale1_auto_event_store::reopen_default_auto_stage(&mut tx,&revision,parser_run_ref)?
        .ok_or_else(||held("missing or incompatible retained automatic event projection"))?;
    // Transaction-local user-table tuple counters are distinct from global
    // cumulative stats and from physical WAL/page/index allocation.
    let stats=tx.query_one("SELECT COALESCE(sum(n_tup_ins),0)::bigint,
        COALESCE(sum(n_tup_upd),0)::bigint,COALESCE(sum(n_tup_del),0)::bigint,
        COALESCE(sum(seq_tup_read),0)::bigint,COALESCE(sum(idx_tup_fetch),0)::bigint
        FROM pg_stat_xact_user_tables",&[]).map_err(DbNativeParserError::from)?;
    let ins:i64=stats.get(0);let upd:i64=stats.get(1);let del:i64=stats.get(2);
    let seq:i64=stats.get(3);let idx:i64=stats.get(4);
    if ins!=0||upd!=0||del!=0{return Err(held("read-only transaction observed tuple mutations"));}
    tx.rollback().map_err(DbNativeParserError::from)?;
    Ok(json!({"schema":"slr.strict-warm-reopen.v1","parser_run_ref":parser_run_ref,
        "source_revision_ref":revision,"content_digest_ref":source.content_digest_ref,
        "total_structural_regions":regions.len(),"semantic_eligible_regions":sentence_count,
        "parser_success_regions":success,"parser_residual_regions":residual,
        "persisted_candidate_factor_count":factors,"persisted_candidate_batch_count":success,
        "canonical_bytes_reload_identically":true,"every_region_reloaded":true,
        "candidate_pnf_reopen_complete":true,"candidate_partition_recovered_without_m12":true,
        "candidate_product_new_this_run":0,"candidate_product_factor_rows_inserted_this_run":0,
        "source_statement_rows_inserted_this_run":0,"candidate_batch_rows_inserted_this_run":0,
        "l2_reconciliation_reused":reconciliation.stage_reused,
        "review_projection_reused":review.stage_reused,"auto_event_projection_reused":auto.stage_reused,
        "historical_stage_receipts_reopened":true,"current_consumer_authority_paid":false,
        "strict_read_only_transaction":true,"repair_invoked":false,"writes_database":false,
        "transaction_user_table_stats":{"inserted":ins,"updated":upd,"deleted":del,"seq_tuples_read":seq,"index_tuples_fetched":idx,
            "physical_wal_or_page_write_attribution":false},
        "candidate_only":true,"creates_semantic_authority":false,
        "timing_reopen_total_ns":started.elapsed().as_nanos()}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warm_residual_matches_original_typed_error(){
        let original=GenericSourceCompilerError::StatementPnf(StatementPnfSpineError::CandidatePnf(
            CandidatePnfError::PersistedParserResidual{span_ref:"r".into(),error_ref:"original-failure".into()}));
        let expected=retained_parser_residual_error("r",Some("original-failure"));
        assert_eq!(expected,original.to_string());
        assert_ne!(expected,"original-failure");
        assert_ne!(expected,retained_parser_residual_error("r2",Some("original-failure")));
        assert_eq!(retained_parser_residual_error("r",None),
            retained_parser_residual_error("r",Some("parser-residual:unspecified")));
    }

    #[test]
    fn bounded_commit_count_is_ceiling_division() {
        assert_eq!(bounded_candidate_commit_count(0, 128), 0);
        assert_eq!(bounded_candidate_commit_count(1, 128), 1);
        assert_eq!(bounded_candidate_commit_count(128, 128), 1);
        assert_eq!(bounded_candidate_commit_count(129, 128), 2);
    }

    #[test]
    fn gwb_candidate_commit_geometry_is_bounded() {
        assert_eq!(bounded_candidate_commit_count(6678, 128), 53);
        assert!(bounded_candidate_commit_count(6678, 128) < 6678);
    }

    #[test]
    fn final_receipt_boundary_distinguishes_extraction_from_admission() {
        let state = ParserRunState {
            parser_run_ref: "run".into(),
            queued: 0,
            leased: 0,
            succeeded: 10,
            residual: 2,
            unattempted_semantic_regions: 0,
            complete: true,
        };
        assert!(state.complete);
        assert_eq!(state.succeeded + state.residual, 12);
        assert_eq!(state.unattempted_semantic_regions, 0);
    }
}
