//! Opt-in read-only differential acceptance on a stable isolated original
//! provider-workset fixture. This compares the new single-statement union
//! against the existing individual owner selectors, not synthetic payments.
//! Include distinct formal-only and enrichment-only operations in the fixture.
use sensiblaw_pg_source_store::{
    load_database_config, DatabaseConfig, NativeProviderWorksetSession,
    inspect_deferred_provider_worksets, next_indexed_affected_numeric_operation,
    next_indexed_registered_catchup_operation, next_indexed_affected_recurrent_operation,
};
use std::collections::BTreeSet;

type Selector=fn(&DatabaseConfig,&str,&str,&str)->Result<Option<String>,String>;

fn collect(db:&DatabaseConfig,c:&str,g:&str,select:Selector)->BTreeSet<String>{
    let mut result=BTreeSet::new();
    let mut after=String::new();
    while let Some(op)=select(db,c,g,&after).unwrap(){
        assert!(op>after,"selector must advance in C-collation order");
        assert!(result.insert(op.clone()),"duplicate operation");
        assert!(result.len()<=32,"use a bounded isolated original fixture");
        after=op;
    }
    result
}

fn reference(db:&DatabaseConfig,c:&str,g:&str)->(BTreeSet<String>,BTreeSet<String>,BTreeSet<String>){
    let numeric=collect(db,c,g,next_indexed_affected_numeric_operation);
    let formal=collect(db,c,g,next_indexed_registered_catchup_operation);
    let rows=inspect_deferred_provider_worksets(db,c,g).unwrap();
    let rows=rows["worksets"].as_array().unwrap();
    assert!(rows.len()<=32,"use a bounded isolated original fixture");
    let mut enrichment=BTreeSet::new();
    for row in rows{
        let op=row["operation_ref"].as_str().unwrap();
        let mut session=NativeProviderWorksetSession::open(db,c,g,op,&row["binding"]).unwrap();
        let seed=session.exact_seed_search_keys().unwrap();
        // Candidate superset intentionally uses the original seed, not a
        // fabricated live focus. The actual enrichment owner rechecks focus.
        if !session.unpublished_focused_searches(&seed,1).unwrap().is_empty(){
            enrichment.insert(op.to_owned());
        }
    }
    (numeric,formal,enrichment)
}

#[test]
#[ignore = "requires stable isolated original PG worksets including formal-only and enrichment-only candidates"]
fn same_snapshot_recurrent_projection_matches_existing_owner_union(){
    let env=|k:&str|std::env::var(k).unwrap_or_else(|_|panic!("missing {k}"));
    assert_eq!(env("SLR_TEST_ISOLATED_PG"),"1");
    let c=env("SLR_TEST_CONSUMER_REF");
    let g=env("SLR_TEST_CAMPAIGN_REF");
    let db=load_database_config(None).unwrap();
    let before=reference(&db,&c,&g);
    let actual=collect(&db,&c,&g,next_indexed_affected_recurrent_operation);
    let after=reference(&db,&c,&g);
    assert_eq!(before,after,"fixture changed during independent owner replay");
    let (numeric,formal,enrichment)=before;
    assert!(formal.iter().any(|op|!numeric.contains(op)&&!enrichment.contains(op)),
        "fixture lacks a formal-only nomination candidate");
    assert!(enrichment.iter().any(|op|!numeric.contains(op)&&!formal.contains(op)),
        "fixture lacks an enrichment-only candidate");
    let expected=numeric.union(&formal).cloned().collect::<BTreeSet<_>>();
    let expected=expected.union(&enrichment).cloned().collect::<BTreeSet<_>>();
    assert_eq!(actual,expected);
}
