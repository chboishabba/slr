//! Native reverse registration for the original reviewed-PNF route.
//! Reuses the original Mabo-compatible identity; no new obligation or authority.
use super::{FormalProofDemand,persist_formal_demand_tx,FORMAL_PROOF_BRIDGE_SQL};
use postgres::{Client,NoTls,Transaction,IsolationLevel};
use sha2::{Digest,Sha256};

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct ReviewedPnfDemandRegistration {
    pub demand:FormalProofDemand,
    pub controversy_ref:String,
    pub route_query:String,
    pub obligation_kind_ref:String,
    pub required_by:String,
}

fn stable_ref(prefix: &str, parts: &[&str]) -> String {
    let mut hasher = Sha256::new();
    for part in parts {
        let bytes = part.as_bytes();
        hasher.update((bytes.len() as u64).to_be_bytes());
        hasher.update(bytes);
    }
    format!("{prefix}:sha256:{:x}", hasher.finalize())
}


/// Prepare a candidate from the existing obligation, residual, review and
/// factor. The legacy optional PNF coordinate is checked, never used to choose
/// the factor. The historical Agda route identity is retained.
pub fn prepare_reviewed_pnf_demand_tx(tx:&mut Transaction<'_>,obligation_ref:&str,residual_ref:&str,
    expected_pnf_revision:Option<&str>,da51_address:Option<String>)->Result<ReviewedPnfDemandRegistration,String>{
    if obligation_ref.trim().is_empty()||residual_ref.trim().is_empty()||
        da51_address.as_ref().is_some_and(|r|r.trim().is_empty()){
        return Err("missing reviewed registration coordinate".into());
    }
    let obligation_ref=obligation_ref.to_owned();
    let residual_ref=residual_ref.to_owned();
    let obligation = tx
        .query_opt(
            r#"
            SELECT o.controversy_ref,
                   o.proposition_fibre_ref,
                   o.kind_ref,
                   o.required_by,
                   f.reviewed_evidence_ref
            FROM legal_controversy.proof_obligation o
            JOIN legal_controversy.proposition_fibre f
              ON f.fibre_ref = o.proposition_fibre_ref
            WHERE o.obligation_ref=$1
              AND o.is_open
              AND o.candidate_only
              AND NOT o.creates_semantic_authority
              AND NOT o.creates_legal_authority
              AND NOT o.applicability_promoted
              AND NOT o.claim_truth_promoted
            "#,
            &[&obligation_ref],
        )
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "obligation_ref does not reopen one open non-promoting proof obligation".to_string())?;

    let controversy_ref: String = obligation.get(0);
    let proposition_fibre_ref: String = obligation.get(1);
    let obligation_kind_ref: String = obligation.get(2);
    let required_by: String = obligation.get(3);
    let reviewed_evidence_ref: Option<String> = obligation.get(4);
    let reviewed_evidence_ref = reviewed_evidence_ref
        .ok_or_else(|| "proof-obligation fibre has no reviewed evidence coordinate".to_string())?;

    let reviewed = tx
        .query_opt(
            r#"
            SELECT consumer_ref,
                   proposition_ref,
                   source_revision_ref,
                   pnf_revision_ref,
                   candidate_only,
                   creates_semantic_authority,
                   applicability_promoted,
                   claim_truth_promoted
            FROM semantic.reviewed_evidence_coordinate
            WHERE reviewed_evidence_ref=$1
            "#,
            &[&reviewed_evidence_ref],
        )
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "reviewed evidence coordinate is missing".to_string())?;

    let consumer_ref: String = reviewed.get(0);
    let proposition_ref: String = reviewed.get(1);
    let source_revision_ref: String = reviewed.get(2);
    let reviewed_pnf_revision_ref: String = reviewed.get(3);
    let pnf_revision_ref=reviewed_pnf_revision_ref.clone();
    let candidate_only: bool = reviewed.get(4);
    let creates_semantic_authority: bool = reviewed.get(5);
    let applicability_promoted: bool = reviewed.get(6);
    let claim_truth_promoted: bool = reviewed.get(7);
    if expected_pnf_revision.is_some_and(|r|r!=reviewed_pnf_revision_ref)
        || !candidate_only
        || creates_semantic_authority
        || applicability_promoted
        || claim_truth_promoted
    {
        return Err("reviewed evidence does not match the requested non-promoting PNF revision".into());
    }

    let residual = tx
        .query_opt(
            r#"
            SELECT unresolved_question,
                   target_evidence_query,
                   applicant_fibre_ref,
                   respondent_fibre_ref,
                   candidate_only,
                   creates_semantic_authority,
                   creates_legal_authority,
                   applicability_promoted,
                   claim_truth_promoted
            FROM legal_controversy.residual
            WHERE residual_ref=$1 AND controversy_ref=$2
            "#,
            &[&residual_ref, &controversy_ref],
        )
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "residual_ref does not belong to the obligation controversy".to_string())?;
    let unresolved_question: String = residual.get(0);
    let target_evidence_query: Option<String> = residual.get(1);
    let applicant_fibre_ref: String = residual.get(2);
    let respondent_fibre_ref: String = residual.get(3);
    let residual_candidate_only: bool = residual.get(4);
    let residual_semantic_authority: bool = residual.get(5);
    let residual_legal_authority: bool = residual.get(6);
    let residual_applicability: bool = residual.get(7);
    let residual_truth: bool = residual.get(8);
    if proposition_fibre_ref != applicant_fibre_ref
        && proposition_fibre_ref != respondent_fibre_ref
    {
        return Err("obligation proposition fibre is not one side of the requested residual".into());
    }
    if !residual_candidate_only
        || residual_semantic_authority
        || residual_legal_authority
        || residual_applicability
        || residual_truth
    {
        return Err("residual crosses an authority/promotion boundary".into());
    }

    let factor = tx
        .query_opt(
            "SELECT encode(factor_sha256,'hex') FROM algebra.factor_revision WHERE factor_revision_ref=$1",
            &[&pnf_revision_ref],
        )
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "reviewed PNF factor revision is missing".to_string())?;
    let factor_digest_hex: String = factor.get(0);
    if factor_digest_hex.len() != 64 || !factor_digest_hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return Err("persisted factor revision digest is not a SHA-256 value".into());
    }
    let statement_digest = format!("sha256:{}", factor_digest_hex.to_ascii_lowercase());

    let query = target_evidence_query
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(unresolved_question);
    if query.trim().is_empty() {
        return Err("persisted residual does not supply a formal routing query".into());
    }

    let da51_part = da51_address.as_deref().unwrap_or("");
    let demand_ref = stable_ref(
        "formal-demand:mabo",
        &[
            "slr-formal-demand:mabo:v1",
            &obligation_ref,
            &pnf_revision_ref,
            &residual_ref,
            &consumer_ref,
            &proposition_ref,
            &source_revision_ref,
            &statement_digest,
            "reviewed-pnf",
            "agda",
            "formal-proof",
            da51_part,
        ],
    );

    let demand = FormalProofDemand {
        demand_ref: demand_ref.clone(),
        obligation_ref: obligation_ref.clone(),
        consumer_ref: consumer_ref.clone(),
        pnf_revision_ref: pnf_revision_ref.clone(),
        residual_ref: residual_ref.clone(),
        proposition_ref: Some(proposition_ref.clone()),
        statement_digest: statement_digest.clone(),
        statement_language: "reviewed-pnf".into(),
        target_prover: "agda".into(),
        da51_address: da51_address.clone(),
        source_revision_refs: vec![source_revision_ref.clone()],
        requested_result_kind: "formal-proof".into(),
        dependent_refs: vec![residual_ref.clone()],
        candidate_only: true,
        creates_semantic_authority: false,
        creates_legal_authority: false,
        applicability_promoted: false,
        claim_truth_promoted: false,
    };

    demand.validate().map_err(|e|e.to_string())?;
    Ok(ReviewedPnfDemandRegistration{demand,controversy_ref,route_query:query,obligation_kind_ref,required_by})
}

/// Legacy receiver now delegates to the native transaction constructor.
/// The PG source-store receiver can additionally perform the full factor
/// inverse before calling the same registration transaction owner.
pub fn register_reviewed_pnf_demand(database_url:&str,obligation_ref:&str,residual_ref:&str,
    expected_pnf_revision:Option<&str>,da51_address:Option<String>)->Result<ReviewedPnfDemandRegistration,String>{
    let mut client=Client::connect(database_url,NoTls).map_err(|e|e.to_string())?;
    let mut tx=client.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(|e|e.to_string())?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(|e|e.to_string())?;
    tx.batch_execute(FORMAL_PROOF_BRIDGE_SQL).map_err(|e|e.to_string())?;
    let r=prepare_reviewed_pnf_demand_tx(&mut tx,obligation_ref,residual_ref,expected_pnf_revision,da51_address)?;
    persist_formal_demand_tx(&mut tx,&r.demand).map_err(|e|e.to_string())?;
    tx.commit().map_err(|e|e.to_string())?;
    Ok(r)
}
