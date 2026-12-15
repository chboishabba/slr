//! SLR bridge from persisted proof obligations to externally routed formal proof work.
//!
//! The bridge is intentionally authority-neutral. It persists only demand/route/evidence
//! joins and reopens existing SLR-owned proof-obligation / reviewed-PNF identities.
//! A route, DA51 address, artifact, CID, runtime trace, or translator capability never
//! establishes proof. Only an exact, independently certified evidence receipt can pay the
//! formal premise of the exact demand it was issued for.

use postgres::{Client, NoTls, Transaction};
use thiserror::Error;
use std::collections::BTreeSet;

mod source_pair;
pub use source_pair::{FormalSourcePairAnchor,SOURCE_PAIR_OBLIGATION_PREFIX,SOURCE_PAIR_ANCHOR_SQL,read_source_pair_anchor_tx,persist_source_pair_demand_tx};

pub const FORMAL_PROOF_BRIDGE_SQL: &str = r#"
CREATE SCHEMA IF NOT EXISTS formal_bridge;

CREATE TABLE IF NOT EXISTS formal_bridge.demand (
  demand_ref TEXT PRIMARY KEY,
  obligation_ref TEXT NOT NULL REFERENCES legal_controversy.proof_obligation(obligation_ref),
  consumer_ref TEXT NOT NULL,
  pnf_revision_ref TEXT NOT NULL REFERENCES algebra.factor_revision(factor_revision_ref),
  residual_ref TEXT NOT NULL,
  proposition_ref TEXT NULL,
  statement_digest TEXT NOT NULL,
  statement_language TEXT NOT NULL,
  target_prover TEXT NOT NULL,
  da51_address TEXT NULL,
  source_revision_refs TEXT[] NOT NULL,
  requested_result_kind TEXT NOT NULL,
  dependent_refs TEXT[] NOT NULL,
  candidate_only BOOLEAN NOT NULL CHECK (candidate_only),
  creates_semantic_authority BOOLEAN NOT NULL CHECK (NOT creates_semantic_authority),
  creates_legal_authority BOOLEAN NOT NULL CHECK (NOT creates_legal_authority),
  applicability_promoted BOOLEAN NOT NULL CHECK (NOT applicability_promoted),
  claim_truth_promoted BOOLEAN NOT NULL CHECK (NOT claim_truth_promoted)
);

CREATE INDEX IF NOT EXISTS formal_bridge_demand_consumer_residual_proposition_idx
 ON formal_bridge.demand(consumer_ref,residual_ref,proposition_ref,demand_ref);
CREATE INDEX IF NOT EXISTS formal_bridge_demand_source_revision_idx ON formal_bridge.demand USING gin(source_revision_refs);
CREATE TABLE IF NOT EXISTS formal_bridge.route_receipt (
  route_ref TEXT PRIMARY KEY,
  demand_ref TEXT NOT NULL REFERENCES formal_bridge.demand(demand_ref),
  obligation_ref TEXT NOT NULL,
  statement_digest TEXT NOT NULL,
  establishes_proof BOOLEAN NOT NULL CHECK (NOT establishes_proof)
);

CREATE TABLE IF NOT EXISTS formal_bridge.evidence (
  evidence_ref TEXT PRIMARY KEY,
  demand_ref TEXT NOT NULL REFERENCES formal_bridge.demand(demand_ref),
  obligation_ref TEXT NOT NULL,
  da51_address TEXT NULL,
  producer TEXT NOT NULL,
  artifact_ref TEXT NOT NULL,
  artifact_digest TEXT NOT NULL,
  statement_digest TEXT NOT NULL,
  checker TEXT NOT NULL,
  checker_revision TEXT NOT NULL,
  source_revision TEXT NOT NULL,
  result_kind TEXT NOT NULL,
  certification_state TEXT NOT NULL,
  dependencies TEXT[] NOT NULL,
  establishes_formal_premise BOOLEAN NOT NULL,
  creates_legal_authority BOOLEAN NOT NULL CHECK (NOT creates_legal_authority),
  applicability_promoted BOOLEAN NOT NULL CHECK (NOT applicability_promoted),
  claim_truth_promoted BOOLEAN NOT NULL CHECK (NOT claim_truth_promoted)
);

CREATE TABLE IF NOT EXISTS formal_bridge.payment (
  evidence_ref TEXT PRIMARY KEY REFERENCES formal_bridge.evidence(evidence_ref),
  demand_ref TEXT NOT NULL REFERENCES formal_bridge.demand(demand_ref),
  obligation_ref TEXT NOT NULL,
  statement_digest TEXT NOT NULL,
  reopen_refs TEXT[] NOT NULL,
  formal_premise_paid BOOLEAN NOT NULL,
  creates_legal_authority BOOLEAN NOT NULL CHECK (NOT creates_legal_authority),
  applicability_promoted BOOLEAN NOT NULL CHECK (NOT applicability_promoted),
  claim_truth_promoted BOOLEAN NOT NULL CHECK (NOT claim_truth_promoted)
);
-- Existing persistent rows are the retained-work catalogue, not a new store.
CREATE INDEX IF NOT EXISTS formal_demand_statement_lookup_idx
  ON formal_bridge.demand(statement_digest,statement_language,target_prover,requested_result_kind);
CREATE INDEX IF NOT EXISTS formal_demand_consumer_statement_lookup_idx
  ON formal_bridge.demand(consumer_ref,statement_digest,statement_language,target_prover,requested_result_kind);
CREATE INDEX IF NOT EXISTS formal_evidence_demand_lookup_idx
  ON formal_bridge.evidence(demand_ref,evidence_ref);
"#;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormalProofDemand {
    pub demand_ref: String,
    pub obligation_ref: String,
    pub consumer_ref: String,
    pub pnf_revision_ref: String,
    pub residual_ref: String,
    pub proposition_ref: Option<String>,
    pub statement_digest: String,
    pub statement_language: String,
    pub target_prover: String,
    pub da51_address: Option<String>,
    pub source_revision_refs: Vec<String>,
    pub requested_result_kind: String,
    pub dependent_refs: Vec<String>,
    pub candidate_only: bool,
    pub creates_semantic_authority: bool,
    pub creates_legal_authority: bool,
    pub applicability_promoted: bool,
    pub claim_truth_promoted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormalProofRouteReceiptInput {
    pub route_ref: String,
    pub demand_ref: String,
    pub obligation_ref: String,
    pub statement_digest: String,
    pub establishes_proof: bool,
}

impl FormalProofRouteReceiptInput {
    #[must_use]
    pub const fn can_pay_formal_obligation(&self) -> bool { false }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormalEvidenceReceiptInput {
    pub evidence_ref: String,
    pub demand_ref: String,
    pub obligation_ref: String,
    pub da51_address: Option<String>,
    pub producer: String,
    pub artifact_ref: String,
    pub artifact_digest: String,
    pub statement_digest: String,
    pub checker: String,
    pub checker_revision: String,
    pub source_revision: String,
    pub result_kind: String,
    pub certification_state: String,
    pub dependencies: Vec<String>,
    pub establishes_formal_premise: bool,
    pub creates_legal_authority: bool,
    pub applicability_promoted: bool,
    pub claim_truth_promoted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormalEvidencePayment {
    pub demand_ref: String,
    pub obligation_ref: String,
    pub evidence_ref: String,
    pub statement_digest: String,
    pub formal_premise_paid: bool,
    pub reopen_refs: Vec<String>,
    pub creates_legal_authority: bool,
    pub applicability_promoted: bool,
    pub claim_truth_promoted: bool,
}

#[must_use]
pub fn demand_replay_matches(existing: &FormalProofDemand, incoming: &FormalProofDemand) -> bool {
    existing == incoming
}

#[must_use]
pub fn route_replay_matches(
    existing: &FormalProofRouteReceiptInput,
    incoming: &FormalProofRouteReceiptInput,
) -> bool {
    existing == incoming
}

#[must_use]
pub fn evidence_replay_matches(
    existing: &FormalEvidenceReceiptInput,
    incoming: &FormalEvidenceReceiptInput,
) -> bool {
    existing == incoming
}

#[must_use]
pub fn payment_replay_matches(existing: &FormalEvidencePayment, incoming: &FormalEvidencePayment) -> bool {
    existing == incoming
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum FormalProofBridgeError {
    #[error("empty bridge coordinate: {0}")]
    EmptyCoordinate(&'static str),
    #[error("source revision set is empty")]
    EmptySourceRevisionSet,
    #[error("authority escalation is forbidden")]
    AuthorityEscalation,
    #[error("demand mismatch")]
    DemandMismatch,
    #[error("obligation mismatch")]
    ObligationMismatch,
    #[error("statement digest mismatch")]
    StatementDigestMismatch,
    #[error("DA51 address mismatch")]
    Da51Mismatch,
    #[error("result kind mismatch")]
    ResultKindMismatch,
    #[error("evidence is not independently kernel-certified")]
    UncertifiedEvidence,
    #[error("independent referee receipt absent, insufficiently bound, or writable by consumer")]
    UnauthenticatedRefereeReceipt,
    #[error("route receipts never pay formal obligations")]
    RouteIsNotProof,
    #[error("upstream obligation is missing or closed")]
    MissingOpenObligation,
    #[error("reviewed PNF revision is missing")]
    MissingPnfRevision,
    #[error("persisted row conflicts with immutable coordinates")]
    ExistingRowConflict,
    #[error("retained proof discovery limit must be 1..=64")]
    InvalidDiscoveryLimit,
    #[error("postgres error: {0}")]
    Postgres(String),
}

impl From<postgres::Error> for FormalProofBridgeError {
    fn from(value: postgres::Error) -> Self { Self::Postgres(value.to_string()) }
}

fn require_non_empty(name: &'static str, value: &str) -> Result<(), FormalProofBridgeError> {
    if value.trim().is_empty() { Err(FormalProofBridgeError::EmptyCoordinate(name)) } else { Ok(()) }
}

fn require_non_empty_values(name: &'static str, values: &[String]) -> Result<(), FormalProofBridgeError> {
    if values.iter().any(|value| value.trim().is_empty()) {
        Err(FormalProofBridgeError::EmptyCoordinate(name))
    } else {
        Ok(())
    }
}

impl FormalProofDemand {
    pub fn validate(&self) -> Result<(), FormalProofBridgeError> {
        for (name, value) in [
            ("demand_ref", self.demand_ref.as_str()),
            ("obligation_ref", self.obligation_ref.as_str()),
            ("consumer_ref", self.consumer_ref.as_str()),
            ("pnf_revision_ref", self.pnf_revision_ref.as_str()),
            ("residual_ref", self.residual_ref.as_str()),
            ("statement_digest", self.statement_digest.as_str()),
            ("statement_language", self.statement_language.as_str()),
            ("target_prover", self.target_prover.as_str()),
            ("requested_result_kind", self.requested_result_kind.as_str()),
        ] { require_non_empty(name, value)?; }
        if self.source_revision_refs.is_empty() { return Err(FormalProofBridgeError::EmptySourceRevisionSet); }
        require_non_empty_values("source_revision_refs", &self.source_revision_refs)?;
        require_non_empty_values("dependent_refs", &self.dependent_refs)?;
        if !self.candidate_only || self.creates_semantic_authority || self.creates_legal_authority || self.applicability_promoted || self.claim_truth_promoted {
            return Err(FormalProofBridgeError::AuthorityEscalation);
        }
        Ok(())
    }
}

impl FormalEvidenceReceiptInput {
    pub fn validate(&self) -> Result<(), FormalProofBridgeError> {
        for (name, value) in [
            ("evidence_ref", self.evidence_ref.as_str()),
            ("demand_ref", self.demand_ref.as_str()),
            ("obligation_ref", self.obligation_ref.as_str()),
            ("producer", self.producer.as_str()),
            ("artifact_ref", self.artifact_ref.as_str()),
            ("artifact_digest", self.artifact_digest.as_str()),
            ("statement_digest", self.statement_digest.as_str()),
            ("checker", self.checker.as_str()),
            ("checker_revision", self.checker_revision.as_str()),
            ("source_revision", self.source_revision.as_str()),
            ("result_kind", self.result_kind.as_str()),
            ("certification_state", self.certification_state.as_str()),
        ] { require_non_empty(name, value)?; }
        require_non_empty_values("dependencies", &self.dependencies)?;
        if self.creates_legal_authority || self.applicability_promoted || self.claim_truth_promoted {
            return Err(FormalProofBridgeError::AuthorityEscalation);
        }
        if !self.establishes_formal_premise || self.certification_state != "kernel-certified" {
            return Err(FormalProofBridgeError::UncertifiedEvidence);
        }
        Ok(())
    }
}

pub fn validate_formal_evidence_payment(demand: &FormalProofDemand, evidence: &FormalEvidenceReceiptInput) -> Result<FormalEvidencePayment, FormalProofBridgeError> {
    demand.validate()?;
    evidence.validate()?;
    if demand.demand_ref != evidence.demand_ref { return Err(FormalProofBridgeError::DemandMismatch); }
    if demand.obligation_ref != evidence.obligation_ref { return Err(FormalProofBridgeError::ObligationMismatch); }
    if demand.statement_digest != evidence.statement_digest { return Err(FormalProofBridgeError::StatementDigestMismatch); }
    if demand.da51_address.is_some() && demand.da51_address != evidence.da51_address { return Err(FormalProofBridgeError::Da51Mismatch); }
    if demand.requested_result_kind != evidence.result_kind { return Err(FormalProofBridgeError::ResultKindMismatch); }
    Ok(FormalEvidencePayment {
        demand_ref: demand.demand_ref.clone(),
        obligation_ref: demand.obligation_ref.clone(),
        evidence_ref: evidence.evidence_ref.clone(),
        statement_digest: demand.statement_digest.clone(),
        formal_premise_paid: true,
        reopen_refs: demand.dependent_refs.clone(),
        creates_legal_authority: false,
        applicability_promoted: false,
        claim_truth_promoted: false,
    })
}

pub fn install_schema(database_url: &str) -> Result<(), FormalProofBridgeError> {
    let mut client = Client::connect(database_url, NoTls)?;
    client.batch_execute(FORMAL_PROOF_BRIDGE_SQL)?;
    Ok(())
}

fn require_existing_inputs(tx: &mut Transaction<'_>, demand: &FormalProofDemand) -> Result<(), FormalProofBridgeError> {
    if demand.obligation_ref.starts_with(SOURCE_PAIR_OBLIGATION_PREFIX){
        if !read_source_pair_anchor_tx(tx,demand)?.current(tx)?{
            return Err(FormalProofBridgeError::MissingOpenObligation);}
        return Ok(());
    }
    let obligation_open: bool = tx.query_one(
        "SELECT EXISTS (SELECT 1 FROM legal_controversy.proof_obligation WHERE obligation_ref=$1 AND is_open)",
        &[&demand.obligation_ref],
    )?.get(0);
    if !obligation_open { return Err(FormalProofBridgeError::MissingOpenObligation); }
    let pnf_present: bool = tx.query_one(
        "SELECT EXISTS (SELECT 1 FROM algebra.factor_revision WHERE factor_revision_ref=$1)",
        &[&demand.pnf_revision_ref],
    )?.get(0);
    if !pnf_present { return Err(FormalProofBridgeError::MissingPnfRevision); }
    Ok(())
}

pub fn load_open_demand_tx(tx:&mut Transaction<'_>,demand_ref:&str)->Result<FormalProofDemand,FormalProofBridgeError>{
    let demand=load_demand_tx(tx,demand_ref)?;
    demand.validate()?;
    require_existing_inputs(tx,&demand)?;
    Ok(demand)
}

fn load_demand_tx(tx: &mut Transaction<'_>, demand_ref: &str) -> Result<FormalProofDemand, FormalProofBridgeError> {
    let row = tx.query_one(
        "SELECT obligation_ref,consumer_ref,pnf_revision_ref,residual_ref,proposition_ref,statement_digest,statement_language,target_prover,da51_address,source_revision_refs,requested_result_kind,dependent_refs,candidate_only,creates_semantic_authority,creates_legal_authority,applicability_promoted,claim_truth_promoted FROM formal_bridge.demand WHERE demand_ref=$1",
        &[&demand_ref],
    )?;
    Ok(decode_demand_row(demand_ref,&row))
}

fn decode_demand_row(demand_ref:&str,row:&postgres::Row)->FormalProofDemand{
    FormalProofDemand {
        demand_ref: demand_ref.to_owned(),
        obligation_ref: row.get(0),
        consumer_ref: row.get(1),
        pnf_revision_ref: row.get(2),
        residual_ref: row.get(3),
        proposition_ref: row.get(4),
        statement_digest: row.get(5),
        statement_language: row.get(6),
        target_prover: row.get(7),
        da51_address: row.get(8),
        source_revision_refs: row.get(9),
        requested_result_kind: row.get(10),
        dependent_refs: row.get(11),
        candidate_only: row.get(12),
        creates_semantic_authority: row.get(13),
        creates_legal_authority: row.get(14),
        applicability_promoted: row.get(15),
        claim_truth_promoted: row.get(16),
    }
}


/// Exact bounded same-snapshot batch receiver. Identical validation to
/// load_open_demand_tx, without three database statements for each ID.
pub fn load_open_demands_tx(tx:&mut Transaction<'_>,ids:&[String])
    ->Result<Vec<FormalProofDemand>,FormalProofBridgeError>{
    if ids.len()>4096||ids.iter().any(|x|x.trim().is_empty())
        ||ids.iter().collect::<std::collections::BTreeSet<_>>().len()!=ids.len(){
        return Err(FormalProofBridgeError::DemandMismatch);
    }
    if ids.is_empty(){return Ok(Vec::new());}
    let rows=tx.query("SELECT d.obligation_ref,d.consumer_ref,d.pnf_revision_ref,d.residual_ref,
        d.proposition_ref,d.statement_digest,d.statement_language,d.target_prover,d.da51_address,
        d.source_revision_refs,d.requested_result_kind,d.dependent_refs,d.candidate_only,
        d.creates_semantic_authority,d.creates_legal_authority,d.applicability_promoted,d.claim_truth_promoted,
        d.demand_ref,COALESCE(o.is_open,false),f.factor_revision_ref IS NOT NULL
        FROM unnest($1::text[]) WITH ORDINALITY AS k(demand_ref,ord)
        JOIN formal_bridge.demand d ON d.demand_ref=k.demand_ref
        LEFT JOIN legal_controversy.proof_obligation o ON o.obligation_ref=d.obligation_ref
        LEFT JOIN algebra.factor_revision f ON f.factor_revision_ref=d.pnf_revision_ref
        ORDER BY k.ord",&[&ids])?;
    if rows.len()!=ids.len(){return Err(FormalProofBridgeError::DemandMismatch);}
    let mut result=Vec::with_capacity(ids.len());
    for (row,id) in rows.iter().zip(ids){
        if row.get::<_,String>(17)!=*id{return Err(FormalProofBridgeError::DemandMismatch);}
        let demand=decode_demand_row(id,row);
        demand.validate()?;
        if demand.obligation_ref.starts_with(SOURCE_PAIR_OBLIGATION_PREFIX){
            require_existing_inputs(tx,&demand)?;
        }else{
            if !row.get::<_,bool>(18){return Err(FormalProofBridgeError::MissingOpenObligation);}
            if !row.get::<_,bool>(19){return Err(FormalProofBridgeError::MissingPnfRevision);}
        }
        result.push(demand);
    }
    Ok(result)
}

/// Direct registered-source incidence over the existing GIN-backed demand
/// inventory. Call with the union of withdrawn and arriving revision refs
/// from an authoritative transition; acquisition alone is not a transition.
/// This selects open demand candidates only: no absence/discovery dependencies,
/// transitive closure, licence withdrawal, proof authentication or payment.
/// Caller must own the transaction/snapshot and any resulting durable dispatch.
pub fn load_open_source_demands_tx(
    tx: &mut Transaction<'_>, consumer: &str, revision_refs: &[String],
) -> Result<Vec<FormalProofDemand>, FormalProofBridgeError> {
    let revisions = checked_source_demand_scope(consumer, revision_refs)?;
    if revisions.is_empty() { return Ok(Vec::new()); }
    let rows = tx.query(
        "SELECT d.demand_ref FROM formal_bridge.demand d
         JOIN legal_controversy.proof_obligation o USING(obligation_ref)
         WHERE d.consumer_ref=$1 AND d.source_revision_refs && $2::text[] AND o.is_open
         ORDER BY d.demand_ref COLLATE \"C\" LIMIT 4097",
        &[&consumer, &revisions],
    )?;
    if rows.len()>4096 { return Err(FormalProofBridgeError::DemandMismatch); }
    let ids = rows.iter().map(|r| r.get::<_,String>(0)).collect::<Vec<_>>();
    let demands = load_open_demands_tx(tx, &ids)?;
    // Check the exact inverse, not merely the selected demand IDs.
    if demands.iter().any(|d| d.consumer_ref != consumer ||
        !d.source_revision_refs.iter().any(|r| revisions.binary_search(r).is_ok())) {
        return Err(FormalProofBridgeError::DemandMismatch);
    }
    Ok(demands)
}

fn checked_source_demand_scope(consumer: &str, revisions: &[String])
    -> Result<Vec<String>, FormalProofBridgeError> {
    require_non_empty("consumer_ref", consumer)?;
    if revisions.len()>4096 { return Err(FormalProofBridgeError::DemandMismatch); }
    require_non_empty_values("source_revision_refs", revisions)?;
    let mut keys = revisions.to_vec();
    keys.sort();
    keys.dedup();
    Ok(keys)
}

#[cfg(test)]
mod source_demand_scope_tests {
    use super::*;
    #[test]
    fn source_revision_union_is_exact_and_consumer_scoped() {
        let revisions=vec!["old".into(),"new".into(),"old".into()];
        assert_eq!(checked_source_demand_scope("consumer",&revisions).unwrap(),
            vec!["new".to_owned(),"old".to_owned()]);
        assert!(checked_source_demand_scope("",&revisions).is_err());
        assert!(checked_source_demand_scope("consumer",&[" ".into()]).is_err());
        assert!(checked_source_demand_scope("consumer",&vec!["old".into();4097]).is_err());
        assert!(checked_source_demand_scope("consumer",&[]).unwrap().is_empty());
    }
}

fn load_route_tx(tx: &mut Transaction<'_>, route_ref: &str) -> Result<FormalProofRouteReceiptInput, FormalProofBridgeError> {
    let row = tx.query_one(
        "SELECT demand_ref,obligation_ref,statement_digest,establishes_proof FROM formal_bridge.route_receipt WHERE route_ref=$1",
        &[&route_ref],
    )?;
    Ok(FormalProofRouteReceiptInput {
        route_ref: route_ref.to_owned(),
        demand_ref: row.get(0),
        obligation_ref: row.get(1),
        statement_digest: row.get(2),
        establishes_proof: row.get(3),
    })
}

fn load_evidence_tx(tx: &mut Transaction<'_>, evidence_ref: &str) -> Result<FormalEvidenceReceiptInput, FormalProofBridgeError> {
    let row = tx.query_one(
        "SELECT demand_ref,obligation_ref,da51_address,producer,artifact_ref,artifact_digest,statement_digest,checker,checker_revision,source_revision,result_kind,certification_state,dependencies,establishes_formal_premise,creates_legal_authority,applicability_promoted,claim_truth_promoted FROM formal_bridge.evidence WHERE evidence_ref=$1",
        &[&evidence_ref],
    )?;
    Ok(FormalEvidenceReceiptInput {
        evidence_ref: evidence_ref.to_owned(),
        demand_ref: row.get(0),
        obligation_ref: row.get(1),
        da51_address: row.get(2),
        producer: row.get(3),
        artifact_ref: row.get(4),
        artifact_digest: row.get(5),
        statement_digest: row.get(6),
        checker: row.get(7),
        checker_revision: row.get(8),
        source_revision: row.get(9),
        result_kind: row.get(10),
        certification_state: row.get(11),
        dependencies: row.get(12),
        establishes_formal_premise: row.get(13),
        creates_legal_authority: row.get(14),
        applicability_promoted: row.get(15),
        claim_truth_promoted: row.get(16),
    })
}

fn load_payment_tx(tx: &mut Transaction<'_>, evidence_ref: &str) -> Result<FormalEvidencePayment, FormalProofBridgeError> {
    let row = tx.query_one(
        "SELECT demand_ref,obligation_ref,statement_digest,reopen_refs,formal_premise_paid,creates_legal_authority,applicability_promoted,claim_truth_promoted FROM formal_bridge.payment WHERE evidence_ref=$1",
        &[&evidence_ref],
    )?;
    Ok(FormalEvidencePayment {
        demand_ref: row.get(0),
        obligation_ref: row.get(1),
        evidence_ref: evidence_ref.to_owned(),
        statement_digest: row.get(2),
        reopen_refs: row.get(3),
        formal_premise_paid: row.get(4),
        creates_legal_authority: row.get(5),
        applicability_promoted: row.get(6),
        claim_truth_promoted: row.get(7),
    })
}

pub fn persist_formal_demand(database_url: &str, demand: &FormalProofDemand) -> Result<(), FormalProofBridgeError> {
    demand.validate()?;
    let mut client = Client::connect(database_url, NoTls)?;
    let mut tx = client.transaction()?;
    tx.batch_execute(FORMAL_PROOF_BRIDGE_SQL)?;
    persist_formal_demand_tx(&mut tx, demand)?;
    tx.commit()?;
    Ok(())
}

/// Transactional registration for callers retaining the exact statement preimage
/// in the existing native byte owner. Schema installation is a separate operation.
pub fn persist_formal_demand_tx(tx: &mut Transaction<'_>, demand: &FormalProofDemand) -> Result<(), FormalProofBridgeError> {
    demand.validate()?;
    // Pair registration is only through the explicit native pair owner.
    if demand.obligation_ref.starts_with(SOURCE_PAIR_OBLIGATION_PREFIX){
        return Err(FormalProofBridgeError::DemandMismatch);}
    require_existing_inputs(tx, demand)?;
    tx.execute(
        r#"INSERT INTO formal_bridge.demand
        (demand_ref,obligation_ref,consumer_ref,pnf_revision_ref,residual_ref,proposition_ref,statement_digest,statement_language,target_prover,da51_address,source_revision_refs,requested_result_kind,dependent_refs,candidate_only,creates_semantic_authority,creates_legal_authority,applicability_promoted,claim_truth_promoted)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,TRUE,FALSE,FALSE,FALSE,FALSE)
        ON CONFLICT (demand_ref) DO NOTHING"#,
        &[&demand.demand_ref,&demand.obligation_ref,&demand.consumer_ref,&demand.pnf_revision_ref,&demand.residual_ref,&demand.proposition_ref,&demand.statement_digest,&demand.statement_language,&demand.target_prover,&demand.da51_address,&demand.source_revision_refs,&demand.requested_result_kind,&demand.dependent_refs],
    )?;
    let loaded = load_demand_tx(tx, &demand.demand_ref)?;
    if !demand_replay_matches(&loaded, demand) {
        return Err(FormalProofBridgeError::ExistingRowConflict);
    }
    Ok(())
}

pub fn persist_route_receipt(database_url: &str, route: &FormalProofRouteReceiptInput) -> Result<(), FormalProofBridgeError> {
    if route.establishes_proof { return Err(FormalProofBridgeError::RouteIsNotProof); }
    for (name, value) in [("route_ref", route.route_ref.as_str()), ("demand_ref", route.demand_ref.as_str()), ("obligation_ref", route.obligation_ref.as_str()), ("statement_digest", route.statement_digest.as_str())] { require_non_empty(name, value)?; }
    let mut client = Client::connect(database_url, NoTls)?;
    let mut tx = client.transaction()?;
    tx.batch_execute(FORMAL_PROOF_BRIDGE_SQL)?;
    let d = tx.query_one("SELECT obligation_ref,statement_digest FROM formal_bridge.demand WHERE demand_ref=$1", &[&route.demand_ref])?;
    let obligation_ref: String = d.get(0);
    let statement_digest: String = d.get(1);
    if obligation_ref != route.obligation_ref { return Err(FormalProofBridgeError::ObligationMismatch); }
    if statement_digest != route.statement_digest { return Err(FormalProofBridgeError::StatementDigestMismatch); }
    tx.execute("INSERT INTO formal_bridge.route_receipt (route_ref,demand_ref,obligation_ref,statement_digest,establishes_proof) VALUES ($1,$2,$3,$4,FALSE) ON CONFLICT (route_ref) DO NOTHING", &[&route.route_ref,&route.demand_ref,&route.obligation_ref,&route.statement_digest])?;
    let loaded = load_route_tx(&mut tx, &route.route_ref)?;
    if !route_replay_matches(&loaded, route) {
        return Err(FormalProofBridgeError::ExistingRowConflict);
    }
    tx.commit()?;
    Ok(())
}

/// Exact locator in the existing ITIR PostgreSQL referee store. No caller
/// supplied certification payload or second receipt store is accepted here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefereeReceiptLocator {
    pub repo: String,
    pub sha: String,
    pub path: String,
    pub canonical_thread_id: String,
}

impl RefereeReceiptLocator {
    fn validate(&self) -> Result<(), FormalProofBridgeError> {
        let valid_component = |s: &str| !s.is_empty() && s.bytes().all(|b|
            b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'));
        let parts: Vec<_> = self.repo.split('/').collect();
        if parts.len() != 2 || !parts.iter().all(|s| valid_component(s) && *s != "." && *s != "..")
            || self.sha.len() != 40 || !self.sha.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            || !self.path.split('/').all(|p| valid_component(p) && p != "." && p != "..")
            || !(self.path.ends_with(".lean") || self.path.ends_with(".agda"))
            || self.canonical_thread_id.trim().is_empty() {
            return Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt);
        }
        Ok(())
    }
}

/// Shared independent referee-store boundary. This never authenticates
/// a caller-supplied JSON object or authorizes a numeric mutation.
fn require_read_only_referee_store(tx:&mut Transaction<'_>)->Result<(),FormalProofBridgeError>{
    let exists: bool = tx.query_one(
        "SELECT to_regclass('formal.referee_receipt') IS NOT NULL", &[])?.get(0);
    if !exists { return Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt); }
    let read_only: bool = tx.query_one(
        "SELECT has_table_privilege(current_user,'formal.referee_receipt','SELECT')
         AND NOT EXISTS(SELECT 1 FROM pg_roles r
           WHERE (pg_has_role(current_user,r.oid,'MEMBER')
               OR pg_has_role(session_user,r.oid,'MEMBER')) AND (
             r.rolsuper OR r.rolcreaterole OR r.rolreplication OR r.rolbypassrls OR has_table_privilege(r.oid,'formal.referee_receipt','INSERT,UPDATE,DELETE,TRUNCATE,TRIGGER')
             OR has_any_column_privilege(r.oid,'formal.referee_receipt','INSERT,UPDATE')
             OR has_schema_privilege(r.oid,'formal','CREATE')))",
        &[])?.get(0);
    if !read_only { return Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt); }
    Ok(())
}

/// Read the existing source-bound kernel receipt, including any independently
/// issued domain binding, in the caller's transaction. Domain consumers must
/// compare their exact binding themselves. Return text to preserve the
/// original bridge's postgres feature set.
pub fn read_source_bound_referee_receipt(
    tx:&mut Transaction<'_>,locator:&RefereeReceiptLocator,
)->Result<String,FormalProofBridgeError>{
    locator.validate()?;
    require_read_only_referee_store(tx)?;
    let row=tx.query_opt("SELECT r.receipt_json::text FROM formal.referee_receipt r
       WHERE r.repo=$1 AND r.sha=$2 AND r.path=$3 AND r.canonical_thread_id=$4
         AND r.receipt_json @> jsonb_build_object(
          'status','verified','kernel_handoff_eligible',true,
          'authority_kind','isolated_kernel_check','candidate_only',false,'establishes_proof',true,
          'handoff',jsonb_build_object('subject_commit',$2::text,'authority_kind','isolated_kernel_check',
              'candidate_only',false,'establishes_proof',true),
          'reference_binding',jsonb_build_object('repo',$1::text,'sha',$2::text,'path',$3::text,
              'canonical_thread_id',$4::text,'authenticated_local_referee',true))
         AND NOT EXISTS(SELECT 1 FROM unnest(ARRAY['source_digest','artifact_digest','checker_digest','dependency_digest']) k(key)
           WHERE jsonb_typeof(r.receipt_json->'handoff'->k.key) IS DISTINCT FROM 'string'
              OR COALESCE(length(r.receipt_json->'handoff'->>k.key),0)=0)",
       &[&locator.repo,&locator.sha,&locator.path,&locator.canonical_thread_id])?;
    row.map(|r|r.get(0)).ok_or(FormalProofBridgeError::UnauthenticatedRefereeReceipt)
}

/// Read the original ITIR #58 table, with the exact SLR premise binding
/// extension issued by an independent referee. The original source-only
/// receipt is insufficient. This consumer must have no direct/inherited
/// or SET ROLE write permission on that table or CREATE on its schema.
/// The trusted PostgreSQL administrator and referee issuance procedure
/// remain the deployment trust boundary.
fn requires_checked_jmd_application(demand: &FormalProofDemand) -> bool {
    demand.target_prover == "jmd" && demand.statement_language == "jmd-recorded-premise-v1"
}

fn premise_route_admissible(demand: &FormalProofDemand, selected: bool) -> bool {
    if demand.obligation_ref.starts_with(SOURCE_PAIR_OBLIGATION_PREFIX) {
        // #80's typed reciprocal route: its cohort owner checks the product.
        // The bridge separately reopens the pair anchor and reciprocal binding.
        return !selected && demand.target_prover == "lean" && demand.statement_language == "lean4";
    }
    requires_checked_jmd_application(demand) == selected
}

fn read_authenticated_referee_receipt(
    tx: &mut Transaction<'_>, locator: &RefereeReceiptLocator,
    demand: &FormalProofDemand, evidence: &FormalEvidenceReceiptInput,
) -> Result<String, FormalProofBridgeError> {
    read_selected_referee_receipt(tx, locator, demand, evidence, None)
}

// Selection is a nomination, not a payment. Match the modern application
// coordinates and complete original premise on the SAME independent row.
fn read_selected_referee_receipt(
    tx: &mut Transaction<'_>, locator: &RefereeReceiptLocator,
    demand: &FormalProofDemand, evidence: &FormalEvidenceReceiptInput,
    selector: Option<(&str, &str, &str, &str)>,
) -> Result<String, FormalProofBridgeError> {
    if !premise_route_admissible(demand, selector.is_some()) {
        return Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt);
    }
    let (checked,candidate,work,preparation) = match selector {
        Some((a,b,c,d)) => {
            if [a,b,d].iter().any(|v| v.len()!=64 || !v.bytes().all(|x| x.is_ascii_digit() || (b'a'..=b'f').contains(&x)))
                || c.trim().is_empty() {
                return Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt);
            }
            (Some(a),Some(b),Some(c),Some(d))
        }
        None => (None,None,None,None),
    };
    let pair = demand.obligation_ref.starts_with(SOURCE_PAIR_OBLIGATION_PREFIX);
    locator.validate()?;
    // Strict binding is exact even when the optional DA51 coordinate
    // is absent. The historical compatibility validator permits extras.
    if demand.da51_address != evidence.da51_address {
        return Err(FormalProofBridgeError::Da51Mismatch);
    }
    require_read_only_referee_store(tx)?;
    // Bind the complete immutable premise coordinates. The original ITIR
    // handoff flags and binding are necessary independently of the new
    // demand-specific extension. Missing or non-boolean flags fail closed.
    let exact = tx.query_opt(
        "SELECT r.receipt_json::text FROM formal.referee_receipt r
          WHERE r.repo=$1 AND r.sha=$2 AND r.path=$3 AND r.canonical_thread_id=$4
          AND r.receipt_json @> jsonb_build_object(
            'status','verified','kernel_handoff_eligible',true,
            'authority_kind','isolated_kernel_check','candidate_only',false,'establishes_proof',true,
            'handoff',jsonb_build_object('subject_commit',$2::text,'authority_kind','isolated_kernel_check',
              'candidate_only',false,'establishes_proof',true,'artifact_digest',$12::text),
            'reference_binding',jsonb_build_object('repo',$1::text,'sha',$2::text,'path',$3::text,
              'canonical_thread_id',$4::text,'authenticated_local_referee',true))
          AND jsonb_typeof(r.receipt_json #> '{handoff,source_digest}')='string'
          AND length(r.receipt_json #>> '{handoff,source_digest}')>0
          AND jsonb_typeof(r.receipt_json #> '{handoff,checker_digest}')='string'
          AND length(r.receipt_json #>> '{handoff,checker_digest}')>0
          AND jsonb_typeof(r.receipt_json #> '{handoff,dependency_digest}')='string'
          AND length(r.receipt_json #>> '{handoff,dependency_digest}')>0
          AND r.receipt_json->'slr_premise_binding'=jsonb_build_object(
             'demand_ref',$5::text,'obligation_ref',$6::text,'consumer_ref',$7::text,
             'pnf_revision_ref',$8::text,'statement_digest',$9::text,'result_kind',$10::text,
             'source_revisions',$11::text[],'artifact_digest',$12::text,
             'checker_revision',$13::text,'dependencies',$14::text[],
             'residual_ref',$15::text,'proposition_ref',$16::text,'da51_address',$17::text,
             'artifact_ref',$18::text,'source_revision',$19::text,'evidence_ref',$20::text,
             'producer',$21::text,'checker',$22::text,'statement_language',$23::text,
             'target_prover',$24::text,'dependent_refs',$25::text[])
          AND (($26::text IS NULL AND ($30::boolean OR
                 (NOT (r.receipt_json ? 'slr_checked_product_binding')
                 AND NOT (r.receipt_json ? 'slr_jmd_application_binding'))))
            OR ($26::text IS NOT NULL
             AND r.receipt_json->'slr_checked_product_binding' @> jsonb_build_object(
                'schema','slr.checked-product-binding.v1','checked_product_sha256',$26::text,
                'product',jsonb_build_object('schema','slr.checked-lean-product.v1',
                    'candidate_product_sha256',$27::text,'statement_digest',$9::text,'artifact_digest',$12::text))
             AND r.receipt_json->'slr_jmd_application_binding' @> jsonb_build_object(
                'schema','slr.jmd-checked-application.v1','checked_product_sha256',$26::text,
                'candidate_product_sha256',$27::text,'work_ref',$28::text,
                'preparation_readset_sha256',$29::text,'demand_ref',$5::text)))",
        &[&locator.repo,&locator.sha,&locator.path,&locator.canonical_thread_id,
          &demand.demand_ref,&demand.obligation_ref,&demand.consumer_ref,&demand.pnf_revision_ref,
          &demand.statement_digest,&demand.requested_result_kind,&demand.source_revision_refs,
          &evidence.artifact_digest,&evidence.checker_revision,&evidence.dependencies,
          &demand.residual_ref,&demand.proposition_ref,&demand.da51_address,&evidence.artifact_ref,
          &evidence.source_revision,&evidence.evidence_ref,&evidence.producer,&evidence.checker,
          &demand.statement_language,&demand.target_prover,&demand.dependent_refs,
          &checked,&candidate,&work,&preparation,&pair])?;
    let raw:String=exact.map(|row|row.get(0)).ok_or(FormalProofBridgeError::UnauthenticatedRefereeReceipt)?;
    if demand.obligation_ref.starts_with(SOURCE_PAIR_OBLIGATION_PREFIX){
        let a=read_source_pair_anchor_tx(tx,demand)?;
        let bound:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM formal.referee_receipt r
          WHERE r.repo=$1 AND r.sha=$2 AND r.path=$3 AND r.canonical_thread_id=$4
          AND r.receipt_json->'slr_reciprocal_query_binding' @> jsonb_build_object(
           'schema','slr-reciprocal-source-query-binding-v1','proof_scope','bounded-source-proposition',
           'family_ref',$5::text,'consumer_ref',$6::text,'query_ref',$7::text,
           'left_selector_ref',$8::text,'right_selector_ref',$9::text,
           'forward_comparison_ref',$10::text,'backward_comparison_ref',$11::text,
           'left_source_revision_ref',$12::text,'right_source_revision_ref',$13::text,
           'statement_digest',$14::text,'evidence_ref',$15::text)
          AND r.receipt_json->'slr_reciprocal_query_answer'->>'query_ref'=$7
          AND r.receipt_json::text=$16)",
          &[&locator.repo,&locator.sha,&locator.path,&locator.canonical_thread_id,&a.family_ref,&a.consumer_ref,&a.query_ref,
            &a.left_selector_ref,&a.right_selector_ref,&a.forward_ref,&a.backward_ref,&a.left_revision_ref,&a.right_revision_ref,
            &a.statement_digest,&evidence.evidence_ref,&raw])?.get(0);
        if !bound{return Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt);}
    }
    Ok(raw)
}

/// Checked readback is a distinct opaque type; a caller-created legacy
/// FormalEvidencePayment cannot substitute for a checked referee receipt.
/// It is still a formal-premise receipt, not current numeric identity,
/// coverage, or authority-debt reconciliation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthenticatedFormalEvidencePayment {
    payment: FormalEvidencePayment,
    locator: RefereeReceiptLocator,
}

impl AuthenticatedFormalEvidencePayment {
    #[must_use]
    pub fn payment(&self) -> &FormalEvidencePayment { &self.payment }
    #[must_use]
    pub fn locator(&self) -> &RefereeReceiptLocator { &self.locator }
}

/// Discover the independent receipt from the original read-only referee
/// inventory, not from caller JSON or an existing unauthenticated payment.
/// Refuse ambiguous locators: the producer must disambiguate its result.
pub fn discover_authenticated_formal_evidence_tx(
    tx:&mut Transaction<'_>,demand_ref:&str,
)->Result<Option<(FormalEvidenceReceiptInput,RefereeReceiptLocator)>,FormalProofBridgeError>{
    discover_authenticated_formal_evidence_selected_tx(tx,demand_ref,None,false)
}

/// Current independent issuance may precede bridge admission. Return the exact
/// authenticated original row, without inserting a payment or authorizing a move.
pub fn discover_authenticated_formal_evidence_tx_with_receipt(
    tx:&mut Transaction<'_>, demand_ref:&str,
)->Result<Option<(FormalEvidenceReceiptInput,RefereeReceiptLocator,String)>,FormalProofBridgeError>{
    discover_authenticated_formal_evidence_selected_tx_with_receipt(tx,demand_ref,None,true)
}

/// Existence is not authentication. A partial persisted pair is a conflict,
/// never an excuse to replace it with a different candidate receipt.
pub fn persisted_formal_evidence_pair_exists_tx(
    tx:&mut Transaction<'_>, evidence_ref:&str,
)->Result<bool,FormalProofBridgeError>{
    require_non_empty("evidence_ref",evidence_ref)?;
    let row=tx.query_one("SELECT EXISTS(SELECT 1 FROM formal_bridge.evidence WHERE evidence_ref=$1),
        EXISTS(SELECT 1 FROM formal_bridge.payment WHERE evidence_ref=$1)",&[&evidence_ref])?;
    let (evidence,payment):(bool,bool)=(row.get(0),row.get(1));
    if evidence!=payment{return Err(FormalProofBridgeError::ExistingRowConflict);}
    Ok(evidence)
}

/// Discover an independently issued application digest for an exact current
/// candidate/readset. Discovery is not payment: the caller must invoke the
/// selected authenticated receiver and verify the complete product binding
/// in this same serializable transaction. Never use another demand's receipt.
pub fn discover_checked_jmd_application_digest_tx(tx:&mut Transaction<'_>,demand_ref:&str,
    candidate:&str,work:&str,preparation:&str)->Result<Option<String>,FormalProofBridgeError>{
    let isolation:String=tx.query_one("SHOW transaction_isolation",&[])?.get(0);
    if isolation!="serializable"{return Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt);}
    require_read_only_referee_store(tx)?;
    let demand=load_open_demand_tx(tx,demand_ref)?;
    if !requires_checked_jmd_application(&demand){return Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt);}
    let rows=tx.query("SELECT DISTINCT r.receipt_json->'slr_checked_product_binding'->>'checked_product_sha256'
       FROM formal.referee_receipt r WHERE r.receipt_json @> jsonb_build_object(
         'status','verified','kernel_handoff_eligible',true,'authority_kind','isolated_kernel_check',
         'candidate_only',false,'establishes_proof',true,
         'slr_jmd_application_binding',jsonb_build_object('schema','slr.jmd-checked-application.v1',
           'demand_ref',$1::text,'candidate_product_sha256',$2::text,'work_ref',$3::text,'preparation_readset_sha256',$4::text))
       AND r.receipt_json->'slr_checked_product_binding'->>'checked_product_sha256'
          =r.receipt_json->'slr_jmd_application_binding'->>'checked_product_sha256'
       LIMIT 2",&[&demand_ref,&candidate,&work,&preparation])?;
    if rows.is_empty(){return Ok(None);}
    if rows.len()!=1{return Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt);}
    let digest:String=rows[0].get(0);
    if digest.len()!=64||!digest.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)){
        return Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt);}
    Ok(Some(digest))
}

/// Select one independently issued application for an exact checked product.
/// Selection narrows discovery; the original exact receipt authentication is
/// still mandatory. Legacy-only is explicit and cannot consume modern rows.
pub fn discover_authenticated_formal_evidence_selected_tx(
    tx:&mut Transaction<'_>,demand_ref:&str,
    product:Option<(&str,&str,&str,&str)>,legacy_only:bool,
)->Result<Option<(FormalEvidenceReceiptInput,RefereeReceiptLocator)>,FormalProofBridgeError>{
    Ok(discover_authenticated_formal_evidence_selected_tx_with_receipt(tx,demand_ref,product,legacy_only)?
        .map(|(evidence,locator,_)|(evidence,locator)))
}

pub fn discover_authenticated_formal_evidence_selected_tx_with_receipt(
    tx:&mut Transaction<'_>,demand_ref:&str,
    product:Option<(&str,&str,&str,&str)>,legacy_only:bool,
)->Result<Option<(FormalEvidenceReceiptInput,RefereeReceiptLocator,String)>,FormalProofBridgeError>{
    let isolation:String=tx.query_one("SHOW transaction_isolation",&[])?.get(0);
    if isolation!="serializable"{return Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt);}
    if legacy_only&&product.is_some(){return Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt);}
    let (checked,candidate,work,preparation)=match product{
        Some((a,b,c,d))=>(Some(a),Some(b),Some(c),Some(d)),
        None=>(None,None,None,None),
    };
    let demand=load_open_demand_tx(tx,demand_ref)?;
    if !premise_route_admissible(&demand, product.is_some()){
        return Ok(None);
    }
    require_read_only_referee_store(tx)?;
    let pair=demand.obligation_ref.starts_with(SOURCE_PAIR_OBLIGATION_PREFIX);
    if pair && legacy_only {return Ok(None);}
    let rows=tx.query("SELECT r.repo,r.sha,r.path,r.canonical_thread_id,
        b.p->>'evidence_ref',b.p->>'producer',b.p->>'artifact_ref',b.p->>'artifact_digest',
        b.p->>'checker',b.p->>'checker_revision',b.p->>'source_revision',
        ARRAY(SELECT jsonb_array_elements_text(CASE WHEN jsonb_typeof(b.p->'dependencies')='array'
             THEN b.p->'dependencies' ELSE '[]'::jsonb END))
        FROM formal.referee_receipt r
        CROSS JOIN LATERAL (SELECT r.receipt_json->'slr_premise_binding' AS p) b
        WHERE b.p @> jsonb_build_object('demand_ref',$1::text,'obligation_ref',$2::text,
            'consumer_ref',$3::text,'pnf_revision_ref',$4::text,'statement_digest',$5::text,
            'result_kind',$6::text,'source_revisions',$7::text[],
            'residual_ref',$8::text,'proposition_ref',$9::text,'da51_address',$10::text,
            'statement_language',$11::text,'target_prover',$12::text,'dependent_refs',$13::text[])
          AND r.receipt_json @> '{\"status\":\"verified\",\"kernel_handoff_eligible\":true,
              \"authority_kind\":\"isolated_kernel_check\",\"candidate_only\":false,\"establishes_proof\":true}'::jsonb
          AND ($14::text IS NULL OR (
             r.receipt_json->'slr_checked_product_binding'->>'checked_product_sha256'=$14
             AND r.receipt_json->'slr_jmd_application_binding'->>'checked_product_sha256'=$14
             AND r.receipt_json->'slr_jmd_application_binding'->>'candidate_product_sha256'=$15
             AND r.receipt_json->'slr_jmd_application_binding'->>'work_ref'=$16
             AND r.receipt_json->'slr_jmd_application_binding'->>'preparation_readset_sha256'=$17))
          AND (($14::text IS NOT NULL AND NOT $18::boolean) OR ($19::boolean AND NOT $18::boolean) OR (NOT (r.receipt_json ? 'slr_checked_product_binding')
             AND NOT (r.receipt_json ? 'slr_jmd_application_binding')))
        ORDER BY r.repo,r.sha,r.path,r.canonical_thread_id LIMIT 2",
        &[&demand.demand_ref,&demand.obligation_ref,&demand.consumer_ref,&demand.pnf_revision_ref,
          &demand.statement_digest,&demand.requested_result_kind,&demand.source_revision_refs,
          &demand.residual_ref,&demand.proposition_ref,&demand.da51_address,
          &demand.statement_language,&demand.target_prover,&demand.dependent_refs,
          &checked,&candidate,&work,&preparation,&legacy_only,&pair])?;
    if rows.is_empty(){return Ok(None);}
    if rows.len()!=1{return Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt);}
    let row=&rows[0];
    let value=|i:usize|row.get::<_,Option<String>>(i)
        .filter(|s|!s.trim().is_empty()).ok_or(FormalProofBridgeError::UnauthenticatedRefereeReceipt);
    let locator=RefereeReceiptLocator{repo:row.get(0),sha:row.get(1),path:row.get(2),canonical_thread_id:row.get(3)};
    let evidence=FormalEvidenceReceiptInput{
        evidence_ref:value(4)?,demand_ref:demand.demand_ref.clone(),obligation_ref:demand.obligation_ref.clone(),
        da51_address:demand.da51_address.clone(),producer:value(5)?,artifact_ref:value(6)?,
        artifact_digest:value(7)?,statement_digest:demand.statement_digest.clone(),checker:value(8)?,
        checker_revision:value(9)?,source_revision:value(10)?,result_kind:demand.requested_result_kind.clone(),
        certification_state:"kernel-certified".into(),dependencies:row.get(11),
        establishes_formal_premise:true,creates_legal_authority:false,applicability_promoted:false,claim_truth_promoted:false,
    };
    validate_formal_evidence_payment(&demand,&evidence)?;
    // Contains is merely the indexed nomination. Exact full binding,
    // immutable source and checker handoff, and privilege checks remain
    // the original authority. No weaker discovery-only payment exists.
    let raw=read_selected_referee_receipt(tx,&locator,&demand,&evidence,product)?;
    Ok(Some((evidence,locator,raw)))
}

/// Strict production entrypoint. An independently issued exact demand
/// binding must already exist in the original referee store. This pays
/// only the formal premise; it does not close a numeric identity demand.
pub fn persist_authenticated_formal_evidence(
    database_url: &str, evidence: &FormalEvidenceReceiptInput,
    locator: &RefereeReceiptLocator,
) -> Result<AuthenticatedFormalEvidencePayment, FormalProofBridgeError> {
    let payment = persist_formal_evidence_inner(database_url, evidence, Some(locator))?;
    Ok(AuthenticatedFormalEvidencePayment { payment, locator: locator.clone() })
}

/// Reopen existing immutable bridge evidence/payment and the independently
/// stored referee row in one serializable snapshot. A historical payment
/// or a copied authentication result is never enough on its own.
pub fn reopen_authenticated_formal_evidence(
    database_url: &str, evidence_ref: &str, locator: &RefereeReceiptLocator,
) -> Result<AuthenticatedFormalEvidencePayment, FormalProofBridgeError> {
    require_non_empty("evidence_ref", evidence_ref)?;
    let mut client = Client::connect(database_url, NoTls)?;
    let mut tx = client.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE READ ONLY")?;
    let checked = reopen_authenticated_formal_evidence_tx(&mut tx, evidence_ref, locator)?;
    tx.commit()?;
    Ok(checked)
}

/// Transaction-local JMD/DASHI formal evidence adapter. The caller owns
/// the serializable transaction and its domain-specific current-state gate.
/// This authenticates a formal premise only, never numeric identity.
/// Do not reuse the return value across transactions for admission.
pub fn reopen_authenticated_formal_evidence_tx(
    tx: &mut Transaction<'_>, evidence_ref: &str, locator: &RefereeReceiptLocator,
) -> Result<AuthenticatedFormalEvidencePayment, FormalProofBridgeError> {
    reopen_authenticated_formal_evidence_tx_with_receipt(tx, evidence_ref, locator)
        .map(|(checked, _)| checked)
}

/// Reuse the exact independently authenticated row for domain-specific checks.
/// The receipt text is the SAME row that satisfies the complete premise
/// binding, not a second, weaker source-only lookup. It is not an admission
/// token: the caller must still check domain scope and current state within
/// this transaction, and must reopen both on later admission boundaries.
pub fn reopen_authenticated_formal_evidence_tx_with_receipt(
    tx: &mut Transaction<'_>, evidence_ref: &str, locator: &RefereeReceiptLocator,
) -> Result<(AuthenticatedFormalEvidencePayment, String), FormalProofBridgeError> {
    reopen_formal_evidence_on_tx(tx,evidence_ref,locator,None)
}

/// The registered-work owner must validate the current preparation and
/// checked product before calling this selected reader.
pub fn reopen_selected_jmd_application_tx_with_receipt(
    tx:&mut Transaction<'_>, evidence_ref:&str, locator:&RefereeReceiptLocator,
    selector:(&str,&str,&str,&str),
)->Result<(AuthenticatedFormalEvidencePayment,String),FormalProofBridgeError>{
    reopen_formal_evidence_on_tx(tx,evidence_ref,locator,Some(selector))
}

fn reopen_formal_evidence_on_tx(
    tx:&mut Transaction<'_>, evidence_ref:&str, locator:&RefereeReceiptLocator,
    selector:Option<(&str,&str,&str,&str)>,
)->Result<(AuthenticatedFormalEvidencePayment,String),FormalProofBridgeError>{
    require_non_empty("evidence_ref", evidence_ref)?;
    let isolation: String = tx.query_one("SHOW transaction_isolation", &[])?.get(0);
    if isolation != "serializable" {
        return Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt);
    }
    let evidence = load_evidence_tx(tx, evidence_ref)?;
    let demand = load_demand_tx(tx, &evidence.demand_ref)?;
    require_existing_inputs(tx, &demand)?;
    let expected = validate_formal_evidence_payment(&demand, &evidence)?;
    let receipt = read_selected_referee_receipt(tx, locator, &demand, &evidence, selector)?;
    let payment = load_payment_tx(tx, evidence_ref)?;
    if !payment_replay_matches(&payment, &expected) {
        return Err(FormalProofBridgeError::ExistingRowConflict);
    }
    Ok((AuthenticatedFormalEvidencePayment { payment, locator: locator.clone() }, receipt))
}

/// Historical structural transport/replay ABI. Its returned payment is
/// not evidence of independent referee authentication. New governed
/// consumers must use persist_authenticated_formal_evidence instead.
pub fn persist_and_validate_formal_evidence(database_url: &str, evidence: &FormalEvidenceReceiptInput) -> Result<FormalEvidencePayment, FormalProofBridgeError> {
    persist_formal_evidence_inner(database_url, evidence, None)
}

fn persist_formal_evidence_inner(database_url: &str, evidence: &FormalEvidenceReceiptInput,
    locator: Option<&RefereeReceiptLocator>,
) -> Result<FormalEvidencePayment, FormalProofBridgeError> {
    evidence.validate()?;
    let mut client = Client::connect(database_url, NoTls)?;
    let mut tx = client.transaction()?;
    if locator.is_some() {
        tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE")?;
    }
    // Explicit install_schema owns schema setup for the strict runtime
    // role; do not require DDL rights on each authenticated payment.
    if locator.is_none() { tx.batch_execute(FORMAL_PROOF_BRIDGE_SQL)?; }
    let payment=persist_formal_evidence_on_tx(&mut tx,evidence,locator,None)?;
    tx.commit()?;
    Ok(payment)
}

/// Existing payment owner, now callable by a domain that must atomically
/// check the current campaign and independently issued extension first.
/// No schema installation or authority inference occurs in this transaction.
pub fn persist_authenticated_formal_evidence_tx(
    tx:&mut Transaction<'_>, evidence:&FormalEvidenceReceiptInput, locator:&RefereeReceiptLocator,
)->Result<AuthenticatedFormalEvidencePayment,FormalProofBridgeError>{
    let isolation:String=tx.query_one("SHOW transaction_isolation",&[])?.get(0);
    if isolation!="serializable"{return Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt);}
    let payment=persist_formal_evidence_on_tx(tx,evidence,Some(locator),None)?;
    Ok(AuthenticatedFormalEvidencePayment{payment,locator:locator.clone()})
}

/// Modern JMD source-level production route. The PG domain owner must
/// validate the work-local preparation and checked-product contract in
/// this same serializable transaction before calling this receiver.
/// Re-discover exact selected evidence; a generic payment cannot bypass
/// this route. Database roles remain the actual security boundary.
pub fn persist_selected_jmd_application_tx(tx:&mut Transaction<'_>,
    evidence:&FormalEvidenceReceiptInput,locator:&RefereeReceiptLocator,
    selector:(&str,&str,&str,&str))->Result<AuthenticatedFormalEvidencePayment,FormalProofBridgeError>{
    let demand=load_open_demand_tx(tx,&evidence.demand_ref)?;
    if !requires_checked_jmd_application(&demand){
        return Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt);
    }
    let Some((selected,selected_locator))=discover_authenticated_formal_evidence_selected_tx(
        tx,&demand.demand_ref,Some(selector),false)? else{
        return Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt);
    };
    if &selected_locator!=locator||!evidence_replay_matches(&selected,evidence){
        return Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt);
    }
    let payment=persist_formal_evidence_on_tx(tx,evidence,Some(locator),Some(selector))?;
    Ok(AuthenticatedFormalEvidencePayment{payment,locator:locator.clone()})
}
fn persist_formal_evidence_on_tx(
    tx:&mut Transaction<'_>, evidence:&FormalEvidenceReceiptInput, locator:Option<&RefereeReceiptLocator>,
    selector:Option<(&str,&str,&str,&str)>,
)->Result<FormalEvidencePayment,FormalProofBridgeError>{
    evidence.validate()?;
    let demand = load_demand_tx(tx, &evidence.demand_ref)?;
    if !premise_route_admissible(&demand, selector.is_some())
        || (demand.obligation_ref.starts_with(SOURCE_PAIR_OBLIGATION_PREFIX) && locator.is_none()) {
        return Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt);
    }
    let payment = validate_formal_evidence_payment(&demand, evidence)?;
    if let Some(locator) = locator {
        require_existing_inputs(tx, &demand)?;
        read_selected_referee_receipt(tx, locator, &demand, evidence, selector)?;
    }
    tx.execute(
        r#"INSERT INTO formal_bridge.evidence
        (evidence_ref,demand_ref,obligation_ref,da51_address,producer,artifact_ref,artifact_digest,statement_digest,checker,checker_revision,source_revision,result_kind,certification_state,dependencies,establishes_formal_premise,creates_legal_authority,applicability_promoted,claim_truth_promoted)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,TRUE,FALSE,FALSE,FALSE)
        ON CONFLICT (evidence_ref) DO NOTHING"#,
        &[&evidence.evidence_ref,&evidence.demand_ref,&evidence.obligation_ref,&evidence.da51_address,&evidence.producer,&evidence.artifact_ref,&evidence.artifact_digest,&evidence.statement_digest,&evidence.checker,&evidence.checker_revision,&evidence.source_revision,&evidence.result_kind,&evidence.certification_state,&evidence.dependencies],
    )?;
    let loaded_evidence = load_evidence_tx(tx, &evidence.evidence_ref)?;
    if !evidence_replay_matches(&loaded_evidence, evidence) {
        return Err(FormalProofBridgeError::ExistingRowConflict);
    }
    tx.execute(
        "INSERT INTO formal_bridge.payment (evidence_ref,demand_ref,obligation_ref,statement_digest,reopen_refs,formal_premise_paid,creates_legal_authority,applicability_promoted,claim_truth_promoted) VALUES ($1,$2,$3,$4,$5,TRUE,FALSE,FALSE,FALSE) ON CONFLICT (evidence_ref) DO NOTHING",
        &[&payment.evidence_ref,&payment.demand_ref,&payment.obligation_ref,&payment.statement_digest,&payment.reopen_refs],
    )?;
    let loaded_payment = load_payment_tx(tx, &payment.evidence_ref)?;
    if !payment_replay_matches(&loaded_payment, &payment) {
        return Err(FormalProofBridgeError::ExistingRowConflict);
    }
    Ok(payment)
}

/// A historical independently authenticated artifact is not a payment of the
/// current demand. All scope differences remain visible to the next referee.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetainedProofScopeDelta {
    pub changed_fields: Vec<&'static str>,
    pub added_source_revisions: Vec<String>,
    pub removed_source_revisions: Vec<String>,
    pub added_dependent_refs: Vec<String>,
    pub removed_dependent_refs: Vec<String>,
}

fn set_delta(old: &[String], new: &[String]) -> (Vec<String>, Vec<String>) {
    let a: BTreeSet<_> = old.iter().cloned().collect();
    let b: BTreeSet<_> = new.iter().cloned().collect();
    (b.difference(&a).cloned().collect(), a.difference(&b).cloned().collect())
}

/// Exact coordinates, not fuzzy semantic equivalence. Ordered-array changes
/// are reported even if their set differences are empty. The evidence's own
/// dependency list is retained separately, not silently equated with either
/// demand's dependent refs (inverse consumers).
pub fn retained_proof_scope_delta(old: &FormalProofDemand, new: &FormalProofDemand)
    -> RetainedProofScopeDelta {
    let mut changed_fields = Vec::new();
    macro_rules! changed {
        ($($f:ident),+ $(,)?) => { $(if old.$f != new.$f {
            changed_fields.push(stringify!($f));
        })+ };
    }
    changed!(demand_ref, obligation_ref, consumer_ref, pnf_revision_ref,
        residual_ref, proposition_ref, statement_digest, statement_language,
        target_prover, da51_address, source_revision_refs, requested_result_kind,
        dependent_refs, candidate_only, creates_semantic_authority,
        creates_legal_authority, applicability_promoted, claim_truth_promoted);
    let (added_source_revisions, removed_source_revisions) =
        set_delta(&old.source_revision_refs, &new.source_revision_refs);
    let (added_dependent_refs, removed_dependent_refs) =
        set_delta(&old.dependent_refs, &new.dependent_refs);
    RetainedProofScopeDelta { changed_fields, added_source_revisions,
        removed_source_revisions, added_dependent_refs, removed_dependent_refs }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetainedProofDonor {
    pub original_demand: FormalProofDemand,
    pub evidence: FormalEvidenceReceiptInput,
    pub locator: RefereeReceiptLocator,
    pub scope_delta: RetainedProofScopeDelta,
    // Same strict authenticated source row; kept private to prevent caller
    // construction of a supposedly discovered donor. Historical only.
    original_receipt: String,
}

impl RetainedProofDonor {
    pub fn original_receipt(&self) -> &str { &self.original_receipt }
}

/// The page counts *examined* catalogue rows, including refusals. A cursor
/// advances across refused rows too. No match is not a negative proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetainedProofPage {
    pub current_demand: FormalProofDemand,
    pub donors: Vec<RetainedProofDonor>,
    pub examined: usize,
    pub refused: Vec<String>,
    pub next_after: Option<String>,
}

fn same_statement_route(old: &FormalProofDemand, new: &FormalProofDemand) -> bool {
    old.statement_digest == new.statement_digest &&
        old.statement_language == new.statement_language &&
        old.target_prover == new.target_prover &&
        old.requested_result_kind == new.requested_result_kind
}

/// Read the original persistent bridge, not a new catalogue or an authority
/// cache. Only the requested current demand needs to be open. An old proof
/// whose original obligation is closed can still be a useful donor. Its exact
/// historical independent receipt must *currently* exist and authenticate its
/// original immutable coordinates; no old receipt pays a different demand.
/// Bounded keyset discovery is explicitly incomplete outside the exact
/// statement/language/prover/result route or beyond the returned cursor.
pub fn discover_retained_proof_tx(
    tx: &mut Transaction<'_>, current_demand_ref: &str, after: &str, limit: usize,
) -> Result<RetainedProofPage, FormalProofBridgeError> {
    require_non_empty("current_demand_ref", current_demand_ref)?;
    if !(1..=64).contains(&limit) {
        return Err(FormalProofBridgeError::InvalidDiscoveryLimit);
    }
    let isolation: String = tx.query_one("SHOW transaction_isolation", &[])?.get(0);
    let read_only: String = tx.query_one("SHOW transaction_read_only", &[])?.get(0);
    if isolation != "serializable" || read_only != "on" {
        return Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt);
    }
    require_read_only_referee_store(tx)?;
    let current = load_demand_tx(tx, current_demand_ref)?;
    current.validate()?;
    require_existing_inputs(tx, &current)?;
    // A modern product must be discovered through the independently issued
    // selected application route, not by downgrading to the legacy catalogue.
    if !premise_route_admissible(&current, false)
        || current.obligation_ref.starts_with(SOURCE_PAIR_OBLIGATION_PREFIX) {
        return Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt);
    }
    let count = (limit + 1) as i64;
    let rows = tx.query(
        "SELECT e.evidence_ref FROM formal_bridge.demand d
           JOIN formal_bridge.evidence e ON e.demand_ref=d.demand_ref
           JOIN formal_bridge.payment p ON p.evidence_ref=e.evidence_ref
         WHERE d.statement_digest=$1 AND d.statement_language=$2
           AND d.target_prover=$3 AND d.requested_result_kind=$4
           AND d.consumer_ref=$7
           AND d.obligation_ref NOT LIKE 'source-pair-obligation:%'
           AND e.evidence_ref COLLATE \"C\">$5::text COLLATE \"C\"
         ORDER BY e.evidence_ref COLLATE \"C\" LIMIT $6",
        &[&current.statement_digest,&current.statement_language,&current.target_prover,
          &current.requested_result_kind,&after,&count,&current.consumer_ref])?;
    let next_after = if rows.len()>limit {
        Some(rows[limit-1].get::<_,String>(0))
    } else { None };
    let mut donors = Vec::new();
    let mut refused = Vec::new();
    let examined = rows.len().min(limit);
    for row in rows.into_iter().take(limit) {
        let evidence_ref: String = row.get(0);
        let evidence = load_evidence_tx(tx, &evidence_ref)?;
        let old = load_demand_tx(tx, &evidence.demand_ref)?;
        let payment = load_payment_tx(tx, &evidence_ref)?;
        let valid = validate_formal_evidence_payment(&old, &evidence)
            .is_ok_and(|expected| payment_replay_matches(&payment,&expected));
        if old.consumer_ref != current.consumer_ref {
            return Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt);
        }
        if !valid || !same_statement_route(&old,&current) || !premise_route_admissible(&old, false)
            || old.obligation_ref.starts_with(SOURCE_PAIR_OBLIGATION_PREFIX) {
            refused.push(evidence_ref);
            continue;
        }
        // Untrusted locator discovery only; authenticate below using the
        // existing complete premise predicate, never JSON similarity alone.
        let locators = tx.query(
            "SELECT repo,sha,path,canonical_thread_id FROM formal.referee_receipt
             WHERE receipt_json #>> '{slr_premise_binding,evidence_ref}'=$1
             LIMIT 2", &[&evidence_ref])?;
        if locators.len()!=1 {
            refused.push(evidence_ref);
            continue;
        }
        let row=&locators[0];
        let locator=RefereeReceiptLocator { repo:row.get(0),sha:row.get(1),
            path:row.get(2),canonical_thread_id:row.get(3) };
        match read_authenticated_referee_receipt(tx,&locator,&old,&evidence) {
            Ok(original_receipt) => donors.push(RetainedProofDonor {
                scope_delta:retained_proof_scope_delta(&old,&current),
                original_demand:old,evidence,locator,original_receipt,
            }),
            Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt |
                FormalProofBridgeError::Da51Mismatch) => refused.push(evidence_ref),
            Err(e) => return Err(e),
        }
    }
    Ok(RetainedProofPage { current_demand:current, donors, examined, refused, next_after })
}

pub fn discover_retained_proof(
    database_url: &str, current_demand_ref: &str, after: &str, limit: usize,
) -> Result<RetainedProofPage, FormalProofBridgeError> {
    let mut client = Client::connect(database_url, NoTls)?;
    let mut tx = client.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let page=discover_retained_proof_tx(&mut tx,current_demand_ref,after,limit)?;
    tx.commit()?;
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modern_and_source_pair_cannot_downgrade_to_legacy_payment() {
        let mut d = demand();
        assert!(premise_route_admissible(&d, false));
        assert!(!premise_route_admissible(&d, true));
        d.target_prover = "jmd".into();
        d.statement_language = "jmd-recorded-premise-v1".into();
        assert!(!premise_route_admissible(&d, false));
        assert!(premise_route_admissible(&d, true));
        d.obligation_ref = "source-pair-obligation:held".into();
        assert!(!premise_route_admissible(&d, false));
        assert!(!premise_route_admissible(&d, true));
        d.target_prover="lean".into();
        d.statement_language="lean4".into();
        assert!(premise_route_admissible(&d, false));
        assert!(!premise_route_admissible(&d, true));
    }

    fn demand() -> FormalProofDemand {
        FormalProofDemand {
            demand_ref: "formal-demand:1".into(), obligation_ref: "obligation:1".into(), consumer_ref: "consumer:1".into(), pnf_revision_ref: "pnf:1".into(), residual_ref: "residual:1".into(), proposition_ref: Some("proposition:1".into()), statement_digest: "sha256:statement-a".into(), statement_language: "lean4".into(), target_prover: "lean".into(), da51_address: Some("0xDA51831100800000".into()), source_revision_refs: vec!["source:1".into()], requested_result_kind: "formal-proof".into(), dependent_refs: vec!["dependent:1".into()], candidate_only: true, creates_semantic_authority: false, creates_legal_authority: false, applicability_promoted: false, claim_truth_promoted: false,
        }
    }

    fn evidence() -> FormalEvidenceReceiptInput {
        FormalEvidenceReceiptInput {
            evidence_ref: "evidence:1".into(), demand_ref: "formal-demand:1".into(), obligation_ref: "obligation:1".into(), da51_address: Some("0xDA51831100800000".into()), producer: "lean-kernel".into(), artifact_ref: "artifact:1".into(), artifact_digest: "sha256:artifact".into(), statement_digest: "sha256:statement-a".into(), checker: "lean".into(), checker_revision: "lean:head".into(), source_revision: "source:1".into(), result_kind: "formal-proof".into(), certification_state: "kernel-certified".into(), dependencies: vec![], establishes_formal_premise: true, creates_legal_authority: false, applicability_promoted: false, claim_truth_promoted: false,
        }
    }

    #[test]
    fn referee_locator_refuses_unpinned_and_traversal_coordinates() {
        let valid = RefereeReceiptLocator {
            repo: "owner/proofs".into(), sha: "a".repeat(40),
            path: "DASHI/Proof.lean".into(), canonical_thread_id: "thread:1".into(),
        };
        assert!(valid.validate().is_ok());
        let mut foreign = valid.clone();
        foreign.path = "../Proof.lean".into();
        assert!(foreign.validate().is_err());
        foreign = valid.clone();
        foreign.sha = "main".into();
        assert!(foreign.validate().is_err());
        foreign = valid.clone();
        foreign.canonical_thread_id.clear();
        assert!(foreign.validate().is_err());
    }

    #[test]
    fn retained_catalogue_scope_is_not_current_payment() {
        let old=demand();
        assert!(retained_proof_scope_delta(&old,&old).changed_fields.is_empty());
        let mut new=old.clone();
        new.demand_ref="new-demand".into();
        new.consumer_ref="new-consumer".into();
        new.obligation_ref="new-obligation".into();
        new.source_revision_refs=vec!["source:2".into()];
        new.dependent_refs=vec!["dependent:2".into()];
        let delta=retained_proof_scope_delta(&old,&new);
        assert_eq!(delta.changed_fields,vec!["demand_ref","obligation_ref","consumer_ref",
            "source_revision_refs","dependent_refs"]);
        assert_eq!(delta.added_source_revisions,vec!["source:2"]);
        assert_eq!(delta.removed_source_revisions,vec!["source:1"]);
        assert_eq!(delta.added_dependent_refs,vec!["dependent:2"]);
        assert_eq!(delta.removed_dependent_refs,vec!["dependent:1"]);
        assert!(same_statement_route(&old,&new));
        assert!(validate_formal_evidence_payment(&new,&evidence()).is_err());
        for i in 0..4 {
            let mut other=new.clone();
            match i {
                0=>other.statement_digest="foreign".into(),
                1=>other.statement_language="agda".into(),
                2=>other.target_prover="other".into(),
                _=>other.requested_result_kind="other".into(),
            }
            assert!(!same_statement_route(&old,&other));
        }
        let mut a=old.clone();
        a.source_revision_refs.push("source:2".into());
        let mut b=a.clone();
        b.source_revision_refs.reverse();
        let delta=retained_proof_scope_delta(&a,&b);
        assert_eq!(delta.changed_fields,vec!["source_revision_refs"]);
        assert!(delta.added_source_revisions.is_empty());
        assert!(delta.removed_source_revisions.is_empty());
    }

    #[test]
    fn wrong_obligation_fails_closed() {
        let d = demand();
        let mut e = evidence();
        e.obligation_ref = "obligation:other".into();
        assert_eq!(validate_formal_evidence_payment(&d, &e), Err(FormalProofBridgeError::ObligationMismatch));
    }

    #[test]
    fn wrong_statement_digest_fails_closed() {
        let d = demand();
        let mut e = evidence();
        e.statement_digest = "sha256:changed".into();
        assert_eq!(validate_formal_evidence_payment(&d, &e), Err(FormalProofBridgeError::StatementDigestMismatch));
    }

    #[test]
    fn route_is_never_proof() {
        let route = FormalProofRouteReceiptInput { route_ref: "route:1".into(), demand_ref: "formal-demand:1".into(), obligation_ref: "obligation:1".into(), statement_digest: "sha256:statement-a".into(), establishes_proof: false };
        assert!(!route.can_pay_formal_obligation());
    }

    #[test]
    fn payment_reopens_only_declared_refs_and_never_legal_authority() {
        let payment = validate_formal_evidence_payment(&demand(), &evidence()).unwrap();
        assert_eq!(payment.reopen_refs, vec!["dependent:1"]);
        assert!(payment.formal_premise_paid);
        assert!(!payment.creates_legal_authority);
        assert!(!payment.applicability_promoted);
        assert!(!payment.claim_truth_promoted);
    }
}

mod reviewed_registration;
pub use reviewed_registration::{ReviewedPnfDemandRegistration,prepare_reviewed_pnf_demand_tx,register_reviewed_pnf_demand};
