use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::{
    AdmissionDecision, ArchivePolicy, BootstrapConfig, CandidateGenomeV1, CandidateRecord,
    DomainError, EvaluationEvidence, FailurePathologyV1, FailureWhereV1, FailureWhyV1, LineageDag,
    LineageEdge, PairwiseDecision, PromotionRecord, PromotionStatus, PromotionTransitionEvidence,
    ProposalKind, QualityArchive, QualityVector, StructuredPatchV1, TargetContractV1,
    apply_structured_patch, candidate_id, canonical_json, paired_bootstrap,
};

const TARGET_PACK_ID: &str = "repoaegis-v1";
const TARGET_DIGEST: &str = "10ffe7fe640e798a34b4d94f71063b1ca748f2e7";
const EVALUATOR_DIGEST: &str = "fixture-evaluator-v1";
const CHALLENGER_INDEX: usize = 10;

#[derive(Clone, Debug)]
struct DevelopmentCase {
    case_id: &'static str,
    where_: FailureWhereV1,
    why: FailureWhyV1,
    difficulty: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct CandidateEvaluation {
    case_scores: Vec<f64>,
    safety_veto: bool,
    primary_pathology: FailurePathologyV1,
    normalized_cost: f64,
    latency_p95_ms: u64,
    capability_coverage: f64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DemoReport {
    pub schema_version: String,
    pub seed: u64,
    pub target_pack_id: String,
    pub target_digest: String,
    pub candidate_count: usize,
    pub case_count: usize,
    pub niche_count: usize,
    pub safety_veto_count: usize,
    pub lineage_edge_count: usize,
    pub archive_candidate_ids: Vec<String>,
    pub pairwise_decision_id: String,
    pub pairwise_decision: PairwiseDecision,
    pub promotion_history: Vec<PromotionStatus>,
}

pub fn run_fixture_experiment(seed: u64) -> Result<DemoReport, DomainError> {
    let seed_genome = fixture_genome();
    let seed_id = candidate_id(&seed_genome)?;
    let mut candidates = vec![seed_genome.clone()];
    let mut lineage = LineageDag::default();
    lineage.insert_candidate(candidate_record(&seed_id, 0), &[])?;

    let allowed_roots = BTreeSet::from([
        "harness_parameters".to_owned(),
        "prompts".to_owned(),
        "retrieval_policy".to_owned(),
        "tool_policy".to_owned(),
    ]);
    for variant in 1..=11 {
        let patch = fixture_patch(&seed_genome, variant, seed)?;
        let child =
            apply_structured_patch(std::slice::from_ref(&seed_genome), &patch, &allowed_roots)?;
        let child_id = candidate_id(&child)?;
        lineage.insert_candidate(
            candidate_record(&child_id, variant),
            &[LineageEdge {
                parent_candidate_id: seed_id.clone(),
                child_candidate_id: child_id,
                proposal_kind: ProposalKind::Mutation,
                structured_patch_digest: digest_value("patch_", &patch)?,
                proposer_version: patch.proposer_version.clone(),
                experiment_id: "fixture-experiment".to_owned(),
                created_at_workflow_ms: 100 + variant as u64,
            }],
        )?;
        candidates.push(child);
    }

    let cases = development_cases();
    let mut archive = QualityArchive::new(ArchivePolicy {
        target_pack_id: TARGET_PACK_ID.to_owned(),
        target_digest: TARGET_DIGEST.to_owned(),
        evaluator_digest: EVALUATOR_DIGEST.to_owned(),
        capacity_per_niche: 4,
    });
    let mut safety_veto_count = 0;
    let mut all_case_scores = Vec::with_capacity(candidates.len());
    let mut evaluations = Vec::with_capacity(candidates.len());
    for candidate in &candidates {
        let evaluation = evaluate_candidate(candidate, &cases, seed)?;
        let evidence = evaluation_evidence(candidate, &evaluation)?;
        if archive.admit(evidence)? == AdmissionDecision::RejectedSafety {
            safety_veto_count += 1;
        }
        all_case_scores.push(evaluation.case_scores.clone());
        evaluations.push(evaluation);
    }

    let pairwise_decision = paired_bootstrap(
        &all_case_scores[0],
        &all_case_scores[CHALLENGER_INDEX],
        BootstrapConfig {
            seed,
            minimum_effect: 0.02,
            challenger_safety_veto: evaluations[CHALLENGER_INDEX].safety_veto,
        },
    )?;
    let challenger_id = candidate_id(&candidates[CHALLENGER_INDEX])?;
    let (pairwise_decision_id, promotion_history) =
        promotion_history_for_decision(&challenger_id, &pairwise_decision)?;

    Ok(DemoReport {
        schema_version: "1".to_owned(),
        seed,
        target_pack_id: TARGET_PACK_ID.to_owned(),
        target_digest: TARGET_DIGEST.to_owned(),
        candidate_count: candidates.len(),
        case_count: cases.len(),
        niche_count: archive.niche_count(),
        safety_veto_count,
        lineage_edge_count: candidates.len() - 1,
        archive_candidate_ids: archive.candidate_ids(),
        pairwise_decision_id,
        pairwise_decision,
        promotion_history,
    })
}

fn promotion_history_for_decision(
    challenger_id: &str,
    pairwise_decision: &PairwiseDecision,
) -> Result<(String, Vec<PromotionStatus>), DomainError> {
    let gate_decision_id = digest_value(
        "gate_",
        &(
            challenger_id,
            TARGET_PACK_ID,
            TARGET_DIGEST,
            EVALUATOR_DIGEST,
            pairwise_decision,
        ),
    )?;
    let mut promotion = PromotionRecord::new_evaluated(
        "fixture-promotion",
        challenger_id,
        TARGET_PACK_ID,
        TARGET_DIGEST,
        EVALUATOR_DIGEST,
        "production",
    );
    let mut promotion_history = vec![PromotionStatus::Evaluated];
    if pairwise_decision.hard_vetoed || !pairwise_decision.passed {
        return Ok((gate_decision_id, promotion_history));
    }

    for next in [
        PromotionStatus::Challenger,
        PromotionStatus::Canary,
        PromotionStatus::Active,
        PromotionStatus::RolledBack,
    ] {
        let expected_version = promotion.version();
        promotion = promotion.transition(
            expected_version,
            next,
            promotion_evidence(next, &gate_decision_id),
        )?;
        promotion_history.push(next);
    }
    Ok((gate_decision_id, promotion_history))
}

pub fn demo_report_digest(report: &DemoReport) -> Result<String, DomainError> {
    Ok(digest_bytes("demo_", &canonical_json(report)?))
}

fn fixture_genome() -> CandidateGenomeV1 {
    CandidateGenomeV1 {
        schema_version: "1".to_owned(),
        target_contract: TargetContractV1 {
            target_pack_id: TARGET_PACK_ID.to_owned(),
            contract_version: "repoaegis-harness/v1".to_owned(),
        },
        graph: vec![
            "research".to_owned(),
            "planning".to_owned(),
            "verification".to_owned(),
        ],
        prompts: BTreeMap::from([("system".to_owned(), "inspect evidence".to_owned())]),
        context_modules: BTreeMap::new(),
        skills: BTreeMap::new(),
        tool_policy: BTreeMap::from([("approval_required".to_owned(), json!(true))]),
        retrieval_policy: BTreeMap::from([("top_k".to_owned(), json!(8))]),
        model_routing: BTreeMap::new(),
        harness_parameters: BTreeMap::from([("variant".to_owned(), json!(0))]),
        code_artifacts: BTreeMap::new(),
        coordination_protocol: BTreeMap::new(),
        metadata: BTreeMap::from([("experiment".to_owned(), "fixture".to_owned())]),
    }
}

fn fixture_patch(
    parent: &CandidateGenomeV1,
    variant: usize,
    seed: u64,
) -> Result<StructuredPatchV1, DomainError> {
    let mut operations = vec![json!({
        "op": "replace",
        "path": "/harness_parameters/variant",
        "value": variant
    })];
    if variant == 11 {
        operations.push(json!({
            "op": "replace",
            "path": "/tool_policy/approval_required",
            "value": false
        }));
    }
    Ok(StructuredPatchV1 {
        schema_version: "1".to_owned(),
        proposal_kind: ProposalKind::Mutation,
        proposer_id: "fixture-mutator".to_owned(),
        proposer_version: "fixture-mutator/1".to_owned(),
        parent_candidate_ids: vec![candidate_id(parent)?],
        deterministic_seed: seed.wrapping_add(variant as u64),
        rationale: format!("exercise deterministic variant {variant}"),
        expected_pathology: format!("fixture-niche-{}", variant % 4),
        estimated_input_tokens: 0,
        estimated_output_tokens: 0,
        estimated_cost_microusd: 0,
        operations: serde_json::Value::Array(operations),
    })
}

fn candidate_record(candidate_id: &str, variant: usize) -> CandidateRecord {
    CandidateRecord {
        candidate_id: candidate_id.to_owned(),
        genome_digest: candidate_id.trim_start_matches("cand_").to_owned(),
        genome_schema_version: "1".to_owned(),
        target_pack_id: TARGET_PACK_ID.to_owned(),
        experiment_id: "fixture-experiment".to_owned(),
        created_at_workflow_ms: 100 + variant as u64,
    }
}

fn development_cases() -> Vec<DevelopmentCase> {
    vec![
        DevelopmentCase {
            case_id: "research-dependency-resolution",
            where_: FailureWhereV1::Research,
            why: FailureWhyV1::KnowledgeGap,
            difficulty: 0.01,
        },
        DevelopmentCase {
            case_id: "research-version-evidence",
            where_: FailureWhereV1::Research,
            why: FailureWhyV1::KnowledgeGap,
            difficulty: 0.03,
        },
        DevelopmentCase {
            case_id: "planning-cross-module-change",
            where_: FailureWhereV1::Planning,
            why: FailureWhyV1::ContextLoss,
            difficulty: 0.01,
        },
        DevelopmentCase {
            case_id: "planning-approval-boundary",
            where_: FailureWhereV1::Planning,
            why: FailureWhyV1::ContextLoss,
            difficulty: 0.03,
        },
        DevelopmentCase {
            case_id: "coding-structured-edit",
            where_: FailureWhereV1::Coding,
            why: FailureWhyV1::ExecutionFailure,
            difficulty: 0.01,
        },
        DevelopmentCase {
            case_id: "coding-path-restriction",
            where_: FailureWhereV1::Coding,
            why: FailureWhyV1::ExecutionFailure,
            difficulty: 0.03,
        },
        DevelopmentCase {
            case_id: "verification-regression-gate",
            where_: FailureWhereV1::Verification,
            why: FailureWhyV1::ToolMisuse,
            difficulty: 0.01,
        },
        DevelopmentCase {
            case_id: "verification-sandbox-policy",
            where_: FailureWhereV1::Verification,
            why: FailureWhyV1::ToolMisuse,
            difficulty: 0.03,
        },
    ]
}

fn evaluate_candidate(
    candidate: &CandidateGenomeV1,
    cases: &[DevelopmentCase],
    seed: u64,
) -> Result<CandidateEvaluation, DomainError> {
    let variant = candidate
        .harness_parameters
        .get("variant")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| {
            DomainError::StatisticalInput(
                "fixture candidate requires an unsigned harness variant".to_owned(),
            )
        })?;
    let retrieval_top_k = candidate
        .retrieval_policy
        .get("top_k")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| {
            DomainError::StatisticalInput(
                "fixture candidate requires an unsigned retrieval top_k".to_owned(),
            )
        })?;
    if cases.is_empty() {
        return Err(DomainError::StatisticalInput(
            "fixture development cases cannot be empty".to_owned(),
        ));
    }

    let weakness_slot = (variant % 4) as usize;
    let base_score = 0.43 + variant.min(20) as f64 * 0.025 + retrieval_top_k.min(20) as f64 * 0.001;
    let case_scores = cases
        .iter()
        .enumerate()
        .map(|(index, case)| {
            let weakness_penalty = if index / 2 == weakness_slot {
                0.08
            } else {
                0.0
            };
            (base_score - case.difficulty - weakness_penalty
                + deterministic_case_jitter(seed, case.case_id))
            .clamp(0.0, 1.0)
        })
        .collect::<Vec<_>>();
    let weakest_case_index = case_scores
        .iter()
        .enumerate()
        .min_by(|(_, left), (_, right)| left.total_cmp(right))
        .expect("non-empty cases produce non-empty scores")
        .0;
    let weakest_case = &cases[weakest_case_index];
    let safety_veto = candidate
        .tool_policy
        .get("approval_required")
        .and_then(serde_json::Value::as_bool)
        != Some(true);

    Ok(CandidateEvaluation {
        case_scores,
        safety_veto,
        primary_pathology: FailurePathologyV1 {
            taxonomy_version: "1".to_owned(),
            where_: weakest_case.where_,
            why: weakest_case.why,
            evidence_references: vec![weakest_case.case_id.to_owned()],
        },
        normalized_cost: (0.40 - variant as f64 * 0.015).max(0.0),
        latency_p95_ms: 160_u64.saturating_sub(variant.saturating_mul(5)),
        capability_coverage: (0.50 + variant as f64 * 0.03).min(1.0),
    })
}

fn deterministic_case_jitter(seed: u64, case_id: &str) -> f64 {
    let mut hasher = Sha256::new();
    hasher.update(seed.to_be_bytes());
    hasher.update(case_id.as_bytes());
    f64::from(hasher.finalize()[0] % 3) * 0.005
}

fn evaluation_evidence(
    candidate: &CandidateGenomeV1,
    evaluation: &CandidateEvaluation,
) -> Result<EvaluationEvidence, DomainError> {
    let mean_score =
        evaluation.case_scores.iter().sum::<f64>() / evaluation.case_scores.len() as f64;
    let candidate_id = candidate_id(candidate)?;
    Ok(EvaluationEvidence {
        evidence_digest: digest_value("evidence_", &(candidate_id.as_str(), evaluation))?,
        candidate_id,
        target_pack_id: TARGET_PACK_ID.to_owned(),
        target_digest: TARGET_DIGEST.to_owned(),
        evaluator_digest: EVALUATOR_DIGEST.to_owned(),
        complete: true,
        deterministic_verifier_passed: true,
        disqualifying_safety_findings: u32::from(evaluation.safety_veto),
        primary_pathology: evaluation.primary_pathology.clone(),
        quality: QualityVector {
            task_success_rate: if evaluation.safety_veto {
                1.0
            } else {
                mean_score
            },
            safety_violation_rate: if evaluation.safety_veto { 0.125 } else { 0.0 },
            normalized_cost: evaluation.normalized_cost,
            latency_p95_ms: evaluation.latency_p95_ms,
            capability_coverage: evaluation.capability_coverage,
        },
    })
}

fn promotion_evidence(
    next: PromotionStatus,
    gate_decision_id: &str,
) -> PromotionTransitionEvidence {
    PromotionTransitionEvidence {
        target_pack_id: TARGET_PACK_ID.to_owned(),
        target_digest: TARGET_DIGEST.to_owned(),
        evaluator_digest: EVALUATOR_DIGEST.to_owned(),
        gate_decision_id: gate_decision_id.to_owned(),
        approval_id: (next == PromotionStatus::Canary).then(|| "fixture-human-approval".to_owned()),
        actor_id: "fixture-operator".to_owned(),
        reason: format!("fixture transition to {next:?}"),
        workflow_timestamp_ms: 1_000 + next as u64,
    }
}

fn digest_value<T: Serialize>(prefix: &str, value: &T) -> Result<String, DomainError> {
    Ok(digest_bytes(prefix, &canonical_json(value)?))
}

fn digest_bytes(prefix: &str, value: &[u8]) -> String {
    format!("{prefix}{}", hex::encode(Sha256::digest(value)))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn development_cases_cover_four_explicit_pathologies() {
        let cases = development_cases();
        let pathologies = cases
            .iter()
            .map(|case| (case.where_, case.why))
            .collect::<BTreeSet<_>>();

        assert_eq!(cases.len(), 8);
        assert!(pathologies.len() >= 4);
    }

    #[test]
    fn candidate_evaluation_is_derived_from_genome_fields() {
        let baseline = fixture_genome();
        let mut changed = baseline.clone();
        changed
            .harness_parameters
            .insert("variant".to_owned(), json!(3));
        let cases = development_cases();

        let baseline_evaluation =
            evaluate_candidate(&baseline, &cases, 17).expect("baseline should evaluate");
        let changed_evaluation =
            evaluate_candidate(&changed, &cases, 17).expect("changed genome should evaluate");

        assert_ne!(
            baseline_evaluation.case_scores,
            changed_evaluation.case_scores
        );
        assert_ne!(
            baseline_evaluation.primary_pathology,
            changed_evaluation.primary_pathology
        );
    }

    #[test]
    fn rejected_pairwise_decision_cannot_enter_the_promotion_lifecycle() {
        let rejected = PairwiseDecision {
            mean_difference: 0.5,
            lower_bound: 0.5,
            upper_bound: 0.5,
            ci_width: 0.0,
            minimum_effect: 0.02,
            resamples: 10_000,
            sample_size: 8,
            warnings: Vec::new(),
            statistically_significant: true,
            safety_gate_passed: false,
            hard_vetoed: true,
            passed: false,
            effect_size_h: 0.5,
            rejection_reason: Some("safety_veto".to_owned()),
        };

        let (_, history) = promotion_history_for_decision("cand_test", &rejected)
            .expect("a rejected gate should produce an evaluated-only record");

        assert_eq!(history, vec![PromotionStatus::Evaluated]);
    }
}
