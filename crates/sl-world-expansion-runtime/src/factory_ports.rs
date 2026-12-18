//! Trusted local command transport for the native factory cycle.
//! Paths/args/environment are administrator configuration, never actor input.
//! Different ports have different authority. This does not sandbox external
//! programs or establish verifier trust merely from a returned JSON field.

use sensiblaw_proof_search_loop::factory_cycle::*;
use serde::{Deserialize, Serialize};
use serde_json::{json,Value};
use std::{io::{Read,Write},path::PathBuf,process::{Command,Stdio},
    sync::mpsc,thread,time::{Duration,Instant}};

const MAX_WIRE:u64=16*1024*1024;

#[derive(Debug,Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandPort {
    pub executable:PathBuf,
    #[serde(default)]
    pub args:Vec<String>,
    pub cwd:PathBuf,
    #[serde(default)]
    pub env_passthrough:Vec<String>,
    pub timeout_seconds:u64,
}
impl CommandPort {
    pub(crate) fn call<T:serde::de::DeserializeOwned>(&self,request:&Value)->Result<T,String>{
        let payload=serde_json::to_vec(request).map_err(|_|"request encoding failed")?;
        let bytes=self.call_bytes(&payload)?;
        serde_json::from_slice(&bytes).map_err(|_|"invalid typed port response".into())
    }
    pub fn call_bytes(&self,payload:&[u8])->Result<Vec<u8>,String>{
        if !self.executable.is_absolute() || !self.executable.is_file()
            || !self.cwd.is_absolute() || !self.cwd.is_dir()
            || !(1..=90).contains(&self.timeout_seconds) {
            return Err("invalid operator command port".into());
        }
        let payload=payload.to_vec();
        if payload.len() as u64>MAX_WIRE {return Err("oversized port request".into());}
        let mut cmd=Command::new(&self.executable);
        cmd.args(&self.args).current_dir(&self.cwd).env_clear()
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        for name in &self.env_passthrough {
            if let Some(v)=std::env::var_os(name){cmd.env(name,v);}
        }
        let mut child=cmd.spawn().map_err(|_|"port spawn failed")?;
        let mut input=child.stdin.take().ok_or("missing port stdin")?;
        let output=child.stdout.take().ok_or("missing port stdout")?;
        let (tx,rx)=mpsc::channel();
        let (write_tx,write_rx)=mpsc::channel();
        thread::spawn(move||{
            let result=input.write_all(&payload);
            let _=write_tx.send(result);
        });
        thread::spawn(move||{
            let mut bytes=Vec::new();
            let result=output.take(MAX_WIRE+1).read_to_end(&mut bytes);
            let _=tx.send(result.map(|_|bytes));
        });
        let deadline=Instant::now()+Duration::from_secs(self.timeout_seconds);
        let status=loop{
            match child.try_wait(){
                Ok(Some(s))=>break s,
                Ok(None) if Instant::now()<deadline=>thread::sleep(Duration::from_millis(20)),
                _=>{let _=child.kill();let _=child.wait();return Err("port deadline or wait failure; outcome unknown".into());}
            }
        };
        if !status.success(){return Err("port failed; outcome may be unknown".into());}
        write_rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|_|"port input deadline")?.map_err(|_|"port input failed")?;
        let bytes=rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|_|"port output deadline")?.map_err(|_|"port output failed")?;
        if bytes.len() as u64>MAX_WIRE{return Err("oversized port output".into());}
        Ok(bytes)
    }
}

#[derive(Debug,Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandPorts {
    pub orient:CommandPort,
    pub admit:CommandPort,
    pub dispatch:CommandPort,
    pub reconcile:CommandPort,
    pub verify:CommandPort,
    pub verifier_ref:String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Admission {
    key:AttemptKey,
    admission_ref:String,
}
fn request<T:Serialize>(kind:&str,value:&T)->Value {
    json!({"schema":"slr.factory_port.v1","kind":kind,"input":value})
}
impl FactoryPorts for CommandPorts {
    fn orient(&mut self,state:&Campaign)->Result<Vec<WorkProposal>,String>{
        self.orient.call(&request("orient",state))
    }
    fn admit(&mut self,key:&AttemptKey,proposal:&WorkProposal)->Result<String,String>{
        let r:Admission=self.admit.call(&request("admit",&json!({"key":key,"proposal":proposal})))?;
        if &r.key!=key || r.admission_ref.trim().is_empty(){return Err("admission coordinate mismatch".into());}
        Ok(r.admission_ref)
    }
    fn dispatch(&mut self,p:&Prepared)->EffectResult{
        self.dispatch.call(&request("dispatch",p)).unwrap_or_else(EffectResult::Unknown)
    }
    fn reconcile(&mut self,p:&Prepared,operation:Option<&OperationBinding>)->EffectResult{
        self.reconcile.call(&request("reconcile",&json!({"prepared":p,"operation":operation}))).unwrap_or_else(EffectResult::Unknown)
    }
    fn verify(&mut self,p:&Prepared,o:&Observation)->Result<ScopedCheck,String>{
        let check:ScopedCheck=self.verify.call(&request("verify",&json!({"prepared":p,"observation":o})))?;
        if self.verifier_ref.trim().is_empty() || check.verifier_ref!=self.verifier_ref{
            return Err("wrong configured verifier identity".into());
        }
        Ok(check)
    }
}
