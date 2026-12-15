use std::collections::{BTreeMap, BTreeSet};

use postgres::{Client, NoTls};

use crate::{DatabaseConfig, SourceStoreError};

/// Storage-owned projection of one PNF observation welded to an independently
/// persisted proposition graph span. The storage layer does not assign the
/// reader's qualifier/defeater/comparator roles or decide semantic payment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropositionObservationRow {
    pub observation_ref: String,
    pub pnf_factor_ref: String,
    pub pnf_revision_ref: String,
    pub observation_provenance_refs: Vec<String>,
    pub graph_source_span_refs: Vec<String>,
    pub residual_refs: Vec<String>,
}

/// Typed read projection for one proposition/span pair. This is deliberately
/// not a payment result: `sl-evidence-payment` remains the owner of payment and
/// consumer-relative role debts are created above the persistence layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropositionRows {
    pub proposition_ref: String,
    pub required_span_ref: String,
    pub exact_source_paid: bool,
    pub observations: Vec<PropositionObservationRow>,
}

/// Load persisted PNF + independent graph-span coordinates for any proposition.
///
/// The graph revision establishes the proposition/span relation. A returned PNF
/// observation must independently retain that same span in its own provenance.
/// This function does not assign proof roles or pay applicability/truth.
pub fn load_proposition_rows(
    config: &DatabaseConfig,
    proposition_ref: &str,
    required_span_ref: &str,
) -> Result<PropositionRows, SourceStoreError> {
    let mut client = Client::connect(config.database_url(), NoTls)?;

    let exact_source_paid: bool = client
        .query_one(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM legal_ir.graph_revision AS gr
                JOIN legal_ir.semantic_build AS sb
                  ON sb.build_ref = gr.build_ref
                JOIN legal_source_revision AS l
                  ON l.source_revision_ref = sb.source_revision_ref
                 AND l.document_ref = sb.document_ref
                 AND l.compile_eligible = TRUE
                JOIN corpus.document AS d
                  ON d.document_ref = l.document_ref
                JOIN corpus.canonical_content AS c
                  ON c.canonical_ref = d.canonical_ref
                JOIN corpus.span AS s
                  ON s.document_ref = l.document_ref
                 AND s.span_ref = $2
                WHERE gr.subject_ref = $1
                  AND $2 = ANY(gr.source_span_refs)
                  AND s.start_char >= 0
                  AND s.start_char < s.end_char
                  AND s.end_char <= char_length(convert_from(c.payload, 'UTF8'))
            )
            "#,
            &[&proposition_ref, &required_span_ref],
        )?
        .get(0);

    let observation_rows = client.query(
        r#"
        WITH target_graph AS (
            SELECT gr.build_ref, gr.source_span_refs
            FROM legal_ir.graph_revision AS gr
            WHERE gr.subject_ref = $1
              AND $2 = ANY(gr.source_span_refs)
        )
        SELECT o.observation_ref,
               o.pnf_factor_ref,
               o.pnf_revision_ref,
               o.provenance_refs,
               target_graph.source_span_refs,
               o.residual_refs
        FROM target_graph
        JOIN legal_ir.projection AS p
          ON p.build_ref = target_graph.build_ref
        JOIN legal_ir.observation AS o
          ON o.projection_ref = p.projection_ref
        WHERE $2 = ANY(o.provenance_refs)
          AND o.pnf_factor_ref <> ''
          AND o.pnf_revision_ref <> ''
        "#,
        &[&proposition_ref, &required_span_ref],
    )?;

    let mut observations_by_ref: BTreeMap<String, PropositionObservationRow> = BTreeMap::new();
    for row in observation_rows {
        let observation_ref: String = row.get(0);
        let graph_source_span_refs: Vec<String> = row.get(4);
        if let Some(existing) = observations_by_ref.get_mut(&observation_ref) {
            let mut spans: BTreeSet<String> = existing.graph_source_span_refs.drain(..).collect();
            spans.extend(graph_source_span_refs);
            existing.graph_source_span_refs = spans.into_iter().collect();
            continue;
        }
        observations_by_ref.insert(
            observation_ref.clone(),
            PropositionObservationRow {
                observation_ref,
                pnf_factor_ref: row.get(1),
                pnf_revision_ref: row.get(2),
                observation_provenance_refs: row.get(3),
                graph_source_span_refs,
                residual_refs: row.get(5),
            },
        );
    }

    Ok(PropositionRows {
        proposition_ref: proposition_ref.to_owned(),
        required_span_ref: required_span_ref.to_owned(),
        exact_source_paid,
        observations: observations_by_ref.into_values().collect(),
    })
}

/// Compatibility alias for the original flagship integration test.
pub fn load_mabo_proposition_rows(
    config: &DatabaseConfig,
    proposition_ref: &str,
    required_span_ref: &str,
) -> Result<PropositionRows, SourceStoreError> {
    load_proposition_rows(config, proposition_ref, required_span_ref)
}


// The formal demand already owns the proposition and language coordinates.
// The canonical byte preimage lives in the existing immutable byte owner,
// addressed by that demand's SHA-256. No second proposition inventory.
use postgres::{IsolationLevel, Transaction};
use sensiblaw_formal_proof_bridge::{FormalProofDemand,load_open_demand_tx,persist_formal_demand_tx};
use sha2::{Digest,Sha256};
use crate::source_report_campaign_import::{put_bytes,IMPORT_MAX_BYTES};

const MAX_FORMAL_PREIMAGE: usize = 1024 * 1024;

fn raw_sha256(digest:&str)->Result<&str,String>{
    let hex=digest.strip_prefix("sha256:").ok_or("non-raw SHA-256 statement coordinate")?;
    if hex.len()!=64 || !hex.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)){
        return Err("invalid canonical statement digest".into());
    }
    Ok(hex)
}
fn check_preimage(digest:&str,bytes:&[u8])->Result<(),String>{
    let expected=raw_sha256(digest)?;
    if bytes.is_empty()||bytes.len()>MAX_FORMAL_PREIMAGE||format!("{:x}",Sha256::digest(bytes))!=expected{
        return Err("missing, oversized or foreign formal statement preimage".into());
    }
    Ok(())
}
fn check_scope(d:&FormalProofDemand,consumer:&str,language:&str,digest:&str)->Result<(),String>{
    if consumer.is_empty()||language.is_empty()||d.consumer_ref!=consumer||
       d.statement_language!=language||d.statement_digest!=digest||d.proposition_ref.as_deref().map_or(true,|p|p.trim().is_empty()){
        return Err("foreign formal proposition coordinate".into());
    }
    // reviewed-pnf is a factor identity, not an asserted raw statement byte encoding.
    if language=="reviewed-pnf"{return Err("reviewed-pnf requires its original factor inverse".into());}
    raw_sha256(digest)?;
    Ok(())
}
fn bounded(tx:&mut Transaction<'_>)->Result<(),String>{
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(|e|e.to_string())
}
pub(crate) fn retain_tx(tx:&mut Transaction<'_>,d:&FormalProofDemand,bytes:&[u8])->Result<(),String>{
    check_scope(d,&d.consumer_ref,&d.statement_language,&d.statement_digest)?;
    check_preimage(&d.statement_digest,bytes)?;
    put_bytes(tx,&d.consumer_ref,bytes)?;
    Ok(())
}

/// Register a new demand and its canonical byte preimage in one transaction.
/// Both existing schemas must already be installed. Caller owns typed encoding
/// and source/PNF registration; no statement is inferred from its digest.
pub fn register_formal_proposition_preimage(config:&DatabaseConfig,d:&FormalProofDemand,bytes:&[u8])->Result<(),String>{
    check_scope(d,&d.consumer_ref,&d.statement_language,&d.statement_digest)?;
    check_preimage(&d.statement_digest,bytes)?;
    let mut client=Client::connect(config.database_url(),NoTls).map_err(|e|e.to_string())?;
    let mut tx=client.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(|e|e.to_string())?;
    bounded(&mut tx)?;
    persist_formal_demand_tx(&mut tx,d).map_err(|e|e.to_string())?;
    retain_tx(&mut tx,d,bytes)?;
    tx.commit().map_err(|e|e.to_string())
}

/// Compatibility hydration of an already registered, open demand. Exact bytes
/// only; no promotion, no reinterpretation of the original statement language.
pub fn retain_formal_proposition_preimage(config:&DatabaseConfig,consumer:&str,demand_ref:&str,language:&str,digest:&str,bytes:&[u8])->Result<(),String>{
    check_preimage(digest,bytes)?;
    let mut client=Client::connect(config.database_url(),NoTls).map_err(|e|e.to_string())?;
    let mut tx=client.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(|e|e.to_string())?;
    bounded(&mut tx)?;
    let d=load_open_demand_tx(&mut tx,demand_ref).map_err(|e|e.to_string())?;
    check_scope(&d,consumer,language,digest)?;
    retain_tx(&mut tx,&d,bytes)?;
    tx.commit().map_err(|e|e.to_string())
}

/// Recover only the exact byte preimage of an open demand, in one read snapshot.
/// None denotes absent bytes, not a disproven proposition. Decoder belongs to
/// the statement-language owner, not the store.
pub fn load_formal_proposition_preimage(config:&DatabaseConfig,consumer:&str,demand_ref:&str,language:&str,digest:&str)->Result<Option<Vec<u8>>,String>{
    let mut client=Client::connect(config.database_url(),NoTls).map_err(|e|e.to_string())?;
    let mut tx=client.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(|e|e.to_string())?;
    bounded(&mut tx)?;
    let result=load_formal_proposition_preimages_tx(&mut tx,consumer,language,
        &[(demand_ref.to_owned(),digest.to_owned())])?
        .remove(demand_ref).ok_or("missing preimage observation")?;
    tx.rollback().map_err(|e|e.to_string())?;
    Ok(result)
}

/// One snapshot, two set-oriented SELECTs regardless of the bounded number
/// of demands. Missing cache bytes remain preparation absence, not falsity.
/// The demand and byte owners are unchanged.
pub(crate) fn load_formal_proposition_preimages_tx(tx:&mut Transaction<'_>,consumer:&str,language:&str,
    requests:&[(String,String)])->Result<BTreeMap<String,Option<Vec<u8>>>,String>{
    if requests.len()>64||requests.iter().map(|(id,_)|id).collect::<BTreeSet<_>>().len()!=requests.len(){
        return Err("invalid bounded formal preimage request".into());
    }
    if requests.is_empty(){return Ok(BTreeMap::new());}
    let ids=requests.iter().map(|(id,_)|id.clone()).collect::<Vec<_>>();
    let demands=sensiblaw_formal_proof_bridge::load_open_demands_tx(tx,&ids).map_err(|e|e.to_string())?;
    let mut keys=BTreeSet::new();
    for (d,(id,digest)) in demands.iter().zip(requests){
        if &d.demand_ref!=id{return Err("foreign preimage demand".into());}
        check_scope(d,consumer,language,digest)?;
        keys.insert(raw_sha256(digest)?.to_owned());
    }
    let keys=keys.into_iter().collect::<Vec<_>>();
    // Distinguish oversize from missing; do not read oversized payloads.
    let rows=tx.query("SELECT payload_sha256, byte_count, CASE WHEN byte_count<=$3 THEN bytes ELSE NULL END
        FROM ingest.source_report_campaign_import_payload WHERE consumer_ref=$1 AND payload_sha256=ANY($2::text[])",
        &[&consumer,&keys,&(MAX_FORMAL_PREIMAGE.min(IMPORT_MAX_BYTES) as i64)]).map_err(|e|e.to_string())?;
    let mut found=BTreeMap::new();
    for row in rows{
        let key:String=row.get(0);
        let count:i64=row.get(1);
        let bytes:Vec<u8>=row.get::<_,Option<Vec<u8>>>(2).ok_or("oversized formal preimage")?;
        if count!=bytes.len() as i64{return Err("formal preimage length mismatch".into());}
        check_preimage(&format!("sha256:{key}"),&bytes)?;
        if found.insert(key,bytes).is_some(){return Err("duplicate preimage bytes".into());}
    }
    requests.iter().map(|(id,digest)|Ok((id.clone(),found.get(raw_sha256(digest)?).cloned()))).collect()
}

#[cfg(test)]
mod formal_preimage_tests{
    use super::*;
    #[test]fn exact_preimage_not_semantic_equivalence(){
        let raw=br#"{"kind":"x","value":1}"#;
        let digest=format!("sha256:{:x}",Sha256::digest(raw));
        assert!(check_preimage(&digest,raw).is_ok());
        assert!(check_preimage(&digest,br#"{"value":1,"kind":"x"}"#).is_err());
        assert!(check_preimage(&digest,b"").is_err());
        assert!(raw_sha256("sha256:unknown").is_err());
    }
}


/// Read-only inverse of the historical reviewed-PNF formal statement
/// coordinate. It retains the original reviewed evidence and candidate factors;
/// no translation to theorem text or JMD semantics is implied.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct ReopenedReviewedProposition{
    pub demand:FormalProofDemand,
    pub evidence:crate::PersistedReviewedEvidenceCoordinate,
    pub statement:crate::PersistedSourceStatement,
    pub batch:crate::PersistedCandidatePnfBatch,
    pub selected_factor:crate::CandidatePnfFactor,
    pub factor_revision_preimage:Vec<u8>,
}

/// Reopen the original obligation->fibre->reviewed evidence join, not a search
/// by text or adjacent graph edges. No preimage materialization writes.
pub fn reopen_reviewed_factor_proposition(config:&DatabaseConfig,consumer:&str,demand_ref:&str)->Result<ReopenedReviewedProposition,String>{
    let mut client=Client::connect(config.database_url(),NoTls).map_err(|e|e.to_string())?;
    let mut tx=client.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(|e|e.to_string())?;
    bounded(&mut tx)?;
    let d=load_open_demand_tx(&mut tx,demand_ref).map_err(|e|e.to_string())?;
    let reopened=reopen_reviewed_factor_proposition_tx(&mut tx,consumer,d)?;
    tx.rollback().map_err(|e|e.to_string())?;
    Ok(reopened)
}

fn reopen_reviewed_factor_proposition_tx(tx:&mut Transaction<'_>,consumer:&str,d:FormalProofDemand)->Result<ReopenedReviewedProposition,String>{
    use crate::reviewed_pnf::reviewed_factor_revision_preimage;
    use crate::reviewed_evidence::load_with_tx;
    use crate::statement_trace_store::{load_source_statement_with_client,verify_reopened_source_statement};
    use crate::candidate_pnf_store::load_candidate_pnf_batch_with_client;
    if consumer.trim().is_empty()||d.consumer_ref!=consumer||d.statement_language!="reviewed-pnf"{
        return Err("foreign reviewed factor demand scope".into());
    }
    raw_sha256(&d.statement_digest)?;
    let prop=d.proposition_ref.as_deref().ok_or("missing proposition reference")?;
    let row=tx.query_opt("SELECT f.reviewed_evidence_ref FROM legal_controversy.proof_obligation o
        JOIN legal_controversy.proposition_fibre f ON f.fibre_ref=o.proposition_fibre_ref
        JOIN legal_controversy.residual r ON r.controversy_ref=o.controversy_ref
        WHERE o.obligation_ref=$1 AND r.residual_ref=$2 AND o.is_open
        AND o.proposition_fibre_ref IN (r.applicant_fibre_ref,r.respondent_fibre_ref)
        AND o.candidate_only AND NOT o.creates_semantic_authority AND NOT o.creates_legal_authority
        AND NOT o.applicability_promoted AND NOT o.claim_truth_promoted
        AND r.candidate_only AND NOT r.creates_semantic_authority AND NOT r.creates_legal_authority
        AND NOT r.applicability_promoted AND NOT r.claim_truth_promoted",
        &[&d.obligation_ref,&d.residual_ref]).map_err(|e|e.to_string())?.ok_or("missing original obligation/fibre inverse")?;
    let evidence_ref=row.get::<_,Option<String>>(0).ok_or("missing reviewed evidence")?;
    let e=load_with_tx(tx,&evidence_ref).map_err(|e|e.to_string())?;
    if e.consumer_ref!=consumer||e.proposition_ref!=prop||e.pnf_revision_ref!=d.pnf_revision_ref||
        !d.source_revision_refs.contains(&e.source_revision_ref)||!e.candidate_only||
        e.creates_semantic_authority||e.applicability_promoted||e.claim_truth_promoted||
        !e.observation_provenance_refs.contains(&e.exact_span_ref){
        return Err("foreign reviewed evidence coordinates".into());
    }
    let row=tx.query_opt("SELECT DISTINCT fr.closure_state_ref,fr.factor_sha256,s.start_char,s.end_char
        FROM algebra.factor_revision fr
        JOIN algebra.factor f ON f.factor_ref=fr.factor_ref
        JOIN pnf.graph_factor_revision gfr ON gfr.factor_revision_ref=fr.factor_revision_ref
        JOIN pnf.graph g ON g.graph_ref=gfr.graph_ref
        JOIN legal_source_revision l ON l.document_ref=g.document_ref
        JOIN corpus.span s ON s.document_ref=l.document_ref
        JOIN semantic.review_receipt rr ON rr.command_ref=$7
        WHERE fr.factor_revision_ref=$1 AND f.factor_ref=$2 AND g.graph_ref=$3
        AND g.document_ref=$4 AND f.document_ref=$4 AND l.source_revision_ref=$5 AND l.compile_eligible
        AND s.span_ref=$6 AND rr.semantic_ref=$8 AND rr.review_item_ref=$9 AND rr.reviewer_ref=$10
        AND rr.action_ref IN ('accept','qualify') AND rr.candidate_only
        AND NOT rr.creates_semantic_authority AND NOT rr.applicability_promoted AND NOT rr.claim_truth_promoted",
        &[&e.pnf_revision_ref,&e.pnf_factor_ref,&e.refined_pnf_graph_ref,&e.document_ref,
          &e.source_revision_ref,&e.exact_span_ref,&e.review_receipt_ref,&e.observation_ref,
          &e.review_item_ref,&e.reviewer_ref]).map_err(|e|e.to_string())?.ok_or("missing original factor/review/source join")?;
    let closure:String=row.get(0);
    let factor_hash:Vec<u8>=row.get(1);
    let start=u32::try_from(row.get::<_,i32>(2)).map_err(|_|"negative span")?;
    let end=u32::try_from(row.get::<_,i32>(3)).map_err(|_|"negative span")?;
    let bytes=reviewed_factor_revision_preimage(&e.review_receipt_ref,&e.pnf_factor_ref,&e.pnf_revision_ref,&closure,&e.exact_span_ref);
    check_preimage(&d.statement_digest,&bytes)?;
    if Sha256::digest(&bytes).as_slice()!=factor_hash.as_slice(){return Err("persisted reviewed factor digest mismatch".into());}
    let s=load_source_statement_with_client(tx,&e.statement_ref).map_err(|e|e.to_string())?.ok_or("missing original statement")?;
    if s.document_ref!=e.document_ref||s.source_revision_ref!=e.source_revision_ref||s.exact_span_ref!=e.exact_span_ref{
        return Err("foreign source statement".into());
    }
    verify_reopened_source_statement(tx,&s,start,end).map_err(|e|e.to_string())?;
    let b=load_candidate_pnf_batch_with_client(tx,&e.candidate_pnf_batch_ref).map_err(|e|e.to_string())?.ok_or("missing original candidate batch")?;
    if b.statement_ref!=e.statement_ref||b.exact_span_ref!=e.exact_span_ref||!b.candidate_only||
        b.semantic_admission_paid||b.proposition_support_paid||b.applicability_paid||b.claim_truth_paid||
        b.factors.iter().any(|f|!f.candidate_only||f.source_start_char>=f.source_end_char||
            f.source_start_char<start||f.source_end_char>end){
        return Err("foreign candidate batch or factor scope".into());
    }
    let mut selected=b.factors.iter().filter(|f|f.candidate_ref==e.candidate_factor_ref);
    let factor=selected.next().ok_or("missing reviewed candidate factor")?.clone();
    if selected.next().is_some(){return Err("ambiguous reviewed candidate factor".into());}
    Ok(ReopenedReviewedProposition{demand:d,evidence:e,statement:s,batch:b,selected_factor:factor,factor_revision_preimage:bytes})
}


/// Reverse the actual represented reviewed proposition into the existing
/// formal demand. No external statement digest, source revision or factor
/// identity is required. Forward/inverse checks and persistence share one
/// serializable snapshot. Original obligation and residual must exist.
pub fn register_reviewed_factor_proposition(config:&DatabaseConfig,consumer:&str,
    obligation_ref:&str,residual_ref:&str,da51_address:Option<String>,
)->Result<ReopenedReviewedProposition,String>{
    let mut client=Client::connect(config.database_url(),NoTls).map_err(|e|e.to_string())?;
    let mut tx=client.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(|e|e.to_string())?;
    bounded(&mut tx)?;
    let prepared=sensiblaw_formal_proof_bridge::prepare_reviewed_pnf_demand_tx(
        &mut tx,obligation_ref,residual_ref,None,da51_address)?;
    let reopened=reopen_reviewed_factor_proposition_tx(&mut tx,consumer,prepared.demand)?;
    persist_formal_demand_tx(&mut tx,&reopened.demand).map_err(|e|e.to_string())?;
    tx.commit().map_err(|e|e.to_string())?;
    Ok(reopened)
}
