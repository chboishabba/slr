use postgres::{Client, GenericClient, NoTls};
use sensiblaw_core::review_workstation::{
    apply_review_command, ReviewAction, ReviewCommand, ReviewEffect, ReviewItem,
    ReviewItemKind, ReviewReceipt, ReviewStatus,
};
use thiserror::Error;

use crate::DatabaseConfig;

#[derive(Debug, Error)]
pub enum ReviewWorkstationStoreError {
    #[error("invalid review workstation object")]
    InvalidDomainObject,
    #[error("persisted review row conflicts with requested coordinates")]
    ExistingRowConflict,
    #[error("postgres error: {0}")]
    Postgres(#[from] postgres::Error),
}

fn kind_db(kind: ReviewItemKind) -> &'static str {
    match kind {
        ReviewItemKind::PnfParse => "pnf_parse",
        ReviewItemKind::Observation => "observation",
        ReviewItemKind::ClaimContestation => "claim_contestation",
        ReviewItemKind::EventAssembly => "event_assembly",
        ReviewItemKind::ChronologyAmbiguity => "chronology_ambiguity",
        ReviewItemKind::AuthorityFollow => "authority_follow",
        ReviewItemKind::ResearchAcquisition => "research_acquisition",
        ReviewItemKind::LegalTreatment => "legal_treatment",
        ReviewItemKind::ScopeHandoff => "scope_handoff",
        ReviewItemKind::SourceCorrespondence => "source_correspondence",
        ReviewItemKind::OntologyDiagnostic => "ontology_diagnostic",
    }
}

fn kind_from_db(value: &str) -> Result<ReviewItemKind, ReviewWorkstationStoreError> {
    match value {
        "pnf_parse" => Ok(ReviewItemKind::PnfParse),
        "observation" => Ok(ReviewItemKind::Observation),
        "claim_contestation" => Ok(ReviewItemKind::ClaimContestation),
        "event_assembly" => Ok(ReviewItemKind::EventAssembly),
        "chronology_ambiguity" => Ok(ReviewItemKind::ChronologyAmbiguity),
        "authority_follow" => Ok(ReviewItemKind::AuthorityFollow),
        "research_acquisition" => Ok(ReviewItemKind::ResearchAcquisition),
        "legal_treatment" => Ok(ReviewItemKind::LegalTreatment),
        "scope_handoff" => Ok(ReviewItemKind::ScopeHandoff),
        "source_correspondence" => Ok(ReviewItemKind::SourceCorrespondence),
        "ontology_diagnostic" => Ok(ReviewItemKind::OntologyDiagnostic),
        _ => Err(ReviewWorkstationStoreError::ExistingRowConflict),
    }
}

fn status_db(status: ReviewStatus) -> &'static str {
    match status {
        ReviewStatus::Pending => "pending",
        ReviewStatus::Accepted => "accepted",
        ReviewStatus::Rejected => "rejected",
        ReviewStatus::Abstained => "abstained",
        ReviewStatus::Qualified => "qualified",
        ReviewStatus::Superseded => "superseded",
        ReviewStatus::NeedsEvidence => "needs_evidence",
    }
}

fn status_from_db(value: &str) -> Result<ReviewStatus, ReviewWorkstationStoreError> {
    match value {
        "pending" => Ok(ReviewStatus::Pending),
        "accepted" => Ok(ReviewStatus::Accepted),
        "rejected" => Ok(ReviewStatus::Rejected),
        "abstained" => Ok(ReviewStatus::Abstained),
        "qualified" => Ok(ReviewStatus::Qualified),
        "superseded" => Ok(ReviewStatus::Superseded),
        "needs_evidence" => Ok(ReviewStatus::NeedsEvidence),
        _ => Err(ReviewWorkstationStoreError::ExistingRowConflict),
    }
}

fn action_db(action: ReviewAction) -> &'static str {
    match action {
        ReviewAction::Accept => "accept",
        ReviewAction::Reject => "reject",
        ReviewAction::Abstain => "abstain",
        ReviewAction::Qualify => "qualify",
        ReviewAction::Supersede => "supersede",
        ReviewAction::RequestEvidence => "request_evidence",
        ReviewAction::OpenSource => "open_source",
        ReviewAction::FollowAuthority => "follow_authority",
    }
}

fn action_from_db(value: &str) -> Result<ReviewAction, ReviewWorkstationStoreError> {
    match value {
        "accept" => Ok(ReviewAction::Accept),
        "reject" => Ok(ReviewAction::Reject),
        "abstain" => Ok(ReviewAction::Abstain),
        "qualify" => Ok(ReviewAction::Qualify),
        "supersede" => Ok(ReviewAction::Supersede),
        "request_evidence" => Ok(ReviewAction::RequestEvidence),
        "open_source" => Ok(ReviewAction::OpenSource),
        "follow_authority" => Ok(ReviewAction::FollowAuthority),
        _ => Err(ReviewWorkstationStoreError::ExistingRowConflict),
    }
}

fn canonicalize_string_set(values: &mut Vec<String>) {
    values.sort_unstable();
    values.dedup();
}

pub(crate) fn canonical_review_item_for_persistence(mut item: ReviewItem) -> ReviewItem {
    canonicalize_string_set(&mut item.provenance_refs);
    canonicalize_string_set(&mut item.source_refs);
    canonicalize_string_set(&mut item.affected_consumer_refs);
    item.available_actions.sort_by_key(|action| action_db(*action));
    item.available_actions.dedup();
    item
}

#[cfg(test)]
mod persistence_canonicalization_tests {
    use super::*;

    #[test]
    fn canonicalizes_set_valued_review_item_refs_before_round_trip_comparison() {
        let item = ReviewItem {
            review_item_ref: "review-item:1".into(),
            semantic_ref: "proposal:1".into(),
            item_kind: ReviewItemKind::EventAssembly,
            reason: "review fixture".into(),
            provenance_refs: vec!["signal:z".into(), "signal:a".into()],
            source_refs: vec!["statement:z".into(), "statement:a".into()],
            current_status: ReviewStatus::Pending,
            available_actions: vec![ReviewAction::Reject, ReviewAction::Accept],
            affected_consumer_refs: vec!["matter:z".into(), "matter:a".into()],
            candidate_only: true,
            creates_semantic_authority: false,
            applicability_promoted: false,
            claim_truth_promoted: false,
        };

        let canonical = canonical_review_item_for_persistence(item);

        assert_eq!(canonical.provenance_refs, ["signal:a", "signal:z"]);
        assert_eq!(canonical.source_refs, ["statement:a", "statement:z"]);
        assert_eq!(canonical.affected_consumer_refs, ["matter:a", "matter:z"]);
        assert_eq!(canonical.available_actions, [ReviewAction::Accept, ReviewAction::Reject]);
    }
}

pub fn install_review_workstation_schema(
    config: &DatabaseConfig,
) -> Result<(), ReviewWorkstationStoreError> {
    let mut client = Client::connect(config.database_url(), NoTls)?;
    install_review_workstation_on_client(&mut client)
}

pub(crate) fn install_review_workstation_on_client(
    client:&mut impl GenericClient,
)->Result<(),ReviewWorkstationStoreError>{
    client.batch_execute(
        r#"
        CREATE SCHEMA IF NOT EXISTS semantic;

        CREATE TABLE IF NOT EXISTS semantic.review_item (
          review_item_ref TEXT PRIMARY KEY,
          semantic_ref TEXT NOT NULL,
          item_kind_ref TEXT NOT NULL,
          reason TEXT NOT NULL,
          current_status_ref TEXT NOT NULL,
          candidate_only BOOLEAN NOT NULL CHECK (candidate_only),
          creates_semantic_authority BOOLEAN NOT NULL CHECK (NOT creates_semantic_authority),
          applicability_promoted BOOLEAN NOT NULL CHECK (NOT applicability_promoted),
          claim_truth_promoted BOOLEAN NOT NULL CHECK (NOT claim_truth_promoted)
        );

        CREATE TABLE IF NOT EXISTS semantic.review_item_provenance (
          review_item_ref TEXT NOT NULL REFERENCES semantic.review_item(review_item_ref),
          provenance_ref TEXT NOT NULL,
          PRIMARY KEY (review_item_ref, provenance_ref)
        );
        CREATE TABLE IF NOT EXISTS semantic.review_item_source (
          review_item_ref TEXT NOT NULL REFERENCES semantic.review_item(review_item_ref),
          source_ref TEXT NOT NULL,
          PRIMARY KEY (review_item_ref, source_ref)
        );
        CREATE TABLE IF NOT EXISTS semantic.review_item_action (
          review_item_ref TEXT NOT NULL REFERENCES semantic.review_item(review_item_ref),
          action_ref TEXT NOT NULL,
          PRIMARY KEY (review_item_ref, action_ref)
        );
        CREATE TABLE IF NOT EXISTS semantic.review_item_consumer (
          review_item_ref TEXT NOT NULL REFERENCES semantic.review_item(review_item_ref),
          consumer_ref TEXT NOT NULL,
          PRIMARY KEY (review_item_ref, consumer_ref)
        );

        CREATE TABLE IF NOT EXISTS semantic.review_receipt (
          command_ref TEXT PRIMARY KEY,
          review_item_ref TEXT NOT NULL REFERENCES semantic.review_item(review_item_ref),
          semantic_ref TEXT NOT NULL,
          reviewer_ref TEXT NOT NULL,
          action_ref TEXT NOT NULL,
          effect_ref TEXT NOT NULL,
          effect_value_ref TEXT NULL,
          candidate_only BOOLEAN NOT NULL CHECK (candidate_only),
          creates_semantic_authority BOOLEAN NOT NULL CHECK (NOT creates_semantic_authority),
          applicability_promoted BOOLEAN NOT NULL CHECK (NOT applicability_promoted),
          claim_truth_promoted BOOLEAN NOT NULL CHECK (NOT claim_truth_promoted)
        );
        -- Historical receipts retain NULL, never fabricated predecessors.
        ALTER TABLE semantic.review_receipt ADD COLUMN IF NOT EXISTS previous_status_ref TEXT;
        ALTER TABLE semantic.review_receipt ADD COLUMN IF NOT EXISTS successor_status_ref TEXT;
        ALTER TABLE semantic.review_receipt ADD COLUMN IF NOT EXISTS qualification_ref TEXT;
        "#,
    )?;
    Ok(())
}

pub(crate) fn same_review_projection_shape(expected: &ReviewItem, loaded: &ReviewItem) -> bool {
    expected.review_item_ref == loaded.review_item_ref
        && expected.semantic_ref == loaded.semantic_ref
        && expected.item_kind == loaded.item_kind
        && expected.reason == loaded.reason
        && expected.provenance_refs == loaded.provenance_refs
        && expected.source_refs == loaded.source_refs
        && expected.available_actions == loaded.available_actions
        && expected.affected_consumer_refs == loaded.affected_consumer_refs
        && expected.candidate_only == loaded.candidate_only
        && expected.creates_semantic_authority == loaded.creates_semantic_authority
        && expected.applicability_promoted == loaded.applicability_promoted
        && expected.claim_truth_promoted == loaded.claim_truth_promoted
}

pub(crate) fn persist_review_projection_item_with_client(
    client: &mut Client,
    item: &ReviewItem,
) -> Result<ReviewItem, ReviewWorkstationStoreError> {
    let item = canonical_review_item_for_persistence(item.clone());
    item.validate()
        .map_err(|_| ReviewWorkstationStoreError::InvalidDomainObject)?;
    let mut tx = client.transaction()?;
    tx.execute(
        r#"
        INSERT INTO semantic.review_item
          (review_item_ref, semantic_ref, item_kind_ref, reason, current_status_ref,
           candidate_only, creates_semantic_authority, applicability_promoted, claim_truth_promoted)
        VALUES ($1,$2,$3,$4,$5,true,false,false,false)
        ON CONFLICT (review_item_ref) DO NOTHING
        "#,
        &[
            &item.review_item_ref,
            &item.semantic_ref,
            &kind_db(item.item_kind),
            &item.reason,
            &status_db(item.current_status),
        ],
    )?;
    persist_refs(
        &mut tx,
        "semantic.review_item_provenance",
        "provenance_ref",
        &item.review_item_ref,
        &item.provenance_refs,
    )?;
    persist_refs(
        &mut tx,
        "semantic.review_item_source",
        "source_ref",
        &item.review_item_ref,
        &item.source_refs,
    )?;
    let action_refs = item
        .available_actions
        .iter()
        .map(|action| action_db(*action).to_owned())
        .collect::<Vec<_>>();
    persist_refs(
        &mut tx,
        "semantic.review_item_action",
        "action_ref",
        &item.review_item_ref,
        &action_refs,
    )?;
    persist_refs(
        &mut tx,
        "semantic.review_item_consumer",
        "consumer_ref",
        &item.review_item_ref,
        &item.affected_consumer_refs,
    )?;
    tx.commit()?;

    let loaded = load_review_item_with_client(client, &item.review_item_ref)?
        .ok_or(ReviewWorkstationStoreError::ExistingRowConflict)?;
    if !same_review_projection_shape(&item, &loaded) {
        return Err(ReviewWorkstationStoreError::ExistingRowConflict);
    }
    Ok(loaded)
}

/// Existing S29 writer reused by source-bound dependent sidecars inside the
/// *same* caller-owned transaction. Validation and immutable review coordinates
/// remain owned here; sidecars never reimplement the review schema.
pub(crate) fn persist_review_projection_on_tx(
    tx: &mut impl GenericClient,
    item: &ReviewItem,
) -> Result<ReviewItem, ReviewWorkstationStoreError> {
    let item = canonical_review_item_for_persistence(item.clone());
    item.validate().map_err(|_| ReviewWorkstationStoreError::InvalidDomainObject)?;
    tx.execute(
        r#"INSERT INTO semantic.review_item
            (review_item_ref, semantic_ref, item_kind_ref, reason, current_status_ref,
             candidate_only, creates_semantic_authority, applicability_promoted, claim_truth_promoted)
           VALUES ($1,$2,$3,$4,$5,TRUE,FALSE,FALSE,FALSE)
           ON CONFLICT (review_item_ref) DO NOTHING"#,
        &[&item.review_item_ref, &item.semantic_ref, &kind_db(item.item_kind),
          &item.reason, &status_db(item.current_status)],
    )?;
    persist_refs(tx,"semantic.review_item_provenance","provenance_ref",
                 &item.review_item_ref,&item.provenance_refs)?;
    persist_refs(tx,"semantic.review_item_source","source_ref",
                 &item.review_item_ref,&item.source_refs)?;
    let action_refs=item.available_actions.iter()
        .map(|action|action_db(*action).to_owned()).collect::<Vec<_>>();
    persist_refs(tx,"semantic.review_item_action","action_ref",
                 &item.review_item_ref,&action_refs)?;
    persist_refs(tx,"semantic.review_item_consumer","consumer_ref",
                 &item.review_item_ref,&item.affected_consumer_refs)?;
    let stored=load_review_item_with_client(tx,&item.review_item_ref)?
        .ok_or(ReviewWorkstationStoreError::ExistingRowConflict)?;
    if !same_review_projection_shape(&item,&stored) {
        return Err(ReviewWorkstationStoreError::ExistingRowConflict);
    }
    Ok(stored)
}

/// Bulk counterpart of the existing projection writer. Keep the same
/// canonical review shape and preserve any independently changed status.
/// All checks occur before the caller commits its proposal/checkpoint batch.
pub(crate) fn persist_review_projections_batch_on_tx(
    tx:&mut impl GenericClient,items:&[ReviewItem],
)->Result<(),ReviewWorkstationStoreError>{
    use std::collections::{BTreeMap,BTreeSet};
    use serde_json::json;
    let mut expected=BTreeMap::new();
    for item in items{
        let item=canonical_review_item_for_persistence(item.clone());
        item.validate().map_err(|_|ReviewWorkstationStoreError::InvalidDomainObject)?;
        if let Some(old)=expected.insert(item.review_item_ref.clone(),item.clone()){
            if !same_review_projection_shape(&old,&item){return Err(ReviewWorkstationStoreError::ExistingRowConflict);}
        }
    }
    if expected.is_empty(){return Ok(());}
    let refs=expected.keys().cloned().collect::<Vec<_>>();
    let payload=json!(expected.values().map(|i|json!({"id":i.review_item_ref,"semantic":i.semantic_ref,
        "kind":kind_db(i.item_kind),"reason":i.reason,"status":status_db(i.current_status)})).collect::<Vec<_>>());
    tx.execute(r#"INSERT INTO semantic.review_item
        (review_item_ref,semantic_ref,item_kind_ref,reason,current_status_ref,candidate_only,
         creates_semantic_authority,applicability_promoted,claim_truth_promoted)
        SELECT x.id,x.semantic,x.kind,x.reason,x.status,TRUE,FALSE,FALSE,FALSE
        FROM jsonb_to_recordset($1) AS x(id text,semantic text,kind text,reason text,status text)
        ON CONFLICT(review_item_ref) DO NOTHING"#,&[&payload])?;
    // Lock headers before child writes/verification, as review commands do.
    let rows=tx.query("SELECT review_item_ref,semantic_ref,item_kind_ref,reason,current_status_ref,
        candidate_only,creates_semantic_authority,applicability_promoted,claim_truth_promoted
        FROM semantic.review_item WHERE review_item_ref=ANY($1) ORDER BY review_item_ref FOR UPDATE",&[&refs])?;
    if rows.len()!=expected.len(){return Err(ReviewWorkstationStoreError::ExistingRowConflict);}
    for row in rows{
        let id:String=row.get(0);let i=expected.get(&id).ok_or(ReviewWorkstationStoreError::ExistingRowConflict)?;
        status_from_db(&row.get::<_,String>(4))?;
        if row.get::<_,String>(1)!=i.semantic_ref||row.get::<_,String>(2)!=kind_db(i.item_kind)
            ||row.get::<_,String>(3)!=i.reason||!row.get::<_,bool>(5)||row.get::<_,bool>(6)
            ||row.get::<_,bool>(7)||row.get::<_,bool>(8){
            return Err(ReviewWorkstationStoreError::ExistingRowConflict);
        }
    }
    for (table,column,lane) in [
        ("semantic.review_item_provenance","provenance_ref",0),
        ("semantic.review_item_source","source_ref",1),
        ("semantic.review_item_action","action_ref",2),
        ("semantic.review_item_consumer","consumer_ref",3)]{
        let mut wanted=BTreeSet::new();
        for i in expected.values(){
            let values=match lane{0=>i.provenance_refs.clone(),1=>i.source_refs.clone(),
                2=>i.available_actions.iter().map(|a|action_db(*a).to_owned()).collect(),
                _=>i.affected_consumer_refs.clone()};
            wanted.extend(values.into_iter().map(|v|(i.review_item_ref.clone(),v)));
        }
        let (ids,values):(Vec<_>,Vec<_>)=wanted.iter().cloned().unzip();
        tx.execute(&format!("INSERT INTO {table}(review_item_ref,{column})
            SELECT * FROM unnest($1::text[],$2::text[]) ON CONFLICT DO NOTHING"),&[&ids,&values])?;
        let actual=tx.query(&format!("SELECT review_item_ref,{column} FROM {table}
            WHERE review_item_ref=ANY($1)"),&[&refs])?.into_iter()
            .map(|r|(r.get::<_,String>(0),r.get::<_,String>(1))).collect::<BTreeSet<_>>();
        if actual!=wanted{return Err(ReviewWorkstationStoreError::ExistingRowConflict);}
    }
    Ok(())
}

pub fn persist_review_item(
    config: &DatabaseConfig,
    item: &ReviewItem,
) -> Result<ReviewItem, ReviewWorkstationStoreError> {
    let item = canonical_review_item_for_persistence(item.clone());
    item.validate()
        .map_err(|_| ReviewWorkstationStoreError::InvalidDomainObject)?;
    let mut client = Client::connect(config.database_url(), NoTls)?;
    let mut tx = client.transaction()?;
    tx.execute(
        r#"
        INSERT INTO semantic.review_item
          (review_item_ref, semantic_ref, item_kind_ref, reason, current_status_ref,
           candidate_only, creates_semantic_authority, applicability_promoted, claim_truth_promoted)
        VALUES ($1,$2,$3,$4,$5,true,false,false,false)
        ON CONFLICT (review_item_ref) DO NOTHING
        "#,
        &[
            &item.review_item_ref,
            &item.semantic_ref,
            &kind_db(item.item_kind),
            &item.reason,
            &status_db(item.current_status),
        ],
    )?;
    persist_refs(
        &mut tx,
        "semantic.review_item_provenance",
        "provenance_ref",
        &item.review_item_ref,
        &item.provenance_refs,
    )?;
    persist_refs(
        &mut tx,
        "semantic.review_item_source",
        "source_ref",
        &item.review_item_ref,
        &item.source_refs,
    )?;
    let action_refs = item
        .available_actions
        .iter()
        .map(|action| action_db(*action).to_owned())
        .collect::<Vec<_>>();
    persist_refs(
        &mut tx,
        "semantic.review_item_action",
        "action_ref",
        &item.review_item_ref,
        &action_refs,
    )?;
    persist_refs(
        &mut tx,
        "semantic.review_item_consumer",
        "consumer_ref",
        &item.review_item_ref,
        &item.affected_consumer_refs,
    )?;
    tx.commit()?;
    let loaded = load_review_item_with_client(&mut client, &item.review_item_ref)?
        .ok_or(ReviewWorkstationStoreError::ExistingRowConflict)?;
    if loaded != item {
        return Err(ReviewWorkstationStoreError::ExistingRowConflict);
    }
    Ok(loaded)
}

pub fn persist_review_receipt(
    config: &DatabaseConfig,
    receipt: &ReviewReceipt,
) -> Result<(), ReviewWorkstationStoreError> {
    validate_review_receipt(receipt)?;
    install_review_workstation_schema(config)?;
    let mut client = Client::connect(config.database_url(), NoTls)?;
    let mut tx = client.transaction()?;
    persist_review_receipt_with_client(&mut tx, receipt)?;
    tx.commit()?;
    Ok(())
}

pub fn apply_persisted_review_command(
    config: &DatabaseConfig,
    command: &ReviewCommand,
) -> Result<(ReviewReceipt, ReviewItem), ReviewWorkstationStoreError> {
    command
        .validate()
        .map_err(|_| ReviewWorkstationStoreError::InvalidDomainObject)?;
    install_review_workstation_schema(config)?;

    let mut client = Client::connect(config.database_url(), NoTls)?;
    let mut tx = client.transaction()?;

    let locked = tx.query_opt(
        "SELECT review_item_ref FROM semantic.review_item WHERE review_item_ref=$1 FOR UPDATE",
        &[&command.review_item_ref],
    )?;
    if locked.is_none() {
        return Err(ReviewWorkstationStoreError::ExistingRowConflict);
    }

    let mut item = load_review_item_with_client(&mut tx, &command.review_item_ref)?
        .ok_or(ReviewWorkstationStoreError::ExistingRowConflict)?;
    // Reconstruct an exact new-format historical receipt against its own
    // predecessor, never apply it against today's state. Legacy receipts
    // without a predecessor cannot establish an exact command replay.
    if let Some(row)=tx.query_opt("SELECT previous_status_ref,qualification_ref
        FROM semantic.review_receipt WHERE command_ref=$1",&[&command.command_ref])?{
        let prior:Option<String>=row.get(0);
        let qualification:Option<String>=row.get(1);
        if command.action==ReviewAction::Qualify && qualification!=command.qualification_ref{
            return Err(ReviewWorkstationStoreError::ExistingRowConflict);
        }
        let mut historical=item.clone();
        historical.current_status=status_from_db(prior.as_deref()
            .ok_or(ReviewWorkstationStoreError::ExistingRowConflict)?)?;
        let receipt=apply_review_command(&mut historical,command)
            .map_err(|_|ReviewWorkstationStoreError::InvalidDomainObject)?;
        persist_review_receipt_with_client(&mut tx,&receipt)?;
        tx.commit()?;
        return Ok((receipt,item));
    }
    let receipt = apply_review_command(&mut item, command)
        .map_err(|_| ReviewWorkstationStoreError::InvalidDomainObject)?;

    persist_review_receipt_with_client(&mut tx, &receipt)?;
    if command.action==ReviewAction::Qualify{
        if tx.execute("UPDATE semantic.review_receipt SET qualification_ref=$2
            WHERE command_ref=$1 AND qualification_ref IS NULL",
            &[&command.command_ref,&command.qualification_ref])?!=1{
            return Err(ReviewWorkstationStoreError::ExistingRowConflict);
        }
    }

    let persisted = load_review_item_with_client(&mut tx, &command.review_item_ref)?
        .ok_or(ReviewWorkstationStoreError::ExistingRowConflict)?;
    if persisted.current_status != item.current_status {
        return Err(ReviewWorkstationStoreError::ExistingRowConflict);
    }

    tx.commit()?;
    Ok((receipt, persisted))
}

fn validate_review_receipt(
    receipt: &ReviewReceipt,
) -> Result<(), ReviewWorkstationStoreError> {
    if !receipt.candidate_only
        || receipt.creates_semantic_authority
        || receipt.applicability_promoted
        || receipt.claim_truth_promoted
        || receipt.command_ref.trim().is_empty()
        || receipt.review_item_ref.trim().is_empty()
        || receipt.semantic_ref.trim().is_empty()
        || receipt.reviewer_ref.trim().is_empty()
    {
        return Err(ReviewWorkstationStoreError::InvalidDomainObject);
    }
    Ok(())
}

fn persist_review_receipt_with_client(
    client: &mut impl GenericClient,
    receipt: &ReviewReceipt,
) -> Result<(), ReviewWorkstationStoreError> {
    validate_review_receipt(receipt)?;
    // Serialize all receipt writers on the original review item.
    let item=client.query_opt("SELECT semantic_ref,current_status_ref FROM semantic.review_item
        WHERE review_item_ref=$1 FOR UPDATE",&[&receipt.review_item_ref])?
        .ok_or(ReviewWorkstationStoreError::ExistingRowConflict)?;
    if item.get::<_,String>(0)!=receipt.semantic_ref{
        return Err(ReviewWorkstationStoreError::ExistingRowConflict);
    }
    let before=status_from_db(&item.get::<_,String>(1))?;
    let (effect_ref,effect_value_ref)=effect_row(&receipt.effect);
    let existing=client.query_opt(
        "SELECT review_item_ref,semantic_ref,reviewer_ref,action_ref,effect_ref,effect_value_ref,
                candidate_only,creates_semantic_authority,applicability_promoted,claim_truth_promoted,
                previous_status_ref,successor_status_ref
         FROM semantic.review_receipt WHERE command_ref=$1",&[&receipt.command_ref])?;
    if let Some(row)=existing{
        if row.get::<_,String>(0)!=receipt.review_item_ref
            ||row.get::<_,String>(1)!=receipt.semantic_ref
            ||row.get::<_,String>(2)!=receipt.reviewer_ref
            ||row.get::<_,String>(3)!=action_db(receipt.action)
            ||row.get::<_,String>(4)!=effect_ref
            ||row.get::<_,Option<String>>(5)!=effect_value_ref
            ||!row.get::<_,bool>(6)||row.get::<_,bool>(7)||row.get::<_,bool>(8)||row.get::<_,bool>(9){
            return Err(ReviewWorkstationStoreError::ExistingRowConflict);
        }
        let prior:Option<String>=row.get(10);let successor:Option<String>=row.get(11);
        match (prior.as_deref(),successor.as_deref()){
            (None,None)=>{}, // historical receipt: no new state or backfill
            (Some(p),Some(n))=>{
                let expected=checked_review_successor(status_from_db(p)?,receipt)?;
                if status_db(expected)!=n{return Err(ReviewWorkstationStoreError::ExistingRowConflict);}
            },
            _=>return Err(ReviewWorkstationStoreError::ExistingRowConflict),
        }
        return Ok(());
    }
    let after=checked_review_successor(before,receipt)?;
    let offered:bool=client.query_one("SELECT EXISTS(SELECT 1 FROM semantic.review_item_action
        WHERE review_item_ref=$1 AND action_ref=$2)",&[&receipt.review_item_ref,&action_db(receipt.action)])?.get(0);
    if !offered{return Err(ReviewWorkstationStoreError::InvalidDomainObject);}
    let inserted=client.execute(
        r#"
        INSERT INTO semantic.review_receipt
          (command_ref, review_item_ref, semantic_ref, reviewer_ref, action_ref,
           effect_ref, effect_value_ref, candidate_only, creates_semantic_authority,
           applicability_promoted, claim_truth_promoted, previous_status_ref, successor_status_ref)
        VALUES ($1,$2,$3,$4,$5,$6,$7,true,false,false,false,$8,$9)
        ON CONFLICT (command_ref) DO NOTHING
        "#,
        &[&receipt.command_ref,&receipt.review_item_ref,&receipt.semantic_ref,&receipt.reviewer_ref,
            &action_db(receipt.action),&effect_ref,&effect_value_ref,&status_db(before),&status_db(after)],
    )?;
    if inserted!=1{return Err(ReviewWorkstationStoreError::ExistingRowConflict);}
    if before!=after{
        let updated=client.execute(
            "UPDATE semantic.review_item SET current_status_ref=$2
             WHERE review_item_ref=$1 AND current_status_ref=$3",
            &[&receipt.review_item_ref,&status_db(after),&status_db(before)])?;
        if updated!=1{return Err(ReviewWorkstationStoreError::ExistingRowConflict);}
    }
    // A new substantive review receipt can alter evidence/qualification
    // even when the workflow status tag stays the same. Navigation and
    // exact historical replay do not enqueue work.
    if !matches!(receipt.action,ReviewAction::OpenSource|ReviewAction::FollowAuthority){
        reopen_registered_review_work(client,&receipt.review_item_ref)?;
    }
    Ok(())
}

/// Reuse the existing numeric consumer queue, not graph adjacency or a
/// guessed source-revision replacement. The native producer registers
/// original_review_item_ref as query_ref and its exact consumer scope.
fn reopen_registered_review_work(
    client:&mut impl GenericClient,item_ref:&str,
)->Result<(),ReviewWorkstationStoreError>{
    let installed:bool=client.query_one("SELECT to_regclass('execution.semantic_pnf_consumer_horizon_work_queue') IS NOT NULL",&[])?.get(0);
    if !installed{return Ok(());} // review may predate numeric registration
    // Lock a bounded exact key set before mutation; over-cap reviews fail
    // atomically rather than acknowledging a partial consumer frontier.
    let rows=client.query("SELECT w.demand_id,w.consumer_ref,w.query_ref,w.policy_ref,w.horizon
        FROM execution.semantic_pnf_consumer_horizon_work_queue w
        JOIN semantic.review_item_consumer c ON c.consumer_ref=w.consumer_ref
          AND c.review_item_ref=w.query_ref
        WHERE c.review_item_ref=$1
        ORDER BY w.demand_id,w.consumer_ref,w.query_ref,w.policy_ref,w.horizon LIMIT 4097
        FOR UPDATE OF w",&[&item_ref])?;
    if rows.len()>4096{return Err(ReviewWorkstationStoreError::InvalidDomainObject);}
    // The row lock preserves the selection; the exact registered key
    // tuple is the unit of work. No new demand or licence is invented.
    let mut keys=Vec::with_capacity(rows.len());
    for row in rows{
        keys.push(serde_json::json!({"demand_id":row.get::<_,i64>(0),
            "consumer_ref":row.get::<_,String>(1),"query_ref":row.get::<_,String>(2),
            "policy_ref":row.get::<_,String>(3),"horizon":row.get::<_,i16>(4)}));
    }
    if !keys.is_empty(){
        client.execute("UPDATE execution.semantic_pnf_consumer_horizon_work_queue w
            SET work_state=1,completed_at=NULL
            FROM jsonb_to_recordset($1::jsonb) AS k(demand_id bigint,consumer_ref text,
                query_ref text,policy_ref text,horizon smallint)
            WHERE (w.demand_id,w.consumer_ref,w.query_ref,w.policy_ref,w.horizon)=
                (k.demand_id,k.consumer_ref,k.query_ref,k.policy_ref,k.horizon)
              AND (w.work_state<>1 OR w.completed_at IS NOT NULL)",
            &[&serde_json::json!(keys)])?;
    }
    Ok(())
}

/// Read one S29 item by its durable reference without enumerating the queue.
pub fn load_review_item(
    config: &DatabaseConfig,
    item_ref: &str,
) -> Result<Option<ReviewItem>, ReviewWorkstationStoreError> {
    let mut client = Client::connect(config.database_url(), NoTls)?;
    load_review_item_with_client(&mut client, item_ref)
}

pub fn load_review_queue(
    config: &DatabaseConfig,
) -> Result<Vec<ReviewItem>, ReviewWorkstationStoreError> {
    let mut client = Client::connect(config.database_url(), NoTls)?;
    let refs = client.query(
        "SELECT review_item_ref FROM semantic.review_item ORDER BY review_item_ref",
        &[],
    )?;
    refs.into_iter()
        .map(|row| {
            let reference: String = row.get(0);
            load_review_item_with_client(&mut client, &reference)?
                .ok_or(ReviewWorkstationStoreError::ExistingRowConflict)
        })
        .collect()
}

/// Read actual S29 review items for a consumer, or explicitly naming
/// the requested source revision. Retain all statuses, including adverse
/// and superseded decisions. A matching consumer alone is not source binding.
pub fn inspect_source_report_review_frontier(config:&DatabaseConfig,revision:&str,consumer:&str)
    ->Result<serde_json::Value,ReviewWorkstationStoreError>{
    let mut db=Client::connect(config.database_url(),NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let result=inspect_source_report_review_frontier_on_tx(&mut tx,revision,consumer)?;
    tx.commit()?;
    Ok(result)
}

pub(crate) fn inspect_source_report_review_frontier_on_tx(tx:&mut postgres::Transaction<'_>,revision:&str,consumer:&str)
    ->Result<serde_json::Value,ReviewWorkstationStoreError>{
    use serde_json::json;
    if revision.trim().is_empty()||consumer.trim().is_empty(){return Err(ReviewWorkstationStoreError::InvalidDomainObject);}
    let exists:bool=tx.query_one("SELECT to_regclass('semantic.review_item') IS NOT NULL",&[])?.get(0);
    let mut rows=Vec::new();
    if exists{
        let ids=tx.query("SELECT i.review_item_ref FROM semantic.review_item i
            WHERE EXISTS(SELECT 1 FROM semantic.review_item_consumer c WHERE c.review_item_ref=i.review_item_ref AND c.consumer_ref=$2)
            OR EXISTS(SELECT 1 FROM semantic.review_item_source s WHERE s.review_item_ref=i.review_item_ref AND s.source_ref=$1)
            ORDER BY i.review_item_ref",&[&revision,&consumer])?;
        for id in ids{
            let id:String=id.get(0);
            let item=load_review_item_with_client(tx,&id)?.ok_or(ReviewWorkstationStoreError::ExistingRowConflict)?;
            item.validate().map_err(|_|ReviewWorkstationStoreError::InvalidDomainObject)?;
            let receipts=tx.query("SELECT command_ref,semantic_ref,reviewer_ref,action_ref,effect_ref,effect_value_ref,
                candidate_only,creates_semantic_authority,applicability_promoted,claim_truth_promoted,
                to_jsonb(rr)->>'previous_status_ref',to_jsonb(rr)->>'successor_status_ref',to_jsonb(rr)->>'qualification_ref'
                FROM semantic.review_receipt rr WHERE review_item_ref=$1 ORDER BY command_ref",&[&id])?;
            let mut history=Vec::new();
            for r in receipts{
                if r.get::<_,String>(1)!=item.semantic_ref||!r.get::<_,bool>(6)||r.get::<_,bool>(7)
                    ||r.get::<_,bool>(8)||r.get::<_,bool>(9){return Err(ReviewWorkstationStoreError::ExistingRowConflict);}
                let action:String=r.get(3);action_from_db(&action)?;
                history.push(json!({"command_ref":r.get::<_,String>(0),"semantic_ref":r.get::<_,String>(1),
                    "reviewer_ref":r.get::<_,String>(2),"action_ref":action,"effect_ref":r.get::<_,String>(4),
                    "effect_value_ref":r.get::<_,Option<String>>(5),
                    "previous_status_ref":r.get::<_,Option<String>>(10),
                    "successor_status_ref":r.get::<_,Option<String>>(11),
                    "qualification_ref":r.get::<_,Option<String>>(12)}));
            }
            rows.push(json!({"review_item_ref":id,"semantic_ref":item.semantic_ref,
                "item_kind":kind_db(item.item_kind),"current_status":status_db(item.current_status),
                "reason":item.reason,"source_refs":item.source_refs,"provenance_refs":item.provenance_refs,
                "affected_consumer_refs":item.affected_consumer_refs,"review_history":history,
                "candidate_only":true,"creates_semantic_authority":false,"claim_truth_promoted":false}));
        }
    }
    Ok(json!({"schema":"slr.source-report-review-frontier.v1","source_revision_ref":revision,
        "consumer_ref":consumer,"review_store_present":exists,"items":rows,
        "scope":"consumer_or_explicit_source_revision_review_items",
        "single_read_only_transaction":true,"formal_protection_inventory_complete":false,
        "semantic_omission_authorized":false,"world_truth_paid":false}))
}

fn persist_refs(
    client: &mut impl GenericClient,
    table: &str,
    value_column: &str,
    item_ref: &str,
    values: &[String],
) -> Result<(), ReviewWorkstationStoreError> {
    let sql = format!(
        "INSERT INTO {table} (review_item_ref, {value_column}) VALUES ($1,$2) ON CONFLICT DO NOTHING"
    );
    for value in values {
        client.execute(&sql, &[&item_ref, value])?;
    }
    Ok(())
}

fn load_refs(
    client: &mut impl GenericClient,
    table: &str,
    value_column: &str,
    item_ref: &str,
) -> Result<Vec<String>, ReviewWorkstationStoreError> {
    let sql = format!(
        "SELECT {value_column} FROM {table} WHERE review_item_ref=$1 ORDER BY {value_column}"
    );
    Ok(client
        .query(&sql, &[&item_ref])?
        .into_iter()
        .map(|row| row.get(0))
        .collect())
}

pub(crate) fn load_review_item_with_client(
    client: &mut impl GenericClient,
    item_ref: &str,
) -> Result<Option<ReviewItem>, ReviewWorkstationStoreError> {
    let row = client.query_opt(
        "SELECT semantic_ref, item_kind_ref, reason, current_status_ref,
                candidate_only, creates_semantic_authority, applicability_promoted, claim_truth_promoted
         FROM semantic.review_item WHERE review_item_ref=$1",
        &[&item_ref],
    )?;
    let Some(row) = row else { return Ok(None); };
    let action_refs = load_refs(
        client,
        "semantic.review_item_action",
        "action_ref",
        item_ref,
    )?;
    Ok(Some(ReviewItem {
        review_item_ref: item_ref.to_owned(),
        semantic_ref: row.get(0),
        item_kind: kind_from_db(row.get::<_, String>(1).as_str())?,
        reason: row.get(2),
        provenance_refs: load_refs(
            client,
            "semantic.review_item_provenance",
            "provenance_ref",
            item_ref,
        )?,
        source_refs: load_refs(
            client,
            "semantic.review_item_source",
            "source_ref",
            item_ref,
        )?,
        current_status: status_from_db(row.get::<_, String>(3).as_str())?,
        available_actions: action_refs
            .iter()
            .map(|value| action_from_db(value))
            .collect::<Result<Vec<_>, _>>()?,
        affected_consumer_refs: load_refs(
            client,
            "semantic.review_item_consumer",
            "consumer_ref",
            item_ref,
        )?,
        candidate_only: row.get(4),
        creates_semantic_authority: row.get(5),
        applicability_promoted: row.get(6),
        claim_truth_promoted: row.get(7),
    }))
}

/// Validate exact predecessor and action/effect pairing.
fn checked_review_successor(before:ReviewStatus,receipt:&ReviewReceipt)
    ->Result<ReviewStatus,ReviewWorkstationStoreError>{
    use ReviewAction as A;
    use ReviewStatus as S;
    let invalid=ReviewWorkstationStoreError::InvalidDomainObject;
    if matches!(before,S::Rejected|S::Superseded)
        &&!matches!(receipt.action,A::OpenSource|A::FollowAuthority){return Err(invalid);}
    match (&receipt.action,&receipt.effect){
        (A::OpenSource,ReviewEffect::SourceOpenRequested)
        |(A::FollowAuthority,ReviewEffect::AuthorityFollowRequested)=>Ok(before),
        (A::RequestEvidence,ReviewEffect::EvidenceRequested{evidence_request_ref})
            if !evidence_request_ref.trim().is_empty()=>Ok(S::NeedsEvidence),
        (a,ReviewEffect::StatusChanged{previous,current}) if *previous==before=>{
            let expected=match a{
                A::Accept=>S::Accepted,A::Reject=>S::Rejected,A::Abstain=>S::Abstained,
                A::Qualify=>S::Qualified,A::Supersede=>S::Superseded,
                _=>return Err(invalid),
            };
            if *current==expected{Ok(expected)}else{Err(invalid)}
        },
        _=>Err(invalid),
    }
}

fn effect_row(effect: &ReviewEffect) -> (&'static str, Option<String>) {
    match effect {
        ReviewEffect::StatusChanged { current, .. } => {
            ("status_changed", Some(status_db(*current).to_owned()))
        }
        ReviewEffect::EvidenceRequested {
            evidence_request_ref,
        } => ("evidence_requested", Some(evidence_request_ref.clone())),
        ReviewEffect::SourceOpenRequested => ("source_open_requested", None),
        ReviewEffect::AuthorityFollowRequested => ("authority_follow_requested", None),
    }
}

fn receipt_status_after_effect(effect: &ReviewEffect) -> Option<&'static str> {
    match effect {
        ReviewEffect::StatusChanged { current, .. } => Some(status_db(*current)),
        ReviewEffect::EvidenceRequested { .. } => Some("needs_evidence"),
        ReviewEffect::SourceOpenRequested | ReviewEffect::AuthorityFollowRequested => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_effects_do_not_persist_review_status_changes() {
        assert_eq!(
            receipt_status_after_effect(&ReviewEffect::SourceOpenRequested),
            None
        );
        assert_eq!(
            receipt_status_after_effect(&ReviewEffect::AuthorityFollowRequested),
            None
        );
        assert_eq!(
            receipt_status_after_effect(&ReviewEffect::EvidenceRequested {
                evidence_request_ref: "request:1".into(),
            }),
            Some("needs_evidence")
        );
    }

    #[test]
    fn item_kind_and_action_storage_tags_round_trip() {
        for kind in [
            ReviewItemKind::PnfParse,
            ReviewItemKind::Observation,
            ReviewItemKind::ClaimContestation,
            ReviewItemKind::EventAssembly,
            ReviewItemKind::ChronologyAmbiguity,
            ReviewItemKind::AuthorityFollow,
            ReviewItemKind::ResearchAcquisition,
            ReviewItemKind::LegalTreatment,
            ReviewItemKind::ScopeHandoff,
            ReviewItemKind::SourceCorrespondence,
            ReviewItemKind::OntologyDiagnostic,
        ] {
            assert_eq!(kind_from_db(kind_db(kind)).unwrap(), kind);
        }
        for action in [
            ReviewAction::Accept,
            ReviewAction::Reject,
            ReviewAction::Abstain,
            ReviewAction::Qualify,
            ReviewAction::Supersede,
            ReviewAction::RequestEvidence,
            ReviewAction::OpenSource,
            ReviewAction::FollowAuthority,
        ] {
            assert_eq!(action_from_db(action_db(action)).unwrap(), action);
        }
    }
    #[test]
    fn status_transition_rejects_stale_predecessor_and_wrong_action(){
        let mut receipt=ReviewReceipt{
            command_ref:"command:1".into(),review_item_ref:"review:1".into(),
            semantic_ref:"object:1".into(),reviewer_ref:"reviewer:1".into(),
            action:ReviewAction::Supersede,
            effect:ReviewEffect::StatusChanged{previous:ReviewStatus::Accepted,current:ReviewStatus::Superseded},
            candidate_only:true,creates_semantic_authority:false,applicability_promoted:false,claim_truth_promoted:false,
        };
        assert_eq!(checked_review_successor(ReviewStatus::Accepted,&receipt).unwrap(),ReviewStatus::Superseded);
        assert!(checked_review_successor(ReviewStatus::Pending,&receipt).is_err());
        assert!(checked_review_successor(ReviewStatus::Superseded,&receipt).is_err());
        receipt.action=ReviewAction::Accept;
        assert!(checked_review_successor(ReviewStatus::Accepted,&receipt).is_err());
        receipt.action=ReviewAction::OpenSource;
        receipt.effect=ReviewEffect::SourceOpenRequested;
        assert_eq!(checked_review_successor(ReviewStatus::Superseded,&receipt).unwrap(),ReviewStatus::Superseded);
    }

}
