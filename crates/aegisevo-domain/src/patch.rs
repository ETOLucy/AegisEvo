use std::collections::BTreeSet;

use json_patch::{Patch, PatchOperation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{CandidateGenomeV1, DomainError, candidate_id};

const MAX_PATCH_OPERATIONS: usize = 64;
const MAX_RATIONALE_CHARACTERS: usize = 2_000;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalKind {
    Mutation,
    Crossover,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StructuredPatchV1 {
    pub schema_version: String,
    pub proposal_kind: ProposalKind,
    pub proposer_id: String,
    pub proposer_version: String,
    pub parent_candidate_ids: Vec<String>,
    pub deterministic_seed: u64,
    pub rationale: String,
    pub expected_pathology: String,
    pub estimated_input_tokens: u64,
    pub estimated_output_tokens: u64,
    pub estimated_cost_microusd: u64,
    pub operations: Value,
}

pub fn apply_structured_patch(
    parents: &[CandidateGenomeV1],
    patch: &StructuredPatchV1,
    allowed_roots: &BTreeSet<String>,
) -> Result<CandidateGenomeV1, DomainError> {
    validate_parents(parents, patch)?;
    if patch.rationale.chars().count() > MAX_RATIONALE_CHARACTERS {
        return Err(DomainError::InvalidPatch(
            "rationale exceeds 2,000 characters".to_owned(),
        ));
    }

    let operations: Patch = serde_json::from_value(patch.operations.clone())
        .map_err(|error| DomainError::InvalidPatch(error.to_string()))?;
    if operations.len() > MAX_PATCH_OPERATIONS {
        return Err(DomainError::InvalidPatch(
            "patch exceeds 64 operations".to_owned(),
        ));
    }
    validate_operations(&operations, allowed_roots)?;

    let mut candidate = serde_json::to_value(&parents[0])
        .map_err(|error| DomainError::Serialization(error.to_string()))?;
    json_patch::patch(&mut candidate, &operations)
        .map_err(|error| DomainError::PatchApplication(error.to_string()))?;
    serde_json::from_value(candidate)
        .map_err(|error| DomainError::PatchApplication(error.to_string()))
}

fn validate_parents(
    parents: &[CandidateGenomeV1],
    patch: &StructuredPatchV1,
) -> Result<(), DomainError> {
    let expected = match patch.proposal_kind {
        ProposalKind::Mutation => 1,
        ProposalKind::Crossover => 2,
    };
    if parents.len() != expected || patch.parent_candidate_ids.len() != expected {
        return Err(DomainError::InvalidParentCount {
            expected,
            actual: parents.len().max(patch.parent_candidate_ids.len()),
        });
    }
    if matches!(patch.proposal_kind, ProposalKind::Crossover)
        && patch.parent_candidate_ids[0] == patch.parent_candidate_ids[1]
    {
        return Err(DomainError::DistinctParentsRequired);
    }
    for (index, (parent, claimed_id)) in parents.iter().zip(&patch.parent_candidate_ids).enumerate()
    {
        if candidate_id(parent)? != *claimed_id {
            return Err(DomainError::ParentIdMismatch { index });
        }
    }
    Ok(())
}

fn validate_operations(
    operations: &Patch,
    allowed_roots: &BTreeSet<String>,
) -> Result<(), DomainError> {
    for operation in &operations.0 {
        if matches!(operation, PatchOperation::Move(_)) {
            return Err(DomainError::UnsupportedPatchOperation {
                operation: "move".to_owned(),
            });
        }
        if matches!(operation, PatchOperation::Copy(_)) {
            return Err(DomainError::UnsupportedPatchOperation {
                operation: "copy".to_owned(),
            });
        }

        let path = operation.path();
        let Some(root) = path.front() else {
            return Err(DomainError::PatchDenied {
                path: path.to_string(),
            });
        };
        if !allowed_roots.contains(root.decoded().as_ref()) {
            return Err(DomainError::PatchDenied {
                path: path.to_string(),
            });
        }
    }
    Ok(())
}
