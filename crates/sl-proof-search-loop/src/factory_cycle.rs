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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkKind { Think, Look, Test, Act }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextSlice {
    pub context_ref: String,
    pub source_refs: Vec<String>,
    pub proof_refs: Vec<String>,
    pub retained_residual_refs: Vec<String>,
    pub reopening_refs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeadContract {
    pub plan_revision: String,
    pub base_revision: String,
    pub instructions: String,
    pub deliverable: String,
    pub acceptance: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkProposal {
    #[serde(default)]
    pub lead_contract: Option<LeadContract>,
    pub candidate: FrontierCandidateMove,
    pub context: ContextSlice,
    pub kind: WorkKind,
    pub actor_ref: String,
    pub executor_ref: String,
    pub scope_ref: String,
    pub input_artifact_ref: String,
    pub acceptance_ref: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prepared {
    pub key: AttemptKey,
    pub proposal: WorkProposal,
    pub admission_ref: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationBinding {
    pub key: AttemptKey,
    pub executor_ref: String,
    pub project_ref: String,
    pub thread_ref: String,
    pub run_ref: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Observation {
    #[serde(default)]
    pub operation: Option<OperationBinding>,
    pub key: AttemptKey,
    pub artifact_ref: String,
    pub observation_ref: String,
    pub artifact_digest: String,
    pub environment_ref: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EffectResult {
    Observed(Observation),
    Started(OperationBinding),
    Unknown(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CheckStatus { Verified, Refuted, Unresolved, OutOfDomain }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScopedCheck {
    pub observation: Observation,
    pub acceptance_ref: String,
    pub verifier_ref: String,
    pub receipt_ref: String,
    pub status: CheckStatus,
    // Explicit consumer-relative candidate payments, not proof authority.
    pub satisfied_targets: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Ready,
    Pending(Prepared),
    Held { prepared: Prepared, reason: String, #[serde(default)] operation: Option<OperationBinding> },
    Observed { prepared: Prepared, observation: Observation },
    Rejected { prepared: Prepared, check: ScopedCheck },
    Accepted { prepared: Prepared, check: ScopedCheck },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Campaign {
    pub objective_ref: String,
    pub policy_ref: String,
    pub sequence: u64,
    pub frontier: ProofFrontier,
    pub phase: Phase,
    pub used_attempts: BTreeSet<String>,
    pub accepted_cycles: u64,
    pub rejected_cycles: u64,
    // Last scoped feedback is also in the append-only journal. It is exposed
    // to orientation so rejection is not forgotten when returning to Ready.
    pub last_feedback: Option<ScopedCheck>,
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
    fn reconcile(&mut self, prepared: &Prepared, operation: Option<&OperationBinding>) -> EffectResult;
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
        && p.lead_contract.as_ref().map_or(true, |t|
            [&t.plan_revision,&t.base_revision,&t.instructions,&t.deliverable,&t.acceptance]
                .iter().all(|v| nonempty(v)) && t.instructions.len() <= 100_000
                && t.deliverable.len() <= 16_384 && t.acceptance.len() <= 16_384)
        && !c.source_refs.is_empty() && unique_refs(&c.source_refs)
        && unique_refs(&c.proof_refs) && unique_refs(&c.reopening_refs)
        && unique_refs(&c.retained_residual_refs)
        && unique_refs(&m.target_residual_refs)
        && state.frontier.residuals.iter().all(|r|
            c.retained_residual_refs.contains(&r.residual_ref))
        && m.target_residual_refs.iter().all(|r| c.retained_residual_refs.contains(r))
}

fn exact_operation(p: &Prepared, op: &OperationBinding) -> bool {
    op.key == p.key && op.executor_ref == p.proposal.executor_ref &&
        [&op.project_ref,&op.thread_ref,&op.run_ref].iter().all(|v|nonempty(v))
}

fn exact_observation(p: &Prepared, o: &Observation) -> bool {
    p.key == o.key && o.operation.as_ref().map_or(true, |op| exact_operation(p,op)) &&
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
    let prior_operation = match &state.phase {
        Phase::Held { operation, .. } => operation.clone(),
        _ => None,
    };
    let result = match effect {
        EffectResult::Started(op) if exact_operation(&p,&op) &&
            prior_operation.as_ref().map_or(true, |old| old == &op) => {
            let reason = "worker launched; await exact operation observation".to_string();
            next.phase = Phase::Held { prepared:p, reason:reason.clone(), operation:Some(op) };
            Stop::Held(reason)
        }
        EffectResult::Observed(o) if exact_observation(&p, &o) &&
            prior_operation.as_ref().map_or(true, |old| o.operation.as_ref()==Some(old)) => {
            next.phase = Phase::Observed { prepared: p, observation: o };
            Stop::Progress
        }
        effect => {
            let reason = match effect {
                EffectResult::Unknown(s) if nonempty(&s) => s,
                _ => "missing or mismatched effect receipt".into(),
            };
            next.phase = Phase::Held { prepared: p, reason: reason.clone(), operation: prior_operation };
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

/// Exact Pending snapshot for the original fresh-attempt edge. Reuse this
/// same constructor at a transaction-local currentness gate rather than
/// independently predicting what the journal should have stored. This
/// constructs a candidate snapshot; only a successful journal CAS commits it.
pub fn pending_snapshot(state:&Campaign,p:&Prepared)->Result<Campaign,FactoryError>{
    let sequence=state.sequence.checked_add(1).ok_or(FactoryError::Invalid("sequence overflow"))?;
    if !matches!(&state.phase,Phase::Ready) || state.used_attempts.contains(&p.key.attempt)
        || p.key.attempt!=format!("attempt:{sequence}") || !valid_proposal(state,&p.proposal){
        return Err(FactoryError::Invalid("invalid fresh pending snapshot"));
    }
    let mut next=state.clone();
    next.sequence=sequence;
    next.used_attempts.insert(p.key.attempt.clone());
    next.phase=Phase::Pending(p.clone());
    if !same_coordinates(&next,p){
        return Err(FactoryError::Invalid("pending coordinate mismatch"));
    }
    Ok(next)
}

/// One transition. In Ready the CAS winner alone calls dispatch. A loaded
/// Pending means crash window / unknown commit and is *never* resubmitted.
/// Held attempts may only reconcile. A failed post-dispatch CAS similarly
/// leaves the durable Pending/Held coordinate for a later read-only recovery.
pub fn step<J: FactoryJournal, P: FactoryPorts>(journal: &mut J, ports: &mut P)
    -> Result<Stop, FactoryError> {
    let state = journal.load().map_err(FactoryError::Journal)?;
    if state.frontier.authority != "experimental_candidate_only"
        || !nonempty(&state.objective_ref) || !nonempty(&state.policy_ref)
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
            let next = pending_snapshot(&state,&p)?;
            let prepared_state = commit(journal,&state,next)?;
            // No effect before the successful durable fresh edge above.
            let effect = ports.dispatch(&p);
            settle_effect(journal,&prepared_state,p,effect)
        }
        Phase::Pending(p) => {
            if !same_coordinates(&state,&p) { return Err(FactoryError::Invalid("pending coordinate mismatch")); }
            let reason = "recovered pending attempt; reconcile only".to_string();
            let mut next = state.clone();
            next.phase = Phase::Held { prepared:p, reason:reason.clone(), operation:None };
            commit(journal,&state,next)?;
            Ok(Stop::Held(reason))
        }
        Phase::Held { prepared:p, operation, .. } => {
            if !same_coordinates(&state,&p) { return Err(FactoryError::Invalid("held coordinate mismatch")); }
            if operation.as_ref().is_some_and(|op| !exact_operation(&p,op)) { return Err(FactoryError::Invalid("operation coordinate mismatch")); }
            let effect = ports.reconcile(&p,operation.as_ref());
            settle_effect(journal,&state,p,effect)
        }
        Phase::Observed { prepared:p, observation:o } => {
            if !same_coordinates(&state,&p) || !exact_observation(&p,&o) {
                return Err(FactoryError::Invalid("observation coordinate mismatch"));
            }
            let check = ports.verify(&p,&o).map_err(FactoryError::Port)?;
            if !exact_check(&p,&o,&check) { return Err(FactoryError::Invalid("independent check mismatch")); }
            let mut next = state.clone();
            next.last_feedback = Some(check.clone());
            next.phase = match check.status {
                CheckStatus::Verified => Phase::Accepted { prepared:p,check },
                CheckStatus::Refuted => Phase::Rejected { prepared:p,check },
                CheckStatus::Unresolved | CheckStatus::OutOfDomain => {
                    commit(journal,&state,next)?;
                    return Ok(Stop::NeedsVerification);
                },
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
            let (frontier,transition) = apply_assessments(&state.frontier,next_ref,&assessments)
                .map_err(|_| FactoryError::Invalid("frontier transition"))?;
            let mut next = state.clone();
            next.frontier = frontier;
            next.phase = Phase::Ready;
            if accepted && !transition.changed_residual_refs.is_empty() {
                next.accepted_cycles = state.accepted_cycles.checked_add(1)
                    .ok_or(FactoryError::Invalid("accepted overflow"))?;
            } else if !accepted {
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


/// Same recurrence, with bounded read-only polls of an exactly known running
/// operation. Unknown effect/identity, missing plan or verification still
/// returns immediately. The lead must publish a fresh plan for a new frontier.
/// Step budget includes each reconciliation; no mutation resend.
pub fn run_poll_known<J: FactoryJournal,P: FactoryPorts>(
    journal:&mut J,ports:&mut P,max_steps:usize,poll_delay:std::time::Duration,
)->Result<Stop,FactoryError>{
    let start=std::time::Instant::now();
    for i in 0..max_steps {
        let outcome=step(journal,ports)?;
        let elapsed=start.elapsed().as_secs_f64();
        eprintln!("factory step={}/{} elapsed_s={:.3} steps_per_s={:.3} disposition={:?}",
            i+1,max_steps,elapsed,(i+1) as f64/elapsed.max(0.001),outcome);
        match &outcome{
            Stop::Progress=>{},
            Stop::Held(reason) if reason=="worker launched; await exact operation observation"=>{
                let state=journal.load().map_err(FactoryError::Journal)?;
                if !matches!(&state.phase,Phase::Held{operation:Some(_),..}) ||
                    i+1==max_steps || start.elapsed()>=std::time::Duration::from_secs(90){
                    return Ok(outcome);
                }
                std::thread::sleep(poll_delay.min(std::time::Duration::from_secs(2)));
            },
            _=>return Ok(outcome),
        }
        if start.elapsed()>=std::time::Duration::from_secs(90){return Ok(Stop::Budget);}
    }
    Ok(Stop::Budget)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontier::{ProofResidual, ResidualStatus};
    use sensiblaw_proof_search_scheduler::{CandidateMove, ExecutionStrategy,
        ExecutionCostVector, ProofValueVector};

    struct Journal { state: Campaign, history: Vec<Campaign>, fail_at: Option<u64> }
    impl FactoryJournal for Journal {
        fn load(&mut self)->Result<Campaign,String>{ Ok(self.state.clone()) }
        fn compare_and_swap(&mut self, expected:&Campaign,next:&Campaign)->Result<bool,String>{
            if &self.state != expected || self.fail_at == Some(next.sequence) { return Ok(false); }
            self.history.push(next.clone()); self.state=next.clone(); Ok(true)
        }
    }
    fn initial(n:usize)->Journal{
        Journal { state:Campaign { objective_ref:"smii".into(),policy_ref:"protected-policy".into(),
            sequence:0,frontier:ProofFrontier {consumer_ref:"consumer:smii".into(),
                frontier_ref:"initial".into(),residuals:(0..n).map(|i|ProofResidual{
                    residual_ref:format!("r:{i}"),proposition_ref:format!("p:{i}"),
                    producer_class_ref:"geometry-or-code".into(),jurisdiction_ref:None,
                    authority_requirement_ref:None,salience:1,dependency_refs:vec!["source:spec".into()],
                    status:ResidualStatus::Open
                }).collect(),satisfied_payment_refs:vec![],contested_coordinate_refs:vec![],
                authority_blocked_refs:vec![],authority:"experimental_candidate_only"},
            phase:Phase::Ready,used_attempts:BTreeSet::new(),accepted_cycles:0,rejected_cycles:0,
            last_feedback:None},history:vec![],fail_at:None}
    }
    struct Ports { calls:usize, reconciles:usize, fail_first:bool, unknown:bool,
        wrong_artifact:bool, self_check:bool, incomplete_context:bool, feedback_seen:bool,
        async_launch:bool, wrong_operation:bool, reconcile_unknown:bool, no_payment:bool }
    impl Default for Ports {
        fn default()->Self{Self{calls:0,reconciles:0,fail_first:false,unknown:false,
            wrong_artifact:false,self_check:false,incomplete_context:false,feedback_seen:false,
            async_launch:false,wrong_operation:false,reconcile_unknown:false,no_payment:false}}
    }
    #[test]
    fn canonical_pending_snapshot_matches_fresh_cas_and_refuses_replay(){
        let mut j=initial(1);
        let ready=j.state.clone();
        let mut ports=Ports::default();
        step(&mut j,&mut ports).unwrap();
        let persisted=&j.history[0];
        let Phase::Pending(p)=&persisted.phase else {panic!("expected durable Pending")};
        assert_eq!(pending_snapshot(&ready,p).unwrap(),*persisted);
        assert!(pending_snapshot(persisted,p).is_err());
        let mut foreign=p.clone();
        foreign.key.policy="foreign".into();
        assert!(pending_snapshot(&ready,&foreign).is_err());
    }
    fn observe(p:&Prepared)->Observation {
        Observation{operation:None,key:p.key.clone(),artifact_ref:"mesh-or-code:revision".into(),
            observation_ref:"actual-observation".into(),artifact_digest:"digest".into(),
            environment_ref:"matched-frame-and-toolchain".into()}
    }
    impl FactoryPorts for Ports {
        fn orient(&mut self,s:&Campaign)->Result<Vec<WorkProposal>,String>{
            self.feedback_seen |= s.last_feedback.as_ref().map(|c|c.status==CheckStatus::Refuted).unwrap_or(false);
            let Some(r)=s.frontier.open_residuals().next() else {return Ok(vec![])};
            let retained=if self.incomplete_context {vec![]} else {
                s.frontier.residuals.iter().map(|r|r.residual_ref.clone()).collect()
            };
            Ok(vec![WorkProposal {lead_contract:None,candidate:FrontierCandidateMove{
                target_residual_refs:vec![r.residual_ref.clone()],move_:CandidateMove{
                    move_ref:format!("move:{}",s.sequence),strategy:ExecutionStrategy::LocalFixture,
                    source_ref:Some("source:spec".into()),provider_operation_ref:"tool:fixture".into(),
                    cost:ExecutionCostVector::default(),value:ProofValueVector::default(),
                    admissible:true,calibration_ref:"golden:contract".into()},
                expected_whole_frontier_reduction:1,shared_dependency_gain:1},
                context:ContextSlice{context_ref:format!("context:{}",s.sequence),
                    source_refs:vec!["source:spec".into()],proof_refs:vec!["golden:contract".into()],
                    retained_residual_refs:retained,reopening_refs:vec!["historic:ogre".into()]},
                kind:if self.calls % 2==0 {WorkKind::Test} else {WorkKind::Think},
                actor_ref:"actor".into(),executor_ref:"executor".into(),scope_ref:"approved".into(),
                input_artifact_ref:"source:body".into(),acceptance_ref:"protected-policy".into()}])
        }
        fn admit(&mut self,_:&AttemptKey,_:&WorkProposal)->Result<String,String>{Ok("admission".into())}
        fn dispatch(&mut self,p:&Prepared)->EffectResult{
            self.calls+=1;
            if self.unknown {EffectResult::Unknown("commit_unknown".into())}
            else if self.async_launch {EffectResult::Started(OperationBinding{key:p.key.clone(),
                executor_ref:p.proposal.executor_ref.clone(),project_ref:"project".into(),
                thread_ref:"thread".into(),run_ref:"run".into()})}
            else {EffectResult::Observed(observe(p))}
        }
        fn reconcile(&mut self,p:&Prepared,operation:Option<&OperationBinding>)->EffectResult {
            self.reconciles+=1;
            if self.reconcile_unknown {return EffectResult::Unknown("read unavailable".into());}
            let mut o=observe(p);o.operation=operation.cloned();
            if self.wrong_operation {if let Some(op)=o.operation.as_mut(){op.run_ref="foreign".into();}}
            EffectResult::Observed(o)
        }
        fn verify(&mut self,p:&Prepared,o:&Observation)->Result<ScopedCheck,String>{
            let mut observation=o.clone();
            if self.wrong_artifact {observation.artifact_digest="stale".into();}
            let rejected=self.fail_first && self.calls==1;
            Ok(ScopedCheck{observation,acceptance_ref:p.proposal.acceptance_ref.clone(),
                verifier_ref:if self.self_check {"actor"}else{"referee"}.into(),
                receipt_ref:format!("check:{}",p.key.attempt),
                status:if rejected {CheckStatus::Refuted}else{CheckStatus::Verified},
                satisfied_targets:if rejected || self.no_payment {vec![]}else{p.proposal.candidate.target_residual_refs.clone()}})
        }
    }
    #[test]
    fn five_candidate_advances_and_repair_reuse_frontier(){
        let mut j=initial(5);let mut p=Ports{fail_first:true,..Ports::default()};
        assert_eq!(run(&mut j,&mut p,50),Ok(Stop::Frontier(ResearchTermination::ClosedCandidate)));
        assert_eq!((j.state.accepted_cycles,j.state.rejected_cycles,p.calls),(5,1,6));
        assert!(p.feedback_seen);
        assert_eq!(j.state.used_attempts.len(),6);
        assert_eq!(j.history.iter().filter(|s|matches!(&s.phase,Phase::Pending(_))).count(),6);
        assert!(j.state.frontier.residuals.iter().all(|r|r.status==ResidualStatus::SatisfiedCandidate));
        assert_eq!(j.state.frontier.authority,"experimental_candidate_only");
    }
    #[test]
    fn uncertain_effect_reconciles_without_second_dispatch(){
        let mut j=initial(1);let mut p=Ports{unknown:true,..Ports::default()};
        assert!(matches!(step(&mut j,&mut p),Ok(Stop::Held(_))));
        assert_eq!(p.calls,1);
        assert_eq!(run(&mut j,&mut p,10),Ok(Stop::Frontier(ResearchTermination::ClosedCandidate)));
        assert_eq!((p.calls,p.reconciles),(1,1));
    }
    #[test]
    fn failed_preparation_never_dispatches(){
        let mut j=initial(1);j.fail_at=Some(1);let mut p=Ports::default();
        assert_eq!(step(&mut j,&mut p),Err(FactoryError::StaleOrUnknownCommit));
        assert_eq!(p.calls,0);
    }
    #[test]
    fn failed_post_effect_commit_leaves_pending_and_never_resends(){
        let mut j=initial(1);j.fail_at=Some(2);let mut p=Ports::default();
        assert_eq!(step(&mut j,&mut p),Err(FactoryError::StaleOrUnknownCommit));
        assert!(matches!(&j.state.phase,Phase::Pending(_)));
        j.fail_at=None;
        assert!(matches!(step(&mut j,&mut p),Ok(Stop::Held(_))));
        assert_eq!(run(&mut j,&mut p,10),Ok(Stop::Frontier(ResearchTermination::ClosedCandidate)));
        assert_eq!((p.calls,p.reconciles),(1,1));
    }
    #[test]
    fn wrong_artifact_or_actor_cannot_advance(){
        for wrong in [true,false]{
            let mut j=initial(1);let mut p=Ports{wrong_artifact:wrong,self_check:!wrong,..Ports::default()};
            assert_eq!(step(&mut j,&mut p),Ok(Stop::Progress));
            assert_eq!(step(&mut j,&mut p),Err(FactoryError::Invalid("independent check mismatch")));
            assert_eq!(j.state.accepted_cycles,0);
            assert!(matches!(&j.state.phase,Phase::Observed{..}));
        }
    }
    #[test]
    fn serialized_pending_roundtrip_and_candidate_authority_boundary(){
        let mut j=initial(1);let mut p=Ports::default();j.fail_at=Some(2);
        assert_eq!(step(&mut j,&mut p),Err(FactoryError::StaleOrUnknownCommit));
        let wire=serde_json::to_vec(&j.state).unwrap();
        let decoded:Campaign=serde_json::from_slice(&wire).unwrap();
        assert_eq!(decoded,j.state);
        let mut altered=serde_json::to_value(&j.state).unwrap();
        altered["frontier"]["authority"]=serde_json::json!("verified");
        assert!(serde_json::from_value::<Campaign>(altered).is_err());
    }


    #[test]
    fn asynchronous_launch_is_not_acceptance_and_exact_binding_survives_unknown_read(){
        let mut j=initial(1);let mut p=Ports{async_launch:true,..Ports::default()};
        assert!(matches!(step(&mut j,&mut p),Ok(Stop::Held(_))));
        let Phase::Held{operation:Some(ref op),..}=j.state.phase else {panic!("missing operation")};
        let original=op.clone();
        assert_eq!(j.state.accepted_cycles,0);
        let wire=serde_json::to_vec(&j.state).unwrap();
        j.state=serde_json::from_slice(&wire).unwrap();
        p.reconcile_unknown=true;
        assert!(matches!(step(&mut j,&mut p),Ok(Stop::Held(_))));
        p.reconcile_unknown=false;p.wrong_operation=true;
        assert!(matches!(step(&mut j,&mut p),Ok(Stop::Held(_))));
        assert!(matches!(&j.state.phase,Phase::Held{operation:Some(op),..} if op==&original));
        p.wrong_operation=false;
        assert_eq!(run(&mut j,&mut p,10),Ok(Stop::Frontier(ResearchTermination::ClosedCandidate)));
        assert_eq!((p.calls,p.reconciles,j.state.accepted_cycles),(1,3,1));
    }


    #[test]
    fn known_operation_poll_continues_without_resend(){
        let mut j=initial(1);let mut p=Ports{async_launch:true,..Ports::default()};
        assert_eq!(run_poll_known(&mut j,&mut p,10,std::time::Duration::ZERO),
            Ok(Stop::Frontier(ResearchTermination::ClosedCandidate)));
        assert_eq!((p.calls,p.reconciles,j.state.accepted_cycles),(1,1,1));
    }
    #[test]
    fn verified_without_residual_payment_does_not_count(){
        let mut j=initial(1);let mut p=Ports{no_payment:true,..Ports::default()};
        assert_eq!(run(&mut j,&mut p,3),Ok(Stop::Budget));
        assert_eq!(j.state.accepted_cycles,0);
        assert_eq!(j.state.frontier.residuals[0].status,ResidualStatus::Open);
    }

    #[test]
    fn dropped_context_residual_refuses_before_effect(){
        let mut j=initial(2);let mut p=Ports{incomplete_context:true,..Ports::default()};
        assert_eq!(step(&mut j,&mut p),Err(FactoryError::Invalid("invalid proposal or context coverage")));
        assert_eq!(p.calls,0);
    }
}
