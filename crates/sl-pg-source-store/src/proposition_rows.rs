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
fn retain_tx(tx:&mut Transaction<'_>,d:&FormalProofDemand,bytes:&[u8])->Result<(),String>{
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
    let d=load_open_demand_tx(&mut tx,demand_ref).map_err(|e|e.to_string())?;
    check_scope(&d,consumer,language,digest)?;
    let key=raw_sha256(digest)?;
    let row=tx.query_opt("SELECT bytes FROM ingest.source_report_campaign_import_bytes WHERE consumer_ref=$1 AND payload_sha256=$2 AND byte_count<=$3",
        &[&consumer,&key,&(MAX_FORMAL_PREIMAGE.min(IMPORT_MAX_BYTES) as i64)]).map_err(|e|e.to_string())?;
    let result=match row{
        Some(r)=>{let b:Vec<u8>=r.get(0);check_preimage(digest,&b)?;Some(b)},
        None=>None,
    };
    tx.rollback().map_err(|e|e.to_string())?;
    Ok(result)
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
