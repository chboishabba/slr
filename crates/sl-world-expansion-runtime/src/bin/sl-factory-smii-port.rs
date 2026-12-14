//! Thin native invocation entrypoint for existing SMII replay evidence.
//! Configure one protected scope. This port never launches T3 or changes a
//! worker's CAD artifacts. Its verification subprocess replays an existing tool.
use sensiblaw_world_expansion_runtime::factory_smii::PanelReplayConfig;
use sensiblaw_proof_search_loop::factory_cycle::{Prepared,Observation,OperationBinding};
use serde::Deserialize;
use serde_json::{json,Value};
use std::{fs::File,io::{self,Read},path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {schema:String,kind:String,input:Value}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reconcile {prepared:Prepared,operation:Option<OperationBinding>}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Verify {prepared:Prepared,observation:Observation}

fn read_bounded(reader:impl Read)->Result<Vec<u8>,String>{
    let mut b=Vec::new();
    reader.take(16*1024*1024+1).read_to_end(&mut b).map_err(|_|"input read failed")?;
    if b.len()>16*1024*1024{return Err("oversized input".into());}Ok(b)
}
fn execute()->Result<Value,String>{
    let mode=std::env::args().nth(1).ok_or("port mode required")?;
    let path=std::env::var("SLR_FACTORY_SMII_CONFIG").map_err(|_|"protected replay config required")?;
    if !Path::new(&path).is_absolute(){return Err("absolute replay config required".into());}
    let cfg:PanelReplayConfig=serde_json::from_slice(&read_bounded(File::open(path)
        .map_err(|_|"replay config unavailable")?)?).map_err(|_|"invalid replay config")?;
    let r:Request=serde_json::from_slice(&read_bounded(io::stdin().lock())?)
        .map_err(|_|"invalid port request")?;
    if r.schema!="slr.factory_port.v1"||r.kind!=mode{return Err("port mode/schema mismatch".into());}
    match mode.as_str(){
        "dispatch"=>{
            let p:Prepared=serde_json::from_value(r.input).map_err(|_|"invalid preparation")?;
            Ok(json!(cfg.dispatch(&p)))
        },
        "reconcile"=>{
            let r:Reconcile=serde_json::from_value(r.input).map_err(|_|"invalid reconciliation")?;
            if r.operation.is_some(){return Err("foreign async operation cannot be reconciled by SMII observer".into());}
            Ok(json!(cfg.dispatch(&r.prepared)))
        },
        "verify"=>{
            if std::env::var("SLR_FACTORY_ENABLE").as_deref()!=Ok("1"){
                return Err("explicit local replay enable required".into());
            }
            let r:Verify=serde_json::from_value(r.input).map_err(|_|"invalid verification request")?;
            Ok(json!(cfg.verify(&r.prepared,&r.observation)?))
        },
        _=>Err("unknown SMII port mode".into())
    }
}
fn main(){
    match execute(){Ok(v)=>println!("{v}"),Err(e)=>{eprintln!("{e}");std::process::exit(2)}}
}
