//! Consume the existing SLR operator-family workbench, not a new corpus or
//! a second semantic engine. Producer: PR #80 at 5277be8d380dcf47a1ffbeee6f5fd7ea0b5e39f3,
//! relational_family.rs / inspect-operator-family-workbench. Golden #1566.
//! The original workbench is retained inline for the lead; only a projection
//! of exact refs enters the factory context. No truth/payment authority.
use crate::factory_ports::CommandPort;
use sensiblaw_proof_search_loop::factory_cycle::{ContextSlice,Campaign,AttemptKey,WorkProposal,Phase};
use sensiblaw_formal_proof_bridge::FormalProofDemand;
use serde::Deserialize;
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::collections::{BTreeMap,BTreeSet};

#[derive(Debug,Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeContextConfig {
    pub cli:CommandPort,
    pub family_ref:String,
    pub query_ref:String,
    pub consumer_ref:String,
    pub evidence_requests:Vec<Value>,
}

fn field<'a>(v:&'a Value,k:&str)->Result<&'a str,String>{
    v.get(k).and_then(Value::as_str).filter(|s|!s.trim().is_empty())
        .ok_or_else(||format!("missing {k}"))
}
fn rows<'a>(v:&'a Value,k:&str)->Result<&'a [Value],String>{
    v.get(k).and_then(Value::as_array).map(Vec::as_slice)
        .ok_or_else(||format!("missing {k}"))
}
// Exact existing producer's domain-separated digest encoding. This checks
// byte correspondence, not authentication of an arbitrary caller's data.
fn canonical(v:&Value)->Value{
    match v {
        Value::Object(m)=>Value::Object(m.iter().map(|(k,v)|(k.clone(),canonical(v)))
            .collect::<BTreeMap<_,_>>().into_iter().collect()),
        Value::Array(a)=>Value::Array(a.iter().map(canonical).collect()),
        _=>v.clone(),
    }
}
fn digest(domain:&str,v:&Value)->Result<String,String>{
    let bytes=serde_json::to_vec(&canonical(v)).map_err(|_|"canonical encoding failed")?;
    let mut h=Sha256::new();
    h.update((domain.len() as u64).to_be_bytes());h.update(domain.as_bytes());
    h.update((bytes.len() as u64).to_be_bytes());h.update(bytes);
    Ok(format!("sha256:{:x}",h.finalize()))
}
impl NativeContextConfig {
    pub fn read(&self)->Result<Value,String>{
        if [&self.family_ref,&self.query_ref,&self.consumer_ref].iter()
            .any(|s|s.trim().is_empty()||s.starts_with('-')){
            return Err("invalid configured native context coordinate".into());
        }
        let requests=serde_json::to_string(&self.evidence_requests).map_err(|_|"invalid evidence requests")?;
        if requests.len()>65536{return Err("evidence requests too large".into());}
        let mut cli=self.cli.clone();
        cli.args.extend(["relational-family".into(),"inspect-operator-family-workbench".into(),
            self.family_ref.clone(),self.query_ref.clone(),requests]);
        let bytes=cli.call_bytes(b"")?;
        let raw:Value=serde_json::from_slice(&bytes).map_err(|_|"malformed native workbench")?;
        self.project(&raw)
    }
    pub fn project(&self,raw:&Value)->Result<Value,String>{
        let work=raw.get("workbench").ok_or("missing native workbench")?;
        let envelope=work.get("query_context_capsule").ok_or("missing context capsule")?;
        let cap=envelope.get("capsule").ok_or("missing capsule body")?;
        let frontier=work.get("signed_query_frontier").ok_or("missing native frontier")?;
        let wd=field(raw,"workbench_sha256")?;
        let cd=field(envelope,"capsule_digest")?;
        if wd!=digest("slr.operator-family-workbench.v1",work)? ||
            cd!=digest("slr.context.capsule.v1",cap)? ||
            work["schema"]!="slr.operator-family-workbench.v1" ||
            envelope["schema"]!="slr.query-context-capsule-envelope.v1" ||
            cap["schema"]!="slr.query-context-capsule.v1" ||
            frontier["schema"]!="slr.signed-query-frontier.v1" ||
            frontier["capsule_digest"]!=cd ||
            cap["shared_transaction_snapshot"]!=true ||
            cap["query_scoped"]!=true ||
            work["selected_observation_scope_only"]!=true ||
            work["outside_cohort_unsearched"]!=true ||
            frontier["exact_current_replay"]!=true ||
            frontier["candidate_only"]!=true ||
            frontier["formal_consumer_equivalence_paid"]!=false ||
            frontier["executes_acquisition"]!=false {
            return Err("native snapshot/schema/digest mismatch".into());
        }
        for v in [work,cap,frontier]{
            if field(v,"family_ref")?!=self.family_ref ||
                field(v,"query_ref")?!=self.query_ref ||
                field(v,"consumer_ref")?!=self.consumer_ref ||
                v["writes_database"]!=false || v["world_truth_paid"]!=false {
                return Err("native scope or authority mismatch".into());
            }
        }
        if work["creates_semantic_authority"]!=false ||
            cap["creates_semantic_authority"]!=false ||
            envelope["creates_semantic_authority"]!=false ||
            envelope["writes_database"]!=false ||
            frontier["structural_residuals"]!=cap["residuals"] ||
            frontier["existing_queues"]!=cap["queues"] {
            return Err("native residual/queue or authority mismatch".into());
        }
        let mut sources=BTreeSet::new();
        let mut residuals=BTreeSet::new();
        let mut selectors=BTreeSet::new();
        for row in rows(cap,"sources")?{
            if !selectors.insert(field(row,"selector_ref")?.to_owned()){
                return Err("duplicate selector".into());
            }
            for k in ["source_revision_ref","source_span_ref","observation_ref"]{
                sources.insert(field(row,k)?.to_owned());
            }
        }
        if sources.is_empty(){return Err("empty selected source scope".into());}
        for row in rows(cap,"residuals")?{
            if !residuals.insert(field(row,"residual_ref")?.to_owned()){
                return Err("duplicate structural residual".into());
            }
        }
        for row in rows(frontier,"obligations")?{
            if row["candidate_only"]!=true || row["paid"]!=false ||
                !residuals.insert(field(row,"obligation_ref")?.to_owned()){
                return Err("ambiguous or promoted native obligation".into());
            }
            if let Some(refs)=row.get("existing_residual_refs"){
                for r in refs.as_array().ok_or("invalid residual inverse")?{
                    if !rows(cap,"residuals")?.iter().any(|s|s["residual_ref"]==*r){
                        return Err("missing structural inverse".into());
                    }
                }
            }
        }
        let context=ContextSlice {
            context_ref:format!("native-workbench:{wd}"),
            source_refs:sources.into_iter().collect(),
            // A candidate capsule is not an independently admitted proof.
            proof_refs:vec![],
            retained_residual_refs:residuals.into_iter().collect(),
            reopening_refs:vec![format!("native-capsule:{cd}"),self.family_ref.clone(),self.query_ref.clone()],
        };
        Ok(json!({"schema":"slr.factory_native_context.v1","context":context,
            "native_frontier":frontier,"native_workbench":raw,
            "candidate_only":true,"whole_corpus_coverage_paid":false,
            "dispatch_authorized":false,"creates_semantic_authority":false}))
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    fn cfg()->NativeContextConfig{
        NativeContextConfig{cli:CommandPort{executable:PathBuf::from("/unused"),args:vec![],
            cwd:PathBuf::from("/unused"),env_passthrough:vec![],timeout_seconds:1},
            family_ref:"family".into(),query_ref:"query".into(),consumer_ref:"consumer".into(),
            evidence_requests:vec![]}
    }
    fn packet()->Value{
        let residuals=json!([{"residual_ref":"structural"}]);
        let cap=json!({"schema":"slr.query-context-capsule.v1","family_ref":"family",
            "query_ref":"query","consumer_ref":"consumer","shared_transaction_snapshot":true,
            "query_scoped":true,"creates_semantic_authority":false,"writes_database":false,
            "world_truth_paid":false,"sources":[{"selector_ref":"selector","source_revision_ref":"rev",
                "source_span_ref":"span","observation_ref":"obs"}],"residuals":residuals,"queues":[]});
        let cd=digest("slr.context.capsule.v1",&cap).unwrap();
        let work=json!({"schema":"slr.operator-family-workbench.v1","family_ref":"family",
            "query_ref":"query","consumer_ref":"consumer","selected_observation_scope_only":true,
            "outside_cohort_unsearched":true,"world_truth_paid":false,"writes_database":false,
            "creates_semantic_authority":false,
            "query_context_capsule":{"schema":"slr.query-context-capsule-envelope.v1",
                "capsule_digest":cd,"capsule":cap,"creates_semantic_authority":false,"writes_database":false},
            "signed_query_frontier":{"schema":"slr.signed-query-frontier.v1","family_ref":"family",
                "query_ref":"query","consumer_ref":"consumer","capsule_digest":cd,
                "exact_current_replay":true,"candidate_only":true,"formal_consumer_equivalence_paid":false,
                "executes_acquisition":false,"writes_database":false,"world_truth_paid":false,
                "structural_residuals":residuals,"existing_queues":[],
                "obligations":[{"obligation_ref":"signed","candidate_only":true,"paid":false,
                    "existing_residual_refs":["structural"]}]}});
        let wd=digest("slr.operator-family-workbench.v1",&work).unwrap();
        json!({"workbench":work,"workbench_sha256":wd})
    }
    #[test]
    fn context_keeps_structural_and_signed_residuals(){
        let out=cfg().project(&packet()).unwrap();
        assert_eq!(out["context"]["retained_residual_refs"],json!(["signed","structural"]));
        assert_eq!(out["whole_corpus_coverage_paid"],false);
        assert_eq!(out["dispatch_authorized"],false);
    }
    #[test]
    fn stale_or_cross_scope_or_dropped_inverse_refuses(){
        let mut bad=packet();
        bad["workbench"]["signed_query_frontier"]["capsule_digest"]=json!("foreign");
        assert!(cfg().project(&bad).is_err());
        bad["workbench_sha256"]=json!(digest("slr.operator-family-workbench.v1",&bad["workbench"]).unwrap());
        assert!(cfg().project(&bad).is_err());
        let mut other=cfg();other.consumer_ref="foreign".into();
        assert!(other.project(&packet()).is_err());
        let mut bad=packet();
        bad["workbench"]["signed_query_frontier"]["structural_residuals"]=json!([]);
        bad["workbench_sha256"]=json!(digest("slr.operator-family-workbench.v1",&bad["workbench"]).unwrap());
        assert!(cfg().project(&bad).is_err());
    }
}


/// A protected selection of an existing source-campaign operation. This is
/// not a new queue or a source authority; positive nominations are reopened
/// against the actual current factory snapshot on every lead gate.
#[derive(Debug,Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegisteredWorkContextConfig {
    pub consumer_ref:String,
    pub source_campaign_ref:String,
    // Exactly one of a pinned operation or explicit whole-campaign scope.
    #[serde(default)]
    pub operation_ref:Option<String>,
    #[serde(default)]
    pub campaign_wide:bool,
    /// Optional strict reviewed single-selection context. Historical
    /// comparison demands need a different explicit domain receiver.
    #[serde(default)]
    pub selected_scope:Option<RegisteredSelectionScope>,
}

#[derive(Debug,Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegisteredSelectionScope{
    pub query_ref:String,
    pub policy_ref:String,
}

pub(crate) struct RegisteredWorkContext {
    pub context:ContextSlice,
    pub eligible_residuals:BTreeSet<String>,
    pub work:Vec<(String,String)>,
    pub selection_observations:Value,
}

impl RegisteredWorkContextConfig {
    pub(crate) fn read(&self,objective:&str,expected:Option<&Campaign>,
        attempt:Option<(&AttemptKey,&WorkProposal,Option<&str>)>)->Result<RegisteredWorkContext,String>{
        if [objective,self.consumer_ref.as_str(),self.source_campaign_ref.as_str()]
            .iter().any(|s|s.trim().is_empty())||self.operation_ref.as_ref().is_some_and(|s|s.trim().is_empty())
            ||self.campaign_wide==self.operation_ref.is_some()||expected.is_some()==attempt.is_some(){
            return Err("invalid registered context gate".into());
        }
        let cfg=sensiblaw_world_store::load_database_config(None).map_err(|_|"PG configuration unavailable")?;
        let mut db=postgres::Client::connect(cfg.database_url(),postgres::NoTls).map_err(|_|"registered context DB unavailable")?;
        let mut tx=db.transaction().map_err(|_|"registered context transaction unavailable")?;
        tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE READ ONLY; SET LOCAL statement_timeout='75000ms'")
            .map_err(|_|"registered context transaction setup failed")?;
        let (sequence,bytes)=sensiblaw_world_store::factory_journal::load_factory_campaign_tx(&mut tx,objective)
            .map_err(|_|"factory snapshot unavailable")?.ok_or("factory campaign not initialized")?;
        let state=crate::factory_runtime::decode(objective,sequence,&bytes)?;
        if state.frontier.consumer_ref!=self.consumer_ref || state.frontier.authority!="experimental_candidate_only"{
            return Err("registered context consumer mismatch".into());
        }
        if let Some(expected)=expected{
            if expected!=&state||!matches!(&state.phase,Phase::Ready){
                return Err("registered context orientation snapshot changed".into());
            }
        }
        if let Some((key,proposal,pending_admission))=attempt{
            if key.objective!=state.objective_ref||key.frontier!=state.frontier.frontier_ref||key.policy!=state.policy_ref||
                key.context!=proposal.context.context_ref||key.action!=proposal.candidate.move_.move_ref{
                return Err("registered context attempt mismatch".into());
            }
            match &state.phase{
                Phase::Ready if pending_admission.is_none()=>{},
                Phase::Pending(p) if &p.key==key && &p.proposal==proposal
                    && pending_admission==Some(p.admission_ref.as_str())=>{},
                _=>return Err("registered context requires Ready or exact Pending attempt".into()),
            }
        }
        let targets=state.frontier.open_residuals().map(|r|(r.residual_ref.clone(),r.proposition_ref.clone())).collect::<Vec<_>>();
        let rows=sensiblaw_pg_source_store::read_registered_factory_campaign_work_tx(
            &mut tx,&self.consumer_ref,&self.source_campaign_ref,self.operation_ref.as_deref(),&targets)?;
        // Same original snapshot as campaign and incidence. Observe each
        // distinct revision once, retaining explicit negative observations.
        let mut observations=BTreeMap::new();
        if let Some(scope)=&self.selected_scope{
            if scope.query_ref.trim().is_empty(){return Err("missing strict selection query".into());}
            for revision in rows.iter().flat_map(|(_,d)|d.source_revision_refs.iter()){
                if !observations.contains_key(revision){
                    let value=sensiblaw_pg_source_store::observe_scoped_source_selection_tx(
                        &mut tx,&self.consumer_ref,&scope.query_ref,&scope.policy_ref,revision)?;
                    observations.insert(revision.clone(),value);
                }
            }
        }
        let projected=self.project_with_selections(&state,&rows,&observations)?;
        tx.commit().map_err(|_|"registered context snapshot commit failed")?;
        Ok(projected)
    }

    /// The context identity binds the whole candidate frontier and the exact
    /// selected original work refs. Ready -> exact Pending keeps this identity
    /// only when the original frontier and work incidence are unchanged.
    #[cfg(test)]
    fn project(&self,state:&Campaign,rows:&[(String,FormalProofDemand)])->Result<RegisteredWorkContext,String>{
        self.project_with_selections(state,rows,&BTreeMap::new())
    }
    fn project_with_selections(&self,state:&Campaign,rows:&[(String,FormalProofDemand)],
        observations:&BTreeMap<String,Value>)->Result<RegisteredWorkContext,String>{
        if state.frontier.consumer_ref!=self.consumer_ref||state.frontier.authority!="experimental_candidate_only"{
            return Err("foreign registered context frontier".into());
        }
        let mut sources=BTreeSet::new();
        let mut residuals=BTreeSet::new();
        let mut eligible=BTreeSet::new();
        let mut reopen=BTreeSet::new();
        let mut work=BTreeSet::new();
        let mut work_ids=BTreeSet::new();
        let mut all_work=BTreeSet::new();
        let mut held_work=BTreeSet::new();
        for r in &state.frontier.residuals{
            if r.residual_ref.trim().is_empty()||!residuals.insert(r.residual_ref.clone()){
                return Err("ambiguous registered context residual".into());
            }
        }
        for (id,d) in rows{
            d.validate().map_err(|_|"invalid registered demand projection")?;
            if id.len()!=64||!id.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))
                ||d.consumer_ref!=self.consumer_ref||!d.candidate_only||
                d.creates_semantic_authority||d.creates_legal_authority||d.applicability_promoted||d.claim_truth_promoted||
                !state.frontier.open_residuals().any(|r|r.residual_ref==d.residual_ref
                    &&d.proposition_ref.as_deref()==Some(r.proposition_ref.as_str())){
                return Err("foreign registered work projection".into());
            }
            if !work_ids.insert(id.clone())||!all_work.insert((id.clone(),d.demand_ref.clone())){
                return Err("duplicate registered work".into());
            }
            if let Some(scope)=&self.selected_scope{
                let mut current=true;
                for revision in &d.source_revision_refs{
                    let o=observations.get(revision).ok_or("missing strict selection observation")?;
                    if o["schema"]!="slr.scoped-source-selection-observation.v1"
                        ||o["requested_revision_ref"]!=*revision||o["consumer_ref"]!=self.consumer_ref
                        ||o["query_ref"]!=scope.query_ref||o["policy_ref"]!=scope.policy_ref{
                        return Err("foreign strict selection observation".into());
                    }
                    current &= o["current"]==true && o["status"]=="current";
                }
                if !current{held_work.insert((id.clone(),d.demand_ref.clone()));continue;}
            }
            work.insert((id.clone(),d.demand_ref.clone()));
            eligible.insert(d.residual_ref.clone());
            sources.extend(d.source_revision_refs.iter().cloned());
            reopen.insert(format!("registered-source-work:{id}"));
            reopen.insert(d.demand_ref.clone());
        }
        let work:Vec<_>=work.into_iter().collect();
        let mut stamp=json!({"objective_ref":state.objective_ref,"policy_ref":state.policy_ref,
            "frontier":state.frontier,"consumer_ref":self.consumer_ref,
            "source_campaign_ref":self.source_campaign_ref,"operation_ref":self.operation_ref,
            "work":work});
        let selection_observations=if let Some(scope)=&self.selected_scope{
            // All observed candidates, including held ones, are committed.
            // Arrival, replacement, absence and review revocation therefore
            // invalidate this exact input rather than rewriting old attempts.
            json!({"query_ref":scope.query_ref,"policy_ref":scope.policy_ref,
                "all_work":all_work,"held_work":held_work,"observations":observations})
        }else{
            if !observations.is_empty(){return Err("unexpected strict selection observations".into());}
            Value::Null
        };
        if self.selected_scope.is_some(){stamp["selection_observations"]=selection_observations.clone();}
        let context=ContextSlice{
            context_ref:format!("registered-work-context:{}",digest("slr.factory.registered-context.v1",&stamp)?),
            source_refs:sources.into_iter().collect(),proof_refs:vec![],
            retained_residual_refs:residuals.into_iter().collect(),reopening_refs:reopen.into_iter().collect(),
        };
        Ok(RegisteredWorkContext{context,eligible_residuals:eligible,work,selection_observations})
    }
}


#[cfg(test)]
mod registered_context_tests {
    use super::*;
    use sensiblaw_proof_search_loop::frontier::{ProofFrontier,ProofResidual,ResidualStatus};
    fn cfg()->RegisteredWorkContextConfig{
        RegisteredWorkContextConfig{consumer_ref:"consumer".into(),source_campaign_ref:"source-campaign".into(),operation_ref:Some("operation".into()),campaign_wide:false,selected_scope:None}
    }
    fn residual(r:&str,p:&str,status:ResidualStatus)->ProofResidual{
        ProofResidual{residual_ref:r.into(),proposition_ref:p.into(),producer_class_ref:"producer".into(),
            jurisdiction_ref:None,authority_requirement_ref:None,salience:1,dependency_refs:vec![],status}
    }
    fn state()->Campaign{
        Campaign{objective_ref:"objective".into(),policy_ref:"policy".into(),sequence:0,
            frontier:ProofFrontier{consumer_ref:"consumer".into(),frontier_ref:"frontier".into(),
                residuals:vec![residual("r1","p1",ResidualStatus::Open),residual("r2","p2",ResidualStatus::Open),
                    residual("r3","p3",ResidualStatus::SatisfiedCandidate)],
                satisfied_payment_refs:vec![],contested_coordinate_refs:vec![],authority_blocked_refs:vec![],
                authority:"experimental_candidate_only"},
            phase:Phase::Ready,used_attempts:BTreeSet::new(),accepted_cycles:0,rejected_cycles:0,last_feedback:None}
    }
    fn demand(id:&str,r:&str,p:&str)->FormalProofDemand{
        FormalProofDemand{demand_ref:id.into(),obligation_ref:"obligation".into(),consumer_ref:"consumer".into(),
            pnf_revision_ref:"pnf".into(),residual_ref:r.into(),proposition_ref:Some(p.into()),
            statement_digest:"statement".into(),statement_language:"lean4".into(),target_prover:"lean".into(),
            da51_address:None,source_revision_refs:vec!["source".into()],requested_result_kind:"formal-proof".into(),
            dependent_refs:vec![],candidate_only:true,creates_semantic_authority:false,creates_legal_authority:false,
            applicability_promoted:false,claim_truth_promoted:false}
    }
    #[test]
    fn strict_source_selection_holds_missing_replaced_and_revoked_work(){
        let mut cfg=cfg();cfg.selected_scope=Some(RegisteredSelectionScope{query_ref:"q".into(),policy_ref:"policy".into()});
        let state=state();let a=("a".repeat(64),demand("d1","r1","p1"));
        let mut o=json!({"schema":"slr.scoped-source-selection-observation.v1","consumer_ref":"consumer",
            "query_ref":"q","policy_ref":"policy","requested_revision_ref":"source",
            "current":true,"status":"current","transition_ref":"first"});
        let observe=|v:&Value| BTreeMap::from([("source".into(),v.clone())]);
        let first=cfg.project_with_selections(&state,&[a.clone()],&observe(&o)).unwrap();
        assert_eq!(first.work.len(),1);
        o["transition_ref"]=json!("second");
        let later=cfg.project_with_selections(&state,&[a.clone()],&observe(&o)).unwrap();
        assert_ne!(first.context.context_ref,later.context.context_ref);
        for status in ["head_absent","revision_replaced","review_not_current","owner_unavailable","revision_untracked"]{
            o["status"]=json!(status);o["current"]=json!(false);
            let held=cfg.project_with_selections(&state,&[a.clone()],&observe(&o)).unwrap();
            assert!(held.work.is_empty());assert!(held.eligible_residuals.is_empty());
            assert_ne!(held.context.context_ref,first.context.context_ref);
            assert_eq!(held.context.retained_residual_refs,first.context.retained_residual_refs);
        }
        assert!(cfg.project_with_selections(&state,&[a.clone()],&BTreeMap::new()).is_err());
        o["consumer_ref"]=json!("foreign");
        assert!(cfg.project_with_selections(&state,&[a],&observe(&o)).is_err());
    }
    #[test]
    fn exact_scope_retains_whole_frontier_without_promoting_nominations(){
        let cfg=cfg();let state=state();
        let a=("a".repeat(64),demand("d1","r1","p1"));let b=("b".repeat(64),demand("d2","r2","p2"));
        let one=cfg.project(&state,&[a.clone()]).unwrap();
        assert_eq!(one.eligible_residuals,BTreeSet::from(["r1".to_owned()]));
        assert_eq!(one.context.retained_residual_refs,vec!["r1","r2","r3"]);
        assert!(one.context.proof_refs.is_empty());
        let both=cfg.project(&state,&[a.clone(),b.clone()]).unwrap();
        assert_ne!(one.context.context_ref,both.context.context_ref);
        assert_eq!(both.context,cfg.project(&state,&[b.clone(),a.clone()]).unwrap().context);
        let mut crossed=a.clone();crossed.1.proposition_ref=Some("p2".into());
        assert!(cfg.project(&state,&[crossed]).is_err());
        let mut closed=a.clone();closed.1.residual_ref="r3".into();closed.1.proposition_ref=Some("p3".into());
        assert!(cfg.project(&state,&[closed]).is_err());
        let mut foreign=a.clone();foreign.1.consumer_ref="other".into();
        assert!(cfg.project(&state,&[foreign]).is_err());
        assert!(cfg.project(&state,&[a.clone(),a.clone()]).is_err());
        // Repeated demand incidence across operations preserves both work IDs.
        let repeated=("c".repeat(64),a.1.clone());
        let multiple=cfg.project(&state,&[a.clone(),repeated]).unwrap();
        assert_eq!(multiple.work.len(),2);
        assert_eq!(multiple.eligible_residuals,one.eligible_residuals);
        assert_ne!(multiple.context.context_ref,one.context.context_ref);
        let mut campaign=cfg.clone();campaign.campaign_wide=true;campaign.operation_ref=None;
        assert_ne!(campaign.project(&state,&[a.clone()]).unwrap().context.context_ref,one.context.context_ref);
        let mut next=state.clone();next.sequence+=1;
        assert_eq!(one.context,cfg.project(&next,&[a.clone()]).unwrap().context);
        next.frontier.frontier_ref="new-frontier".into();
        assert_ne!(one.context.context_ref,cfg.project(&next,&[a]).unwrap().context.context_ref);
    }
}
