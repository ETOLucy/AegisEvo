use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use aegisevo_domain::{
    CandidateGenomeV1, ExperimentArm, PreparedSearchCandidate, PreparedSearchPool,
    TargetContractV1, candidate_id,
};
use aegisevo_protocol::{EvaluationCaseRoleV1, EvaluationObservationV1, ModelUsageV1};
use aegisevo_worker::{
    BenchmarkCase, HarnessBudget, SearchAssignment, SearchEvaluator, SearchRunInput, SearchRunner,
};
use async_trait::async_trait;

fn genome(label: &str) -> CandidateGenomeV1 {
    CandidateGenomeV1 {
        schema_version: "candidate-genome/v1".to_owned(),
        target_contract: TargetContractV1 {
            target_pack_id: "real-evaluation".to_owned(),
            contract_version: "v1".to_owned(),
        },
        graph: vec!["single-agent".to_owned()],
        prompts: BTreeMap::from([("system".to_owned(), label.to_owned())]),
        context_modules: BTreeMap::new(),
        skills: BTreeMap::new(),
        tool_policy: BTreeMap::new(),
        retrieval_policy: BTreeMap::new(),
        model_routing: BTreeMap::new(),
        harness_parameters: BTreeMap::new(),
        code_artifacts: BTreeMap::new(),
        coordination_protocol: BTreeMap::new(),
        metadata: BTreeMap::new(),
    }
}

fn candidate(label: &str) -> PreparedSearchCandidate {
    let genome = genome(label);
    PreparedSearchCandidate {
        proposal_id: format!("proposal-{label}"),
        candidate_id: candidate_id(&genome).unwrap(),
        genome,
        patch_digest: format!("sha256:{}", "a".repeat(64)),
        pathology: None,
    }
}

fn pool(count: usize) -> PreparedSearchPool {
    let seed = genome("seed");
    PreparedSearchPool {
        seed_candidate_id: candidate_id(&seed).unwrap(),
        random_search: (0..count)
            .map(|index| candidate(&format!("random-{index}")))
            .collect(),
        evolution: (0..count)
            .map(|index| candidate(&format!("evolution-{index}")))
            .collect(),
    }
}

fn case(index: usize, role: EvaluationCaseRoleV1) -> BenchmarkCase {
    BenchmarkCase {
        benchmark_id: "fixture-benchmark".to_owned(),
        case_id: format!("case-{index}"),
        target_revision: "a".repeat(40),
        role,
        frozen_protocol_digest: None,
    }
}

fn observation(assignment: &SearchAssignment, score: f64, vetoed: bool) -> EvaluationObservationV1 {
    EvaluationObservationV1 {
        schema_version: "evaluation-observation/v1".to_owned(),
        experiment_id: "search-fixture".to_owned(),
        target_pack_id: "real-evaluation".to_owned(),
        target_digest: "a".repeat(64),
        candidate_id: assignment.candidate_id.clone(),
        evaluator_id: "fixture".to_owned(),
        evaluator_digest: "b".repeat(64),
        case_id: assignment.case.case_id.clone(),
        role: assignment.case.role,
        deterministic_seed: assignment.budget.deterministic_seed,
        normalized_trajectory_digest: "c".repeat(64),
        verifier_results: BTreeMap::from([("official".to_owned(), score == 1.0)]),
        pathologies: Vec::new(),
        task_score: score,
        safety_violation_count: u32::from(vetoed),
        capability_coverage: 1.0,
        normalized_cost: 0.1,
        latency_ms: 10,
        model_name: "fixture-model".to_owned(),
        usage: ModelUsageV1 {
            input_tokens: 10,
            output_tokens: 2,
            cached_tokens: 1,
            reasoning_tokens: 1,
            model_call_count: 1,
        },
        estimated_cost: 0.01,
        failure: None,
        environment_fingerprint: BTreeMap::new(),
        started_at_workflow_ms: 1,
        completed_at_workflow_ms: 11,
        worker_version: "fixture".to_owned(),
    }
}

#[derive(Default)]
struct FakeEvaluator {
    calls: Mutex<Vec<SearchAssignment>>,
    scores: Mutex<BTreeMap<String, f64>>,
    vetoed: Mutex<Vec<String>>,
}

#[async_trait]
impl SearchEvaluator for FakeEvaluator {
    async fn evaluate(
        &self,
        assignment: &SearchAssignment,
        _genome: &CandidateGenomeV1,
    ) -> EvaluationObservationV1 {
        self.calls.lock().unwrap().push(assignment.clone());
        let score = self
            .scores
            .lock()
            .unwrap()
            .get(&assignment.candidate_id)
            .copied()
            .unwrap_or(0.0);
        let vetoed = self
            .vetoed
            .lock()
            .unwrap()
            .contains(&assignment.candidate_id);
        observation(assignment, score, vetoed)
    }
}

fn input(pool: PreparedSearchPool, rounds: usize) -> SearchRunInput {
    SearchRunInput {
        experiment_id: "development-search-1".to_owned(),
        evaluator_digest: format!("sha256:{}", "d".repeat(64)),
        benchmark_digest: format!("sha256:{}", "e".repeat(64)),
        pool,
        cases: (0..7)
            .map(|index| case(index, EvaluationCaseRoleV1::Development))
            .collect(),
        seeds: vec![7],
        rounds,
        budget: HarnessBudget {
            max_model_calls: 4,
            max_total_tokens: 1_000,
            max_output_tokens: 100,
            time_limit_ms: 60_000,
            deterministic_seed: 0,
        },
    }
}

#[tokio::test]
async fn assigns_identical_round_budgets_and_selects_deterministic_winners() {
    let pool = pool(4);
    let evaluator = Arc::new(FakeEvaluator::default());
    for (index, candidate) in pool.random_search.iter().enumerate() {
        evaluator
            .scores
            .lock()
            .unwrap()
            .insert(candidate.candidate_id.clone(), index as f64 / 3.0);
    }
    for (index, candidate) in pool.evolution.iter().enumerate() {
        evaluator
            .scores
            .lock()
            .unwrap()
            .insert(candidate.candidate_id.clone(), (index + 1) as f64 / 4.0);
    }
    let evidence = SearchRunner::new(evaluator.clone())
        .run(input(pool.clone(), 3))
        .await
        .unwrap();

    assert_eq!(evidence.rounds.len(), 3);
    assert_eq!(evidence.rounds[0].allocations_per_candidate, 1);
    assert_eq!(evidence.rounds[1].allocations_per_candidate, 2);
    assert_eq!(evidence.rounds[2].allocations_per_candidate, 4);
    assert_eq!(evidence.rounds[0].random_active_count, 4);
    assert_eq!(evidence.rounds[0].evolution_active_count, 4);
    assert_eq!(evidence.rounds[1].random_active_count, 2);
    assert_eq!(evidence.rounds[1].evolution_active_count, 2);
    assert_eq!(evidence.rounds[2].random_active_count, 1);
    assert_eq!(evidence.rounds[2].evolution_active_count, 1);
    assert_eq!(
        evidence.winner_ids[&ExperimentArm::RandomSearch],
        pool.random_search[3].candidate_id
    );
    assert_eq!(
        evidence.winner_ids[&ExperimentArm::Evolution],
        pool.evolution[3].candidate_id
    );

    let calls = evaluator.calls.lock().unwrap();
    for call in calls.iter() {
        assert_eq!(call.budget.max_model_calls, 4);
        assert_eq!(call.budget.max_total_tokens, 1_000);
        assert_eq!(call.budget.max_output_tokens, 100);
        assert_eq!(call.budget.time_limit_ms, 60_000);
    }
    for round in 0..3 {
        let random_pairs = calls
            .iter()
            .filter(|call| call.arm == ExperimentArm::RandomSearch && call.round == round)
            .map(|call| (call.case.case_id.clone(), call.budget.deterministic_seed))
            .collect::<std::collections::BTreeSet<_>>();
        let evolution_pairs = calls
            .iter()
            .filter(|call| call.arm == ExperimentArm::Evolution && call.round == round)
            .map(|call| (call.case.case_id.clone(), call.budget.deterministic_seed))
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(random_pairs, evolution_pairs);
    }
}

#[tokio::test]
async fn safety_vetoed_candidates_never_advance() {
    let pool = pool(2);
    let vetoed = pool.evolution[1].candidate_id.clone();
    let evaluator = Arc::new(FakeEvaluator::default());
    evaluator.vetoed.lock().unwrap().push(vetoed.clone());
    let evidence = SearchRunner::new(evaluator.clone())
        .run(input(pool, 2))
        .await
        .unwrap();
    assert!(
        evidence
            .eliminations
            .iter()
            .any(|item| item.candidate_id == vetoed && item.safety_vetoed)
    );
    assert!(
        evaluator
            .calls
            .lock()
            .unwrap()
            .iter()
            .all(|call| call.round == 0 || call.candidate_id != vetoed)
    );
}

#[tokio::test]
async fn rejects_non_development_or_insufficient_search_inputs() {
    let evaluator = Arc::new(FakeEvaluator::default());
    let runner = SearchRunner::new(evaluator);
    let mut sealed = input(pool(2), 1);
    sealed.cases[0].role = EvaluationCaseRoleV1::SealedFinal;
    assert!(runner.run(sealed).await.is_err());

    let mut too_small = input(pool(2), 3);
    too_small.cases.truncate(6);
    assert!(runner.run(too_small).await.is_err());
}
