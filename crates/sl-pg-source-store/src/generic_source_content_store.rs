//! INGEST-1 generic content-bearing source persistence.
//!
//! Reuses the established corpus.canonical_content + corpus.document substrate.
//! This module adds only the missing provider-neutral source-revision binding
//! needed by long documents and other content source families.

use postgres::{Client, GenericClient, NoTls};
use sensiblaw_core::source_ingest::{IngestRoleClass, SourceFamily, SourceIngestEnvelope};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::DatabaseConfig;

pub const GENERIC_SOURCE_REVISION_SCHEMA_SQL: &str = r#"
CREATE SCHEMA IF NOT EXISTS ingest;

CREATE TABLE IF NOT EXISTS ingest.generic_source_revision (
    source_revision_ref TEXT PRIMARY KEY,
    source_ref TEXT NOT NULL,
    document_ref TEXT NOT NULL,
    provider_ref TEXT NOT NULL,
    source_family_ref TEXT NOT NULL,
    ingest_role_class_ref TEXT NOT NULL,
    acquisition_receipt_ref TEXT NOT NULL,
    content_digest_ref TEXT NOT NULL,
    media_type_ref TEXT NOT NULL,
    candidate_only BOOLEAN NOT NULL,
    creates_semantic_authority BOOLEAN NOT NULL,
    applicability_promoted BOOLEAN NOT NULL,
    claim_truth_promoted BOOLEAN NOT NULL
);

CREATE INDEX IF NOT EXISTS generic_source_revision_source_idx
ON ingest.generic_source_revision(source_ref);
"#;

#[derive(Debug, Error)]
pub enum GenericSourceContentStoreError {
    #[error("postgres error: {0}")]
    Postgres(#[from] postgres::Error),
    #[error("source ingest envelope failed validation: {0:?}")]
    InvalidEnvelope(sensiblaw_core::source_ingest::SourceIngestError),
    #[error("canonical corpus tables are not installed")]
    CanonicalCorpusSchemaMissing,
    #[error("canonical text is empty")]
    EmptyCanonicalText,
    #[error("source envelope digest does not match canonical text")]
    ContentDigestMismatch,
    #[error("stored canonical payload is not valid UTF-8")]
    InvalidUtf8,
    #[error("stored source revision violated non-promotion boundary")]
    StoredPromotionBoundary,
    #[error("source revision ref already exists with different immutable identity")]
    SourceRevisionIdentityConflict,
    #[error("original-format opening receipt or immutable binding invalid")]
    OpeningBinding,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PersistedGenericSourceContent {
    pub source_ref: String,
    pub source_revision_ref: String,
    pub document_ref: String,
    pub canonical_ref: String,
    pub provider_ref: String,
    pub source_family_ref: String,
    pub ingest_role_class_ref: String,
    pub acquisition_receipt_ref: String,
    pub content_digest_ref: String,
    pub media_type_ref: String,
    pub byte_length: usize,
    pub candidate_only: bool,
    pub creates_semantic_authority: bool,
    pub applicability_promoted: bool,
    pub claim_truth_promoted: bool,
}

fn sha256_bytes(bytes: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.finalize().into()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}


pub fn canonical_generic_source_revision_ref(
    source_ref: &str,
    provider_ref: &str,
    acquisition_receipt_ref: &str,
    content_digest_ref: &str,
    media_type_ref: &str,
) -> String {
    let mut hasher = Sha256::new();
    for part in [
        "generic-source-revision:v1",
        source_ref,
        provider_ref,
        acquisition_receipt_ref,
        content_digest_ref,
        media_type_ref,
    ] {
        hasher.update((part.len() as u64).to_be_bytes());
        hasher.update(part.as_bytes());
    }
    format!("source-revision:sha256:{:x}", hasher.finalize())
}

fn family_db(family: SourceFamily) -> &'static str {
    match family {
        SourceFamily::Document => "document",
        SourceFamily::Mail => "mail",
        SourceFamily::Chat => "chat",
        SourceFamily::SocialMessage => "social_message",
        SourceFamily::Transcript => "transcript",
        SourceFamily::Audio => "audio",
        SourceFamily::ImageOcr => "image_ocr",
        SourceFamily::Web => "web",
        SourceFamily::Wiki => "wiki",
        SourceFamily::LegalAuthority => "legal_authority",
        SourceFamily::NoteResearch => "note_research",
        SourceFamily::FieldCapture => "field_capture",
        SourceFamily::Calendar => "calendar",
        SourceFamily::FinancialRecord => "financial_record",
        SourceFamily::StructuredDataset => "structured_dataset",
        SourceFamily::MachineArtifact => "machine_artifact",
    }
}

fn role_db(role: IngestRoleClass) -> &'static str {
    match role {
        IngestRoleClass::ContentSource => "content_source",
        IngestRoleClass::ObserverSource => "observer_source",
        IngestRoleClass::OperationalSource => "operational_source",
        IngestRoleClass::ExternalAuthoritySource => "external_authority_source",
        IngestRoleClass::ContextOverlay => "context_overlay",
    }
}

fn ensure_canonical_schema(client: &mut Client) -> Result<(), GenericSourceContentStoreError> {
    let row = client.query_one(
        "SELECT
           to_regclass('corpus.canonical_content')::text,
           to_regclass('corpus.document')::text",
        &[],
    )?;
    let canonical: Option<String> = row.get(0);
    let document: Option<String> = row.get(1);
    if canonical.is_none() || document.is_none() {
        return Err(GenericSourceContentStoreError::CanonicalCorpusSchemaMissing);
    }
    Ok(())
}

pub fn install_generic_source_revision_schema(
    config: &DatabaseConfig,
) -> Result<(), GenericSourceContentStoreError> {
    let mut client = Client::connect(config.database_url(), NoTls)?;
    ensure_canonical_schema(&mut client)?;
    client.batch_execute(GENERIC_SOURCE_REVISION_SCHEMA_SQL)?;
    Ok(())
}

pub fn persist_generic_text_source(
    config: &DatabaseConfig,
    envelope: &SourceIngestEnvelope,
    canonical_text: &str,
) -> Result<PersistedGenericSourceContent, GenericSourceContentStoreError> {
    persist_generic_text_source_inner(config,envelope,canonical_text,None)
}

/// Versioned opening metadata only: raw bytes stay in the operator's
/// content-addressed archive, canonical bytes in the existing corpus store.
const OPENING_SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS ingest.generic_source_opening (
    source_revision_ref TEXT PRIMARY KEY REFERENCES ingest.generic_source_revision(source_revision_ref),
    opening_digest TEXT NOT NULL,
    opening_receipt JSONB NOT NULL
);
"#;

pub fn generic_opening_digest(receipt:&serde_json::Value)->Result<String,GenericSourceContentStoreError>{
    let bytes=serde_json::to_vec(receipt).map_err(|_|GenericSourceContentStoreError::OpeningBinding)?;
    Ok(format!("sha256:{}",hex(&sha256_bytes(&bytes))))
}

/// Opening identity includes raw format and projection, not only canonical text.
/// The actual acquisition reference is retained unchanged.
pub fn canonical_opened_source_revision_ref(source:&str,provider:&str,acquisition:&str,
    receipt:&serde_json::Value)->Result<String,GenericSourceContentStoreError>{
    let binding=generic_opening_digest(receipt)?;
    let mut h=Sha256::new();
    for part in ["generic-opened-source-revision:v1",source,provider,acquisition,binding.as_str()]{
        h.update((part.len() as u64).to_be_bytes());h.update(part.as_bytes());
    }
    Ok(format!("source-revision:sha256:{:x}",h.finalize()))
}

pub fn persist_generic_opened_text_source(config:&DatabaseConfig,envelope:&SourceIngestEnvelope,
    canonical_text:&str,receipt:&serde_json::Value)
    ->Result<PersistedGenericSourceContent,GenericSourceContentStoreError>{
    let raw=receipt["raw_sha256"].as_str().ok_or(GenericSourceContentStoreError::OpeningBinding)?;
    let key=raw.strip_prefix("sha256:").ok_or(GenericSourceContentStoreError::OpeningBinding)?;
    if key.len()!=64||!key.bytes().all(|c|c.is_ascii_digit()||(b'a'..=b'f').contains(&c))
        ||receipt["archive_key"]!=key||receipt["schema"]!="slr.opened-source.v1"
        ||receipt["canonical_sha256"]!=envelope.content_digest_ref
        ||receipt["canonical_utf8_bytes"].as_u64()!=Some(canonical_text.len() as u64)
        ||receipt["candidate_only"]!=true||receipt["semantic_authority_paid"]!=false
        ||receipt["raw_archive_persistence_verified"]!=true
        ||receipt.get("raw_locator").is_some()
        ||canonical_opened_source_revision_ref(&envelope.source_ref,&envelope.provider_ref,
            &envelope.acquisition_receipt_ref,receipt)?!=envelope.source_revision_ref{
        return Err(GenericSourceContentStoreError::OpeningBinding);
    }
    persist_generic_text_source_inner(config,envelope,canonical_text,Some(receipt))
}

pub fn load_generic_source_opening(config:&DatabaseConfig,revision:&str)
    ->Result<(serde_json::Value,String),GenericSourceContentStoreError>{
    let mut client=Client::connect(config.database_url(),NoTls)?;
    let mut tx=client.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let (source,canonical)=load_generic_text_source_on_client(&mut tx,revision)?;
    let row=tx.query_one("SELECT opening_digest,opening_receipt FROM ingest.generic_source_opening
        WHERE source_revision_ref=$1",&[&revision])?;
    let digest:String=row.get(0);let receipt:serde_json::Value=row.get(1);
    if generic_opening_digest(&receipt)?!=digest||receipt["canonical_sha256"]!=source.content_digest_ref
        ||canonical_opened_source_revision_ref(&source.source_ref,&source.provider_ref,
            &source.acquisition_receipt_ref,&receipt)?!=revision{
        return Err(GenericSourceContentStoreError::OpeningBinding);
    }
    tx.commit()?;
    Ok((receipt,canonical))
}

fn persist_generic_text_source_inner(
    config: &DatabaseConfig,
    envelope: &SourceIngestEnvelope,
    canonical_text: &str,
    opening:Option<&serde_json::Value>,
) -> Result<PersistedGenericSourceContent, GenericSourceContentStoreError> {
    envelope
        .validate()
        .map_err(GenericSourceContentStoreError::InvalidEnvelope)?;
    if canonical_text.is_empty() {
        return Err(GenericSourceContentStoreError::EmptyCanonicalText);
    }

    let digest = sha256_bytes(canonical_text.as_bytes());
    let digest_hex = hex(&digest);
    let digest_ref = format!("sha256:{digest_hex}");
    if envelope.content_digest_ref != digest_ref {
        return Err(GenericSourceContentStoreError::ContentDigestMismatch);
    }

    let canonical_ref = format!("canonical:sha256:{digest_hex}");
    let document_ref = format!("document:sha256:{digest_hex}");

    let mut client = Client::connect(config.database_url(), NoTls)?;
    ensure_canonical_schema(&mut client)?;
    let mut tx = client.transaction()?;
    tx.batch_execute(GENERIC_SOURCE_REVISION_SCHEMA_SQL)?;

    tx.execute(
        "INSERT INTO corpus.canonical_content
         (canonical_ref, content_sha256, encoding_ref, normalization_ref,
          compression_ref, payload, uncompressed_byte_length)
         VALUES ($1,$2,'utf-8','identity',NULL,$3,$4)
         ON CONFLICT (content_sha256, encoding_ref, normalization_ref) DO NOTHING",
        &[
            &canonical_ref,
            &&digest[..],
            &canonical_text.as_bytes(),
            &(canonical_text.len() as i64),
        ],
    )?;

    let canonical_ref: String = tx
        .query_one(
            "SELECT canonical_ref
             FROM corpus.canonical_content
             WHERE content_sha256=$1
               AND encoding_ref='utf-8'
               AND normalization_ref='identity'",
            &[&&digest[..]],
        )?
        .get(0);

    tx.execute(
        "INSERT INTO corpus.document
         (document_ref, source_content_ref, canonical_ref, media_type,
          adapter_ref, adapter_version, compiler_context_ref, document_sha256)
         VALUES ($1,NULL,$2,$3,'generic-source-ingest','1','INGEST-1',$4)
         ON CONFLICT (document_sha256) DO NOTHING",
        &[
            &document_ref,
            &canonical_ref,
            &envelope.media_type_ref,
            &&digest[..],
        ],
    )?;

    let document_ref: String = tx
        .query_one(
            "SELECT document_ref FROM corpus.document WHERE document_sha256=$1",
            &[&&digest[..]],
        )?
        .get(0);

    tx.execute(
        "INSERT INTO ingest.generic_source_revision
         (source_revision_ref, source_ref, document_ref, provider_ref,
          source_family_ref, ingest_role_class_ref, acquisition_receipt_ref,
          content_digest_ref, media_type_ref, candidate_only,
          creates_semantic_authority, applicability_promoted, claim_truth_promoted)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,TRUE,FALSE,FALSE,FALSE)
         ON CONFLICT (source_revision_ref) DO NOTHING",
        &[
            &envelope.source_revision_ref,
            &envelope.source_ref,
            &document_ref,
            &envelope.provider_ref,
            &family_db(envelope.family),
            &role_db(envelope.role_class),
            &envelope.acquisition_receipt_ref,
            &envelope.content_digest_ref,
            &envelope.media_type_ref,
        ],
    )?;

    let identity = tx.query_one(
        "SELECT source_ref, document_ref, provider_ref, source_family_ref,
                ingest_role_class_ref, acquisition_receipt_ref,
                content_digest_ref, media_type_ref, candidate_only,
                creates_semantic_authority, applicability_promoted,
                claim_truth_promoted
         FROM ingest.generic_source_revision
         WHERE source_revision_ref = $1",
        &[&envelope.source_revision_ref],
    )?;
    let identity_matches =
        identity.get::<_, String>(0) == envelope.source_ref
        && identity.get::<_, String>(1) == document_ref
        && identity.get::<_, String>(2) == envelope.provider_ref
        && identity.get::<_, String>(3) == family_db(envelope.family)
        && identity.get::<_, String>(4) == role_db(envelope.role_class)
        && identity.get::<_, String>(5) == envelope.acquisition_receipt_ref
        && identity.get::<_, String>(6) == envelope.content_digest_ref
        && identity.get::<_, String>(7) == envelope.media_type_ref
        && identity.get::<_, bool>(8)
        && !identity.get::<_, bool>(9)
        && !identity.get::<_, bool>(10)
        && !identity.get::<_, bool>(11);
    if !identity_matches {
        return Err(GenericSourceContentStoreError::SourceRevisionIdentityConflict);
    }

    if let Some(receipt)=opening{
        tx.batch_execute(OPENING_SCHEMA_SQL)?;
        let digest=generic_opening_digest(receipt)?;
        tx.execute("INSERT INTO ingest.generic_source_opening(source_revision_ref,opening_digest,opening_receipt)
            VALUES ($1,$2,$3) ON CONFLICT (source_revision_ref) DO NOTHING",
            &[&envelope.source_revision_ref,&digest,&receipt])?;
        let row=tx.query_one("SELECT opening_digest,opening_receipt FROM ingest.generic_source_opening
            WHERE source_revision_ref=$1",&[&envelope.source_revision_ref])?;
        if row.get::<_,String>(0)!=digest||row.get::<_,serde_json::Value>(1)!=*receipt{
            return Err(GenericSourceContentStoreError::OpeningBinding);
        }
    }
    tx.commit()?;

    Ok(PersistedGenericSourceContent {
        source_ref: envelope.source_ref.clone(),
        source_revision_ref: envelope.source_revision_ref.clone(),
        document_ref,
        canonical_ref,
        provider_ref: envelope.provider_ref.clone(),
        source_family_ref: family_db(envelope.family).into(),
        ingest_role_class_ref: role_db(envelope.role_class).into(),
        acquisition_receipt_ref: envelope.acquisition_receipt_ref.clone(),
        content_digest_ref: digest_ref,
        media_type_ref: envelope.media_type_ref.clone(),
        byte_length: canonical_text.len(),
        candidate_only: true,
        creates_semantic_authority: false,
        applicability_promoted: false,
        claim_truth_promoted: false,
    })
}

pub fn load_generic_text_source(
    config: &DatabaseConfig,
    source_revision_ref: &str,
) -> Result<(PersistedGenericSourceContent, String), GenericSourceContentStoreError> {
    let mut client = Client::connect(config.database_url(), NoTls)?;
    ensure_canonical_schema(&mut client)?;
    client.batch_execute(GENERIC_SOURCE_REVISION_SCHEMA_SQL)?;
    load_generic_text_source_on_client(&mut client,source_revision_ref)
}

pub(crate) fn load_generic_text_source_on_client(
    client:&mut impl GenericClient,source_revision_ref:&str,
)->Result<(PersistedGenericSourceContent,String),GenericSourceContentStoreError>{
    let row = client.query_one(
        "SELECT
           r.source_ref,
           r.document_ref,
           d.canonical_ref,
           r.provider_ref,
           r.source_family_ref,
           r.ingest_role_class_ref,
           r.acquisition_receipt_ref,
           r.content_digest_ref,
           r.media_type_ref,
           c.payload,
           r.candidate_only,
           r.creates_semantic_authority,
           r.applicability_promoted,
           r.claim_truth_promoted
         FROM ingest.generic_source_revision r
         JOIN corpus.document d ON d.document_ref = r.document_ref
         JOIN corpus.canonical_content c ON c.canonical_ref = d.canonical_ref
         WHERE r.source_revision_ref = $1",
        &[&source_revision_ref],
    )?;

    let payload: Vec<u8> = row.get(9);
    let text = String::from_utf8(payload)
        .map_err(|_| GenericSourceContentStoreError::InvalidUtf8)?;
    let receipt = PersistedGenericSourceContent {
        source_ref: row.get(0),
        source_revision_ref: source_revision_ref.to_owned(),
        document_ref: row.get(1),
        canonical_ref: row.get(2),
        provider_ref: row.get(3),
        source_family_ref: row.get(4),
        ingest_role_class_ref: row.get(5),
        acquisition_receipt_ref: row.get(6),
        content_digest_ref: row.get(7),
        media_type_ref: row.get(8),
        byte_length: text.len(),
        candidate_only: row.get(10),
        creates_semantic_authority: row.get(11),
        applicability_promoted: row.get(12),
        claim_truth_promoted: row.get(13),
    };

    if !receipt.candidate_only
        || receipt.creates_semantic_authority
        || receipt.applicability_promoted
        || receipt.claim_truth_promoted
    {
        return Err(GenericSourceContentStoreError::StoredPromotionBoundary);
    }

    let digest_ref = format!("sha256:{}", hex(&sha256_bytes(text.as_bytes())));
    if digest_ref != receipt.content_digest_ref {
        return Err(GenericSourceContentStoreError::ContentDigestMismatch);
    }

    Ok((receipt, text))
}


fn family_from_db(value: &str) -> Option<SourceFamily> {
    Some(match value {
        "document" => SourceFamily::Document,
        "mail" => SourceFamily::Mail,
        "chat" => SourceFamily::Chat,
        "social_message" => SourceFamily::SocialMessage,
        "transcript" => SourceFamily::Transcript,
        "audio" => SourceFamily::Audio,
        "image_ocr" => SourceFamily::ImageOcr,
        "web" => SourceFamily::Web,
        "wiki" => SourceFamily::Wiki,
        "legal_authority" => SourceFamily::LegalAuthority,
        "note_research" => SourceFamily::NoteResearch,
        "field_capture" => SourceFamily::FieldCapture,
        "calendar" => SourceFamily::Calendar,
        "financial_record" => SourceFamily::FinancialRecord,
        "structured_dataset" => SourceFamily::StructuredDataset,
        "machine_artifact" => SourceFamily::MachineArtifact,
        _ => return None,
    })
}

fn role_from_db(value: &str) -> Option<IngestRoleClass> {
    Some(match value {
        "content_source" => IngestRoleClass::ContentSource,
        "observer_source" => IngestRoleClass::ObserverSource,
        "operational_source" => IngestRoleClass::OperationalSource,
        "external_authority_source" => IngestRoleClass::ExternalAuthoritySource,
        "context_overlay" => IngestRoleClass::ContextOverlay,
        _ => return None,
    })
}

pub fn load_generic_source_envelope(
    config: &DatabaseConfig,
    source_revision_ref: &str,
) -> Result<SourceIngestEnvelope, GenericSourceContentStoreError> {
    let (receipt, _) = load_generic_text_source(config, source_revision_ref)?;
    envelope_from_retained_content(receipt)
}

pub(crate) fn envelope_from_retained_content(
    receipt:PersistedGenericSourceContent,
)->Result<SourceIngestEnvelope,GenericSourceContentStoreError>{
    let family = family_from_db(&receipt.source_family_ref)
        .ok_or(GenericSourceContentStoreError::StoredPromotionBoundary)?;
    let role_class = role_from_db(&receipt.ingest_role_class_ref)
        .ok_or(GenericSourceContentStoreError::StoredPromotionBoundary)?;
    let envelope = SourceIngestEnvelope {
        source_ref: receipt.source_ref,
        source_revision_ref: receipt.source_revision_ref,
        provider_ref: receipt.provider_ref,
        family,
        role_class,
        content_digest_ref: receipt.content_digest_ref,
        acquisition_receipt_ref: receipt.acquisition_receipt_ref,
        media_type_ref: receipt.media_type_ref,
        candidate_only: receipt.candidate_only,
        creates_semantic_authority: receipt.creates_semantic_authority,
        applicability_promoted: receipt.applicability_promoted,
        claim_truth_promoted: receipt.claim_truth_promoted,
    };
    envelope
        .validate()
        .map_err(GenericSourceContentStoreError::InvalidEnvelope)?;
    Ok(envelope)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_identity_preserves_raw_and_acquisition_distinctions(){
        let a=serde_json::json!({"raw_sha256":"a","canonical_sha256":"same","format":"text"});
        let b=serde_json::json!({"raw_sha256":"b","canonical_sha256":"same","format":"xml"});
        let rev=|r:&serde_json::Value,acq:&str|canonical_opened_source_revision_ref("s","p",acq,r).unwrap();
        assert_eq!(rev(&a,"x"),rev(&a,"x"));
        assert_ne!(rev(&a,"x"),rev(&b,"x"));
        assert_ne!(rev(&a,"x"),rev(&a,"y"));
    }

    #[test]
    fn family_and_role_are_orthogonal_persistence_coordinates() {
        assert_eq!(family_db(SourceFamily::Document), "document");
        assert_eq!(family_db(SourceFamily::Calendar), "calendar");
        assert_eq!(role_db(IngestRoleClass::ContentSource), "content_source");
        assert_eq!(
            role_db(IngestRoleClass::OperationalSource),
            "operational_source"
        );
    }

    #[test]
    fn sha256_reference_shape_matches_ingest_envelope_contract() {
        let text = "A book sentence.";
        let digest_ref = format!("sha256:{}", hex(&sha256_bytes(text.as_bytes())));
        assert!(digest_ref.starts_with("sha256:"));
        assert_eq!(digest_ref.len(), "sha256:".len() + 64);
    }
}


// A selected source is a consumer/query/policy coordinate, not a globally
// latest revision. Immutable acquisitions remain available for historical work.
const SCOPED_SOURCE_SELECTION_SQL:&str=r#"
CREATE TABLE IF NOT EXISTS ingest.generic_source_selection_transition(
    transition_ref text PRIMARY KEY, scope_ref text NOT NULL,
    sequence bigint NOT NULL CHECK(sequence>0),
    previous_transition_ref text UNIQUE REFERENCES ingest.generic_source_selection_transition(transition_ref),
    before_revision_ref text REFERENCES ingest.generic_source_revision(source_revision_ref),
    after_revision_ref text NOT NULL REFERENCES ingest.generic_source_revision(source_revision_ref),
    review_command_ref text NOT NULL UNIQUE REFERENCES semantic.review_receipt(command_ref),
    receipt jsonb NOT NULL,
    UNIQUE(scope_ref,sequence),
    CHECK((sequence=1)=(previous_transition_ref IS NULL)),
    CHECK((before_revision_ref IS NULL)=(previous_transition_ref IS NULL)),
    CHECK(before_revision_ref IS DISTINCT FROM after_revision_ref)
);
CREATE OR REPLACE FUNCTION ingest.guard_generic_source_selection_history()
RETURNS trigger LANGUAGE plpgsql AS $
BEGIN
  RAISE EXCEPTION 'source selection history is immutable';
END;
$;
DO $
BEGIN
  IF NOT EXISTS(SELECT 1 FROM pg_trigger
      WHERE tgrelid='ingest.generic_source_selection_transition'::regclass
        AND tgname='guard_generic_source_selection_history') THEN
    CREATE TRIGGER guard_generic_source_selection_history
      BEFORE UPDATE OR DELETE ON ingest.generic_source_selection_transition
      FOR EACH ROW EXECUTE FUNCTION ingest.guard_generic_source_selection_history();
  END IF;
END;
$;
"#;

#[derive(Debug,Clone,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
pub struct ScopedSourceSelection {
    pub source_ref:String,
    pub provider_ref:String,
    pub consumer_ref:String,
    pub query_ref:String,
    pub policy_ref:String,
    pub expected_transition_ref:Option<String>,
    pub next_revision_ref:String,
}

fn selection_hash(domain:&str,parts:&[&str])->String{
    let mut h=Sha256::new();
    for part in std::iter::once(domain).chain(parts.iter().copied()){
        h.update((part.len() as u64).to_be_bytes());h.update(part.as_bytes());
    }
    format!("sha256:{:x}",h.finalize())
}

impl ScopedSourceSelection{
    fn coordinates(&self)->Result<(String,String),String>{
        if [&self.source_ref,&self.provider_ref,&self.consumer_ref,&self.query_ref,&self.next_revision_ref]
            .iter().any(|v|v.trim().is_empty()) ||
            self.expected_transition_ref.as_ref().is_some_and(|r|r.trim().is_empty()){
            return Err("missing source selection coordinate".into());
        }
        let scope=selection_hash("generic-source-selection-scope:v1",
            &[&self.source_ref,&self.provider_ref,&self.consumer_ref,&self.query_ref,&self.policy_ref]);
        let transition=selection_hash("generic-source-selection-transition:v1",
            &[&scope,self.expected_transition_ref.as_deref().unwrap_or(""),&self.next_revision_ref]);
        Ok((scope,transition))
    }
}

fn selection_pg(e:postgres::Error)->String{format!("{e:?}")}

fn selection_head(tx:&mut postgres::Transaction<'_>,scope:&str)
    ->Result<Option<(String,i64,String)>,String>{
    Ok(tx.query_opt("SELECT transition_ref,sequence,after_revision_ref
        FROM ingest.generic_source_selection_transition WHERE scope_ref=$1
        ORDER BY sequence DESC LIMIT 1",&[&scope]).map_err(selection_pg)?
        .map(|r|(r.get(0),r.get(1),r.get(2))))
}

fn selection_review_item(tx:&mut postgres::Transaction<'_>,request:&ScopedSourceSelection,
    scope:&str,transition:&str)
    ->Result<(sensiblaw_core::review_workstation::ReviewItem,Option<String>,i64),String>{
    use sensiblaw_core::review_workstation::{ReviewItem,ReviewItemKind,ReviewAction,ReviewStatus};
    let head=selection_head(tx,scope)?;
    if head.as_ref().map(|h|h.0.as_str())!=request.expected_transition_ref.as_deref(){
        return Err("stale scoped source selection predecessor".into());
    }
    let before=head.as_ref().map(|h|h.2.clone());
    if before.as_deref()==Some(request.next_revision_ref.as_str()){return Err("source selection unchanged".into());}
    let sequence=head.as_ref().map_or(Ok(1),|h|h.1.checked_add(1).ok_or("selection sequence overflow"))?;
    let mut revisions=vec![request.next_revision_ref.clone()];
    revisions.extend(before.iter().cloned());
    let mut provenance=Vec::new();
    for revision in &revisions{
        let (original,_)=load_generic_text_source_on_client(tx,revision).map_err(|e|e.to_string())?;
        if original.source_ref!=request.source_ref||original.provider_ref!=request.provider_ref{
            return Err("foreign source/provider revision".into());
        }
        provenance.push(original.acquisition_receipt_ref);
    }
    let item=ReviewItem{
        review_item_ref:format!("review-item:source-selection:{transition}"),
        semantic_ref:transition.into(),item_kind:ReviewItemKind::ScopeHandoff,
        reason:"Select exact source revision for a registered consumer query scope; no global supersession or truth".into(),
        provenance_refs:provenance,source_refs:revisions,current_status:ReviewStatus::Pending,
        available_actions:vec![ReviewAction::Accept,ReviewAction::Reject,ReviewAction::Abstain,
            ReviewAction::Supersede,ReviewAction::OpenSource],
        affected_consumer_refs:vec![request.consumer_ref.clone()],
        candidate_only:true,creates_semantic_authority:false,applicability_promoted:false,claim_truth_promoted:false,
    };
    Ok((crate::review_workstation_store::canonical_review_item_for_persistence(item),before,sequence))
}

/// Explicit installation only; ordinary source acquisition does not create
/// a selection or mutate its history.
pub fn install_scoped_source_selection_schema(config:&DatabaseConfig)->Result<(),String>{
    install_generic_source_revision_schema(config).map_err(|e|e.to_string())?;
    crate::install_review_workstation_schema(config).map_err(|e|e.to_string())?;
    let mut db=Client::connect(config.database_url(),NoTls).map_err(selection_pg)?;
    db.batch_execute(SCOPED_SOURCE_SELECTION_SQL).map_err(selection_pg)?;
    Ok(())
}

/// Prepare the exact source-scope proposal through the original S29 owner.
/// The caller must use its existing authenticated operator/review interface.
pub fn prepare_scoped_source_selection(config:&DatabaseConfig,request:&ScopedSourceSelection)
    ->Result<sensiblaw_core::review_workstation::ReviewItem,String>{
    let (scope,transition)=request.coordinates()?;
    let mut db=Client::connect(config.database_url(),NoTls).map_err(selection_pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable).start().map_err(selection_pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(selection_pg)?;
    tx.query_one("SELECT pg_advisory_xact_lock(hashtext('slr-scoped-source-selection-v1'),hashtext($1))",&[&scope]).map_err(selection_pg)?;
    let (item,_,_)=selection_review_item(&mut tx,request,&scope,&transition)?;
    let saved=crate::review_workstation_store::persist_review_projection_on_tx(&mut tx,&item).map_err(|e|e.to_string())?;
    tx.commit().map_err(selection_pg)?;
    Ok(saved)
}

/// Commit an explicitly reviewed selection under the original scope CAS.
/// Original bytes and review are reopened. No acquisition order, graph
/// adjacency or global latest-source assumption authorizes a transition.
pub fn commit_scoped_source_selection(config:&DatabaseConfig,request:&ScopedSourceSelection,review_command_ref:&str)
    ->Result<serde_json::Value,String>{
    use serde_json::{json,Value};
    use sensiblaw_core::review_workstation::ReviewStatus;
    let (scope,transition)=request.coordinates()?;
    if review_command_ref.trim().is_empty(){return Err("missing selection review command".into());}
    let mut db=Client::connect(config.database_url(),NoTls).map_err(selection_pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable).start().map_err(selection_pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(selection_pg)?;
    tx.query_one("SELECT pg_advisory_xact_lock(hashtext('slr-scoped-source-selection-v1'),hashtext($1))",&[&scope]).map_err(selection_pg)?;
    if let Some(r)=tx.query_opt("SELECT scope_ref,previous_transition_ref,after_revision_ref,review_command_ref,receipt
        FROM ingest.generic_source_selection_transition WHERE transition_ref=$1",&[&transition]).map_err(selection_pg)?{
        let stored:Value=r.get(4);
        if r.get::<_,String>(0)!=scope||r.get::<_,Option<String>>(1)!=request.expected_transition_ref
            ||r.get::<_,String>(2)!=request.next_revision_ref||r.get::<_,String>(3)!=review_command_ref
            ||stored["request"]!=serde_json::to_value(request).map_err(|e|e.to_string())?
            ||stored["transition_ref"]!=transition{return Err("foreign selection replay".into());}
        let current=selection_head(&mut tx,&scope)?.is_some_and(|h|h.0==transition);
        tx.commit().map_err(selection_pg)?;
        return Ok(json!({"historical_replay":true,"selection_is_current_head":current,"receipt":stored}));
    }
    let (item,before,sequence)=selection_review_item(&mut tx,request,&scope,&transition)?;
    tx.query_opt("SELECT review_item_ref FROM semantic.review_item WHERE review_item_ref=$1 FOR UPDATE",
        &[&item.review_item_ref]).map_err(selection_pg)?.ok_or("selection not reviewed")?;
    let reviewed=crate::review_workstation_store::load_review_item_with_client(&mut tx,&item.review_item_ref)
        .map_err(|e|e.to_string())?.ok_or("selection not reviewed")?;
    if !crate::review_workstation_store::same_review_projection_shape(&item,&reviewed)
        ||reviewed.current_status!=ReviewStatus::Accepted{return Err("selection review not currently accepted".into());}
    let accepted:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM semantic.review_receipt
        WHERE command_ref=$1 AND review_item_ref=$2 AND semantic_ref=$3
          AND action_ref='accept' AND effect_ref='status_changed' AND effect_value_ref='accepted'
          AND previous_status_ref IS NOT NULL AND successor_status_ref='accepted'
          AND candidate_only AND NOT creates_semantic_authority AND NOT applicability_promoted AND NOT claim_truth_promoted)",
        &[&review_command_ref,&item.review_item_ref,&transition]).map_err(selection_pg)?.get(0);
    if !accepted{return Err("unbound or historical-format selection review receipt".into());}
    let revisions=item.source_refs;
    // Direct formal incidence is a nomination only; formal demand identity
    // does not contain query/policy coordinates, so don't claim dispatch.
    let schemas=tx.query_one("SELECT to_regclass('formal_bridge.demand') IS NOT NULL,
        to_regclass('legal_controversy.proof_obligation') IS NOT NULL,
        to_regclass('execution.slr_native_consumer_source_interval') IS NOT NULL,
        to_regclass('execution.semantic_pnf_consumer_horizon_work_queue') IS NOT NULL",&[]).map_err(selection_pg)?;
    let formal=if schemas.get::<_,bool>(0){
        if !schemas.get::<_,bool>(1){return Err("partial formal owner".into());}
        signed_formal_incidence_tx(&mut tx,&request.consumer_ref,before.as_deref(),&request.next_revision_ref)?
    }else{json!({"status":"held_formal_owner_absent","demand_refs":null})};
    let intervals:bool=schemas.get(2);let queue:bool=schemas.get(3);
    if intervals&&!queue{return Err("partial numeric consumer owner".into());}
    let (matched,written,workset)=if intervals&&queue{
        let rows=tx.query("SELECT w.demand_id,w.horizon,
            EXISTS(SELECT 1 FROM execution.slr_native_consumer_source_interval i
                WHERE i.demand_id=w.demand_id AND i.consumer_ref=w.consumer_ref
                  AND i.query_ref=w.query_ref AND i.policy_ref=w.policy_ref AND i.source_revision_ref=$5),
            EXISTS(SELECT 1 FROM execution.slr_native_consumer_source_interval i
                WHERE i.demand_id=w.demand_id AND i.consumer_ref=w.consumer_ref
                  AND i.query_ref=w.query_ref AND i.policy_ref=w.policy_ref AND i.source_revision_ref=$6)
            FROM execution.semantic_pnf_consumer_horizon_work_queue w
            WHERE w.consumer_ref=$1 AND w.query_ref=$2 AND w.policy_ref=$3
              AND EXISTS(SELECT 1 FROM execution.slr_native_consumer_source_interval i
                WHERE i.demand_id=w.demand_id AND i.consumer_ref=w.consumer_ref
                  AND i.query_ref=w.query_ref AND i.policy_ref=w.policy_ref AND i.source_revision_ref=ANY($4::text[]))
            ORDER BY w.demand_id,w.horizon LIMIT 4097 FOR UPDATE OF w",
            &[&request.consumer_ref,&request.query_ref,&request.policy_ref,&revisions,&before,&request.next_revision_ref]).map_err(selection_pg)?;
        if rows.len()>4096{return Err("source selection work bound exceeded".into());}
        let mut ids=Vec::new();let mut horizons=Vec::new();let mut keys=Vec::new();
        for row in &rows{
            let id:i64=row.get(0);let horizon:i16=row.get(1);
            let old:bool=row.get(2);let new:bool=row.get(3);
            if !old&&!new{return Err("foreign source selection work key".into());}
            if new{ids.push(id);horizons.push(horizon);}
            keys.push(json!({"demand_id":id,"horizon":horizon,"before_member":old,"after_member":new,
                "successor_reentry_nominated":new}));
        }
        // Old-only coordinates are historical, not a successor execution
        // target. Preserve their work/receipts for independent historical use.
        let written=tx.execute("UPDATE execution.semantic_pnf_consumer_horizon_work_queue w
            SET work_state=1,completed_at=NULL FROM unnest($4::bigint[],$5::smallint[]) AS k(demand_id,horizon)
            WHERE w.consumer_ref=$1 AND w.query_ref=$2 AND w.policy_ref=$3
              AND w.demand_id=k.demand_id AND w.horizon=k.horizon
              AND (w.work_state<>1 OR w.completed_at IS NOT NULL)",
            &[&request.consumer_ref,&request.query_ref,&request.policy_ref,&ids,&horizons]).map_err(selection_pg)?;
        (Some(rows.len()),Some(written),json!(keys))
    }else{(None,None,Value::Null)};
    let retired=crate::source_report_routing_store::withdraw_nonselected_source_licences_tx(
        &mut tx,&request.consumer_ref,&request.query_ref,&request.policy_ref,
        &request.source_ref,&request.provider_ref,&request.next_revision_ref)?;
    // Already authenticated notifications may outlive an open obligation.
    // Keep their checked product historical and derive signed application
    // nominations from the exact persisted query/policy/source incidence.
    let checked_applications=crate::source_report_routing_store::checked_product_selection_incidence_tx(
        &mut tx,&request.consumer_ref,&request.query_ref,&request.policy_ref,
        before.as_deref(),&request.next_revision_ref)?;
    let receipt=json!({"schema":"slr.scoped-source-selection.v1","scope_ref":scope,"transition_ref":transition,
        "checked_product_application_incidence":checked_applications,
        "sequence":sequence,"request":request,"before_revision_ref":before,"after_revision_ref":request.next_revision_ref,
        "review_command_ref":review_command_ref,"direct_formal_incidence":formal,
        "registered_numeric_work_keys":matched,"queue_rows_written":written,"registered_numeric_workset":workset,
        "guarded_licences_withdrawn":retired,
        "candidate_only":true,"global_supersession_authorized":false,
        "successor_consumer_execution_paid":false,"guarded_licence_currentness_paid":false,
        "late_registration_catchup_paid":false});
    tx.execute("INSERT INTO ingest.generic_source_selection_transition
        (transition_ref,scope_ref,sequence,previous_transition_ref,before_revision_ref,after_revision_ref,review_command_ref,receipt)
        VALUES($1,$2,$3,$4,$5,$6,$7,$8)",
        &[&transition,&scope,&sequence,&request.expected_transition_ref,&before,&request.next_revision_ref,&review_command_ref,&receipt])
        .map_err(selection_pg)?;
    tx.commit().map_err(selection_pg)?;
    Ok(json!({"historical_replay":false,"selection_is_current_head":true,"receipt":receipt}))
}

#[cfg(test)]
mod scoped_selection_tests{
    use super::*;
    #[test]
    fn predecessor_and_query_are_part_of_selection_identity(){
        let mut a=ScopedSourceSelection{source_ref:"s".into(),provider_ref:"p".into(),
            consumer_ref:"c".into(),query_ref:"q".into(),policy_ref:"".into(),
            expected_transition_ref:None,next_revision_ref:"r1".into()};
        let (scope,first)=a.coordinates().unwrap();
        a.expected_transition_ref=Some(first.clone());a.next_revision_ref="r2".into();
        let (_,second)=a.coordinates().unwrap();
        a.expected_transition_ref=Some(second);a.next_revision_ref="r1".into();
        let (same_scope,return_to_r1)=a.coordinates().unwrap();
        assert_eq!(scope,same_scope);assert_ne!(first,return_to_r1);
        a.query_ref="other".into();assert_ne!(scope,a.coordinates().unwrap().0);
    }
}


/// Exact source membership, not signed truth. The two flags deliberately
/// retain comparison demands requiring both predecessor and successor.
fn formal_revision_membership(revisions:&[String],before:Option<&str>,after:&str)->(bool,bool){
    (before.is_some_and(|r|revisions.iter().any(|v|v==r)),
     revisions.iter().any(|v|v==after))
}

fn signed_formal_incidence_tx(tx:&mut postgres::Transaction<'_>,consumer:&str,before:Option<&str>,after:&str)
    ->Result<serde_json::Value,String>{
    use serde_json::json;
    let mut revisions=vec![after.to_owned()];
    revisions.extend(before.map(str::to_owned));
    let ds=sensiblaw_formal_proof_bridge::load_open_source_demands_tx(tx,consumer,&revisions)
        .map_err(|e|e.to_string())?;
    let mut keys=Vec::with_capacity(ds.len());
    let mut withdrawn=0usize;let mut arriving=0usize;let mut comparison=0usize;
    for d in &ds{
        let (old,new)=formal_revision_membership(&d.source_revision_refs,before,after);
        let kind=match (old,new){
            (true,false)=>{withdrawn+=1;"predecessor_only"},
            (false,true)=>{arriving+=1;"successor_only"},
            (true,true)=>{comparison+=1;"both_revisions"},
            (false,false)=>return Err("foreign signed formal incidence".into()),
        };
        keys.push(json!({"demand_ref":d.demand_ref,"obligation_ref":d.obligation_ref,
            "proposition_ref":d.proposition_ref,"residual_ref":d.residual_ref,
            "pnf_revision_ref":d.pnf_revision_ref,"statement_language":d.statement_language,
            "statement_digest":d.statement_digest,"source_revision_refs":d.source_revision_refs,
            "dependent_refs":d.dependent_refs,"before_member":old,"after_member":new,
            "membership":kind,"successor_only_candidate":new&&!old,
            "query_policy_binding_required":true,"proof_transport_paid":false}));
    }
    Ok(json!({"status":"direct_open_demand_candidates","demand_refs":ds.iter().map(|d|&d.demand_ref).collect::<Vec<_>>(),
        "signed_membership":keys,"predecessor_only_count":withdrawn,"successor_only_count":arriving,
        "both_revisions_count":comparison,"direct_incidence_only":true,
        "proposition_equivalence_paid":false,"proof_transport_paid":false,
        "formal_frontier_closed":false,"late_registration_catchup_required":true}))
}

/// Reopen the current reviewed selection and refresh direct formal incidence
/// in the same read snapshot. Historical receipt is immutable; late registered
/// work is found without rescanning unrelated demands or rewriting history.
pub fn inspect_scoped_source_selection_formal_incidence(config:&DatabaseConfig,request:&ScopedSourceSelection)
    ->Result<serde_json::Value,String>{
    use serde_json::json;
    let mut db=Client::connect(config.database_url(),NoTls).map_err(selection_pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead)
        .read_only(true).start().map_err(selection_pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(selection_pg)?;
    let (scope,transition,before)=require_selection_head_tx(&mut tx,request)?;
    let incidence=signed_formal_incidence_tx(&mut tx,&request.consumer_ref,before.as_deref(),&request.next_revision_ref)?;
    tx.commit().map_err(selection_pg)?;
    Ok(json!({"schema":"slr.scoped-selection-formal-incidence.v1","scope_ref":scope,
        "transition_ref":transition,"before_revision_ref":before,"after_revision_ref":request.next_revision_ref,
        "incidence":incidence,"candidate_only":true,"proof_payment_created":false,
        "historical_receipt_modified":false}))
}

#[cfg(test)]
mod signed_formal_incidence_tests{
    use super::*;
    #[test]fn predecessor_successor_comparison_are_distinct(){
        let refs=|v:&[&str]|v.iter().map(|x|x.to_string()).collect::<Vec<_>>();
        assert_eq!(formal_revision_membership(&refs(&["r1"]),Some("r1"),"r2"),(true,false));
        assert_eq!(formal_revision_membership(&refs(&["r2"]),Some("r1"),"r2"),(false,true));
        assert_eq!(formal_revision_membership(&refs(&["r1","r2"]),Some("r1"),"r2"),(true,true));
        assert_eq!(formal_revision_membership(&refs(&["r3"]),Some("r1"),"r2"),(false,false));
        assert_eq!(formal_revision_membership(&refs(&["r2"]),None,"r2"),(false,true));
    }
}

/// Observe a specific reviewed generic-source selection, including an
/// absent owner/head or a revoked review. This is a snapshot observation,
/// not proof of global source absence, equivalence, or durable validity.
pub fn observe_scoped_source_selection_tx(tx:&mut postgres::Transaction<'_>,
    consumer:&str,query:&str,policy:&str,revision:&str)->Result<serde_json::Value,String>{
    use serde_json::json;
    if [consumer,query,revision].iter().any(|s|s.trim().is_empty()){
        return Err("missing selection observation coordinate".into());
    }
    let base=json!({"schema":"slr.scoped-source-selection-observation.v1",
        "consumer_ref":consumer,"query_ref":query,"policy_ref":policy,
        "requested_revision_ref":revision,"current":false});
    let mut out=base;
    let installed:bool=tx.query_one("SELECT to_regclass('ingest.generic_source_selection_transition') IS NOT NULL",&[])
        .map_err(selection_pg)?.get(0);
    if !installed{out["status"]=json!("owner_unavailable");return Ok(out);}
    let Some(origin)=tx.query_opt("SELECT source_ref,provider_ref FROM ingest.generic_source_revision
        WHERE source_revision_ref=$1",&[&revision]).map_err(selection_pg)? else{
        out["status"]=json!("revision_untracked");return Ok(out);
    };
    let source:String=origin.get(0);let provider:String=origin.get(1);
    let scope=selection_hash("generic-source-selection-scope:v1",&[&source,&provider,consumer,query,policy]);
    out["scope_ref"]=json!(scope);
    // Never fall back to an older reviewed row if the latest head has lost
    // its review. The head is selected before examining review currentness.
    let Some(head)=tx.query_opt("SELECT t.transition_ref,t.sequence,t.after_revision_ref,t.review_command_ref,
          t.receipt,i.current_status_ref,
          COALESCE(r.semantic_ref=t.transition_ref AND r.action_ref='accept'
            AND r.effect_ref='status_changed' AND r.effect_value_ref='accepted'
            AND r.successor_status_ref='accepted' AND r.candidate_only
            AND NOT r.creates_semantic_authority AND NOT r.applicability_promoted
            AND NOT r.claim_truth_promoted,false)
        FROM ingest.generic_source_selection_transition t
        LEFT JOIN semantic.review_receipt r ON r.command_ref=t.review_command_ref
        LEFT JOIN semantic.review_item i ON i.review_item_ref=r.review_item_ref
        WHERE t.scope_ref=$1 ORDER BY t.sequence DESC LIMIT 1",&[&scope]).map_err(selection_pg)? else{
        out["status"]=json!("head_absent");return Ok(out);
    };
    let transition:String=head.get(0);let sequence:i64=head.get(1);
    let selected:String=head.get(2);let command:String=head.get(3);
    let receipt:serde_json::Value=head.get(4);
    let status:Option<String>=head.get(5);let review_bound:bool=head.get(6);
    if receipt["scope_ref"]!=scope||receipt["transition_ref"]!=transition||
        receipt["sequence"]!=sequence||receipt["after_revision_ref"]!=selected||
        receipt["review_command_ref"]!=command||receipt["request"]["consumer_ref"]!=consumer||
        receipt["request"]["query_ref"]!=query||receipt["request"]["policy_ref"]!=policy||
        receipt["request"]["source_ref"]!=source||receipt["request"]["provider_ref"]!=provider{
        return Err("selection observation inverse mismatch".into());
    }
    let current=review_bound&&status.as_deref()==Some("accepted")&&selected==revision;
    out["transition_ref"]=json!(transition);out["sequence"]=json!(sequence);
    out["selected_revision_ref"]=json!(selected);out["review_command_ref"]=json!(command);
    out["review_status"]=json!(status);out["review_binding_present"]=json!(review_bound);
    out["current"]=json!(current);
    out["status"]=json!(if !review_bound||status.as_deref()!=Some("accepted"){"review_not_current"}
        else if current{"current"}else{"revision_replaced"});
    Ok(out)
}

/// The existing guarded numeric licence owner calls this within its own
/// serializable snapshot. Only explicitly selected generic source scopes
/// are covered; other provider/legal owners retain their current contracts.
/// A revoked selection review is not a licence to fall back to an old head.
pub(crate) fn check_scoped_source_selection_tx(tx:&mut postgres::Transaction<'_>,
    consumer:&str,query:&str,policy:&str,revision:&str)->Result<(),String>{
    let observation=observe_scoped_source_selection_tx(tx,consumer,query,policy,revision)?;
    // Preserve the existing optional generic-selection owner contract.
    // The stricter factory gate separately holds on these unknown states.
    match observation["status"].as_str(){
        Some("owner_unavailable"|"revision_untracked"|"head_absent"|"current")=>Ok(()),
        _=>Err("guarded query source selection no longer current".into()),
    }
}


/// Read the selected scope and its current review disposition in one
/// snapshot. A historical transition is not itself a live licence.
pub fn inspect_scoped_source_selection(config:&DatabaseConfig,request:&ScopedSourceSelection)
    ->Result<serde_json::Value,String>{
    use serde_json::{json,Value};
    let (scope,_)=request.coordinates()?;
    let mut db=Client::connect(config.database_url(),NoTls).map_err(selection_pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead)
        .read_only(true).start().map_err(selection_pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(selection_pg)?;
    let row=tx.query_opt("SELECT t.receipt,t.transition_ref,t.after_revision_ref,i.current_status_ref
        FROM ingest.generic_source_selection_transition t
        JOIN semantic.review_receipt r ON r.command_ref=t.review_command_ref
        JOIN semantic.review_item i ON i.review_item_ref=r.review_item_ref
        WHERE t.scope_ref=$1 ORDER BY t.sequence DESC LIMIT 1",&[&scope]).map_err(selection_pg)?;
    let result=if let Some(r)=row{
        let receipt:Value=r.get(0);let head:String=r.get(1);let revision:String=r.get(2);let status:String=r.get(3);
        if receipt["scope_ref"]!=scope||receipt["transition_ref"]!=head||receipt["after_revision_ref"]!=revision{
            return Err("source selection receipt inverse mismatch".into());
        }
        json!({"scope_ref":scope,"head":receipt,"review_status":status,
            "selection_review_currently_accepted":status=="accepted","semantic_authority_paid":false})
    }else{json!({"scope_ref":scope,"head":null,"selection_review_currently_accepted":false,"semantic_authority_paid":false})};
    tx.commit().map_err(selection_pg)?;
    Ok(result)
}


/// Return the exact current selected transition or refuse stale/foreign
/// work. Historical selection replay is not a work authorisation.
fn require_selection_head_tx(tx:&mut postgres::Transaction<'_>,request:&ScopedSourceSelection)
    ->Result<(String,String,Option<String>),String>{
    let (scope,transition)=request.coordinates()?;
    let row=tx.query_opt("SELECT t.transition_ref,t.before_revision_ref,t.after_revision_ref,
            t.receipt,i.current_status_ref
        FROM ingest.generic_source_selection_transition t
        JOIN semantic.review_receipt r ON r.command_ref=t.review_command_ref
        JOIN semantic.review_item i ON i.review_item_ref=r.review_item_ref
        WHERE t.scope_ref=$1 ORDER BY t.sequence DESC LIMIT 1",&[&scope])
        .map_err(selection_pg)?.ok_or("selection not committed")?;
    let receipt:serde_json::Value=row.get(3);
    if row.get::<_,String>(0)!=transition||row.get::<_,String>(2)!=request.next_revision_ref
        ||row.get::<_,String>(4)!="accepted"
        ||receipt["request"]!=serde_json::to_value(request).map_err(|e|e.to_string())?{
        return Err("source selection no longer current".into());
    }
    Ok((scope,transition,row.get(1)))
}

/// Reopen original registered demand anchors, transport their exact token
/// spans through the checked canonical splice, and run the original
/// bounded numeric prefix producer. No old candidate, evidence, witness,
/// sufficiency, or demand ID is copied. Unmatched anchors stay residuals.
/// Same canonical PostgreSQL spine only. One bounded pass, resumable by
/// the original producer's durable sentence receipts.
pub fn advance_scoped_source_selection_pnf(config:&DatabaseConfig,
    request:&ScopedSourceSelection,successor_parser_run:&str,source_root:&std::path::Path,
    edit:[usize;3],max_sentences:usize)->Result<serde_json::Value,String>{
    use serde_json::json;
    if !(1..=64).contains(&max_sentences)||successor_parser_run.trim().is_empty(){
        return Err("invalid successor PNF budget or parser coordinate".into());
    }
    let mut db=Client::connect(config.database_url(),NoTls).map_err(selection_pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead)
        .read_only(true).start().map_err(selection_pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(selection_pg)?;
    let (scope,transition,before)=require_selection_head_tx(&mut tx,request)?;
    let Some(before)=before else{
        return Ok(json!({"status":"held_initial_selection_requires_original_query_registration",
            "transition_ref":transition,"successor_execution_paid":false}));
    };
    let (old,old_text)=load_generic_text_source_on_client(&mut tx,&before).map_err(|e|e.to_string())?;
    let (new,new_text)=load_generic_text_source_on_client(&mut tx,&request.next_revision_ref).map_err(|e|e.to_string())?;
    if old.source_ref!=request.source_ref||new.source_ref!=request.source_ref
        ||old.provider_ref!=request.provider_ref||new.provider_ref!=request.provider_ref{
        return Err("foreign source selection inverse".into());
    }
    let installed:bool=tx.query_one("SELECT to_regclass('execution.slr_native_consumer_source_interval') IS NOT NULL
        AND to_regclass('execution.semantic_pnf_consumer_horizon_work_queue') IS NOT NULL",&[])
        .map_err(selection_pg)?.get(0);
    if !installed{return Ok(json!({"status":"held_original_registration_owner_absent",
        "transition_ref":transition,"successor_execution_paid":false}));}
    // Only original interval registrations with an existing work key are
    // predecessors. Every token must belong to that exact source run/doc.
    let rows=tx.query("SELECT DISTINCT i.demand_id,i.run_ref,i.document_ref,i.parser_run_ref,
        d.residual_type_symbol_id,d.expected_target_kind,d.recency_class,
        i.start_char,i.end_char,d.role_symbol_id,r.end_char
        FROM execution.slr_native_consumer_source_interval i
        JOIN execution.semantic_pnf_demand d USING(demand_id)
        JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id
        JOIN execution.semantic_parser_source src ON src.run_ref=i.run_ref AND src.document_ref=i.document_ref
        WHERE encode(src.content_sha256,'hex')=i.source_sha256 AND i.consumer_ref=$1 AND i.query_ref=$2 AND i.policy_ref=$3
          AND i.source_revision_ref=$4 AND i.source_sha256=$5
          AND i.document_ref=$6 AND r.run_ref=i.run_ref AND r.document_ref=i.document_ref
          AND EXISTS(SELECT 1 FROM execution.semantic_pnf_consumer_horizon_work_queue w
            WHERE w.demand_id=i.demand_id AND w.consumer_ref=i.consumer_ref
              AND w.query_ref=i.query_ref AND w.policy_ref=i.policy_ref)
        ORDER BY i.demand_id,i.run_ref,i.document_ref,i.parser_run_ref LIMIT 4097",
        &[&request.consumer_ref,&request.query_ref,&request.policy_ref,&before,
          &old.content_digest_ref.strip_prefix("sha256:").ok_or("invalid original digest")?,
          &old.document_ref]).map_err(selection_pg)?;
    if rows.len()>4096{return Err("successor predecessor budget exceeded".into());}
    let (chart,old_codepoints)=crate::source_report_routing_store::checked_source_splice(&old_text,&new_text,edit)?;
    let mut anchors=Vec::new();let mut residuals=Vec::new();
    let mut focus:Option<i64>=None;
    for row in rows{
        let id:i64=row.get(0);let run:String=row.get(1);let doc:String=row.get(2);
        let tokens=tx.query("SELECT t.run_ref,t.document_ref,t.start_char,t.end_char,t.representation_version=2
            FROM execution.semantic_pnf_demand d
            JOIN execution.semantic_pnf_object_token_support s ON s.object_id=d.source_object_id
            JOIN execution.semantic_parser_token t USING(token_id)
            WHERE d.demand_id=$1 ORDER BY t.start_char,t.end_char,t.token_id LIMIT 4097",&[&id]).map_err(selection_pg)?;
        if tokens.len()>4096{return Err("anchor token budget exceeded".into());}
        let mut spans=Vec::new();
        for t in tokens{
            if t.get::<_,String>(0)!=run||t.get::<_,String>(1)!=doc||!t.get::<_,bool>(4){
                return Err("foreign original demand token".into());
            }
            spans.push((t.get::<_,i64>(2),t.get::<_,i64>(3)));
        }
        if spans.is_empty(){residuals.push(json!({"before_demand_id":id,"reason":"missing_original_token_anchor"}));continue;}
        if spans.iter().any(|&(a,b)|a<0||b<=a||usize::try_from(b).ok().is_none_or(|z|z>old_codepoints)){
            return Err("foreign original anchor span".into());
        }
        let Some(targets)=spans.iter().map(|&s|chart.transport(s)).collect::<Option<Vec<_>>>() else{
            residuals.push(json!({"before_demand_id":id,"reason":"changed_anchor_requires_query_reconstruction"}));continue;
        };
        // The original prefix owner includes the whole containing sentence.
        // A multi-token anchor may span several sentences; include the last.
        let last=targets.iter().map(|s|s.1-1).max().ok_or("empty transported anchor")?;
        focus=Some(focus.map_or(last,|f|f.max(last)));
        anchors.push(json!({"before_demand_id":id,"before_run_ref":run,
            "before_parser_run_ref":row.get::<_,String>(3),"before_spans":spans,
            "after_spans":targets,"residual_type_symbol_id":row.get::<_,i64>(4),
            "expected_target_kind":row.get::<_,i16>(5),"recency_class":row.get::<_,i16>(6),
            "before_interval":[row.get::<_,i64>(7),row.get::<_,i64>(8)],"role_symbol_id":row.get::<_,Option<i64>>(9),"before_region_end":row.get::<_,i64>(10)}));
    }
    tx.commit().map_err(selection_pg)?;
    let Some(focus)=focus else{return Ok(json!({"status":"held_no_transportable_original_anchor",
        "transition_ref":transition,"residuals":residuals,"successor_execution_paid":false}));};
    let publication=crate::run_native_numeric_prefix_slice(config,config.database_url(),
        &request.next_revision_ref,successor_parser_run,source_root,max_sentences,focus)
        .map_err(|e|e.to_string())?;
    if publication.original_source_revision_ref!=request.next_revision_ref
        ||publication.original_parser_run_ref!=successor_parser_run
        ||format!("sha256:{}",publication.original_source_sha256)!=new.content_digest_ref{
        return Err("foreign successor producer receipt".into());
    }
    // Original PNF publication is already independently checkpointed.
    // Reopen the current selection in a serializable registration snapshot.
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable)
        .start().map_err(selection_pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(selection_pg)?;
    tx.query_one("SELECT pg_advisory_xact_lock(hashtext('slr-scoped-source-selection-v1'),hashtext($1))",&[&scope]).map_err(selection_pg)?;
    require_selection_head_tx(&mut tx,request)?;
    tx.query_one("SELECT pg_advisory_xact_lock(hashtext($1),hashtext($2))",
        &[&publication.numeric_run_ref,&new.document_ref]).map_err(selection_pg)?;
    let mut nominations=Vec::new();
    let mut inserted_intervals=0u64;let mut inserted_work=0u64;let mut inserted_dependencies=0u64;
    if publication.sentence_jobs_remaining==0&&publication.exact_parser_sentence_receipts{
        for anchor in &anchors{
            let spans:Vec<(i64,i64)>=serde_json::from_value(anchor["after_spans"].clone()).map_err(|e|e.to_string())?;
            let starts=spans.iter().map(|s|s.0).collect::<Vec<_>>();
            let ends=spans.iter().map(|s|s.1).collect::<Vec<_>>();
            let residual=anchor["residual_type_symbol_id"].as_i64().ok_or("missing residual kind")?;
            let kind=i16::try_from(anchor["expected_target_kind"].as_i64().ok_or("missing target kind")?).map_err(|_|"target kind overflow")?;
            let role=anchor["role_symbol_id"].as_i64();
            let recency=i16::try_from(anchor["recency_class"].as_i64().ok_or("missing recency class")?).map_err(|_|"recency class overflow")?;
            // Exact ordered token-support inverse on independently produced
            // demands. Same shape is not a proof of semantic equivalence.
            let candidates=tx.query("SELECT d.demand_id,r.end_char
                FROM execution.semantic_pnf_demand d
                JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id
                JOIN execution.semantic_pnf_object_token_support s ON s.object_id=d.source_object_id
                JOIN execution.semantic_parser_token t USING(token_id)
                WHERE r.run_ref=$1 AND r.document_ref=$2 AND d.residual_type_symbol_id=$3
                  AND d.expected_target_kind=$4 AND d.recency_class=$5 AND d.role_symbol_id IS NOT DISTINCT FROM $8::bigint
                GROUP BY d.demand_id,r.end_char
                HAVING bool_and(t.run_ref=$1 AND t.document_ref=$2 AND t.representation_version=2)
                  AND array_agg(t.start_char ORDER BY t.start_char,t.end_char,t.token_id)=$6::bigint[]
                  AND array_agg(t.end_char ORDER BY t.start_char,t.end_char,t.token_id)=$7::bigint[]
                ORDER BY d.demand_id LIMIT 2",
                &[&publication.numeric_run_ref,&new.document_ref,&residual,&kind,&recency,&starts,&ends,&role])
                .map_err(selection_pg)?;
            if candidates.len()!=1{
                residuals.push(json!({"before_demand_id":anchor["before_demand_id"],
                    "reason":if candidates.is_empty(){"successor_demand_missing"}else{"successor_demand_ambiguous"}}));
                continue;
            }
            let id:i64=candidates[0].get(0);
            let end:i64=candidates[0].get(1);
            let original_prefix=anchor["before_interval"][0]==0
                &&anchor["before_interval"][1]==anchor["before_region_end"];
            // Candidate registration only: original source-relative prefix
            // policies for local/preceding recency. Unbounded/global or
            // custom intervals require the original query constructor.
            // No old evidence, constraints, sufficiency or proofs copied.
            let eligible=original_prefix&&matches!(recency,1|2|3)&&end>0
                &&spans.iter().all(|&(a,b)|a>=0&&b<=end);
            if eligible{
                inserted_intervals+=tx.execute("INSERT INTO execution.slr_native_consumer_source_interval
                    (run_ref,document_ref,source_revision_ref,source_sha256,parser_run_ref,demand_id,
                     consumer_ref,query_ref,policy_ref,start_char,end_char)
                    VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,0,$10) ON CONFLICT DO NOTHING",
                    &[&publication.numeric_run_ref,&new.document_ref,&request.next_revision_ref,
                      &publication.original_source_sha256,&successor_parser_run,&id,
                      &request.consumer_ref,&request.query_ref,&request.policy_ref,&end]).map_err(selection_pg)?;
                let exact:bool=tx.query_one("SELECT EXISTS(
                    SELECT 1 FROM execution.slr_native_consumer_source_interval
                    WHERE run_ref=$1 AND document_ref=$2 AND source_revision_ref=$3 AND source_sha256=$4
                      AND parser_run_ref=$5 AND demand_id=$6 AND consumer_ref=$7 AND query_ref=$8
                      AND policy_ref=$9 AND start_char=0 AND end_char=$10)",
                    &[&publication.numeric_run_ref,&new.document_ref,&request.next_revision_ref,
                      &publication.original_source_sha256,&successor_parser_run,&id,
                      &request.consumer_ref,&request.query_ref,&request.policy_ref,&end]).map_err(selection_pg)?.get(0);
                if !exact{return Err("foreign successor interval registration".into());}
                inserted_work+=tx.execute("INSERT INTO execution.semantic_pnf_consumer_horizon_work_queue
                    (demand_id,consumer_ref,query_ref,policy_ref,horizon)
                    VALUES($1,$2,$3,$4,3) ON CONFLICT DO NOTHING",
                    &[&id,&request.consumer_ref,&request.query_ref,&request.policy_ref]).map_err(selection_pg)?;
                inserted_dependencies+=crate::numeric_pnf_identity_audit::register_native_h3_dependencies(
                    &mut tx,id,&request.consumer_ref,&request.query_ref,&request.policy_ref).map_err(|e|e.to_string())?;
            }else{
                residuals.push(json!({"before_demand_id":anchor["before_demand_id"],
                    "reason":"successor_interval_requires_original_query_constructor"}));
            }
            let registered:bool=tx.query_one("SELECT EXISTS(
                SELECT 1 FROM execution.slr_native_consumer_source_interval i
                JOIN execution.semantic_pnf_consumer_horizon_work_queue w
                  ON w.demand_id=i.demand_id AND w.consumer_ref=i.consumer_ref
                  AND w.query_ref=i.query_ref AND w.policy_ref=i.policy_ref
                WHERE i.demand_id=$1 AND i.run_ref=$2 AND i.document_ref=$3
                  AND i.source_revision_ref=$4 AND i.source_sha256=$5 AND i.parser_run_ref=$6
                  AND i.consumer_ref=$7 AND i.query_ref=$8 AND i.policy_ref=$9)",
                &[&id,&publication.numeric_run_ref,&new.document_ref,&request.next_revision_ref,
                  &publication.original_source_sha256,&successor_parser_run,&request.consumer_ref,&request.query_ref,&request.policy_ref])
                .map_err(selection_pg)?.get(0);
            nominations.push(json!({"anchor":anchor,"after_demand_id":id,
                "successor_candidate_query_registration_present":registered,
                "prefix_registration_eligible":eligible,
                "after_numeric_run_ref":publication.numeric_run_ref,
                "after_document_ref":new.document_ref,"after_parser_run_ref":successor_parser_run,
                "exact_coordinate_shape_candidate":true,"semantic_equivalence_paid":false}));
        }
    }
    tx.commit().map_err(selection_pg)?;
    Ok(json!({"schema":"slr.scoped-selection-successor-pnf.v1","scope_ref":scope,"transition_ref":transition,
        "status":if publication.sentence_jobs_remaining!=0{"continue_original_numeric_producer"}else if !publication.exact_parser_sentence_receipts{"held_successor_parser_receipts"}else if nominations.is_empty(){"held_successor_query_reconstruction"}else{"successor_demand_candidates"},
        "publication":publication,"nominations":nominations,"residuals":residuals,
        "candidate_intervals_inserted":inserted_intervals,"candidate_work_rows_inserted":inserted_work,
        "positive_dependency_rows_inserted":inserted_dependencies,
        "candidate_only":true,"query_registration_paid":false,"successor_execution_paid":false,
        "independent_support_transport_paid":false,"formal_payment_paid":false}))
}


/// One resumable execution step over an original registered formal demand.
/// No caller evidence, locator or payment assertion is accepted. The
/// independent receipt store nominates the premise, the original bridge
/// authenticates/persists it, and the original numeric receiver evaluates
/// its independently supplied domain binding. A held domain does not
/// invalidate an independently checked mathematical premise.
pub fn advance_scoped_source_selection_formal(
    config:&DatabaseConfig,request:&ScopedSourceSelection,demand_ref:&str,
    checker:Option<&dyn Fn(&serde_json::Value)->Result<serde_json::Value,String>>,
)->Result<serde_json::Value,String>{
    use serde_json::{json,Value};
    use sensiblaw_formal_proof_bridge::{
        load_open_demand_tx,discover_authenticated_formal_evidence_tx,
        persist_authenticated_formal_evidence_tx,read_source_bound_referee_receipt,
    };
    if demand_ref.trim().is_empty(){return Err("missing formal demand".into());}
    let mut db=Client::connect(config.database_url(),NoTls).map_err(selection_pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable)
        .start().map_err(selection_pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(selection_pg)?;
    let (scope,transition,before)=require_selection_head_tx(&mut tx,request)?;
    let d=load_open_demand_tx(&mut tx,demand_ref).map_err(|e|e.to_string())?;
    if d.consumer_ref!=request.consumer_ref||!d.source_revision_refs.contains(&request.next_revision_ref){
        return Err("formal demand is not registered on selected successor".into());
    }
    // A premise explicitly requiring the predecessor may be a comparison,
    // not a successor-only proof. That needs a different consumer contract.
    if before.as_ref().is_some_and(|r|d.source_revision_refs.contains(r)){
        return Ok(json!({"status":"held_predecessor_dependent_formal_demand","demand_ref":demand_ref,
            "transition_ref":transition,"formal_premise_paid":false}));
    }
    let Some((evidence,locator))=discover_authenticated_formal_evidence_tx(&mut tx,demand_ref)
        .map_err(|e|e.to_string())? else{
        return Ok(json!({"status":"awaiting_independent_referee","demand_ref":demand_ref,
            "transition_ref":transition,"formal_premise_paid":false}));
    };
    let raw=read_source_bound_referee_receipt(&mut tx,&locator).map_err(|e|e.to_string())?;
    let referee:Value=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
    let Some(binding)=referee.get("slr_numeric_query_binding") else{
        return Ok(json!({"status":"held_missing_selected_domain_binding","demand_ref":demand_ref,
            "transition_ref":transition,"formal_premise_paid":false}));
    };
    if binding["consumer_ref"]!=request.consumer_ref||binding["query_ref"]!=request.query_ref
        ||binding["policy_ref"]!=request.policy_ref||binding["source_revision_ref"]!=request.next_revision_ref
        ||binding["formal_demand_ref"]!=demand_ref{
        return Err("independent receipt binds a foreign selected query".into());
    }
    let Some(proposition)=d.proposition_ref.as_deref() else{
        return Ok(json!({"status":"held_missing_original_proposition","demand_ref":demand_ref,
            "transition_ref":transition,"formal_premise_paid":false}));
    };
    let checked=persist_authenticated_formal_evidence_tx(&mut tx,&evidence,&locator)
        .map_err(|e|e.to_string())?;
    if !checked.payment().formal_premise_paid{return Err("formal payment inverse mismatch".into());}
    let context=json!({"scope_ref":scope,"transition_ref":transition,"consumer_ref":request.consumer_ref,
        "query_ref":request.query_ref,"policy_ref":request.policy_ref,
        "source_revision_ref":request.next_revision_ref,"demand_ref":demand_ref});
    let wake=crate::source_report_routing_store::record_recursive_formal_wake_context_on_tx(
        &mut tx,&request.consumer_ref,&d.residual_ref,proposition,&evidence.evidence_ref,&locator,
        checker,None,Some(&context))?;
    require_selection_head_tx(&mut tx,request)?;
    tx.commit().map_err(selection_pg)?;
    Ok(json!({"schema":"slr.scoped-selection-formal-execution.v1","transition_ref":transition,
        "demand_ref":demand_ref,"formal_premise_paid":true,"wake":wake,
        "permanent_semantic_admission_paid":false}))
}


/// One original registered demand per bounded pass. The continuation is
/// a deterministic enumeration cursor, NOT a proof/coverage checkpoint.
/// Restart at None to revisit awaiting-referee and newly registered work.
/// Each successful wake is durable in the original wake history.
pub fn advance_scoped_source_selection_formal_next(
    config:&DatabaseConfig,request:&ScopedSourceSelection,after:Option<&str>,
    checker:Option<&dyn Fn(&serde_json::Value)->Result<serde_json::Value,String>>,
)->Result<serde_json::Value,String>{
    use serde_json::json;
    if after.is_some_and(|s|s.trim().is_empty()){return Err("empty formal continuation".into());}
    let mut db=Client::connect(config.database_url(),NoTls).map_err(selection_pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::RepeatableRead)
        .read_only(true).start().map_err(selection_pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='15000ms'").map_err(selection_pg)?;
    let (_,transition,_)=require_selection_head_tx(&mut tx,request)?;
    // Indexable positive incidence; use the original formal decoder on
    // the chosen demand inside the execution transaction, never a copied row.
    let row=tx.query_opt("SELECT d.demand_ref FROM formal_bridge.demand d
        JOIN legal_controversy.proof_obligation o USING(obligation_ref)
        WHERE d.consumer_ref=$1 AND d.source_revision_refs @> ARRAY[$2::text] AND o.is_open
          AND ($3::text IS NULL OR d.demand_ref COLLATE \"C\">$3::text COLLATE \"C\")
        ORDER BY d.demand_ref COLLATE \"C\" LIMIT 1",
        &[&request.consumer_ref,&request.next_revision_ref,&after]).map_err(selection_pg)?;
    tx.commit().map_err(selection_pg)?;
    let Some(row)=row else{return Ok(json!({"transition_ref":transition,
        "status":"registered_formal_pass_exhausted","continuation":null,
        "formal_frontier_closed":false,"late_registration_catchup_required":true}));};
    let id:String=row.get(0);
    let receipt=advance_scoped_source_selection_formal(config,request,&id,checker)?;
    Ok(json!({"transition_ref":transition,"status":"registered_formal_step_observed",
        "continuation":id,"step":receipt,"formal_frontier_closed":false}))
}


/// Advance a ready original numeric H6 key within the selected source
/// scope. The exact original interval and completed H3 producer outcome
/// are mandatory. No caller can supply a readiness or payment flag.
pub fn advance_scoped_source_selection_numeric(
    config:&DatabaseConfig,request:&ScopedSourceSelection,demand_id:i64,
)->Result<serde_json::Value,String>{
    use serde_json::json;
    if demand_id<=0{return Err("invalid numeric demand".into());}
    let mut db=Client::connect(config.database_url(),NoTls).map_err(selection_pg)?;
    let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable)
        .start().map_err(selection_pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(selection_pg)?;
    let (scope,transition,_)=require_selection_head_tx(&mut tx,request)?;
    let rows=tx.query("SELECT DISTINCT i.run_ref,i.document_ref
        FROM execution.slr_native_consumer_source_interval i
        JOIN ingest.generic_source_revision g ON g.source_revision_ref=i.source_revision_ref
        JOIN execution.semantic_parser_source s ON s.run_ref=i.run_ref AND s.document_ref=i.document_ref
        JOIN execution.semantic_pnf_demand d USING(demand_id)
        JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id
        WHERE i.demand_id=$1 AND i.consumer_ref=$2 AND i.query_ref=$3 AND i.policy_ref=$4
          AND i.source_revision_ref=$5 AND g.document_ref=i.document_ref
          AND g.content_digest_ref='sha256:'||i.source_sha256 AND encode(s.content_sha256,'hex')=i.source_sha256
          AND r.run_ref=i.run_ref AND r.document_ref=i.document_ref LIMIT 2",
        &[&demand_id,&request.consumer_ref,&request.query_ref,&request.policy_ref,&request.next_revision_ref])
        .map_err(selection_pg)?;
    if rows.len()!=1{return Err("missing or ambiguous registered successor numeric demand".into());}
    let run:String=rows[0].get(0);let doc:String=rows[0].get(1);
    tx.query_one("SELECT pg_advisory_xact_lock(hashtext($1),hashtext($2))",&[&run,&doc]).map_err(selection_pg)?;
    let receipt=crate::numeric_pnf_identity_audit::advance_registered_native_h6_tx(
        &mut tx,demand_id,&run,&doc,&request.consumer_ref,&request.query_ref,&request.policy_ref)
        .map_err(|e|e.to_string())?;
    require_selection_head_tx(&mut tx,request)?;
    tx.commit().map_err(selection_pg)?;
    Ok(json!({"schema":"slr.scoped-selection-native-numeric-step.v1","scope_ref":scope,
        "transition_ref":transition,"step":receipt,"semantic_admission_paid":false}))
}
