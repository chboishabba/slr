//! Exact source-local recovery read; no campaign state writes.
use sensiblaw_pg_source_store::{load_database_config,reopen_native_source_candidate_delta};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let a=std::env::args().skip(1).collect::<Vec<_>>();
    if a.len()!=2{return Err("usage: reopen_native_source_candidate_delta CONSUMER DELTA_REF".into());}
    let v=reopen_native_source_candidate_delta(&load_database_config(None)?,&a[0],&a[1])?;
    println!("{}",serde_json::to_string(&v)?);
    Ok(())
}
