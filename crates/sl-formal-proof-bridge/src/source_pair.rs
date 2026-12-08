//! Native source-pair proof obligations in the original formal demand owner.
//! No legal controversy or reviewed factor is fabricated for nonlegal GWB.
use super::{FormalProofDemand,FormalProofBridgeError,load_demand_tx};
use postgres::Transaction;
use sha2::{Digest,Sha256};

pub const SOURCE_PAIR_OBLIGATION_PREFIX:&str="source-pair-obligation:";
pub const SOURCE_PAIR_ANCHOR_SQL:&str=r#"
-- Explicit migration after the native family and original formal bridge
-- schemas are installed. Preserve the two legacy foreign keys for ALL
-- legacy demand rows using conditional generated columns.
DO $pair$
BEGIN
 IF NOT EXISTS(SELECT 1 FROM pg_constraint WHERE conrelid='formal_bridge.demand'::regclass
               AND conname='slr_source_pair_anchor_complete_v1') THEN
  ALTER TABLE formal_bridge.demand
    ADD COLUMN source_pair_family_ref text REFERENCES semantic.itir_relational_family(family_ref),
    ADD COLUMN source_pair_query_ref text,
    ADD COLUMN source_pair_left_selector_ref text REFERENCES acceptance.observation_selector(selector_ref),
    ADD COLUMN source_pair_right_selector_ref text REFERENCES acceptance.observation_selector(selector_ref),
    ADD COLUMN source_pair_forward_ref text REFERENCES semantic.itir_relational_comparison(comparison_ref),
    ADD COLUMN source_pair_backward_ref text REFERENCES semantic.itir_relational_comparison(comparison_ref),
    ADD COLUMN source_pair_left_batch_ref text REFERENCES pnf.statement_candidate_batch(batch_ref),
    ADD COLUMN source_pair_right_batch_ref text REFERENCES pnf.statement_candidate_batch(batch_ref),
    ADD COLUMN legacy_obligation_ref text GENERATED ALWAYS AS
      (CASE WHEN source_pair_family_ref IS NULL THEN obligation_ref ELSE NULL END) STORED,
    ADD COLUMN legacy_pnf_revision_ref text GENERATED ALWAYS AS
      (CASE WHEN source_pair_family_ref IS NULL THEN pnf_revision_ref ELSE NULL END) STORED,
    ADD CONSTRAINT slr_legacy_obligation_fk_v1 FOREIGN KEY (legacy_obligation_ref)
       REFERENCES legal_controversy.proof_obligation(obligation_ref),
    ADD CONSTRAINT slr_legacy_pnf_fk_v1 FOREIGN KEY (legacy_pnf_revision_ref)
       REFERENCES algebra.factor_revision(factor_revision_ref),
    ADD CONSTRAINT slr_source_pair_anchor_complete_v1 CHECK (
      (num_nonnulls(source_pair_family_ref,source_pair_query_ref,source_pair_left_selector_ref,
        source_pair_right_selector_ref,source_pair_forward_ref,source_pair_backward_ref,
        source_pair_left_batch_ref,source_pair_right_batch_ref)=0
        AND obligation_ref NOT LIKE 'source-pair-obligation:%')
      OR
      (num_nonnulls(source_pair_family_ref,source_pair_query_ref,source_pair_left_selector_ref,
        source_pair_right_selector_ref,source_pair_forward_ref,source_pair_backward_ref,
        source_pair_left_batch_ref,source_pair_right_batch_ref)=8
        AND obligation_ref LIKE 'source-pair-obligation:%'
        AND pnf_revision_ref LIKE 'source-pair-pnf:%'
        AND source_pair_left_selector_ref<>source_pair_right_selector_ref
        AND source_pair_left_batch_ref<>source_pair_right_batch_ref
        AND source_pair_forward_ref<>source_pair_backward_ref
        AND cardinality(source_revision_refs)=2 AND source_revision_refs[1]<>source_revision_refs[2]
        AND target_prover='lean' AND statement_language='lean4' AND requested_result_kind='formal-proof'
        AND da51_address IS NULL));
  ALTER TABLE formal_bridge.demand DROP CONSTRAINT demand_obligation_ref_fkey,
    DROP CONSTRAINT demand_pnf_revision_ref_fkey;
 END IF;
END; $pair$;
CREATE INDEX IF NOT EXISTS slr_formal_source_pair_family_query_idx
 ON formal_bridge.demand(source_pair_family_ref,source_pair_query_ref,demand_ref)
 WHERE source_pair_family_ref IS NOT NULL;
"#;

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct FormalSourcePairAnchor {
    pub family_ref:String,
    pub consumer_ref:String,
    pub query_ref:String,
    pub left_selector_ref:String,
    pub right_selector_ref:String,
    pub forward_ref:String,
    pub backward_ref:String,
    pub left_batch_ref:String,
    pub right_batch_ref:String,
    pub left_revision_ref:String,
    pub right_revision_ref:String,
    pub statement_digest:String,
}

fn stable(domain:&str,parts:&[&str])->String{
    let mut h=Sha256::new();
    for p in std::iter::once(domain).chain(parts.iter().copied()){
        h.update((p.len() as u64).to_be_bytes());h.update(p.as_bytes());
    }
    format!("{domain}:sha256:{:x}",h.finalize())
}
impl FormalSourcePairAnchor {
    /// Distinct typed compatibility coordinates in the existing demand row;
    /// neither is a claim of legal obligation or algebra.factor_revision.
    pub fn demand(&self)->Result<FormalProofDemand,FormalProofBridgeError>{
        let parts=[self.family_ref.as_str(),&self.consumer_ref,&self.query_ref,
            &self.left_selector_ref,&self.right_selector_ref,&self.forward_ref,&self.backward_ref,
            &self.left_batch_ref,&self.right_batch_ref,&self.left_revision_ref,&self.right_revision_ref,
            &self.statement_digest];
        if parts.iter().any(|x|x.trim().is_empty())||self.left_selector_ref>=self.right_selector_ref
            ||self.left_batch_ref==self.right_batch_ref||self.forward_ref==self.backward_ref
            ||self.left_revision_ref==self.right_revision_ref
            ||!self.statement_digest.strip_prefix("sha256:").is_some_and(|s|s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))){
            return Err(FormalProofBridgeError::DemandMismatch);
        }
        let mut dependent_refs=vec![self.family_ref.clone(),self.forward_ref.clone(),self.backward_ref.clone(),self.query_ref.clone()];
        dependent_refs.sort();dependent_refs.dedup();
        let d=FormalProofDemand{
            demand_ref:stable("source-pair-demand",&parts),obligation_ref:stable("source-pair-obligation",&parts),
            consumer_ref:self.consumer_ref.clone(),pnf_revision_ref:stable("source-pair-pnf",&parts[..11]),
            residual_ref:stable("source-pair-residual",&parts[..11]),
            proposition_ref:Some(stable("source-pair-proposition",&[&self.statement_digest])),
            statement_digest:self.statement_digest.clone(),statement_language:"lean4".into(),target_prover:"lean".into(),
            da51_address:None,source_revision_refs:vec![self.left_revision_ref.clone(),self.right_revision_ref.clone()],
            requested_result_kind:"formal-proof".into(),dependent_refs,candidate_only:true,
            creates_semantic_authority:false,creates_legal_authority:false,applicability_promoted:false,claim_truth_promoted:false};
        d.validate()?;Ok(d)
    }
    /// Exact relational family and two directed comparisons, two actual
    /// original parser candidate batches, and both source revision owners.
    /// The native producer additionally reopens the full checked source
    /// and parser payload; this bridge guard is not that producer.
    pub fn current(&self,tx:&mut Transaction<'_>)->Result<bool,FormalProofBridgeError>{
        let valid:bool=tx.query_one("SELECT EXISTS(
            SELECT 1 FROM semantic.itir_relational_family f
            JOIN semantic.itir_relational_comparison a ON a.comparison_ref=$6
            JOIN semantic.itir_relational_comparison b ON b.comparison_ref=$7
            JOIN acceptance.observation_selector l ON l.selector_ref=$4 AND l.batch_ref=$8
            JOIN acceptance.observation_selector r ON r.selector_ref=$5 AND r.batch_ref=$9
            JOIN pnf.statement_candidate_batch lb ON lb.batch_ref=l.batch_ref
            JOIN pnf.statement_candidate_batch rb ON rb.batch_ref=r.batch_ref
            JOIN corpus.source_statement ls ON ls.statement_ref=lb.statement_ref
            JOIN corpus.source_statement rs ON rs.statement_ref=rb.statement_ref
            WHERE f.family_ref=$1 AND f.candidate_only AND NOT f.creates_semantic_authority
            AND f.packet_json::jsonb->>'consumer_ref'=$2
            AND f.packet_json::jsonb->'members' @> jsonb_build_array(jsonb_build_object('selector_ref',$4::text,'source_revision_ref',$10::text),
                 jsonb_build_object('selector_ref',$5::text,'source_revision_ref',$11::text))
            AND f.packet_json::jsonb->'comparison_refs' @> jsonb_build_array($6::text,$7::text)
            AND a.consumer_ref=$2 AND b.consumer_ref=$2
            AND a.left_source_revision_ref=$10 AND a.right_source_revision_ref=$11
            AND b.left_source_revision_ref=$11 AND b.right_source_revision_ref=$10
            AND a.candidate_only AND b.candidate_only AND NOT a.creates_semantic_authority AND NOT b.creates_semantic_authority
            AND NOT a.claim_truth_promoted AND NOT b.claim_truth_promoted
            AND NOT a.merges_sources AND NOT b.merges_sources AND NOT a.proves_independence AND NOT b.proves_independence
            AND l.kind_ref='candidate_pnf' AND r.kind_ref='candidate_pnf'
            AND l.acceptance_only AND r.acceptance_only AND NOT l.creates_semantic_authority AND NOT r.creates_semantic_authority
            AND NOT l.claim_truth_promoted AND NOT r.claim_truth_promoted
            AND lb.candidate_only AND rb.candidate_only
            AND NOT lb.semantic_admission_paid AND NOT rb.semantic_admission_paid
            AND NOT lb.proposition_support_paid AND NOT rb.proposition_support_paid
            AND NOT lb.applicability_paid AND NOT rb.applicability_paid AND NOT lb.claim_truth_paid AND NOT rb.claim_truth_paid
            AND ls.source_revision_ref=$10 AND rs.source_revision_ref=$11
            AND $3::text<>''
            AND NOT EXISTS(SELECT 1 FROM semantic.itir_relational_family_successor s WHERE s.old_family_ref=f.family_ref))",
            &[&self.family_ref,&self.consumer_ref,&self.query_ref,&self.left_selector_ref,&self.right_selector_ref,
              &self.forward_ref,&self.backward_ref,&self.left_batch_ref,&self.right_batch_ref,&self.left_revision_ref,&self.right_revision_ref])?.get(0);
        Ok(valid)
    }
}
pub fn read_source_pair_anchor_tx(tx:&mut Transaction<'_>,d:&FormalProofDemand)->Result<FormalSourcePairAnchor,FormalProofBridgeError>{
    if !d.obligation_ref.starts_with(SOURCE_PAIR_OBLIGATION_PREFIX)||d.source_revision_refs.len()!=2{
        return Err(FormalProofBridgeError::DemandMismatch);}
    let row=tx.query_opt("SELECT source_pair_family_ref,source_pair_query_ref,source_pair_left_selector_ref,
        source_pair_right_selector_ref,source_pair_forward_ref,source_pair_backward_ref,
        source_pair_left_batch_ref,source_pair_right_batch_ref FROM formal_bridge.demand
        WHERE demand_ref=$1 AND source_pair_family_ref IS NOT NULL",&[&d.demand_ref])?
        .ok_or(FormalProofBridgeError::MissingOpenObligation)?;
    let a=FormalSourcePairAnchor{family_ref:row.get(0),consumer_ref:d.consumer_ref.clone(),query_ref:row.get(1),
        left_selector_ref:row.get(2),right_selector_ref:row.get(3),forward_ref:row.get(4),backward_ref:row.get(5),
        left_batch_ref:row.get(6),right_batch_ref:row.get(7),left_revision_ref:d.source_revision_refs[0].clone(),
        right_revision_ref:d.source_revision_refs[1].clone(),statement_digest:d.statement_digest.clone()};
    if a.demand()?!=*d{return Err(FormalProofBridgeError::ExistingRowConflict);}
    Ok(a)
}
pub fn persist_source_pair_demand_tx(tx:&mut Transaction<'_>,a:&FormalSourcePairAnchor)->Result<FormalProofDemand,FormalProofBridgeError>{
    let d=a.demand()?;
    if !a.current(tx)?{return Err(FormalProofBridgeError::MissingOpenObligation);}
    tx.execute("INSERT INTO formal_bridge.demand(demand_ref,obligation_ref,consumer_ref,pnf_revision_ref,residual_ref,
        proposition_ref,statement_digest,statement_language,target_prover,da51_address,source_revision_refs,
        requested_result_kind,dependent_refs,candidate_only,creates_semantic_authority,creates_legal_authority,
        applicability_promoted,claim_truth_promoted,source_pair_family_ref,source_pair_query_ref,
        source_pair_left_selector_ref,source_pair_right_selector_ref,source_pair_forward_ref,source_pair_backward_ref,
        source_pair_left_batch_ref,source_pair_right_batch_ref)
        VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,NULL,$10,$11,$12,TRUE,FALSE,FALSE,FALSE,FALSE,$13,$14,$15,$16,$17,$18,$19,$20)
        ON CONFLICT(demand_ref) DO NOTHING",
        &[&d.demand_ref,&d.obligation_ref,&d.consumer_ref,&d.pnf_revision_ref,&d.residual_ref,&d.proposition_ref,
          &d.statement_digest,&d.statement_language,&d.target_prover,&d.source_revision_refs,&d.requested_result_kind,&d.dependent_refs,
          &a.family_ref,&a.query_ref,&a.left_selector_ref,&a.right_selector_ref,&a.forward_ref,&a.backward_ref,&a.left_batch_ref,&a.right_batch_ref])?;
    let actual=load_demand_tx(tx,&d.demand_ref)?;
    if actual!=d||read_source_pair_anchor_tx(tx,&actual)?!=*a{return Err(FormalProofBridgeError::ExistingRowConflict);}
    Ok(d)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn pair_demand_identity_includes_both_sources_and_query(){
        let a=FormalSourcePairAnchor{family_ref:"family".into(),consumer_ref:"consumer".into(),query_ref:"year".into(),
            left_selector_ref:"a".into(),right_selector_ref:"b".into(),forward_ref:"ab".into(),backward_ref:"ba".into(),
            left_batch_ref:"batch-a".into(),right_batch_ref:"batch-b".into(),left_revision_ref:"r-a".into(),
            right_revision_ref:"r-b".into(),statement_digest:format!("sha256:{}","a".repeat(64))};
        let d=a.demand().unwrap();
        assert_eq!(d.source_revision_refs,vec!["r-a","r-b"]);
        assert!(d.obligation_ref.starts_with(SOURCE_PAIR_OBLIGATION_PREFIX));
        let mut changed=a.clone();changed.query_ref="day".into();
        assert_ne!(changed.demand().unwrap().demand_ref,d.demand_ref);
        changed=a.clone();changed.right_batch_ref="different".into();
        assert_ne!(changed.demand().unwrap().pnf_revision_ref,d.pnf_revision_ref);
        changed=a.clone();changed.right_selector_ref="a".into();
        assert!(changed.demand().is_err());
    }
}
