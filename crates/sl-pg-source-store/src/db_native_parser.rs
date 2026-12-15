//! SCALE-1 database-native parser compilation state.
//!
//! Production parser state lives in Postgres, not in TSV/JSON handoff files.
//! JSON remains appropriate for nested parser configuration/artifact metadata;
//! normalized token/dependency coordinates remain queryable relational rows.
//! Full parser artifacts may be retained as JSON or content-addressed locators.
//!
//! Deterministic compilation identity:
//!
//!   H(source_revision, region, parser_family, parser_version, model, config)
//!
//! lets workers reuse exact prior outputs and recompute only invalidated layers.

use std::collections::{BTreeMap, BTreeSet};

use postgres::{Client, GenericClient, NoTls};
use serde_json::Value;
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::{
    candidate_pnf::role_for, CandidatePnfBatch, CandidatePnfError, CandidatePnfFactor,
    CandidatePnfProducer, DatabaseConfig, ExactSourceSpan,
};

pub const DB_NATIVE_PARSER_SCHEMA_SQL: &str = r#"
CREATE SCHEMA IF NOT EXISTS ingest;

CREATE TABLE IF NOT EXISTS ingest.parser_run (
    parser_run_ref TEXT PRIMARY KEY,
    source_revision_ref TEXT NOT NULL,
    parser_family TEXT NOT NULL,
    parser_version TEXT NOT NULL,
    model_ref TEXT NOT NULL,
    config_digest_ref TEXT NOT NULL,
    config_json TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('active', 'complete')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    completed_at TIMESTAMPTZ NULL,
    candidate_only BOOLEAN NOT NULL,
    creates_semantic_authority BOOLEAN NOT NULL,
    applicability_promoted BOOLEAN NOT NULL,
    claim_truth_promoted BOOLEAN NOT NULL
);

CREATE INDEX IF NOT EXISTS parser_run_source_idx
ON ingest.parser_run(source_revision_ref);

CREATE TABLE IF NOT EXISTS ingest.parser_job (
    compilation_key TEXT PRIMARY KEY,
    parser_run_ref TEXT NOT NULL REFERENCES ingest.parser_run(parser_run_ref) ON DELETE CASCADE,
    source_revision_ref TEXT NOT NULL,
    region_ref TEXT NOT NULL,
    region_start_char BIGINT NOT NULL,
    region_end_char BIGINT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('queued', 'leased', 'succeeded', 'residual')),
    lease_owner TEXT NULL,
    lease_expires_at TIMESTAMPTZ NULL,
    attempt_count INTEGER NOT NULL DEFAULT 0,
    error_ref TEXT NULL,
    queued_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    completed_at TIMESTAMPTZ NULL,
    candidate_only BOOLEAN NOT NULL,
    creates_semantic_authority BOOLEAN NOT NULL,
    applicability_promoted BOOLEAN NOT NULL,
    claim_truth_promoted BOOLEAN NOT NULL,
    parser_product_key TEXT NULL,
    product_reused BOOLEAN NOT NULL DEFAULT FALSE,
    reused_from_compilation_key TEXT NULL,
    UNIQUE (parser_run_ref, region_ref)
);

ALTER TABLE ingest.parser_job
  ADD COLUMN IF NOT EXISTS parser_product_key TEXT NULL;
ALTER TABLE ingest.parser_job
  ADD COLUMN IF NOT EXISTS product_reused BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE ingest.parser_job
  ADD COLUMN IF NOT EXISTS reused_from_compilation_key TEXT NULL;

CREATE INDEX IF NOT EXISTS parser_job_claim_idx
ON ingest.parser_job(parser_run_ref, status, lease_expires_at, region_ref);

CREATE INDEX IF NOT EXISTS parser_job_product_idx
ON ingest.parser_job(parser_product_key, status, completed_at);

CREATE TABLE IF NOT EXISTS ingest.parser_token (
    compilation_key TEXT NOT NULL REFERENCES ingest.parser_job(compilation_key) ON DELETE CASCADE,
    token_ordinal INTEGER NOT NULL,
    start_char BIGINT NOT NULL,
    end_char BIGINT NOT NULL,
    surface TEXT NOT NULL,
    lemma TEXT NOT NULL,
    pos TEXT NOT NULL,
    morph_json TEXT NULL,
    head_ordinal INTEGER NULL,
    dependency_ref TEXT NOT NULL,
    PRIMARY KEY (compilation_key, token_ordinal)
);

-- TAG is an optional observation of the original parser artifact, never
-- inferred from POS. Older products retain NULL and their original identity.
ALTER TABLE ingest.parser_token ADD COLUMN IF NOT EXISTS original_tag TEXT NULL;

CREATE INDEX IF NOT EXISTS parser_token_span_idx
ON ingest.parser_token(compilation_key, start_char, end_char);

CREATE TABLE IF NOT EXISTS ingest.parser_entity (
    compilation_key TEXT NOT NULL REFERENCES ingest.parser_job(compilation_key) ON DELETE CASCADE,
    entity_ordinal INTEGER NOT NULL,
    start_char BIGINT NOT NULL,
    end_char BIGINT NOT NULL,
    surface TEXT NOT NULL,
    label_ref TEXT NOT NULL,
    PRIMARY KEY (compilation_key, entity_ordinal)
);

CREATE INDEX IF NOT EXISTS parser_entity_span_idx
ON ingest.parser_entity(compilation_key, start_char, end_char, label_ref);

-- One source-local binding per reused job, not another parser payload.
-- Root rows remain the original parser_token/parser_entity authority.
ALTER TABLE ingest.parser_job ADD COLUMN IF NOT EXISTS payload_owner_compilation_key TEXT NULL
    REFERENCES ingest.parser_job(compilation_key) ON DELETE RESTRICT;
CREATE INDEX IF NOT EXISTS parser_job_payload_owner_idx
ON ingest.parser_job(payload_owner_compilation_key) WHERE payload_owner_compilation_key IS NOT NULL;
ALTER TABLE ingest.parser_job ADD COLUMN IF NOT EXISTS payload_sealed BOOLEAN NOT NULL DEFAULT FALSE;
-- Upgrade roots already referenced by a previous schema version. Do not
-- touch unshared historical payload rows.
UPDATE ingest.parser_job root SET payload_sealed=TRUE
WHERE NOT root.payload_sealed AND EXISTS(
 SELECT 1 FROM ingest.parser_job alias WHERE alias.payload_owner_compilation_key=root.compilation_key);

DO $effective$
BEGIN
IF to_regclass('ingest.parser_token_effective') IS NULL THEN
CREATE VIEW ingest.parser_token_effective AS
SELECT j.compilation_key,t.token_ordinal,
       t.start_char-o.region_start_char+j.region_start_char AS start_char,
       t.end_char-o.region_start_char+j.region_start_char AS end_char,
       t.surface,t.lemma,t.pos,t.morph_json,t.head_ordinal,t.dependency_ref,t.original_tag
FROM ingest.parser_job j
JOIN ingest.parser_job o ON o.compilation_key=COALESCE(j.payload_owner_compilation_key,j.compilation_key)
JOIN ingest.parser_token t ON t.compilation_key=o.compilation_key;
END IF;
IF to_regclass('ingest.parser_entity_effective') IS NULL THEN
CREATE VIEW ingest.parser_entity_effective AS
SELECT j.compilation_key,e.entity_ordinal,
       e.start_char-o.region_start_char+j.region_start_char AS start_char,
       e.end_char-o.region_start_char+j.region_start_char AS end_char,
       e.surface,e.label_ref
FROM ingest.parser_job j
JOIN ingest.parser_job o ON o.compilation_key=COALESCE(j.payload_owner_compilation_key,j.compilation_key)
JOIN ingest.parser_entity e ON e.compilation_key=o.compilation_key;
END IF;
END;
$effective$;

-- Guard source-local bindings and their root payload against accidental
-- out-of-band mutation. Row locks serialize physical writes with binding
-- creation; the FK independently protects root lifetime.
CREATE OR REPLACE FUNCTION ingest.guard_parser_payload_binding() RETURNS trigger
LANGUAGE plpgsql AS $guard$
DECLARE root ingest.parser_job%ROWTYPE;
BEGIN
  IF TG_OP='UPDATE' THEN
    IF OLD.payload_sealed AND NOT NEW.payload_sealed THEN
      RAISE EXCEPTION 'shared parser payload seal immutable';
    END IF;
    IF (OLD.payload_sealed OR OLD.payload_owner_compilation_key IS NOT NULL OR EXISTS(
        SELECT 1 FROM ingest.parser_job WHERE payload_owner_compilation_key=OLD.compilation_key))
       AND ROW(NEW.compilation_key,NEW.parser_run_ref,NEW.source_revision_ref,NEW.region_ref,
           NEW.region_start_char,NEW.region_end_char,NEW.status,NEW.parser_product_key,
           NEW.payload_owner_compilation_key,NEW.candidate_only,NEW.creates_semantic_authority,
           NEW.applicability_promoted,NEW.claim_truth_promoted)
       IS DISTINCT FROM ROW(OLD.compilation_key,OLD.parser_run_ref,OLD.source_revision_ref,OLD.region_ref,
           OLD.region_start_char,OLD.region_end_char,OLD.status,OLD.parser_product_key,
           OLD.payload_owner_compilation_key,OLD.candidate_only,OLD.creates_semantic_authority,
           OLD.applicability_promoted,OLD.claim_truth_promoted) THEN
      RAISE EXCEPTION 'shared parser payload coordinate immutable';
    END IF;
  END IF;
  IF NEW.payload_owner_compilation_key IS NOT NULL THEN
    IF NEW.payload_sealed OR NEW.payload_owner_compilation_key=NEW.compilation_key OR NEW.status<>'succeeded'
       OR NEW.parser_product_key IS NULL OR NOT NEW.candidate_only OR NEW.creates_semantic_authority
       OR NEW.applicability_promoted OR NEW.claim_truth_promoted THEN
      RAISE EXCEPTION 'invalid shared parser payload binding';
    END IF;
    SELECT * INTO root FROM ingest.parser_job
       WHERE compilation_key=NEW.payload_owner_compilation_key FOR UPDATE;
    IF NOT FOUND OR root.payload_owner_compilation_key IS NOT NULL OR root.status<>'succeeded'
       OR root.parser_product_key IS DISTINCT FROM NEW.parser_product_key
       OR root.region_end_char-root.region_start_char<>NEW.region_end_char-NEW.region_start_char
       OR NOT root.candidate_only OR root.creates_semantic_authority OR root.applicability_promoted
       OR root.claim_truth_promoted THEN
      RAISE EXCEPTION 'invalid shared parser payload root';
    END IF;
    IF EXISTS(SELECT 1 FROM ingest.parser_token WHERE compilation_key=NEW.compilation_key)
       OR EXISTS(SELECT 1 FROM ingest.parser_entity WHERE compilation_key=NEW.compilation_key)
       OR EXISTS(SELECT 1 FROM ingest.parser_job WHERE payload_owner_compilation_key=NEW.compilation_key) THEN
      RAISE EXCEPTION 'cannot bind a populated or shared parser payload';
    END IF;
    -- Make binding creation a root tuple update, not merely a lock. A
    -- concurrent old RR snapshot cannot subsequently mutate this payload
    -- based on seeing no alias: it must observe the seal or serialize-fail.
    UPDATE ingest.parser_job SET payload_sealed=TRUE
     WHERE compilation_key=NEW.payload_owner_compilation_key AND NOT payload_sealed;
  END IF;
  RETURN NEW;
END;
$guard$;
-- Batch guards use transition relations. One lock per distinct affected
-- job, not one lookup per token/entity row. Parent row updates seal roots.
CREATE OR REPLACE FUNCTION ingest.guard_shared_parser_observation_set() RETURNS trigger
LANGUAGE plpgsql AS $guard$
DECLARE bad BOOLEAN; ordinal_col TEXT;
BEGIN
  IF TG_OP='UPDATE' THEN
    ordinal_col:=CASE TG_TABLE_NAME WHEN 'parser_token' THEN 'token_ordinal' ELSE 'entity_ordinal' END;
    EXECUTE format('SELECT EXISTS(
        (SELECT compilation_key,%1$I FROM old_observations EXCEPT SELECT compilation_key,%1$I FROM new_observations)
        UNION ALL
        (SELECT compilation_key,%1$I FROM new_observations EXCEPT SELECT compilation_key,%1$I FROM old_observations))',ordinal_col)
      INTO bad;
    IF bad THEN RAISE EXCEPTION 'parser observation primary coordinate immutable'; END IF;
  END IF;
  IF TG_OP='DELETE' THEN
    WITH locked AS MATERIALIZED(
      SELECT j.payload_owner_compilation_key,j.payload_sealed FROM ingest.parser_job j
      WHERE j.compilation_key IN(SELECT DISTINCT compilation_key FROM old_observations)
      ORDER BY j.compilation_key FOR UPDATE OF j)
    SELECT COALESCE(bool_or(payload_sealed OR payload_owner_compilation_key IS NOT NULL),FALSE)
      INTO bad FROM locked;
  ELSE
    WITH locked AS MATERIALIZED(
      SELECT j.payload_owner_compilation_key,j.payload_sealed FROM ingest.parser_job j
      WHERE j.compilation_key IN(SELECT DISTINCT compilation_key FROM new_observations)
      ORDER BY j.compilation_key FOR UPDATE OF j)
    SELECT COALESCE(bool_or(payload_sealed OR payload_owner_compilation_key IS NOT NULL),FALSE)
      INTO bad FROM locked;
  END IF;
  IF bad THEN RAISE EXCEPTION 'shared parser payload observation immutable'; END IF;
  RETURN NULL;
END;
$guard$;
DO $guard$
DECLARE table_name TEXT;
BEGIN
  IF EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid='ingest.parser_job'::regclass
      AND tgname='guard_parser_payload_binding' AND position('payload_sealed' in pg_get_triggerdef(oid))=0) THEN
    DROP TRIGGER guard_parser_payload_binding ON ingest.parser_job;
  END IF;
  IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid='ingest.parser_job'::regclass AND tgname='guard_parser_payload_binding') THEN
    CREATE TRIGGER guard_parser_payload_binding BEFORE INSERT OR UPDATE OF compilation_key,parser_run_ref,source_revision_ref,region_ref,
        region_start_char,region_end_char,status,parser_product_key,payload_owner_compilation_key,payload_sealed,candidate_only,
        creates_semantic_authority,applicability_promoted,claim_truth_promoted
      ON ingest.parser_job FOR EACH ROW EXECUTE FUNCTION ingest.guard_parser_payload_binding();
  END IF;
  FOREACH table_name IN ARRAY ARRAY['parser_token','parser_entity'] LOOP
    IF EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid=to_regclass('ingest.'||table_name) AND tgname='guard_shared_parser_observation') THEN
      EXECUTE format('DROP TRIGGER guard_shared_parser_observation ON ingest.%I',table_name);
    END IF;
    IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid=to_regclass('ingest.'||table_name) AND tgname='guard_shared_parser_observation_insert') THEN
      EXECUTE format('CREATE TRIGGER guard_shared_parser_observation_insert AFTER INSERT ON ingest.%I
        REFERENCING NEW TABLE AS new_observations FOR EACH STATEMENT EXECUTE FUNCTION ingest.guard_shared_parser_observation_set()',table_name);
    END IF;
    IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid=to_regclass('ingest.'||table_name) AND tgname='guard_shared_parser_observation_update') THEN
      EXECUTE format('CREATE TRIGGER guard_shared_parser_observation_update AFTER UPDATE ON ingest.%I
        REFERENCING OLD TABLE AS old_observations NEW TABLE AS new_observations FOR EACH STATEMENT
        EXECUTE FUNCTION ingest.guard_shared_parser_observation_set()',table_name);
    END IF;
    IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid=to_regclass('ingest.'||table_name) AND tgname='guard_shared_parser_observation_delete') THEN
      EXECUTE format('CREATE TRIGGER guard_shared_parser_observation_delete AFTER DELETE ON ingest.%I
        REFERENCING OLD TABLE AS old_observations FOR EACH STATEMENT EXECUTE FUNCTION ingest.guard_shared_parser_observation_set()',table_name);
    END IF;
  END LOOP;
END;
$guard$;

CREATE TABLE IF NOT EXISTS ingest.parser_artifact (
    compilation_key TEXT PRIMARY KEY REFERENCES ingest.parser_job(compilation_key) ON DELETE CASCADE,
    format_ref TEXT NOT NULL,
    content_digest_ref TEXT NOT NULL,
    artifact_json TEXT NULL,
    object_locator TEXT NULL,
    candidate_only BOOLEAN NOT NULL,
    creates_semantic_authority BOOLEAN NOT NULL,
    claim_truth_promoted BOOLEAN NOT NULL,
    CHECK (artifact_json IS NOT NULL OR object_locator IS NOT NULL)
);
"#;

#[derive(Debug, Error)]
pub enum DbNativeParserError {
    #[error("postgres error: {0}")]
    Postgres(#[from] postgres::Error),
    #[error("parser family/version/model/source revision must be non-empty")]
    EmptyCoordinate,
    #[error("parser configuration is not valid JSON: {0}")]
    InvalidConfigJson(#[from] serde_json::Error),
    #[error("region span must have start < end")]
    InvalidRegionSpan,
    #[error("token {ordinal} lies outside parser job region")]
    TokenOutsideRegion { ordinal: u32 },
    #[error("token stream is not monotonic")]
    NonMonotonicTokens,
    #[error("duplicate token ordinal {0}")]
    DuplicateTokenOrdinal(u32),
    #[error("worker no longer owns parser job lease {0}")]
    LeaseLost(String),
    #[error("parser job {0} does not exist")]
    MissingJob(String),
    #[error("parser job/source revision mismatch")]
    SourceRevisionMismatch,
    #[error("original parser annotation codec: {0}")]
    AnnotationCodec(String),
    #[error("parser product identity conflicts with persisted job state")]
    ParserProductIdentityConflict,
    #[error("parser artifact digest does not match exact JSON bytes")]
    ArtifactDigestMismatch,
    #[error("original TAG artifact does not match exact normalized token coordinates")]
    ArtifactTagMismatch,
    #[error("persisted parser output violates candidate-only boundary")]
    PromotionBoundary,
    #[error("parser run cannot complete while queued or leased work remains")]
    RunStillActive,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParserRunReceipt {
    pub parser_run_ref: String,
    pub source_revision_ref: String,
    pub parser_family: String,
    pub parser_version: String,
    pub model_ref: String,
    pub config_digest_ref: String,
    pub config_json: String,
    pub candidate_only: bool,
    pub creates_semantic_authority: bool,
    pub applicability_promoted: bool,
    pub claim_truth_promoted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParserRegionJobSpec {
    pub region_ref: String,
    pub start_char: u64,
    pub end_char: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParserEnqueueReceipt {
    pub semantic_region_count: usize,
    pub queued_new_job_count: usize,
    pub same_revision_reused_job_count: usize,
    pub cross_revision_reused_job_count: usize,
}

impl ParserEnqueueReceipt {
    #[must_use]
    pub fn reused_job_count(&self) -> usize {
        self.same_revision_reused_job_count + self.cross_revision_reused_job_count
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimedParserJob {
    pub compilation_key: String,
    pub parser_run_ref: String,
    pub source_revision_ref: String,
    pub region_ref: String,
    pub start_char: u64,
    pub end_char: u64,
    pub attempt_count: u32,
    pub lease_owner: String,
    pub parser_family: String,
    pub parser_version: String,
    pub model_ref: String,
    pub config_digest_ref: String,
    pub config_json: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParserTokenRecord {
    pub token_ordinal: u32,
    pub start_char: u32,
    pub end_char: u32,
    pub surface: String,
    pub lemma: String,
    pub pos: String,
    pub morph_json: Option<String>,
    pub head_ordinal: Option<u32>,
    pub dependency_ref: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParserEntityRecord {
    pub entity_ordinal: u32,
    pub start_char: u32,
    pub end_char: u32,
    pub surface: String,
    pub label_ref: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParserArtifactRecord {
    pub format_ref: String,
    pub content_digest_ref: String,
    pub artifact_json: Option<String>,
    pub object_locator: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistedParserOutputReceipt {
    pub compilation_key: String,
    pub region_ref: String,
    pub token_count: usize,
    pub parser_artifact_persisted: bool,
    pub candidate_only: bool,
    pub creates_semantic_authority: bool,
    pub applicability_promoted: bool,
    pub claim_truth_promoted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParserRunState {
    pub parser_run_ref: String,
    pub queued: usize,
    pub leased: usize,
    pub succeeded: usize,
    pub residual: usize,
    pub unattempted_semantic_regions: usize,
    pub complete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PersistedParserToken {
    ordinal: u32,
    start_char: u32,
    end_char: u32,
    surface: String,
    lemma: String,
    pos: String,
    dependency_ref: String,
}

#[derive(Debug, Clone)]
pub struct DbNativeParserSnapshot {
    parser_run_ref: String,
    source_revision_ref: String,
    by_region: BTreeMap<String, Vec<PersistedParserToken>>,
    residual_by_region: BTreeMap<String, String>,
}

pub struct DbNativeParserWriter {
    client: Client,
}

impl DbNativeParserWriter {
    pub fn connect(config: &DatabaseConfig) -> Result<Self, DbNativeParserError> {
        let mut client = Client::connect(config.database_url(), NoTls)?;
        client.batch_execute(DB_NATIVE_PARSER_SCHEMA_SQL)?;
        Ok(Self { client })
    }

    pub fn persist_success_with_entities(
        &mut self,
        job: &ClaimedParserJob,
        worker_ref: &str,
        tokens: &[ParserTokenRecord],
        entities: &[ParserEntityRecord],
        artifact: Option<&ParserArtifactRecord>,
    ) -> Result<PersistedParserOutputReceipt, DbNativeParserError> {
        persist_parser_success_with_entities_on_client(
            &mut self.client,
            job,
            worker_ref,
            tokens,
            entities,
            artifact,
        )
    }
}

fn require(value: &str) -> Result<(), DbNativeParserError> {
    if value.trim().is_empty() {
        Err(DbNativeParserError::EmptyCoordinate)
    } else {
        Ok(())
    }
}

fn sha256_ref(parts: &[&str]) -> String {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update((part.len() as u64).to_be_bytes());
        hasher.update(part.as_bytes());
    }
    format!("sha256:{:x}", hasher.finalize())
}

fn sha256_content_ref(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("sha256:{:x}", hasher.finalize())
}

fn canonical_json_value(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
        Value::Number(value) => out.push_str(&value.to_string()),
        Value::String(value) => out.push_str(&serde_json::to_string(value).expect("string JSON")),
        Value::Array(values) => {
            out.push('[');
            for (index, value) in values.iter().enumerate() {
                if index != 0 {
                    out.push(',');
                }
                canonical_json_value(value, out);
            }
            out.push(']');
        }
        Value::Object(values) => {
            out.push('{');
            let mut keys = values.keys().collect::<Vec<_>>();
            keys.sort_unstable();
            for (index, key) in keys.into_iter().enumerate() {
                if index != 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(key).expect("object key JSON"));
                out.push(':');
                canonical_json_value(&values[key], out);
            }
            out.push('}');
        }
    }
}

fn canonical_json_text(raw: &str) -> Result<String, DbNativeParserError> {
    let value: Value = serde_json::from_str(raw)?;
    let mut out = String::new();
    canonical_json_value(&value, &mut out);
    Ok(out)
}

pub fn parser_run_ref(
    source_revision_ref: &str,
    parser_family: &str,
    parser_version: &str,
    model_ref: &str,
    config_digest_ref: &str,
) -> String {
    let digest = sha256_ref(&[
        source_revision_ref,
        parser_family,
        parser_version,
        model_ref,
        config_digest_ref,
    ]);
    format!("parser-run:{digest}")
}

pub fn compilation_key(
    source_revision_ref: &str,
    region_ref: &str,
    parser_family: &str,
    parser_version: &str,
    model_ref: &str,
    config_digest_ref: &str,
) -> String {
    sha256_ref(&[
        source_revision_ref,
        region_ref,
        parser_family,
        parser_version,
        model_ref,
        config_digest_ref,
    ])
}

pub fn parser_product_key(
    region_text: &str,
    parser_family: &str,
    parser_version: &str,
    model_ref: &str,
    config_digest_ref: &str,
) -> String {
    let region_digest_ref = sha256_content_ref(region_text.as_bytes());
    format!(
        "parser-product:{}",
        sha256_ref(&[
            &region_digest_ref,
            parser_family,
            parser_version,
            model_ref,
            config_digest_ref,
        ])
    )
}

/// Reuse the native source bridge's exact codepoint-to-byte boundary map.
/// Borrow the original bytes instead of repeatedly walking or allocating
/// the entire prefix for each parser job.
fn indexed_region_text<'a>(
    canonical_text: &'a str,bounds:&[usize],region:&ParserRegionJobSpec,
)->Result<&'a str,DbNativeParserError>{
    let bad=||DbNativeParserError::InvalidRegionSpan;
    if region.start_char>=region.end_char{return Err(bad());}
    let a=usize::try_from(region.start_char).map_err(|_|bad())?;
    let b=usize::try_from(region.end_char).map_err(|_|bad())?;
    let start=*bounds.get(a).ok_or_else(bad)?;
    let end=*bounds.get(b).ok_or_else(bad)?;
    canonical_text.get(start..end).filter(|s|!s.is_empty()).ok_or_else(bad)
}

/// Single retained original source per enqueue transaction. The cache is
/// private to the checked immutable canonical content owner, not a claim
/// about live external provider freshness.
#[derive(Default)]
struct RootSourceCache{
    entry:Option<(String,String,Vec<usize>)>,
}
impl RootSourceCache{
    fn text_and_bounds(&mut self,tx:&mut postgres::Transaction<'_>,revision:&str)
        ->Result<(&str,&[usize]),DbNativeParserError>{
        let bad=||DbNativeParserError::ParserProductIdentityConflict;
        if self.entry.as_ref().is_none_or(|(r,_,_)|r!=revision){
            let (source,text)=crate::generic_source_content_store::load_generic_text_source_on_client(tx,revision).map_err(|_|bad())?;
            if source.content_digest_ref!=sha256_content_ref(text.as_bytes()){return Err(bad());}
            let bounds=crate::numeric_pnf_source_bridge::byte_boundaries(&text);
            self.entry=Some((revision.to_owned(),text,bounds));
        }
        let (_,text,bounds)=self.entry.as_ref().ok_or_else(bad)?;
        Ok((text,bounds))
    }
}

/// Select the same effective observation relation on both old read-only
/// databases and upgraded databases. Raw tables remain physical owners.
pub(crate) fn parser_observation_relations(db:&mut impl GenericClient)
    ->Result<(&'static str,&'static str),postgres::Error>{
    let row=db.query_one("SELECT to_regclass('ingest.parser_token_effective') IS NOT NULL,
        to_regclass('ingest.parser_entity_effective') IS NOT NULL",&[])?;
    let t:bool=row.get(0);let e:bool=row.get(1);
    if t&&e{Ok(("ingest.parser_token_effective","ingest.parser_entity_effective"))}
    else{Ok(("ingest.parser_token","ingest.parser_entity"))}
}

/// Existing product identity is not payload equality. Check the root and
/// every succeeded sibling in relative coordinates before creating a new
/// binding. This also checks legacy physically expanded siblings.
fn checked_shared_payload_root(tx:&mut postgres::Transaction<'_>,prior:&str,product:&str,
    literal:&str,run:&ParserRunReceipt,source_cache:&mut RootSourceCache)->Result<String,DbNativeParserError>{
    let bad=||DbNativeParserError::ParserProductIdentityConflict;
    let root=tx.query_one("SELECT COALESCE(payload_owner_compilation_key,compilation_key)
        FROM ingest.parser_job WHERE compilation_key=$1",&[&prior])?.get::<_,String>(0);
    let row=tx.query_one("SELECT j.source_revision_ref,j.region_ref,j.region_start_char,j.region_end_char,
        j.status,j.parser_product_key,j.payload_owner_compilation_key,
        j.candidate_only,j.creates_semantic_authority,j.applicability_promoted,j.claim_truth_promoted,
        r.parser_family,r.parser_version,r.model_ref,r.config_digest_ref
        FROM ingest.parser_job j JOIN ingest.parser_run r USING(parser_run_ref)
        WHERE j.compilation_key=$1 FOR UPDATE OF j",&[&root])?;
    let revision:String=row.get(0);let region:String=row.get(1);
    let a=row.get::<_,i64>(2);
    let b=row.get::<_,i64>(3);
    if a<0||b<=a||row.get::<_,String>(4)!="succeeded"||row.get::<_,Option<String>>(5).as_deref()!=Some(product)
        ||row.get::<_,Option<String>>(6).is_some()||!row.get::<_,bool>(7)||row.get::<_,bool>(8)||row.get::<_,bool>(9)||row.get::<_,bool>(10)
        ||row.get::<_,String>(11)!=run.parser_family||row.get::<_,String>(12)!=run.parser_version
        ||row.get::<_,String>(13)!=run.model_ref||row.get::<_,String>(14)!=run.config_digest_ref{return Err(bad());}
    let (text,bounds)=source_cache.text_and_bounds(tx,&revision)?;
    let old=indexed_region_text(text,bounds,&ParserRegionJobSpec{region_ref:region,start_char:a as u64,end_char:b as u64})?;
    if old!=literal||parser_product_key(&old,&run.parser_family,&run.parser_version,&run.model_ref,&run.config_digest_ref)!=product{return Err(bad());}
    let chars=old.chars().collect::<Vec<_>>();
    // Validate raw root tokens/entities against the exact original literal,
    // including Unicode codepoint offsets. Original annotation values remain
    // untouched; no normalized-symbol substitution.
    for table in ["ingest.parser_token_effective","ingest.parser_entity_effective"]{
        let sql=format!("SELECT start_char,end_char,surface FROM {table} WHERE compilation_key=$1 ORDER BY start_char,end_char");
        for r in tx.query(&sql,&[&root])?{
            let x=r.get::<_,i64>(0).checked_sub(a).and_then(|x|usize::try_from(x).ok()).ok_or_else(bad)?;
            let y=r.get::<_,i64>(1).checked_sub(a).and_then(|x|usize::try_from(x).ok()).ok_or_else(bad)?;
            if x>=y||y>chars.len()||chars[x..y].iter().collect::<String>()!=r.get::<_,String>(2){return Err(bad());}
        }
    }
    // Compare exact relative payload arrays across all succeeded jobs, not
    // their product keys, counts, normalized forms or hashes.
    let equal:bool=tx.query_one("WITH siblings AS (
        SELECT * FROM ingest.parser_job WHERE parser_product_key=$1 AND status='succeeded'
      ), payloads AS (
        SELECT j.compilation_key,
          j.candidate_only AND NOT j.creates_semantic_authority AND NOT j.applicability_promoted AND NOT j.claim_truth_promoted AS ok,
          jsonb_build_array(j.region_end_char-j.region_start_char,
           COALESCE((SELECT jsonb_agg(jsonb_build_array(t.token_ordinal,t.start_char-j.region_start_char,t.end_char-j.region_start_char,
             t.surface,t.lemma,t.pos,t.morph_json,t.head_ordinal,t.dependency_ref,t.original_tag) ORDER BY t.token_ordinal)
             FROM ingest.parser_token_effective t WHERE t.compilation_key=j.compilation_key),'[]'::jsonb),
           COALESCE((SELECT jsonb_agg(jsonb_build_array(e.entity_ordinal,e.start_char-j.region_start_char,e.end_char-j.region_start_char,
             e.surface,e.label_ref) ORDER BY e.entity_ordinal)
             FROM ingest.parser_entity_effective e WHERE e.compilation_key=j.compilation_key),'[]'::jsonb)) AS body
        FROM siblings j
      ) SELECT count(*)>0 AND count(DISTINCT body)=1 AND bool_and(ok) FROM payloads",&[&product])?.get(0);
    if !equal{return Err(bad());}
    Ok(root)
}

pub fn install_db_native_parser_schema(
    config: &DatabaseConfig,
) -> Result<(), DbNativeParserError> {
    let mut client = Client::connect(config.database_url(), NoTls)?;
    client.batch_execute(DB_NATIVE_PARSER_SCHEMA_SQL)?;
    Ok(())
}

/// Exact read-only reopening of the original parser configuration and
/// canonical source chart. Never queues a job or installs schema.
#[allow(clippy::too_many_arguments)]
pub fn verify_retained_parser_preparation(config:&DatabaseConfig,revision:&str,run:&str,
    source_ref:&str,acquisition_ref:&str,text:&str,family:&str,version:&str,model:&str,raw_config:&str)
    ->Result<(),DbNativeParserError>{
    let canonical=canonical_json_text(raw_config)?;
    let digest=sha256_ref(&[&canonical]);
    if parser_run_ref(revision,family,version,model,&digest)!=run{return Err(DbNativeParserError::SourceRevisionMismatch);}
    let mut client=Client::connect(config.database_url(),NoTls)?;
    let mut tx=client.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead).read_only(true).start()?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'")?;
    let row=tx.query_opt("SELECT 1 FROM ingest.parser_run p
        JOIN ingest.generic_source_revision r USING(source_revision_ref)
        JOIN corpus.document d ON d.document_ref=r.document_ref
        JOIN corpus.canonical_content c ON c.canonical_ref=d.canonical_ref
        WHERE p.parser_run_ref=$1 AND p.source_revision_ref=$2 AND p.parser_family=$3
          AND p.parser_version=$4 AND p.model_ref=$5 AND p.config_digest_ref=$6 AND p.config_json=$7
          AND r.source_ref=$8 AND r.acquisition_receipt_ref=$9 AND r.content_digest_ref=$10
          AND c.payload=$11 AND p.candidate_only AND NOT p.creates_semantic_authority
          AND NOT p.applicability_promoted AND NOT p.claim_truth_promoted
          AND r.candidate_only AND NOT r.creates_semantic_authority AND NOT r.applicability_promoted AND NOT r.claim_truth_promoted",
        &[&run,&revision,&family,&version,&model,&digest,&canonical,&source_ref,&acquisition_ref,
          &sha256_content_ref(text.as_bytes()),&text.as_bytes()])?;
    if row.is_none(){return Err(DbNativeParserError::SourceRevisionMismatch);}
    tx.rollback()?;Ok(())
}

pub fn start_parser_run(
    config: &DatabaseConfig,
    source_revision_ref: &str,
    parser_family: &str,
    parser_version: &str,
    model_ref: &str,
    config_json: &str,
) -> Result<ParserRunReceipt, DbNativeParserError> {
    for value in [
        source_revision_ref,
        parser_family,
        parser_version,
        model_ref,
    ] {
        require(value)?;
    }

    let canonical_config = canonical_json_text(config_json)?;
    let config_digest_ref = sha256_ref(&[&canonical_config]);
    let run_ref = parser_run_ref(
        source_revision_ref,
        parser_family,
        parser_version,
        model_ref,
        &config_digest_ref,
    );

    let mut client = Client::connect(config.database_url(), NoTls)?;
    client.batch_execute(DB_NATIVE_PARSER_SCHEMA_SQL)?;
    client.execute(
        "INSERT INTO ingest.parser_run (
            parser_run_ref, source_revision_ref, parser_family, parser_version,
            model_ref, config_digest_ref, config_json, status,
            candidate_only, creates_semantic_authority,
            applicability_promoted, claim_truth_promoted
         ) VALUES ($1,$2,$3,$4,$5,$6,$7,'active',TRUE,FALSE,FALSE,FALSE)
         ON CONFLICT (parser_run_ref) DO NOTHING",
        &[
            &run_ref,
            &source_revision_ref,
            &parser_family,
            &parser_version,
            &model_ref,
            &config_digest_ref,
            &canonical_config,
        ],
    )?;

    Ok(ParserRunReceipt {
        parser_run_ref: run_ref,
        source_revision_ref: source_revision_ref.to_owned(),
        parser_family: parser_family.to_owned(),
        parser_version: parser_version.to_owned(),
        model_ref: model_ref.to_owned(),
        config_digest_ref,
        config_json: canonical_config,
        candidate_only: true,
        creates_semantic_authority: false,
        applicability_promoted: false,
        claim_truth_promoted: false,
    })
}

pub fn enqueue_parser_regions(
    config: &DatabaseConfig,
    run: &ParserRunReceipt,
    regions: &[ParserRegionJobSpec],
) -> Result<usize, DbNativeParserError> {
    let mut client = Client::connect(config.database_url(), NoTls)?;
    client.batch_execute(DB_NATIVE_PARSER_SCHEMA_SQL)?;
    let mut tx = client.transaction()?;
    tx.query_one("SELECT pg_advisory_xact_lock(hashtext('slr-long-document-partition:v1'), hashtext($1))",
        &[&run.source_revision_ref])?;
    let mut inserted = 0usize;

    for region in regions {
        require(&region.region_ref)?;
        if region.start_char >= region.end_char {
            return Err(DbNativeParserError::InvalidRegionSpan);
        }
        let key = compilation_key(
            &run.source_revision_ref,
            &region.region_ref,
            &run.parser_family,
            &run.parser_version,
            &run.model_ref,
            &run.config_digest_ref,
        );
        inserted += tx.execute(
            "INSERT INTO ingest.parser_job (
                compilation_key, parser_run_ref, source_revision_ref, region_ref,
                region_start_char, region_end_char, status,
                candidate_only, creates_semantic_authority,
                applicability_promoted, claim_truth_promoted
             ) VALUES ($1,$2,$3,$4,$5,$6,'queued',TRUE,FALSE,FALSE,FALSE)
             ON CONFLICT (compilation_key) DO NOTHING",
            &[
                &key,
                &run.parser_run_ref,
                &run.source_revision_ref,
                &region.region_ref,
                &(region.start_char as i64),
                &(region.end_char as i64),
            ],
        )? as usize;
    }

    if inserted>0{
        tx.execute("UPDATE ingest.parser_run SET status='active',completed_at=NULL
            WHERE parser_run_ref=$1 AND source_revision_ref=$2",&[&run.parser_run_ref,&run.source_revision_ref])?;
    }
    tx.commit()?;
    Ok(inserted)
}


pub fn enqueue_parser_regions_with_content_reuse(
    config: &DatabaseConfig,
    run: &ParserRunReceipt,
    regions: &[ParserRegionJobSpec],
    canonical_text: &str,
) -> Result<ParserEnqueueReceipt, DbNativeParserError> {
    let mut client = Client::connect(config.database_url(), NoTls)?;
    client.batch_execute(DB_NATIVE_PARSER_SCHEMA_SQL)?;
    let mut tx = client.transaction()?;
    tx.query_one("SELECT pg_advisory_xact_lock(hashtext('slr-long-document-partition:v1'), hashtext($1))",
        &[&run.source_revision_ref])?;

    let mut queued_new_job_count = 0usize;
    let mut same_revision_reused_job_count = 0usize;
    let mut cross_revision_reused_job_count = 0usize;
    let mut checked_roots=BTreeMap::<String,(String,String)>::new();
    let bounds=crate::numeric_pnf_source_bridge::byte_boundaries(canonical_text);
    let mut source_cache=RootSourceCache::default();

    for region in regions {
        require(&region.region_ref)?;
        let text = indexed_region_text(canonical_text,&bounds,region)?;
        let product_key = parser_product_key(
            &text,
            &run.parser_family,
            &run.parser_version,
            &run.model_ref,
            &run.config_digest_ref,
        );
        let key = compilation_key(
            &run.source_revision_ref,
            &region.region_ref,
            &run.parser_family,
            &run.parser_version,
            &run.model_ref,
            &run.config_digest_ref,
        );

        if let Some(existing) = tx.query_opt(
            r#"
            SELECT status, parser_product_key, candidate_only,
                   creates_semantic_authority, applicability_promoted,
                   claim_truth_promoted
            FROM ingest.parser_job
            WHERE compilation_key=$1
            FOR UPDATE
            "#,
            &[&key],
        )? {
            let existing_product: Option<String> = existing.get(1);
            if existing_product
                .as_deref()
                .is_some_and(|value| value != product_key)
            {
                return Err(DbNativeParserError::ParserProductIdentityConflict);
            }
            if existing_product.is_none() {
                tx.execute(
                    "UPDATE ingest.parser_job
                     SET parser_product_key=$2
                     WHERE compilation_key=$1 AND parser_product_key IS NULL",
                    &[&key, &product_key],
                )?;
            }
            let status: String = existing.get(0);
            let boundary_ok = existing.get::<_, bool>(2)
                && !existing.get::<_, bool>(3)
                && !existing.get::<_, bool>(4)
                && !existing.get::<_, bool>(5);
            if !boundary_ok {
                return Err(DbNativeParserError::PromotionBoundary);
            }
            if matches!(status.as_str(), "succeeded" | "residual") {
                same_revision_reused_job_count += 1;
            } else if matches!(status.as_str(), "queued" | "leased") {
                queued_new_job_count += 1;
            }
            continue;
        }

        let reusable = tx.query_opt(
            r#"
            SELECT compilation_key, region_start_char, region_end_char,
                   status, error_ref
            FROM ingest.parser_job
            WHERE parser_product_key=$1
              AND status IN ('succeeded','residual')
              AND candidate_only
              AND NOT creates_semantic_authority
              AND NOT applicability_promoted
              AND NOT claim_truth_promoted
            ORDER BY completed_at DESC NULLS LAST, compilation_key
            LIMIT 1
            "#,
            &[&product_key],
        )?;

        if let Some(reusable) = reusable {
            let prior_key: String = reusable.get(0);
            let prior_start: i64 = reusable.get(1);
            let prior_end: i64 = reusable.get(2);
            let prior_status: String = reusable.get(3);
            let prior_error_ref: Option<String> = reusable.get(4);
            if prior_start < 0
                || prior_end <= prior_start
                || (prior_end - prior_start) as u64 != region.end_char - region.start_char
                || !matches!(prior_status.as_str(), "succeeded" | "residual")
                || (prior_status == "residual" && prior_error_ref.is_none())
            {
                return Err(DbNativeParserError::ParserProductIdentityConflict);
            }

            let payload_owner=if prior_status=="succeeded"{
                // Serialize sharing for this product across source revisions.
                tx.query_one("SELECT pg_advisory_xact_lock(hashtextextended($1,0))",&[&product_key])?;
                let root=if let Some((literal,root))=checked_roots.get(&product_key){
                    if literal.as_str()!=text{return Err(DbNativeParserError::ParserProductIdentityConflict);}
                    root.clone()
                }else{
                    let root=checked_shared_payload_root(&mut tx,&prior_key,&product_key,text,run,&mut source_cache)?;
                    checked_roots.insert(product_key.clone(),(text.to_owned(),root.clone()));root
                };
                Some(root)
            }else{None};
            tx.execute(
                r#"
                INSERT INTO ingest.parser_job (
                    compilation_key, parser_run_ref, source_revision_ref, region_ref,
                    region_start_char, region_end_char, status,
                    lease_owner, lease_expires_at, attempt_count, error_ref,
                    completed_at, candidate_only, creates_semantic_authority,
                    applicability_promoted, claim_truth_promoted,
                    parser_product_key, product_reused, reused_from_compilation_key,payload_owner_compilation_key
                ) VALUES (
                    $1,$2,$3,$4,$5,$6,$7,
                    NULL,NULL,0,$8,NOW(),TRUE,FALSE,FALSE,FALSE,$9,TRUE,$10,$11
                )
                "#,
                &[
                    &key,
                    &run.parser_run_ref,
                    &run.source_revision_ref,
                    &region.region_ref,
                    &(region.start_char as i64),
                    &(region.end_char as i64),
                    &prior_status,
                    &prior_error_ref,
                    &product_key,
                    &prior_key,
                    &payload_owner,
                ],
            )?;

            // No copied token/entity rows. The effective views translate
            // the root coordinates for the new immutable source-local job.
            // Source-specific artifacts retain their existing behaviour:
            // no claim that a root artifact is a new job's original artifact.
            cross_revision_reused_job_count += 1;
        } else {
            tx.execute(
                r#"
                INSERT INTO ingest.parser_job (
                    compilation_key, parser_run_ref, source_revision_ref, region_ref,
                    region_start_char, region_end_char, status,
                    candidate_only, creates_semantic_authority,
                    applicability_promoted, claim_truth_promoted,
                    parser_product_key, product_reused, reused_from_compilation_key
                ) VALUES (
                    $1,$2,$3,$4,$5,$6,'queued',
                    TRUE,FALSE,FALSE,FALSE,$7,FALSE,NULL
                )
                "#,
                &[
                    &key,
                    &run.parser_run_ref,
                    &run.source_revision_ref,
                    &region.region_ref,
                    &(region.start_char as i64),
                    &(region.end_char as i64),
                    &product_key,
                ],
            )?;
            queued_new_job_count += 1;
        }
    }

    // Adding source regions changes completion scope, never parser identity.
    // Reopen in the same transaction as the original content-reuse writes.
    if queued_new_job_count>0||cross_revision_reused_job_count>0{
        tx.execute("UPDATE ingest.parser_run SET status='active',completed_at=NULL
            WHERE parser_run_ref=$1 AND source_revision_ref=$2",
            &[&run.parser_run_ref,&run.source_revision_ref])?;
    }
    tx.commit()?;
    Ok(ParserEnqueueReceipt {
        semantic_region_count: regions.len(),
        queued_new_job_count,
        same_revision_reused_job_count,
        cross_revision_reused_job_count,
    })
}

pub fn claim_parser_jobs(
    config: &DatabaseConfig,
    parser_run_ref: &str,
    worker_ref: &str,
    limit: usize,
) -> Result<Vec<ClaimedParserJob>, DbNativeParserError> {
    require(parser_run_ref)?;
    require(worker_ref)?;
    if limit == 0 {
        return Ok(vec![]);
    }

    let mut client = Client::connect(config.database_url(), NoTls)?;
    client.batch_execute(DB_NATIVE_PARSER_SCHEMA_SQL)?;
    let rows = client.query(
        "WITH selected AS (
            SELECT compilation_key
            FROM ingest.parser_job
            WHERE parser_run_ref = $1
              AND (
                (status = 'queued'
                 AND (lease_expires_at IS NULL OR lease_expires_at < NOW()))
                OR (status = 'leased' AND lease_expires_at < NOW())
              )
            ORDER BY region_ref
            FOR UPDATE SKIP LOCKED
            LIMIT $3
         ),
         updated AS (
            UPDATE ingest.parser_job j
            SET status = 'leased',
                lease_owner = $2,
                lease_expires_at = NOW() + INTERVAL '15 minutes',
                attempt_count = attempt_count + 1,
                error_ref = NULL
            FROM selected
            WHERE j.compilation_key = selected.compilation_key
            RETURNING
              j.compilation_key, j.parser_run_ref, j.source_revision_ref,
              j.region_ref, j.region_start_char, j.region_end_char,
              j.attempt_count, j.lease_owner
         )
         SELECT
           u.compilation_key, u.parser_run_ref, u.source_revision_ref,
           u.region_ref, u.region_start_char, u.region_end_char,
           u.attempt_count, u.lease_owner,
           r.parser_family, r.parser_version, r.model_ref,
           r.config_digest_ref, r.config_json
         FROM updated u
         JOIN ingest.parser_run r ON r.parser_run_ref = u.parser_run_ref
         ORDER BY u.region_ref",
        &[&parser_run_ref, &worker_ref, &(limit as i64)],
    )?;

    rows.into_iter()
        .map(|row| {
            let start = row.get::<_, i64>(4);
            let end = row.get::<_, i64>(5);
            let attempts = row.get::<_, i32>(6);
            if start < 0 || end < 0 || attempts < 0 {
                return Err(DbNativeParserError::InvalidRegionSpan);
            }
            Ok(ClaimedParserJob {
                compilation_key: row.get(0),
                parser_run_ref: row.get(1),
                source_revision_ref: row.get(2),
                region_ref: row.get(3),
                start_char: start as u64,
                end_char: end as u64,
                attempt_count: attempts as u32,
                lease_owner: row.get(7),
                parser_family: row.get(8),
                parser_version: row.get(9),
                model_ref: row.get(10),
                config_digest_ref: row.get(11),
                config_json: row.get(12),
            })
        })
        .collect()
}


pub fn load_claimed_job_text(
    config: &DatabaseConfig,
    job: &ClaimedParserJob,
) -> Result<String, DbNativeParserError> {
    let (source, canonical_text) = crate::load_generic_text_source(
        config,
        &job.source_revision_ref,
    )
    .map_err(|_| DbNativeParserError::SourceRevisionMismatch)?;
    if source.source_revision_ref != job.source_revision_ref {
        return Err(DbNativeParserError::SourceRevisionMismatch);
    }
    let text_len = canonical_text.chars().count() as u64;
    if job.start_char >= job.end_char || job.end_char > text_len {
        return Err(DbNativeParserError::InvalidRegionSpan);
    }
    Ok(canonical_text
        .chars()
        .skip(job.start_char as usize)
        .take((job.end_char - job.start_char) as usize)
        .collect())
}

fn validate_tokens(
    job: &ClaimedParserJob,
    tokens: &[ParserTokenRecord],
) -> Result<(), DbNativeParserError> {
    let mut ordinals = BTreeSet::new();
    let mut previous_start = None;
    let mut previous_end = None;

    for token in tokens {
        if token.start_char >= token.end_char
            || u64::from(token.start_char) < job.start_char
            || u64::from(token.end_char) > job.end_char
        {
            return Err(DbNativeParserError::TokenOutsideRegion {
                ordinal: token.token_ordinal,
            });
        }
        if !ordinals.insert(token.token_ordinal) {
            return Err(DbNativeParserError::DuplicateTokenOrdinal(
                token.token_ordinal,
            ));
        }
        if previous_start.is_some_and(|value| token.start_char < value)
            || previous_end.is_some_and(|value| token.end_char < value)
        {
            return Err(DbNativeParserError::NonMonotonicTokens);
        }
        if let Some(morph_json) = token.morph_json.as_deref() {
            let _: Value = serde_json::from_str(morph_json)?;
        }
        previous_start = Some(token.start_char);
        previous_end = Some(token.end_char);
    }
    Ok(())
}

pub fn persist_parser_success(
    config: &DatabaseConfig,
    job: &ClaimedParserJob,
    worker_ref: &str,
    tokens: &[ParserTokenRecord],
    artifact: Option<&ParserArtifactRecord>,
) -> Result<PersistedParserOutputReceipt, DbNativeParserError> {
    persist_parser_success_with_entities(
        config,
        job,
        worker_ref,
        tokens,
        &[],
        artifact,
    )
}

pub fn persist_parser_success_with_entities(
    config: &DatabaseConfig,
    job: &ClaimedParserJob,
    worker_ref: &str,
    tokens: &[ParserTokenRecord],
    entities: &[ParserEntityRecord],
    artifact: Option<&ParserArtifactRecord>,
) -> Result<PersistedParserOutputReceipt, DbNativeParserError> {
    let mut writer = DbNativeParserWriter::connect(config)?;
    writer.persist_success_with_entities(job, worker_ref, tokens, entities, artifact)
}

/// Extract optional original TAG observations from the existing immutable
/// parser artifact. The normalized token rows and wire coordinates must
/// agree before any TAG is retained. This deliberately accepts no POS
/// fallback, inferred tag, or tag-only packet detached from the parse.
fn original_artifact_tags(
    artifact: Option<&Value>,
    region_start: u64,
    tokens: &[ParserTokenRecord],
) -> Result<Vec<Option<String>>, DbNativeParserError> {
    let missing=||vec![None;tokens.len()];
    let Some(rows)=artifact.and_then(|a|a.get("tokens")).and_then(Value::as_array)
        else{return Ok(missing())};
    if !rows.iter().any(|r|r.get("tag").is_some_and(|v|!v.is_null())){
        return Ok(missing());
    }
    let mut indexed=BTreeMap::new();
    for r in rows {
        let ordinal=r.get("token_ordinal").and_then(Value::as_u64)
            .ok_or(DbNativeParserError::ArtifactTagMismatch)?;
        if indexed.insert(ordinal,r).is_some(){return Err(DbNativeParserError::ArtifactTagMismatch);}
    }
    if indexed.len()!=tokens.len(){return Err(DbNativeParserError::ArtifactTagMismatch);}
    tokens.iter().map(|t|{
        let r=indexed.get(&u64::from(t.token_ordinal))
            .ok_or(DbNativeParserError::ArtifactTagMismatch)?;
        let coordinate=|k:&str|r.get(k).and_then(Value::as_u64).and_then(|v|region_start.checked_add(v));
        let head=match r.get("head_ordinal"){
            Some(Value::Null)=>None,
            Some(v)=>Some(v.as_u64().ok_or(DbNativeParserError::ArtifactTagMismatch)?),
            None=>return Err(DbNativeParserError::ArtifactTagMismatch),
        };
        let morphology=t.morph_json.as_deref().map(serde_json::from_str::<Value>).transpose()?;
        if coordinate("start_char")!=Some(u64::from(t.start_char))
            || coordinate("end_char")!=Some(u64::from(t.end_char))
            || r.get("surface").and_then(Value::as_str)!=Some(t.surface.as_str())
            || r.get("lemma").and_then(Value::as_str)!=Some(t.lemma.as_str())
            || r.get("pos").and_then(Value::as_str)!=Some(t.pos.as_str())
            || r.get("dependency_ref").and_then(Value::as_str)!=Some(t.dependency_ref.as_str())
            || head!=t.head_ordinal.map(u64::from)
            || r.get("morph").filter(|v|!v.is_null())!=morphology.as_ref(){
            return Err(DbNativeParserError::ArtifactTagMismatch);
        }
        match r.get("tag"){
            None|Some(Value::Null)=>Ok(None),
            Some(Value::String(tag)) if tag.is_empty()=>Ok(None),
            Some(Value::String(tag)) if !tag.trim().is_empty()=>Ok(Some(tag.clone())),
            _=>Err(DbNativeParserError::ArtifactTagMismatch),
        }
    }).collect()
}

fn persist_parser_success_with_entities_on_client(
    client: &mut Client,
    job: &ClaimedParserJob,
    worker_ref: &str,
    tokens: &[ParserTokenRecord],
    entities: &[ParserEntityRecord],
    artifact: Option<&ParserArtifactRecord>,
) -> Result<PersistedParserOutputReceipt, DbNativeParserError> {
    validate_tokens(job, tokens)?;
    let mut entity_ordinals = BTreeSet::new();
    for entity in entities {
        if entity.start_char >= entity.end_char
            || u64::from(entity.start_char) < job.start_char
            || u64::from(entity.end_char) > job.end_char
            || entity.surface.trim().is_empty()
            || entity.label_ref.trim().is_empty()
        {
            return Err(DbNativeParserError::TokenOutsideRegion {
                ordinal: entity.entity_ordinal,
            });
        }
        if !entity_ordinals.insert(entity.entity_ordinal) {
            return Err(DbNativeParserError::DuplicateTokenOrdinal(
                entity.entity_ordinal,
            ));
        }
    }
    let mut original_artifact=None;
    if let Some(artifact) = artifact {
        require(&artifact.format_ref)?;
        require(&artifact.content_digest_ref)?;
        if let Some(json) = artifact.artifact_json.as_deref() {
            let parsed: Value = serde_json::from_str(json)?;
            // Only the existing normalized wire artifact format owns TAG.
            if artifact.format_ref=="application/vnd.sensiblaw.spacy-region+json" {
                original_artifact=Some(parsed);
            }
            if sha256_content_ref(json.as_bytes()) != artifact.content_digest_ref {
                return Err(DbNativeParserError::ArtifactDigestMismatch);
            }
        }
        if artifact.artifact_json.is_none() && artifact.object_locator.is_none() {
            return Err(DbNativeParserError::EmptyCoordinate);
        }
    }

    let original_tags=original_artifact_tags(original_artifact.as_ref(),job.start_char,tokens)?;
    let mut tx = client.transaction()?;


    let owned = tx.query_opt(
        "SELECT source_revision_ref, region_ref, region_start_char, region_end_char
         FROM ingest.parser_job
         WHERE compilation_key = $1
           AND status = 'leased'
           AND lease_owner = $2
           AND lease_expires_at >= NOW()
         FOR UPDATE",
        &[&job.compilation_key, &worker_ref],
    )?;
    let Some(owned) = owned else {
        return Err(DbNativeParserError::LeaseLost(job.compilation_key.clone()));
    };
    let stored_revision: String = owned.get(0);
    let stored_region: String = owned.get(1);
    if stored_revision != job.source_revision_ref || stored_region != job.region_ref {
        return Err(DbNativeParserError::SourceRevisionMismatch);
    }

    let morph_json=tokens.iter().map(|token|token.morph_json.as_deref().map(canonical_json_text).transpose())
        .collect::<Result<Vec<_>,_>>()?;
    let annotation_symbols=if crate::parser_annotation_storage::installed(&mut tx)?{
        Some(crate::parser_annotation_storage::AnnotationSymbols::prepare(&mut tx,tokens,entities,&morph_json,&original_tags)?)
    }else{None};

    tx.execute(
        "DELETE FROM ingest.parser_token WHERE compilation_key = $1",
        &[&job.compilation_key],
    )?;
    if !tokens.is_empty() {
        let token_ordinals = tokens
            .iter()
            .map(|token| token.token_ordinal as i32)
            .collect::<Vec<_>>();
        let starts = tokens
            .iter()
            .map(|token| token.start_char as i64)
            .collect::<Vec<_>>();
        let ends = tokens
            .iter()
            .map(|token| token.end_char as i64)
            .collect::<Vec<_>>();
        let surfaces = tokens
            .iter()
            .map(|token| token.surface.clone())
            .collect::<Vec<_>>();
        let lemmas = tokens
            .iter()
            .map(|token| token.lemma.clone())
            .collect::<Vec<_>>();
        let pos = tokens
            .iter()
            .map(|token| token.pos.clone())
            .collect::<Vec<_>>();
        let head_ordinals = tokens
            .iter()
            .map(|token| token.head_ordinal.map(|ordinal| ordinal as i32))
            .collect::<Vec<_>>();
        let dependencies = tokens
            .iter()
            .map(|token| token.dependency_ref.clone())
            .collect::<Vec<_>>();

        if let Some(symbols)=&annotation_symbols{
            let s=symbols.column(1,surfaces.iter().map(|v|Some(v.as_str())))?;
            let l=symbols.column(2,lemmas.iter().map(|v|Some(v.as_str())))?;
            let p=symbols.column(3,pos.iter().map(|v|Some(v.as_str())))?;
            let m=symbols.morph_column(&morph_json)?;
            let d=symbols.column(5,dependencies.iter().map(|v|Some(v.as_str())))?;
            let g=symbols.column(4,original_tags.iter().map(Option::as_deref))?;
            tx.execute("INSERT INTO ingest.parser_token(compilation_key,token_ordinal,start_char,end_char,
                surface,lemma,pos,morph_json,head_ordinal,dependency_ref,original_tag,
                surface_symbol_id,lemma_symbol_id,pos_symbol_id,morph_json_symbol_id,dependency_symbol_id,original_tag_symbol_id)
                SELECT $1,u.* FROM unnest($2::int[],$3::bigint[],$4::bigint[],
                $5::text[],$6::text[],$7::text[],$8::text[],$9::int[],$10::text[],$11::text[],
                $12::bigint[],$13::bigint[],$14::bigint[],$15::bigint[],$16::bigint[],$17::bigint[]) u",
                &[&job.compilation_key,&token_ordinals,&starts,&ends,&s.residual,&l.residual,&p.residual,&m.residual,
                  &head_ordinals,&d.residual,&g.residual,&s.symbol,&l.symbol,&p.symbol,&m.symbol,&d.symbol,&g.symbol])?;
        }else{
        tx.execute(
            r#"
            INSERT INTO ingest.parser_token (
              compilation_key, token_ordinal, start_char, end_char,
              surface, lemma, pos, morph_json, head_ordinal, dependency_ref, original_tag
            )
            SELECT $1, token_ordinal, start_char, end_char,
                   surface, lemma, pos, morph_json, head_ordinal, dependency_ref, original_tag
            FROM UNNEST(
              $2::INTEGER[], $3::BIGINT[], $4::BIGINT[],
              $5::TEXT[], $6::TEXT[], $7::TEXT[], $8::TEXT[],
              $9::INTEGER[], $10::TEXT[], $11::TEXT[]
            ) AS u(
              token_ordinal, start_char, end_char,
              surface, lemma, pos, morph_json, head_ordinal, dependency_ref, original_tag
            )
            "#,
            &[
                &job.compilation_key,
                &token_ordinals,
                &starts,
                &ends,
                &surfaces,
                &lemmas,
                &pos,
                &morph_json,
                &head_ordinals,
                &dependencies,
                &original_tags,
            ],
        )?;
        }
    }

    tx.execute(
        "DELETE FROM ingest.parser_entity WHERE compilation_key = $1",
        &[&job.compilation_key],
    )?;
    if !entities.is_empty() {
        let entity_ordinals = entities
            .iter()
            .map(|entity| entity.entity_ordinal as i32)
            .collect::<Vec<_>>();
        let starts = entities
            .iter()
            .map(|entity| entity.start_char as i64)
            .collect::<Vec<_>>();
        let ends = entities
            .iter()
            .map(|entity| entity.end_char as i64)
            .collect::<Vec<_>>();
        let surfaces = entities
            .iter()
            .map(|entity| entity.surface.clone())
            .collect::<Vec<_>>();
        let labels = entities
            .iter()
            .map(|entity| entity.label_ref.clone())
            .collect::<Vec<_>>();

        if let Some(symbols)=&annotation_symbols{
            let s=symbols.column(1,surfaces.iter().map(|v|Some(v.as_str())))?;
            let l=symbols.column(8,labels.iter().map(|v|Some(v.as_str())))?;
            tx.execute("INSERT INTO ingest.parser_entity(compilation_key,entity_ordinal,start_char,end_char,
                surface,label_ref,surface_symbol_id,label_symbol_id)
                SELECT $1,u.* FROM unnest($2::int[],$3::bigint[],$4::bigint[],$5::text[],$6::text[],$7::bigint[],$8::bigint[]) u",
                &[&job.compilation_key,&entity_ordinals,&starts,&ends,&s.residual,&l.residual,&s.symbol,&l.symbol])?;
        }else{
        tx.execute(
            r#"
            INSERT INTO ingest.parser_entity (
              compilation_key, entity_ordinal, start_char, end_char,
              surface, label_ref
            )
            SELECT $1, entity_ordinal, start_char, end_char, surface, label_ref
            FROM UNNEST(
              $2::INTEGER[], $3::BIGINT[], $4::BIGINT[], $5::TEXT[], $6::TEXT[]
            ) AS u(entity_ordinal, start_char, end_char, surface, label_ref)
            "#,
            &[
                &job.compilation_key,
                &entity_ordinals,
                &starts,
                &ends,
                &surfaces,
                &labels,
            ],
        )?;
        }
    }

    if annotation_symbols.is_some(){
        // Read the same effective relation that downstream PNF uses, and
        // compare every original annotation before job success is committed.
        let rows=tx.query("SELECT token_ordinal,start_char,end_char,surface,lemma,pos,morph_json,
            head_ordinal,dependency_ref,original_tag FROM ingest.parser_token_effective
            WHERE compilation_key=$1 ORDER BY token_ordinal",&[&job.compilation_key])?;
        let mut ordered=tokens.iter().enumerate().collect::<Vec<_>>();ordered.sort_by_key(|(_,t)|t.token_ordinal);
        if rows.len()!=ordered.len(){return Err(DbNativeParserError::AnnotationCodec("token inverse count".into()));}
        for (r,(i,t)) in rows.iter().zip(ordered){
            if r.get::<_,i32>(0)!=t.token_ordinal as i32||r.get::<_,i64>(1)!=t.start_char as i64
                ||r.get::<_,i64>(2)!=t.end_char as i64||r.get::<_,Option<String>>(3).as_deref()!=Some(t.surface.as_str())
                ||r.get::<_,Option<String>>(4).as_deref()!=Some(t.lemma.as_str())||r.get::<_,Option<String>>(5).as_deref()!=Some(t.pos.as_str())
                ||r.get::<_,Option<String>>(6)!=morph_json[i]||r.get::<_,Option<i32>>(7)!=t.head_ordinal.map(|v|v as i32)
                ||r.get::<_,Option<String>>(8).as_deref()!=Some(t.dependency_ref.as_str())||r.get::<_,Option<String>>(9)!=original_tags[i]{
                return Err(DbNativeParserError::AnnotationCodec("token inverse mismatch".into()));
            }
        }
        let rows=tx.query("SELECT entity_ordinal,start_char,end_char,surface,label_ref FROM ingest.parser_entity_effective
            WHERE compilation_key=$1 ORDER BY entity_ordinal",&[&job.compilation_key])?;
        let mut ordered=entities.iter().collect::<Vec<_>>();ordered.sort_by_key(|e|e.entity_ordinal);
        if rows.len()!=ordered.len(){return Err(DbNativeParserError::AnnotationCodec("entity inverse count".into()));}
        for (r,e) in rows.iter().zip(ordered){
            if r.get::<_,i32>(0)!=e.entity_ordinal as i32||r.get::<_,i64>(1)!=e.start_char as i64
                ||r.get::<_,i64>(2)!=e.end_char as i64||r.get::<_,Option<String>>(3).as_deref()!=Some(e.surface.as_str())
                ||r.get::<_,Option<String>>(4).as_deref()!=Some(e.label_ref.as_str()){
                return Err(DbNativeParserError::AnnotationCodec("entity inverse mismatch".into()));
            }
        }
    }

    tx.execute(
        "DELETE FROM ingest.parser_artifact WHERE compilation_key = $1",
        &[&job.compilation_key],
    )?;
    if let Some(artifact) = artifact {
        let artifact_json = artifact.artifact_json.clone();
        tx.execute(
            "INSERT INTO ingest.parser_artifact (
                compilation_key, format_ref, content_digest_ref,
                artifact_json, object_locator,
                candidate_only, creates_semantic_authority, claim_truth_promoted
             ) VALUES ($1,$2,$3,$4,$5,TRUE,FALSE,FALSE)",
            &[
                &job.compilation_key,
                &artifact.format_ref,
                &artifact.content_digest_ref,
                &artifact_json,
                &artifact.object_locator,
            ],
        )?;
    }

    let changed = tx.execute(
        "UPDATE ingest.parser_job
         SET status = 'succeeded',
             lease_owner = NULL,
             lease_expires_at = NULL,
             completed_at = NOW(),
             error_ref = NULL,
             candidate_only = TRUE,
             creates_semantic_authority = FALSE,
             applicability_promoted = FALSE,
             claim_truth_promoted = FALSE
         WHERE compilation_key = $1
           AND status = 'leased'
           AND lease_owner = $2",
        &[&job.compilation_key, &worker_ref],
    )?;
    if changed != 1 {
        return Err(DbNativeParserError::LeaseLost(job.compilation_key.clone()));
    }
    tx.commit()?;

    Ok(PersistedParserOutputReceipt {
        compilation_key: job.compilation_key.clone(),
        region_ref: job.region_ref.clone(),
        token_count: tokens.len(),
        parser_artifact_persisted: artifact.is_some(),
        candidate_only: true,
        creates_semantic_authority: false,
        applicability_promoted: false,
        claim_truth_promoted: false,
    })
}

pub fn defer_parser_job_retry(
    config: &DatabaseConfig,
    job: &ClaimedParserJob,
    worker_ref: &str,
    error_ref: &str,
) -> Result<(), DbNativeParserError> {
    require(error_ref)?;
    let mut client = Client::connect(config.database_url(), NoTls)?;
    client.batch_execute(DB_NATIVE_PARSER_SCHEMA_SQL)?;
    let changed = client.execute(
        "UPDATE ingest.parser_job
         SET status = 'queued',
             lease_owner = NULL,
             lease_expires_at = NOW() + INTERVAL '5 minutes',
             error_ref = $3,
             completed_at = NULL,
             candidate_only = TRUE,
             creates_semantic_authority = FALSE,
             applicability_promoted = FALSE,
             claim_truth_promoted = FALSE
         WHERE compilation_key = $1
           AND status = 'leased'
           AND lease_owner = $2",
        &[&job.compilation_key, &worker_ref, &error_ref],
    )?;
    if changed != 1 {
        return Err(DbNativeParserError::LeaseLost(job.compilation_key.clone()));
    }
    Ok(())
}

pub fn renew_parser_job_lease(
    config: &DatabaseConfig,
    job: &ClaimedParserJob,
    worker_ref: &str,
) -> Result<(), DbNativeParserError> {
    let mut client = Client::connect(config.database_url(), NoTls)?;
    client.batch_execute(DB_NATIVE_PARSER_SCHEMA_SQL)?;
    let changed = client.execute(
        "UPDATE ingest.parser_job
         SET lease_expires_at = NOW() + INTERVAL '15 minutes'
         WHERE compilation_key = $1
           AND status = 'leased'
           AND lease_owner = $2
           AND lease_expires_at >= NOW()",
        &[&job.compilation_key, &worker_ref],
    )?;
    if changed != 1 {
        return Err(DbNativeParserError::LeaseLost(job.compilation_key.clone()));
    }
    Ok(())
}

pub fn persist_parser_residual(
    config: &DatabaseConfig,
    job: &ClaimedParserJob,
    worker_ref: &str,
    error_ref: &str,
) -> Result<(), DbNativeParserError> {
    require(error_ref)?;
    let mut client = Client::connect(config.database_url(), NoTls)?;
    client.batch_execute(DB_NATIVE_PARSER_SCHEMA_SQL)?;
    let changed = client.execute(
        "UPDATE ingest.parser_job
         SET status = 'residual',
             lease_owner = NULL,
             lease_expires_at = NULL,
             completed_at = NOW(),
             error_ref = $3,
             candidate_only = TRUE,
             creates_semantic_authority = FALSE,
             applicability_promoted = FALSE,
             claim_truth_promoted = FALSE
         WHERE compilation_key = $1
           AND status = 'leased'
           AND lease_owner = $2",
        &[&job.compilation_key, &worker_ref, &error_ref],
    )?;
    if changed != 1 {
        return Err(DbNativeParserError::LeaseLost(job.compilation_key.clone()));
    }
    Ok(())
}

pub fn parser_run_state(
    config: &DatabaseConfig,
    parser_run_ref: &str,
) -> Result<ParserRunState, DbNativeParserError> {
    let mut client = Client::connect(config.database_url(), NoTls)?;
    let mut tx=client.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead).read_only(true).start()?;
    if tx.query_opt("SELECT 1 FROM ingest.parser_run WHERE parser_run_ref=$1",&[&parser_run_ref])?.is_none(){
        return Err(DbNativeParserError::MissingJob(parser_run_ref.to_owned()));
    }
    let rows = tx.query(
        "SELECT status, COUNT(*)::BIGINT
         FROM ingest.parser_job
         WHERE parser_run_ref = $1
         GROUP BY status",
        &[&parser_run_ref],
    )?;
    let counts = rows
        .into_iter()
        .map(|row| (row.get::<_, String>(0), row.get::<_, i64>(1) as usize))
        .collect::<BTreeMap<_, _>>();
    let queued = *counts.get("queued").unwrap_or(&0);
    let leased = *counts.get("leased").unwrap_or(&0);
    let succeeded = *counts.get("succeeded").unwrap_or(&0);
    let residual = *counts.get("residual").unwrap_or(&0);
    tx.rollback()?;
    Ok(ParserRunState {
        parser_run_ref: parser_run_ref.to_owned(),
        queued,
        leased,
        succeeded,
        residual,
        unattempted_semantic_regions: queued + leased,
        complete: queued == 0 && leased == 0,
    })
}

pub fn complete_parser_run(
    config: &DatabaseConfig,
    parser_run_ref: &str,
) -> Result<ParserRunState, DbNativeParserError> {
    let mut client = Client::connect(config.database_url(), NoTls)?;
    client.batch_execute(DB_NATIVE_PARSER_SCHEMA_SQL)?;
    let mut tx=client.transaction()?;
    let revision:String=tx.query_opt("SELECT source_revision_ref FROM ingest.parser_run WHERE parser_run_ref=$1",&[&parser_run_ref])?
        .ok_or_else(||DbNativeParserError::MissingJob(parser_run_ref.to_owned()))?.get(0);
    // Share the source partition lock with both enqueue paths and additive
    // repair. Completion is checked inside that transaction, not before it.
    tx.query_one("SELECT pg_advisory_xact_lock(hashtext('slr-long-document-partition:v1'),hashtext($1))",&[&revision])?;
    let rows=tx.query("SELECT status,count(*)::bigint FROM ingest.parser_job WHERE parser_run_ref=$1 GROUP BY status",&[&parser_run_ref])?;
    let counts=rows.into_iter().map(|row|(row.get::<_,String>(0),row.get::<_,i64>(1) as usize)).collect::<BTreeMap<_,_>>();
    let queued=*counts.get("queued").unwrap_or(&0);
    let leased=*counts.get("leased").unwrap_or(&0);
    let succeeded=*counts.get("succeeded").unwrap_or(&0);
    let residual=*counts.get("residual").unwrap_or(&0);
    if queued!=0||leased!=0{return Err(DbNativeParserError::RunStillActive);}
    tx.execute("UPDATE ingest.parser_run SET status='complete',completed_at=NOW()
        WHERE parser_run_ref=$1 AND source_revision_ref=$2 AND (status<>'complete' OR completed_at IS NULL)",
        &[&parser_run_ref,&revision])?;
    tx.commit()?;
    Ok(ParserRunState{parser_run_ref:parser_run_ref.to_owned(),queued,leased,succeeded,residual,
        unattempted_semantic_regions:0,complete:true})
}

impl DbNativeParserSnapshot {
    pub fn load(
        config: &DatabaseConfig,
        parser_run_ref: &str,
    ) -> Result<Self, DbNativeParserError> {
        let mut client = Client::connect(config.database_url(), NoTls)?;
        client.batch_execute(DB_NATIVE_PARSER_SCHEMA_SQL)?;
        Self::load_on_client(&mut client,parser_run_ref)
    }

    pub(crate) fn load_on_client(
        client:&mut impl GenericClient, parser_run_ref:&str,
    )->Result<Self,DbNativeParserError>{
        let run = client
            .query_opt(
                "SELECT source_revision_ref, candidate_only,
                        creates_semantic_authority, applicability_promoted,
                        claim_truth_promoted
                 FROM ingest.parser_run
                 WHERE parser_run_ref = $1",
                &[&parser_run_ref],
            )?
            .ok_or_else(|| DbNativeParserError::MissingJob(parser_run_ref.to_owned()))?;
        let source_revision_ref: String = run.get(0);
        let candidate_only: bool = run.get(1);
        let authority: bool = run.get(2);
        let applicability: bool = run.get(3);
        let truth: bool = run.get(4);
        if !candidate_only || authority || applicability || truth {
            return Err(DbNativeParserError::PromotionBoundary);
        }

        let succeeded_jobs = client.query(
            "SELECT region_ref, compilation_key
             FROM ingest.parser_job
             WHERE parser_run_ref = $1
               AND status = 'succeeded'
               AND candidate_only = TRUE
               AND creates_semantic_authority = FALSE
               AND applicability_promoted = FALSE
               AND claim_truth_promoted = FALSE
             ORDER BY region_ref",
            &[&parser_run_ref],
        )?;

        // Read the effective shared-payload chart in one set-wise query.
        // Initialise every succeeded region, including zero-token jobs.
        let mut by_region = BTreeMap::new();
        let mut keys = BTreeMap::new();
        for job in succeeded_jobs {
            let region_ref: String = job.get(0);
            let key: String = job.get(1);
            if keys.insert(key,region_ref.clone()).is_some()
                || by_region.insert(region_ref,Vec::new()).is_some() {
                return Err(DbNativeParserError::InvalidRegionSpan);
            }
        }
        let compilation_keys=keys.keys().cloned().collect::<Vec<_>>();
        if !compilation_keys.is_empty() {
            let token_rows = client.query(
                "SELECT compilation_key, token_ordinal, start_char, end_char,
                        surface, lemma, pos, dependency_ref
                 FROM ingest.parser_token_effective
                 WHERE compilation_key=ANY($1)
                 ORDER BY compilation_key, token_ordinal",
                &[&compilation_keys],
            )?;
            for row in token_rows {
                let key:String=row.get(0);
                let region=keys.get(&key).ok_or(DbNativeParserError::InvalidRegionSpan)?;
                let ordinal:i32=row.get(1);
                let start:i64=row.get(2);
                let end:i64=row.get(3);
                let tokens=by_region.get_mut(region).ok_or(DbNativeParserError::InvalidRegionSpan)?;
                if ordinal<0 || start<0 || end<0
                    || start>i64::from(u32::MAX) || end>i64::from(u32::MAX)
                    || tokens.last().is_some_and(|t:&PersistedParserToken| t.ordinal>=ordinal as u32) {
                    return Err(DbNativeParserError::InvalidRegionSpan);
                }
                tokens.push(PersistedParserToken {
                    ordinal:ordinal as u32,start_char:start as u32,end_char:end as u32,
                    surface:row.get(4),lemma:row.get(5),pos:row.get(6),dependency_ref:row.get(7),
                });
            }
        }

        let residual_rows = client.query(
            "SELECT region_ref, error_ref
             FROM ingest.parser_job
             WHERE parser_run_ref = $1
               AND status = 'residual'
               AND candidate_only = TRUE
               AND creates_semantic_authority = FALSE
               AND applicability_promoted = FALSE
               AND claim_truth_promoted = FALSE
             ORDER BY region_ref",
            &[&parser_run_ref],
        )?;
        let residual_by_region = residual_rows
            .into_iter()
            .map(|row| {
                let region_ref: String = row.get(0);
                let error_ref: Option<String> = row.get(1);
                (
                    region_ref,
                    error_ref.unwrap_or_else(|| "parser-residual:unspecified".into()),
                )
            })
            .collect::<BTreeMap<_, _>>();

        Ok(Self {
            parser_run_ref: parser_run_ref.to_owned(),
            source_revision_ref,
            by_region,
            residual_by_region,
        })
    }

    #[must_use]
    pub fn parser_run_ref(&self) -> &str {
        &self.parser_run_ref
    }

    #[must_use]
    pub fn source_revision_ref(&self) -> &str {
        &self.source_revision_ref
    }

    #[must_use]
    pub fn compiled_region_count(&self) -> usize {
        self.by_region.len()
    }

    #[must_use]
    pub fn residual_region_count(&self) -> usize {
        self.residual_by_region.len()
    }
}

impl CandidatePnfProducer for DbNativeParserSnapshot {
    fn produce(&self, source: &ExactSourceSpan) -> Result<CandidatePnfBatch, CandidatePnfError> {
        if source.start_char >= source.end_char {
            return Err(CandidatePnfError::InvalidExactSpan);
        }
        if let Some(error_ref) = self.residual_by_region.get(&source.span_ref) {
            return Err(CandidatePnfError::PersistedParserResidual {
                span_ref: source.span_ref.clone(),
                error_ref: error_ref.clone(),
            });
        }
        let tokens = self
            .by_region
            .get(&source.span_ref)
            .ok_or_else(|| CandidatePnfError::MissingPersistedParserRegion(source.span_ref.clone()))?;

        let candidates = tokens
            .iter()
            .filter(|token| token.start_char < source.end_char && token.end_char > source.start_char)
            .map(|token| CandidatePnfFactor {
                candidate_ref: format!(
                    "candidate-pnf-db:{}:{}:{}:{}:{}",
                    self.parser_run_ref,
                    source.span_ref,
                    token.ordinal,
                    token.start_char,
                    token.end_char
                ),
                role: role_for(&token.pos, &token.dependency_ref),
                source_start_char: token.start_char,
                source_end_char: token.end_char,
                surface: token.surface.clone(),
                lemma: token.lemma.clone(),
                dependency_ref: token.dependency_ref.clone(),
                candidate_only: true,
            })
            .collect();

        Ok(CandidatePnfBatch {
            exact_span_ref: source.span_ref.clone(),
            candidates,
            proposition_support_paid: false,
            applicability_paid: false,
            claim_truth_paid: false,
        })
    }
}

/// Exact, read-only evidence for a persisted parser region. This is not a
/// reviewed PNF, a semantic equivalence certificate, or a formal proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParserEvidenceRegion {
    parser_run_ref: String,
    source_revision_ref: String,
    region_ref: String,
    compilation_key: String,
    start_char: u32,
    end_char: u32,
    parser_product_key: Option<String>,
    parser_family: String,
    parser_version: String,
    model_ref: String,
    config_digest_ref: String,
    tokens: Vec<ParserTokenRecord>,
    entities: Vec<ParserEntityRecord>,
    artifact: Option<ParserArtifactRecord>,
    candidate_only: bool,
}

impl ParserEvidenceRegion {
    #[must_use]
    pub fn parser_run_ref(&self) -> &str { &self.parser_run_ref }
    #[must_use]
    pub fn source_revision_ref(&self) -> &str { &self.source_revision_ref }
    #[must_use]
    pub fn region_ref(&self) -> &str { &self.region_ref }
    #[must_use]
    pub fn compilation_key(&self) -> &str { &self.compilation_key }
    #[must_use]
    pub fn span(&self) -> (u32, u32) { (self.start_char, self.end_char) }
    #[must_use]
    pub fn matches_source_literal(&self, literal: &str) -> bool {
        let expected = parser_product_key(
            literal, &self.parser_family, &self.parser_version,
            &self.model_ref, &self.config_digest_ref,
        );
        self.parser_product_key.as_deref() == Some(expected.as_str())
    }
    /// Exact non-whitespace source coverage by the stored tokens, with token
    /// surfaces/head ordinals and named-entity spans checked against source.
    /// This is syntax integrity only, not semantic validity.
    #[must_use]
    pub fn matches_observation_coverage(&self, literal: &str) -> bool {
        if self.start_char >= self.end_char { return false; }
        let chars = literal.chars().collect::<Vec<_>>();
        let expected_len = (self.end_char - self.start_char) as usize;
        if chars.len() != expected_len { return false; }
        let mut covered = vec![false; expected_len];
        let ordinals = self.tokens.iter()
            .map(|token| token.token_ordinal)
            .collect::<BTreeSet<_>>();
        if ordinals.len() != self.tokens.len() { return false; }
        for token in &self.tokens {
            if token.start_char < self.start_char || token.end_char > self.end_char
                || token.start_char >= token.end_char
                || token.head_ordinal.is_some_and(|h| !ordinals.contains(&h))
            { return false; }
            let a = (token.start_char - self.start_char) as usize;
            let b = (token.end_char - self.start_char) as usize;
            if chars[a..b].iter().collect::<String>() != token.surface { return false; }
            for idx in a..b {
                if covered[idx] { return false; }
                covered[idx] = true;
            }
        }
        for entity in &self.entities {
            if entity.start_char < self.start_char || entity.end_char > self.end_char
                || entity.start_char >= entity.end_char
            { return false; }
            let a = (entity.start_char - self.start_char) as usize;
            let b = (entity.end_char - self.start_char) as usize;
            if chars[a..b].iter().collect::<String>() != entity.surface { return false; }
        }
        chars.iter().enumerate().all(|(i, ch)| ch.is_whitespace() || covered[i])
    }
    #[must_use]
    pub fn tokens(&self) -> &[ParserTokenRecord] { &self.tokens }
    #[must_use]
    pub fn entities(&self) -> &[ParserEntityRecord] { &self.entities }
    #[must_use]
    pub fn artifact(&self) -> Option<&ParserArtifactRecord> { self.artifact.as_ref() }
    #[must_use]
    pub fn candidate_only(&self) -> bool { self.candidate_only }
}

/// Reopen the *original* parser observations, including morphology, dependency
/// heads and entity annotations, which the coarse CandidatePnfFactor intentionally
/// does not duplicate. The join fixes run, source revision, region and completed
/// compilation identity; incomplete/residual regions fail closed.
///
/// A caller must separately establish the connection between a candidate PNF
/// batch and these exact source/run coordinates before using any observation.
pub fn load_parser_evidence_region(
    config: &DatabaseConfig,
    parser_run_ref: &str,
    region_ref: &str,
) -> Result<ParserEvidenceRegion, DbNativeParserError> {
    let mut client = Client::connect(config.database_url(), NoTls)?;
    let mut tx=client.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let evidence=load_parser_evidence_region_on_client(&mut tx,parser_run_ref,region_ref)?;
    tx.commit()?;
    Ok(evidence)
}

pub(crate) fn load_parser_evidence_region_on_client(
    client:&mut impl GenericClient, parser_run_ref:&str,region_ref:&str,
)->Result<ParserEvidenceRegion,DbNativeParserError>{
    if parser_run_ref.trim().is_empty() || region_ref.trim().is_empty() {
        return Err(DbNativeParserError::EmptyCoordinate);
    }
    let job = client.query_opt(
        "SELECT j.compilation_key, j.source_revision_ref,
                j.region_start_char, j.region_end_char, j.parser_product_key,
                r.parser_family, r.parser_version, r.model_ref, r.config_digest_ref
         FROM ingest.parser_job j
         JOIN ingest.parser_run r ON r.parser_run_ref = j.parser_run_ref
         WHERE j.parser_run_ref = $1 AND j.region_ref = $2
           AND j.source_revision_ref = r.source_revision_ref
           AND j.status = 'succeeded'
           AND j.candidate_only = TRUE
           AND j.creates_semantic_authority = FALSE
           AND j.applicability_promoted = FALSE
           AND j.claim_truth_promoted = FALSE
           AND r.candidate_only = TRUE
           AND r.creates_semantic_authority = FALSE
           AND r.applicability_promoted = FALSE
           AND r.claim_truth_promoted = FALSE",
        &[&parser_run_ref, &region_ref],
    )?.ok_or_else(|| DbNativeParserError::MissingJob(
        format!("{parser_run_ref}:{region_ref}:succeeded-candidate-only")
    ))?;
    let compilation_key: String = job.get(0);
    let source_revision_ref: String = job.get(1);
    let region_start: i64 = job.get(2);
    let region_end: i64 = job.get(3);
    let product_key: Option<String> = job.get(4);
    let parser_family: String = job.get(5);
    let parser_version: String = job.get(6);
    let model_ref: String = job.get(7);
    let config_digest_ref: String = job.get(8);
    if region_start < 0 || region_end <= region_start
        || region_start > u32::MAX as i64 || region_end > u32::MAX as i64
    { return Err(DbNativeParserError::InvalidRegionSpan); }
    let (token_relation,entity_relation)=parser_observation_relations(client)?;
    let token_sql=format!("SELECT token_ordinal, start_char, end_char, surface, lemma, pos,
                morph_json, head_ordinal, dependency_ref
         FROM {token_relation} WHERE compilation_key = $1 ORDER BY token_ordinal");
    let token_rows = client.query(
        &token_sql,
        &[&compilation_key],
    )?;
    let mut tokens = Vec::with_capacity(token_rows.len());
    for row in token_rows {
        let ordinal: i32 = row.get(0);
        let start: i64 = row.get(1);
        let end: i64 = row.get(2);
        let head: Option<i32> = row.get(7);
        if ordinal < 0 || start < 0 || end <= start
            || start > u32::MAX as i64 || end > u32::MAX as i64
            || head.is_some_and(|h| h < 0)
        {
            return Err(DbNativeParserError::InvalidRegionSpan);
        }
        tokens.push(ParserTokenRecord {
            token_ordinal: ordinal as u32,
            start_char: start as u32,
            end_char: end as u32,
            surface: row.get(3),
            lemma: row.get(4),
            pos: row.get(5),
            morph_json: row.get(6),
            head_ordinal: head.map(|h| h as u32),
            dependency_ref: row.get(8),
        });
    }
    let entity_sql=format!("SELECT entity_ordinal, start_char, end_char, surface, label_ref
         FROM {entity_relation} WHERE compilation_key = $1 ORDER BY entity_ordinal");
    let entity_rows = client.query(
        &entity_sql,
        &[&compilation_key],
    )?;
    let mut entities = Vec::with_capacity(entity_rows.len());
    for row in entity_rows {
        let ordinal: i32 = row.get(0);
        let start: i64 = row.get(1);
        let end: i64 = row.get(2);
        if ordinal < 0 || start < 0 || end <= start
            || start > u32::MAX as i64 || end > u32::MAX as i64
        {
            return Err(DbNativeParserError::InvalidRegionSpan);
        }
        entities.push(ParserEntityRecord {
            entity_ordinal: ordinal as u32,
            start_char: start as u32,
            end_char: end as u32,
            surface: row.get(3),
            label_ref: row.get(4),
        });
    }
    let artifact = client.query_opt(
        "SELECT format_ref, content_digest_ref, artifact_json, object_locator
         FROM ingest.parser_artifact WHERE compilation_key = $1
           AND candidate_only = TRUE
           AND creates_semantic_authority = FALSE
           AND claim_truth_promoted = FALSE",
        &[&compilation_key],
    )?.map(|row| ParserArtifactRecord {
        format_ref: row.get(0),
        content_digest_ref: row.get(1),
        artifact_json: row.get(2),
        object_locator: row.get(3),
    });
    Ok(ParserEvidenceRegion {
        parser_run_ref: parser_run_ref.to_owned(),
        source_revision_ref,
        region_ref: region_ref.to_owned(),
        compilation_key,
        start_char: region_start as u32,
        end_char: region_end as u32,
        parser_product_key: product_key,
        parser_family, parser_version, model_ref, config_digest_ref,
        tokens,
        entities,
        artifact,
        candidate_only: true,
    })
}

/// Fail-closed proof-consumer audit: the coarse PNF candidate projection
/// must agree with *every* overlapping source token in its original parser run.
/// Rich morphology/head/entity evidence remains in ParserEvidenceRegion, never
/// silently upgraded to a semantic or legal assertion.
pub fn audit_candidate_pnf_evidence(
    source: &ExactSourceSpan,
    source_revision_ref: &str,
    batch: &CandidatePnfBatch,
    evidence: &ParserEvidenceRegion,
) -> Result<(), CandidatePnfError> {
    if source.start_char >= source.end_char {
        return Err(CandidatePnfError::InvalidExactSpan);
    }
    if source_revision_ref.is_empty()
        || evidence.source_revision_ref != source_revision_ref
        || batch.exact_span_ref != source.span_ref
        || evidence.region_ref != source.span_ref
        || evidence.start_char != source.start_char
        || evidence.end_char != source.end_char
    {
        return Err(CandidatePnfError::MissingPersistedParserRegion(source.span_ref.clone()));
    }
    if !evidence.candidate_only || batch.proposition_support_paid
        || batch.applicability_paid || batch.claim_truth_paid
        || batch.candidates.iter().any(|candidate| !candidate.candidate_only)
    {
        return Err(CandidatePnfError::PersistedParserResidual {
            span_ref: source.span_ref.clone(),
            error_ref: "candidate-projection-authority-boundary".into(),
        });
    }
    let overlapping = evidence.tokens.iter()
        .filter(|token| token.start_char < source.end_char
            && token.end_char > source.start_char)
        .collect::<Vec<_>>();
    if overlapping.len() != batch.candidates.len() {
        return Err(CandidatePnfError::PersistedParserResidual {
            span_ref: source.span_ref.clone(),
            error_ref: "candidate-projection-token-count-mismatch".into(),
        });
    }
    for (token, candidate) in overlapping.into_iter().zip(&batch.candidates) {
        if candidate.candidate_ref != format!(
            "candidate-pnf-db:{}:{}:{}:{}:{}",
            evidence.parser_run_ref, source.span_ref, token.token_ordinal,
            token.start_char, token.end_char,
        )
            || candidate.source_start_char != token.start_char
            || candidate.source_end_char != token.end_char
            || candidate.surface != token.surface
            || candidate.lemma != token.lemma
            || candidate.dependency_ref != token.dependency_ref
            || candidate.role != role_for(&token.pos, &token.dependency_ref)
        {
            return Err(CandidatePnfError::PersistedParserResidual {
                span_ref: source.span_ref.clone(),
                error_ref: "candidate-projection-token-mismatch".into(),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CandidatePnfRole;

    #[test]
    fn exact_original_artifact_tag_is_not_a_pos_fallback() {
        let token=ParserTokenRecord{token_ordinal:0,start_char:10,end_char:12,surface:"he".into(),
            lemma:"he".into(),pos:"PRON".into(),morph_json:Some(r#"{"Person":"3"}"#.into()),
            head_ordinal:Some(0),dependency_ref:"ROOT".into()};
        let mut artifact=serde_json::json!({"tokens":[{"token_ordinal":0,"start_char":0,"end_char":2,
            "surface":"he","lemma":"he","pos":"PRON","tag":"PRP","morph":{"Person":"3"},
            "head_ordinal":0,"dependency_ref":"ROOT"}]});
        assert_eq!(original_artifact_tags(Some(&artifact),10,&[token.clone()]).unwrap(),vec![Some("PRP".into())]);
        artifact["tokens"][0]["start_char"]=serde_json::json!(1);
        assert!(matches!(original_artifact_tags(Some(&artifact),10,&[token.clone()]),Err(DbNativeParserError::ArtifactTagMismatch)));
        artifact["tokens"][0].as_object_mut().unwrap().remove("tag");
        assert_eq!(original_artifact_tags(Some(&artifact),10,&[token]).unwrap(),vec![None]);
    }

    #[test]
    fn source_bound_candidate_evidence_audit_matches_original_tokens() {
        let source = ExactSourceSpan {
            span_ref: "sentence:1".into(), start_char: 0, end_char: 5,
        };
        let token = ParserTokenRecord {
            token_ordinal: 0,
            start_char: 0, end_char: 5,
            surface: "Alice".into(), lemma: "Alice".into(), pos: "PROPN".into(),
            morph_json: Some(r#"{"Number":"Sing"}"#.into()),
            head_ordinal: Some(0), dependency_ref: "nsubj".into(),
        };
        let evidence = ParserEvidenceRegion {
            parser_run_ref: "run:1".into(),
            source_revision_ref: "revision:1".into(),
            region_ref: source.span_ref.clone(),
            compilation_key: "compilation:1".into(),
            start_char: 0, end_char: 5,
            parser_product_key: Some(parser_product_key(
                "Alice", "spacy", "3.8", "en_core", "cfg:1",
            )),
            parser_family: "spacy".into(), parser_version: "3.8".into(),
            model_ref: "en_core".into(), config_digest_ref: "cfg:1".into(),
            tokens: vec![token.clone()], entities: Vec::new(),
            artifact: None, candidate_only: true,
        };
        let factor = CandidatePnfFactor {
            candidate_ref: "candidate-pnf-db:run:1:sentence:1:0:0:5".into(), role: CandidatePnfRole::Actor,
            source_start_char: token.start_char, source_end_char: token.end_char,
            surface: token.surface.clone(), lemma: token.lemma.clone(),
            dependency_ref: token.dependency_ref.clone(), candidate_only: true,
        };
        let batch = CandidatePnfBatch {
            exact_span_ref: source.span_ref.clone(),
            candidates: vec![factor.clone()],
            proposition_support_paid: false, applicability_paid: false,
            claim_truth_paid: false,
        };
        assert!(evidence.matches_source_literal("Alice"));
        assert!(evidence.matches_observation_coverage("Alice"));
        let mut omitted = evidence.clone();
        omitted.tokens.clear();
        assert!(!omitted.matches_observation_coverage("Alice"));
        let mut forged_head = evidence.clone();
        forged_head.tokens[0].head_ordinal = Some(99);
        assert!(!forged_head.matches_observation_coverage("Alice"));
        let mut forged_surface = evidence.clone();
        forged_surface.tokens[0].surface = "Alicf".into();
        assert!(!forged_surface.matches_observation_coverage("Alice"));
        assert!(!evidence.matches_source_literal("Alice?"));
        let mut legacy_evidence = evidence.clone();
        legacy_evidence.parser_product_key = None;
        assert!(!legacy_evidence.matches_source_literal("Alice"));
        assert!(audit_candidate_pnf_evidence(&source, "revision:1", &batch, &evidence).is_ok());
        let mut changed = batch.clone();
        changed.candidates[0].dependency_ref = "dobj".into();
        assert!(audit_candidate_pnf_evidence(&source, "revision:1", &changed, &evidence).is_err());
        let mut missing = batch.clone();
        missing.candidates.clear();
        assert!(audit_candidate_pnf_evidence(&source, "revision:1", &missing, &evidence).is_err());
        let mut forged_id = batch.clone();
        forged_id.candidates[0].candidate_ref = "candidate:forged".into();
        assert!(audit_candidate_pnf_evidence(&source, "revision:1", &forged_id, &evidence).is_err());
        assert!(audit_candidate_pnf_evidence(&source, "revision:changed", &batch, &evidence).is_err());
        let truncated_source = ExactSourceSpan {
            span_ref: source.span_ref.clone(), start_char: 0, end_char: 4,
        };
        assert!(audit_candidate_pnf_evidence(
            &truncated_source, "revision:1", &batch, &evidence
        ).is_err());
        let mut promoted = batch;
        promoted.claim_truth_paid = true;
        assert!(audit_candidate_pnf_evidence(&source, "revision:1", &promoted, &evidence).is_err());
        let mut wrong_region = evidence;
        wrong_region.region_ref = "sentence:2".into();
        assert!(audit_candidate_pnf_evidence(&source, "revision:1", &CandidatePnfBatch {
            exact_span_ref: source.span_ref.clone(), candidates: vec![factor],
            proposition_support_paid: false, applicability_paid: false,
            claim_truth_paid: false,
        }, &wrong_region).is_err());
    }



    #[test]
    fn canonical_json_makes_config_digest_order_independent() {
        let a = canonical_json_text(r#"{"model":"x","flags":{"b":2,"a":1}}"#).unwrap();
        let b = canonical_json_text(r#"{"flags":{"a":1,"b":2},"model":"x"}"#).unwrap();
        assert_eq!(a, b);
        assert_eq!(sha256_ref(&[&a]), sha256_ref(&[&b]));
    }

    /// Explicit local PG acceptance; never silently skip a requested run.
    /// Transaction rollback leaves the operator's corpus unchanged.
    #[test]
    #[ignore = "requires SLR_TEST_DATABASE_URL and explicit local PostgreSQL acceptance"]
    fn shared_parser_binding_pg_inverse_and_mutation_controls(){
        let url=std::env::var("SLR_TEST_DATABASE_URL").expect("SLR_TEST_DATABASE_URL");
        let mut db=Client::connect(&url,NoTls).unwrap();
        let mut tx=db.transaction().unwrap();
        tx.batch_execute(DB_NATIVE_PARSER_SCHEMA_SQL).unwrap();
        let suffix=format!("shared-parser-fixture:{}",std::process::id());
        let run=format!("{suffix}:run");let rev=format!("{suffix}:rev");
        let root=format!("{suffix}:root");let alias=format!("{suffix}:alias");
        tx.execute("INSERT INTO ingest.parser_run(parser_run_ref,source_revision_ref,parser_family,parser_version,
            model_ref,config_digest_ref,config_json,status,candidate_only,creates_semantic_authority,applicability_promoted,claim_truth_promoted)
            VALUES($1,$2,'fixture','1','fixture','fixture','{}','complete',true,false,false,false)",&[&run,&rev]).unwrap();
        let product=format!("{suffix}:product");
        tx.execute("INSERT INTO ingest.parser_job(compilation_key,parser_run_ref,source_revision_ref,region_ref,region_start_char,
            region_end_char,status,candidate_only,creates_semantic_authority,applicability_promoted,claim_truth_promoted,parser_product_key)
            VALUES($1,$2,$3,'root',10,14,'succeeded',true,false,false,false,$4)",&[&root,&run,&rev,&product]).unwrap();
        tx.execute("INSERT INTO ingest.parser_token(compilation_key,token_ordinal,start_char,end_char,surface,lemma,pos,morph_json,
            head_ordinal,dependency_ref,original_tag) VALUES($1,0,10,14,'Stra','STRA','PROPN',NULL,0,'ROOT',NULL)",&[&root]).unwrap();
        tx.execute("INSERT INTO ingest.parser_entity(compilation_key,entity_ordinal,start_char,end_char,surface,label_ref)
            VALUES($1,0,10,14,'Stra','PERSON')",&[&root]).unwrap();
        tx.execute("INSERT INTO ingest.parser_job(compilation_key,parser_run_ref,source_revision_ref,region_ref,region_start_char,
            region_end_char,status,candidate_only,creates_semantic_authority,applicability_promoted,claim_truth_promoted,parser_product_key,
            payload_owner_compilation_key,product_reused,reused_from_compilation_key)
            VALUES($1,$2,$3,'alias',30,34,'succeeded',true,false,false,false,$4,$5,true,$5)",&[&alias,&run,&rev,&product,&root]).unwrap();
        let n:i64=tx.query_one("SELECT count(*) FROM ingest.parser_token WHERE compilation_key=$1",&[&alias]).unwrap().get(0);
        assert_eq!(n,0);
        let sealed:bool=tx.query_one("SELECT payload_sealed FROM ingest.parser_job WHERE compilation_key=$1",&[&root]).unwrap().get(0);
        assert!(sealed);
        let t=tx.query_one("SELECT start_char,end_char,surface,lemma,morph_json,original_tag
            FROM ingest.parser_token_effective WHERE compilation_key=$1",&[&alias]).unwrap();
        assert_eq!((t.get::<_,i64>(0),t.get::<_,i64>(1)),(30,34));
        assert_eq!(t.get::<_,String>(2),"Stra");assert_eq!(t.get::<_,String>(3),"STRA");
        assert_eq!(t.get::<_,Option<String>>(4),None);assert_eq!(t.get::<_,Option<String>>(5),None);
        let e=tx.query_one("SELECT start_char,end_char,label_ref FROM ingest.parser_entity_effective WHERE compilation_key=$1",&[&alias]).unwrap();
        assert_eq!((e.get::<_,i64>(0),e.get::<_,i64>(1)),(30,34));assert_eq!(e.get::<_,String>(2),"PERSON");
        tx.batch_execute("SAVEPOINT guard_test").unwrap();
        assert!(tx.execute("UPDATE ingest.parser_job SET payload_sealed=false WHERE compilation_key=$1",&[&root]).is_err());
        tx.batch_execute("ROLLBACK TO SAVEPOINT guard_test").unwrap();
        assert!(tx.execute("UPDATE ingest.parser_token SET lemma='changed' WHERE compilation_key=$1",&[&root]).is_err());
        tx.batch_execute("ROLLBACK TO SAVEPOINT guard_test").unwrap();
        assert!(tx.execute("UPDATE ingest.parser_job SET region_start_char=11 WHERE compilation_key=$1",&[&root]).is_err());
        tx.batch_execute("ROLLBACK TO SAVEPOINT guard_test").unwrap();
        assert!(tx.execute("INSERT INTO ingest.parser_token(compilation_key,token_ordinal,start_char,end_char,surface,lemma,pos,dependency_ref)
            VALUES($1,0,30,34,'Stra','Stra','PROPN','ROOT')",&[&alias]).is_err());
        tx.batch_execute("ROLLBACK TO SAVEPOINT guard_test").unwrap();
        assert!(tx.execute("DELETE FROM ingest.parser_job WHERE compilation_key=$1",&[&root]).is_err());
        tx.batch_execute("ROLLBACK TO SAVEPOINT guard_test").unwrap();
        tx.rollback().unwrap();
    }

    #[test]
    fn indexed_parser_region_matches_original_codepoint_slice_and_product(){
        let text="é 🦀 Straße\n漢字 e\u{301}";
        let bounds=crate::numeric_pnf_source_bridge::byte_boundaries(text);
        for a in 0..text.chars().count(){
            for b in a+1..=text.chars().count(){
                let region=ParserRegionJobSpec{region_ref:"test".into(),start_char:a as u64,end_char:b as u64};
                let old=text.chars().skip(a).take(b-a).collect::<String>();
                let new=indexed_region_text(text,&bounds,&region).unwrap();
                assert_eq!(old,new);
                assert_eq!(parser_product_key(&old,"p","v","m","c"),parser_product_key(new,"p","v","m","c"));
            }
        }
        let outside=ParserRegionJobSpec{region_ref:"bad".into(),start_char:0,end_char:u64::MAX};
        assert!(indexed_region_text(text,&bounds,&outside).is_err());
    }

    #[test]
    fn parser_product_identity_is_payload_not_revision_identity() {
        let a = parser_product_key("Alice called Bob.", "spacy", "3.8", "en_core", "cfg:1");
        let same = parser_product_key("Alice called Bob.", "spacy", "3.8", "en_core", "cfg:1");
        let changed_text =
            parser_product_key("Alice phoned Bob.", "spacy", "3.8", "en_core", "cfg:1");
        let changed_config =
            parser_product_key("Alice called Bob.", "spacy", "3.8", "en_core", "cfg:2");
        assert_eq!(a, same);
        assert_ne!(a, changed_text);
        assert_ne!(a, changed_config);
    }

    #[test]
    fn compilation_key_changes_only_with_declared_compilation_inputs() {
        let a = compilation_key("rev:1", "region:1", "spacy", "3.8", "en_core", "cfg:1");
        let same = compilation_key("rev:1", "region:1", "spacy", "3.8", "en_core", "cfg:1");
        let changed_region =
            compilation_key("rev:1", "region:2", "spacy", "3.8", "en_core", "cfg:1");
        let changed_parser =
            compilation_key("rev:1", "region:1", "spacy", "3.9", "en_core", "cfg:1");
        assert_eq!(a, same);
        assert_ne!(a, changed_region);
        assert_ne!(a, changed_parser);
    }

    #[test]
    fn token_validation_requires_region_local_monotonic_coordinates() {
        let job = ClaimedParserJob {
            compilation_key: "key".into(),
            parser_run_ref: "run".into(),
            source_revision_ref: "revision".into(),
            region_ref: "region".into(),
            start_char: 10,
            end_char: 30,
            attempt_count: 1,
            lease_owner: "worker".into(),
            parser_family: "spacy".into(),
            parser_version: "fixture".into(),
            model_ref: "fixture-model".into(),
            config_digest_ref: "sha256:fixture".into(),
            config_json: "{}".into(),
        };
        let valid = vec![
            ParserTokenRecord {
                token_ordinal: 0,
                start_char: 10,
                end_char: 15,
                surface: "Alice".into(),
                lemma: "Alice".into(),
                pos: "PROPN".into(),
                morph_json: Some(r#"{"Number":"Sing"}"#.into()),
                head_ordinal: Some(1),
                dependency_ref: "nsubj".into(),
            },
            ParserTokenRecord {
                token_ordinal: 1,
                start_char: 16,
                end_char: 22,
                surface: "called".into(),
                lemma: "call".into(),
                pos: "VERB".into(),
                morph_json: None,
                head_ordinal: Some(1),
                dependency_ref: "ROOT".into(),
            },
        ];
        assert!(validate_tokens(&job, &valid).is_ok());

        let mut outside = valid.clone();
        outside[0].start_char = 0;
        assert!(matches!(
            validate_tokens(&job, &outside),
            Err(DbNativeParserError::TokenOutsideRegion { .. })
        ));
    }
}
