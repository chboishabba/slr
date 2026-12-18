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


/// Original protected modern row, no manufactured referee flags. Exercises
/// bridge route parity in a disposable rollback transaction, not the higher
/// domain's publication/authority or real kernel verification.
#[test]
#[ignore = "requires genuine independently issued modern JMD receipt and restricted bridge write role"]
fn selected_modern_application_never_reopens_through_legacy_route(){
    use sensiblaw_formal_proof_bridge::{
        discover_authenticated_formal_evidence_selected_tx_with_receipt,
        persist_selected_jmd_application_tx,persist_authenticated_formal_evidence_tx,
        reopen_selected_jmd_application_tx_with_receipt,reopen_authenticated_formal_evidence_tx_with_receipt,
    };
    let env=|k:&str|std::env::var(k).unwrap_or_else(|_|panic!("missing {k}"));
    let mut db=Client::connect(&env("DATABASE_URL"),NoTls).unwrap();
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::Serializable).start().unwrap();
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").unwrap();
    let demand=env("SLR_TEST_JMD_DEMAND_REF");
    let checked=env("SLR_TEST_JMD_CHECKED_SHA256");
    let candidate=env("SLR_TEST_JMD_CANDIDATE_SHA256");
    let work=env("SLR_TEST_JMD_WORK_REF");
    let readset=env("SLR_TEST_JMD_PREPARATION_SHA256");
    let selector=(checked.as_str(),candidate.as_str(),work.as_str(),readset.as_str());
    assert!(discover_authenticated_formal_evidence_tx(&mut tx,&demand).unwrap().is_none());
    let (evidence,locator,original)=discover_authenticated_formal_evidence_selected_tx_with_receipt(
        &mut tx,&demand,Some(selector),false).unwrap().expect("genuine selected modern receipt");
    assert_eq!(evidence.evidence_ref,env("SLR_TEST_JMD_EVIDENCE_REF"));
    assert!(persist_authenticated_formal_evidence_tx(&mut tx,&evidence,&locator).is_err());
    let paid=persist_selected_jmd_application_tx(&mut tx,&evidence,&locator,selector).unwrap();
    assert!(reopen_authenticated_formal_evidence_tx_with_receipt(&mut tx,&evidence.evidence_ref,&locator).is_err());
    let (readback,raw)=reopen_selected_jmd_application_tx_with_receipt(&mut tx,&evidence.evidence_ref,&locator,selector).unwrap();
    assert_eq!(paid,readback);
    assert_eq!(original,raw);
    let wrong=if readset=="a".repeat(64){"b".repeat(64)}else{"a".repeat(64)};
    assert!(reopen_selected_jmd_application_tx_with_receipt(&mut tx,&evidence.evidence_ref,&locator,
        (checked.as_str(),candidate.as_str(),work.as_str(),wrong.as_str())).is_err());
    tx.rollback().unwrap();
}
