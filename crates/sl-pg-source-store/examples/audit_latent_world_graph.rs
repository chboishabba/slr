//! G0: read actual PG catalog and plan the existing graph reader. No DDL or data writes.
use sensiblaw_pg_source_store::{audit_latent_world_graph,load_database_config};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let seeds:Vec<String>=std::env::args().skip(1).collect();
    if seeds.is_empty(){return Err("usage: audit_latent_world_graph ORIGINAL_NODE_REF [...]".into());}
    let config=load_database_config(None)?;
    let report=audit_latent_world_graph(&config,&seeds,None)?;
    println!("{}",serde_json::to_string_pretty(&report)?);
    if report["missing_required_neighbour_tables"].as_array().is_some_and(|a|!a.is_empty()){
        return Err("original graph owner tables missing; G0 held".into());
    }
    Ok(())
}
