//! Canonical PG factory attempt journal, in the existing WorldStore owner.
//! No separate database; no implicit schema installation or semantic authority.
//! A coordinator role owns these tables; actor roles must not write them.

use super::{WorldStore, WorldStoreError};

pub const FACTORY_JOURNAL_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS slr_factory_campaign (
    objective_ref TEXT PRIMARY KEY,
    sequence BIGINT NOT NULL CHECK(sequence >= 0),
    snapshot BYTEA NOT NULL
);
CREATE TABLE IF NOT EXISTS slr_factory_transition (
    objective_ref TEXT NOT NULL REFERENCES slr_factory_campaign(objective_ref),
    sequence BIGINT NOT NULL CHECK(sequence >= 0),
    snapshot BYTEA NOT NULL,
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY(objective_ref, sequence)
);
"#;

const MAX_SNAPSHOT: usize = 16 * 1024 * 1024;

fn validate(ref_: &str, snapshot: &[u8]) -> Result<(), WorldStoreError> {
    if ref_.trim().is_empty() || ref_.len() > 4096 || snapshot.is_empty()
        || snapshot.len() > MAX_SNAPSHOT {
        return Err(WorldStoreError::InvalidRecord("invalid factory journal coordinate or size".into()));
    }
    Ok(())
}

impl WorldStore {
    /// Explicit migration entrypoint. Do not call this from an actor or read.
    pub fn ensure_factory_journal_schema(&mut self) -> Result<(), WorldStoreError> {
        self.client.batch_execute(FACTORY_JOURNAL_SQL)?;
        Ok(())
    }

    /// Initialize once. The first snapshot and immutable event are atomic.
    /// Repeated initialization never overwrites current state.
    pub fn initialize_factory_campaign(&mut self, objective: &str, snapshot: &[u8])
        -> Result<bool, WorldStoreError> {
        validate(objective,snapshot)?;
        let mut tx = self.client.transaction()?;
        let n = tx.execute(
            "INSERT INTO slr_factory_campaign(objective_ref,sequence,snapshot)
             VALUES($1,0,$2) ON CONFLICT(objective_ref) DO NOTHING",
            &[&objective,&snapshot])?;
        if n==0 { tx.rollback()?; return Ok(false); }
        tx.execute("INSERT INTO slr_factory_transition(objective_ref,sequence,snapshot)
                    VALUES($1,0,$2)", &[&objective,&snapshot])?;
        tx.commit()?;
        Ok(true)
    }

    pub fn load_factory_campaign(&mut self, objective:&str)
        -> Result<Option<(i64,Vec<u8>)>,WorldStoreError> {
        let row=self.client.query_opt(
            "SELECT sequence,snapshot FROM slr_factory_campaign WHERE objective_ref=$1",
            &[&objective])?;
        match row {
            Some(row) => {
                let sequence:i64=row.get(0);
                let snapshot:Vec<u8>=row.get(1);
                validate(objective,&snapshot)?;
                Ok(Some((sequence,snapshot)))
            }
            None=>Ok(None)
        }
    }

    /// Exact version AND byte snapshot CAS. Updating the projection and
    /// appending the transition are one transaction. A failed/uncertain commit
    /// must not be interpreted by the caller as permission to dispatch.
    pub fn compare_and_swap_factory_campaign(&mut self, objective:&str,
        expected_sequence:i64, expected:&[u8], next:&[u8]) -> Result<bool,WorldStoreError> {
        validate(objective,expected)?;
        validate(objective,next)?;
        let sequence=expected_sequence.checked_add(1)
            .filter(|_|expected_sequence>=0)
            .ok_or_else(||WorldStoreError::InvalidRecord("factory sequence overflow".into()))?;
        let mut tx=self.client.transaction()?;
        let n=tx.execute(
            "UPDATE slr_factory_campaign SET sequence=$4,snapshot=$5
             WHERE objective_ref=$1 AND sequence=$2 AND snapshot=$3",
             &[&objective,&expected_sequence,&expected,&sequence,&next])?;
        if n==0 { tx.rollback()?; return Ok(false); }
        tx.execute("INSERT INTO slr_factory_transition(objective_ref,sequence,snapshot)
                    VALUES($1,$2,$3)", &[&objective,&sequence,&next])?;
        tx.commit()?;
        Ok(true)
    }
}
