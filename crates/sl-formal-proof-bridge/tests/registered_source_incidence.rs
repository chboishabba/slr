//! Read-only comparator against the original formal owner, using explicit
//! operator-provided live coordinates. No fixture writes or proof payment.
use postgres::{Client,NoTls,IsolationLevel};
use sensiblaw_formal_proof_bridge::load_open_source_demands_tx;
use std::collections::BTreeSet;

#[test]
#[ignore = "requires original PostgreSQL formal demand inventory and two distinct source revisions"]
fn direct_source_incidence_matches_independent_single_revision_union() {
    let env=|name:&str| std::env::var(name).unwrap_or_else(|_|panic!("missing {name}"));
    let consumer=env("SLR_TEST_CONSUMER_REF");
    let old=env("SLR_TEST_BEFORE_REVISION_REF");
    let new=env("SLR_TEST_AFTER_REVISION_REF");
    assert_ne!(old,new);
    let mut db=Client::connect(&env("DATABASE_URL"),NoTls).unwrap();
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true).start().unwrap();
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").unwrap();
    let mut reference=BTreeSet::new();
    for revision in [&old,&new]{
        let rows=tx.query("SELECT d.demand_ref FROM formal_bridge.demand d
            JOIN legal_controversy.proof_obligation o USING(obligation_ref)
            WHERE d.consumer_ref=$1 AND d.source_revision_refs @> ARRAY[$2::text]
            AND o.is_open",&[&consumer,revision]).unwrap();
        reference.extend(rows.into_iter().map(|r|r.get::<_,String>(0)));
    }
    assert!(!reference.is_empty(),"acceptance needs a nonvacuous original inventory");
    let selected=load_open_source_demands_tx(&mut tx,&consumer,&[old.clone(),new.clone(),old.clone()]).unwrap();
    let actual=selected.iter().map(|d|d.demand_ref.clone()).collect::<BTreeSet<_>>();
    assert_eq!(selected.len(),actual.len());
    assert_eq!(actual,reference);
    assert!(selected.iter().all(|d|d.consumer_ref==consumer &&
        (d.source_revision_refs.contains(&old)||d.source_revision_refs.contains(&new))));
    assert!(load_open_source_demands_tx(&mut tx,&consumer,&[]).unwrap().is_empty());
    tx.rollback().unwrap();
}
