//! Native port executable: one committed lead plan and existing T3 CLI.
use sensiblaw_world_expansion_runtime::factory_lead::LeadConfig;
use sensiblaw_proof_search_loop::factory_cycle::{Campaign,AttemptKey,WorkProposal,Prepared,OperationBinding};
use serde::Deserialize;
use serde_json::{json,Value};
use std::{fs::File,io::{self,Read},path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {schema:String,kind:String,input:Value}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Admit {key:AttemptKey,proposal:WorkProposal}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reconcile {prepared:Prepared,operation:Option<OperationBinding>}

fn read_bounded(reader:impl Read)->Result<Vec<u8>,String>{
    const LIMIT:u64=16*1024*1024;
    let mut bytes=Vec::new();
    reader.take(LIMIT+1).read_to_end(&mut bytes).map_err(|_|"input read failed")?;
    if bytes.len() as u64>LIMIT{return Err("oversized input".into());}
    Ok(bytes)
}
fn execute()->Result<Value,String>{
    let mode=std::env::args().nth(1).ok_or("port kind required")?;
    let path=std::env::var("SLR_FACTORY_LEAD_CONFIG").map_err(|_|"protected lead config required")?;
    if !Path::new(&path).is_absolute(){return Err("absolute lead config required".into());}
    let config:LeadConfig=serde_json::from_slice(&read_bounded(File::open(path)
        .map_err(|_|"lead config unavailable")?)?).map_err(|_|"invalid lead config")?;
    let r:Request=serde_json::from_slice(&read_bounded(io::stdin().lock())?)
        .map_err(|_|"invalid port request")?;
    if r.schema!="slr.factory_port.v1"||r.kind!=mode{return Err("port mode/schema mismatch".into());}
    match mode.as_str(){
        "inspect-registered-context"=>{
            let state:Campaign=serde_json::from_value(r.input).map_err(|_|"invalid campaign")?;
            config.inspect_registered_context(&state)
        },
        "orient"=>{
            let state:Campaign=serde_json::from_value(r.input).map_err(|_|"invalid campaign")?;
            Ok(json!(config.orient(&state)?))
        },
        "admit"=>{
            let a:Admit=serde_json::from_value(r.input).map_err(|_|"invalid admission")?;
            let admission_ref=config.admit(&a.key,&a.proposal)?;
            Ok(json!({"key":a.key,"admission_ref":admission_ref}))
        },
        "dispatch"=>{
            if !std::env::var("SLR_FACTORY_ENABLE").is_ok_and(|v|v=="1"){
                return Err("explicit factory enable required".into());
            }
            let p:Prepared=serde_json::from_value(r.input).map_err(|_|"invalid preparation")?;
            Ok(json!(config.dispatch(&p)))
        },
        "reconcile"=>{
            let r:Reconcile=serde_json::from_value(r.input).map_err(|_|"invalid reconciliation")?;
            Ok(json!(config.reconcile(&r.prepared,r.operation.as_ref())))
        },
        _=>Err("unknown port mode; independent verifier must be separate".into())
    }
}
fn main(){
    match execute(){Ok(v)=>println!("{v}"),Err(e)=>{eprintln!("{e}");std::process::exit(2)}}
}
