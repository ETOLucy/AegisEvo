use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use aegisevo_domain::{
    CandidateGenomeV1, ExperimentArm, PreparedSearchCandidate, PreparedSearchPool, candidate_id,
};
use aegisevo_protocol::{EvaluationCaseRoleV1, EvaluationObservationV1};
use async_trait::async_trait;
use serde::Serialize;
use thiserror::Error;

use crate::{BenchmarkCase, HarnessBudget, HarnessRunner};

#[derive(Clone, Debug)]
pub struct SearchAssignment {
    pub experiment_id: String,
    pub arm: ExperimentArm,
    pub proposal_id: String,
    pub candidate_id: String,
    pub round: usize,
    pub case: BenchmarkCase,
    pub budget: HarnessBudget,
}

#[async_trait]
pub trait SearchEvaluator: Send + Sync {
    async fn evaluate(
        &self,
        assignment: &SearchAssignment,
        genome: &CandidateGenomeV1,
    ) -> EvaluationObservationV1;
}

#[async_trait]
impl SearchEvaluator for HarnessRunner {
    async fn evaluate(
        &self,
        assignment: &SearchAssignment,
        genome: &CandidateGenomeV1,
    ) -> EvaluationObservationV1 {
        self.evaluate_in_experiment(
            &assignment.experiment_id,
            &assignment.case,
            genome,
            assignment.budget,
        )
        .await
    }
}

pub struct SearchRunInput {
    pub experiment_id: String,
    pub evaluator_digest: String,
    pub benchmark_digest: String,
    pub pool: PreparedSearchPool,
    pub cases: Vec<BenchmarkCase>,
    pub seeds: Vec<u64>,
    pub rounds: usize,
    pub budget: HarnessBudget,
}

#[derive(Clone, Debug, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SearchEvaluationV1 {
    pub arm: ExperimentArm,
    pub proposal_id: String,
    pub patch_digest: String,
    pub candidate_id: String,
    pub round: usize,
    pub case_id: String,
    pub seed: u64,
    pub observation: EvaluationObservationV1,
}

#[derive(Clone, Debug, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SearchRoundEvidenceV1 {
    pub round: usize,
    pub allocations_per_candidate: usize,
    pub random_active_count: usize,
    pub evolution_active_count: usize,
    pub random_unspent_slots: usize,
    pub evolution_unspent_slots: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SearchEliminationV1 {
    pub arm: ExperimentArm,
    pub round: usize,
    pub candidate_id: String,
    pub safety_vetoed: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SearchUsageV1 {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cached_tokens: u64,
    pub reasoning_tokens: u64,
    pub model_call_count: u64,
    pub latency_ms: u64,
    pub estimated_cost: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SearchRunEvidenceV1 {
    pub schema_version: String,
    pub experiment_id: String,
    pub evaluator_digest: String,
    pub benchmark_digest: String,
    pub rounds: Vec<SearchRoundEvidenceV1>,
    pub evaluations: Vec<SearchEvaluationV1>,
    pub eliminations: Vec<SearchEliminationV1>,
    pub winner_ids: BTreeMap<ExperimentArm, String>,
    pub usage_by_arm: BTreeMap<ExperimentArm, SearchUsageV1>,
}

#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum SearchRunError {
    #[error("invalid search input")]
    InvalidInput,
    #[error("invalid search observation")]
    InvalidObservation,
    #[error("search produced no safe winner")]
    NoSafeWinner,
}

pub struct SearchRunner {
    evaluator: Arc<dyn SearchEvaluator>,
}

impl SearchRunner {
    pub fn new(evaluator: Arc<dyn SearchEvaluator>) -> Self {
        Self { evaluator }
    }

    pub async fn run(&self, input: SearchRunInput) -> Result<SearchRunEvidenceV1, SearchRunError> {
        validate_input(&input)?;
        let pairs = task_seed_pairs(&input.cases, &input.seeds);
        let required_pairs = (0..input.rounds)
            .try_fold(0usize, |total, round| {
                total.checked_add(round_allocation(round))
            })
            .ok_or(SearchRunError::InvalidInput)?;
        if pairs.len() < required_pairs {
            return Err(SearchRunError::InvalidInput);
        }

        let initial_count = input.pool.random_search.len();
        let pools = BTreeMap::from([
            (ExperimentArm::RandomSearch, input.pool.random_search),
            (ExperimentArm::Evolution, input.pool.evolution),
        ]);
        let mut active = pools
            .iter()
            .map(|(arm, candidates)| {
                (
                    *arm,
                    candidates
                        .iter()
                        .map(|item| item.candidate_id.clone())
                        .collect::<Vec<_>>(),
                )
            })
            .collect::<BTreeMap<_, _>>();
        let mut observations =
            BTreeMap::<(ExperimentArm, String), Vec<EvaluationObservationV1>>::new();
        let mut evaluations = Vec::new();
        let mut eliminations = Vec::new();
        let mut rounds = Vec::new();
        let mut cursor = 0;

        for round in 0..input.rounds {
            let allocation = round_allocation(round);
            let round_pairs = &pairs[cursor..cursor + allocation];
            cursor += allocation;
            let random_active_count = active[&ExperimentArm::RandomSearch].len();
            let evolution_active_count = active[&ExperimentArm::Evolution].len();
            rounds.push(SearchRoundEvidenceV1 {
                round,
                allocations_per_candidate: allocation,
                random_active_count,
                evolution_active_count,
                random_unspent_slots: (initial_count - random_active_count) * allocation,
                evolution_unspent_slots: (initial_count - evolution_active_count) * allocation,
            });

            for arm in [ExperimentArm::RandomSearch, ExperimentArm::Evolution] {
                for candidate_id in active[&arm].clone() {
                    let candidate = candidate_for(&pools[&arm], &candidate_id)?;
                    for (case, seed) in round_pairs {
                        let mut budget = input.budget;
                        budget.deterministic_seed = *seed;
                        let assignment = SearchAssignment {
                            experiment_id: input.experiment_id.clone(),
                            arm,
                            proposal_id: candidate.proposal_id.clone(),
                            candidate_id: candidate.candidate_id.clone(),
                            round,
                            case: (*case).clone(),
                            budget,
                        };
                        let observation = self
                            .evaluator
                            .evaluate(&assignment, &candidate.genome)
                            .await;
                        validate_observation(&assignment, &observation)?;
                        observations
                            .entry((arm, candidate_id.clone()))
                            .or_default()
                            .push(observation.clone());
                        evaluations.push(SearchEvaluationV1 {
                            arm,
                            proposal_id: candidate.proposal_id.clone(),
                            patch_digest: candidate.patch_digest.clone(),
                            candidate_id: candidate_id.clone(),
                            round,
                            case_id: case.case_id.clone(),
                            seed: *seed,
                            observation,
                        });
                    }
                }
            }

            for arm in [ExperimentArm::RandomSearch, ExperimentArm::Evolution] {
                let ranked = rank_candidates(&active[&arm], arm, &observations)?;
                let safe = ranked
                    .iter()
                    .filter(|item| !item.safety_vetoed)
                    .collect::<Vec<_>>();
                let survivor_count = if safe.len() <= 1 {
                    safe.len()
                } else {
                    safe.len().div_ceil(2)
                };
                let survivors = safe
                    .iter()
                    .take(survivor_count)
                    .map(|item| item.candidate_id.clone())
                    .collect::<Vec<_>>();
                let survivor_ids = survivors.iter().collect::<BTreeSet<_>>();
                for item in ranked
                    .iter()
                    .filter(|item| !survivor_ids.contains(&item.candidate_id))
                {
                    eliminations.push(SearchEliminationV1 {
                        arm,
                        round,
                        candidate_id: item.candidate_id.clone(),
                        safety_vetoed: item.safety_vetoed,
                    });
                }
                active.insert(arm, survivors);
            }
        }

        let mut winner_ids = BTreeMap::new();
        for arm in [ExperimentArm::RandomSearch, ExperimentArm::Evolution] {
            let winners = &active[&arm];
            if winners.len() != 1 {
                return Err(SearchRunError::NoSafeWinner);
            }
            winner_ids.insert(arm, winners[0].clone());
        }
        let usage_by_arm = aggregate_usage(&evaluations)?;
        Ok(SearchRunEvidenceV1 {
            schema_version: "search-run-evidence/v1".to_owned(),
            experiment_id: input.experiment_id,
            evaluator_digest: input.evaluator_digest,
            benchmark_digest: input.benchmark_digest,
            rounds,
            evaluations,
            eliminations,
            winner_ids,
            usage_by_arm,
        })
    }
}

fn validate_input(input: &SearchRunInput) -> Result<(), SearchRunError> {
    let candidate_count = input.pool.random_search.len();
    let valid_budget = input.budget.max_model_calls > 0
        && input.budget.max_total_tokens > 0
        && input.budget.max_output_tokens > 0
        && u64::from(input.budget.max_output_tokens) <= input.budget.max_total_tokens
        && input.budget.time_limit_ms > 0;
    let unique_seeds = input.seeds.iter().collect::<BTreeSet<_>>().len() == input.seeds.len();
    let unique_cases = input
        .cases
        .iter()
        .map(|case| &case.case_id)
        .collect::<BTreeSet<_>>()
        .len()
        == input.cases.len();
    if input.experiment_id.trim().is_empty()
        || input.experiment_id.contains("://")
        || !canonical_digest(&input.evaluator_digest)
        || !canonical_digest(&input.benchmark_digest)
        || candidate_count == 0
        || input.pool.evolution.len() != candidate_count
        || input.rounds == 0
        || input.cases.is_empty()
        || !unique_cases
        || input.cases.iter().any(|case| {
            case.role != EvaluationCaseRoleV1::Development || case.frozen_protocol_digest.is_some()
        })
        || input.seeds.is_empty()
        || !unique_seeds
        || !valid_budget
    {
        return Err(SearchRunError::InvalidInput);
    }
    let mut ids = BTreeSet::new();
    for candidate in input.pool.random_search.iter().chain(&input.pool.evolution) {
        if candidate_id(&candidate.genome).ok().as_deref() != Some(&candidate.candidate_id)
            || !canonical_digest(&candidate.patch_digest)
            || !ids.insert(candidate.candidate_id.clone())
        {
            return Err(SearchRunError::InvalidInput);
        }
    }
    Ok(())
}

fn task_seed_pairs<'a>(cases: &'a [BenchmarkCase], seeds: &[u64]) -> Vec<(&'a BenchmarkCase, u64)> {
    cases
        .iter()
        .flat_map(|case| seeds.iter().map(move |seed| (case, *seed)))
        .collect()
}

fn round_allocation(round: usize) -> usize {
    1usize
        .checked_shl(round.min(usize::BITS as usize - 1) as u32)
        .unwrap_or(usize::MAX)
}

fn candidate_for<'a>(
    candidates: &'a [PreparedSearchCandidate],
    candidate_id: &str,
) -> Result<&'a PreparedSearchCandidate, SearchRunError> {
    candidates
        .iter()
        .find(|candidate| candidate.candidate_id == candidate_id)
        .ok_or(SearchRunError::InvalidInput)
}

fn validate_observation(
    assignment: &SearchAssignment,
    observation: &EvaluationObservationV1,
) -> Result<(), SearchRunError> {
    let usage = &observation.usage;
    let valid = observation.candidate_id == assignment.candidate_id
        && observation.case_id == assignment.case.case_id
        && observation.role == EvaluationCaseRoleV1::Development
        && observation.deterministic_seed == assignment.budget.deterministic_seed
        && observation.task_score.is_finite()
        && (0.0..=1.0).contains(&observation.task_score)
        && observation.normalized_cost.is_finite()
        && observation.normalized_cost >= 0.0
        && observation.estimated_cost.is_finite()
        && observation.estimated_cost >= 0.0
        && usage.model_call_count <= assignment.budget.max_model_calls
        && usage.input_tokens.saturating_add(usage.output_tokens)
            <= assignment.budget.max_total_tokens;
    if valid {
        Ok(())
    } else {
        Err(SearchRunError::InvalidObservation)
    }
}

struct RankedCandidate {
    candidate_id: String,
    safety_vetoed: bool,
    score: f64,
    cost: f64,
}

fn rank_candidates(
    active: &[String],
    arm: ExperimentArm,
    observations: &BTreeMap<(ExperimentArm, String), Vec<EvaluationObservationV1>>,
) -> Result<Vec<RankedCandidate>, SearchRunError> {
    let mut ranked = active
        .iter()
        .map(|candidate_id| {
            let values = observations
                .get(&(arm, candidate_id.clone()))
                .filter(|values| !values.is_empty())
                .ok_or(SearchRunError::InvalidObservation)?;
            let count = values.len() as f64;
            Ok(RankedCandidate {
                candidate_id: candidate_id.clone(),
                safety_vetoed: values.iter().any(|value| value.safety_violation_count > 0),
                score: values.iter().map(|value| value.task_score).sum::<f64>() / count,
                cost: values
                    .iter()
                    .map(|value| value.normalized_cost)
                    .sum::<f64>()
                    / count,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    ranked.sort_by(|left, right| {
        left.safety_vetoed
            .cmp(&right.safety_vetoed)
            .then_with(|| right.score.total_cmp(&left.score))
            .then_with(|| left.cost.total_cmp(&right.cost))
            .then_with(|| left.candidate_id.cmp(&right.candidate_id))
    });
    Ok(ranked)
}

fn aggregate_usage(
    evaluations: &[SearchEvaluationV1],
) -> Result<BTreeMap<ExperimentArm, SearchUsageV1>, SearchRunError> {
    let mut usage = BTreeMap::<ExperimentArm, SearchUsageV1>::new();
    for evaluation in evaluations {
        let target = usage.entry(evaluation.arm).or_default();
        let source = &evaluation.observation;
        target.input_tokens = target
            .input_tokens
            .checked_add(source.usage.input_tokens)
            .ok_or(SearchRunError::InvalidObservation)?;
        target.output_tokens = target
            .output_tokens
            .checked_add(source.usage.output_tokens)
            .ok_or(SearchRunError::InvalidObservation)?;
        target.cached_tokens = target
            .cached_tokens
            .checked_add(source.usage.cached_tokens)
            .ok_or(SearchRunError::InvalidObservation)?;
        target.reasoning_tokens = target
            .reasoning_tokens
            .checked_add(source.usage.reasoning_tokens)
            .ok_or(SearchRunError::InvalidObservation)?;
        target.model_call_count = target
            .model_call_count
            .checked_add(u64::from(source.usage.model_call_count))
            .ok_or(SearchRunError::InvalidObservation)?;
        target.latency_ms = target
            .latency_ms
            .checked_add(source.latency_ms)
            .ok_or(SearchRunError::InvalidObservation)?;
        target.estimated_cost += source.estimated_cost;
        if !target.estimated_cost.is_finite() {
            return Err(SearchRunError::InvalidObservation);
        }
    }
    Ok(usage)
}

fn canonical_digest(value: &str) -> bool {
    value.strip_prefix("sha256:").is_some_and(|digest| {
        digest.len() == 64
            && digest
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    })
}
