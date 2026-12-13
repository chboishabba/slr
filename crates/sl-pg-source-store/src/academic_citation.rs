//! Academic citation occurrence adapter for the existing long-document / M12 spine.
//! A lexical reference match is a candidate, not target identity or support.
//! Bounded grammar: balanced outer parentheses, semicolon-separated literal
//! author/year aliases. Other groups remain unclassified; narrative, numeric,
//! and nested citation grammars need their own provider observations.
use std::collections::{BTreeMap, BTreeSet};
use sensiblaw_core::{canonical_evidence::{EvidenceObservation, EvidenceSpan, EvidenceSpanKind},
    source_ingest::{DocumentRegion, DocumentRegionKind, LongDocumentSource}};
use sha2::{Digest, Sha256};
use crate::{DatabaseConfig, DbNativeParserSnapshot, ExactSourceSpan,
    SourceStatementEnvelope, StatementCandidatePnf, StatementOrigin};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BibliographyAlias {
    pub entry_region_ref: String,
    pub alias: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CitationLinkOrigin {
    LexicalAlias,
    StructuredProvider { receipt_ref: String },
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitationOccurrence {
    pub observation: EvidenceObservation,
    pub origin: CitationLinkOrigin,
    pub body_region_ref: String,
    pub group_start: u64,
    pub group_end: u64,
    pub literal: String,
    pub candidate_entry_refs: Vec<String>,
    // Zero, one, or many lexical candidates; even one is not identity review.
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitationScan {
    pub occurrences: Vec<CitationOccurrence>,
    pub unclassified_groups: usize,
    pub incomplete_regions: Vec<String>,
}
#[derive(Debug, thiserror::Error)]
pub enum AcademicCitationError {
    #[error("invalid academic source or structural region: {0}")]
    InvalidSource(String),
    #[error("canonical source text digest differs")]
    DigestMismatch,
    #[error("source region missing or outside canonical text: {0}")]
    InvalidRegion(String),
    #[error("body and bibliography regions overlap")]
    OverlappingRegions,
    #[error("empty alias or duplicated requested body region")]
    InvalidSelection,
    #[error("source store: {0}")]
    Store(#[from] crate::GenericSourceContentStoreError),
    #[error("checked PNF reentry: {0}")]
    Reentry(#[from] crate::DbStatementPnfCheckedError),
    #[error("statement persistence: {0}")]
    StatementStore(#[from] crate::StatementTraceStoreError),
    #[error("candidate persistence: {0}")]
    CandidateStore(#[from] crate::CandidatePnfStoreError),
}
fn digest(text: &str) -> String {
    format!("sha256:{:x}", Sha256::digest(text.as_bytes()))
}
fn key(parts: &[&str]) -> String {
    let mut h = Sha256::new();
    for part in parts {
        h.update((part.len() as u64).to_be_bytes());
        h.update(part.as_bytes());
    }
    format!("sha256:{:x}", h.finalize())
}
fn normalize(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn range(r: &DocumentRegion, chars: &[char]) -> Result<(usize, usize), AcademicCitationError> {
    let a = usize::try_from(r.start_char).ok();
    let b = usize::try_from(r.end_char).ok();
    match (a,b) {
        (Some(a),Some(b)) if a < b && b <= chars.len() => Ok((a,b)),
        _ => Err(AcademicCitationError::InvalidRegion(r.region_ref.clone())),
    }
}
fn checked_text(doc: &LongDocumentSource, text: &str) -> Result<Vec<char>, AcademicCitationError> {
    doc.validate().map_err(|e| AcademicCitationError::InvalidSource(format!("{e:?}")))?;
    if digest(text) != doc.ingest.content_digest_ref { return Err(AcademicCitationError::DigestMismatch); }
    let chars: Vec<char> = text.chars().collect();
    for r in &doc.regions { range(r, &chars)?; }
    Ok(chars)
}
fn find_region<'a>(doc: &'a LongDocumentSource, id: &str) -> Result<&'a DocumentRegion, AcademicCitationError> {
    doc.regions.iter().find(|r| r.region_ref == id)
        .ok_or_else(|| AcademicCitationError::InvalidRegion(id.to_owned()))
}
fn overlaps(a: (usize,usize), b: (usize,usize)) -> bool { a.0 < b.1 && b.0 < a.1 }

/// Scan only explicitly selected body regions against explicitly anchored
/// bibliography aliases. No fabricated bibliography parsing or target identity.
/// Unicode scalar offsets, not UTF-8 byte offsets. No text normalization changes
/// source spans. All top-level parenthetical groups are accounted for.
pub fn scan_academic_citations(
    doc: &LongDocumentSource, canonical_text: &str, body: &[String],
    aliases: &[BibliographyAlias],
) -> Result<CitationScan, AcademicCitationError> {
    let chars = checked_text(doc, canonical_text)?;
    let mut index: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut entries = Vec::new();
    for alias in aliases {
        let r = find_region(doc, &alias.entry_region_ref)?;
        entries.push(range(r, &chars)?);
        let normalized = normalize(&alias.alias);
        if normalized.is_empty() { return Err(AcademicCitationError::InvalidSelection); }
        index.entry(normalized).or_default().insert(alias.entry_region_ref.clone());
    }
    let mut scan = CitationScan { occurrences: vec![], unclassified_groups: 0, incomplete_regions: vec![] };
    let mut selected = Vec::new();
    for id in body {
        let r = find_region(doc, id)?;
        let bounds = range(r, &chars)?;
        if selected.iter().any(|b| overlaps(*b,bounds)) {
            return Err(AcademicCitationError::InvalidSelection);
        }
        selected.push(bounds);
        if entries.iter().any(|b| overlaps(*b,bounds)) {
            return Err(AcademicCitationError::OverlappingRegions);
        }
        let (start,end) = bounds;
        let mut depth = 0usize;
        let mut opening = start;
        let mut item_start = start;
        let mut items = Vec::new();
        let mut incomplete = false;
        for i in start..end {
            match chars[i] {
                '(' => {
                    if depth == 0 { opening = i; item_start = i+1; items.clear(); }
                    depth += 1;
                }
                ';' if depth == 1 => { items.push((item_start,i)); item_start=i+1; }
                ')' if depth == 0 => { incomplete=true; }
                ')' => {
                    depth -= 1;
                    if depth != 0 { continue; }
                    items.push((item_start,i));
                    let mut group_matched = false;
                    for &(mut a,mut b) in &items {
                        while a < b && chars[a].is_whitespace() { a+=1; }
                        while a < b && chars[b-1].is_whitespace() { b-=1; }
                        if a == b { continue; }
                        let literal: String = chars[a..b].iter().collect();
                        let matches = index.get(&normalize(&literal));
                        group_matched |= matches.is_some();
                        let candidate_entry_refs = matches.map(|m| m.iter().cloned().collect()).unwrap_or_default();
                        scan.occurrences.push(make_occurrence(doc, id, (opening,i+1), (a,b),
                            literal, candidate_entry_refs, CitationLinkOrigin::LexicalAlias)?);
                    }
                    if !group_matched { scan.unclassified_groups+=1; }
                }
                _ => {}
            }
        }
        if depth != 0 || incomplete { scan.incomplete_regions.push(id.clone()); }
    }
    Ok(scan)
}

fn make_occurrence(doc: &LongDocumentSource, body_ref: &str,
    group: (usize,usize), item: (usize,usize), literal: String,
    candidate_entry_refs: Vec<String>, origin: CitationLinkOrigin,
) -> Result<CitationOccurrence, AcademicCitationError> {
    let revision = &doc.ingest.source_revision_ref;
    let span_id = key(&["academic-citation-span:v1",&doc.ingest.source_ref,revision,
        &doc.ingest.content_digest_ref,&item.0.to_string(),&item.1.to_string()]);
    let span = EvidenceSpan::text(revision.clone(),span_id.clone(),item.0 as u64,item.1 as u64)
        .map_err(|e| AcademicCitationError::InvalidSource(format!("{e:?}")))?;
    let observation = EvidenceObservation {
        observation_ref: key(&["academic-parenthetical-item:v1",&span_id]),
        source_revision_ref: revision.clone(), span,
        predicate_ref: "candidate:academic-citation-marker".into(),
        value_ref: key(&["literal:v1",&literal]),
        candidate_only:true, creates_semantic_authority:false,
        applicability_promoted:false, claim_truth_promoted:false,
    };
    observation.validate().map_err(|e| AcademicCitationError::InvalidSource(format!("{e:?}")))?;
    Ok(CitationOccurrence { observation, origin, body_region_ref:body_ref.into(),
        group_start:group.0 as u64,group_end:group.1 as u64,literal,candidate_entry_refs })
}

/// Structured providers (e.g. JATS bibr xref or TEI bibl ref) retain the
/// originating marker, bibliographic anchors and provider receipt. A provider
/// adapter must first map its own coordinates onto the exact canonical text;
/// this function validates those coordinates, not the provider's semantics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderCitationAnchor {
    pub body_region_ref: String,
    pub start_char: u64,
    pub end_char: u64,
    pub group_start: u64,
    pub group_end: u64,
    pub entry_region_refs: Vec<String>,
    pub provider_receipt_ref: String,
}
pub fn bind_provider_citations(doc: &LongDocumentSource, canonical_text: &str,
    anchors: &[ProviderCitationAnchor],
) -> Result<Vec<CitationOccurrence>, AcademicCitationError> {
    let chars = checked_text(doc,canonical_text)?;
    let mut out = Vec::with_capacity(anchors.len());
    for anchor in anchors {
        let body = range(find_region(doc,&anchor.body_region_ref)?,&chars)?;
        let a=usize::try_from(anchor.start_char).map_err(|_| AcademicCitationError::InvalidSelection)?;
        let b=usize::try_from(anchor.end_char).map_err(|_| AcademicCitationError::InvalidSelection)?;
        let ga=usize::try_from(anchor.group_start).map_err(|_| AcademicCitationError::InvalidSelection)?;
        let gb=usize::try_from(anchor.group_end).map_err(|_| AcademicCitationError::InvalidSelection)?;
        if !(body.0 <= ga && ga <= a && a < b && b <= gb && gb <= body.1)
            || anchor.provider_receipt_ref.trim().is_empty() {
            return Err(AcademicCitationError::InvalidSelection);
        }
        let mut entries=BTreeSet::new();
        for entry in &anchor.entry_region_refs {
            if overlaps(body,range(find_region(doc,entry)?,&chars)?) {
                return Err(AcademicCitationError::OverlappingRegions);
            }
            entries.insert(entry.clone());
        }
        out.push(make_occurrence(doc,&anchor.body_region_ref,(ga,gb),(a,b),
            chars[a..b].iter().collect(),entries.into_iter().collect(),
            CitationLinkOrigin::StructuredProvider { receipt_ref:anchor.provider_receipt_ref.clone() })?);
    }
    Ok(out)
}

/// Candidate statement attachment is based on full group containment, not
/// a nearest-sentence heuristic. Zero or multiple candidates remain explicit.
/// Reusing the canonical statement identity avoids duplicate intake/reentry
/// statements. Attachment never asserts the intended evidential obligation.
pub fn candidate_citing_statements(doc: &LongDocumentSource, canonical_text: &str,
    document_ref: &str, occurrence: &CitationOccurrence,
) -> Result<Vec<SourceStatementEnvelope>, AcademicCitationError> {
    let chars=checked_text(doc,canonical_text)?;
    let bounds=range(find_region(doc,&occurrence.body_region_ref)?,&chars)?;
    occurrence.observation.validate()
        .map_err(|e| AcademicCitationError::InvalidSource(format!("{e:?}")))?;
    let (a,b)=match &occurrence.observation.span.kind {
        EvidenceSpanKind::TextRange { start_char,end_char } =>
            (usize::try_from(*start_char).map_err(|_| AcademicCitationError::InvalidSelection)?,
             usize::try_from(*end_char).map_err(|_| AcademicCitationError::InvalidSelection)?),
        _=>return Err(AcademicCitationError::InvalidSelection),
    };
    let ga=usize::try_from(occurrence.group_start).map_err(|_| AcademicCitationError::InvalidSelection)?;
    let gb=usize::try_from(occurrence.group_end).map_err(|_| AcademicCitationError::InvalidSelection)?;
    if document_ref.trim().is_empty()
        || occurrence.observation.source_revision_ref != doc.ingest.source_revision_ref
        || !(bounds.0 <= ga && ga <= a && a < b && b <= gb && gb <= bounds.1)
        || chars[a..b].iter().collect::<String>() != occurrence.literal {
        return Err(AcademicCitationError::InvalidSelection);
    }
    let canonical=make_occurrence(doc,&occurrence.body_region_ref,(ga,gb),(a,b),
        occurrence.literal.clone(),occurrence.candidate_entry_refs.clone(),occurrence.origin.clone())?;
    if canonical.observation != occurrence.observation {
        return Err(AcademicCitationError::InvalidSelection);
    }
    for entry in &occurrence.candidate_entry_refs {
        if overlaps(bounds,range(find_region(doc,entry)?,&chars)?) {
            return Err(AcademicCitationError::OverlappingRegions);
        }
    }
    let mut out=Vec::new();
    for region in doc.regions.iter().filter(|r| r.kind==DocumentRegionKind::Sentence) {
        let (i,j)=range(region,&chars)?;
        if bounds.0 <= i && i <= ga && gb <= j && j <= bounds.1 {
            out.push(statement_for_region(doc,document_ref,region,&chars,StatementOrigin::InitialIntake)?);
        }
    }
    Ok(out)
}

fn statement_for_region(doc: &LongDocumentSource, document_ref: &str,
    region: &DocumentRegion, chars: &[char], origin: StatementOrigin,
) -> Result<SourceStatementEnvelope, AcademicCitationError> {
    if region.kind != DocumentRegionKind::Sentence || document_ref.trim().is_empty() {
        return Err(AcademicCitationError::InvalidRegion(region.region_ref.clone()));
    }
    let (a,b)=range(region,chars)?;
    let mut statement=SourceStatementEnvelope {
        statement_ref:String::new(),document_ref:document_ref.into(),
        source_revision_ref:doc.ingest.source_revision_ref.clone(),
        span:ExactSourceSpan { span_ref:region.region_ref.clone(),
            start_char:u32::try_from(a).map_err(|_| AcademicCitationError::InvalidRegion(region.region_ref.clone()))?,
            end_char:u32::try_from(b).map_err(|_| AcademicCitationError::InvalidRegion(region.region_ref.clone()))? },
        literal_text:chars[a..b].iter().collect(),origin,
        candidate_only:true,creates_semantic_authority:false,
        applicability_promoted:false,claim_truth_promoted:false,
    };
    statement.statement_ref=crate::canonical_statement_ref(&statement);
    Ok(statement)
}

/// Candidate research re-entry from a *selected* target sentence. The target
/// resolution and obligation-specific warrant remain external review work.
/// The existing M12 checked compiler reopens actual persisted parser evidence.
/// The same target can be compiled once and referenced from many citation uses.
pub fn compile_academic_reentry_checked(
    config: &DatabaseConfig, snapshot: &DbNativeParserSnapshot,
    target: &LongDocumentSource, target_region_ref: &str,
) -> Result<StatementCandidatePnf, AcademicCitationError> {
    let (stored, text) = crate::load_generic_text_source(config,&target.ingest.source_revision_ref)?;
    if stored.source_ref != target.ingest.source_ref
        || stored.source_revision_ref != target.ingest.source_revision_ref
        || stored.content_digest_ref != target.ingest.content_digest_ref {
        return Err(AcademicCitationError::InvalidSource("stored target identity mismatch".into()));
    }
    let chars = checked_text(target,&text)?;
    let region = find_region(target,target_region_ref)?;
    let statement=statement_for_region(target,&stored.document_ref,region,&chars,StatementOrigin::ResearchReentry)?;
    let (compiled,_) = crate::compile_db_statement_pnf_checked(config,snapshot,statement)?;
    Ok(compiled)
}

/// Persist checked target re-entry through the existing immutable statement and
/// candidate batch stores. A failed second stage leaves at most the candidate
/// statement (safe to resume), never a support receipt. No network acquisition.
pub fn persist_academic_reentry_checked(
    config: &DatabaseConfig, snapshot: &DbNativeParserSnapshot,
    target: &LongDocumentSource, target_region_ref: &str,
) -> Result<crate::PersistedCandidatePnfBatch, AcademicCitationError> {
    let compiled=compile_academic_reentry_checked(config,snapshot,target,target_region_ref)?;
    crate::persist_source_statement(config,&compiled.statement)?;
    Ok(crate::persist_statement_candidate_pnf(config,&compiled)?)
}

/// A demand retains its own citation use and obligation. Its target selection
/// reference is a candidate selection, not a support or authority receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcademicReentryDemand {
    pub citing_occurrence_ref: String,
    pub citing_statement_ref: String,
    pub bibliography_entry_ref: String,
    pub obligation_ref: String,
    pub target_source_revision_ref: String,
    pub target_region_ref: String,
    pub selection_ref: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcademicReentryUse {
    pub demand: AcademicReentryDemand,
    pub target_statement_ref: String,
    pub target_candidate_batch_ref: String,
}

/// For one pinned source and parser run, share target compilation/persistence,
/// without coalescing the demands. A failure is returned, not turned into
/// negative support. Existing immutable store receipts allow safe retry.
/// No review or truth promotion is possible from the returned candidate use.
pub fn persist_academic_reentry_uses_checked(
    config: &DatabaseConfig, snapshot: &DbNativeParserSnapshot,
    target: &LongDocumentSource, demands: &[AcademicReentryDemand],
) -> Result<Vec<AcademicReentryUse>, AcademicCitationError> {
    // Validate all demand coordinates before any write.
    target.validate().map_err(|e| AcademicCitationError::InvalidSource(format!("{e:?}")))?;
    for d in demands {
        if [&d.citing_occurrence_ref,&d.citing_statement_ref,&d.bibliography_entry_ref,
            &d.obligation_ref,&d.target_region_ref,&d.selection_ref]
            .iter().any(|value| value.trim().is_empty())
            || d.target_source_revision_ref != target.ingest.source_revision_ref
            || find_region(target,&d.target_region_ref)?.kind != DocumentRegionKind::Sentence {
            return Err(AcademicCitationError::InvalidSelection);
        }
    }
    let mut shared: BTreeMap<String,(String,String)>=BTreeMap::new();
    let mut uses=Vec::with_capacity(demands.len());
    for d in demands {
        let refs=if let Some(refs)=shared.get(&d.target_region_ref) {
            refs.clone()
        } else {
            let p=persist_academic_reentry_checked(config,snapshot,target,&d.target_region_ref)?;
            let refs=(p.statement_ref,p.batch_ref);
            shared.insert(d.target_region_ref.clone(),refs.clone());
            refs
        };
        uses.push(AcademicReentryUse { demand:d.clone(),target_statement_ref:refs.0,
            target_candidate_batch_ref:refs.1 });
    }
    Ok(uses)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sensiblaw_core::source_ingest::{SourceIngestEnvelope,SourceFamily,IngestRoleClass};
    fn fixture(text: &str, boundary: usize) -> LongDocumentSource {
        let revision="rev:test";
        let r=|id:&str,a:usize,b:usize| DocumentRegion { region_ref:id.into(),
            source_revision_ref:revision.into(),parent_region_ref:None,kind:DocumentRegionKind::Paragraph,
            start_char:a as u64,end_char:b as u64 };
        LongDocumentSource { ingest:SourceIngestEnvelope { source_ref:"work:test".into(),
            source_revision_ref:revision.into(),provider_ref:"fixture".into(),family:SourceFamily::Document,
            role_class:IngestRoleClass::ContentSource,content_digest_ref:digest(text),
            acquisition_receipt_ref:"fixture".into(),media_type_ref:"text/plain".into(),
            candidate_only:true,creates_semantic_authority:false,applicability_promoted:false,claim_truth_promoted:false },
            title:None,edition_ref:None,regions:vec![r("body",0,boundary),r("ref",boundary,text.chars().count())] }
    }
    #[test]
    fn exact_unicode_multi_citation_and_unclassified() {
        let body="évidence (Gore & Miller, 2024; Eady et al., 2021) (not evidence).";
        let text=format!("{body}\nBibliography");
        let doc=fixture(&text,body.chars().count());
        let alias=BibliographyAlias{entry_region_ref:"ref".into(),alias:"Gore & Miller, 2024".into()};
        let scan=scan_academic_citations(&doc,&text,&["body".into()],&[alias]).unwrap();
        assert_eq!(scan.occurrences.len(),3);
        assert_eq!(scan.occurrences[0].literal,"Gore & Miller, 2024");
        assert_eq!(scan.occurrences[0].candidate_entry_refs,vec!["ref".to_owned()]);
        assert!(scan.occurrences[1].candidate_entry_refs.is_empty());
        assert_eq!(scan.occurrences[0].group_start,9);
        assert_eq!(scan.unclassified_groups,1);
        assert!(scan.occurrences.iter().all(|o| !o.observation.claim_truth_promoted));
    }
    #[test]
    fn reject_wrong_digest_and_overlap() {
        let text="(A, 2020)\nReference";
        let doc=fixture(text,9);
        assert!(matches!(scan_academic_citations(&doc,"wrong",&[],&[]),Err(AcademicCitationError::DigestMismatch)));
        let alias=BibliographyAlias{entry_region_ref:"body".into(),alias:"A, 2020".into()};
        assert!(matches!(scan_academic_citations(&doc,text,&["body".into()],&[alias]),Err(AcademicCitationError::OverlappingRegions)));
    }
    #[test]
    fn retain_unclosed_and_duplicate_aliases() {
        let body="(A, 2020) (broken";
        let text=format!("{body}\nBibliography");
        let mut doc=fixture(&text,body.chars().count());
        let mut other=doc.regions[1].clone(); other.region_ref="ref2".into(); doc.regions.push(other);
        let aliases=["ref","ref2"].map(|id| BibliographyAlias{entry_region_ref:id.into(),alias:"A, 2020".into()});
        let scan=scan_academic_citations(&doc,&text,&["body".into()],&aliases).unwrap();
        assert_eq!(scan.incomplete_regions,vec!["body".to_owned()]);
        assert_eq!(scan.occurrences[0].candidate_entry_refs.len(),2);
    }

    #[test]
    fn provider_link_and_statement_scope_are_separate() {
        let body="One claim [1,2]. Another.";
        let text=format!("{body}\nReference");
        let mut doc=fixture(&text,body.chars().count());
        let mut sentence=doc.regions[0].clone();
        sentence.region_ref="sentence1".into();
        sentence.kind=DocumentRegionKind::Sentence;
        sentence.end_char=16;
        doc.regions.push(sentence);
        let anchor=ProviderCitationAnchor {body_region_ref:"body".into(),start_char:10,end_char:15,
            group_start:10,group_end:15,entry_region_refs:vec!["ref".into()],
            provider_receipt_ref:"tei-fixture".into()};
        let rows=bind_provider_citations(&doc,&text,&[anchor.clone()]).unwrap();
        assert_eq!(rows[0].literal,"[1,2]");
        let candidates=candidate_citing_statements(&doc,&text,"doc:test",&rows[0]).unwrap();
        assert_eq!(candidates.len(),1);
        assert_eq!(candidates[0].span.span_ref,"sentence1");
        let mut broken=anchor; broken.end_char=100;
        assert!(bind_provider_citations(&doc,&text,&[broken]).is_err());
        let mut altered=rows[0].clone(); altered.literal="changed".into();
        assert!(candidate_citing_statements(&doc,&text,"doc:test",&altered).is_err());
    }
}
