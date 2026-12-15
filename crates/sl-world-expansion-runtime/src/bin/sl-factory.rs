//! Local operator entrypoint for the source-written P0 factory cycle.
//! No implicit schema install, init, dispatch or migration on status reads.
use sensiblaw_proof_search_loop::factory_cycle::{Campaign,FactoryJournal,WorkProposal,run,run_poll_known};
use sensiblaw_world_expansion_runtime::gsd_qualification::{GsdQualificationConfig,GsdQualifiedPorts};
use sensiblaw_world_expansion_runtime::{factory_runtime::PgFactoryJournal,factory_ports::CommandPorts};
use sensiblaw_world_store::{WorldStore,load_database_config};
use serde_json::json;
use std::{env,io::{self,Read},fs::File,path::Path};

fn fail(message:&str)->!{eprintln!("{message}");std::process::exit(2)}
fn allow_effects()->bool{env::var("SLR_FACTORY_ENABLE").as_deref()==Ok("1")}
fn read_bounded(mut reader:impl Read)->Result<Vec<u8>,String>{
    const MAX:u64=16*1024*1024;
    let mut b=Vec::new();
    reader.by_ref().take(MAX+1).read_to_end(&mut b).map_err(|_|"input read failed")?;
    if b.len() as u64>MAX{return Err("oversized input".into());}Ok(b)
}
fn gsd_config()->Result<GsdQualificationConfig,String>{
    let path=env::var("SLR_FACTORY_GSD_CONFIG").map_err(|_|"protected GSD config required")?;
    if !Path::new(&path).is_absolute(){return Err("absolute protected GSD config required".into());}
    serde_json::from_slice(&read_bounded(File::open(path).map_err(|_|"GSD config unavailable")?)?)
        .map_err(|_|"invalid protected GSD config".into())
}
fn main(){
    if let Err(e)=execute(){fail(&e)}
}
fn execute()->Result<(),String>{
    let a:Vec<String>=env::args().skip(1).collect();
    let mode=a.first().map(String::as_str).ok_or("usage: sl-factory install-schema | init OBJECTIVE | status OBJECTIVE | inspect-native-context | run|run-poll|run-gsd OBJECTIVE STEPS | inspect-gsd-binding|inspect-gsd-qualified OBJECTIVE | inspect-gsd-reuse OBJECTIVE [AFTER] | inspect-retained-proof DEMAND [AFTER]")?;
    if mode=="inspect-retained-proof" {
        if !(2..=3).contains(&a.len()){return Err("inspect-retained-proof DEMAND [AFTER]".into());}
        let config=load_database_config(None).map_err(|_|"PG configuration unavailable")?;
        let page=sensiblaw_formal_proof_bridge::discover_retained_proof(
            config.database_url(),&a[1],a.get(2).map(String::as_str).unwrap_or(""),32)
            .map_err(|_|"retained proof discovery unavailable")?;
        println!("{}",sensiblaw_world_expansion_runtime::gsd_qualification::retained_proof_page_json(&page));
        return Ok(());
    }
    if mode=="inspect-native-context" {
        if a.len()!=1{return Err("inspect-native-context takes no actor arguments".into());}
        let path=env::var("SLR_FACTORY_CONTEXT_CONFIG").map_err(|_|"protected native context config required")?;
        if !Path::new(&path).is_absolute(){return Err("absolute context config required".into());}
        let cfg:sensiblaw_world_expansion_runtime::factory_context::NativeContextConfig=
            serde_json::from_slice(&read_bounded(File::open(path).map_err(|_|"context config unavailable")?)?)
            .map_err(|_|"invalid context config")?;
        println!("{}",cfg.read()?);
        return Ok(());
    }
    if mode=="install-schema" {
        if a.len()!=1 || !allow_effects(){return Err("explicit schema install approval required".into());}
        let config=load_database_config(None).map_err(|_|"PG configuration unavailable")?;
        let mut store=WorldStore::connect(&config).map_err(|_|"PG connection unavailable")?;
        store.ensure_factory_journal_schema().map_err(|_|"schema installation failed")?;
        println!("{{\"schema_installed\":true}}");return Ok(());
    }
    if !matches!(mode,"init"|"status"|"run"|"run-poll"|"run-gsd"|"inspect-gsd-binding"|"inspect-gsd-qualified"|"inspect-gsd-reuse") ||
        if mode=="inspect-gsd-reuse" {!(2..=3).contains(&a.len())}
        else {a.len()!=if matches!(mode,"run"|"run-poll"|"run-gsd"){3}else{2}} {return Err("invalid factory command".into());}
    let objective=&a[1];
    if objective.trim().is_empty(){return Err("empty objective".into());}
    if !matches!(mode,"status"|"inspect-gsd-binding"|"inspect-gsd-qualified"|"inspect-gsd-reuse") && !allow_effects(){return Err("explicit local factory opt-in required".into());}
    let config=load_database_config(None).map_err(|_|"PG configuration unavailable")?;
    let store=WorldStore::connect(&config).map_err(|_|"PG connection unavailable")?;
    let mut journal=PgFactoryJournal::new(store,objective.clone());
    match mode{
        "init"=>{
            let state:Campaign=serde_json::from_slice(&read_bounded(io::stdin().lock())?)
                .map_err(|_|"invalid initial snapshot")?;
            if !journal.initialize(&state).map_err(|_|"campaign initialization failed")?{
                return Err("campaign already exists; no overwrite".into());
            }
            println!("{{\"initialized\":true}}");
        },
        "status"=>{
            let state=journal.load().map_err(|_|"campaign unavailable")?;
            println!("{}",json!({"schema":"slr.factory_status.v1","candidate_only":true,
                "dispatch_authorized":false,"campaign":state}));
        },
        "inspect-gsd-reuse"=>{
            let cfg=gsd_config()?;
            let state=journal.load().map_err(|_|"campaign unavailable")?;
            println!("{}",cfg.inspect_reuse(config.database_url(),&state,
                a.get(2).map(String::as_str).unwrap_or(""))?);
        },
        "inspect-gsd-binding"|"inspect-gsd-qualified"=>{
            let cfg=gsd_config()?;
            let proposal:WorkProposal=serde_json::from_slice(&read_bounded(io::stdin().lock())?)
                .map_err(|_|"invalid proposed GSD work")?;
            let state=journal.load().map_err(|_|"campaign unavailable")?;
            let output=if mode=="inspect-gsd-binding" {
                cfg.inspect_binding(&state,&proposal)?
            } else {cfg.inspect_qualified(config.database_url(),&state,&proposal)?};
            println!("{}",output);
        },
        "run"|"run-poll"|"run-gsd"=>{
            let steps=a[2].parse::<usize>().map_err(|_|"invalid step budget")?;
            if !(1..=100).contains(&steps){return Err("step budget must be 1..100".into());}
            let profile=env::var("SLR_FACTORY_PORT_PROFILE").map_err(|_|"operator port profile required")?;
            if !Path::new(&profile).is_absolute(){return Err("absolute protected profile path required".into());}
            let mut ports:CommandPorts=serde_json::from_slice(&read_bounded(File::open(profile)
                .map_err(|_|"port profile unavailable")?)?).map_err(|_|"invalid port profile")?;
            let disposition=if mode=="run-gsd" {
                let cfg=gsd_config()?;
                if cfg.objective_ref!=*objective{return Err("foreign GSD objective".into());}
                let mut qualified=GsdQualifiedPorts::new(ports,cfg,config.database_url().to_owned());
                run(&mut journal,&mut qualified,steps)
            } else if mode=="run-poll" {
                run_poll_known(&mut journal,&mut ports,steps,std::time::Duration::from_secs(2))
            } else {run(&mut journal,&mut ports,steps)}.map_err(|_|"factory stopped; inspect journal; never blindly resend")?;
            let state=journal.load().map_err(|_|"campaign unavailable")?;
            println!("{}",json!({"schema":"slr.factory_run.v1","candidate_only":true,
                "disposition":format!("{disposition:?}"),"campaign":state}));
        },
        _=>unreachable!(),
    }
    Ok(())
}
