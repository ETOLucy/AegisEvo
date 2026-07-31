use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::{CandidateGenomeV1, DomainError};

pub fn canonical_json<T: Serialize>(value: &T) -> Result<Vec<u8>, DomainError> {
    let value = serde_json::to_value(value)
        .map_err(|error| DomainError::Serialization(error.to_string()))?;
    serde_json::to_vec(&sort_objects(value))
        .map_err(|error| DomainError::Serialization(error.to_string()))
}

pub fn candidate_id(genome: &CandidateGenomeV1) -> Result<String, DomainError> {
    let digest = Sha256::digest(canonical_json(genome)?);
    Ok(format!("cand_{}", hex::encode(digest)))
}

fn sort_objects(value: Value) -> Value {
    match value {
        Value::Array(values) => Value::Array(values.into_iter().map(sort_objects).collect()),
        Value::Object(values) => {
            let sorted = values
                .into_iter()
                .map(|(key, value)| (key, sort_objects(value)))
                .collect::<BTreeMap<_, _>>();
            Value::Object(sorted.into_iter().collect())
        }
        scalar => scalar,
    }
}
