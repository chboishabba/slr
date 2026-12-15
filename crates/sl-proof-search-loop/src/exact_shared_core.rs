//! Exact payload/reference factorisation. Coordinates, occurrences, authority
//! and interpretation stay with their owners; this only replaces equal data.
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharedCoreError { NotObject, MissingPayload, ReferenceCollision, PayloadMismatch, MissingReference, UnresolvedReference }

/// Use a caller-supplied exact core scoped to the original occurrence.
/// No digest-only equality, cross-source identity, or semantic omission.
pub fn factor_field(row: &mut Value, payload_field: &str, reference_field: &str,
    reference: Value, core_payload: &Value) -> Result<(), SharedCoreError> {
    let obj = row.as_object_mut().ok_or(SharedCoreError::NotObject)?;
    if payload_field == reference_field || obj.contains_key(reference_field) {
        return Err(SharedCoreError::ReferenceCollision);
    }
    if obj.get(payload_field).ok_or(SharedCoreError::MissingPayload)? != core_payload {
        return Err(SharedCoreError::PayloadMismatch);
    }
    obj.remove(payload_field);
    obj.insert(reference_field.to_owned(), reference);
    Ok(())
}

/// Resolve against the same caller-owned scope. Leave the row unchanged on error.
pub fn expand_field<'a>(row: &mut Value, payload_field: &str, reference_field: &str,
    resolve: impl FnOnce(&Value) -> Option<&'a Value>) -> Result<(), SharedCoreError> {
    let obj = row.as_object_mut().ok_or(SharedCoreError::NotObject)?;
    if payload_field == reference_field || obj.contains_key(payload_field) {
        return Err(SharedCoreError::ReferenceCollision);
    }
    let reference = obj.get(reference_field).ok_or(SharedCoreError::MissingReference)?;
    let payload = resolve(reference).ok_or(SharedCoreError::UnresolvedReference)?.clone();
    obj.remove(reference_field);
    obj.insert(payload_field.to_owned(), payload);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn generic_inverse_retains_occurrence_and_negative_evidence() {
        let core=json!({"lemma":"meet","role":"actor"});
        let original=json!({"payload":core,"source":"s","ordinal":7,"polarity":"negative","protected":true});
        let mut row=original.clone();
        factor_field(&mut row,"payload","ref",json!("a"),&core).unwrap();
        assert_eq!(row["protected"],true);
        assert_eq!(row["polarity"],"negative");
        expand_field(&mut row,"payload","ref",|r| (r=="a").then_some(&core)).unwrap();
        assert_eq!(row,original);
        assert!(factor_field(&mut row,"payload","ref",json!("a"),&json!(null)).is_err());
        assert_eq!(row,original);
        factor_field(&mut row,"payload","ref",json!("a"),&core).unwrap();
        let before=row.clone();
        assert!(expand_field(&mut row,"payload","ref",|_|None).is_err());
        assert_eq!(row,before);
    }
}
