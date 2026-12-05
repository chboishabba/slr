//! Explicit source-report owner schema extension. No campaign migration.
use sensiblaw_pg_source_store::{install_native_source_candidate_delta,load_database_config};
fn main()->Result<(),Box<dyn std::error::Error>>{
    if std::env::args().skip(1).collect::<Vec<_>>()!=vec!["--commit".to_owned()]{
        return Err("usage: install_native_source_candidate_delta --commit".into());
    }
    install_native_source_candidate_delta(&load_database_config(None)?)?;
    println!("candidate source incidence schema installed; no campaign checkpoint migrated");
    Ok(())
}
