//! Source-bound GSD candidate admission through the existing factory ports.
//!
//! The formal referee verifies a declared procedure/current-consumer binding,
//! not execution success. The original factory still owns durable CAS,
//! admission, dispatch, reconciliation and fresh outcome verification.
//! This adapter creates no proof, publication or external-action authority.

use sensiblaw_formal_proof_bridge::{
    reopen_authenticated_formal_evidence_tx_with_receipt,
    FormalEvidencePayment, RefereeReceiptLocator, RetainedProofPage,
    discover_retained_proof_tx, discover_authenticated_formal_evidence_tx_with_receipt,
    persisted_formal_evidence_pair_exists_tx, persist_authenticated_formal_evidence_tx,
};
use sensiblaw_proof_search_loop::{
    factory_cycle::{AttemptKey, Campaign, ContextSlice, EffectResult, FactoryPorts,
        Observation, OperationBinding, Phase, Prepared, ScopedCheck, WorkProposal, pending_snapshot},
    gsd_skill::{analyse, BoundSkillAssessment, Observations, PinnedOrchestrator, SkillRoute,
        ORIGINAL_REVISION, ORIGINAL_PATH, ORIGINAL_SHA256, ObservationAxis},
};
use postgres::{Client, NoTls};
use sensiblaw_world_store::factory_journal::load_factory_campaign_tx;
use crate::factory_runtime::decode;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::{Path, PathBuf}};

const MAX_SKILL_BYTES: u64 = 1024 * 1024;
const BINDING_SCHEMA: &str = "slr-gsd-skill-current-consumer-v1";

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefereeLocatorConfig {
    pub repo: String,
    pub sha: String,
    pub path: String,
    pub canonical_thread_id: String,
}
impl RefereeLocatorConfig {
    fn native(&self) -> RefereeReceiptLocator {
        RefereeReceiptLocator { repo:self.repo.clone(), sha:self.sha.clone(),
            path:self.path.clone(), canonical_thread_id:self.canonical_thread_id.clone() }
    }
}

/// Protected local configuration, not an actor's self-asserted qualification.
/// The independently issued exact binding is mandatory even for warm reuse.
/// This first adapter supports one declared residual/move per campaign run.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GsdQualificationConfig {
    pub objective_ref: String,
    pub residual_ref: String,
    pub project_revision_ref: String,
    pub context_ref: String,
    pub scope_ref: String,
    pub move_ref: String,
    pub observations: Observations,
    pub original_skill_path: PathBuf,
    pub procedure_path: PathBuf,
    pub procedure_revision_ref: String,
    pub demand_ref: String,
    pub obligation_ref: String,
    #[serde(default)]
    pub evidence_ref: String,
    pub statement_digest: String,
    #[serde(default)]
    pub locator: RefereeLocatorConfig,
    /// Explicit protected opt-in: discover the unique independently issued
    /// current demand receipt; never query another consumer or historical row.
    #[serde(default)]
    pub discover_current_issuance: bool,
    /// Protected read-only Git observer for the pinned root architecture
    /// document; absent is positive evidence of missing, present is unknown.
    #[serde(default)]
    pub architecture_git_observer: Option<crate::factory_ports::CommandPort>,
}

fn nonempty(s:&str)->bool { !s.trim().is_empty() }

fn read_source(path:&Path)->Result<Vec<u8>,String>{
    if !path.is_absolute() || !path.is_file(){return Err("absolute regular skill source required".into());}
    let mut bytes=Vec::new();
    File::open(path).map_err(|_|"skill source unavailable")?
        .take(MAX_SKILL_BYTES+1).read_to_end(&mut bytes).map_err(|_|"skill read failed")?;
    if bytes.is_empty() || bytes.len() as u64>MAX_SKILL_BYTES {
        return Err("empty or oversized skill source".into());
    }
    Ok(bytes)
}

fn has_ref(refs:&[String],v:&str)->bool { refs.iter().any(|r|r==v) }

fn architecture_tree_observation(revision:&str,bytes:&[u8])->Result<(Option<bool>,Value),String>{
    if !matches!(revision.len(),40|64)||!revision.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)){
        return Err("architecture observation requires full pinned commit".into());
    }
    let missing=bytes.is_empty();
    if !missing {
        // One exact root path, never interpret malformed or multiple rows as
        // a negative observation. Presence alone does not prove validity.
        let row=bytes.strip_suffix(&[0]).ok_or("invalid pinned tree output")?;
        if row.contains(&0)||!row.ends_with(b"\tarchitecture.md"){
            return Err("foreign pinned architecture tree output".into());
        }
        let meta=row.split(|b|*b==b'\t').next().ok_or("missing tree metadata")?;
        let fields=meta.split(|b|*b==b' ').collect::<Vec<_>>();
        if fields.len()!=3||!matches!(fields[0],b"100644"|b"100755"|b"120000"|b"040000"|b"160000")
            ||!matches!(fields[1],b"blob"|b"tree"|b"commit")
            ||fields[2].len()!=revision.len()||!fields[2].iter().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(b)){
            return Err("invalid pinned tree metadata".into());
        }
    }
    let value=missing.then_some(true);
    Ok((value,json!({"schema":"slr.gsd-git-architecture-observation.v1",
        "project_revision_ref":revision,"path":"architecture.md",
        "axis":"ArchitectureMissingOrInvalid","value":value,
        "tree_listing_sha256":format!("sha256:{:x}",Sha256::digest(bytes)),
        "tree_path_absent":missing,"architecture_validity_paid":false})))
}

/// Actual source observation, not an actor's Boolean. The executable and
/// repository are protected operator configuration; the immutable commit is
/// required to match the project revision. No arbitrary test command runs.
fn observe_architecture_git(port:&crate::factory_ports::CommandPort,revision:&str)
    ->Result<(Option<bool>,Value),String>{
    if !matches!(revision.len(),40|64)||!revision.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))
        ||!port.args.is_empty()||!port.env_passthrough.is_empty(){
        return Err("architecture observer requires pinned revision and isolated Git command".into());
    }
    let mut git=port.clone();
    git.args=vec!["--no-replace-objects".into(),"rev-parse".into(),"--verify".into(),format!("{revision}^{{commit}}")];
    let actual=git.call_bytes(b"")?;
    if std::str::from_utf8(&actual).map_err(|_|"invalid Git revision output")?.trim()!=revision{
        return Err("architecture observer commit mismatch".into());
    }
    git.args=vec!["--no-replace-objects".into(),"ls-tree".into(),"-z".into(),"--full-tree".into(),
        revision.into(),"--".into(),"architecture.md".into()];
    architecture_tree_observation(revision,&git.call_bytes(b"")?)
}

fn locator_empty(l:&RefereeLocatorConfig)->bool{
    [&l.repo,&l.sha,&l.path,&l.canonical_thread_id].iter().all(|s|s.is_empty())
}
fn locator_complete(l:&RefereeLocatorConfig)->bool{
    [&l.repo,&l.sha,&l.path,&l.canonical_thread_id].iter().all(|s|nonempty(s))
}

fn payment_matches(payment:&FormalEvidencePayment, cfg:&GsdQualificationConfig)->bool{
    payment.demand_ref==cfg.demand_ref && payment.obligation_ref==cfg.obligation_ref
        && payment.evidence_ref==cfg.evidence_ref && payment.statement_digest==cfg.statement_digest
        && payment.formal_premise_paid && !payment.creates_legal_authority
        && !payment.applicability_promoted && !payment.claim_truth_promoted
}

fn retained_current_proposal(raw:&Value)->Result<WorkProposal,String>{
    let proposal=raw.get("slr_gsd_skill_binding").and_then(|v|v.get("proposal"))
        .ok_or("independent current procedure proposal absent")?;
    serde_json::from_value(proposal.clone()).map_err(|_|"invalid retained current procedure proposal".into())
}

fn binding_matches(raw:&Value,expected:&Value)->bool{
    if raw.get("slr_gsd_skill_binding")!=Some(expected){return false;}
    let Some(premise)=raw.get("slr_premise_binding") else{return false};
    // Both extensions are independently issued, but they must also agree on
    // the overlapping original consumer coordinates. A valid proof for a
    // different residual/proposition/consumer cannot pay this proposal.
    [
        ("demand_ref","formal_demand_ref"),
        ("obligation_ref","obligation_ref"),
        ("consumer_ref","consumer_ref"),
        ("residual_ref","residual_ref"),
        ("proposition_ref","proposition_ref"),
        ("evidence_ref","evidence_ref"),
        ("statement_digest","statement_digest"),
    ].into_iter().all(|(original,current)| {
        let Some(value)=expected.get(current).and_then(Value::as_str) else{return false};
        nonempty(value) && premise.get(original).and_then(Value::as_str)==Some(value)
    })
}

/// One exact source-derived routing decision plus exact procedure bytes.
/// Neither the caller's Boolean observations nor the revision string are
/// authenticated merely by this construction.
struct CandidateInput {
    assessment: BoundSkillAssessment,
    companion: &'static str,
    artifact_ref: String,
    operational_observation: Option<Value>,
}

impl GsdQualificationConfig {
    fn candidate(&self,state:&Campaign)->Result<Option<CandidateInput>,String>{
        if !matches!(&state.phase,Phase::Ready) || state.objective_ref!=self.objective_ref
            || state.frontier.authority!="experimental_candidate_only"
            || [&self.objective_ref,&self.residual_ref,&self.project_revision_ref,&self.context_ref,
                &self.scope_ref,&self.move_ref,&self.procedure_revision_ref,&self.demand_ref,
                &self.obligation_ref,&self.statement_digest,&state.policy_ref]
                .iter().any(|s|!nonempty(s))
            || if self.discover_current_issuance {
                !self.evidence_ref.is_empty() || !locator_empty(&self.locator)
            } else { !nonempty(&self.evidence_ref) || !locator_complete(&self.locator) } {
            return Err("foreign or invalid GSD qualification scope".into());
        }
        // A closed/non-open target is not a reason to launch a new procedure.
        let mut targets=state.frontier.residuals.iter().filter(|r|r.residual_ref==self.residual_ref);
        let Some(target)=targets.next() else {return Err("GSD residual absent".into())};
        if targets.next().is_some(){return Err("ambiguous GSD residual".into());}
        if target.status!=sensiblaw_proof_search_loop::frontier::ResidualStatus::Open{
            return Ok(None);
        }
        let original=read_source(&self.original_skill_path)?;
        let pinned=PinnedOrchestrator::admit(&original).map_err(|_|"unrecognized original GSD source")?;
        let mut observations=self.observations;
        let operational_observation=if let Some(port)=&self.architecture_git_observer{
            let (value,receipt)=observe_architecture_git(port,&self.project_revision_ref)?;
            let axis=ObservationAxis::ArchitectureMissingOrInvalid as usize;
            if observations[axis].is_some()&&observations[axis]!=value{
                return Err("configured architecture observation disagrees with native source".into());
            }
            observations[axis]=value;
            Some(receipt)
        }else{None};
        let assessment=pinned.assess_residual(&state.frontier,&self.residual_ref,
            &self.project_revision_ref,&self.context_ref,&state.policy_ref,&observations)
            .map_err(|_|"invalid live GSD assessment")?;
        let companion=match &assessment.analysis.route {
            SkillRoute::Candidate(c)=>c.name(),
            // The rule set is unknown, conflicting or empty. Do not consult
            // the orientation provider or invent precedence/completion.
            _=>return Ok(None),
        };
        let procedure=read_source(&self.procedure_path)?;
        let artifact_ref=format!("sha256:{:x}",Sha256::digest(&procedure));
        Ok(Some(CandidateInput{assessment,companion,artifact_ref,operational_observation}))
    }

    fn exact_binding(&self,state:&Campaign,input:&CandidateInput,proposal:&WorkProposal)
        ->Result<(WorkProposal,Value),String>{
        if !nonempty(&self.evidence_ref) {return Err("unresolved independent GSD evidence coordinate".into());}
        self.binding_for(state,input,proposal,Some(self.evidence_ref.as_str()))
    }

    fn binding_for(&self,state:&Campaign,input:&CandidateInput,proposal:&WorkProposal,evidence:Option<&str>)
        ->Result<(WorkProposal,Value),String>{
        let a=&input.assessment;
        let m=&proposal.candidate.move_;
        let c:&ContextSlice=&proposal.context;
        if m.move_ref!=self.move_ref || m.provider_operation_ref!=format!("gsd:{}",input.companion)
            || m.source_ref.as_deref()!=Some(self.procedure_revision_ref.as_str())
            || !m.admissible || proposal.candidate.target_residual_refs.as_slice()!=[self.residual_ref.clone()]
            || proposal.scope_ref!=self.scope_ref || proposal.input_artifact_ref!=input.artifact_ref
            || c.context_ref!=a.context_ref
            || !has_ref(&c.source_refs,&a.project_revision_ref)
            || !has_ref(&c.source_refs,&self.procedure_revision_ref)
            || !has_ref(&c.source_refs,a.source_revision)
            || !has_ref(&c.retained_residual_refs,&a.residual_ref)
            || !(c.proof_refs.is_empty() || evidence.is_some_and(|e|c.proof_refs.len()==1&&c.proof_refs[0]==e)) {
            return Err("GSD proposal differs from the source-bound candidate".into());
        }
        // This exact proof reference may enter the journal only after the
        // independent referee is reopened by qualify. Inspection is candidate-only.
        let mut normalized=proposal.clone();
        normalized.context.proof_refs=evidence.into_iter().map(str::to_owned).collect();
        let mut binding=json!({
            "schema":if evidence.is_some(){BINDING_SCHEMA}else{"slr-gsd-skill-unissued-request-v1"},
            "objective_ref":state.objective_ref,"frontier_ref":a.frontier_ref,
            "consumer_ref":a.consumer_ref,"residual_ref":a.residual_ref,
            "proposition_ref":a.proposition_ref,"producer_class_ref":a.producer_class_ref,
            "jurisdiction_ref":a.jurisdiction_ref,"authority_requirement_ref":a.authority_requirement_ref,
            "dependency_refs":a.dependency_refs,"project_revision_ref":a.project_revision_ref,
            "context_ref":a.context_ref,"policy_ref":a.policy_ref,"observations":a.observations,
            "orchestrator_revision":a.source_revision,"orchestrator_path":a.source_path,
            "orchestrator_sha256":a.source_sha256,"companion":input.companion,
            "procedure_revision_ref":self.procedure_revision_ref,"procedure_artifact_ref":input.artifact_ref,
            "formal_demand_ref":self.demand_ref,"obligation_ref":self.obligation_ref,
            "evidence_ref":evidence,"statement_digest":self.statement_digest,
            "proposal":normalized,
        });
        if let Some(receipt)=&input.operational_observation{
            binding["operational_observation"]=receipt.clone();
        }
        Ok((normalized,binding))
    }

    /// Candidate-only request for independent issuance. The returned normalized
    /// proposal is not dispatchable merely because it has a proof coordinate.
    pub fn inspect_binding(&self,state:&Campaign,proposal:&WorkProposal)->Result<Value,String>{
        let input=self.candidate(state)?.ok_or("GSD decision is not uniquely applicable")?;
        if self.discover_current_issuance{
            // An independent producer may choose its own evidence identity.
            // This is deliberately not the current qualification schema and
            // cannot be paid or dispatched by the existing receiver.
            let (normalized,request)=self.binding_for(state,&input,proposal,None)?;
            return Ok(json!({"schema":"slr.gsd_unissued_qualification_request.v1",
                "candidate_only":true,"dispatch_authorized":false,"formal_premise_authenticated":false,
                "proposal":normalized,"unissued_binding_request":request}));
        }
        let (normalized,binding)=self.exact_binding(state,&input,proposal)?;
        Ok(json!({"schema":"slr.gsd_qualification_request.v1","candidate_only":true,
            "dispatch_authorized":false,"formal_premise_authenticated":false,
            "proposal":normalized,"slr_gsd_skill_binding":binding}))
    }

    fn qualify(&self,url:&str,state:&Campaign,proposal:&WorkProposal)->Result<WorkProposal,String>{
        let input=self.candidate(state)?.ok_or("GSD decision is not uniquely applicable")?;
        self.qualify_input(url,state,&input,proposal,None)
    }

    fn qualify_input(&self,url:&str,state:&Campaign,input:&CandidateInput,proposal:&WorkProposal,
        prepared:Option<&Prepared>)->Result<WorkProposal,String>{
        self.qualify_snapshot(url,state,input,Some(proposal),prepared,false)
    }

    /// An orientation preflight may reconstruct its candidate directly from
    /// the exact current independent receipt before invoking the original
    /// orientation provider. This never replaces the provider's fresh plan
    /// or later admission checks. Historical catalogue donors cannot enter
    /// this path without a current exact binding.
    fn qualify_snapshot(&self,url:&str,state:&Campaign,input:&CandidateInput,
        proposal:Option<&WorkProposal>,prepared:Option<&Prepared>,admit_issued:bool)->Result<WorkProposal,String>{
        // Same snapshot for immutable payment, current obligation/PNF,
        // independent referee authentication and domain-specific binding.
        // This is not the factory's effect transaction or a lease.
        let mut client=Client::connect(url,NoTls).map_err(|_|"qualification DB unavailable")?;
        let mut tx=client.transaction().map_err(|_|"qualification transaction unavailable")?;
        // Only the fresh orientation edge may admit an already independently
        // issued current qualification. Inspection/admission/pre-dispatch are
        // read-only; a historical donor or a missing receipt never triggers a write.
        if admit_issued && (proposal.is_some() || prepared.is_some()) {
            return Err("issued qualification admission is fresh-orientation only".into());
        }
        tx.batch_execute(if admit_issued {
            "SET TRANSACTION ISOLATION LEVEL SERIALIZABLE; SET LOCAL statement_timeout='90000ms'"
        } else {
            "SET TRANSACTION ISOLATION LEVEL SERIALIZABLE READ ONLY; SET LOCAL statement_timeout='90000ms'"
        }).map_err(|_|"qualification transaction setup failed")?;
        let expected_campaign=match prepared{
            Some(p)=>pending_snapshot(state,p).map_err(|_|"invalid fresh pending qualification")?,
            None=>state.clone(),
        };
        let (sequence,bytes)=load_factory_campaign_tx(&mut tx,&state.objective_ref)
            .map_err(|_|"current factory snapshot unavailable")?.ok_or("factory campaign not initialized")?;
        let actual=decode(&state.objective_ref,sequence,&bytes)?;
        if actual!=expected_campaign{
            return Err("factory campaign advanced; qualification must reopen".into());
        }
        // Before looking up any independent receipt, reopen the exact current
        // consumer/demand. A caller-supplied demand ref alone is not scope.
        let d=sensiblaw_formal_proof_bridge::load_open_demand_tx(&mut tx,&self.demand_ref)
            .map_err(|_|"current qualification demand unavailable")?;
        if d.consumer_ref!=state.frontier.consumer_ref || d.residual_ref!=self.residual_ref
            || d.proposition_ref.as_deref()!=Some(input.assessment.proposition_ref.as_str())
            || d.obligation_ref!=self.obligation_ref || d.statement_digest!=self.statement_digest {
            return Err("foreign current qualification demand".into());
        }
        let mut resolved=self.clone();
        let discovered=if self.discover_current_issuance{
            let (e,l,raw)=discover_authenticated_formal_evidence_tx_with_receipt(&mut tx,&self.demand_ref)
                .map_err(|_|"independent current issuance unavailable")?
                .ok_or("independent current issuance absent")?;
            resolved.evidence_ref=e.evidence_ref.clone();
            resolved.locator=RefereeLocatorConfig{repo:l.repo.clone(),sha:l.sha.clone(),
                path:l.path.clone(),canonical_thread_id:l.canonical_thread_id.clone()};
            resolved.discover_current_issuance=false;
            Some((e,l,raw))
        }else{None};
        let locator=resolved.locator.native();
        // The pair-existence check is needed only to select a fresh cold
        // admission. All later read-only gates use the original strict reopen
        // directly; a missing or inconsistent pair there is already a hold.
        let present=if admit_issued {
            persisted_formal_evidence_pair_exists_tx(&mut tx,&resolved.evidence_ref)
                .map_err(|_|"formal qualification pair inconsistent")?
        } else { true };
        let (normalized,auth)=if present {
            let (auth,raw)=reopen_authenticated_formal_evidence_tx_with_receipt(&mut tx,&resolved.evidence_ref,&locator)
                .map_err(|_|"formal qualification not current")?;
            let receipt:Value=serde_json::from_str(&raw).map_err(|_|"invalid independent qualification")?;
            let retained=retained_current_proposal(&receipt)?;
            if discovered.as_ref().is_some_and(|(_,_,issued)|issued!=&raw){
                return Err("independent issuance differs from authenticated payment".into());
            }
            let (normalized,expected)=resolved.exact_binding(state,input,proposal.unwrap_or(&retained))?;
            if !binding_matches(&receipt,&expected) {
                return Err("independent GSD qualification scope mismatch".into());
            }
            (normalized,auth)
        } else {
            if !admit_issued{return Err("current qualification has not been admitted".into());}
            let (evidence,issued_locator,raw)=match discovered{
                Some(v)=>v,
                None=>discover_authenticated_formal_evidence_tx_with_receipt(&mut tx,&self.demand_ref)
                    .map_err(|_|"independent current issuance unavailable")?
                    .ok_or("independent current issuance absent")?,
            };
            if issued_locator!=locator || evidence.evidence_ref!=resolved.evidence_ref
                || evidence.obligation_ref!=self.obligation_ref || evidence.statement_digest!=self.statement_digest {
                return Err("foreign independent issuance".into());
            }
            let receipt:Value=serde_json::from_str(&raw).map_err(|_|"invalid independent qualification")?;
            let retained=retained_current_proposal(&receipt)?;
            let (normalized,expected)=resolved.exact_binding(state,input,&retained)?;
            if !binding_matches(&receipt,&expected) {
                return Err("independent GSD qualification scope mismatch".into());
            }
            // Domain validation precedes the existing strict payment receiver,
            // in the same serializable transaction. Any error rolls back.
            let auth=persist_authenticated_formal_evidence_tx(&mut tx,&evidence,&issued_locator)
                .map_err(|_|"current issued qualification admission failed")?;
            (normalized,auth)
        };
        if !payment_matches(auth.payment(),&resolved) {
            return Err("independent GSD qualification payment mismatch".into());
        }
        tx.commit().map_err(|_|"qualification snapshot commit failed")?;
        Ok(normalized)
    }

    /// Read-only probe. A qualified formal premise is not execution authority.
    pub fn inspect_qualified(&self,url:&str,state:&Campaign,proposal:&WorkProposal)->Result<Value,String>{
        let normalized=self.qualify(url,state,proposal)?;
        Ok(json!({"schema":"slr.gsd_qualified_candidate.v1","candidate_only":true,
            "dispatch_authorized":false,"formal_premise_authenticated":true,
            "execution_outcome_paid":false,"proposal":normalized}))
    }
}

/// Project only the old exact independently issued GSD binding. It is
/// historical procedural knowledge, NOT proof that a current invocation is
/// applicable, that its bytes are locally available, or that an action succeeded.
fn historical_procedure(raw:&Value)->Option<Value>{
    let b=raw.get("slr_gsd_skill_binding")?;
    if b["schema"]!=BINDING_SCHEMA || !binding_matches(raw,b) ||
        b["orchestrator_revision"]!=ORIGINAL_REVISION ||
        b["orchestrator_path"]!=ORIGINAL_PATH ||
        b["orchestrator_sha256"]!=ORIGINAL_SHA256 {
        return None;
    }
    let observations:Observations=serde_json::from_value(b.get("observations")?.clone()).ok()?;
    let SkillRoute::Candidate(companion)=analyse(&observations).route else{return None};
    if b["companion"]!=companion.name(){return None;}
    let artifact=b.get("procedure_artifact_ref")?.as_str()?;
    let digest=artifact.strip_prefix("sha256:")?;
    if digest.len()!=64 || !digest.bytes().all(|x|x.is_ascii_digit()||(b'a'..=b'f').contains(&x)){
        return None;
    }
    let revision=b.get("procedure_revision_ref")?.as_str()?;
    if !nonempty(revision){return None;}
    let proposal:WorkProposal=serde_json::from_value(b.get("proposal")?.clone()).ok()?;
    if proposal.input_artifact_ref!=artifact ||
        proposal.candidate.move_.source_ref.as_deref()!=Some(revision) ||
        proposal.candidate.move_.provider_operation_ref!=format!("gsd:{}",companion.name()) ||
        !proposal.candidate.move_.admissible ||
        proposal.candidate.target_residual_refs.as_slice()!=[b["residual_ref"].as_str()?.to_owned()] ||
        !nonempty(&proposal.scope_ref) ||
        proposal.context.context_ref!=b["context_ref"].as_str()? ||
        !has_ref(&proposal.context.source_refs,revision) ||
        !has_ref(&proposal.context.source_refs,ORIGINAL_REVISION) ||
        !has_ref(&proposal.context.source_refs,b["project_revision_ref"].as_str()?) ||
        !has_ref(&proposal.context.retained_residual_refs,b["residual_ref"].as_str()?) ||
        proposal.context.proof_refs.as_slice()!=[b["evidence_ref"].as_str()?.to_owned()] {
        return None;
    }
    Some(json!({"companion":companion.name(),"procedure_revision_ref":revision,
        "procedure_artifact_ref":artifact,"orchestrator_revision":ORIGINAL_REVISION,
        "orchestrator_path":ORIGINAL_PATH,"orchestrator_sha256":ORIGINAL_SHA256,
        "original_observations":observations,"original_context_ref":b["context_ref"],
        "original_project_revision_ref":b["project_revision_ref"],
        "original_policy_ref":b["policy_ref"],"original_scope_ref":proposal.scope_ref,
        "historical_binding_present":true,"current_applicability_paid":false,
        "execution_outcome_paid":false}))
}

/// Exact bounded catalogue projection for the existing lead/operator. It
/// carries the original artifact and inverse references, not a new proof ref
/// or a dispatch credential. A matching digest is only a discovery key.
pub fn retained_proof_page_json(page:&RetainedProofPage)->Value {
    let d=&page.current_demand;
    let donors:Vec<Value>=page.donors.iter().map(|donor|{
        let old=&donor.original_demand;
        let e=&donor.evidence;
        let l=&donor.locator;
        let delta=&donor.scope_delta;
        let procedure=serde_json::from_str::<Value>(donor.original_receipt())
            .ok().and_then(|raw|historical_procedure(&raw));
        json!({
            "original_demand_ref":old.demand_ref,"original_consumer_ref":old.consumer_ref,
            "original_obligation_ref":old.obligation_ref,"original_residual_ref":old.residual_ref,
            "original_proposition_ref":old.proposition_ref,"original_pnf_revision_ref":old.pnf_revision_ref,
            "original_da51_address":old.da51_address,"original_source_revisions":old.source_revision_refs,
            "original_dependent_refs":old.dependent_refs,
            "evidence_ref":e.evidence_ref,"artifact_ref":e.artifact_ref,"artifact_digest":e.artifact_digest,
            "producer":e.producer,"checker":e.checker,"checker_revision":e.checker_revision,
            "source_revision":e.source_revision,"original_evidence_dependencies":e.dependencies,
            "referee_locator":{"repo":l.repo,"sha":l.sha,"path":l.path,
                "canonical_thread_id":l.canonical_thread_id},
            "historical_receipt_authenticated":true,
            "retained_procedure":procedure,
            "scope_delta":{"changed_fields":delta.changed_fields,
                "added_source_revisions":delta.added_source_revisions,
                "removed_source_revisions":delta.removed_source_revisions,
                "added_dependent_refs":delta.added_dependent_refs,
                "removed_dependent_refs":delta.removed_dependent_refs},
            "fresh_current_consumer_review_required":true
        })
    }).collect();
    json!({"schema":"slr.retained_proof_discovery.v1",
        "current_demand":{"demand_ref":d.demand_ref,"consumer_ref":d.consumer_ref,
            "obligation_ref":d.obligation_ref,"residual_ref":d.residual_ref,
            "proposition_ref":d.proposition_ref,"pnf_revision_ref":d.pnf_revision_ref,
            "statement_digest":d.statement_digest,"statement_language":d.statement_language,
            "target_prover":d.target_prover,"result_kind":d.requested_result_kind,
            "da51_address":d.da51_address,"source_revision_refs":d.source_revision_refs,
            "dependent_refs":d.dependent_refs},
        "donors":donors,"examined":page.examined,"refused":page.refused,
        "next_after":page.next_after,"exact_route_page_only":true,"candidate_only":true,
        "current_premise_paid":false,"dispatch_authorized":false,
        "global_search_complete":false,"absence_is_negative_proof":false})
}

impl GsdQualificationConfig {
    /// Before acquiring a new procedure/proof, read the retained catalogue on
    /// the same current campaign snapshot. Do not invoke orientation or any
    /// external effect. The lead can carry the original artifact to a fresh
    /// referee; the protected dispatch path still requires its exact receipt.
    pub fn inspect_reuse(&self,url:&str,state:&Campaign,after:&str)->Result<Value,String>{
        if self.objective_ref!=state.objective_ref || !matches!(&state.phase,Phase::Ready)
            || state.frontier.authority!="experimental_candidate_only" {
            return Err("foreign or non-ready GSD discovery".into());
        }
        let mut residuals=state.frontier.residuals.iter().filter(|r|r.residual_ref==self.residual_ref);
        let residual=residuals.next().ok_or("missing discovery residual")?;
        if residuals.next().is_some() ||
            residual.status!=sensiblaw_proof_search_loop::frontier::ResidualStatus::Open {
            return Err("ambiguous or closed discovery residual".into());
        }
        let mut client=Client::connect(url,NoTls).map_err(|_|"discovery DB unavailable")?;
        let mut tx=client.transaction().map_err(|_|"discovery transaction unavailable")?;
        tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE READ ONLY; SET LOCAL statement_timeout='90000ms'")
            .map_err(|_|"discovery transaction setup failed")?;
        let (sequence,bytes)=load_factory_campaign_tx(&mut tx,&state.objective_ref)
            .map_err(|_|"current campaign unavailable")?.ok_or("missing campaign")?;
        if decode(&state.objective_ref,sequence,&bytes)?!=*state{
            return Err("campaign advanced; discovery must reopen".into());
        }
        let page=discover_retained_proof_tx(&mut tx,&self.demand_ref,after,32)
            .map_err(|_|"retained proof discovery unavailable")?;
        let d=&page.current_demand;
        if d.consumer_ref!=state.frontier.consumer_ref || d.obligation_ref!=self.obligation_ref
            || d.residual_ref!=residual.residual_ref ||
            d.proposition_ref.as_deref()!=Some(residual.proposition_ref.as_str())
            || d.statement_digest!=self.statement_digest {
            return Err("retained discovery current consumer mismatch".into());
        }
        let mut out=retained_proof_page_json(&page);
        // Reading the local original/procedure bytes is not an observation
        // authority. This comparison only identifies a matching artifact
        // candidate for the independent current-consumer reviewer.
        let (input,comparison_status)=match self.candidate(state) {
            Ok(Some(i))=>(Some(i),"configured_unique_candidate"),
            Ok(None)=>(None,"configured_route_not_unique"),
            // Cold discovery must work before a procedure has been acquired.
            // Failure to read local bytes is not absence of retained knowledge.
            Err(_)=>(None,"configured_candidate_unavailable"),
        };
        if let Some(rows)=out["donors"].as_array_mut(){
            for donor in rows {
                let same=input.as_ref().is_some_and(|i|
                    donor["retained_procedure"]["procedure_artifact_ref"].as_str()==Some(i.artifact_ref.as_str()) &&
                    donor["retained_procedure"]["procedure_revision_ref"].as_str()==Some(self.procedure_revision_ref.as_str()) &&
                    donor["retained_procedure"]["companion"].as_str()==Some(i.companion));
                donor["matches_configured_procedure_candidate"]=json!(same);
            }
        }
        out["current_route_unique_candidate"]=json!(input.is_some());
        out["current_procedure_comparison_status"]=json!(comparison_status);
        out["configured_observations_independently_authenticated"]=json!(false);
        out["objective_ref"]=json!(state.objective_ref);
        out["frontier_ref"]=json!(state.frontier.frontier_ref);
        out["policy_ref"]=json!(state.policy_ref);
        out["project_revision_ref"]=json!(self.project_revision_ref);
        out["context_ref"]=json!(self.context_ref);
        tx.commit().map_err(|_|"discovery snapshot commit failed")?;
        Ok(out)
    }
}

/// Thin adapter over the existing FactoryPorts. No alternate journal, scheduler
/// or effect implementation. The native factory's fresh Pending CAS remains
/// the only dispatch edge. Pending/Held recovery never reuses an admission.
pub struct GsdQualifiedPorts<P> {
    inner:P,
    cfg:GsdQualificationConfig,
    url:String,
    ready:Option<Campaign>,
    admitted:Option<(AttemptKey,WorkProposal,String)>,
}
impl<P> GsdQualifiedPorts<P> {
    pub fn new(inner:P,cfg:GsdQualificationConfig,url:String)->Self{
        Self{inner,cfg,url,ready:None,admitted:None}
    }
}

impl<P:FactoryPorts> FactoryPorts for GsdQualifiedPorts<P>{
    fn orient(&mut self,state:&Campaign)->Result<Vec<WorkProposal>,String>{
        self.ready=None;
        self.admitted=None;
        let Some(input)=self.cfg.candidate(state)? else{return Ok(vec![])};
        // Do not ask the provider to reconstruct work whose current
        // independent qualification is absent. Retained proof discovery and
        // binding inspection remain available separately without effects.
        let qualified=self.cfg.qualify_snapshot(&self.url,state,&input,None,None,true)?;
        let proposals=self.inner.orient(state)?;
        let mut matches=proposals.into_iter().filter(|p|p.candidate.move_.move_ref==self.cfg.move_ref);
        let Some(proposal)=matches.next() else{return Ok(vec![])};
        if matches.next().is_some(){return Err("ambiguous declared GSD move".into());}
        // The exact authenticated qualification supplies the discovered
        // evidence coordinate, not the provider. Fresh proposal must match.
        let mut resolved=self.cfg.clone();
        if resolved.discover_current_issuance{
            let [evidence]=qualified.context.proof_refs.as_slice() else{return Err("missing unique qualified evidence".into());};
            resolved.evidence_ref=evidence.clone();
        }
        let (normalized,_)=resolved.exact_binding(state,&input,&proposal)?;
        if normalized!=qualified {
            return Err("fresh orientation differs from independently qualified proposal".into());
        }
        self.ready=Some(state.clone());
        Ok(vec![qualified])
    }
    fn admit(&mut self,key:&AttemptKey,proposal:&WorkProposal)->Result<String,String>{
        self.admitted=None;
        let state=self.ready.as_ref().ok_or("GSD orientation missing")?;
        if key.objective!=state.objective_ref || key.frontier!=state.frontier.frontier_ref
            || key.context!=proposal.context.context_ref || key.action!=proposal.candidate.move_.move_ref
            || key.policy!=state.policy_ref || !nonempty(&key.attempt){
            return Err("GSD attempt coordinate mismatch".into());
        }
        if self.cfg.qualify(&self.url,state,proposal)?!=*proposal{
            return Err("GSD qualification changed".into());
        }
        let admission=self.inner.admit(key,proposal)?;
        if !nonempty(&admission){return Err("factory admission absent".into());}
        self.admitted=Some((key.clone(),proposal.clone(),admission.clone()));
        Ok(admission)
    }
    fn dispatch(&mut self,p:&Prepared)->EffectResult{
        // Consume this in-memory admission once. A restart has no such token,
        // and the original factory recovers Pending via reconcile only.
        let Some((key,proposal,admission))=self.admitted.take() else{
            return EffectResult::Unknown("GSD admission absent; no new effect".into());
        };
        let Some(state)=self.ready.take() else{
            return EffectResult::Unknown("GSD ready snapshot absent; no new effect".into());
        };
        if key!=p.key || proposal!=p.proposal || admission!=p.admission_ref{
            return EffectResult::Unknown("GSD admission changed; no new effect".into());
        }
        let input=match self.cfg.candidate(&state){
            Ok(Some(input))=>input,
            _=>return EffectResult::Unknown("GSD source or decision changed; no new effect".into()),
        };
        if self.cfg.qualify_input(&self.url,&state,&input,&proposal,Some(p)).ok().as_ref()!=Some(&proposal){
            return EffectResult::Unknown("GSD qualification or pending snapshot changed; no new effect".into());
        }
        // Qualification does not replace the separately configured admission.
        // It cannot guarantee revocation atomicity across an external effect.
        self.inner.dispatch(p)
    }
    fn reconcile(&mut self,p:&Prepared,operation:Option<&OperationBinding>)->EffectResult{
        // Existing attempt can require reconciliation even after a qualification
        // is withdrawn; this is the original read-only reconciliation edge.
        self.inner.reconcile(p,operation)
    }
    fn verify(&mut self,p:&Prepared,o:&Observation)->Result<ScopedCheck,String>{
        // Procedure correctness never manufactures a successful task outcome.
        self.inner.verify(p,o)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    // Synthetic ABI control only, never a real referee or a kernel receipt.
    fn historical_fixture()->Value {
        use sensiblaw_proof_search_loop::factory_cycle::WorkKind;
        use sensiblaw_proof_search_loop::frontier::FrontierCandidateMove;
        use sensiblaw_proof_search_scheduler::{CandidateMove,ExecutionStrategy};
        let artifact=format!("sha256:{}","a".repeat(64));
        let proposal=WorkProposal {
            lead_contract:None,
            candidate:FrontierCandidateMove {
                target_residual_refs:vec!["r".into()],
                move_:CandidateMove{move_ref:"move".into(),strategy:ExecutionStrategy::LocalFixture,
                    source_ref:Some("proc-rev".into()),provider_operation_ref:"gsd:repo-auditor".into(),
                    cost:Default::default(),value:Default::default(),admissible:true,
                    calibration_ref:"cal".into()},
                expected_whole_frontier_reduction:1,shared_dependency_gain:0,
            },
            context:ContextSlice{context_ref:"ctx".into(),
                source_refs:vec!["project".into(),"proc-rev".into(),ORIGINAL_REVISION.into()],
                proof_refs:vec!["e".into()],retained_residual_refs:vec!["r".into()],reopening_refs:vec![]},
            kind:WorkKind::Look,actor_ref:"actor".into(),executor_ref:"executor".into(),
            scope_ref:"scope".into(),input_artifact_ref:artifact.clone(),acceptance_ref:"accept".into(),
        };
        json!({"slr_premise_binding":{"demand_ref":"d","obligation_ref":"o","consumer_ref":"c",
            "residual_ref":"r","proposition_ref":"p","evidence_ref":"e","statement_digest":"s"},
            "slr_gsd_skill_binding":{"schema":BINDING_SCHEMA,"formal_demand_ref":"d",
                "obligation_ref":"o","consumer_ref":"c","residual_ref":"r","proposition_ref":"p",
                "evidence_ref":"e","statement_digest":"s","orchestrator_revision":ORIGINAL_REVISION,
                "orchestrator_path":ORIGINAL_PATH,"orchestrator_sha256":ORIGINAL_SHA256,
                "observations":[false,false,true,false,null,false,false],"companion":"repo-auditor",
                "procedure_revision_ref":"proc-rev","procedure_artifact_ref":artifact,
                "context_ref":"ctx","project_revision_ref":"project","policy_ref":"policy",
                "proposal":proposal}})
    }
    #[test]
    fn architecture_observation_never_equates_presence_or_error_with_validity(){
        let rev="a".repeat(40);
        let (missing,receipt)=architecture_tree_observation(&rev,b"").unwrap();
        assert_eq!(missing,Some(true));assert_eq!(receipt["tree_path_absent"],true);
        let present=format!("100644 blob {}\tarchitecture.md\0","b".repeat(40));
        let (unknown,receipt)=architecture_tree_observation(&rev,present.as_bytes()).unwrap();
        assert_eq!(unknown,None);assert_eq!(receipt["architecture_validity_paid"],false);
        assert!(architecture_tree_observation("HEAD",b"").is_err());
        assert!(architecture_tree_observation(&rev,b"error").is_err());
        assert!(architecture_tree_observation(&rev,b"foreign\tarchitecture.md\0").is_err());
        assert!(architecture_tree_observation(&rev,format!("{present}{present}").as_bytes()).is_err());
    }
    #[test]
    fn discovery_requires_unambiguous_protected_locator_mode(){
        let empty=RefereeLocatorConfig::default();
        assert!(locator_empty(&empty));assert!(!locator_complete(&empty));
        let complete=RefereeLocatorConfig{repo:"repo".into(),sha:"sha".into(),
            path:"path".into(),canonical_thread_id:"thread".into()};
        assert!(locator_complete(&complete));assert!(!locator_empty(&complete));
        let partial=RefereeLocatorConfig{repo:"repo".into(),..Default::default()};
        assert!(!locator_empty(&partial));assert!(!locator_complete(&partial));
    }
    #[test]
    fn historical_procedure_preserves_original_bytes_identity_and_refuses_corruption(){
        let original=historical_fixture();
        let retained=historical_procedure(&original).expect("valid synthetic historical binding");
        assert_eq!(retained["companion"],"repo-auditor");
        assert_eq!(retained["current_applicability_paid"],false);
        assert_eq!(retained["execution_outcome_paid"],false);
        for (key,value) in [
            ("companion",json!("bug-hunter")),
            ("orchestrator_sha256",json!("foreign")),
            ("procedure_artifact_ref",json!(format!("sha256:{}","b".repeat(64)))),
            ("procedure_revision_ref",json!("foreign")),
            ("observations",json!([false,false,true,false,null,true,false])),
            ("context_ref",json!("foreign")),
            ("project_revision_ref",json!("foreign")),
            ("consumer_ref",json!("foreign")),
        ] {
            let mut changed=original.clone();
            changed["slr_gsd_skill_binding"][key]=value;
            assert!(historical_procedure(&changed).is_none());
        }
        let mut changed=original.clone();
        changed["slr_gsd_skill_binding"]["proposal"]["context"]["proof_refs"]=json!(["foreign"]);
        assert!(historical_procedure(&changed).is_none());
    }
    #[test]
    fn retained_current_proposal_requires_exact_typed_original_payload(){
        let original=historical_fixture();
        let p=retained_current_proposal(&original).unwrap();
        assert_eq!(p.context.proof_refs,vec!["e".to_string()]);
        assert_eq!(p.candidate.move_.provider_operation_ref,"gsd:repo-auditor");
        assert!(retained_current_proposal(&json!({"slr_premise_binding":{}})).is_err());
        let mut changed=original.clone();
        changed["slr_gsd_skill_binding"]["proposal"]["context"]=json!(null);
        assert!(retained_current_proposal(&changed).is_err());
        // Extraction itself is not qualification; foreign shared coordinates
        // remain the responsibility of the exact independent binding check.
        let mut foreign=original.clone();
        foreign["slr_premise_binding"]["consumer_ref"]=json!("foreign");
        assert!(retained_current_proposal(&foreign).is_ok());
        assert!(!binding_matches(&foreign,&foreign["slr_gsd_skill_binding"]));
    }
    #[test]
    fn historical_procedure_never_invented_from_premise_only(){
        assert!(historical_procedure(&json!({"slr_premise_binding":{"evidence_ref":"e"}})).is_none());
        assert!(historical_procedure(&json!({"slr_gsd_skill_binding":{"schema":BINDING_SCHEMA}})).is_none());
        assert!(historical_procedure(&json!(null)).is_none());
    }

    #[test]
    fn exact_referee_extension_rejects_missing_or_changed_scope(){
        let expected=json!({"schema":BINDING_SCHEMA,"consumer_ref":"a","observations":[true,null],
            "formal_demand_ref":"d","obligation_ref":"o","residual_ref":"r","proposition_ref":"p",
            "evidence_ref":"e","statement_digest":"s",
            "procedure_artifact_ref":"sha256:one","proposal":{"actor":"worker","acceptance":"test"}});
        let premise=json!({"demand_ref":"d","obligation_ref":"o","consumer_ref":"a",
            "residual_ref":"r","proposition_ref":"p","evidence_ref":"e","statement_digest":"s"});
        let receipt=json!({"slr_gsd_skill_binding":expected,"slr_premise_binding":premise});
        assert!(!binding_matches(&json!({}),&expected));
        assert!(!binding_matches(&json!({"slr_gsd_skill_binding":expected}),&expected));
        assert!(binding_matches(&receipt,&expected));
        for (k,v) in [("consumer_ref",json!("b")),("observations",json!([true,false])),
            ("procedure_artifact_ref",json!("sha256:two")),("proposal",json!({"actor":"worker"}))]{
            let mut other=receipt.clone();
            other["slr_gsd_skill_binding"][k]=v;
            assert!(!binding_matches(&other,&expected));
        }
        for k in ["demand_ref","obligation_ref","consumer_ref","residual_ref",
                  "proposition_ref","evidence_ref","statement_digest"] {
            for v in [json!("foreign"),json!(""),json!(null),json!(12)] {
                let mut other=receipt.clone();
                other["slr_premise_binding"][k]=v;
                assert!(!binding_matches(&other,&expected));
            }
            let mut missing=receipt.clone();
            missing["slr_premise_binding"].as_object_mut().unwrap().remove(k);
            assert!(!binding_matches(&missing,&expected));
        }
    }
}
