//! Opt-in local test against an isolated exact successor fixture.
//! Requires current accepted selection, original candidate-only planner
//! H3 completion, and ready H6 work for a singleton query scope.
use sensiblaw_pg_source_store::{ScopedSourceSelection,load_database_config,advance_scoped_source_selection_numeric};

#[test]
#[ignore = "requires isolated live PostgreSQL fixture and original completed H3 receipt"]
fn registered_successor_h6_executes_without_promoting_authority(){
    let env=|key:&str|std::env::var(key).unwrap_or_else(|_|panic!("missing {key}"));
    assert_eq!(env("SLR_TEST_ISOLATED_PG"),"1");
    let db=load_database_config(None).unwrap();
    let request:ScopedSourceSelection=serde_json::from_str(&env("SLR_TEST_SELECTION_REQUEST_JSON")).unwrap();
    let demand:i64=env("SLR_TEST_NUMERIC_DEMAND_ID").parse().unwrap();
    let first=advance_scoped_source_selection_numeric(&db,&request,demand).unwrap();
    let step=&first["step"];
    assert_eq!(step["h6_processed"],true,"nonvacuous fixture must actually advance H6: {first}");
    assert_eq!(step["candidate_only"],true);
    assert_eq!(step["typed_coverage_paid"],false);
    assert_eq!(step["formal_payment_paid"],false);
    assert_eq!(first["semantic_admission_paid"],false);
    let replay=advance_scoped_source_selection_numeric(&db,&request,demand).unwrap();
    assert_eq!(replay["step"]["status"],"no_ready_h6_work");
    assert_eq!(replay["step"]["h6_processed"],false);
    let mut foreign=request.clone();foreign.query_ref.push_str(":foreign");
    assert!(advance_scoped_source_selection_numeric(&db,&foreign,demand).is_err());
}
