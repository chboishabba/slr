//! Opt-in read-only test against the independently issued referee fixture.
//! Run using a restricted consumer role, never a superuser/referee writer.
use postgres::{Client,NoTls,IsolationLevel};
use sensiblaw_formal_proof_bridge::{discover_authenticated_formal_evidence_tx,load_open_demand_tx};

#[test]
#[ignore = "requires original independent verified referee receipt and live registered formal demand"]
fn discover_original_referee_binding_without_caller_locator(){
    let env=|k:&str|std::env::var(k).unwrap_or_else(|_|panic!("missing {k}"));
    let mut db=Client::connect(&env("DATABASE_URL"),NoTls).unwrap();
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::Serializable).read_only(true).start().unwrap();
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").unwrap();
    let id=env("SLR_TEST_FORMAL_DEMAND_REF");
    let d=load_open_demand_tx(&mut tx,&id).unwrap();
    let (e,locator)=discover_authenticated_formal_evidence_tx(&mut tx,&id).unwrap().expect("nonvacuous verified fixture");
    assert_eq!(e.demand_ref,d.demand_ref);
    assert_eq!(e.obligation_ref,d.obligation_ref);
    assert_eq!(e.statement_digest,d.statement_digest);
    assert_eq!(e.evidence_ref,env("SLR_TEST_EXPECTED_EVIDENCE_REF"));
    assert_eq!(locator.sha,env("SLR_TEST_EXPECTED_REFEREE_SHA"));
    assert!(e.establishes_formal_premise);
    assert!(!e.claim_truth_promoted);
    assert!(!e.creates_legal_authority);
    tx.rollback().unwrap();
}
