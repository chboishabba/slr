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
    compile_long_document_lossless_for_document_ref, complete_parser_run,
    discover_scale1_auto_event_proposals, enqueue_parser_regions_with_content_reuse,
    enqueue_reconciliation_review_items_for_parser_run, install_candidate_pnf_schema,
    install_statement_trace_schema, load_generic_source_envelope, load_generic_text_source,
    load_long_document_regions, load_long_document_structure, persist_generic_text_source,
    persist_long_document_compilation, persist_long_document_structure,
    reconcile_source_candidate_semantics, start_parser_run,
    CandidatePnfStoreError, CorpusReconciliationError, CorpusReconciliationReceipt, DatabaseConfig,
    DbNativeParserError, DbNativeParserSnapshot, GenericSourceCompilerError,
    GenericSourceContentStoreError, LongDocumentIngestStoreError, ParserRegionJobSpec,
    ParserRunReceipt, ParserRunState, PersistedGenericSourceContent,
    PersistedLongDocumentIngestReceipt, PersistedLongDocumentRegion, PlainTextDocumentAdapterError,
    PlainTextSegmentationReceipt, ReconciliationReviewError, ReconciliationReviewReceipt,
    Scale1AutoEventError, Scale1AutoEventReceipt,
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

fn check_exact_candidate_reopen(
    candidate:&crate::StatementCandidatePnf,
    reopened:&crate::candidate_pnf_store::PersistedCandidatePnfBatch,
)->Result<(),DbNativeLongDocumentError>{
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

    Ok(())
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
    let progress=sensiblaw_core::progress::Progress::new("finalizer-source","stages",None);
    let verify_full=std::env::var("SLR_FINALIZER_VERIFY_FULL").as_deref()==Ok("1");
    let load_started = Instant::now();
    let parser_state = complete_parser_run(config, parser_run_ref)?;
    let source_revision_ref:String={
        let mut db=Client::connect(config.database_url(),NoTls).map_err(CandidatePnfStoreError::from)?;
        db.query_one("SELECT source_revision_ref FROM ingest.parser_run WHERE parser_run_ref=$1",
            &[&parser_run_ref]).map_err(CandidatePnfStoreError::from)?.get(0)
    };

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
    {
        return Err(DbNativeLongDocumentError::IncompleteSemanticAttemptCoverage);
    }

    // Candidate stage reuse precedes any token load or M12 factor
    // reconstruction. Keep an explicit cold comparator for acceptance.
    install_statement_trace_schema(config)?;
    install_candidate_pnf_schema(config)?;
    let recovered=if parser_state.residual==0
        && !verify_full{
        progress.phase("finalizer-candidate-recovery","stages",None,0,"verify original candidate stage and region binding; no token payload");
        crate::long_document_ingest_store::recover_completed_candidate_partition(
            config,&document,&canonical_text,&source.document_ref,parser_run_ref)?
    }else{None};
    if let Some((persisted_compilation,factor_count))=recovered{
        let load_and_validate_ns=load_started.elapsed().as_nanos();
        eprintln!("[finalize] retained {} candidates / {} factors; parser token reopen=0; M12 evaluations=0",
            parser_state.succeeded,factor_count);
        let phase=Instant::now();
        progress.phase("finalizer-l2","stages",None,0,"original reconciliation");
        let reconciliation=reconcile_source_candidate_semantics(config,&source_revision_ref,parser_run_ref)?;
        let reconciliation_ns=phase.elapsed().as_nanos();
        let phase=Instant::now();
        progress.phase("finalizer-review","stages",None,0,"review projection");
        let reconciliation_review=enqueue_reconciliation_review_items_for_parser_run(
            config,&source_revision_ref,parser_run_ref,vec![])?;
        let review_projection_ns=phase.elapsed().as_nanos();
        let phase=Instant::now();
        progress.phase("finalizer-event","stages",None,0,"candidate event discovery");
        let auto_event=discover_scale1_auto_event_proposals(config,&source_revision_ref,parser_run_ref,vec![])?;
        let auto_event_ns=phase.elapsed().as_nanos();
        let phase=Instant::now();
        let reloaded_regions=load_long_document_regions(config,&source_revision_ref)?;
        let (reloaded_source,reloaded_text)=load_generic_text_source(config,&source_revision_ref)?;
        if source!=reloaded_source||canonical_text!=reloaded_text{
            return Err(DbNativeLongDocumentError::LiteralReloadMismatch);
        }
        if reloaded_regions.len()!=document.regions.len()||
            persisted_compilation.region_count!=document.regions.len()||
            persisted_compilation.assignment_count!=document.regions.len()||
            persisted_compilation.compiled_count!=parser_state.succeeded||
            persisted_compilation.residual_count!=0||persisted_compilation.source_region_loss_count!=0{
            return Err(DbNativeLongDocumentError::IncompleteDurablePartition);
        }
        let reload_verify_ns=phase.elapsed().as_nanos();
        let timings=DbNativeLongDocumentTimings{candidate_persistence_reused:true,load_and_validate_ns,
            m12_compile_ns:0,candidate_persist_ns:0,candidate_precommit_write_ns:0,candidate_commit_wait_ns:0,
            candidate_postcommit_reopen_ns:0,reconciliation_ns,review_projection_ns,auto_event_ns,
            compilation_persist_ns:0,reload_verify_ns,finalize_total_ns:finalize_started.elapsed().as_nanos()};
        progress.finish("complete","candidate stage recovered and downstream receipts reopened");
        return Ok(DbNativeLongDocumentReceipt{source,parser_run_ref:parser_run_ref.into(),parser_state:parser_state.clone(),
            total_structural_regions:structural.structural_region_count,semantic_eligible_regions:structural.sentence_count,
            parser_success_regions:parser_state.succeeded,parser_residual_regions:0,unattempted_semantic_regions:0,
            compiled_statement_count:parser_state.succeeded,candidate_pnf_count:factor_count,
            persisted_statement_count:parser_state.succeeded,persisted_candidate_batch_count:parser_state.succeeded,
            persisted_candidate_factor_count:factor_count,candidate_pnf_reopen_complete:true,candidate_persistence_reused:true,
            candidate_product_reuse_hits_this_run:0,candidate_product_new_this_run:0,
            candidate_product_factor_rows_inserted_this_run:0,source_statement_rows_inserted_this_run:0,
            candidate_batch_rows_inserted_this_run:0,candidate_commit_batch_size,candidate_commit_count:0,
            candidate_postcommit_reopen_query_count:0,reconciliation,reconciliation_review,auto_event,timings,
            structural_only_regions:document.regions.len()-structural.sentence_count,source_region_loss_count:0,
            reloaded_regions,persisted_compilation,canonical_bytes_reload_identically:true,every_region_reloaded:true,
            candidate_only:true,creates_semantic_authority:false,applicability_promoted:false,claim_truth_promoted:false});
    }
    if std::env::var("SLR_FINALIZER_REQUIRE_REUSE").as_deref()==Ok("1"){
        return Err(DbNativeLongDocumentError::IncompleteDurablePartitionDetail(
            "warm resume requires a complete exact-reopened residual-free candidate stage; refusing full compilation".into()));
    }
    progress.phase("finalizer-full-compiler","regions",Some(parser_state.succeeded+parser_state.residual),0,"original full compiler path");
    let snapshot=DbNativeParserSnapshot::load(config,parser_run_ref)?;
    if snapshot.source_revision_ref()!=source_revision_ref||
        snapshot.compiled_region_count()!=parser_state.succeeded||snapshot.residual_region_count()!=parser_state.residual{
        return Err(DbNativeLongDocumentError::IncompleteSemanticAttemptCoverage);
    }

    let load_and_validate_ns = load_started.elapsed().as_nanos();

    // Compile against the canonical corpus.document identity used by the
    // durable statement trace, not merely the logical source_ref.
    let m12_started = Instant::now();
    let compilation = compile_long_document_lossless_for_document_ref(
        &snapshot,
        &document,
        &source.document_ref,
        &canonical_text,
        &format!("db-parser:{parser_run_ref}"),
    )?;
    let m12_compile_ns = m12_started.elapsed().as_nanos();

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
            && receipt.factor_count == compilation.candidate_pnf_count
            && receipt.exact_reopen_validated
            && receipt.candidate_only
            && !receipt.creates_semantic_authority
            && !receipt.applicability_promoted
            && !receipt.claim_truth_promoted
    });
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

    if verify_full && candidate_persistence_reused {
        progress.phase("finalizer-full-candidate-reopen","batches",Some(compilation.compiled.len()),0,
            "independent reconstruction compared with stored batches; no candidate writes");
        let started=Instant::now();
        let mut verified=0usize;
        for chunk in compilation.compiled.chunks(candidate_commit_batch_size){
            let refs=chunk.iter().map(canonical_candidate_pnf_batch_ref).collect::<Vec<_>>();
            let (mut reopened,queries)=load_candidate_pnf_batches_with_client(&mut persistence_client,&refs)?;
            candidate_postcommit_reopen_query_count+=queries;
            for (candidate,reference) in chunk.iter().zip(refs){
                let batch=reopened.remove(&reference).ok_or(CandidatePnfStoreError::ExistingBatchConflict)?;
                check_exact_candidate_reopen(candidate,&batch)?;
                verified+=1;
            }
            if !reopened.is_empty(){return Err(CandidatePnfStoreError::ExistingBatchConflict.into());}
            progress.update(verified,"stored factor equality checked");
        }
        if verified!=parser_state.succeeded{return Err(DbNativeLongDocumentError::IncompleteDurablePartition);}
        candidate_postcommit_reopen_ns=started.elapsed().as_nanos();
    }

    if !candidate_persistence_reused {
        // M12 has already compiled the exact successful region products.
        // Do not regenerate the same PNF or rescan Unicode prefixes here.
        let candidates = &compilation.compiled;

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

                check_exact_candidate_reopen(candidate,&reopened)?;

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
        || persisted_candidate_factor_count != compilation.candidate_pnf_count
        || !candidate_pnf_reopen_complete
    {
        return Err(DbNativeLongDocumentError::IncompleteDurablePartitionDetail(
            format!(
                "candidate persistence statements={persisted_statement_count}/{} batches={persisted_candidate_batch_count}/{} factors={persisted_candidate_factor_count}/{} exact_reopen={candidate_pnf_reopen_complete}",
                parser_state.succeeded,
                parser_state.succeeded,
                compilation.candidate_pnf_count,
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

    let compilation_persist_started = Instant::now();
    let persisted_compilation = persist_long_document_compilation(config, &document, &compilation)?;
    let compilation_persist_ns = compilation_persist_started.elapsed().as_nanos();

    progress.phase("finalizer-l2","stages",None,0,"original reconciliation");
    let reconciliation_started = Instant::now();
    let reconciliation =
        reconcile_source_candidate_semantics(config, &source_revision_ref, parser_run_ref)?;
    let reconciliation_ns = reconciliation_started.elapsed().as_nanos();

    progress.phase("finalizer-review","stages",None,0,"review projection");
    let review_projection_started = Instant::now();
    let reconciliation_review =
        enqueue_reconciliation_review_items_for_parser_run(
            config,
            &source_revision_ref,
            parser_run_ref,
            vec![],
        )?;
    let review_projection_ns = review_projection_started.elapsed().as_nanos();

    progress.phase("finalizer-event","stages",None,0,"candidate event discovery");
    let auto_event_started = Instant::now();
    let auto_event =
        discover_scale1_auto_event_proposals(config, &source_revision_ref, parser_run_ref, vec![])?;
    let auto_event_ns = auto_event_started.elapsed().as_nanos();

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
        || !compilation.source_coverage_complete()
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

    progress.finish("complete","original compiler and downstream receipts checked");
    Ok(DbNativeLongDocumentReceipt {
        source,
        parser_run_ref: parser_run_ref.to_owned(),
        parser_state: parser_state.clone(),
        total_structural_regions: structural.structural_region_count,
        semantic_eligible_regions: structural.sentence_count,
        parser_success_regions: parser_state.succeeded,
        parser_residual_regions: parser_state.residual,
        unattempted_semantic_regions: parser_state.unattempted_semantic_regions,
        compiled_statement_count: compilation.compiled_statement_count,
        candidate_pnf_count: compilation.candidate_pnf_count,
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
        structural_only_regions: compilation.transport_or_nonsemantic_region_count,
        source_region_loss_count: compilation.source_region_loss_count,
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

#[cfg(test)]
mod tests {
    use super::*;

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
