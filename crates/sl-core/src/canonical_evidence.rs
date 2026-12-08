//! Canonical Sprint-2 manifestation envelope.
//!
//! This is deliberately source/provenance structure only. A manifestation may
//! be reviewed or projected elsewhere, but this carrier never creates semantic
//! authority, legal applicability or claim truth.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EvidenceManifestationFamily {
    ZelphHyperfabric,
    Wikidata,
    Wikipedia,
    Oalc,
    LegalAuthority,
    PdfDocument,
    Transcript,
    UserEvidence,
    Other,
}

#[must_use]
pub fn manifestation_ref_for_revision(source_revision_ref: &str) -> String {
    format!("manifestation:{source_revision_ref}")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceManifestation {
    pub manifestation_ref: String,
    pub family: EvidenceManifestationFamily,
    pub source_ref: String,
    pub source_revision_ref: String,
    pub content_digest_ref: String,
    pub acquisition_receipt_ref: String,
    pub candidate_only: bool,
    pub creates_semantic_authority: bool,
    pub applicability_promoted: bool,
    pub claim_truth_promoted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvidenceManifestationError {
    EmptyCoordinate(&'static str),
    MustRemainCandidateOnly,
    PromotionNotAllowed,
}

impl EvidenceManifestation {
    pub fn validate(&self) -> Result<(), EvidenceManifestationError> {
        for (name, value) in [
            ("manifestation_ref", self.manifestation_ref.as_str()),
            ("source_ref", self.source_ref.as_str()),
            ("source_revision_ref", self.source_revision_ref.as_str()),
            ("content_digest_ref", self.content_digest_ref.as_str()),
            ("acquisition_receipt_ref", self.acquisition_receipt_ref.as_str()),
        ] {
            if value.trim().is_empty() {
                return Err(EvidenceManifestationError::EmptyCoordinate(name));
            }
        }
        if !self.candidate_only {
            return Err(EvidenceManifestationError::MustRemainCandidateOnly);
        }
        if self.creates_semantic_authority
            || self.applicability_promoted
            || self.claim_truth_promoted
        {
            return Err(EvidenceManifestationError::PromotionNotAllowed);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(family: EvidenceManifestationFamily) -> EvidenceManifestation {
        EvidenceManifestation {
            manifestation_ref: "manifestation:fixture".into(),
            family,
            source_ref: "source:fixture".into(),
            source_revision_ref: "revision:fixture".into(),
            content_digest_ref: "sha256:fixture".into(),
            acquisition_receipt_ref: "receipt:fixture".into(),
            candidate_only: true,
            creates_semantic_authority: false,
            applicability_promoted: false,
            claim_truth_promoted: false,
        }
    }

    #[test]
    fn one_envelope_accepts_all_sprint2_source_families() {
        for family in [
            EvidenceManifestationFamily::ZelphHyperfabric,
            EvidenceManifestationFamily::Wikidata,
            EvidenceManifestationFamily::Wikipedia,
            EvidenceManifestationFamily::Oalc,
            EvidenceManifestationFamily::LegalAuthority,
            EvidenceManifestationFamily::PdfDocument,
            EvidenceManifestationFamily::Transcript,
            EvidenceManifestationFamily::UserEvidence,
        ] {
            assert!(fixture(family).validate().is_ok());
        }
    }

    #[test]
    fn manifestation_never_promotes_semantics() {
        let mut value = fixture(EvidenceManifestationFamily::Wikidata);
        value.claim_truth_promoted = true;
        assert_eq!(
            value.validate(),
            Err(EvidenceManifestationError::PromotionNotAllowed)
        );
    }

    #[test]
    fn manifestation_requires_exact_revision_and_receipt_coordinates() {
        let mut value = fixture(EvidenceManifestationFamily::Oalc);
        value.source_revision_ref.clear();
        assert_eq!(
            value.validate(),
            Err(EvidenceManifestationError::EmptyCoordinate("source_revision_ref"))
        );

        let mut value = fixture(EvidenceManifestationFamily::Oalc);
        value.acquisition_receipt_ref.clear();
        assert_eq!(
            value.validate(),
            Err(EvidenceManifestationError::EmptyCoordinate(
                "acquisition_receipt_ref"
            ))
        );
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceSourceRevision {
    pub source_revision_ref: String,
    pub manifestation_ref: String,
    pub content_digest_ref: String,
    pub revision_receipt_ref: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvidenceSpanKind {
    TextRange { start_char: u64, end_char: u64 },
    StructuredCoordinate { coordinate_ref: String },
    WholeRevision,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceSpan {
    pub source_revision_ref: String,
    pub span_ref: String,
    pub kind: EvidenceSpanKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceObservation {
    pub observation_ref: String,
    pub source_revision_ref: String,
    pub span: EvidenceSpan,
    pub predicate_ref: String,
    pub value_ref: String,
    pub candidate_only: bool,
    pub creates_semantic_authority: bool,
    pub applicability_promoted: bool,
    pub claim_truth_promoted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvidenceSubstrateError {
    EmptyCoordinate(&'static str),
    InvertedTextRange,
    RevisionMismatch,
    MustRemainCandidateOnly,
    PromotionNotAllowed,
}

impl EvidenceSourceRevision {
    pub fn from_manifestation(
        manifestation: &EvidenceManifestation,
        revision_receipt_ref: impl Into<String>,
    ) -> Result<Self, EvidenceSubstrateError> {
        let revision = Self {
            source_revision_ref: manifestation.source_revision_ref.clone(),
            manifestation_ref: manifestation.manifestation_ref.clone(),
            content_digest_ref: manifestation.content_digest_ref.clone(),
            revision_receipt_ref: revision_receipt_ref.into(),
        };
        revision.validate()?;
        Ok(revision)
    }

    pub fn validate(&self) -> Result<(), EvidenceSubstrateError> {
        for (name, value) in [
            ("source_revision_ref", self.source_revision_ref.as_str()),
            ("manifestation_ref", self.manifestation_ref.as_str()),
            ("content_digest_ref", self.content_digest_ref.as_str()),
            ("revision_receipt_ref", self.revision_receipt_ref.as_str()),
        ] {
            if value.trim().is_empty() {
                return Err(EvidenceSubstrateError::EmptyCoordinate(name));
            }
        }
        Ok(())
    }
}

impl EvidenceSpan {
    pub fn text(
        source_revision_ref: impl Into<String>,
        span_ref: impl Into<String>,
        start_char: u64,
        end_char: u64,
    ) -> Result<Self, EvidenceSubstrateError> {
        if end_char < start_char {
            return Err(EvidenceSubstrateError::InvertedTextRange);
        }
        let span = Self {
            source_revision_ref: source_revision_ref.into(),
            span_ref: span_ref.into(),
            kind: EvidenceSpanKind::TextRange {
                start_char,
                end_char,
            },
        };
        span.validate()?;
        Ok(span)
    }

    pub fn structured(
        source_revision_ref: impl Into<String>,
        span_ref: impl Into<String>,
        coordinate_ref: impl Into<String>,
    ) -> Result<Self, EvidenceSubstrateError> {
        let span = Self {
            source_revision_ref: source_revision_ref.into(),
            span_ref: span_ref.into(),
            kind: EvidenceSpanKind::StructuredCoordinate {
                coordinate_ref: coordinate_ref.into(),
            },
        };
        span.validate()?;
        Ok(span)
    }

    pub fn whole_revision(
        source_revision_ref: impl Into<String>,
        span_ref: impl Into<String>,
    ) -> Result<Self, EvidenceSubstrateError> {
        let span = Self {
            source_revision_ref: source_revision_ref.into(),
            span_ref: span_ref.into(),
            kind: EvidenceSpanKind::WholeRevision,
        };
        span.validate()?;
        Ok(span)
    }

    pub fn validate(&self) -> Result<(), EvidenceSubstrateError> {
        if self.source_revision_ref.trim().is_empty() {
            return Err(EvidenceSubstrateError::EmptyCoordinate("source_revision_ref"));
        }
        if self.span_ref.trim().is_empty() {
            return Err(EvidenceSubstrateError::EmptyCoordinate("span_ref"));
        }
        match &self.kind {
            EvidenceSpanKind::TextRange {
                start_char,
                end_char,
            } if end_char < start_char => Err(EvidenceSubstrateError::InvertedTextRange),
            EvidenceSpanKind::StructuredCoordinate { coordinate_ref }
                if coordinate_ref.trim().is_empty() =>
            {
                Err(EvidenceSubstrateError::EmptyCoordinate("coordinate_ref"))
            }
            _ => Ok(()),
        }
    }
}

impl EvidenceObservation {
    pub fn validate(&self) -> Result<(), EvidenceSubstrateError> {
        for (name, value) in [
            ("observation_ref", self.observation_ref.as_str()),
            ("source_revision_ref", self.source_revision_ref.as_str()),
            ("predicate_ref", self.predicate_ref.as_str()),
            ("value_ref", self.value_ref.as_str()),
        ] {
            if value.trim().is_empty() {
                return Err(EvidenceSubstrateError::EmptyCoordinate(name));
            }
        }
        self.span.validate()?;
        if self.source_revision_ref != self.span.source_revision_ref {
            return Err(EvidenceSubstrateError::RevisionMismatch);
        }
        if !self.candidate_only {
            return Err(EvidenceSubstrateError::MustRemainCandidateOnly);
        }
        if self.creates_semantic_authority
            || self.applicability_promoted
            || self.claim_truth_promoted
        {
            return Err(EvidenceSubstrateError::PromotionNotAllowed);
        }
        Ok(())
    }
}

#[cfg(test)]
mod substrate_tests {
    use super::*;

    #[test]
    fn structured_graph_coordinate_is_not_fabricated_as_text_span() {
        let span = EvidenceSpan::structured(
            "wikidata:Q1:oldid:1",
            "span:wikidata:Q1:P31",
            "wikidata:Q1:P31:Q5",
        )
        .unwrap();
        assert!(matches!(
            span.kind,
            EvidenceSpanKind::StructuredCoordinate { .. }
        ));
    }

    #[test]
    fn text_and_structured_evidence_share_one_span_abi() {
        let text = EvidenceSpan::text("revision:text:1", "span:text:0-10", 0, 10).unwrap();
        let graph = EvidenceSpan::structured(
            "revision:graph:1",
            "span:graph:p31",
            "graph:q1:p31:q5",
        )
        .unwrap();
        assert!(text.validate().is_ok());
        assert!(graph.validate().is_ok());
    }

    #[test]
    fn observation_must_use_span_from_same_revision() {
        let observation = EvidenceObservation {
            observation_ref: "observation:fixture".into(),
            source_revision_ref: "revision:a".into(),
            span: EvidenceSpan::text("revision:b", "span:b", 0, 1).unwrap(),
            predicate_ref: "predicate:fixture".into(),
            value_ref: "value:fixture".into(),
            candidate_only: true,
            creates_semantic_authority: false,
            applicability_promoted: false,
            claim_truth_promoted: false,
        };
        assert_eq!(
            observation.validate(),
            Err(EvidenceSubstrateError::RevisionMismatch)
        );
    }

    #[test]
    fn source_revision_is_derived_from_manifestation_identity() {
        let manifestation = EvidenceManifestation {
            manifestation_ref: "manifestation:revision:fixture".into(),
            family: EvidenceManifestationFamily::Transcript,
            source_ref: "source:fixture".into(),
            source_revision_ref: "revision:fixture".into(),
            content_digest_ref: "sha256:fixture".into(),
            acquisition_receipt_ref: "receipt:acquisition:fixture".into(),
            candidate_only: true,
            creates_semantic_authority: false,
            applicability_promoted: false,
            claim_truth_promoted: false,
        };
        let revision =
            EvidenceSourceRevision::from_manifestation(&manifestation, "receipt:revision:fixture")
                .unwrap();
        assert_eq!(
            revision.source_revision_ref,
            manifestation.source_revision_ref
        );
        assert_eq!(revision.manifestation_ref, manifestation.manifestation_ref);
        assert_eq!(revision.content_digest_ref, manifestation.content_digest_ref);
    }
}

// Consumer-relative representation parity is part of the canonical evidence
// substrate rather than a source-family lane. It consumes explicit admission
// and factorisation receipts and does not promote claim truth.
include!("consumer_parity.rs");

// Bind those generic consumer-relative receipts to projections of one persisted
// Matter/controversy without creating a second Matter or adjudicative state.
// This remains a pure receipt layer: it does not persist or manufacture the
// factorisation/admission evidence referenced by the supplied receipts.
include!("matter_consumer_projection.rs");

    
/// Four-state candidate evidence. The ternary projection is deliberately
/// noninjective: a conflict and a lack of support both map to geometric zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignedEvidenceStatus { Neither, PositiveOnly, NegativeOnly, Both }

impl SignedEvidenceStatus {
    pub const fn from_support(positive: bool, negative: bool) -> Self {
        match (positive, negative) {
            (false, false) => Self::Neither, (true, false) => Self::PositiveOnly,
            (false, true) => Self::NegativeOnly, (true, true) => Self::Both,
        }
    }
    pub const fn coarse_trit(self) -> crate::balanced_ternary::Trit {
        use crate::balanced_ternary::Trit;
        match self { Self::PositiveOnly => Trit::Pos, Self::NegativeOnly => Trit::Neg,
                     Self::Neither | Self::Both => Trit::Zero }
    }
}

/// One declared consumer coordinate, with explicit proposition and predicate.
/// No case labels, fixed axis count, or automatic cross-scope identification.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SignedEvidenceAxis {
    pub consumer_scope_ref: String,
    pub proposition_ref: String,
    pub predicate_ref: String,
}
impl SignedEvidenceAxis {
    fn valid(&self) -> bool {
        [&self.consumer_scope_ref, &self.proposition_ref, &self.predicate_ref]
            .iter().all(|s| !s.trim().is_empty())
    }
}

/// Reference-only contribution to an explicitly selected candidate alignment.
/// The original observation keeps its existing owner; this is not proof payment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedEvidenceContribution {
    pub axis: SignedEvidenceAxis,
    pub alignment_ref: String,
    pub observation_ref: String,
    pub source_revision_ref: String,
    pub span_ref: String,
    pub span_kind: EvidenceSpanKind,
    pub value_ref: String,
    pub sign: crate::balanced_ternary::Trit,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignedEvidenceError {
    InvalidAxis, DuplicateAxis, ForeignAxis, InvalidAlignment,
    InvalidObservation(EvidenceSubstrateError), PredicateMismatch, ConflictingReplay,
}

/// Bounded consumer projection, not an alternative canonical evidence store.
/// Insertions touch one declared axis and one exact alignment; a full chart is
/// an explicit diagnostic projection. Retain both signs and the original inverse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedEvidenceFibre {
    ordered_axes: Vec<SignedEvidenceAxis>,
    axis_members: std::collections::BTreeMap<SignedEvidenceAxis, std::collections::BTreeSet<String>>,
    alignments: std::collections::BTreeMap<String, SignedEvidenceContribution>,
}
impl SignedEvidenceFibre {
    pub fn new(ordered_axes: Vec<SignedEvidenceAxis>) -> Result<Self, SignedEvidenceError> {
        let mut axis_members = std::collections::BTreeMap::new();
        for axis in &ordered_axes {
            if !axis.valid() { return Err(SignedEvidenceError::InvalidAxis); }
            if axis_members.insert(axis.clone(), std::collections::BTreeSet::new()).is_some() {
                return Err(SignedEvidenceError::DuplicateAxis);
            }
        }
        Ok(Self { ordered_axes, axis_members, alignments: std::collections::BTreeMap::new() })
    }

    /// The caller supplies candidate correspondence, never an inferred review.
    /// Zero means a present unresolved contribution, not evidence of either sign.
    /// Return false on exact replay; changed identity or foreign axis has no effect.
    pub fn append_candidate(&mut self, axis: &SignedEvidenceAxis, alignment_ref: &str,
        observation: &EvidenceObservation, sign: crate::balanced_ternary::Trit)
        -> Result<bool, SignedEvidenceError> {
        observation.validate().map_err(SignedEvidenceError::InvalidObservation)?;
        if alignment_ref.trim().is_empty() { return Err(SignedEvidenceError::InvalidAlignment); }
        if !self.axis_members.contains_key(axis) { return Err(SignedEvidenceError::ForeignAxis); }
        if axis.predicate_ref != observation.predicate_ref { return Err(SignedEvidenceError::PredicateMismatch); }
        let contribution = SignedEvidenceContribution {
            axis: axis.clone(), alignment_ref: alignment_ref.into(),
            observation_ref: observation.observation_ref.clone(),
            source_revision_ref: observation.source_revision_ref.clone(),
            span_ref: observation.span.span_ref.clone(),
            span_kind: observation.span.kind.clone(), value_ref: observation.value_ref.clone(), sign,
        };
        if let Some(old) = self.alignments.get(alignment_ref) {
            return if old == &contribution { Ok(false) } else { Err(SignedEvidenceError::ConflictingReplay) };
        }
        self.axis_members.get_mut(axis).expect("checked axis").insert(alignment_ref.into());
        self.alignments.insert(alignment_ref.into(), contribution);
        Ok(true)
    }
    /// Checked withdrawal of an exact retained candidate occurrence, not
    /// subtraction of a proposition's coarse trit. Historical persistence and
    /// source-transition authority remain outside this in-memory projection.
    pub fn withdraw_candidate(&mut self, expected:&SignedEvidenceContribution)
        -> Result<bool,SignedEvidenceError>{
        if !self.axis_members.contains_key(&expected.axis){return Err(SignedEvidenceError::ForeignAxis);}
        match self.alignments.get(&expected.alignment_ref){
            None=>return Ok(false),
            Some(actual) if actual!=expected=>return Err(SignedEvidenceError::ConflictingReplay),
            Some(_)=>(),
        }
        self.axis_members.get_mut(&expected.axis).expect("checked axis").remove(&expected.alignment_ref);
        self.alignments.remove(&expected.alignment_ref);
        Ok(true)
    }
    pub fn inverse(&self, axis: &SignedEvidenceAxis) -> Option<Vec<&SignedEvidenceContribution>> {
        self.axis_members.get(axis).map(|members|
            members.iter().map(|r| &self.alignments[r]).collect())
    }
    pub fn status(&self, axis: &SignedEvidenceAxis) -> Option<SignedEvidenceStatus> {
        use crate::balanced_ternary::Trit;
        let members = self.inverse(axis)?;
        Some(SignedEvidenceStatus::from_support(
            members.iter().any(|r| r.sign == Trit::Pos),
            members.iter().any(|r| r.sign == Trit::Neg)))
    }
    /// Explicit finite chart: retain axis order and conflict/unknown distinctions
    /// via status/inverse, never infer review or an infinite 3-adic object.
    pub fn coarse_chart(&self) -> crate::balanced_ternary::CenteredBigintFibre {
        let trits = self.ordered_axes.iter().map(|a|
            self.status(a).expect("declared axis").coarse_trit()).collect::<Vec<_>>();
        crate::balanced_ternary::CenteredBigintFibre::encode(&trits)
    }
    pub fn axes(&self) -> &[SignedEvidenceAxis] { &self.ordered_axes }
}

#[cfg(test)]
mod signed_evidence_tests {
    use super::*;
    use crate::balanced_ternary::Trit;
    fn axis(scope: &str, prop: &str) -> SignedEvidenceAxis {
        SignedEvidenceAxis { consumer_scope_ref: scope.into(), proposition_ref: prop.into(), predicate_ref: "p".into() }
    }
    fn observation(r: &str, structured: bool) -> EvidenceObservation {
        let revision = format!("revision:{r}");
        let span = if structured {
            EvidenceSpan::structured(revision.clone(), format!("span:{r}"), "structured:coordinate").unwrap()
        } else { EvidenceSpan::text(revision.clone(), format!("span:{r}"), 0, 1).unwrap() };
        EvidenceObservation { observation_ref: format!("observation:{r}"), source_revision_ref: revision,
            span, predicate_ref: "p".into(), value_ref: "candidate-value".into(),
            candidate_only: true, creates_semantic_authority: false, applicability_promoted: false, claim_truth_promoted: false }
    }
    #[test]
    fn all_four_statuses_and_lossy_zero_chart() {
        for positive in [false, true] { for negative in [false, true] {
            let status = SignedEvidenceStatus::from_support(positive, negative);
            assert_eq!(status.coarse_trit().value(), (positive as i8)-(negative as i8));
        }}
        assert_ne!(SignedEvidenceStatus::Neither, SignedEvidenceStatus::Both);
        assert_eq!(SignedEvidenceStatus::Neither.coarse_trit(), SignedEvidenceStatus::Both.coarse_trit());
    }
    #[test]
    fn same_operator_on_text_and_structured_sources_preserves_signed_inverse() {
        for (scope, structured) in [("text-consumer", false), ("structured-consumer", true)] {
            let a = axis(scope, "proposition-a"); let b = axis(scope, "proposition-b");
            let mut f = SignedEvidenceFibre::new(vec![a.clone(), b.clone()]).unwrap();
            let plus = observation("plus", structured); let minus = observation("minus", structured);
            assert_eq!(f.status(&a), Some(SignedEvidenceStatus::Neither));
            assert_eq!(f.append_candidate(&a, "plus-alignment", &plus, Trit::Pos), Ok(true));
            assert_eq!(f.append_candidate(&a, "plus-alignment", &plus, Trit::Pos), Ok(false));
            assert_eq!(f.append_candidate(&a, "minus-alignment", &minus, Trit::Neg), Ok(true));
            assert_eq!(f.status(&a), Some(SignedEvidenceStatus::Both));
            assert_eq!(f.status(&b), Some(SignedEvidenceStatus::Neither));
            assert_eq!(f.coarse_chart().decode(), Some(vec![Trit::Zero, Trit::Zero]));
            assert_eq!(f.inverse(&a).unwrap().len(), 2);
            assert!(f.inverse(&b).unwrap().is_empty());
            let before = f.clone();
            assert_eq!(f.append_candidate(&b, "plus-alignment", &plus, Trit::Pos), Err(SignedEvidenceError::ConflictingReplay));
            assert_eq!(f.append_candidate(&axis("foreign", "proposition-a"), "foreign", &plus, Trit::Pos), Err(SignedEvidenceError::ForeignAxis));
            let mut changed = plus.clone(); changed.value_ref = "changed-value".into();
            assert_eq!(f.append_candidate(&a, "plus-alignment", &changed, Trit::Pos), Err(SignedEvidenceError::ConflictingReplay));
            assert_eq!(f, before);
            assert_eq!(f.status(&axis("foreign", "proposition-a")), None);
        }
    }
}


#[cfg(test)]
mod signed_withdrawal_inverse_tests{
    use super::*;
    use crate::balanced_ternary::Trit;
    #[test]
    fn withdrawal_preserves_distinct_support_and_zero_fibre(){
        let a=SignedEvidenceAxis{consumer_scope_ref:"c".into(),proposition_ref:"p".into(),predicate_ref:"k".into()};
        let mut f=SignedEvidenceFibre::new(vec![a.clone()]).unwrap();
        // Seed exact retained coordinates in the same owner; this is a pure
        // incidence fixture, not a source-authentication specimen.
        for (id,sign) in [("a",Trit::Pos),("b",Trit::Pos),("n",Trit::Neg)]{
            let row=SignedEvidenceContribution{axis:a.clone(),alignment_ref:id.into(),observation_ref:id.into(),
                source_revision_ref:"r".into(),span_ref:"s".into(),span_kind:EvidenceSpanKind::WholeRevision,
                value_ref:"v".into(),sign};
            f.axis_members.get_mut(&a).unwrap().insert(id.into());
            f.alignments.insert(id.into(),row);
        }
        assert_eq!(f.status(&a),Some(SignedEvidenceStatus::Both));
        let old=f.alignments["a"].clone();
        let mut foreign=old.clone();foreign.source_revision_ref="foreign".into();
        assert_eq!(f.withdraw_candidate(&foreign),Err(SignedEvidenceError::ConflictingReplay));
        assert_eq!(f.withdraw_candidate(&old),Ok(true));
        assert_eq!(f.withdraw_candidate(&old),Ok(false));
        assert_eq!(f.status(&a),Some(SignedEvidenceStatus::Both));
        let n=f.alignments["n"].clone();f.withdraw_candidate(&n).unwrap();
        assert_eq!(f.status(&a),Some(SignedEvidenceStatus::PositiveOnly));
        let b=f.alignments["b"].clone();f.withdraw_candidate(&b).unwrap();
        assert_eq!(f.status(&a),Some(SignedEvidenceStatus::Neither));
        assert_eq!(f.inverse(&a).unwrap().len(),0);
    }
}
