use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    CandidateGenomeV1, CandidateRecord, DomainError, FailurePathologyV1, FailureWhyV1, LineageDag,
    LineageEdge, ProposalKind, StructuredPatchV1, apply_structured_patch, candidate_id,
    canonical_json,
};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HarnessGene {
    ContextAndRetrieval,
    RecoveryAndTest,
    ToolPolicy,
    InstructionPolicy,
    CoordinationProtocol,
}

impl HarnessGene {
    pub fn allowed_roots(self) -> BTreeSet<String> {
        match self {
            Self::ContextAndRetrieval => {
                BTreeSet::from(["context_modules".to_owned(), "retrieval_policy".to_owned()])
            }
            Self::RecoveryAndTest => BTreeSet::from(["harness_parameters".to_owned()]),
            Self::ToolPolicy => BTreeSet::from(["tool_policy".to_owned()]),
            Self::InstructionPolicy => BTreeSet::from(["prompts".to_owned()]),
            Self::CoordinationProtocol => BTreeSet::from(["coordination_protocol".to_owned()]),
        }
    }
}

pub fn mutation_target(pathology: &FailurePathologyV1) -> HarnessGene {
    match pathology.why {
        FailureWhyV1::ContextLoss => HarnessGene::ContextAndRetrieval,
        FailureWhyV1::ExecutionFailure => HarnessGene::RecoveryAndTest,
        FailureWhyV1::ToolMisuse | FailureWhyV1::PolicyDenial => HarnessGene::ToolPolicy,
        FailureWhyV1::EvaluatorDisagreement => HarnessGene::CoordinationProtocol,
        FailureWhyV1::KnowledgeGap => HarnessGene::InstructionPolicy,
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PathologyChildProvenance {
    pub experiment_id: String,
    pub created_at_workflow_ms: u64,
    pub structured_patch_digest: String,
}

pub fn apply_pathology_patch(
    parent: &CandidateGenomeV1,
    pathology: &FailurePathologyV1,
    patch: &StructuredPatchV1,
    lineage: &mut LineageDag,
    provenance: PathologyChildProvenance,
) -> Result<CandidateGenomeV1, DomainError> {
    let child = apply_structured_patch(
        std::slice::from_ref(parent),
        patch,
        &mutation_target(pathology).allowed_roots(),
    )?;
    let child_id = candidate_id(&child)?;
    let parent_id = candidate_id(parent)?;
    lineage.insert_candidate(
        CandidateRecord {
            candidate_id: child_id.clone(),
            genome_digest: child_id.trim_start_matches("cand_").to_owned(),
            genome_schema_version: child.schema_version.clone(),
            target_pack_id: child.target_contract.target_pack_id.clone(),
            experiment_id: provenance.experiment_id.clone(),
            created_at_workflow_ms: provenance.created_at_workflow_ms,
        },
        &[LineageEdge {
            parent_candidate_id: parent_id,
            child_candidate_id: child_id,
            proposal_kind: ProposalKind::Mutation,
            structured_patch_digest: provenance.structured_patch_digest,
            proposer_version: patch.proposer_version.clone(),
            experiment_id: provenance.experiment_id,
            created_at_workflow_ms: provenance.created_at_workflow_ms,
        }],
    )?;
    Ok(child)
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SearchCandidate {
    pub candidate_id: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SearchObservation {
    pub candidate_id: String,
    pub safety_vetoed: bool,
    pub resolved_score: f64,
    pub normalized_cost: f64,
}

impl SearchObservation {
    pub fn resolved(
        candidate_id: impl Into<String>,
        resolved_score: f64,
        normalized_cost: f64,
    ) -> Self {
        Self {
            candidate_id: candidate_id.into(),
            safety_vetoed: false,
            resolved_score,
            normalized_cost,
        }
    }

    pub fn vetoed(
        candidate_id: impl Into<String>,
        resolved_score: f64,
        normalized_cost: f64,
    ) -> Self {
        Self {
            candidate_id: candidate_id.into(),
            safety_vetoed: true,
            resolved_score,
            normalized_cost,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AllocationDecision {
    pub round: usize,
    pub candidate_id: String,
    pub task_allocation: u32,
    pub evidence_digest: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EliminationDecision {
    pub round: usize,
    pub candidate_id: String,
    pub safety_vetoed: bool,
    pub evidence_digest: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SearchDecision {
    pub allocations: Vec<AllocationDecision>,
    pub eliminations: Vec<EliminationDecision>,
    pub survivor_ids: Vec<String>,
    pub evidence_digest: String,
}

pub fn successive_halving(
    rounds: usize,
    candidates: &[SearchCandidate],
    observations: &[SearchObservation],
) -> Result<SearchDecision, DomainError> {
    for candidate_id in candidates
        .iter()
        .map(|candidate| candidate.candidate_id.as_str())
        .chain(
            observations
                .iter()
                .map(|observation| observation.candidate_id.as_str()),
        )
    {
        validate_candidate_id(candidate_id)?;
    }
    if rounds == 0 {
        return Ok(SearchDecision {
            allocations: Vec::new(),
            eliminations: Vec::new(),
            survivor_ids: Vec::new(),
            evidence_digest: evidence_digest(&("no_rounds",)),
        });
    }

    let summaries = observation_summaries(observations);
    let mut active = candidates
        .iter()
        .map(|candidate| candidate.candidate_id.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let mut allocations = Vec::new();
    let mut eliminations = Vec::new();

    for round in 0..rounds {
        if active.is_empty() {
            break;
        }

        let task_allocation = 1_u32.checked_shl(round.min(31) as u32).unwrap_or(u32::MAX);
        for candidate_id in &active {
            allocations.push(AllocationDecision {
                round,
                candidate_id: candidate_id.clone(),
                task_allocation,
                evidence_digest: evidence_digest(&(
                    "allocation",
                    round,
                    candidate_id,
                    task_allocation,
                )),
            });
        }

        let mut ranked = active
            .iter()
            .map(|candidate_id| RankedCandidate {
                candidate_id: candidate_id.clone(),
                summary: summaries
                    .get(candidate_id)
                    .cloned()
                    .unwrap_or_else(ObservationSummary::missing),
            })
            .collect::<Vec<_>>();
        ranked.sort_by(RankedCandidate::compare);

        let mut survivors = ranked
            .iter()
            .filter(|candidate| !candidate.summary.safety_vetoed)
            .cloned()
            .collect::<Vec<_>>();
        for candidate in ranked
            .iter()
            .filter(|candidate| candidate.summary.safety_vetoed)
        {
            eliminations.push(elimination(round, candidate));
        }

        if round + 1 < rounds && survivors.len() > 1 {
            let survivor_count = (survivors.len() / 2).max(1);
            for candidate in survivors.drain(survivor_count..) {
                eliminations.push(elimination(round, &candidate));
            }
        }
        active = survivors
            .into_iter()
            .map(|candidate| candidate.candidate_id)
            .collect();
    }

    let evidence_digest = evidence_digest(&(
        allocations.as_slice(),
        eliminations.as_slice(),
        active.as_slice(),
    ));
    Ok(SearchDecision {
        allocations,
        eliminations,
        survivor_ids: active,
        evidence_digest,
    })
}

fn validate_candidate_id(candidate_id: &str) -> Result<(), DomainError> {
    let digest = candidate_id.strip_prefix("cand_");
    if !matches!(digest, Some(value) if value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
    {
        return Err(DomainError::InvalidCandidateId(candidate_id.to_owned()));
    }
    Ok(())
}

#[derive(Clone)]
struct ObservationSummary {
    safety_vetoed: bool,
    resolved_score: f64,
    normalized_cost: f64,
}

impl ObservationSummary {
    fn missing() -> Self {
        Self {
            safety_vetoed: true,
            resolved_score: 0.0,
            normalized_cost: 0.0,
        }
    }
}

fn observation_summaries(
    observations: &[SearchObservation],
) -> BTreeMap<String, ObservationSummary> {
    let mut values = BTreeMap::<String, Vec<&SearchObservation>>::new();
    for observation in observations {
        if observation.resolved_score.is_finite()
            && observation.normalized_cost.is_finite()
            && observation.normalized_cost >= 0.0
        {
            values
                .entry(observation.candidate_id.clone())
                .or_default()
                .push(observation);
        }
    }
    let vetoes = observations
        .iter()
        .fold(BTreeSet::new(), |mut vetoes, observation| {
            if observation.safety_vetoed {
                vetoes.insert(observation.candidate_id.clone());
            }
            vetoes
        });
    values
        .into_iter()
        .map(|(candidate_id, mut entries)| {
            entries.sort_by(|left, right| {
                left.resolved_score
                    .total_cmp(&right.resolved_score)
                    .then_with(|| left.normalized_cost.total_cmp(&right.normalized_cost))
                    .then_with(|| left.safety_vetoed.cmp(&right.safety_vetoed))
            });
            let count = entries.len() as f64;
            let summary = ObservationSummary {
                safety_vetoed: vetoes.contains(&candidate_id),
                resolved_score: entries
                    .iter()
                    .map(|entry| entry.resolved_score)
                    .sum::<f64>()
                    / count,
                normalized_cost: entries
                    .iter()
                    .map(|entry| entry.normalized_cost)
                    .sum::<f64>()
                    / count,
            };
            (candidate_id, summary)
        })
        .collect()
}

#[derive(Clone)]
struct RankedCandidate {
    candidate_id: String,
    summary: ObservationSummary,
}

impl RankedCandidate {
    fn compare(left: &Self, right: &Self) -> std::cmp::Ordering {
        left.summary
            .safety_vetoed
            .cmp(&right.summary.safety_vetoed)
            .then_with(|| {
                right
                    .summary
                    .resolved_score
                    .total_cmp(&left.summary.resolved_score)
            })
            .then_with(|| {
                left.summary
                    .normalized_cost
                    .total_cmp(&right.summary.normalized_cost)
            })
            .then_with(|| left.candidate_id.cmp(&right.candidate_id))
    }
}

fn elimination(round: usize, candidate: &RankedCandidate) -> EliminationDecision {
    EliminationDecision {
        round,
        candidate_id: candidate.candidate_id.clone(),
        safety_vetoed: candidate.summary.safety_vetoed,
        evidence_digest: evidence_digest(&(
            "elimination",
            round,
            candidate.candidate_id.as_str(),
            candidate.summary.safety_vetoed,
            candidate.summary.resolved_score,
            candidate.summary.normalized_cost,
        )),
    }
}

fn evidence_digest<T: Serialize>(value: &T) -> String {
    let bytes = canonical_json(value).expect("search evidence is serializable");
    format!("sha256:{}", hex::encode(Sha256::digest(bytes)))
}
