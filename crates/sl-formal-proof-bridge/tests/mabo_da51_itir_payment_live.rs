use sensiblaw_formal_proof_bridge::{
    discover_retained_proof, persist_authenticated_formal_evidence, reopen_authenticated_formal_evidence,
    FormalEvidenceReceiptInput, FormalProofBridgeError, RefereeReceiptLocator,
};

fn env_ref(name: &str) -> String {
    std::env::var(name)
        .unwrap_or_else(|_| panic!("{name} must identify the already-produced Mabo/DA51/ITIR coordinate"))
}

fn optional_env_ref(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .filter(|value| !value.trim().is_empty() && value != "-")
}

fn dependency_refs() -> Vec<String> {
    std::env::var("ITIR_MABO_FORMAL_DEPENDENCY_REFS")
        .ok()
        .map(|value| {
            value
                .split(',')
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

#[test]
#[ignore = "requires the reviewed Mabo SLR demand plus independently kernel-certified DA51/ITIR evidence"]
fn live_mabo_da51_itir_evidence_pays_only_the_exact_formal_premise() {
    let database_url = env_ref("DATABASE_URL");
    let evidence = FormalEvidenceReceiptInput {
        evidence_ref: env_ref("ITIR_MABO_FORMAL_EVIDENCE_REF"),
        demand_ref: env_ref("ITIR_MABO_FORMAL_DEMAND_REF"),
        obligation_ref: env_ref("ITIR_MABO_FORMAL_OBLIGATION_REF"),
        da51_address: optional_env_ref("ITIR_MABO_DA51_ADDRESS"),
        producer: env_ref("ITIR_MABO_FORMAL_PRODUCER"),
        artifact_ref: env_ref("ITIR_MABO_FORMAL_ARTIFACT_REF"),
        artifact_digest: env_ref("ITIR_MABO_FORMAL_ARTIFACT_DIGEST"),
        statement_digest: env_ref("ITIR_MABO_FORMAL_STATEMENT_DIGEST"),
        checker: env_ref("ITIR_MABO_FORMAL_CHECKER"),
        checker_revision: env_ref("ITIR_MABO_FORMAL_CHECKER_REVISION"),
        source_revision: env_ref("ITIR_MABO_FORMAL_SOURCE_REVISION"),
        result_kind: env_ref("ITIR_MABO_FORMAL_RESULT_KIND"),
        certification_state: env_ref("ITIR_MABO_FORMAL_CERTIFICATION_STATE"),
        dependencies: dependency_refs(),
        establishes_formal_premise: true,
        creates_legal_authority: false,
        applicability_promoted: false,
        claim_truth_promoted: false,
    };

    let locator = RefereeReceiptLocator {
        repo: env_ref("ITIR_MABO_REFEREE_REPO"),
        sha: env_ref("ITIR_MABO_REFEREE_SHA"),
        path: env_ref("ITIR_MABO_REFEREE_PATH"),
        canonical_thread_id: env_ref("ITIR_MABO_REFEREE_THREAD"),
    };
    let authenticated = persist_authenticated_formal_evidence(&database_url, &evidence, &locator)
        .expect("exact independently issued SLR premise binding must replay/pay");
    let reopened = reopen_authenticated_formal_evidence(&database_url, &evidence.evidence_ref, &locator)
        .expect("persisted payment must independently reopen its referee receipt");
    assert_eq!(authenticated, reopened);
    let payment = authenticated.payment();

    let mut changed = evidence.clone();
    changed.statement_digest.push_str(":foreign");
    assert_eq!(persist_authenticated_formal_evidence(&database_url, &changed, &locator),
        Err(FormalProofBridgeError::StatementDigestMismatch));
    let mut bad = locator.clone();
    bad.path = "../foreign.lean".into();
    assert_eq!(reopen_authenticated_formal_evidence(&database_url, &evidence.evidence_ref, &bad),
        Err(FormalProofBridgeError::UnauthenticatedRefereeReceipt));

    assert_eq!(payment.demand_ref, evidence.demand_ref);
    assert_eq!(payment.obligation_ref, evidence.obligation_ref);
    assert_eq!(payment.evidence_ref, evidence.evidence_ref);
    assert_eq!(payment.statement_digest, evidence.statement_digest);
    assert!(payment.formal_premise_paid);
    assert!(!payment.creates_legal_authority);
    assert!(!payment.applicability_promoted);
    assert!(!payment.claim_truth_promoted);
}


/// Use real independently issued original rows only. This acceptance test
/// deliberately does not manufacture referee flags or populate fixtures in
/// the authority table. The changed/current demands must already exist.
#[test]
#[ignore = "requires real original evidence and three open reviewed demand coordinates"]
fn live_retained_proof_warm_changed_and_cross_consumer() {
    let url=env_ref("DATABASE_URL");
    let original_evidence=env_ref("ITIR_MABO_FORMAL_EVIDENCE_REF");
    let warm=env_ref("ITIR_MABO_FORMAL_DEMAND_REF");
    let changed=env_ref("SLR_REUSE_CHANGED_DEMAND_REF");
    let cross=env_ref("SLR_REUSE_CROSS_CONSUMER_DEMAND_REF");
    assert_ne!(warm,changed);
    assert_ne!(warm,cross);
    assert_ne!(changed,cross);
    let lookup=|demand:&str| {
        let mut cursor=String::new();
        for _ in 0..64 {
            // Force a small page to exercise the cursor and refusal handling.
            let page=discover_retained_proof(&url,demand,&cursor,4)
                .expect("real read-only catalogue snapshot");
            assert!(page.examined<=4);
            assert_eq!(page.examined,page.refused.len()+page.donors.len());
            if let Some(donor)=page.donors.into_iter()
                .find(|d|d.evidence.evidence_ref==original_evidence) {
                return (page.current_demand,donor);
            }
            let Some(next)=page.next_after else{break};
            assert!(next>cursor);
            cursor=next;
        }
        panic!("known original independently authenticated evidence not discovered within bounded pages");
    };
    let (a,da)=lookup(&warm);
    let (b,db)=lookup(&changed);
    let (c,dc)=lookup(&cross);
    assert_eq!(a,da.original_demand);
    assert!(da.scope_delta.changed_fields.is_empty());
    assert_ne!(a.source_revision_refs,b.source_revision_refs);
    assert!(db.scope_delta.changed_fields.contains(&"source_revision_refs"));
    assert_ne!(a.consumer_ref,c.consumer_ref);
    assert!(dc.scope_delta.changed_fields.contains(&"consumer_ref"));
    assert_eq!(da.evidence,db.evidence);
    assert_eq!(da.evidence,dc.evidence);
    assert_eq!(da.locator,db.locator);
    assert_eq!(da.locator,dc.locator);
    // A historical artifact is not a payment of the changed/cross demand.
    assert!(sensiblaw_formal_proof_bridge::validate_formal_evidence_payment(&b,&db.evidence).is_err());
    assert!(sensiblaw_formal_proof_bridge::validate_formal_evidence_payment(&c,&dc.evidence).is_err());
}
