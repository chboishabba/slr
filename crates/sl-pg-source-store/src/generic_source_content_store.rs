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
