//! INGEST-1A durable long-document structural/compilation receipts.
//!
//! The canonical source text/revision remains owned by the existing source
//! substrate. This store persists the book-scale structural index and the
//! exhaustive region compilation partition so a restart can audit exactly what
//! was compiled, what failed parsing, and what remained structural.

use std::collections::{BTreeMap, BTreeSet};

use postgres::{Client, NoTls, GenericClient};
use sha2::{Digest, Sha256};
use sensiblaw_core::source_ingest::{DocumentRegionKind, LongDocumentSource};
use thiserror::Error;

use crate::{
    DatabaseConfig, LosslessBulkSourceCompilation, RegionCompilationDisposition,
};

pub const LONG_DOCUMENT_INGEST_SCHEMA_SQL: &str = r#"
CREATE SCHEMA IF NOT EXISTS ingest;

CREATE TABLE IF NOT EXISTS ingest.long_document_region (
    source_revision_ref TEXT NOT NULL,
    source_ref TEXT NOT NULL,
    region_ref TEXT NOT NULL,
    parent_region_ref TEXT NULL,
    region_kind TEXT NOT NULL,
    start_char BIGINT NOT NULL,
    end_char BIGINT NOT NULL,
    candidate_only BOOLEAN NOT NULL,
    creates_semantic_authority BOOLEAN NOT NULL,
    claim_truth_promoted BOOLEAN NOT NULL,
    PRIMARY KEY (source_revision_ref, region_ref)
);

CREATE TABLE IF NOT EXISTS ingest.region_compilation_assignment (
    source_revision_ref TEXT NOT NULL,
    region_ref TEXT NOT NULL,
    disposition TEXT NOT NULL,
    statement_ref TEXT NULL,
    parser_receipt_ref TEXT NULL,
    error_ref TEXT NULL,
    source_region_preserved BOOLEAN NOT NULL,
    semantic_authority_created BOOLEAN NOT NULL,
    claim_truth_promoted BOOLEAN NOT NULL,
    PRIMARY KEY (source_revision_ref, region_ref),
    FOREIGN KEY (source_revision_ref, region_ref)
      REFERENCES ingest.long_document_region(source_revision_ref, region_ref)
      ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS ingest.lossless_compilation_receipt (
    source_revision_ref TEXT PRIMARY KEY,
    source_ref TEXT NOT NULL,
    exact_region_count BIGINT NOT NULL,
    semantic_candidate_region_count BIGINT NOT NULL,
    compiled_statement_count BIGINT NOT NULL,
    parser_residual_count BIGINT NOT NULL,
    candidate_pnf_count BIGINT NOT NULL,
    transport_or_nonsemantic_region_count BIGINT NOT NULL,
    source_region_accounted_count BIGINT NOT NULL,
    source_region_loss_count BIGINT NOT NULL,
    candidate_only BOOLEAN NOT NULL,
    creates_semantic_authority BOOLEAN NOT NULL,
    applicability_promoted BOOLEAN NOT NULL,
    claim_truth_promoted BOOLEAN NOT NULL,
    parse_failure_deletes_source BOOLEAN NOT NULL
);

-- The original tables remain the historical legacy partition. New
-- partitions have their own receipts and assignments, with no legacy
-- receipt overwrite or interpretation as current coverage.
CREATE TABLE IF NOT EXISTS ingest.long_document_partition_revision (
    source_revision_ref TEXT NOT NULL,
    partition_ref TEXT NOT NULL,
    previous_partition_ref TEXT,
    source_digest_ref TEXT NOT NULL,
    exact_region_count BIGINT NOT NULL CHECK (exact_region_count >= 0),
    added_region_refs TEXT[] NOT NULL,
    PRIMARY KEY (source_revision_ref, partition_ref)
);
CREATE TABLE IF NOT EXISTS ingest.long_document_partition_head (
    source_revision_ref TEXT PRIMARY KEY,
    partition_ref TEXT NOT NULL,
    FOREIGN KEY (source_revision_ref, partition_ref)
      REFERENCES ingest.long_document_partition_revision(source_revision_ref, partition_ref)
);
CREATE TABLE IF NOT EXISTS ingest.partition_region_compilation_assignment (
    LIKE ingest.region_compilation_assignment INCLUDING DEFAULTS,
    partition_ref TEXT NOT NULL,
    PRIMARY KEY (source_revision_ref, partition_ref, region_ref),
    FOREIGN KEY (source_revision_ref, partition_ref)
      REFERENCES ingest.long_document_partition_revision(source_revision_ref, partition_ref),
    FOREIGN KEY (source_revision_ref, region_ref)
      REFERENCES ingest.long_document_region(source_revision_ref, region_ref)
);
CREATE TABLE IF NOT EXISTS ingest.partition_lossless_compilation_receipt (
    LIKE ingest.lossless_compilation_receipt INCLUDING DEFAULTS,
    partition_ref TEXT NOT NULL,
    PRIMARY KEY (source_revision_ref, partition_ref),
    FOREIGN KEY (source_revision_ref, partition_ref)
      REFERENCES ingest.long_document_partition_revision(source_revision_ref, partition_ref)
);
"#;

#[derive(Debug, Error)]
pub enum LongDocumentIngestStoreError {
    #[error("postgres error: {0}")]
    Postgres(#[from] postgres::Error),
    #[error("long-document source failed validation: {0:?}")]
    InvalidDocument(sensiblaw_core::source_ingest::SourceIngestError),
    #[error("compilation source/revision differs from long-document source")]
    SourceRevisionMismatch,
    #[error("lossless compilation receipt is not exhaustive")]
    IncompleteCoverage,
    #[error("region assignments do not exactly match document regions")]
    RegionPartitionMismatch,
    #[error("assignment contains promoted or lost source state for {0}")]
    InvalidAssignment(String),
    #[error("stored receipt differs from supplied receipt")]
    ReceiptRoundTripMismatch,
    #[error("persisted long-document structure differs from supplied canonical structure")]
    StoredStructureMismatch,
    #[error("partition revision changed or current partition is not yet compiled")]
    PartitionNotCurrent,
}



#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistedLongDocumentStructureRegion {
    pub source_revision_ref: String,
    pub source_ref: String,
    pub region_ref: String,
    pub parent_region_ref: Option<String>,
    pub region_kind: String,
    pub start_char: u64,
    pub end_char: u64,
    pub candidate_only: bool,
    pub creates_semantic_authority: bool,
    pub claim_truth_promoted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistedLongDocumentRegion {
    pub source_revision_ref: String,
    pub source_ref: String,
    pub region_ref: String,
    pub parent_region_ref: Option<String>,
    pub region_kind: String,
    pub start_char: u64,
    pub end_char: u64,
    pub disposition: RegionCompilationDisposition,
    pub source_region_preserved: bool,
    pub semantic_authority_created: bool,
    pub claim_truth_promoted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistedLongDocumentIngestReceipt {
    /// None denotes the original immutable legacy partition.
    pub partition_ref: Option<String>,
    pub source_ref: String,
    pub source_revision_ref: String,
    pub region_count: usize,
    pub assignment_count: usize,
    pub compiled_count: usize,
    pub residual_count: usize,
    pub structural_count: usize,
    pub transport_count: usize,
    pub source_region_loss_count: usize,
    pub candidate_only: bool,
    pub creates_semantic_authority: bool,
    pub applicability_promoted: bool,
    pub claim_truth_promoted: bool,
    pub parse_failure_deletes_source: bool,
}

fn region_kind_db(kind: DocumentRegionKind) -> &'static str {
    match kind {
        DocumentRegionKind::Chapter => "chapter",
        DocumentRegionKind::Section => "section",
        DocumentRegionKind::Page => "page",
        DocumentRegionKind::Paragraph => "paragraph",
        DocumentRegionKind::Sentence => "sentence",
        DocumentRegionKind::Footnote => "footnote",
        DocumentRegionKind::TableCell => "table_cell",
        DocumentRegionKind::Other => "other",
    }
}

fn disposition_parts(
    disposition: &RegionCompilationDisposition,
) -> (&'static str, Option<&str>, Option<&str>, Option<&str>) {
    match disposition {
        RegionCompilationDisposition::CompiledCandidate { statement_ref } => {
            ("compiled_candidate", Some(statement_ref.as_str()), None, None)
        }
        RegionCompilationDisposition::ParserResidual {
            parser_receipt_ref,
            error_ref,
        } => (
            "parser_residual",
            None,
            Some(parser_receipt_ref.as_str()),
            Some(error_ref.as_str()),
        ),
        RegionCompilationDisposition::TransportOnly => ("transport_only", None, None, None),
        RegionCompilationDisposition::StructuralOnly => ("structural_only", None, None, None),
    }
}

fn validate_partition(
    document: &LongDocumentSource,
    compilation: &LosslessBulkSourceCompilation,
) -> Result<(), LongDocumentIngestStoreError> {
    document
        .validate()
        .map_err(LongDocumentIngestStoreError::InvalidDocument)?;

    if compilation.source_ref != document.ingest.source_ref
        || compilation.source_revision_ref != document.ingest.source_revision_ref
    {
        return Err(LongDocumentIngestStoreError::SourceRevisionMismatch);
    }
    if !compilation.source_coverage_complete() {
        return Err(LongDocumentIngestStoreError::IncompleteCoverage);
    }

    let region_refs = document
        .regions
        .iter()
        .map(|region| region.region_ref.as_str())
        .collect::<BTreeSet<_>>();
    let assignment_refs = compilation
        .assignments
        .iter()
        .map(|assignment| assignment.region_ref.as_str())
        .collect::<BTreeSet<_>>();
    if region_refs != assignment_refs {
        return Err(LongDocumentIngestStoreError::RegionPartitionMismatch);
    }

    for assignment in &compilation.assignments {
        if assignment.source_revision_ref != document.ingest.source_revision_ref
            || !assignment.source_region_preserved
            || assignment.semantic_authority_created
            || assignment.claim_truth_promoted
        {
            return Err(LongDocumentIngestStoreError::InvalidAssignment(
                assignment.region_ref.clone(),
            ));
        }
    }

    Ok(())
}

pub fn install_long_document_ingest_schema(
    config: &DatabaseConfig,
) -> Result<(), LongDocumentIngestStoreError> {
    let mut client = Client::connect(config.database_url(), NoTls)?;
    client.batch_execute(LONG_DOCUMENT_INGEST_SCHEMA_SQL)?;
    Ok(())
}


/// Stable partition identity over source revision and exact structural tuples,
/// not merely source bytes or the number of regions. Field lengths make the
/// digest unambiguous; region ordering is canonical and independent of IO.
fn partition_ref(document: &LongDocumentSource) -> String {
    let mut h = Sha256::new();
    fn field(h: &mut Sha256, s: &str) {
        h.update((s.len() as u64).to_be_bytes());
        h.update(s.as_bytes());
    }
    field(&mut h, "slr-long-document-partition:v1");
    field(&mut h, &document.ingest.source_revision_ref);
    field(&mut h, &document.ingest.content_digest_ref);
    let mut regions = document.regions.iter().collect::<Vec<_>>();
    regions.sort_by(|a,b| a.region_ref.cmp(&b.region_ref));
    for r in regions {
        field(&mut h, &r.region_ref);
        field(&mut h, if r.parent_region_ref.is_some() { "parent" } else { "root" });
        field(&mut h, r.parent_region_ref.as_deref().unwrap_or(""));
        field(&mut h, region_kind_db(r.kind));
        h.update(r.start_char.to_be_bytes());
        h.update(r.end_char.to_be_bytes());
    }
    format!("long-document-partition:sha256:{:x}", h.finalize())
}

fn lock_partition(client: &mut impl GenericClient, revision: &str)
    -> Result<(), LongDocumentIngestStoreError>
{
    client.query_one("SELECT pg_advisory_xact_lock(hashtext('slr-long-document-partition:v1'), hashtext($1))", &[&revision])?;
    Ok(())
}

fn active_partition(client: &mut impl GenericClient, revision: &str)
    -> Result<Option<String>, LongDocumentIngestStoreError>
{
    Ok(client.query_opt("SELECT partition_ref FROM ingest.long_document_partition_head WHERE source_revision_ref=$1",
        &[&revision])?.map(|row| row.get(0)))
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct HeadingPartitionPublication {
    pub source_revision_ref: String,
    pub source_digest_ref: String,
    pub previous_partition_ref: String,
    pub partition_ref: String,
    pub added_region_refs: Vec<String>,
    pub exact_region_count: usize,
    pub candidate_only: bool,
    pub typed_coverage_paid: bool,
}

/// Publish a checked additive repair into the existing structural ledger.
/// Explicitly called by a future integrated prefix runner, not by default
/// legacy ingestion. Publication and partition head are one transaction.
/// Caller must complete parser-job and consumer invalidation welds before
/// using this as a production campaign.
pub(crate) fn publish_heading_partition(
    config: &DatabaseConfig,
    legacy: &LongDocumentSource,
    canonical_text: &str,
    selected_paragraph_refs: &[String],
    parser_run_ref: &str,
    prefix_end_char: u64,
) -> Result<HeadingPartitionPublication, LongDocumentIngestStoreError> {
    let revision = &legacy.ingest.source_revision_ref;
    let mut db = Client::connect(config.database_url(), NoTls)?;
    db.batch_execute(LONG_DOCUMENT_INGEST_SCHEMA_SQL)?;
    let mut tx = db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE; SET LOCAL lock_timeout='5000ms'; SET LOCAL statement_timeout='90000ms'")?;
    lock_partition(&mut tx, revision)?;
    // The canonical bytes must be reopened from the original source owner,
    // not supplied as an independent manifestation by the caller.
    let row = tx.query_one("SELECT c.payload,g.content_digest_ref FROM ingest.generic_source_revision g
        JOIN corpus.document d ON d.document_ref=g.document_ref
        JOIN corpus.canonical_content c ON c.canonical_ref=d.canonical_ref
        WHERE g.source_revision_ref=$1 AND g.source_ref=$2 AND g.candidate_only
          AND NOT g.creates_semantic_authority AND NOT g.applicability_promoted AND NOT g.claim_truth_promoted",
        &[&revision, &legacy.ingest.source_ref])?;
    let bytes: Vec<u8> = row.get(0);
    let digest: String = row.get(1);
    if bytes.as_slice() != canonical_text.as_bytes() || digest != legacy.ingest.content_digest_ref {
        return Err(LongDocumentIngestStoreError::StoredStructureMismatch);
    }
    let stored = load_structure_with_client(&mut tx, revision)?;
    let before = reopen_heading_repaired_structure(legacy, canonical_text, &stored)?;
    let previous = partition_ref(&before);
    let head = active_partition(&mut tx, revision)?;
    if head.as_ref().is_some_and(|r| r != &previous)
        || (head.is_none() && before.regions.len() != legacy.regions.len()) {
        return Err(LongDocumentIngestStoreError::PartitionNotCurrent);
    }
    let (after, added) = crate::plain_text_document_adapter::extend_plain_text_heading_exclusions(
        &before, canonical_text, selected_paragraph_refs,
    ).map_err(|_| LongDocumentIngestStoreError::StoredStructureMismatch)?;
    let next = partition_ref(&after);
    let added_refs = added.iter().map(|r| r.region_ref.clone()).collect::<Vec<_>>();
    // No job may be enqueued on an overlapping old interval. The same
    // original parser run/coordinates must remain authoritative.
    let valid_run: bool = tx.query_one("SELECT EXISTS(SELECT 1 FROM ingest.parser_run
        WHERE parser_run_ref=$1 AND source_revision_ref=$2 AND candidate_only
          AND NOT creates_semantic_authority AND NOT applicability_promoted AND NOT claim_truth_promoted)",
        &[&parser_run_ref,&revision])?.get(0);
    if !valid_run || added.len()>128
        || added.iter().map(|r| r.end_char-r.start_char).sum::<u64>()>100_000
        || added.iter().any(|r| r.end_char>prefix_end_char) {
        return Err(LongDocumentIngestStoreError::StoredStructureMismatch);
    }
    // Existing parser enqueue writers share the same source advisory lock.
    for r in &added {
        let overlap:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM ingest.parser_job
          WHERE parser_run_ref=$1 AND region_start_char<$3 AND region_end_char>$2)",
          &[&parser_run_ref,&(r.start_char as i64),&(r.end_char as i64)])?.get(0);
        if overlap { return Err(LongDocumentIngestStoreError::StoredStructureMismatch); }
    }
    if !added.is_empty() {
        if head.is_none() {
            tx.execute("INSERT INTO ingest.long_document_partition_revision
                (source_revision_ref,partition_ref,previous_partition_ref,source_digest_ref,exact_region_count,added_region_refs)
                VALUES($1,$2,NULL,$3,$4,ARRAY[]::text[])",
                &[&revision,&previous,&digest,&(before.regions.len() as i64)])?;
        }
        for r in &added {
            tx.execute("INSERT INTO ingest.long_document_region
                (source_revision_ref,source_ref,region_ref,parent_region_ref,region_kind,start_char,end_char,
                 candidate_only,creates_semantic_authority,claim_truth_promoted)
                VALUES($1,$2,$3,$4,$5,$6,$7,TRUE,FALSE,FALSE)",
                &[&revision,&legacy.ingest.source_ref,&r.region_ref,&r.parent_region_ref,
                  &region_kind_db(r.kind),&(r.start_char as i64),&(r.end_char as i64)])?;
        }
        tx.execute("INSERT INTO ingest.long_document_partition_revision
            (source_revision_ref,partition_ref,previous_partition_ref,source_digest_ref,exact_region_count,added_region_refs)
            VALUES($1,$2,$3,$4,$5,$6)",
            &[&revision,&next,&previous,&digest,&(after.regions.len() as i64),&added_refs])?;
        tx.execute("INSERT INTO ingest.long_document_partition_head(source_revision_ref,partition_ref)
            VALUES($1,$2) ON CONFLICT(source_revision_ref) DO UPDATE SET partition_ref=EXCLUDED.partition_ref",
            &[&revision,&next])?;
    }
    tx.commit()?;
    Ok(HeadingPartitionPublication {
        source_revision_ref: revision.clone(), source_digest_ref:digest,
        previous_partition_ref:previous, partition_ref:next,
        added_region_refs:added_refs, exact_region_count:after.regions.len(),
        candidate_only:true, typed_coverage_paid:false,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct SourcePartitionInsertedRegion {
    pub region_ref: String,
    pub parent_region_ref: String,
    pub start_char: i64,
    pub end_char: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct SourcePartitionChange {
    pub source_revision_ref: String,
    pub source_digest_ref: String,
    pub previous_partition_ref: String,
    pub partition_ref: String,
    pub added: Vec<SourcePartitionInsertedRegion>,
}

/// Exact additive changes in ancestry order. This is the source-side
/// durable change carrier; the numeric DB acknowledges each partition
/// separately after enqueueing the original consumer work queue.
pub fn load_source_partition_changes(
    config: &DatabaseConfig, revision: &str, digest: &str,
) -> Result<Vec<SourcePartitionChange>, LongDocumentIngestStoreError> {
    let mut db=Client::connect(config.database_url(),NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let available:bool=tx.query_one("SELECT to_regclass('ingest.long_document_partition_head') IS NOT NULL", &[])?.get(0);
    if !available { return Ok(Vec::new()); }
    let Some(mut head)=active_partition(&mut tx,revision)? else { return Ok(Vec::new()); };
    let mut changes=Vec::new();
    let mut visited=BTreeSet::new();
    let mut child_count=None;
    loop {
        if !visited.insert(head.clone()) || visited.len()>128 {
            return Err(LongDocumentIngestStoreError::PartitionNotCurrent);
        }
        let row=tx.query_one("SELECT previous_partition_ref,source_digest_ref,exact_region_count,added_region_refs
            FROM ingest.long_document_partition_revision WHERE source_revision_ref=$1 AND partition_ref=$2",
            &[&revision,&head])?;
        let previous:Option<String>=row.get(0);
        let source_digest:String=row.get(1);
        let count:i64=row.get(2);
        let refs:Vec<String>=row.get(3);
        if source_digest!=digest || count<0 || child_count.is_some_and(|n|n!=count) {
            return Err(LongDocumentIngestStoreError::PartitionNotCurrent);
        }
        let Some(previous)=previous else {
            if !refs.is_empty() { return Err(LongDocumentIngestStoreError::PartitionNotCurrent); }
            break;
        };
        if refs.is_empty() || refs.len()>128 || count<refs.len() as i64 {
            return Err(LongDocumentIngestStoreError::PartitionNotCurrent);
        }
        let rows=tx.query("SELECT region_ref,parent_region_ref,start_char,end_char,region_kind,
            candidate_only,creates_semantic_authority,claim_truth_promoted
            FROM ingest.long_document_region WHERE source_revision_ref=$1 AND region_ref=ANY($2)
            ORDER BY start_char,end_char,region_ref",&[&revision,&refs])?;
        if rows.len()!=refs.len() { return Err(LongDocumentIngestStoreError::PartitionNotCurrent); }
        let mut added=Vec::new();
        for row in rows {
            let region_ref:String=row.get(0);
            let parent:Option<String>=row.get(1);
            let start:i64=row.get(2);
            let end:i64=row.get(3);
            if start<0 || end<=start || row.get::<_,String>(4)!="sentence"
                || !row.get::<_,bool>(5)||row.get::<_,bool>(6)||row.get::<_,bool>(7) {
                return Err(LongDocumentIngestStoreError::PartitionNotCurrent);
            }
            added.push(SourcePartitionInsertedRegion{
                region_ref,parent_region_ref:parent.ok_or(LongDocumentIngestStoreError::PartitionNotCurrent)?,
                start_char:start,end_char:end,
            });
        }
        child_count=Some(count-refs.len() as i64);
        changes.push(SourcePartitionChange{source_revision_ref:revision.into(),
            source_digest_ref:source_digest,previous_partition_ref:previous.clone(),
            partition_ref:head,added});
        head=previous;
    }
    changes.reverse();
    tx.commit()?;
    Ok(changes)
}

pub fn persist_long_document_structure(
    config: &DatabaseConfig,
    document: &LongDocumentSource,
) -> Result<usize, LongDocumentIngestStoreError> {
    document
        .validate()
        .map_err(LongDocumentIngestStoreError::InvalidDocument)?;

    let mut client = Client::connect(config.database_url(), NoTls)?;
    let mut tx = client.transaction()?;
    tx.batch_execute(LONG_DOCUMENT_INGEST_SCHEMA_SQL)?;
    lock_partition(&mut tx, &document.ingest.source_revision_ref)?;
    // Legacy preparation cannot append arbitrary rows to a repaired partition.
    if active_partition(&mut tx, &document.ingest.source_revision_ref)?.is_some() {
        return Err(LongDocumentIngestStoreError::PartitionNotCurrent);
    }

    let mut persisted = 0usize;
    for region in &document.regions {
        persisted += tx.execute(
            "INSERT INTO ingest.long_document_region (
                source_revision_ref, source_ref, region_ref, parent_region_ref,
                region_kind, start_char, end_char, candidate_only,
                creates_semantic_authority, claim_truth_promoted
             ) VALUES ($1,$2,$3,$4,$5,$6,$7,TRUE,FALSE,FALSE)
             ON CONFLICT (source_revision_ref, region_ref) DO NOTHING",
            &[
                &document.ingest.source_revision_ref,
                &document.ingest.source_ref,
                &region.region_ref,
                &region.parent_region_ref,
                &region_kind_db(region.kind),
                &(region.start_char as i64),
                &(region.end_char as i64),
            ],
        )? as usize;
    }
    tx.commit()?;
    Ok(persisted)
}


pub fn load_long_document_structure(
    config: &DatabaseConfig,
    source_revision_ref: &str,
) -> Result<Vec<PersistedLongDocumentStructureRegion>, LongDocumentIngestStoreError> {
    let mut client = Client::connect(config.database_url(), NoTls)?;
    client.batch_execute(LONG_DOCUMENT_INGEST_SCHEMA_SQL)?;
    load_structure_with_client(&mut client, source_revision_ref)
}

pub(crate) fn load_structure_with_client(
    client: &mut impl GenericClient, source_revision_ref: &str,
) -> Result<Vec<PersistedLongDocumentStructureRegion>, LongDocumentIngestStoreError> {
    let rows = client.query(
        "SELECT source_ref, region_ref, parent_region_ref, region_kind,
                start_char, end_char, candidate_only,
                creates_semantic_authority, claim_truth_promoted
         FROM ingest.long_document_region
         WHERE source_revision_ref = $1
         ORDER BY region_ref",
        &[&source_revision_ref],
    )?;

    rows.into_iter()
        .map(|row| {
            let start = row.get::<_, i64>(4);
            let end = row.get::<_, i64>(5);
            if start < 0 || end < 0 {
                return Err(LongDocumentIngestStoreError::StoredStructureMismatch);
            }
            let region = PersistedLongDocumentStructureRegion {
                source_revision_ref: source_revision_ref.to_owned(),
                source_ref: row.get(0),
                region_ref: row.get(1),
                parent_region_ref: row.get(2),
                region_kind: row.get(3),
                start_char: start as u64,
                end_char: end as u64,
                candidate_only: row.get(6),
                creates_semantic_authority: row.get(7),
                claim_truth_promoted: row.get(8),
            };
            if !region.candidate_only
                || region.creates_semantic_authority
                || region.claim_truth_promoted
            {
                return Err(LongDocumentIngestStoreError::StoredStructureMismatch);
            }
            Ok(region)
        })
        .collect()
}

/// Reconstruct only the explicitly published v1 heading-repair extensions.
/// The original full structure remains the authority for all legacy IDs;
/// neither arbitrary extra rows nor a partially published paragraph are valid.
/// Read-only; this is not a publication or dependency invalidation API.
pub(crate) fn reopen_heading_repaired_structure(
    legacy: &LongDocumentSource,
    canonical_text: &str,
    stored: &[PersistedLongDocumentStructureRegion],
) -> Result<LongDocumentSource, LongDocumentIngestStoreError> {
    let legacy_refs = legacy.regions.iter()
        .map(|r| r.region_ref.as_str()).collect::<BTreeSet<_>>();
    let mut parents = BTreeSet::new();
    for row in stored {
        if row.source_revision_ref != legacy.ingest.source_revision_ref
            || row.source_ref != legacy.ingest.source_ref
            || !row.candidate_only || row.creates_semantic_authority || row.claim_truth_promoted
        {
            return Err(LongDocumentIngestStoreError::StoredStructureMismatch);
        }
        if !legacy_refs.contains(row.region_ref.as_str()) {
            let prefix = format!("document-region:{}:sentence:heading-repair-v1:",
                legacy.ingest.source_revision_ref);
            if row.region_kind != "sentence" || !row.region_ref.starts_with(&prefix) {
                return Err(LongDocumentIngestStoreError::StoredStructureMismatch);
            }
            parents.insert(row.parent_region_ref.clone()
                .ok_or(LongDocumentIngestStoreError::StoredStructureMismatch)?);
        }
    }
    let (extended, _) = crate::plain_text_document_adapter::extend_plain_text_heading_exclusions(
        legacy, canonical_text, &parents.into_iter().collect::<Vec<_>>(),
    ).map_err(|_| LongDocumentIngestStoreError::StoredStructureMismatch)?;
    let expected = extended.regions.iter().map(|r| (
        r.region_ref.as_str(), r.parent_region_ref.as_deref(),
        region_kind_db(r.kind), r.start_char, r.end_char
    )).collect::<BTreeSet<_>>();
    let actual = stored.iter().map(|r| (
        r.region_ref.as_str(), r.parent_region_ref.as_deref(),
        r.region_kind.as_str(), r.start_char, r.end_char
    )).collect::<BTreeSet<_>>();
    if expected != actual || actual.len() != stored.len() {
        return Err(LongDocumentIngestStoreError::StoredStructureMismatch);
    }
    Ok(extended)
}

fn ensure_long_document_structure_matches(
    config: &DatabaseConfig,
    document: &LongDocumentSource,
) -> Result<(), LongDocumentIngestStoreError> {
    let stored = load_long_document_structure(config, &document.ingest.source_revision_ref)?;
    if stored.is_empty() {
        persist_long_document_structure(config, document)?;
        return Ok(());
    }

    if stored.len() != document.regions.len() {
        return Err(LongDocumentIngestStoreError::StoredStructureMismatch);
    }
    let supplied = document
        .regions
        .iter()
        .map(|region| {
            (
                region.region_ref.as_str(),
                region.parent_region_ref.as_deref(),
                region_kind_db(region.kind),
                region.start_char,
                region.end_char,
            )
        })
        .collect::<BTreeSet<_>>();
    let persisted = stored
        .iter()
        .map(|region| {
            (
                region.region_ref.as_str(),
                region.parent_region_ref.as_deref(),
                region.region_kind.as_str(),
                region.start_char,
                region.end_char,
            )
        })
        .collect::<BTreeSet<_>>();

    if supplied != persisted
        || stored
            .iter()
            .any(|region| region.source_ref != document.ingest.source_ref)
    {
        return Err(LongDocumentIngestStoreError::StoredStructureMismatch);
    }
    Ok(())
}

pub fn persist_long_document_compilation(
    config: &DatabaseConfig,
    document: &LongDocumentSource,
    compilation: &LosslessBulkSourceCompilation,
) -> Result<PersistedLongDocumentIngestReceipt, LongDocumentIngestStoreError> {
    validate_partition(document, compilation)?;

    let view=CompilationPartition{
        source_ref:&compilation.source_ref,source_revision_ref:&compilation.source_revision_ref,
        assignments:&compilation.assignments,exact_region_count:compilation.exact_region_count,
        semantic_candidate_region_count:compilation.semantic_candidate_region_count,
        compiled_statement_count:compilation.compiled_statement_count,residual_count:compilation.residuals.len(),
        candidate_pnf_count:compilation.candidate_pnf_count,
        transport_or_nonsemantic_region_count:compilation.transport_or_nonsemantic_region_count,
        source_region_accounted_count:compilation.source_region_accounted_count,
        source_region_loss_count:compilation.source_region_loss_count,
    };
    ensure_long_document_structure_matches(config,document)?;
    let mut client=Client::connect(config.database_url(),NoTls)?;
    let mut tx=client.transaction()?;
    tx.batch_execute(LONG_DOCUMENT_INGEST_SCHEMA_SQL)?;
    lock_partition(&mut tx,view.source_revision_ref)?;
    write_compilation_partition_tx(&mut tx,document,&view)?;
    tx.commit()?;
    load_long_document_ingest_receipt(config,view.source_revision_ref)
}


/// Recover the original lossless assignment partition from a completed,
/// previously exact-reopened candidate stage, without loading parser tokens
/// or compiling factors. The residual-free case has an exact inverse from
/// parser job + canonical statement + candidate batch metadata. Residual
/// error rendering remains owned by the ordinary compiler.
/// Trust boundary: the original successful stage receipt and immutable
/// candidate product writer, NOT a newly executed per-factor equality proof.
pub(crate) fn recover_completed_candidate_partition(
    config:&DatabaseConfig,document:&LongDocumentSource,canonical_text:&str,
    document_ref:&str,parser_run_ref:&str,
)->Result<Option<(PersistedLongDocumentIngestReceipt,usize)>,crate::DbNativeLongDocumentError>{
    use crate::{CandidatePnfStoreError,DbNativeLongDocumentError,ExactSourceSpan,
        SourceStatementEnvelope,StatementOrigin,canonical_statement_ref};
    use crate::candidate_pnf_store::{load_candidate_persistence_stage_receipt_with_client,
        candidate_batch_ref_from_coordinates,candidate_product_ref_from_key,CANDIDATE_PNF_COMPILER_REF};
    use crate::generic_source_compiler::{canonical_char_subspans,RegionCompilationAssignment};
    let bad=||DbNativeLongDocumentError::IncompleteDurablePartitionDetail(
        "completed candidate stage does not invert current original region membership".into());
    let revision=&document.ingest.source_revision_ref;
    let mut db=Client::connect(config.database_url(),NoTls).map_err(CandidatePnfStoreError::from)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead)
        .start().map_err(CandidatePnfStoreError::from)?;
    tx.batch_execute("SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='10000ms'")
        .map_err(CandidatePnfStoreError::from)?;
    lock_partition(&mut tx,revision)?;
    let Some(stage)=load_candidate_persistence_stage_receipt_with_client(&mut tx,revision,parser_run_ref)?
        else{return Ok(None);};
    let run=tx.query_one("SELECT source_revision_ref,status,candidate_only,creates_semantic_authority,
        applicability_promoted,claim_truth_promoted FROM ingest.parser_run WHERE parser_run_ref=$1",
        &[&parser_run_ref]).map_err(CandidatePnfStoreError::from)?;
    if run.get::<_,String>(0)!=*revision||run.get::<_,String>(1)!="complete"||
        !run.get::<_,bool>(2)||run.get::<_,bool>(3)||run.get::<_,bool>(4)||run.get::<_,bool>(5){
        return Err(bad());
    }
    let regions=document.regions.iter().filter(|r|r.kind==DocumentRegionKind::Sentence).collect::<Vec<_>>();
    let ranges=regions.iter().map(|r|(r.start_char,r.end_char)).collect::<Vec<_>>();
    let literals=canonical_char_subspans(canonical_text,&ranges).ok_or_else(bad)?;
    // All jobs, including non-successful ones, must be represented; never
    // silently turn a missing or residual job into a successful assignment.
    let rows=tx.query("SELECT j.region_ref,j.region_start_char,j.region_end_char,j.status,j.parser_product_key,
        s.statement_ref,s.document_ref,s.literal_text,b.batch_ref,b.exact_span_ref,b.parser_receipt_ref,
        b.factor_count,b.candidate_product_ref,p.parser_product_key,p.compiler_ref,p.factor_count,
        (j.candidate_only AND NOT j.creates_semantic_authority AND NOT j.applicability_promoted AND NOT j.claim_truth_promoted),
        (s.candidate_only AND NOT s.creates_semantic_authority AND NOT s.applicability_promoted AND NOT s.claim_truth_promoted),
        (b.candidate_only AND NOT b.semantic_admission_paid AND NOT b.proposition_support_paid AND NOT b.applicability_paid AND NOT b.claim_truth_paid),
        (p.exact_reopen_validated AND p.candidate_only AND NOT p.creates_semantic_authority AND NOT p.applicability_promoted AND NOT p.claim_truth_promoted),
        EXISTS(SELECT 1 FROM corpus.source_statement_origin o WHERE o.statement_ref=s.statement_ref AND o.origin_ref='initial_intake')
        FROM ingest.parser_job j
        LEFT JOIN corpus.source_statement s ON s.source_revision_ref=j.source_revision_ref AND s.exact_span_ref=j.region_ref
        LEFT JOIN pnf.statement_candidate_batch b ON b.statement_ref=s.statement_ref
            AND b.parser_receipt_ref=('db-parser:'||j.parser_run_ref||':'||j.region_ref)
        LEFT JOIN pnf.candidate_semantic_product p ON p.product_ref=b.candidate_product_ref
        WHERE j.parser_run_ref=$1 AND j.source_revision_ref=$2
        ORDER BY j.region_ref",&[&parser_run_ref,&revision]).map_err(CandidatePnfStoreError::from)?;
    if rows.iter().any(|r|r.get::<_,String>(3)!="succeeded"){
        return Ok(None);
    }
    if stage.statement_count!=regions.len()||stage.batch_count!=regions.len()||rows.len()!=regions.len(){return Err(bad());}
    let mut recorded=BTreeMap::new();
    for row in rows{
        let key:String=row.get(0);
        if recorded.insert(key,row).is_some(){return Err(bad());}
    }
    let mut by_region=BTreeMap::new();
    let mut total=0usize;
    for (region,literal) in regions.iter().zip(literals){
        let row=recorded.remove(&region.region_ref).ok_or_else(bad)?;
        let start=u32::try_from(region.start_char).map_err(|_|bad())?;
        let end=u32::try_from(region.end_char).map_err(|_|bad())?;
        if row.get::<_,i64>(1)!=i64::from(start)||row.get::<_,i64>(2)!=i64::from(end)||
            !row.get::<_,bool>(16)||row.get::<_,Option<bool>>(17)!=Some(true)||
            row.get::<_,Option<bool>>(18)!=Some(true)||!row.get::<_,bool>(20){
            return Err(bad());
        }
        let statement=SourceStatementEnvelope{statement_ref:String::new(),document_ref:document_ref.into(),
            source_revision_ref:revision.clone(),span:ExactSourceSpan{span_ref:region.region_ref.clone(),
                start_char:start,end_char:end},literal_text:literal.into(),origin:StatementOrigin::InitialIntake,
            candidate_only:true,creates_semantic_authority:false,applicability_promoted:false,claim_truth_promoted:false};
        let statement_ref=canonical_statement_ref(&statement);
        let parser_receipt=format!("db-parser:{parser_run_ref}:{}",region.region_ref);
        let batch_ref=candidate_batch_ref_from_coordinates(&statement_ref,&region.region_ref,&parser_receipt);
        if row.get::<_,Option<String>>(5).as_deref()!=Some(statement_ref.as_str())||
            row.get::<_,Option<String>>(6).as_deref()!=Some(document_ref)||
            row.get::<_,Option<String>>(7).as_deref()!=Some(literal)||
            row.get::<_,Option<String>>(8).as_deref()!=Some(batch_ref.as_str())||
            row.get::<_,Option<String>>(9).as_deref()!=Some(region.region_ref.as_str())||
            row.get::<_,Option<String>>(10).as_deref()!=Some(parser_receipt.as_str()){return Err(bad());}
        let count=row.get::<_,Option<i64>>(11).and_then(|n|usize::try_from(n).ok()).ok_or_else(bad)?;
        // Legacy non-product-backed stages follow the original cold path.
        let Some(key)=row.get::<_,Option<String>>(4) else{return Ok(None);};
        let Some(product)=row.get::<_,Option<String>>(12) else{return Ok(None);};
        if product!=candidate_product_ref_from_key(&key)||
            row.get::<_,Option<String>>(13).as_deref()!=Some(key.as_str())||
            row.get::<_,Option<String>>(14).as_deref()!=Some(CANDIDATE_PNF_COMPILER_REF)||
            row.get::<_,Option<i64>>(15)!=Some(count as i64)||row.get::<_,Option<bool>>(19)!=Some(true){
            return Err(bad());
        }
        total=total.checked_add(count).ok_or_else(bad)?;
        by_region.insert(region.region_ref.clone(),statement_ref);
    }
    if !recorded.is_empty()||total!=stage.factor_count{return Err(bad());}
    let mut assignments=Vec::with_capacity(document.regions.len());
    for region in &document.regions{
        let disposition=if region.kind==DocumentRegionKind::Sentence{
            RegionCompilationDisposition::CompiledCandidate{statement_ref:by_region.remove(&region.region_ref).ok_or_else(bad)?}
        }else{RegionCompilationDisposition::StructuralOnly};
        assignments.push(RegionCompilationAssignment{region_ref:region.region_ref.clone(),
            source_revision_ref:revision.clone(),disposition,source_region_preserved:true,
            semantic_authority_created:false,claim_truth_promoted:false});
    }
    if !by_region.is_empty(){return Err(bad());}
    assignments.sort_by(|a,b|a.region_ref.cmp(&b.region_ref));
    let view=CompilationPartition{source_ref:&document.ingest.source_ref,source_revision_ref:revision,
        assignments:&assignments,exact_region_count:assignments.len(),semantic_candidate_region_count:regions.len(),
        compiled_statement_count:regions.len(),residual_count:0,candidate_pnf_count:total,
        transport_or_nonsemantic_region_count:assignments.len()-regions.len(),
        source_region_accounted_count:assignments.len(),source_region_loss_count:0};
    write_compilation_partition_tx(&mut tx,document,&view)?;
    tx.commit().map_err(CandidatePnfStoreError::from)?;
    Ok(Some((load_long_document_ingest_receipt(config,revision)?,total)))
}

struct CompilationPartition<'a>{
    source_ref:&'a str,source_revision_ref:&'a str,
    assignments:&'a [crate::generic_source_compiler::RegionCompilationAssignment],
    exact_region_count:usize,semantic_candidate_region_count:usize,
    compiled_statement_count:usize,residual_count:usize,candidate_pnf_count:usize,
    transport_or_nonsemantic_region_count:usize,source_region_accounted_count:usize,source_region_loss_count:usize,
}

fn write_compilation_partition_tx(tx:&mut postgres::Transaction<'_>,document:&LongDocumentSource,
    compilation:&CompilationPartition<'_>)->Result<(),LongDocumentIngestStoreError>{
    let current=active_partition(tx,compilation.source_revision_ref)?;
    let expected=partition_ref(document);
    if current.as_ref().is_some_and(|r|r!=&expected){
        return Err(LongDocumentIngestStoreError::PartitionNotCurrent);
    }
    let stored_count: i64 = tx.query_one("SELECT count(*)::bigint FROM ingest.long_document_region WHERE source_revision_ref=$1",
        &[&compilation.source_revision_ref])?.get(0);
    if stored_count != document.regions.len() as i64 {
        return Err(LongDocumentIngestStoreError::PartitionNotCurrent);
    }

    let stored=tx.query("SELECT region_ref,parent_region_ref,region_kind,start_char,end_char,source_ref
        FROM ingest.long_document_region WHERE source_revision_ref=$1",&[&compilation.source_revision_ref])?
        .into_iter().map(|r|(r.get::<_,String>(0),r.get::<_,Option<String>>(1),r.get::<_,String>(2),
            r.get::<_,i64>(3),r.get::<_,i64>(4),r.get::<_,String>(5))).collect::<BTreeSet<_>>();
    let expected=document.regions.iter().map(|r|(r.region_ref.clone(),r.parent_region_ref.clone(),
        region_kind_db(r.kind).to_owned(),r.start_char as i64,r.end_char as i64,
        document.ingest.source_ref.clone())).collect::<BTreeSet<_>>();
    if stored!=expected{return Err(LongDocumentIngestStoreError::PartitionNotCurrent);}

    // A complete partition is a set of original coordinates. Persist it
    // set-wise rather than issuing one network roundtrip per region.
    let region_refs=compilation.assignments.iter().map(|a|a.region_ref.as_str()).collect::<Vec<_>>();
    let parts=compilation.assignments.iter().map(|a|disposition_parts(&a.disposition)).collect::<Vec<_>>();
    let dispositions=parts.iter().map(|p|p.0).collect::<Vec<_>>();
    let statements=parts.iter().map(|p|p.1).collect::<Vec<_>>();
    let parsers=parts.iter().map(|p|p.2).collect::<Vec<_>>();
    let errors=parts.iter().map(|p|p.3).collect::<Vec<_>>();
    let legacy_sql = "INSERT INTO ingest.region_compilation_assignment AS existing (
        source_revision_ref,region_ref,disposition,statement_ref,parser_receipt_ref,error_ref,
        source_region_preserved,semantic_authority_created,claim_truth_promoted)
        SELECT $1,u.region_ref,u.disposition,u.statement_ref,u.parser_receipt_ref,u.error_ref,TRUE,FALSE,FALSE
        FROM unnest($2::text[],$3::text[],$4::text[],$5::text[],$6::text[])
        AS u(region_ref,disposition,statement_ref,parser_receipt_ref,error_ref)
        ON CONFLICT (source_revision_ref,region_ref) DO UPDATE SET
        disposition=EXCLUDED.disposition,statement_ref=EXCLUDED.statement_ref,
        parser_receipt_ref=EXCLUDED.parser_receipt_ref,error_ref=EXCLUDED.error_ref,
        source_region_preserved=TRUE,semantic_authority_created=FALSE,claim_truth_promoted=FALSE
        WHERE (existing.disposition,existing.statement_ref,existing.parser_receipt_ref,existing.error_ref,
            existing.source_region_preserved,existing.semantic_authority_created,existing.claim_truth_promoted)
        IS DISTINCT FROM (EXCLUDED.disposition,EXCLUDED.statement_ref,EXCLUDED.parser_receipt_ref,EXCLUDED.error_ref,
            TRUE,FALSE,FALSE)";
    let mut params:Vec<&(dyn postgres::types::ToSql+Sync)>=vec![
        &compilation.source_revision_ref,&region_refs,&dispositions,&statements,&parsers,&errors];
    if let Some(partition)=&current {
        let sql=legacy_sql.replace("ingest.region_compilation_assignment","ingest.partition_region_compilation_assignment")
            .replace("semantic_authority_created,claim_truth_promoted)","semantic_authority_created,claim_truth_promoted,partition_ref)")
            .replace("TRUE,FALSE,FALSE\n        FROM","TRUE,FALSE,FALSE,$7\n        FROM")
            .replace("ON CONFLICT (source_revision_ref,region_ref)","ON CONFLICT (source_revision_ref,partition_ref,region_ref)");
        params.push(partition);
        tx.execute(sql.as_str(),&params)?;
    } else {
        tx.execute(legacy_sql,&params)?;
    }

    let legacy_sql = "INSERT INTO ingest.lossless_compilation_receipt AS existing (
            source_revision_ref, source_ref, exact_region_count,
            semantic_candidate_region_count, compiled_statement_count,
            parser_residual_count, candidate_pnf_count,
            transport_or_nonsemantic_region_count, source_region_accounted_count,
            source_region_loss_count, candidate_only,
            creates_semantic_authority, applicability_promoted,
            claim_truth_promoted, parse_failure_deletes_source
         ) VALUES (
            $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,TRUE,FALSE,FALSE,FALSE,FALSE
         )
         ON CONFLICT (source_revision_ref) DO UPDATE SET
            source_ref = EXCLUDED.source_ref,
            exact_region_count = EXCLUDED.exact_region_count,
            semantic_candidate_region_count = EXCLUDED.semantic_candidate_region_count,
            compiled_statement_count = EXCLUDED.compiled_statement_count,
            parser_residual_count = EXCLUDED.parser_residual_count,
            candidate_pnf_count = EXCLUDED.candidate_pnf_count,
            transport_or_nonsemantic_region_count =
              EXCLUDED.transport_or_nonsemantic_region_count,
            source_region_accounted_count = EXCLUDED.source_region_accounted_count,
            source_region_loss_count = EXCLUDED.source_region_loss_count,
            candidate_only = TRUE,
            creates_semantic_authority = FALSE,
            applicability_promoted = FALSE,
            claim_truth_promoted = FALSE,
            parse_failure_deletes_source = FALSE
         WHERE (existing.source_ref,existing.exact_region_count,existing.semantic_candidate_region_count,
            existing.compiled_statement_count,existing.parser_residual_count,existing.candidate_pnf_count,
            existing.transport_or_nonsemantic_region_count,existing.source_region_accounted_count,existing.source_region_loss_count,
            existing.candidate_only,existing.creates_semantic_authority,existing.applicability_promoted,
            existing.claim_truth_promoted,existing.parse_failure_deletes_source)
         IS DISTINCT FROM (EXCLUDED.source_ref,EXCLUDED.exact_region_count,EXCLUDED.semantic_candidate_region_count,
            EXCLUDED.compiled_statement_count,EXCLUDED.parser_residual_count,EXCLUDED.candidate_pnf_count,
            EXCLUDED.transport_or_nonsemantic_region_count,EXCLUDED.source_region_accounted_count,EXCLUDED.source_region_loss_count,
            TRUE,FALSE,FALSE,FALSE,FALSE)";
    let exact_count = compilation.exact_region_count as i64;
    let semantic_count = compilation.semantic_candidate_region_count as i64;
    let compiled_count = compilation.compiled_statement_count as i64;
    let residual_count = compilation.residual_count as i64;
    let pnf_count = compilation.candidate_pnf_count as i64;
    let transport_count = compilation.transport_or_nonsemantic_region_count as i64;
    let accounted_count = compilation.source_region_accounted_count as i64;
    let loss_count = compilation.source_region_loss_count as i64;
    let mut params: Vec<&(dyn postgres::types::ToSql + Sync)> = vec![
        &compilation.source_revision_ref, &compilation.source_ref,
        &exact_count, &semantic_count, &compiled_count, &residual_count,
        &pnf_count, &transport_count, &accounted_count, &loss_count,
    ];
    if let Some(partition) = &current {
        let sql = legacy_sql.replace("ingest.lossless_compilation_receipt", "ingest.partition_lossless_compilation_receipt")
            .replace("claim_truth_promoted, parse_failure_deletes_source", "claim_truth_promoted, parse_failure_deletes_source, partition_ref")
            .replace("TRUE,FALSE,FALSE,FALSE,FALSE", "TRUE,FALSE,FALSE,FALSE,FALSE,$11")
            .replace("ON CONFLICT (source_revision_ref)", "ON CONFLICT (source_revision_ref, partition_ref)");
        params.push(partition);
        tx.execute(sql.as_str(), &params)?;
    } else {
        tx.execute(legacy_sql, &params)?;
    }
    Ok(())
}


pub fn load_long_document_regions(
    config: &DatabaseConfig,
    source_revision_ref: &str,
) -> Result<Vec<PersistedLongDocumentRegion>, LongDocumentIngestStoreError> {
    let mut client = Client::connect(config.database_url(), NoTls)?;
    client.batch_execute(LONG_DOCUMENT_INGEST_SCHEMA_SQL)?;

    let mut tx = client.transaction()?;
    lock_partition(&mut tx, source_revision_ref)?;
    let result=load_regions_on_client(&mut tx,source_revision_ref)?;
    tx.commit()?;
    Ok(result)
}

pub(crate) fn load_regions_on_client(
    tx:&mut impl GenericClient,source_revision_ref:&str,
)->Result<Vec<PersistedLongDocumentRegion>,LongDocumentIngestStoreError>{
    let current = active_partition(tx, source_revision_ref)?;
    let legacy_sql = "SELECT
           r.source_ref,
           r.region_ref,
           r.parent_region_ref,
           r.region_kind,
           r.start_char,
           r.end_char,
           a.disposition,
           a.statement_ref,
           a.parser_receipt_ref,
           a.error_ref,
           a.source_region_preserved,
           a.semantic_authority_created,
           a.claim_truth_promoted
         FROM ingest.long_document_region r
         JOIN ingest.region_compilation_assignment a
           ON a.source_revision_ref = r.source_revision_ref
          AND a.region_ref = r.region_ref
         WHERE r.source_revision_ref = $1
         ORDER BY r.start_char, r.end_char, r.region_ref";
    let rows = if let Some(partition) = &current {
        let sql = legacy_sql.replace("ingest.region_compilation_assignment", "ingest.partition_region_compilation_assignment")
            .replace("WHERE r.source_revision_ref = $1", "WHERE r.source_revision_ref = $1 AND a.partition_ref=$2");
        tx.query(sql.as_str(), &[&source_revision_ref, partition])?
    } else {
        tx.query(legacy_sql, &[&source_revision_ref])?
    };
    let expected: i64 = tx.query_one("SELECT count(*)::bigint FROM ingest.long_document_region WHERE source_revision_ref=$1",
        &[&source_revision_ref])?.get(0);
    if current.is_some() && rows.len() as i64 != expected {
        return Err(LongDocumentIngestStoreError::PartitionNotCurrent);
    }
    rows.into_iter()
        .map(|row| {
            let disposition_ref: String = row.get(6);
            let statement_ref: Option<String> = row.get(7);
            let parser_receipt_ref: Option<String> = row.get(8);
            let error_ref: Option<String> = row.get(9);

            let disposition = match disposition_ref.as_str() {
                "compiled_candidate" => RegionCompilationDisposition::CompiledCandidate {
                    statement_ref: statement_ref.ok_or(
                        LongDocumentIngestStoreError::ReceiptRoundTripMismatch,
                    )?,
                },
                "parser_residual" => RegionCompilationDisposition::ParserResidual {
                    parser_receipt_ref: parser_receipt_ref.ok_or(
                        LongDocumentIngestStoreError::ReceiptRoundTripMismatch,
                    )?,
                    error_ref: error_ref.ok_or(
                        LongDocumentIngestStoreError::ReceiptRoundTripMismatch,
                    )?,
                },
                "transport_only" => RegionCompilationDisposition::TransportOnly,
                "structural_only" => RegionCompilationDisposition::StructuralOnly,
                _ => return Err(LongDocumentIngestStoreError::ReceiptRoundTripMismatch),
            };

            let start_char = row.get::<_, i64>(4);
            let end_char = row.get::<_, i64>(5);
            if start_char < 0 || end_char < 0 {
                return Err(LongDocumentIngestStoreError::ReceiptRoundTripMismatch);
            }

            let region = PersistedLongDocumentRegion {
                source_revision_ref: source_revision_ref.to_owned(),
                source_ref: row.get(0),
                region_ref: row.get(1),
                parent_region_ref: row.get(2),
                region_kind: row.get(3),
                start_char: start_char as u64,
                end_char: end_char as u64,
                disposition,
                source_region_preserved: row.get(10),
                semantic_authority_created: row.get(11),
                claim_truth_promoted: row.get(12),
            };

            if !region.source_region_preserved
                || region.semantic_authority_created
                || region.claim_truth_promoted
            {
                return Err(LongDocumentIngestStoreError::InvalidAssignment(
                    region.region_ref.clone(),
                ));
            }

            Ok(region)
        })
        .collect()
}

pub fn load_long_document_ingest_receipt(
    config: &DatabaseConfig,
    source_revision_ref: &str,
) -> Result<PersistedLongDocumentIngestReceipt, LongDocumentIngestStoreError> {
    let mut client = Client::connect(config.database_url(), NoTls)?;
    client.batch_execute(LONG_DOCUMENT_INGEST_SCHEMA_SQL)?;

    let mut tx = client.transaction()?;
    lock_partition(&mut tx, source_revision_ref)?;
    let result=load_ingest_receipt_on_client(&mut tx,source_revision_ref)?;
    tx.commit()?;
    Ok(result)
}

pub(crate) fn load_ingest_receipt_on_client(
    tx:&mut impl GenericClient,source_revision_ref:&str,
)->Result<PersistedLongDocumentIngestReceipt,LongDocumentIngestStoreError>{
    let current = active_partition(tx, source_revision_ref)?;
    let legacy_sql = "SELECT source_ref, exact_region_count, compiled_statement_count,
                parser_residual_count, source_region_loss_count,
                candidate_only, creates_semantic_authority,
                applicability_promoted, claim_truth_promoted,
                parse_failure_deletes_source
         FROM ingest.lossless_compilation_receipt
         WHERE source_revision_ref = $1";
    let legacy_assignments = "SELECT disposition, COUNT(*)::BIGINT
         FROM ingest.region_compilation_assignment
         WHERE source_revision_ref = $1
         GROUP BY disposition";
    let (row, assignment_rows) = if let Some(partition) = &current {
        let sql = legacy_sql.replace("ingest.lossless_compilation_receipt", "ingest.partition_lossless_compilation_receipt")
            + " AND partition_ref=$2";
        let row = tx.query_opt(sql.as_str(), &[&source_revision_ref, partition])?
            .ok_or(LongDocumentIngestStoreError::PartitionNotCurrent)?;
        let sql = legacy_assignments.replace("ingest.region_compilation_assignment", "ingest.partition_region_compilation_assignment")
            .replace("GROUP BY disposition", "AND partition_ref=$2 GROUP BY disposition");
        (row, tx.query(sql.as_str(), &[&source_revision_ref, partition])?)
    } else {
        (tx.query_one(legacy_sql, &[&source_revision_ref])?,
         tx.query(legacy_assignments, &[&source_revision_ref])?)
    };
    let expected: i64 = tx.query_one("SELECT count(*)::bigint FROM ingest.long_document_region WHERE source_revision_ref=$1",
        &[&source_revision_ref])?.get(0);
    if row.get::<_,i64>(1) != expected {
        return Err(LongDocumentIngestStoreError::PartitionNotCurrent);
    }
    let counts = assignment_rows
        .into_iter()
        .map(|row| (row.get::<_, String>(0), row.get::<_, i64>(1) as usize))
        .collect::<BTreeMap<_, _>>();

    let receipt = PersistedLongDocumentIngestReceipt {
        partition_ref: current,
        source_ref: row.get(0),
        source_revision_ref: source_revision_ref.to_owned(),
        region_count: row.get::<_, i64>(1) as usize,
        assignment_count: counts.values().sum(),
        compiled_count: *counts.get("compiled_candidate").unwrap_or(&0),
        residual_count: *counts.get("parser_residual").unwrap_or(&0),
        structural_count: *counts.get("structural_only").unwrap_or(&0),
        transport_count: *counts.get("transport_only").unwrap_or(&0),
        source_region_loss_count: row.get::<_, i64>(4) as usize,
        candidate_only: row.get(5),
        creates_semantic_authority: row.get(6),
        applicability_promoted: row.get(7),
        claim_truth_promoted: row.get(8),
        parse_failure_deletes_source: row.get(9),
    };

    let stored_compiled_count = row.get::<_, i64>(2) as usize;
    let stored_residual_count = row.get::<_, i64>(3) as usize;
    if receipt.assignment_count != receipt.region_count
        || receipt.compiled_count != stored_compiled_count
        || receipt.residual_count != stored_residual_count
        || receipt.source_region_loss_count != 0
        || !receipt.candidate_only
        || receipt.creates_semantic_authority
        || receipt.applicability_promoted
        || receipt.claim_truth_promoted
        || receipt.parse_failure_deletes_source
    {
        return Err(LongDocumentIngestStoreError::ReceiptRoundTripMismatch);
    }

    Ok(receipt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sensiblaw_core::source_ingest::{
        DocumentRegion, IngestRoleClass, SourceFamily, SourceIngestEnvelope,
    };
    use crate::{
        CandidatePnfBatch, CandidatePnfFactor, CandidatePnfRole, ExactSourceSpan,
        SourceStatementEnvelope, StatementCandidatePnf, StatementOrigin,
    };

    fn document() -> LongDocumentSource {
        LongDocumentSource {
            ingest: SourceIngestEnvelope {
                source_ref: "book:fixture".into(),
                source_revision_ref: "revision:fixture".into(),
                provider_ref: "plain-text".into(),
                family: SourceFamily::Document,
                role_class: IngestRoleClass::ContentSource,
                content_digest_ref: "sha256:fixture".into(),
                acquisition_receipt_ref: "receipt:fixture".into(),
                media_type_ref: "text/plain".into(),
                candidate_only: true,
                creates_semantic_authority: false,
                applicability_promoted: false,
                claim_truth_promoted: false,
            },
            title: Some("Fixture".into()),
            edition_ref: None,
            regions: vec![
                DocumentRegion {
                    region_ref: "chapter:1".into(),
                    source_revision_ref: "revision:fixture".into(),
                    parent_region_ref: None,
                    kind: DocumentRegionKind::Chapter,
                    start_char: 0,
                    end_char: 20,
                },
                DocumentRegion {
                    region_ref: "sentence:1".into(),
                    source_revision_ref: "revision:fixture".into(),
                    parent_region_ref: Some("chapter:1".into()),
                    kind: DocumentRegionKind::Sentence,
                    start_char: 0,
                    end_char: 10,
                },
            ],
        }
    }

    fn compilation() -> LosslessBulkSourceCompilation {
        LosslessBulkSourceCompilation {
            source_ref: "book:fixture".into(),
            source_revision_ref: "revision:fixture".into(),
            exact_region_count: 2,
            semantic_candidate_region_count: 1,
            compiled_statement_count: 1,
            candidate_pnf_count: 1,
            compiled: vec![StatementCandidatePnf {
                statement: SourceStatementEnvelope {
                    statement_ref: "statement:1".into(),
                    document_ref: "book:fixture".into(),
                    source_revision_ref: "revision:fixture".into(),
                    span: ExactSourceSpan {
                        span_ref: "sentence:1".into(), start_char: 0, end_char: 10,
                    },
                    literal_text: "fixture text".into(),
                    origin: StatementOrigin::InitialIntake,
                    candidate_only: true,
                    creates_semantic_authority: false,
                    applicability_promoted: false,
                    claim_truth_promoted: false,
                },
                pnf: CandidatePnfBatch {
                    exact_span_ref: "sentence:1".into(),
                    candidates: vec![CandidatePnfFactor {
                        candidate_ref: "candidate:1".into(),
                        role: CandidatePnfRole::Other,
                        source_start_char: 0,
                        source_end_char: 10,
                        surface: "fixture text".into(),
                        lemma: "fixture".into(),
                        dependency_ref: "dep:root".into(),
                        candidate_only: true,
                    }],
                    proposition_support_paid: false,
                    applicability_paid: false,
                    claim_truth_paid: false,
                },
                parser_receipt_ref: "parser:1".into(),
                candidate_only: true,
                semantic_admission_paid: false,
                proposition_support_paid: false,
                applicability_paid: false,
                claim_truth_paid: false,
            }],
            residuals: vec![],
            assignments: vec![
                crate::RegionCompilationAssignment {
                    region_ref: "chapter:1".into(),
                    source_revision_ref: "revision:fixture".into(),
                    disposition: RegionCompilationDisposition::StructuralOnly,
                    source_region_preserved: true,
                    semantic_authority_created: false,
                    claim_truth_promoted: false,
                },
                crate::RegionCompilationAssignment {
                    region_ref: "sentence:1".into(),
                    source_revision_ref: "revision:fixture".into(),
                    disposition: RegionCompilationDisposition::CompiledCandidate {
                        statement_ref: "statement:1".into(),
                    },
                    source_region_preserved: true,
                    semantic_authority_created: false,
                    claim_truth_promoted: false,
                },
            ],
            transport_or_nonsemantic_region_count: 1,
            source_region_accounted_count: 2,
            source_region_loss_count: 0,
            candidate_only: true,
            creates_semantic_authority: false,
            applicability_promoted: false,
            claim_truth_promoted: false,
            parse_failure_deletes_source: false,
        }
    }


    #[test]
    fn persisted_region_type_retains_exact_partition_disposition() {
        let region = PersistedLongDocumentRegion {
            source_revision_ref: "revision:fixture".into(),
            source_ref: "book:fixture".into(),
            region_ref: "sentence:1".into(),
            parent_region_ref: Some("chapter:1".into()),
            region_kind: "sentence".into(),
            start_char: 0,
            end_char: 10,
            disposition: RegionCompilationDisposition::CompiledCandidate {
                statement_ref: "statement:1".into(),
            },
            source_region_preserved: true,
            semantic_authority_created: false,
            claim_truth_promoted: false,
        };
        assert!(matches!(
            region.disposition,
            RegionCompilationDisposition::CompiledCandidate { .. }
        ));
        assert!(region.source_region_preserved);
        assert!(!region.semantic_authority_created);
        assert!(!region.claim_truth_promoted);
    }

    #[test]
    fn exact_partition_is_required_before_persistence() {
        assert!(validate_partition(&document(), &compilation()).is_ok());

        let mut broken = compilation();
        broken.assignments.pop();
        assert!(matches!(
            validate_partition(&document(), &broken),
            Err(LongDocumentIngestStoreError::IncompleteCoverage)
        ));
    }
}

#[cfg(test)]
mod heading_repair_reopen_tests {
    use super::*;
    use crate::{build_plain_text_long_document_source, extend_plain_text_heading_exclusions};

    fn rows(doc: &LongDocumentSource) -> Vec<PersistedLongDocumentStructureRegion> {
        doc.regions.iter().map(|r| PersistedLongDocumentStructureRegion {
            source_revision_ref: r.source_revision_ref.clone(),
            source_ref: doc.ingest.source_ref.clone(),
            region_ref: r.region_ref.clone(),
            parent_region_ref: r.parent_region_ref.clone(),
            region_kind: region_kind_db(r.kind).into(),
            start_char: r.start_char,
            end_char: r.end_char,
            candidate_only: true,
            creates_semantic_authority: false,
            claim_truth_promoted: false,
        }).collect()
    }

    #[test]
    fn partition_identity_distinguishes_extension_and_is_order_independent() {
        let text = "Chapter One\nFirst. Second.\n\nLater.";
        let (legacy, _) = build_plain_text_long_document_source(
            "book:fixture", "revision:fixture", "plain", "receipt:fixture",
            None, None, text,
        ).unwrap();
        let parent = legacy.regions.iter()
            .find(|r| r.kind == DocumentRegionKind::Paragraph).unwrap();
        let (extended, _) = extend_plain_text_heading_exclusions(
            &legacy, text, &[parent.region_ref.clone()],
        ).unwrap();
        assert_ne!(partition_ref(&legacy), partition_ref(&extended));
        assert_eq!(legacy.ingest.content_digest_ref, extended.ingest.content_digest_ref);
        let mut reordered = extended.clone();
        reordered.regions.reverse();
        assert_eq!(partition_ref(&extended), partition_ref(&reordered));
        reordered.regions[0].start_char += 1;
        assert_ne!(partition_ref(&extended), partition_ref(&reordered));
    }

    #[test]
    fn exact_repair_reopens_but_partial_or_forged_partition_fails() {
        let text = "Chapter One\nFirst. Second.\n\nLater.";
        let (legacy, _) = build_plain_text_long_document_source(
            "book:fixture", "revision:fixture", "plain", "receipt:fixture",
            None, None, text,
        ).unwrap();
        let parent = legacy.regions.iter()
            .find(|r| r.kind == DocumentRegionKind::Paragraph).unwrap();
        let (extended, added) = extend_plain_text_heading_exclusions(
            &legacy, text, &[parent.region_ref.clone()],
        ).unwrap();
        assert_eq!(added.len(), 3);
        let original_rows = rows(&legacy);
        assert_eq!(reopen_heading_repaired_structure(&legacy, text, &original_rows).unwrap(), legacy);
        let exact = rows(&extended);
        assert_eq!(reopen_heading_repaired_structure(&legacy, text, &exact).unwrap(), extended);

        let mut partial = exact.clone();
        partial.pop();
        assert!(reopen_heading_repaired_structure(&legacy, text, &partial).is_err());
        let mut foreign = exact.clone();
        foreign.last_mut().unwrap().parent_region_ref = Some("foreign".into());
        assert!(reopen_heading_repaired_structure(&legacy, text, &foreign).is_err());
        let mut shifted = exact.clone();
        shifted.last_mut().unwrap().start_char += 1;
        assert!(reopen_heading_repaired_structure(&legacy, text, &shifted).is_err());
        let mut duplicate = exact.clone();
        duplicate.push(exact.last().unwrap().clone());
        assert!(reopen_heading_repaired_structure(&legacy, text, &duplicate).is_err());
    }
}
