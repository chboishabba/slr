//! Native factory persistence/transport composition.
//! Existing PG WorldStore owns the journal. The port implementation must be
//! a trusted local integration boundary; no actor-provided authority or shell.

use sensiblaw_proof_search_loop::factory_cycle::{Campaign, FactoryJournal, Phase};
use sensiblaw_world_store::WorldStore;

const SNAPSHOT_SCHEMA:&str="slr.factory_campaign.v1";

#[derive(serde::Serialize,serde::Deserialize)]
struct Snapshot {
    schema:String,
    campaign:Campaign,
}

fn encode(state:&Campaign)->Result<Vec<u8>,String>{
    serde_json::to_vec(&Snapshot{schema:SNAPSHOT_SCHEMA.into(),campaign:state.clone()})
        .map_err(|e|e.to_string())
}
pub(crate) fn decode(objective:&str,sequence:i64,bytes:&[u8])->Result<Campaign,String>{
    let snapshot:Snapshot=serde_json::from_slice(bytes).map_err(|e|e.to_string())?;
    let state=snapshot.campaign;
    if snapshot.schema!=SNAPSHOT_SCHEMA || state.objective_ref!=objective
        || i64::try_from(state.sequence).ok()!=Some(sequence)
        || state.frontier.authority!="experimental_candidate_only"{
        return Err("factory snapshot coordinate/schema mismatch".into());
    }
    // Reject noncanonical payloads; exact-byte CAS cannot accidentally accept
    // a different serialization or a schema with silently ignored fields.
    if encode(&state)?!=bytes { return Err("noncanonical factory snapshot".into()); }
    Ok(state)
}

pub struct PgFactoryJournal {
    store:WorldStore,
    objective:String,
}
impl PgFactoryJournal {
    pub fn new(store:WorldStore,objective:String)->Self{ Self{store,objective} }

    /// Explicit operator initialization, after the schema owner approves the
    /// migration. No implicit creation or state reset during normal replay.
    pub fn initialize(&mut self,state:&Campaign)->Result<bool,String>{
        if state.objective_ref!=self.objective || state.sequence!=0
            || !matches!(&state.phase,Phase::Ready) || !state.used_attempts.is_empty()
            || state.accepted_cycles!=0 || state.rejected_cycles!=0
            || state.last_feedback.is_some()
            || state.frontier.authority!="experimental_candidate_only"{
            return Err("invalid initial campaign".into());
        }
        self.store.initialize_factory_campaign(&self.objective,&encode(state)?)
            .map_err(|e|e.to_string())
    }
}
impl FactoryJournal for PgFactoryJournal {
    fn load(&mut self)->Result<Campaign,String>{
        let (sequence,bytes)=self.store.load_factory_campaign(&self.objective)
            .map_err(|e|e.to_string())?.ok_or("campaign not initialized")?;
        decode(&self.objective,sequence,&bytes)
    }
    fn compare_and_swap(&mut self,expected:&Campaign,next:&Campaign)->Result<bool,String>{
        if expected.objective_ref!=self.objective || next.objective_ref!=self.objective
            || expected.policy_ref!=next.policy_ref
            || expected.sequence.checked_add(1)!=Some(next.sequence){
            return Err("invalid factory snapshot transition".into());
        }
        let sequence=i64::try_from(expected.sequence).map_err(|_|"sequence overflow")?;
        self.store.compare_and_swap_factory_campaign(&self.objective,sequence,
            &encode(expected)?,&encode(next)?).map_err(|e|e.to_string())
    }
}
