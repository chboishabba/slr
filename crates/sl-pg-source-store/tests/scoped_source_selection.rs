//! Opt-in isolated PostgreSQL acceptance with two already persisted revisions
//! of the same generic source/provider. Creates test review/selection history;
//! do not execute against a production database.
use sensiblaw_pg_source_store::{
    ScopedSourceSelection,install_scoped_source_selection_schema,prepare_scoped_source_selection,
    commit_scoped_source_selection,inspect_scoped_source_selection,apply_persisted_review_command,
    load_database_config,load_generic_text_source,
};
use sensiblaw_core::review_workstation::{ReviewAction,ReviewCommand};

#[test]
#[ignore = "requires isolated PG fixture, two original generic revisions and a fresh test scope"]
fn reviewed_selection_cas_replay_and_scope_isolation(){
    let env=|key:&str|std::env::var(key).unwrap_or_else(|_|panic!("missing {key}"));
    assert_eq!(env("SLR_TEST_ISOLATED_PG"),"1");
    let db=load_database_config(None).unwrap();
    let old=env("SLR_TEST_BEFORE_REVISION_REF");let new=env("SLR_TEST_AFTER_REVISION_REF");
    assert_ne!(old,new);
    let (a,_)=load_generic_text_source(&db,&old).unwrap();
    let (b,_)=load_generic_text_source(&db,&new).unwrap();
    assert_eq!(a.source_ref,b.source_ref);assert_eq!(a.provider_ref,b.provider_ref);
    let scope=env("SLR_TEST_SELECTION_SCOPE");
    assert!(!scope.trim().is_empty());
    let initial=ScopedSourceSelection{source_ref:a.source_ref,provider_ref:a.provider_ref,
        consumer_ref:format!("test:selection:{scope}"),query_ref:format!("test:query:{scope}"),
        policy_ref:"".into(),expected_transition_ref:None,next_revision_ref:old.clone()};
    install_scoped_source_selection_schema(&db).unwrap();
    assert!(inspect_scoped_source_selection(&db,&initial).unwrap()["head"].is_null());
    let approve=|request:&ScopedSourceSelection,tag:&str|{
        let item=prepare_scoped_source_selection(&db,request).unwrap();
        let cmd=ReviewCommand{command_ref:format!("test:selection:{scope}:{tag}"),
            review_item_ref:item.review_item_ref,reviewer_ref:"test:operator".into(),
            action:ReviewAction::Accept,qualification_ref:None,evidence_request_ref:None};
        apply_persisted_review_command(&db,&cmd).unwrap();
        cmd.command_ref
    };
    assert!(commit_scoped_source_selection(&db,&initial,"foreign:receipt").is_err());
    let first_command=approve(&initial,"first");
    let first=commit_scoped_source_selection(&db,&initial,&first_command).unwrap();
    let first_ref=first["receipt"]["transition_ref"].as_str().unwrap().to_owned();
    assert_eq!(first["receipt"]["sequence"],1);
    let mut next=initial.clone();next.expected_transition_ref=Some(first_ref.clone());
    next.next_revision_ref=new.clone();
    let next_command=approve(&next,"second");
    let second=commit_scoped_source_selection(&db,&next,&next_command).unwrap();
    assert_eq!(second["receipt"]["before_revision_ref"],old);
    assert_eq!(second["receipt"]["after_revision_ref"],new);
    assert_eq!(second["receipt"]["sequence"],2);
    let replay=commit_scoped_source_selection(&db,&initial,&first_command).unwrap();
    assert_eq!(replay["historical_replay"],true);
    assert_eq!(replay["selection_is_current_head"],false);
    assert_eq!(replay["receipt"],first["receipt"]);
    assert!(commit_scoped_source_selection(&db,&initial,&next_command).is_err());
    assert!(prepare_scoped_source_selection(&db,&initial).is_err());
    let mut foreign=next.clone();foreign.query_ref.push_str(":foreign");
    assert!(inspect_scoped_source_selection(&db,&foreign).unwrap()["head"].is_null());
    assert!(commit_scoped_source_selection(&db,&foreign,&next_command).is_err());
    assert_eq!(inspect_scoped_source_selection(&db,&next).unwrap()["head"],second["receipt"]);
    assert!(load_generic_text_source(&db,&old).is_ok());
}
