//! One lead's committed task plan -> existing native frontier -> T3 worker.
//! No new scheduler, queue, or transcript store. Source contracts:
//! Agda #1566 AutomatedFactoryAttemptWeldExact; upstream T3
//! apps/server/src/cli/thread.ts blob 537973b2954a0c8d06845c899dbd53c72062b497,
//! packages/contracts/src/orchestratorMcp.ts blob f1c071a5269762392709a23c6ccfab07c4765884.
//! T3 terminal report is candidate observation only. Independent artifact
//! verification stays with the separately configured verifier.
use crate::factory_ports::CommandPort;
use sensiblaw_proof_search_loop::factory_cycle::{
    AttemptKey, Campaign, EffectResult, Observation, OperationBinding, Prepared, WorkProposal,
};
use serde::Deserialize;
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::path::Path;

#[derive(Debug,Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeadConfig {
    pub objective_ref:String,
    pub policy_ref:String,
    pub plan_ref:String,
    pub plan_path:String,
    pub plan_git:CommandPort,
    pub project_git:CommandPort,
    pub base_ref:String,
    pub t3:CommandPort,
    pub project_id:String,
    pub provider:String,
    pub model:String,
    pub actor_ref:String,
    pub executor_ref:String,
    pub scope_ref:String,
    pub acceptance_ref:String,
    #[serde(default)]
    pub native_context:Option<crate::factory_context::NativeContextConfig>,
    #[serde(default)]
    pub registered_context:Option<crate::factory_context::RegisteredWorkContextConfig>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LeadPlan {
    objective_ref:String,
    policy_ref:String,
    frontier_ref:String,
    proposals:Vec<WorkProposal>,
}
fn safe_ref(s:&str)->bool {
    !s.is_empty() && s.len()<=512 && !s.starts_with('-') && !s.contains("..")
        && s.bytes().all(|b|b.is_ascii_alphanumeric() || b"/_.-".contains(&b))
}
fn safe_id(s:&str)->bool {
    !s.is_empty() && s.len()<=512 && !s.starts_with('-')
        && s.bytes().all(|b|b.is_ascii_alphanumeric() || b"_.:-".contains(&b))
}
fn sha(s:&str)->bool {
    matches!(s.len(),40|64) && s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))
}
fn digest(bytes:&[u8])->String {format!("{:x}",Sha256::digest(bytes))}
fn command(port:&CommandPort,args:Vec<String>,input:&[u8])->Result<Vec<u8>,String>{
    let mut p=port.clone();
    p.args.extend(args);
    p.call_bytes(input)
}
fn git_revision(port:&CommandPort,r:&str)->Result<String,String>{
    if !safe_ref(r){return Err("invalid configured Git ref".into());}
    let out=command(port,vec!["rev-parse".into(),"--verify".into(),format!("{r}^{{commit}}")],b"")?;
    let s=String::from_utf8(out).map_err(|_|"invalid Git revision")?.trim().to_string();
    if !sha(&s){return Err("invalid Git revision".into());}Ok(s)
}
impl LeadConfig {
    fn read_plan(&self,revision:&str)->Result<LeadPlan,String>{
        if !sha(revision)||!safe_ref(&self.plan_path)||self.plan_path.starts_with('/') {
            return Err("invalid pinned plan coordinate".into());
        }
        let bytes=command(&self.plan_git,
            vec!["show".into(),format!("{revision}:{}",self.plan_path)],b"")?;
        let plan:LeadPlan=serde_json::from_slice(&bytes).map_err(|_|"invalid committed lead plan")?;
        if plan.objective_ref!=self.objective_ref||plan.policy_ref!=self.policy_ref {
            return Err("lead plan objective/policy mismatch".into());
        }
        Ok(plan)
    }
    fn materialize(&self,mut p:WorkProposal,revision:&str,base:&str,native:Option<&sensiblaw_proof_search_loop::factory_cycle::ContextSlice>,
        registered:Option<&crate::factory_context::RegisteredWorkContext>)->Result<WorkProposal,String>{
        if p.actor_ref!=self.actor_ref||p.executor_ref!=self.executor_ref||
            p.scope_ref!=self.scope_ref||p.acceptance_ref!=self.acceptance_ref {
            return Err("lead task outside configured actor/executor/scope/policy".into());
        }
        let c=p.lead_contract.as_mut().ok_or("lead contract required")?;
        if !c.plan_revision.is_empty() && c.plan_revision!=revision {
            return Err("lead contract plan revision mismatch".into());
        }
        if c.base_revision!=base || !sha(&c.base_revision) || c.instructions.trim().is_empty()
            || c.instructions.len()>100_000 || c.deliverable.trim().is_empty()
            || c.deliverable.len()>16_384 || c.acceptance.trim().is_empty() || c.acceptance.len()>16_384 {
            return Err("invalid task contract or unauthorized base".into());
        }
        if let Some(registered)=registered{
            if p.candidate.target_residual_refs.is_empty()||
                !p.candidate.target_residual_refs.iter().all(|r|registered.eligible_residuals.contains(r)){
                return Err("lead target has no exact current registered nomination".into());
            }
        }
        if let Some(native)=native.or(registered.map(|r|&r.context)) {
            if p.context.context_ref!=native.context_ref {
                return Err("lead context stale against native workbench".into());
            }
            for (target,required) in [(&mut p.context.source_refs,&native.source_refs),
                (&mut p.context.retained_residual_refs,&native.retained_residual_refs),
                (&mut p.context.reopening_refs,&native.reopening_refs)] {
                for v in required {if !target.contains(v){target.push(v.clone());}}
            }
        }
        c.plan_revision=revision.into();
        let source=format!("git:{revision}:{}",self.plan_path);
        if !p.context.source_refs.contains(&source){p.context.source_refs.push(source);}
        Ok(p)
    }
    fn read_native_context(&self)->Result<Option<sensiblaw_proof_search_loop::factory_cycle::ContextSlice>,String>{
        self.native_context.as_ref().map(|c| {
            let receipt=c.read()?;
            serde_json::from_value(receipt["context"].clone()).map_err(|_|"invalid native context slice".into())
        }).transpose()
    }
    fn read_registered_context(&self,state:Option<&Campaign>,attempt:Option<(&AttemptKey,&WorkProposal,Option<&str>)>)
        ->Result<Option<crate::factory_context::RegisteredWorkContext>,String>{
        if self.native_context.is_some()&&self.registered_context.is_some(){
            return Err("native context owners require an explicit compatible join".into());
        }
        self.registered_context.as_ref().map(|c|c.read(&self.objective_ref,state,attempt)).transpose()
    }
    pub fn inspect_registered_context(&self,state:&Campaign)->Result<Value,String>{
        let context=self.read_registered_context(Some(state),None)?.ok_or("protected registered context not configured")?;
        Ok(json!({"schema":"slr.factory_registered_context.v1","context":context.context,
            "eligible_residual_refs":context.eligible_residuals,"original_work_demand_refs":context.work,
            "strict_selection_observations":context.selection_observations,
            "candidate_only":true,"dispatch_authorized":false,"proof_payment_created":false,
            "current_source_authority_paid":false,"whole_frontier_coverage_paid":false}))
    }
    pub fn orient(&self,state:&Campaign)->Result<Vec<WorkProposal>,String>{
        if state.objective_ref!=self.objective_ref||state.policy_ref!=self.policy_ref {
            return Err("campaign coordinate mismatch".into());
        }
        let revision=git_revision(&self.plan_git,&self.plan_ref)?;
        let plan=self.read_plan(&revision)?;
        if plan.frontier_ref!=state.frontier.frontier_ref {
            // Lead should read latest state and publish next contract. No
            // recycling stale plan after independent rejection/acceptance.
            return Ok(vec![]);
        }
        let base=git_revision(&self.project_git,&self.base_ref)?;
        if self.native_context.as_ref().is_some_and(|c|c.consumer_ref!=state.frontier.consumer_ref){return Err("native context consumer mismatch".into());}
        let registered=self.read_registered_context(Some(state),None)?;
        if registered.as_ref().is_some_and(|c|c.eligible_residuals.is_empty()){return Ok(vec![]);}
        let native=self.read_native_context()?;
        plan.proposals.into_iter().map(|p|self.materialize(p,&revision,&base,native.as_ref(),registered.as_ref())).collect()
    }
    fn exact_contract(&self,key:&AttemptKey,p:&WorkProposal,pending_admission:Option<&str>)->Result<String,String>{
        if key.objective!=self.objective_ref||key.policy!=self.policy_ref||
            key.action!=p.candidate.move_.move_ref||key.context!=p.context.context_ref {
            return Err("attempt/contract coordinate mismatch".into());
        }
        let c=p.lead_contract.as_ref().ok_or("lead contract missing")?;
        // Current approved plan must still be the same immutable commit when
        // admitting/dispatching. A changed plan is a hold, not a new mutation.
        if git_revision(&self.plan_git,&self.plan_ref)?!=c.plan_revision{
            return Err("lead plan changed before dispatch".into());
        }
        let base=git_revision(&self.project_git,&self.base_ref)?;
        let plan=self.read_plan(&c.plan_revision)?;
        if plan.frontier_ref!=key.frontier {return Err("stale plan frontier".into());}
        let mut matches=plan.proposals.into_iter().filter(|q|q.candidate.move_.move_ref==key.action);
        let q=matches.next().ok_or("task missing from committed plan")?;
        let registered=self.read_registered_context(None,Some((key,p,pending_admission)))?;
        let native=self.read_native_context()?;
        if matches.next().is_some()||self.materialize(q,&c.plan_revision,&base,native.as_ref(),registered.as_ref())?!=*p {
            return Err("ambiguous or altered lead contract".into());
        }
        let bytes=serde_json::to_vec(&(key,p)).map_err(|_|"contract encoding failed")?;
        Ok(format!("lead-contract-sha256:{}",digest(&bytes)))
    }
    pub fn admit(&self,key:&AttemptKey,p:&WorkProposal)->Result<String,String>{
        self.exact_contract(key,p,None)
    }
    fn branch(&self,key:&AttemptKey)->Result<String,String>{
        let bytes=serde_json::to_vec(key).map_err(|_|"attempt encoding failed")?;
        Ok(format!("factory/{}",digest(&bytes)))
    }
    fn launch(&self,p:&Prepared)->Result<OperationBinding,String>{
        if self.exact_contract(&p.key,&p.proposal,Some(&p.admission_ref))?!=p.admission_ref{
            return Err("admission mismatch".into());
        }
        if !safe_id(&self.project_id)||!safe_id(&self.provider)||!safe_id(&self.model){
            return Err("invalid configured T3 project/provider/model".into());
        }
        let c=p.proposal.lead_contract.as_ref().ok_or("lead contract missing")?;
        let prompt=format!(
            "Objective: {}\nTask: {}\nPinned plan: {}\nPinned base: {}\nScope: {}\n\n{}\n\nDeliverable: {}\nAcceptance: {}\n\nContext references (not claims of proof):\n{}\n\nProof leads dev; dev leads run. All new production code Rust in SLR. ITIR glue only. Stay within approved branch, tools and scope; do not merge or weaken independent checks. Return actual artifact/commit refs, checks and remaining gaps. No background delegation or work that outlives this task in this serialized P0. A reply is not acceptance.",
            p.key.objective,p.key.action,c.plan_revision,c.base_revision,p.proposal.scope_ref,
            c.instructions,c.deliverable,c.acceptance,
            serde_json::to_string(&p.proposal.context).map_err(|_|"context encoding failed")?);
        let branch=self.branch(&p.key)?;
        let title=format!("AO {}",&branch["factory/".len()..]);
        let bytes=command(&self.t3,vec!["thread".into(),"start".into(),self.project_id.clone(),"-".into(),
            "--provider".into(),self.provider.clone(),"--model".into(),self.model.clone(),
            "--worktree".into(),c.base_revision.clone(),"--branch".into(),branch,
            "--title".into(),title,"--json".into()],prompt.as_bytes())?;
        let v:Value=serde_json::from_slice(&bytes).map_err(|_|"T3 launch receipt malformed")?;
        let get=|k:&str|v.get(k).and_then(Value::as_str).filter(|s|safe_id(s)).map(str::to_owned)
            .ok_or_else(||format!("T3 launch missing {k}"));
        let project_ref=get("projectId")?;
        if project_ref!=self.project_id{return Err("T3 project mismatch".into());}
        Ok(OperationBinding{key:p.key.clone(),executor_ref:self.executor_ref.clone(),project_ref,
            thread_ref:get("threadId")?,run_ref:get("runId")?})
    }
    pub fn dispatch(&self,p:&Prepared)->EffectResult{
        self.launch(p).map(EffectResult::Started).unwrap_or_else(EffectResult::Unknown)
    }
    fn read_worker(&self,p:&Prepared,op:&OperationBinding)->Result<EffectResult,String>{
        if op.key!=p.key||op.executor_ref!=self.executor_ref||op.project_ref!=self.project_id||
            !safe_id(&op.thread_ref)||!safe_id(&op.run_ref){
            return Err("T3 reconciliation coordinate mismatch".into());
        }
        let bytes=command(&self.t3,vec!["thread".into(),"show".into(),op.thread_ref.clone(),
            "--messages".into(),"0".into(),"--json".into()],b"")?;
        let v:Value=serde_json::from_slice(&bytes).map_err(|_|"invalid T3 read result")?;
        let t=v.get("thread").ok_or("missing T3 thread")?;
        let branch=self.branch(&p.key)?;
        let str_field=|k:&str|t.get(k).and_then(Value::as_str);
        if str_field("threadId")!=Some(op.thread_ref.as_str())||
            str_field("projectId")!=Some(op.project_ref.as_str())||
            str_field("latestRunId")!=Some(op.run_ref.as_str())||
            str_field("providerInstanceId")!=Some(self.provider.as_str())||
            str_field("model")!=Some(self.model.as_str())||
            str_field("branch")!=Some(branch.as_str())||
            !str_field("worktreePath").is_some_and(|s|Path::new(s).is_absolute()) {
            return Err("T3 observed thread/run/worktree binding differs".into());
        }
        let terminal=matches!(str_field("status"),Some("completed"|"failed"|"cancelled"|"interrupted"|"rolled_back"));
        let no_background=t.get("pendingBackgroundTasks").map_or(true,|v|v.as_array().is_some_and(Vec::is_empty));
        let no_wait=t.get("blockedOnThreadWait").map_or(true,|v|v.as_bool()==Some(false));
        if !terminal||!t.get("activeRunId").is_some_and(Value::is_null)||
            t.get("pendingRequestCount").and_then(Value::as_u64)!=Some(0)||!no_background||!no_wait {
            return Ok(EffectResult::Started(op.clone()));
        }
        // This is only the provider's terminal report. The configured referee
        // must inspect the actual code/CAD/artifact, not accept a T3 status.
        let report=format!("t3:{}:{}:{}",op.project_ref,op.thread_ref,op.run_ref);
        Ok(EffectResult::Observed(Observation{operation:Some(op.clone()),key:p.key.clone(),
            artifact_ref:report.clone(),observation_ref:format!("{report}:terminal-report"),
            artifact_digest:digest(&bytes),environment_ref:format!("t3:{}:{}",self.provider,self.model)}))
    }
    pub fn reconcile(&self,p:&Prepared,op:Option<&OperationBinding>)->EffectResult{
        match op{
            Some(op)=>self.read_worker(p,op).unwrap_or_else(EffectResult::Unknown),
            None=>EffectResult::Unknown("unknown launch identity; operator reconcile exact T3 operation; never resend".into()),
        }
    }
}
