//! Scoped existing SMII artifact observer and independent numerical replay.
//! Golden: Agda #1566 PanelReplayCoordinate. Reuses the existing
//! scripts/evaluate_operator_tree.py, not a second geometry implementation.
//! Parent-surgery acceptance is NOT Gate-6 absolute or physical acceptance.
use crate::factory_ports::CommandPort;
use sensiblaw_proof_search_loop::factory_cycle::{
    Prepared,Observation,EffectResult,ScopedCheck,CheckStatus,
};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest,Sha256};
use std::{fs::{self,File},io::Read,path::{Path,PathBuf},time::{SystemTime,UNIX_EPOCH}};

const LIMIT:u64=16*1024*1024;
const INPUT_LIMIT:u64=1024*1024*1024;

#[derive(Debug,Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelReplayConfig {
    pub objective_ref:String,
    pub policy_ref:String,
    pub acceptance_ref:String,
    pub scope_ref:String,
    pub executor_ref:String,
    pub actor_ref:String,
    pub verifier_ref:String,
    pub environment_ref:String,
    pub target_ref:String,
    pub panel_receipt:PathBuf,
    pub panel_receipt_hash:String,
    pub mesh:PathBuf,
    pub mesh_hash:String,
    pub seam_edges:PathBuf,
    pub seam_edges_hash:String,
    pub panel_id:String,
    pub tree_id:String,
    pub worker_receipt:PathBuf,
    pub verifier_output_root:PathBuf,
    // Protected command: existing Python interpreter, fixed args
    // ["-m","scripts.evaluate_operator_tree"], cwd pinned SMII checkout.
    pub evaluator:CommandPort,
}

fn file_hash(path:&Path,max:u64)->Result<String,String>{
    if !path.is_absolute(){return Err("absolute artifact path required".into());}
    let f=File::open(path).map_err(|_|"artifact unavailable")?;
    if !f.metadata().map_err(|_|"artifact metadata unavailable")?.is_file(){
        return Err("regular artifact file required".into());
    }
    let mut h=Sha256::new();let mut n=0u64;
    let mut f=f.take(max+1);let mut b=[0u8;65536];
    loop{
        let m=f.read(&mut b).map_err(|_|"artifact read failed")?;
        if m==0{break;}
        n+=m as u64;
        if n>max{return Err("artifact exceeds bound".into());}
        h.update(&b[..m]);
    }
    Ok(format!("{:x}",h.finalize()))
}
fn receipt(path:&Path)->Result<(Value,String),String>{
    if !path.is_absolute(){return Err("absolute receipt path required".into());}
    let f=File::open(path).map_err(|_|"receipt unavailable")?;
    if !f.metadata().map_err(|_|"receipt metadata unavailable")?.is_file(){
        return Err("regular receipt file required".into());
    }
    let mut b=Vec::new();
    f.take(LIMIT+1).read_to_end(&mut b).map_err(|_|"receipt read failed")?;
    if b.len() as u64>LIMIT{return Err("receipt exceeds bound".into());}
    let v=serde_json::from_slice(&b).map_err(|_|"invalid receipt JSON")?;
    Ok((v,format!("{:x}",Sha256::digest(&b))))
}
fn text_path(path:&Path)->Result<String,String>{
    if !path.is_absolute(){return Err("absolute path required".into());}
    path.to_str().map(str::to_owned).ok_or("non-UTF8 path".into())
}
impl PanelReplayConfig {
    fn scope(&self,p:&Prepared)->Result<(),String>{
        if p.key.objective!=self.objective_ref || p.key.policy!=self.policy_ref ||
            p.proposal.acceptance_ref!=self.acceptance_ref ||
            p.proposal.scope_ref!=self.scope_ref || p.proposal.executor_ref!=self.executor_ref ||
            p.proposal.actor_ref!=self.actor_ref || self.actor_ref==self.verifier_ref ||
            self.verifier_ref.trim().is_empty() || self.environment_ref.trim().is_empty() ||
            self.target_ref.trim().is_empty() ||
            p.proposal.candidate.target_residual_refs.as_slice()!=[self.target_ref.clone()] ||
            p.proposal.input_artifact_ref!=format!("smii-panel-receipt:sha256:{}",self.panel_receipt_hash){
            return Err("SMII replay outside configured scope".into());
        }
        Ok(())
    }
    fn inputs(&self)->Result<(),String>{
        for (path,expected,limit) in [(&self.panel_receipt,&self.panel_receipt_hash,LIMIT),
            (&self.mesh,&self.mesh_hash,INPUT_LIMIT),(&self.seam_edges,&self.seam_edges_hash,INPUT_LIMIT)]{
            if file_hash(path,limit)?!=*expected{return Err("SMII source artifact hash changed".into());}
        }
        Ok(())
    }
    fn check_binding(&self,v:&Value)->Result<bool,String>{
        if v["schema_version"]!="smii.operator_tree_backend_evaluation.v1" ||
            v["claim_boundary"]!="depth_n_tree_is_measured_on_materialized_charts_not_promoted_from_delta_composition" ||
            v["source_panel_unwrap_receipt_hash"]!=self.panel_receipt_hash ||
            v["mesh_hash"]!=self.mesh_hash || v["seam_edges_hash"]!=self.seam_edges_hash ||
            v["panel_id"]!=self.panel_id || v["source_tree_id"]!=self.tree_id ||
            !v["measured_metrics"].is_object() ||
            !v["backend_competitions"].as_array().is_some_and(|a|!a.is_empty()) ||
            !v["final_face_partition"].as_array().is_some_and(|a|!a.is_empty()) ||
            !v["operators"].as_array().is_some_and(|a|a.len()>=2){
            return Err("SMII evaluation receipt scope/binding mismatch".into());
        }
        let blockers=v["blockers"].as_array().ok_or("missing replay blockers")?;
        match (v["promotion"].as_u64(),v["operator_hard_gate_passes"].as_bool()){
            (Some(1),Some(true)) if blockers.is_empty()&&v["existing_parent_acceptance"]==true=>Ok(true),
            (Some(0),Some(false)) if !blockers.is_empty()=>Ok(false),
            _=>Err("inconsistent existing evaluator gate receipt".into()),
        }
    }
    fn observe(&self,p:&Prepared)->Result<Observation,String>{
        self.scope(p)?;self.inputs()?;
        let (v,h)=receipt(&self.worker_receipt)?;
        self.check_binding(&v)?;
        self.inputs()?;
        Ok(Observation{operation:None,key:p.key.clone(),
            artifact_ref:text_path(&self.worker_receipt)?,
            observation_ref:format!("smii-panel-replay-candidate:sha256:{h}"),
            artifact_digest:h,environment_ref:self.environment_ref.clone()})
    }
    // Read-only observation of the real existing worker receipt; no fabricated
    // fixture, no claim of executing a new solve.
    pub fn dispatch(&self,p:&Prepared)->EffectResult{
        self.observe(p).map(EffectResult::Observed).unwrap_or_else(EffectResult::Unknown)
    }
    pub fn verify(&self,p:&Prepared,o:&Observation)->Result<ScopedCheck,String>{
        self.scope(p)?;
        if self.observe(p)?!=*o{return Err("SMII candidate changed before independent replay".into());}
        let (candidate,candidate_hash)=receipt(&self.worker_receipt)?;
        if candidate_hash!=o.artifact_digest{return Err("SMII candidate hash mismatch".into());}
        if !self.verifier_output_root.is_absolute() || !self.verifier_output_root.is_dir(){
            return Err("protected verifier output directory required".into());
        }
        let nonce=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_|"clock unavailable")?.as_nanos();
        let dir=self.verifier_output_root.join(format!("replay-{}-{nonce}",std::process::id()));
        fs::create_dir(&dir).map_err(|_|"exclusive verifier run directory failed")?;
        let out=dir.join("operator_tree_backend_evaluation.json");
        let mut command=self.evaluator.clone();
        command.args.extend(["--panel-unwrap-receipt".into(),text_path(&self.panel_receipt)?,
            "--mesh".into(),text_path(&self.mesh)?,"--seam-edges".into(),text_path(&self.seam_edges)?,
            "--panel-id".into(),self.panel_id.clone(),"--tree-id".into(),self.tree_id.clone(),
            "--out".into(),text_path(&out)?]);
        command.call_bytes(b"")?;
        self.inputs()?;
        if self.observe(p)?!=*o{return Err("SMII candidate changed during independent replay".into());}
        let (actual,hash)=receipt(&out)?;
        let passes=self.check_binding(&actual)?;
        // Exact replay, no tolerance or threshold relaxation in the adapter.
        // A differing numerical result is unresolved, not a synthetic reject.
        let status=if actual!=candidate{CheckStatus::Unresolved}
            else if passes{CheckStatus::Verified}else{CheckStatus::Refuted};
        let targets=if status==CheckStatus::Verified{vec![self.target_ref.clone()]}else{vec![]};
        Ok(ScopedCheck{observation:o.clone(),acceptance_ref:self.acceptance_ref.clone(),
            verifier_ref:self.verifier_ref.clone(),
            receipt_ref:format!("smii-parent-surgery-replay:sha256:{hash}:{}",text_path(&out)?),
            status,satisfied_targets:targets})
    }
}
