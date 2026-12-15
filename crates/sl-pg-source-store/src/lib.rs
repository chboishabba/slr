mod official_primary_manifestation_document_pnf_overlap;
pub use official_primary_manifestation_document_pnf_overlap::*;
mod official_primary_manifestation_coverage_domain;
pub use official_primary_manifestation_coverage_domain::*;
mod workbench_projection;
pub use workbench_projection::*;
mod cache_first;
mod chat_source_store;
mod chat_source_fold;
mod chronology_contestation_store;
mod candidate_pnf;
mod relational_interlingua;
mod relational_interlingua_store;
mod relational_family;
pub use relational_family::*;
mod scoped_soft_type;
mod bounded_repair_assessment;
mod runtime_witness_certificate;
mod repair_vector;
mod investigation_acquisition;
mod investigation_acquisition_store;
mod candidate_pnf_store;
mod corpus_reconciliation_store;
mod reconciliation_review_store;
mod reconciliation_materialization;
mod scale1_auto_event_store;
mod context_federation;
mod discovery_identity_baseline;
mod event_discovery_store;
mod gwb_ambiguity_state;
mod gwb_campaign_commit;
mod gwb_chronology_capstone;
mod gwb_hop_ledger;
mod discovery_lineage;
mod latent_world;
mod legal_ir_materialization;
mod m13_empirical_schema;
mod non_novel_identity_alias;
mod operational_state_store;
mod proposition_rows;
mod reviewed_pnf;
mod reviewed_source_expansion;
mod review_workstation_store;
mod native_antecedent_review;
mod native_antecedent_frontier;
mod native_antecedent_named_topic;
mod native_source_local_consumer;
mod numeric_pnf_native;
mod numeric_pnf_operator;
mod numeric_pnf_source_bridge;
mod numeric_pnf_owner;
mod numeric_pnf_sql;
mod numeric_pnf_parser_plan;
mod numeric_pnf_parser_store;
mod native_lexical_storage_audit;
mod parser_annotation_storage;
mod source_report_routing_store;
mod source_report_candidate_delta;
mod source_report_acquisition;
mod source_report_campaign_import;
mod source_report_route_index;
mod source_report_provider_records;
mod source_report_registered_work;
mod native_h9_provider;
pub use native_h9_provider::*;
mod indexed_jmd_checkpoint;
pub use indexed_jmd_checkpoint::*;
pub use source_report_registered_work::{NativeJmdIssuerFence,check_native_jmd_issuer,read_issuer_compatible_jmd_product,read_issuer_existing_jmd_application,read_issuer_jmd_artifacts,issue_native_jmd_application,catchup_native_registered_source_work,next_indexed_registered_catchup_operation,nominate_native_registered_demand,nominate_native_represented_source_work,inspect_native_registered_source_work,read_registered_factory_work_tx,read_registered_factory_campaign_work_tx,record_native_registered_source_work_wake,record_native_registered_jmd_referee,record_native_registered_jmd_referee_guarded,record_native_registered_jmd_checked_product,record_native_registered_jmd_available_product,read_native_registered_jmd_checked_product};
pub use source_report_provider_records::{read_native_candidate_provider_record,read_native_candidate_provider_records,record_native_candidate_provider_record,initialize_native_provider_workset,inspect_native_provider_workset,complete_native_provider_workset_key,audit_native_provider_workset,NativeProviderWorksetSession,inspect_native_source_representation,reopen_active_provider_workset_binding,reopen_provider_workset_binding,next_deferred_provider_operation,next_indexed_affected_numeric_operation,next_indexed_affected_recurrent_operation,next_indexed_mp_catchup_operation,next_indexed_mp_catchup_delta,inspect_deferred_provider_worksets};
pub use source_report_route_index::{adopt_native_candidate_campaign,read_native_candidate_route_workset,read_native_candidate_route_origins,read_native_candidate_adopted_residuals,read_native_candidate_adopted_record,extend_native_candidate_scope};
pub use source_report_campaign_import::*;
pub use source_report_acquisition::{reserve_native_candidate_acquisition,record_native_candidate_acquisition,reopen_native_candidate_acquisition,reopen_native_candidate_acquisition_operation,inspect_unfinished_native_candidate_acquisition,inspect_native_campaign_parser_membership,inspect_native_indexed_pg_preflight,read_native_acquisition_render,record_native_acquisition_render};
pub use source_report_candidate_delta::{initialize_native_candidate_campaign,inspect_native_candidate_campaign,reopen_native_candidate_campaign_step,read_native_candidate_campaign_neighbourhood,install_native_source_candidate_delta,read_native_source_candidate_neighbours,reopen_native_source_candidate_delta,advance_native_represented_source};
pub use source_report_routing_store::{persist_native_report_routing,with_persisted_report_routing_reader,with_persisted_report_review_routing,inspect_native_report_routing_delta,inspect_native_report_source_edit,inspect_native_report_source_edit_payload,inspect_native_report_state_capsule,expand_native_report_state_capsule,inspect_consumer_formal_frontier,inspect_joint_registered_frontier,inspect_native_authority_debt,inspect_consumer_formal_route_demands,inspect_authenticated_consumer_formal_payment,record_recursive_formal_wake,record_recursive_formal_wake_checked,inspect_recursive_formal_wakes,inspect_recursive_formal_wake,revalidate_recursive_query_licence,withdraw_recursive_query_licence};
pub use parser_annotation_storage::install_parser_annotation_storage;
pub use native_lexical_storage_audit::{inspect_native_lexical_storage,PgAllocationObserver};
mod numeric_pnf_pipeline;
mod native_batch_moments;
pub use native_batch_moments::{NativeBatchMomentIndex,migrate_native_batch_moment_index,inspect_native_indexed_batch_moments,inspect_native_mp_source_coverage};
mod numeric_pnf_identity_audit;
mod numeric_pnf_endpoint_replay;
pub use numeric_pnf_endpoint_replay::{prepare_native_endpoint_replay,NativeEndpointReplaySession,NativeEndpointReplayError};
mod statement_pnf_spine;
mod generic_source_compiler;
mod source_candidate_persistence;
mod whisperx_source_adapter;
mod tircorder_session_bridge;
mod transcript_chat_correspondence;
mod mixed_source_review;
mod correspondence_review_store;
mod wikidata_ontology_review;
mod epistemic_deliberation;
mod epistemic_deliberation_store;
pub use epistemic_deliberation_store::{
    DeliberationSourceSeal, DeliberationEventAnchor, DeliberationSourceInput, PersistedDeliberation, DeliberationStoreError,
    DELIBERATION_SIDECAR_SQL, validate_deliberation_source_seals,
    validate_deliberation_event_anchors,
    persist_deliberation_diagnostic, persist_deliberation_from_source_inputs,
    persist_deliberation_source_replay_json,
    load_deliberation_diagnostic_scoped,
    apply_deliberation_diagnostic_review,
};
pub use epistemic_deliberation::{
    assess_deliberation, project_s29_diagnostic_review_item,
    DeliberationAssessment, DeliberationError, DeliberationEvent,
    DeliberationHold, DeliberationJudgement, DeliberationKind,
    DeliberationPacket, DELIBERATION_SCHEMA,
};
mod jmail_adapter;
mod plain_text_document_adapter;
mod long_document_ingest_store;
mod generic_source_content_store;
mod long_document_pipeline;
mod db_native_parser;
mod db_native_long_document;
mod statement_trace_store;

pub use chronology_contestation_store::{
    install_chronology_contestation_schema, load_claims_for_event,
    load_contestation_relations_for_claims, load_proposition_roots_for_claims,
    load_temporal_assertions_for_event,
    persist_claim_leaf, persist_contestation_relation, persist_event_claim_link,
    persist_event_temporal_link, persist_proposition_root, persist_temporal_assertion,
    ChronologyContestationStoreError, EventClaimLink, EventTemporalLink,
};
pub use chat_source_store::{
    install_chat_source_schema, load_chat_archive_export_jsonl,
    load_chat_message_source, load_chat_messages_for_conversation,
    materialize_chat_statement, persist_chat_archive_message,
    canonical_chat_statement_span_ref, compile_and_persist_chat_selections,
    prepare_chat_selection_parser_run, compile_and_persist_chat_from_parser_run,
    ChatArchiveExportRow, ChatSourceStoreError, PersistedChatMessageSource,
    CHAT_ARCHIVE_EXPORT_SCHEMA,
};
pub use cache_first::{
    resolve_cache_first, AcquiredSourceBundle, CacheFirstAcquirer, CacheFirstError,
    CacheFirstResolution, CacheLookupDemand, CachedResolvedDocument,
    ExactResolutionReceiptOwned, ResolvedExternalDocumentOwned,
};
pub use investigation_acquisition_store::{
    INVESTIGATION_ACQUISITION_SQL, DurableAcquisitionQueue,
    InvestigationStoreError, persist_acquisition_queue,
    load_acquisition_queue, persist_acquisition_update, AcquisitionLifecycle, load_acquisition_lifecycle,
};
pub use investigation_acquisition::{
    RecordAvailability, AccessDisposition, EvidenceIndependence,
    DuplicateRelation, AcquisitionObligation, AcquisitionRouteCandidate,
    AcquisitionPriorityReceipt, AcquisitionUpdate,
    SelectiveReopeningReceipt, InvestigationAcquisitionError, PotentialReopeningCone,
    obligation_from_residual, weakly_dominates,
    acquisition_pareto_frontier, apply_acquisition_update,
    route_frontier_dispositions, potential_reopening_cone,
    selective_reopening,
};
pub use repair_vector::{
    RepairConsumerOutcome, RepairVectorEntry, RepairVectorConsumerReceipt,
    RepairVectorReceipt, RepairVectorError, assess_repair_vector,
};
pub use runtime_witness_certificate::{
    RuntimeWitnessKind, RuntimeWitnessCertificate, CheckedRuntimeWitness,
    RuntimeWitnessError, validate_runtime_witness, require_witness,
};
pub use bounded_repair_assessment::{
    BoundedRepairCandidate, BoundedRepairAssessment,
    RepairAssessmentError, assess_bounded_repair,
};
pub use scoped_soft_type::{
    ScopedIncidence, SingleValueContract, ScopedPairEvidence,
    ContractResult, ScopedContractReceipt, SoftTypeError,
    evaluate_single_value_contract,
};
pub use relational_interlingua_store::{
    RELATIONAL_COMPARISON_SQL, DurableRelationalComparison,
    DurableRelationalError, persist_relational_comparison,
    load_relational_comparison,
};
pub use relational_interlingua::{
    RELATIONAL_INTERLINGUA_SCHEMA, STRICT_RELATIONAL_INTERLINGUA_SCHEMA, SourceFamily as RelationalSourceFamily, RelationalObservation,
    RoleBinding, RoleTypeHypothesis, RoleTypeDemand, ObservationContext,
    Polarity, RelationalConsumer,
    LicensedAlignment, AlignmentDirection, ComparisonFinding,
    ResidualKind, ComparisonResidual, RelationalComparison,
    RelationalComparisonError, observation_from_candidate_pnf,
    observation_from_native_wikidata,
    compare_relational_observations, compare_relational_observations_strict,
};
pub use candidate_pnf::{
    CandidatePnfBatch, CandidatePnfError, CandidatePnfFactor, CandidatePnfProducer,
    CandidatePnfRole, ExactSourceSpan, IndexedSpacyTsvAdapter, SpacyTsvAdapter,
};
pub use candidate_pnf_store::{
    canonical_candidate_pnf_batch_ref, install_candidate_pnf_schema,
    load_candidate_pnf_batch, load_candidate_pnf_batches_for_statement,
    persist_statement_candidate_pnf, CandidatePersistenceStageReceipt,
    CandidatePnfStoreError, PersistedCandidatePnfBatch,
    CANDIDATE_PNF_COMPILER_REF, CANDIDATE_PNF_SCHEMA_SQL,
};
pub use corpus_reconciliation_store::{
    install_corpus_reconciliation_schema, reconcile_source_candidate_semantics,
    CorpusReconciliationError, CorpusReconciliationReceipt,
    CorpusReconciliationWork, CORPUS_RECONCILIATION_SCHEMA_SQL,
};
pub use reconciliation_review_store::{
    enqueue_reconciliation_review_items,
    enqueue_reconciliation_review_items_for_parser_run,
    ReconciliationReviewError, ReconciliationReviewReceipt,
};
pub use reconciliation_materialization::{
    install_reconciliation_materialization_schema,
    materialize_accepted_reconciliation_proposition,
    ReconciliationMaterializationError,
    ReviewedReconciliationPropositionReceipt,
    RECONCILIATION_MATERIALIZATION_SCHEMA_SQL,
};
pub use scale1_auto_event_store::{
    discover_scale1_auto_event_proposals, Scale1AutoEventError,
    Scale1AutoEventReceipt, SCALE1_AUTO_EVENT_SCHEMA_SQL,
};
pub use context_federation::{
    bounded_wikidata_relation_type, mabo_wikidata_property_ref,
    materialize_reviewed_context_edges, review_bounded_wikidata_candidate,
    review_mabo_wikidata_candidate, review_persisted_source_context, reviewed_context_edge, ContextFederationError,
    ContextMaterializationReceipt, ContextReviewDecision, ReviewedContextEdge, SourceFamily,
};
pub use gwb_chronology_capstone::{
    load_gwb_chronology_capstone_manifest, materialize_gwb_chronology_capstone,
    GwbChronologyCapstoneError, GwbChronologyCapstoneManifest,
    GwbChronologyCapstoneReceipt, GwbClaimLeaf, GwbClaimLeafKind,
    GwbClaimReviewState, GwbContestationRelation,
    GwbContestationRelationKind, GwbPropositionRoot, GwbReviewedEventJoin,
    GwbReviewedStatement, GwbReviewAction, GwbReviewItem, GwbReviewItemKind,
    GwbReviewStatus, GwbStatementDisposition, GwbStatementOrigin,
    GwbTemporalAssertion, GwbTemporalForm, GWB_CAPSTONE_SCHEMA,
};
pub use gwb_campaign_commit::{
    materialize_gwb_campaign_commit, GwbCampaignCommitError, GwbCampaignCommitInput,
    GwbCampaignCommitReceipt,
};
pub use gwb_ambiguity_state::{
    close_gwb_ambiguity_residuals, gwb_ambiguity_state_row,
    load_open_gwb_ambiguity_residuals, materialize_gwb_ambiguity_residuals,
    GwbAmbiguityMaterializationReceipt, GwbAmbiguityStateError,
    GwbAmbiguityStateInput, GwbAmbiguityStateRow,
};
pub use gwb_hop_ledger::{
    gwb_hop_ledger_row, load_gwb_hops, load_gwb_reviewed_move_refs,
    load_latest_gwb_hop,
    materialize_gwb_hop,
    GwbHopLedgerError, GwbHopLedgerInput, GwbHopLedgerMaterializationReceipt,
    GwbHopLedgerRow,
};
pub use discovery_identity_baseline::{
    collapse_discovery_campaign_identity_classes, collapse_discovery_identity_baseline,
    load_discovery_campaign_identity_classes, load_discovery_identity_baseline,
    DiscoveryCampaignIdentityRow, DiscoveryIdentityBaseline, DiscoveryIdentityBaselineError,
    DiscoveryIdentityBaselineRow,
};
pub use event_discovery_store::{
    install_event_discovery_schema, load_event_assembly_receipt,
    load_event_join_proposal, load_pending_event_join_proposals,
    materialize_accepted_event_join, persist_event_join_proposal,
    persist_event_join_proposal_with_review, EventDiscoveryStoreError,
};
pub use discovery_lineage::{
    discovery_lineage_row, materialize_discovery_lineage, DiscoveryLineageError,
    DiscoveryLineageInput, DiscoveryLineageMaterializationReceipt, DiscoveryLineageRow,
};
pub use latent_world::{
    audit_latent_world_graph, inspect_registered_execution_closure, load_latent_world_rows, load_latent_world_rows_with_budget,
    load_latent_world_rows_with_context_revision_slice, ContextRevisionWorldSlice,
    LatentWorldBudget, LatentWorldEdgeRow, LatentWorldError, LatentWorldRows,
};
pub use m13_empirical_schema::*;
pub use legal_ir_materialization::{
    materialize_reviewed_proposition_support, LegalIrMaterializationError, MaterializedLegalIrRefs,
    ReviewedPropositionSupport,
};
pub use non_novel_identity_alias::{
    identity_alias_row, materialize_non_novel_identity_aliases, NonNovelIdentityAliasError,
    NonNovelIdentityAliasInput, NonNovelIdentityAliasMaterializationReceipt,
    NonNovelIdentityAliasRow,
};
pub use operational_state_store::{
    install_operational_state_schema, load_operational_event,
    load_operational_events_for_date, load_operational_outstanding_for_date,
    load_operational_outstanding_state,
    load_operational_semantic_links_for_event,
    load_operational_semantic_links_for_target, load_statibaker_activity_ledger,
    materialize_statibaker_activity_ledger, persist_operational_event,
    persist_operational_outstanding_state, persist_operational_semantic_link,
    validate_statibaker_ledger,
    OperationalStateStoreError, StatiBakerActivityEvent, StatiBakerActivityLedger,
    StatiBakerLedgerProvenance, StatiBakerOperationalImportReceipt,
};
pub use proposition_rows::{
    load_mabo_proposition_rows, load_proposition_rows, PropositionObservationRow, PropositionRows,
    register_formal_proposition_preimage, retain_formal_proposition_preimage, load_formal_proposition_preimage,
    reopen_reviewed_factor_proposition, register_reviewed_factor_proposition, ReopenedReviewedProposition,
};
pub use reviewed_pnf::{
    materialize_reviewed_pnf_revision, validate_reviewed_pnf_revision,
    ReviewedPnfMaterializationError, ReviewedPnfMaterializationReceipt, ReviewedPnfRevision,
    ReviewedPnfValidationError,
};
pub use numeric_pnf_parser_store::{
    persist_original_numeric_parser_plan,
    NumericParserStoreError, NumericParserStoreReceipt,
};
pub use numeric_pnf_identity_audit::{
    dispatch_indexed_registered_numeric,dispatch_indexed_registered_numeric_after,dispatch_indexed_registered_numeric_checked_after,
    dispatch_registered_numeric_source_checked_after, inspect_registered_numeric_source_frontier,
    audit_original_numeric_identity_for_source_answer, certify_original_focus_identity, NativeFocusIdentityCertification,
    reuse_original_binding_and_identity_owners, OriginalOwnerReuseReceipt,
    inspect_native_corpus_storage_budget, inspect_native_source_report_inputs, inspect_native_source_report_window, visit_native_source_report_windows, with_native_source_report_window_reader, with_native_source_report_reference_reader, inspect_original_source_name_demands, inspect_original_source_page_demands, inspect_original_region_name_demands, inspect_original_source_region_panel, publish_native_source_relation_prefix, reopen_native_original_relation_packet, reopen_native_original_relation_packet_with_focus, compare_native_original_relation_reference, query_native_original_relations, query_native_original_predicates_with_moments, query_native_source_report_with_moments, query_native_source_report_with_moments_and_delta, query_native_source_report_with_delta, materialize_native_candidate_delta_moments, materialize_native_candidate_delta_panel, materialize_native_candidate_delta_panel_if_needed, materialize_native_registered_source_panel,audit_native_registered_source_mp_features, compare_native_source_report_discovery, query_native_recorded_action_roles, query_native_recorded_factor_consumer, query_native_recorded_factor_consumer_incremental, record_native_identity_projection, record_native_identity_projection_checked, query_native_demand_fibre, probe_authenticated_native_query_admission,
    NativeNumericAuditError, NativeNumericIdentityAudit,
    NumericDemandWorldStatus, NativeNumericRetractionReceipt,
    retract_original_numeric_identity_for_source_answer,
    transport_original_numeric_candidates_for_source_answer, NativeNumericCandidateTransportReceipt,
    transport_original_numeric_candidates_for_source_answer_with_partition, NativePartitionWakeReceipt,
};
pub use numeric_pnf_pipeline::{
    compile_direct_numeric_candidates,inspect_direct_numeric_source_slice,stage_direct_numeric_source_slice,
    DirectNumericCandidateSlice,DirectNumericSentenceCandidate,DirectNumericStagingReceipt,
    run_native_numeric_exact_source_slice, run_native_numeric_prefix_slice, deterministic_numeric_run_ref,
    NumericPipelineError, NumericPipelineReceipt,
};
pub use numeric_pnf_parser_plan::{
    plan_original_native_numeric_parser, NativeNumericParserTokenPlan,
    NativeNumericParserEntityPlan,
    NativeNumericParserSentencePlan, NativeNumericParserPlan,
    NumericParserPlanError,
};
pub use numeric_pnf_sql::{
    publish_original_numeric_sentence, read_original_numeric_candidate_fibre,
    NumericMdlWeights,
    NumericPublishedSentence, NumericSentenceLease, NumericSqlError,
};
pub use numeric_pnf_owner::{
    NumericOwnerKey, NumericOwnerRuntime,
    NumericOwnerWorkReceipt, NumericWorkBudget,
};
pub use numeric_pnf_source_bridge::{
    load_exact_native_numeric_evidence, prepare_native_prefix_recovery, publish_native_prefix_heading_repair,
    NativePrefixRecoveryReceipt, NativeNumericSourceError,
    OriginalNativeNumericEvidence, OriginalNumericSentenceFibre,
    OriginalNumericRawToken, OriginalNumericRawEntity,
};
pub use numeric_pnf_operator::{
    compose_numeric_sentence_native, strict_numeric_digest,
    validate_native_numeric_sentence_closure,
    NativeDemand, NativeFactor, NativeObject, NativeSentenceClosure,
    NativeSentenceMeasure, NativeSlot, NumericDigestValue,
    NumericOperatorError, NumericOperatorLexicon, NumericToken,
};
pub use numeric_pnf_native::{
    checked_numeric_proposal_owner, reduce_canonical, typed_canonical_sha256,
    CandidateFibre, DependencyMode,
    NativeManifest, NativeReduction, NativeWorkCounter, NumericPnfError,
};
pub use native_source_local_consumer::{
    compile_native_source_local_answer, evaluate_native_source_local_replay,
    NativeSourceLocalAnswer, NativeSourceAnswerReplay,
};
pub use native_antecedent_named_topic::{
    derive_native_named_topic, NamedTopicMention, NativeNamedTopicInference,
    NativeNamedTopicError, NAMED_TOPIC_POLICY,
};
pub use native_antecedent_frontier::{
    native_antecedent_frontier, native_antecedent_parser_runs,
    NativeAntecedentFrontier, NativeAntecedentFrontierError,
    NativeCandidateNomination, NativeParserRunCoverage,
};
pub use native_antecedent_review::{
    inspect_native_antecedent_review, prepare_native_antecedent_review,
    validate_native_antecedent_candidate, NativeAntecedentReviewError,
    NativeAntecedentReviewInspection, NativeAntecedentReviewProposal,
    NativeAntecedentSourceCandidate, NativeReviewSentence, NativeSourceMention,
    NativeSourceSpan,
};
pub use review_workstation_store::{
    apply_persisted_review_command, install_review_workstation_schema,
    load_review_queue, load_review_item, persist_review_item, persist_review_receipt,
    inspect_source_report_review_frontier,
    ReviewWorkstationStoreError,
};
pub use sensiblaw_core::review_workstation::{
    ReviewAction, ReviewCommand, ReviewEffect, ReviewItem, ReviewReceipt, ReviewStatus,
};
pub use reviewed_source_expansion::{
    load_reviewed_context_expansion_sources,
    load_reviewed_context_source_revision_coordinates,
    load_reviewed_source_expansion_rows,
    materialize_reviewed_context_expansion, materialize_reviewed_source_expansions,
    reviewed_source_expansion_row,
    ReviewedContextSourceRevisionCoordinate, ReviewedSourceExpansionError,
    ReviewedSourceExpansionInput, ReviewedSourceExpansionMaterializationReceipt,
    ReviewedSourceExpansionRow,
};
pub use statement_pnf_spine::{
    compile_initial_intake_statement, compile_research_reentry_statement,
    compile_statement_pnf, compile_statement_pnf_with_parser_evidence,
    compile_db_statement_pnf_checked, DbStatementPnfCheckedError,
    review_statement_parse, ParseReviewDisposition,
    ReviewedStatementPnf, SourceStatementEnvelope, StatementCandidatePnf,
    StatementOrigin, StatementParseReview, StatementPnfSpineError,
};
pub use generic_source_compiler::{
    compile_long_document, compile_long_document_lossless,
    compile_long_document_lossless_for_document_ref, compile_mail_message,
    compile_mail_message_lossless, compile_chat_message_lossless,
    compile_source_regions_lossless, SourceExecutionRegion,
    SourceRegionExecutionClass, BulkSourceCompilation,
    GenericSourceCompilerError, LosslessBulkSourceCompilation,
    RegionCompilationAssignment, RegionCompilationDisposition,
    RegionCompilationResidual,
};
pub use source_candidate_persistence::{
    persist_lossless_generic_candidates, GenericCandidatePersistenceError,
    GenericCandidatePersistenceReceipt,
};
pub use wikidata_ontology_review::{
    WIKI_DIAGNOSTIC_SCHEMA, WIKI_DIAGNOSTIC_SQL,
    OntologyDiagnosticPacket, OntologyWitness, OntologyRepairCandidate,
    OntologyNativeStatement, OntologyNativeQualifier,
    apply_ontology_diagnostic_review,
    WikidataGraphView, OntologyCheckerKind, OntologyDiagnosticDisposition,
    OntologyDiagnosticRead, OntologyReviewError,
    validate_ontology_packet, persist_ontology_diagnostic,
    load_ontology_diagnostic,
};
pub use correspondence_review_store::{
    CorrespondenceAxis, CorrespondenceReviewProposal, CorrespondenceReviewError,
    CorrespondenceReviewActionRecord, load_correspondence_review_history,
    CORRESPONDENCE_REVIEW_SQL, propose_correspondence_review,
    load_correspondence_review, apply_correspondence_review,
};
pub use mixed_source_review::{
    load_mixed_source_comparison, MixedSourceComparison,
    MixedSourceReviewError, SemanticComparison, GenealogyStatus,
    ContextVisibility,
};
pub use transcript_chat_correspondence::{
    persist_exact_transcript_chat_quote, TranscriptChatExactQuote,
    TranscriptNativeEvent, TranscriptChatCorrespondenceReceipt,
    TranscriptChatCorrespondenceError,
};
pub use tircorder_session_bridge::{
    plan_tircorder_sessions, compile_tircorder_session_lossless,
    persist_tircorder_session, reopen_tircorder_session,
    prepare_tircorder_parser_run, finalize_tircorder_parser_run,
    TircorderPacket, TircorderSession, TircorderUtterance, TircorderWord,
    TircorderSentenceSplit, TircorderSourcePlan, TircorderBridgeError,
    TIRCORDER_SESSION_BRIDGE_VERSION, TIRCORDER_PROVENANCE_SQL,
};
pub use whisperx_source_adapter::{
    plan_whisperx_source, compile_whisperx_source_lossless,
    persist_whisperx_source_plan, reopen_whisperx_source_plan,
    prepare_whisperx_parser_run, compile_whisperx_from_parser_run,
    finalize_whisperx_parser_run,
    WhisperxExecutionEnvelope, WhisperxSegment, WhisperxSourceError,
    WhisperxSourcePlan, WHISPERX_PROVENANCE_SQL,
};
pub use chat_source_fold::{
    persist_chat_source_join, load_chat_source_joins_for_message,
    ChatSourceJoin, ChatSourceJoinError, SourceJoinType,
    CHAT_SOURCE_JOIN_SQL,
};
pub use jmail_adapter::{
    jmail_record_to_mail_source, segment_jmail_body, JmailAdapterError,
    JmailEmailRecord,
};
pub use plain_text_document_adapter::{
    build_plain_text_long_document_source, build_plain_text_long_source_with_family,
    extend_plain_text_heading_exclusions,
    PlainTextDocumentAdapterError, PlainTextSegmentationReceipt,
};
pub use long_document_ingest_store::{
    install_long_document_ingest_schema, load_long_document_ingest_receipt,
    load_long_document_regions, load_long_document_structure,
    load_source_partition_changes, SourcePartitionChange, SourcePartitionInsertedRegion, HeadingPartitionPublication,
    persist_long_document_compilation, persist_long_document_structure,
    LongDocumentIngestStoreError, PersistedLongDocumentIngestReceipt,
    PersistedLongDocumentRegion, PersistedLongDocumentStructureRegion,
    LONG_DOCUMENT_INGEST_SCHEMA_SQL,
};
pub use generic_source_content_store::{
    canonical_generic_source_revision_ref, install_generic_source_revision_schema,
    load_generic_source_envelope,
    load_generic_text_source, persist_generic_text_source,
    canonical_opened_source_revision_ref, persist_generic_opened_text_source, load_generic_source_opening, generic_opening_digest,
    ScopedSourceSelection, observe_scoped_source_selection_tx, install_scoped_source_selection_schema, prepare_scoped_source_selection, commit_scoped_source_selection, inspect_scoped_source_selection,
    advance_scoped_source_selection_pnf, advance_scoped_source_selection_formal, advance_scoped_source_selection_formal_next, advance_scoped_source_selection_numeric,
    inspect_scoped_source_selection_formal_incidence,
    GenericSourceContentStoreError,
    PersistedGenericSourceContent, GENERIC_SOURCE_REVISION_SCHEMA_SQL,
};
pub use long_document_pipeline::{
    ingest_plain_text_long_document, LongDocumentPipelineError,
    ReopenedLongDocumentIngest,
};
pub use db_native_parser::{
    claim_parser_jobs, complete_parser_run, compilation_key,
    defer_parser_job_retry, enqueue_parser_regions,
    enqueue_parser_regions_with_content_reuse, install_db_native_parser_schema,
    load_claimed_job_text, load_parser_evidence_region, audit_candidate_pnf_evidence,
    parser_product_key, parser_run_ref, parser_run_state, persist_parser_residual,
    persist_parser_success, persist_parser_success_with_entities,
    renew_parser_job_lease, start_parser_run, verify_retained_parser_preparation, ClaimedParserJob,
    DbNativeParserError, DbNativeParserSnapshot, DbNativeParserWriter, ParserArtifactRecord,
    ParserEnqueueReceipt, ParserEntityRecord, ParserRegionJobSpec, ParserRunReceipt, ParserRunState,
    ParserTokenRecord, ParserEvidenceRegion,
    PersistedParserOutputReceipt, DB_NATIVE_PARSER_SCHEMA_SQL,
};
pub use db_native_long_document::{
    finalize_db_native_long_document,
    finalize_db_native_long_document_with_candidate_commit_batch_size,
    reopen_db_native_long_document_read_only,
    prepare_db_native_long_document,
    prepare_db_native_long_source, DbNativeLongDocumentError,
    DbNativeLongDocumentReceipt, DbNativeLongDocumentTimings,
    PreparedDbNativeLongDocument,
};
pub use statement_trace_store::{
    canonical_observation_event_link_ref, canonical_statement_observation_link_ref,
    canonical_statement_ref, install_statement_trace_schema,
    load_observation_event_links_for_event,
    load_observation_event_links_for_observation, load_source_statement,
    load_source_statements_for_document,
    load_statement_observation_links_for_observation,
    load_statement_observation_links_for_statement,
    persist_observation_event_link, persist_source_statement,
    persist_statement_observation_link, ObservationEventLink,
    PersistedSourceStatement, StatementObservationDisposition,
    StatementObservationLink, StatementTraceStoreError,
};

// Keep the established PostgreSQL source-store implementation byte-for-byte
// while focused reader/materialisation projections remain separate concerns.
include!("storage_core.rs");
mod forecast_verification;
pub use forecast_verification::*;

pub use sensiblaw_core::chat_source::{
    ArchivedChatMessage, ChatBranchMembership, ChatContentKind,
    ChatMessageRole, ChatSourceError, ChatStatementCandidateSpan,
};

#[cfg(test)]
mod public_gwb_capstone_manifest_api_tests {
    #[test]
    fn exposes_every_manifest_member_needed_by_the_gwb_fixture_seeder() {
        use super::{
            GwbClaimLeaf, GwbClaimLeafKind, GwbClaimReviewState,
            GwbContestationRelation, GwbContestationRelationKind,
            GwbPropositionRoot, GwbReviewAction, GwbReviewStatus,
            GwbStatementDisposition, GwbStatementOrigin, GwbTemporalAssertion,
            GwbTemporalForm,
        };

        let _ = std::any::TypeId::of::<GwbClaimLeaf>();
        let _ = std::any::TypeId::of::<GwbClaimLeafKind>();
        let _ = std::any::TypeId::of::<GwbClaimReviewState>();
        let _ = std::any::TypeId::of::<GwbContestationRelation>();
        let _ = std::any::TypeId::of::<GwbContestationRelationKind>();
        let _ = std::any::TypeId::of::<GwbPropositionRoot>();
        let _ = std::any::TypeId::of::<GwbReviewAction>();
        let _ = std::any::TypeId::of::<GwbReviewStatus>();
        let _ = std::any::TypeId::of::<GwbStatementDisposition>();
        let _ = std::any::TypeId::of::<GwbStatementOrigin>();
        let _ = std::any::TypeId::of::<GwbTemporalAssertion>();
        let _ = std::any::TypeId::of::<GwbTemporalForm>();
    }
}

/// Independent referee coordinate used by the native query admission endpoint.
pub use sensiblaw_formal_proof_bridge::RefereeReceiptLocator;


// Existing generic typed Matter owner; explicit schema installation, checked
// candidate-only writes. No legacy JSON controversy or acquisition queue.
mod reviewed_evidence;
pub use reviewed_evidence::{install_reviewed_evidence_schema, load_reviewed_evidence_coordinate,
    PersistedReviewedEvidenceCoordinate, ReviewedEvidenceDraft, ReviewedEvidenceStoreError,
    REVIEWED_EVIDENCE_SCHEMA_SQL};
mod legal_controversy_store;
pub use legal_controversy_store::*;
