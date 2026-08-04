use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    CandidateGenomeV1, DomainError, FailurePathologyV1, StructuredPatchV1, apply_structured_patch,
    candidate_id, canonical_json, mutation_target,
};

const SEARCH_POOL_SCHEMA: &str = "search-pool/v1";
const MAX_PROPOSAL_ID_BYTES: usize = 128;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SearchProposalV1 {
    pub proposal_id: String,
    pub patch: StructuredPatchV1,
    pub pathology: Option<FailurePathologyV1>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SearchPoolInputV1 {
    pub schema_version: String,
    pub seed_genome: CandidateGenomeV1,
    pub random_search: Vec<SearchProposalV1>,
    pub evolution: Vec<SearchProposalV1>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreparedSearchCandidate {
    pub proposal_id: String,
    pub candidate_id: String,
    pub genome: CandidateGenomeV1,
    pub patch_digest: String,
    pub pathology: Option<FailurePathologyV1>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreparedSearchPool {
    pub seed_candidate_id: String,
    pub random_search: Vec<PreparedSearchCandidate>,
    pub evolution: Vec<PreparedSearchCandidate>,
}

pub fn prepare_search_pool(
    input: SearchPoolInputV1,
    candidate_count: usize,
    mutable_fields: &BTreeSet<String>,
) -> Result<PreparedSearchPool, DomainError> {
    validate_pool_shape(&input, candidate_count, mutable_fields)?;
    let seed_candidate_id = candidate_id(&input.seed_genome)?;
    let random_search = prepare_candidates(
        &input.seed_genome,
        input.random_search,
        mutable_fields,
        false,
    )?;
    let evolution = prepare_candidates(&input.seed_genome, input.evolution, mutable_fields, true)?;
    let mut candidate_ids = BTreeSet::new();
    for candidate in random_search.iter().chain(&evolution) {
        if !candidate_ids.insert(candidate.candidate_id.clone()) {
            return Err(invalid("search candidates must be unique"));
        }
    }
    Ok(PreparedSearchPool {
        seed_candidate_id,
        random_search,
        evolution,
    })
}

fn validate_pool_shape(
    input: &SearchPoolInputV1,
    candidate_count: usize,
    mutable_fields: &BTreeSet<String>,
) -> Result<(), DomainError> {
    let allowed = BTreeSet::from([
        "prompts".to_owned(),
        "context_modules".to_owned(),
        "tool_policy".to_owned(),
        "retrieval_policy".to_owned(),
        "harness_parameters".to_owned(),
        "coordination_protocol".to_owned(),
    ]);
    if input.schema_version != SEARCH_POOL_SCHEMA
        || candidate_count == 0
        || input.random_search.len() != candidate_count
        || input.evolution.len() != candidate_count
        || mutable_fields.is_empty()
        || !mutable_fields.is_subset(&allowed)
    {
        return Err(invalid("invalid search pool shape"));
    }
    Ok(())
}

fn prepare_candidates(
    seed: &CandidateGenomeV1,
    proposals: Vec<SearchProposalV1>,
    mutable_fields: &BTreeSet<String>,
    pathology_directed: bool,
) -> Result<Vec<PreparedSearchCandidate>, DomainError> {
    proposals
        .into_iter()
        .map(|proposal| {
            validate_proposal(&proposal, pathology_directed)?;
            let allowed_roots = match &proposal.pathology {
                Some(pathology) => mutation_target(pathology)
                    .allowed_roots()
                    .intersection(mutable_fields)
                    .cloned()
                    .collect::<BTreeSet<_>>(),
                None => mutable_fields.clone(),
            };
            if allowed_roots.is_empty() {
                return Err(invalid("pathology target is not mutable"));
            }
            let genome = apply_structured_patch(
                std::slice::from_ref(seed),
                &proposal.patch,
                &allowed_roots,
            )?;
            let candidate_id = candidate_id(&genome)?;
            let patch_digest = digest(&proposal.patch)?;
            Ok(PreparedSearchCandidate {
                proposal_id: proposal.proposal_id,
                candidate_id,
                genome,
                patch_digest,
                pathology: proposal.pathology,
            })
        })
        .collect()
}

fn validate_proposal(
    proposal: &SearchProposalV1,
    pathology_directed: bool,
) -> Result<(), DomainError> {
    let valid_id = !proposal.proposal_id.is_empty()
        && proposal.proposal_id.len() <= MAX_PROPOSAL_ID_BYTES
        && proposal.proposal_id.is_ascii();
    if !valid_id || proposal.pathology.is_some() != pathology_directed {
        return Err(invalid("invalid search proposal"));
    }
    if let Some(pathology) = &proposal.pathology
        && (pathology.taxonomy_version.trim().is_empty()
            || pathology.evidence_references.is_empty()
            || pathology
                .evidence_references
                .iter()
                .any(|reference| !canonical_digest(reference)))
    {
        return Err(invalid("invalid pathology evidence"));
    }
    let encoded = String::from_utf8(canonical_json(proposal)?)
        .map_err(|_| invalid("search proposal is not UTF-8"))?;
    if contains_forbidden_metadata(&encoded) {
        return Err(invalid("forbidden search proposal metadata"));
    }
    Ok(())
}

fn canonical_digest(value: &str) -> bool {
    value.strip_prefix("sha256:").is_some_and(|digest| {
        digest.len() == 64
            && digest
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    })
}

fn contains_forbidden_metadata(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    [
        "://",
        "authorization",
        "bearer ",
        "api_key",
        "api-key",
        "base_url",
        "proxy=",
        "sealed_final",
        "sealed-final",
        "hidden_validation",
        "hidden-validation",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
}

fn digest<T: Serialize>(value: &T) -> Result<String, DomainError> {
    Ok(format!(
        "sha256:{}",
        hex::encode(Sha256::digest(canonical_json(value)?))
    ))
}

fn invalid(message: &str) -> DomainError {
    DomainError::StatisticalInput(message.to_owned())
}
