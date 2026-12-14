//! Source-bound lowering of the existing DASHI GSD orchestrator's six
//! default decision rules. This is an operational candidate producer, not
//! a scheduler, proof-payment receiver, skill authorizer or new state store.
//! Original source: chboishabba/dashi_agda @ 9f1bbba7f0c11f1bff65991bdb8cb3855984398b,
//! .codex_skill_work/orchestrator/SKILL.md, blob 8eedfce186ae85bd3a96864d4381edf60d2bad17.
//! See docs/roadmap/residual_driven_operational_skills_20261206.md.

use crate::frontier::{ProofFrontier, ResidualStatus};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

pub const ORIGINAL_REVISION: &str = "9f1bbba7f0c11f1bff65991bdb8cb3855984398b";
pub const ORIGINAL_PATH: &str = ".codex_skill_work/orchestrator/SKILL.md";
pub const ORIGINAL_SHA256: &str = "224628de01056dd4dec5a034e76e1bb72648e3d6dacafa8a2eb484feccfbde2d";
const AXES: usize = 7;
const STATES: u8 = 1 << AXES;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ObservationAxis {
    MemoryStaleOrFragmented,
    ArchitectureMissingOrInvalid,
    AlignmentUnknown,
    MilestonesRemain,
    ActiveDefectBlocksProgress,
    TestsOrRuntimeFail,
    ScopeUnclear,
}
impl ObservationAxis {
    pub const ALL: [Self; AXES] = [
        Self::MemoryStaleOrFragmented, Self::ArchitectureMissingOrInvalid,
        Self::AlignmentUnknown, Self::MilestonesRemain, Self::ActiveDefectBlocksProgress,
        Self::TestsOrRuntimeFail, Self::ScopeUnclear,
    ];
    fn bit(self) -> u8 { 1 << (self as u8) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Companion {
    ContextManager,
    ArchitectPlanner,
    RepoAuditor,
    LongRunningDevelopment,
    BugHunter,
    GetShitDone,
}
impl Companion {
    const ALL: [Self; 6] = [
        Self::ContextManager, Self::ArchitectPlanner, Self::RepoAuditor,
        Self::LongRunningDevelopment, Self::BugHunter, Self::GetShitDone,
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::ContextManager => "context-manager",
            Self::ArchitectPlanner => "architect-planner",
            Self::RepoAuditor => "repo-auditor",
            Self::LongRunningDevelopment => "long-running-development",
            Self::BugHunter => "bug-hunter",
            Self::GetShitDone => "get-shit-done",
        }
    }
    fn bit(self) -> u8 { 1 << (self as u8) }
}

/// Unknown does not mean false. Each known value is a caller-supplied
/// observation; this module does not authenticate it.
pub type Observations = [Option<bool>; AXES];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillRoute {
    /// One rule is forced in every compatible complete state.
    Candidate(Companion),
    /// The original source gives several applicable rules and no precedence.
    ConflictingRules(Vec<Companion>),
    /// No rule applies. This does not establish objective completion.
    NoRule,
    /// There is more than one compatible rule set.
    NeedsObservation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteAnalysis {
    pub route: SkillRoute,
    pub compatible_states: usize,
    pub possible_rule_sets: Vec<Vec<Companion>>,
    /// Unique inclusion-minimum set of presently unknown coordinates
    /// sufficient to determine the complete rule set on this finite fibre.
    /// This is not a minimum-cost acquisition policy.
    pub essential_axes: Vec<ObservationAxis>,
    pub unknown_axes: Vec<ObservationAxis>,
}

fn rule_mask(state: u8) -> u8 {
    let on = |axis: ObservationAxis| state & axis.bit() != 0;
    let conditions = [
        on(ObservationAxis::MemoryStaleOrFragmented),
        on(ObservationAxis::ArchitectureMissingOrInvalid),
        on(ObservationAxis::AlignmentUnknown),
        on(ObservationAxis::MilestonesRemain) && !on(ObservationAxis::ActiveDefectBlocksProgress),
        on(ObservationAxis::TestsOrRuntimeFail),
        on(ObservationAxis::ScopeUnclear),
    ];
    conditions.iter().zip(Companion::ALL).fold(0, |mask, (yes, rule)| {
        if *yes { mask | rule.bit() } else { mask }
    })
}

fn rules(mask: u8) -> Vec<Companion> {
    Companion::ALL.into_iter().filter(|r| mask & r.bit() != 0).collect()
}

fn compatible(state: u8, observations: &Observations) -> bool {
    ObservationAxis::ALL.into_iter().all(|axis| {
        observations[axis as usize].map_or(true, |v| v == (state & axis.bit() != 0))
    })
}

/// Exact finite backward requirement calculation: a coordinate is essential
/// iff it has a one-edge collision in the currently compatible subcube.
/// All essential coordinates suffice, by flipping irrelevant axes one at a
/// time along paths within that subcube. Every sufficient coordinate subset
/// must include each witnessed essential coordinate.
pub fn analyse(observations: &Observations) -> RouteAnalysis {
    let fibre: Vec<u8> = (0..STATES).filter(|s| compatible(*s, observations)).collect();
    let masks: BTreeSet<u8> = fibre.iter().map(|s| rule_mask(*s)).collect();
    let unknown_axes: Vec<_> = ObservationAxis::ALL.into_iter()
        .filter(|a| observations[*a as usize].is_none()).collect();
    let essential_axes = unknown_axes.iter().copied().filter(|axis| {
        fibre.iter().any(|s| rule_mask(*s) != rule_mask(*s ^ axis.bit()))
    }).collect();
    let route = if masks.len() != 1 {
        SkillRoute::NeedsObservation
    } else {
        let only = rules(*masks.iter().next().expect("Boolean subcube nonempty"));
        match only.as_slice() {
            [] => SkillRoute::NoRule,
            [one] => SkillRoute::Candidate(*one),
            _ => SkillRoute::ConflictingRules(only.clone()),
        }
    };
    RouteAnalysis {
        route, compatible_states: fibre.len(),
        possible_rule_sets: masks.into_iter().map(rules).collect(),
        essential_axes, unknown_axes,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillBindingError {
    SourceMismatch,
    MissingCoordinate,
    UnknownOrAmbiguousResidual,
    ResidualNotOpen,
}

/// Exact bytes, kept privately so an admitted source cannot be replaced.
/// This recognizes one already-inspected original revision only; it is not
/// a general Markdown compiler, package installer or proof of authorship.
pub struct PinnedOrchestrator<'a> {
    original: &'a [u8],
}

impl<'a> PinnedOrchestrator<'a> {
    pub fn admit(original: &'a [u8]) -> Result<Self, SkillBindingError> {
        if original.len() != 2006 || format!("{:x}", Sha256::digest(original)) != ORIGINAL_SHA256 {
            return Err(SkillBindingError::SourceMismatch);
        }
        Ok(Self { original })
    }
    pub fn original_bytes(&self) -> &'a [u8] { self.original }

    /// Bind the compiled decision to the existing live residual. All supplied
    /// observation and context references remain candidate metadata. Neither
    /// this method nor analyse invokes a tool, closes a residual or grants
    /// execution permission. The existing factory owns independent checks.
    pub fn assess_residual(
        &self,
        frontier: &ProofFrontier,
        residual_ref: &str,
        project_revision_ref: &str,
        context_ref: &str,
        policy_ref: &str,
        observations: &Observations,
    ) -> Result<BoundSkillAssessment, SkillBindingError> {
        if [frontier.consumer_ref.as_str(), frontier.frontier_ref.as_str(),
            residual_ref, project_revision_ref, context_ref, policy_ref]
            .iter().any(|s| s.trim().is_empty()) {
            return Err(SkillBindingError::MissingCoordinate);
        }
        let mut matching = frontier.residuals.iter().filter(|r| r.residual_ref == residual_ref);
        let residual = matching.next().ok_or(SkillBindingError::UnknownOrAmbiguousResidual)?;
        if matching.next().is_some() { return Err(SkillBindingError::UnknownOrAmbiguousResidual); }
        if residual.status != ResidualStatus::Open { return Err(SkillBindingError::ResidualNotOpen); }
        if residual.proposition_ref.trim().is_empty() || residual.producer_class_ref.trim().is_empty() {
            return Err(SkillBindingError::MissingCoordinate);
        }
        Ok(BoundSkillAssessment {
            consumer_ref: frontier.consumer_ref.clone(),
            frontier_ref: frontier.frontier_ref.clone(),
            residual_ref: residual_ref.into(),
            proposition_ref: residual.proposition_ref.clone(),
            producer_class_ref: residual.producer_class_ref.clone(),
            jurisdiction_ref: residual.jurisdiction_ref.clone(),
            authority_requirement_ref: residual.authority_requirement_ref.clone(),
            dependency_refs: residual.dependency_refs.clone(),
            project_revision_ref: project_revision_ref.into(),
            context_ref: context_ref.into(),
            policy_ref: policy_ref.into(),
            source_revision: ORIGINAL_REVISION,
            source_path: ORIGINAL_PATH,
            source_sha256: ORIGINAL_SHA256,
            observations: *observations,
            analysis: analyse(observations),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundSkillAssessment {
    pub consumer_ref: String,
    pub frontier_ref: String,
    pub residual_ref: String,
    pub proposition_ref: String,
    pub producer_class_ref: String,
    pub jurisdiction_ref: Option<String>,
    pub authority_requirement_ref: Option<String>,
    pub dependency_refs: Vec<String>,
    pub project_revision_ref: String,
    pub context_ref: String,
    pub policy_ref: String,
    pub source_revision: &'static str,
    pub source_path: &'static str,
    pub source_sha256: &'static str,
    pub observations: Observations,
    pub analysis: RouteAnalysis,
}
impl BoundSkillAssessment {
    pub const fn dispatch_authorized(&self) -> bool { false }
    pub const fn closes_residual(&self) -> bool { false }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    // Direct reference transcription of the source rules; not the bit-mask
    // implementation under test.
    fn reference(s: u8) -> Vec<Companion> {
        let v = |i: u8| (s >> i) & 1 == 1;
        let mut out = Vec::new();
        if v(0) { out.push(Companion::ContextManager); }
        if v(1) { out.push(Companion::ArchitectPlanner); }
        if v(2) { out.push(Companion::RepoAuditor); }
        if v(3) && !v(4) { out.push(Companion::LongRunningDevelopment); }
        if v(5) { out.push(Companion::BugHunter); }
        if v(6) { out.push(Companion::GetShitDone); }
        out
    }
    #[test]
    fn exhaustive_fibre_and_minimal_observation() {
        for mut code in 0..3usize.pow(AXES as u32) {
            let mut obs = [None; AXES];
            for value in &mut obs {
                *value = match code % 3 { 0 => None, 1 => Some(false), _ => Some(true) };
                code /= 3;
            }
            let result = analyse(&obs);
            let states: Vec<_> = (0..STATES).filter(|s| compatible(*s, &obs)).collect();
            let expected: BTreeSet<_> = states.iter().map(|s| reference(*s)).collect();
            assert_eq!(result.possible_rule_sets.iter().cloned().collect::<BTreeSet<_>>(), expected);
            assert_eq!(result.compatible_states, states.len());
            let unknown = result.unknown_axes.iter().fold(0, |m, a| m | a.bit());
            let essential = result.essential_axes.iter().fold(0, |m, a| m | a.bit());
            for projection in 0..STATES {
                if projection & !unknown != 0 { continue; }
                let mut groups = BTreeMap::new();
                let sufficient = states.iter().all(|s| {
                    let answer = reference(*s);
                    groups.insert(*s & projection, answer.clone())
                        .map_or(true, |old| old == answer)
                });
                assert_eq!(sufficient, essential & projection == essential);
            }
        }
    }
    #[test]
    fn known_no_milestones_makes_blocking_defect_irrelevant() {
        let mut obs = [Some(false); AXES];
        obs[2] = Some(true);
        obs[4] = None;
        let a = analyse(&obs);
        assert_eq!(a.route, SkillRoute::Candidate(Companion::RepoAuditor));
        assert!(a.essential_axes.is_empty());
        assert_eq!(a.compatible_states, 2);
    }
    #[test]
    fn simultaneous_rules_do_not_invent_priority() {
        let mut obs = [Some(false); AXES];
        obs[0] = Some(true);
        obs[5] = Some(true);
        assert_eq!(analyse(&obs).route, SkillRoute::ConflictingRules(vec![
            Companion::ContextManager, Companion::BugHunter]));
        assert_eq!(analyse(&[Some(false); AXES]).route, SkillRoute::NoRule);
        assert_eq!(analyse(&[None; AXES]).route, SkillRoute::NeedsObservation);
    }
    #[test]
    fn unrecognized_source_is_refused() {
        assert!(matches!(PinnedOrchestrator::admit(b"---\nname: orchestrator\n---"),
            Err(SkillBindingError::SourceMismatch)));
    }
    // Optional real-source positive control. Run with an exact original file;
    // not an implicit network fetch or a fabricated skill fixture.
    #[test]
    #[ignore = "requires pinned original DASHI source bytes"]
    fn real_source_round_trip() {
        let path = std::env::var("SLR_GSD_ORIGINAL_SKILL").expect("exact original source path");
        let bytes = std::fs::read(path).expect("read original");
        let admitted = PinnedOrchestrator::admit(&bytes).expect("pinned original matches");
        assert_eq!(admitted.original_bytes(), bytes.as_slice());
        let residual = crate::frontier::ProofResidual {
            residual_ref: "residual:audit".into(), proposition_ref: "prop:audit".into(),
            producer_class_ref: "producer:repo-auditor".into(), jurisdiction_ref: None,
            authority_requirement_ref: Some("independent-review".into()), salience: 1,
            dependency_refs: vec!["source:current".into()], status: ResidualStatus::Open,
        };
        let mut frontier = ProofFrontier {
            consumer_ref: "consumer:project".into(), frontier_ref: "frontier:current".into(),
            residuals: vec![residual], satisfied_payment_refs: vec![],
            contested_coordinate_refs: vec![], authority_blocked_refs: vec![],
            authority: "experimental_candidate_only",
        };
        let mut obs = [Some(false); AXES];
        obs[2] = Some(true);
        let result = admitted.assess_residual(&frontier, "residual:audit",
            "git:current", "context:current", "policy:current", &obs).unwrap();
        assert_eq!(result.analysis.route, SkillRoute::Candidate(Companion::RepoAuditor));
        assert!(!result.dispatch_authorized() && !result.closes_residual());
        frontier.residuals[0].status = ResidualStatus::SatisfiedCandidate;
        assert_eq!(admitted.assess_residual(&frontier, "residual:audit",
            "git:current", "context:current", "policy:current", &obs),
            Err(SkillBindingError::ResidualNotOpen));
    }
}
