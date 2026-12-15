use sensiblaw_governed_legal_provider::{ProviderOperation as Op, ResolutionStage as Stage};

#[test]
fn historical_operation_projection_extends_to_modern_native_providers() {
    let citation = || "[2026] HCA 19".to_owned();
    let cases = [
        (Stage::Persisted { source_revision_ref: "rev:1".into() }, Some(Op::LocalLookup)),
        (Stage::OalcExactMnc { citation: citation() }, Some(Op::CorpusExactMediumNeutralCitationLookup)),
        (Stage::OfficialHighCourt { citation: citation(), reference: None }, Some(Op::OfficialExactMediumNeutralCitationLookup)),
        (Stage::OfficialFederalCourt { citation: citation(), reference: None }, Some(Op::OfficialExactMediumNeutralCitationLookup)),
        (Stage::ExplicitAustLII { reference: "reference".into() }, Some(Op::ExplicitReference)),
        (Stage::JadeExactMnc { citation: citation() }, Some(Op::ExactMediumNeutralCitationLookup)),
        (Stage::DeterministicMncToAustLII { citation: citation() }, Some(Op::DeterministicMediumNeutralCitationLowering)),
        (Stage::AustLIIReferenceSearch { citation: citation() }, Some(Op::TextReferenceSearch)),
        (Stage::Unresolved, None),
    ];
    for (stage, expected) in cases {
        assert_eq!(stage.operation(), expected);
    }
}
