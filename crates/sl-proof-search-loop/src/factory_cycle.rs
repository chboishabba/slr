//! General work-cycle weld for the existing candidate proof frontier.
//!
//! Golden source: DASHI.Interop.AutomatedFactoryAttemptWeldExact (Agda #1566).
//! Uses the existing frontier selector and candidate transition, not a second
//! scheduler. Production ports must bind to authenticated source, admission,
//! verifier and journal owners. This module does not create those authorities.
//! In particular an adapter's "verified" status never pays a formal theorem.

use crate::frontier::{select_frontier_move, FrontierCandidateMove, ProofFrontier};
use crate::transition::{apply_assessments, classify_frontier, ResearchTermination,
    ResidualAssessment, ResidualAssessmentKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttemptKey {
    pub objective: String,
    pub frontier: String,
    pub context: String,
    pub action: String,
    pub policy: String,
    pub attempt: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkKind { Think, Look, Test, Act }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextSlice {
    pub context_ref: String,
    pub source_refs: Vec<String>,
    pub proof_refs: Vec<String>,
    pub retained_residual_refs: Vec<String>,
    pub reopening_refs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkProposal {
    pub candidate: FrontierCandidateMove,
    pub context: ContextSlice,
    pub kind: WorkKind,
    pub actor_ref: String,
    pub executor_ref: String,
    pub scope_ref: String,
    pub input_artifact_ref: String,
    pub acceptance_ref: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared {
    pub key: AttemptKey,
    pub proposal: WorkProposal,
    pub admission_ref: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Observation {
    pub key: AttemptKey,
    pub artifact_ref: String,
    pub observation_ref: String,
    pub artifact_digest: String,
    pub environment_ref: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffectResult {
    Observed(Observation),
    Unknown(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckStatus { Verified, Refuted, Unresolved, OutOfDomain }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedCheck {
    pub observation: Observation,
    pub acceptance_ref: String,
    pub verifier_ref: String,
    pub receipt_ref: String,
    pub status: CheckStatus,
    // Explicit consumer-relative candidate payments, not proof authority.
    pub satisfied_targets: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    Ready,
    Pending(Prepared),
    Held { prepared: Prepared, reason: String },
    Observed { prepared: Prepared, observation: Observation },
    Rejected { prepared: Prepared, check: ScopedCheck },
    Accepted { prepared: Prepared, check: ScopedCheck },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Campaign {
    pub objective_ref: String,
    pub policy_ref: String,
    pub sequence: u64,
    pub frontier: ProofFrontier,
    pub phase: Phase,
    pub used_attempts: BTreeSet<String>,
    pub accepted_cycles: u64,
    pub rejected_cycles: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FactoryError {
    Invalid(&'static str),
    Port(String),
    Journal(String),
    StaleOrUnknownCommit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop {
    Progress,
    Held(String),
    NeedsVerification,
    NoEligibleWork,
    Frontier(ResearchTermination),
    Budget,
}

/// Implement in the existing canonical PG owner. CAS must compare the full
/// expected state or equivalent authenticated version; persist next state and
/// immutable transition evidence atomically. Ok(true) means definitely
/// committed; false/error/unknown must not confer a dispatch licence.
pub trait FactoryJournal {
    fn load(&mut self) -> Result<Campaign, String>;
    fn compare_and_swap(&mut self, expected: &Campaign, next: &Campaign)
        -> Result<bool, String>;
}

/// Trusted host boundary, never a public JSON assertion-to-authority API.
/// Orient and admit have no effects. Dispatch is the sole new effect edge;
/// reconcile and verify are read-only with respect to the actor's effect.
/// Adapter may return Unknown even if a remote mutation actually committed.
pub trait FactoryPorts {
    fn orient(&mut self, state: &Campaign) -> Result<Vec<WorkProposal>, String>;
    fn admit(&mut self, key: &AttemptKey, proposal: &WorkProposal) -> Result<String, String>;
    fn dispatch(&mut self, prepared: &Prepared) -> EffectResult;
    fn reconcile(&mut self, prepared: &Prepared) -> EffectResult;
    fn verify(&mut self, prepared: &Prepared, observation: &Observation)
        -> Result<ScopedCheck, String>;
}

fn nonempty(s: &str) -> bool { !s.trim().is_empty() }
fn unique_refs(values: &[String]) -> bool {
    values.iter().all(|v| nonempty(v)) &&
        values.iter().collect::<BTreeSet<_>>().len() == values.len()
}
fn valid_proposal(state: &Campaign, p: &WorkProposal) -> bool {
    let c = &p.context;
    let m = &p.candidate;
    [c.context_ref.as_str(), m.move_.move_ref.as_str(), p.actor_ref.as_str(),
        p.executor_ref.as_str(), p.scope_ref.as_str(), p.input_artifact_ref.as_str(),
        p.acceptance_ref.as_str()].iter().all(|s| nonempty(s))
        && !c.source_refs.is_empty() && unique_refs(&c.source_refs)
        && unique_refs(&c.proof_refs) && unique_refs(&c.reopening_refs)
        && unique_refs(&c.retained_residual_refs)
        && unique_refs(&m.target_residual_refs)
        && state.frontier.residuals.iter().all(|r|
            c.retained_residual_refs.contains(&r.residual_ref))
        && m.target_residual_refs.iter().all(|r| c.retained_residual_refs.contains(r))
}

fn exact_observation(p: &Prepared, o: &Observation) -> bool {
    p.key == o.key &&
        [o.artifact_ref.as_str(), o.observation_ref.as_str(), o.artifact_digest.as_str(),
         o.environment_ref.as_str()].iter().all(|s| nonempty(s))
}

fn exact_check(p: &Prepared, o: &Observation, c: &ScopedCheck) -> bool {
    c.observation == *o && exact_observation(p, o)
        && c.acceptance_ref == p.proposal.acceptance_ref
        && nonempty(&c.verifier_ref) && nonempty(&c.receipt_ref)
        && c.verifier_ref != p.proposal.actor_ref
        && unique_refs(&c.satisfied_targets)
        && c.satisfied_targets.iter().all(|r| p.proposal.candidate.target_residual_refs.contains(r))
        && (c.status == CheckStatus::Verified || c.satisfied_targets.is_empty())
}

fn commit<J: FactoryJournal>(journal: &mut J, old: &Campaign, mut next: Campaign)
    -> Result<Campaign, FactoryError> {
    next.sequence = old.sequence.checked_add(1).ok_or(FactoryError::Invalid("sequence overflow"))?;
    match journal.compare_and_swap(old, &next) {
        Ok(true) => Ok(next),
        Ok(false) => Err(FactoryError::StaleOrUnknownCommit),
        Err(e) => Err(FactoryError::Journal(e)),
    }
}

fn settle_effect<J: FactoryJournal>(journal: &mut J, state: &Campaign, p: Prepared,
    effect: EffectResult) -> Result<Stop, FactoryError> {
    let mut next = state.clone();
    let result = match effect {
        EffectResult::Observed(o) if exact_observation(&p, &o) => {
            next.phase = Phase::Observed { prepared: p, observation: o };
            Stop::Progress
        }
        effect => {
            let reason = match effect {
                EffectResult::Unknown(s) if nonempty(&s) => s,
                _ => "missing or mismatched effect receipt".into(),
            };
            next.phase = Phase::Held { prepared: p, reason: reason.clone() };
            Stop::Held(reason)
        }
    };
    commit(journal, state, next)?;
    Ok(result)
}

fn same_coordinates(state: &Campaign, p: &Prepared) -> bool {
    p.key.objective == state.objective_ref && p.key.frontier == state.frontier.frontier_ref
        && p.key.policy == state.policy_ref && p.key.context == p.proposal.context.context_ref
        && p.key.action == p.proposal.candidate.move_.move_ref
        && state.used_attempts.contains(&p.key.attempt)
        && nonempty(&p.admission_ref)
}

/// One transition. In Ready the CAS winner alone calls dispatch. A loaded
/// Pending means crash window / unknown commit and is *never* resubmitted.
/// Held attempts may only reconcile. A failed post-dispatch CAS similarly
/// leaves the durable Pending/Held coordinate for a later read-only recovery.
pub fn step<J: FactoryJournal, P: FactoryPorts>(journal: &mut J, ports: &mut P)
    -> Result<Stop, FactoryError> {
    let state = journal.load().map_err(FactoryError::Journal)?;
    if !nonempty(&state.objective_ref) || !nonempty(&state.policy_ref)
        || !nonempty(&state.frontier.frontier_ref)
        || !unique_refs(&state.frontier.residuals.iter().map(|r| r.residual_ref.clone()).collect::<Vec<_>>()) {
        return Err(FactoryError::Invalid("invalid campaign coordinate"));
    }
    match state.phase.clone() {
        Phase::Ready => {
            let termination = classify_frontier(&state.frontier);
            if termination != ResearchTermination::Continue { return Ok(Stop::Frontier(termination)); }
            let proposals = ports.orient(&state).map_err(FactoryError::Port)?;
            let ids: Vec<_> = proposals.iter().map(|p| p.candidate.move_.move_ref.clone()).collect();
            if !unique_refs(&ids) || proposals.iter().any(|p| !valid_proposal(&state,p)) {
                return Err(FactoryError::Invalid("invalid proposal or context coverage"));
            }
            let candidates: Vec<_> = proposals.iter().map(|p| p.candidate.clone()).collect();
            let Some(selected) = select_frontier_move(&state.frontier,&candidates,1) else {
                return Ok(Stop::NoEligibleWork);
            };
            let proposal = proposals.into_iter().find(|p| p.candidate == *selected)
                .ok_or(FactoryError::Invalid("selected proposal missing"))?;
            // Journal-scoped sequence is monotonic. The complete key, not the
            // string alone, identifies the attempt across objective owners.
            let attempt = format!("attempt:{}",state.sequence.checked_add(1)
                .ok_or(FactoryError::Invalid("sequence overflow"))?);
            if state.used_attempts.contains(&attempt) {
                return Err(FactoryError::Invalid("attempt reused"));
            }
            let key = AttemptKey { objective: state.objective_ref.clone(),
                frontier: state.frontier.frontier_ref.clone(), context: proposal.context.context_ref.clone(),
                action: proposal.candidate.move_.move_ref.clone(), policy: state.policy_ref.clone(), attempt };
            let admission_ref = ports.admit(&key,&proposal).map_err(FactoryError::Port)?;
            if !nonempty(&admission_ref) { return Err(FactoryError::Invalid("admission missing")); }
            let p = Prepared { key, proposal, admission_ref };
            let mut next = state.clone();
            next.used_attempts.insert(p.key.attempt.clone());
            next.phase = Phase::Pending(p.clone());
            let prepared_state = commit(journal,&state,next)?;
            // No effect before the successful durable fresh edge above.
            let effect = ports.dispatch(&p);
            settle_effect(journal,&prepared_state,p,effect)
        }
        Phase::Pending(p) => {
            if !same_coordinates(&state,&p) { return Err(FactoryError::Invalid("pending coordinate mismatch")); }
            let reason = "recovered pending attempt; reconcile only".to_string();
            let mut next = state.clone();
            next.phase = Phase::Held { prepared:p, reason:reason.clone() };
            commit(journal,&state,next)?;
            Ok(Stop::Held(reason))
        }
        Phase::Held { prepared:p, .. } => {
            if !same_coordinates(&state,&p) { return Err(FactoryError::Invalid("held coordinate mismatch")); }
            let effect = ports.reconcile(&p);
            settle_effect(journal,&state,p,effect)
        }
        Phase::Observed { prepared:p, observation:o } => {
            if !same_coordinates(&state,&p) || !exact_observation(&p,&o) {
                return Err(FactoryError::Invalid("observation coordinate mismatch"));
            }
            let check = ports.verify(&p,&o).map_err(FactoryError::Port)?;
            if !exact_check(&p,&o,&check) { return Err(FactoryError::Invalid("independent check mismatch")); }
            let mut next = state.clone();
            next.phase = match check.status {
                CheckStatus::Verified => Phase::Accepted { prepared:p,check },
                CheckStatus::Refuted => Phase::Rejected { prepared:p,check },
                CheckStatus::Unresolved | CheckStatus::OutOfDomain => return Ok(Stop::NeedsVerification),
            };
            commit(journal,&state,next)?;
            Ok(Stop::Progress)
        }
        Phase::Accepted { prepared:p,check } | Phase::Rejected { prepared:p,check } => {
            let accepted = matches!(&state.phase, Phase::Accepted { .. });
            if !same_coordinates(&state,&p) || !exact_check(&p,&check.observation,&check)
                || (accepted && check.status != CheckStatus::Verified)
                || (!accepted && check.status != CheckStatus::Refuted) {
                return Err(FactoryError::Invalid("terminal receipt mismatch"));
            }
            let assessments: Vec<_> = check.satisfied_targets.iter().map(|r| ResidualAssessment {
                residual_ref:r.clone(),kind:ResidualAssessmentKind::SatisfiedCandidate,
                observed_proof_reduction:0,assessment_ref:check.receipt_ref.clone(),
                assessment_authority:"experimental_candidate_only",
            }).collect();
            let next_ref = format!("{}:factory:{}",state.objective_ref,
                state.sequence.checked_add(1).ok_or(FactoryError::Invalid("sequence overflow"))?);
            let (frontier,_) = apply_assessments(&state.frontier,next_ref,&assessments)
                .map_err(|_| FactoryError::Invalid("frontier transition"))?;
            let mut next = state.clone();
            next.frontier = frontier;
            next.phase = Phase::Ready;
            if accepted {
                next.accepted_cycles = state.accepted_cycles.checked_add(1)
                    .ok_or(FactoryError::Invalid("accepted overflow"))?;
            } else {
                next.rejected_cycles = state.rejected_cycles.checked_add(1)
                    .ok_or(FactoryError::Invalid("rejected overflow"))?;
            }
            commit(journal,&state,next)?;
            Ok(Stop::Progress)
        }
    }
}

/// Bounded recurrence over the same frontier. Every non-progress disposition
/// returns to the operator/coordinator; there is no polling or blind retry.
pub fn run<J: FactoryJournal,P: FactoryPorts>(journal:&mut J,ports:&mut P,max_steps:usize)
    -> Result<Stop,FactoryError> {
    for _ in 0..max_steps {
        let outcome = step(journal,ports)?;
        if outcome != Stop::Progress { return Ok(outcome); }
    }
    Ok(Stop::Budget)
}
