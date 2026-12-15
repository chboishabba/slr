#[path = "workbench_projection_legacy.rs"]
mod legacy;
pub use legacy::*;

#[path = "governance_control_case.rs"]
mod governance_control_case;
pub use governance_control_case::*;

#[path = "governance_control_case_store.rs"]
pub(crate) mod governance_control_case_store;
pub use governance_control_case_store::*;

#[path = "investigation_graph_binding.rs"]
mod investigation_graph_binding;
pub use investigation_graph_binding::*;

#[path = "investigation_graph_binding_store.rs"]
mod investigation_graph_binding_store;
pub use investigation_graph_binding_store::*;

#[path = "mabo_proof_search_graph.rs"]
mod mabo_proof_search_graph;
pub use mabo_proof_search_graph::*;

// `reviewed_evidence` is the canonical crate-level owner.  Recompiling the
// same file as a child module here creates distinct Rust types and ambiguous
// glob exports, which breaks consumers that cross the workbench boundary.
pub use crate::reviewed_evidence::*;

#[path = "legal_source_manifestation.rs"]
mod legal_source_manifestation;
pub use legal_source_manifestation::*;

#[path = "provider_materialization.rs"]
mod provider_materialization;
pub use provider_materialization::*;

#[path = "provider_materialization_bridge.rs"]
mod provider_materialization_bridge;
pub use provider_materialization_bridge::*;

#[path = "provider_materialization_resolution.rs"]
mod provider_materialization_resolution;
pub use provider_materialization_resolution::*;

#[path = "provider_legal_source_registration.rs"]
mod provider_legal_source_registration;
pub use provider_legal_source_registration::*;

#[path = "provider_exact_slice.rs"]
mod provider_exact_slice;
pub use provider_exact_slice::*;

#[path = "provider_candidate_pnf.rs"]
mod provider_candidate_pnf;
pub use provider_candidate_pnf::*;

#[path = "official_primary_extraction.rs"]
mod official_primary_extraction;
pub use official_primary_extraction::*;

#[path = "official_primary_docx_extraction.rs"]
mod official_primary_docx_extraction;
pub use official_primary_docx_extraction::*;

#[path = "official_primary_manifestation_comparison.rs"]
mod official_primary_manifestation_comparison;
pub use official_primary_manifestation_comparison::*;

#[path = "official_primary_manifestation_pnf_overlap.rs"]
mod official_primary_manifestation_pnf_overlap;
pub use official_primary_manifestation_pnf_overlap::*;

#[path = "official_primary_manifestation_pnf_exhaustive_overlap.rs"]
mod official_primary_manifestation_pnf_exhaustive_overlap;
pub use official_primary_manifestation_pnf_exhaustive_overlap::*;

#[path = "real_matter_review_gate.rs"]
mod real_matter_review_gate;
pub use real_matter_review_gate::*;

#[path = "legal_evidence_review_decision.rs"]
mod legal_evidence_review_decision;
pub use legal_evidence_review_decision::*;

#[path = "reviewed_legal_evidence_materializer.rs"]
mod reviewed_legal_evidence_materializer;
pub use reviewed_legal_evidence_materializer::*;

#[path = "reviewed_legal_evidence_request.rs"]
mod reviewed_legal_evidence_request;
pub use reviewed_legal_evidence_request::*;

#[path = "reviewed_legal_evidence_decision_request.rs"]
mod reviewed_legal_evidence_decision_request;
pub use reviewed_legal_evidence_decision_request::*;

#[path = "real_matter_review_resume.rs"]
mod real_matter_review_resume;
pub use real_matter_review_resume::*;

// The legal controversy store is owned by the crate root below.  Do not
// compile it a second time inside this projection module: that produces
// duplicate symbols and distinct error/type identities for callers.

#[path = "legal_controversy_strict_store.rs"]
mod legal_controversy_strict_store;
pub use legal_controversy_strict_store::*;

#[path = "real_matter_controversy.rs"]
mod real_matter_controversy;
pub use real_matter_controversy::*;

#[path = "real_matter_controversy_strict.rs"]
mod real_matter_controversy_strict;
pub use real_matter_controversy_strict::*;

#[path = "real_matter_replay_acceptance.rs"]
mod real_matter_replay_acceptance;
pub use real_matter_replay_acceptance::*;

#[path = "external_legal_system.rs"]
mod external_legal_system;
pub use external_legal_system::*;

#[path = "external_legal_system_store.rs"]
mod external_legal_system_store;
pub use external_legal_system_store::*;

#[path = "controversy_investigation.rs"]
mod controversy_investigation;
pub use controversy_investigation::*;

#[path = "controversy_investigation_store.rs"]
mod controversy_investigation_store;
pub use controversy_investigation_store::*;

#[path = "controversy_investigation_projection.rs"]
mod controversy_investigation_projection;
pub use controversy_investigation_projection::*;

#[path = "controversy_investigation_error_bridge.rs"]
mod controversy_investigation_error_bridge;

#[path = "acceptance_control_store.rs"]
pub(crate) mod acceptance_control_store;
pub use acceptance_control_store::*;

#[path = "acceptance_reopen_store.rs"]
mod acceptance_reopen_store;
pub use acceptance_reopen_store::*;

#[path = "persisted_relational_observation.rs"]
pub(crate) mod persisted_relational_observation;
pub use persisted_relational_observation::*;

#[path = "reviewed_legal_follow_projection.rs"]
mod reviewed_legal_follow_projection;
pub use reviewed_legal_follow_projection::*;

#[path = "legal_controversy_residual_history.rs"]
mod legal_controversy_residual_history;
pub use legal_controversy_residual_history::*;

#[path = "representation_evidence_store.rs"]
mod representation_evidence_store;
pub use representation_evidence_store::*;

#[path = "reviewed_representation_factorisation_store.rs"]
mod reviewed_representation_factorisation_store;
pub use reviewed_representation_factorisation_store::*;

#[path = "matter_consumer_projection_store.rs"]
mod matter_consumer_projection_store;
pub use matter_consumer_projection_store::*;

#[path = "smith_reviewed_statement_admission.rs"]
mod smith_reviewed_statement_admission;
pub use smith_reviewed_statement_admission::*;

pub use crate::investigation_acquisition::{
    AxisRelation, ParetoAxisRelation, ParetoDominanceWitness,
    RouteFrontierDisposition, RouteDispositionReceipt, PotentialReopeningCone,
    dominance_witness, route_frontier_dispositions, potential_reopening_cone,
};
