//! Explicit empty source-publication scope. Does not migrate legacy state.
use sensiblaw_pg_source_store::{load_database_config,initialize_native_candidate_campaign,inspect_native_candidate_campaign};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let a=std::env::args().skip(1).collect::<Vec<_>>();
    let db=load_database_config(None)?;
    let v=match a.as_slice(){
        [op,c,g,p,flag] if op=="init"&&flag=="--commit"=>initialize_native_candidate_campaign(&db,c,g,p)?,
        [op,c,g] if op=="inspect"=>inspect_native_candidate_campaign(&db,c,g)?,
        _=>return Err("usage: native_candidate_campaign init CONSUMER CAMPAIGN GENESIS_REF --commit | inspect CONSUMER CAMPAIGN".into()),
    };
    println!("{}",serde_json::to_string(&v)?);Ok(())
}
