//! Publicly documented Sona narrative regression, not a production corpus or
//! a new semantic producer. All refs below are fixture-local; none are
//! persisted source-span identities, reviews, or claims of historical truth.
//!
//! Cultural authorship: Cokwe Sona practitioners. Published records:
//! Gerdes, Drawings from Angola: Living Mathematics (2007), pp.10–12;
//! Rambane and Mashige, The role of mathematics and scientific thought in
//! Africa: A Renaissance perspective, pp.194–195, fig.3.
//! DASHI/SLR contribution: candidate validation and negative controls only.
use sensiblaw_core::chronology_contestation::{
    ClaimLeaf, ClaimLeafKind, ClaimReviewState, ChronologyContestationError,
    TemporalAssertion, TemporalForm,
};
use sensiblaw_core::event_discovery::{
    discover_event_join_proposals, EventDiscoveryPolicy, EventJoinObservation,
};

fn temporal(id: &str, statement: &str, form: TemporalForm) -> TemporalAssertion {
    TemporalAssertion {
        temporal_ref: format!("fixture:sona:{id}"),
        form,
        statement_refs: vec![format!("fixture:sona:{statement}")],
        observation_refs: vec![],
        review_ref: None,
        candidate_only: true,
        creates_semantic_authority: false,
        applicability_promoted: false,
        claim_truth_promoted: false,
    }
}
fn claim(id: &str, root: &str, statement: &str, speaker: Option<&str>, kind: ClaimLeafKind) -> ClaimLeaf {
    ClaimLeaf {
        claim_ref: format!("fixture:sona:{id}"),
        proposition_ref: format!("fixture:sona:{root}"),
        kind,
        speaker_ref: speaker.map(|s| format!("fixture:sona:{s}")),
        statement_refs: vec![format!("fixture:sona:{statement}")],
        observation_refs: vec![],
        temporal_refs: vec![],
        scope_refs: vec!["fixture:sona:narrative-internal".into()],
        review_state: ClaimReviewState::Unreviewed,
        review_ref: None,
        candidate_only: true,
        creates_semantic_authority: false,
        applicability_promoted: false,
        claim_truth_promoted: false,
    }
}

#[test]
fn n02_refusal_follows_request_without_invented_calendar_or_causality() {
    let after = temporal("n02:f6:time", "n02:f6", TemporalForm::RelativeAfter {
        event_ref: "fixture:sona:n02:f5".into(),
    });
    let unknown = temporal("n02:f5:calendar", "n02:f5", TemporalForm::Unknown);
    after.validate().unwrap();
    unknown.validate().unwrap();
    assert_ne!(after.form, unknown.form);
    // A suggestion to take the owner instead is a source-reported proposal,
    // not an observed hunt or acceptance of a counterfactual.
    let proposed = claim("n02:f7:claim", "n02:substitute-proposal", "n02:f7",
        Some("n02:Kawa"), ClaimLeafKind::Affirmation);
    proposed.validate().unwrap();
    assert!(proposed.candidate_only && !proposed.claim_truth_promoted);
    let mut illicit = proposed.clone();
    illicit.claim_truth_promoted = true;
    assert_eq!(illicit.validate(), Err(ChronologyContestationError::PromotionNotAllowed));
}

#[test]
fn n03_event_triggered_return_does_not_supply_a_calendar_instant() {
    // The current native chronology carrier has no recurrence variant.
    // Do not encode the reported daily/28-day modes as invented exact dates.
    // Keep the mortality-triggered return as a source claim; its absolute time
    // is unknown. Recurrence itself remains a separate open native mapping.
    let date = temporal("n03:human-return:calendar", "n03:human-return", TemporalForm::Unknown);
    date.validate().unwrap();
    let mut reported = claim("n03:return-at-death:claim", "n03:return-at-death",
        "n03:human-return", Some("n03:God"), ClaimLeafKind::Affirmation);
    reported.temporal_refs.push(date.temporal_ref.clone());
    reported.validate().unwrap();
    assert!(!reported.claim_truth_promoted);
    let mut ungrounded = date.clone();
    ungrounded.statement_refs.clear();
    assert!(matches!(ungrounded.validate(), Err(ChronologyContestationError::EmptyEvidenceAncestry(_))));
}

fn request_observation(id: &str, family: &str) -> EventJoinObservation {
    EventJoinObservation {
        observation_ref: format!("fixture:sona:n04:{id}"),
        statement_refs: vec![format!("fixture:sona:n04:statement:{id}")],
        source_family_ref: family.into(),
        qid_refs: vec![],
        entity_refs: vec!["fixture:sona:n04:Kajama".into(), "fixture:sona:n04:Kumbi".into()],
        temporal_bucket_refs: vec![],
        fingerprint_refs: vec![],
        explicit_cross_reference_refs: vec![],
        user_declared_same_incident_refs: vec![],
    }
}
#[test]
fn n04_shared_actor_pair_does_not_merge_reversed_requests() {
    let first = request_observation("feathers", "fixture:gerdes:p10");
    let second = request_observation("skin", "fixture:gerdes:p10");
    assert!(discover_event_join_proposals(&[first.clone(), second.clone()],
        &EventDiscoveryPolicy::default()).unwrap().is_empty());
    // Even a synthetic cross-source contrast with shared entities alone
    // does not meet the native default's two independent signal-kind gate.
    let mut other = second;
    other.source_family_ref = "fixture:synthetic-other".into();
    assert!(discover_event_join_proposals(&[first, other],
        &EventDiscoveryPolicy::default()).unwrap().is_empty());
}
