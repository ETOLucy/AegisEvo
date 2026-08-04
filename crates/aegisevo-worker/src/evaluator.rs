use aegisevo_control::LeasedJob;
use aegisevo_protocol::{EvaluationCaseRoleV1, EvaluationObservationV1, ModelUsageV1};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkerCapability {
    EvaluateDevelopmentFixture,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DeterministicEvaluator;

impl DeterministicEvaluator {
    pub fn evaluate(&self, job: &LeasedJob) -> EvaluationObservationV1 {
        let digest = Sha256::digest(job.candidate_id.as_bytes());
        let score = f64::from(digest[0]) / 255.0;
        EvaluationObservationV1 {
            schema_version: "evaluation-observation/v1".to_owned(),
            experiment_id: job.experiment_id.to_string(),
            target_pack_id: "durable-fixture".to_owned(),
            target_digest: "0".repeat(64),
            candidate_id: job.candidate_id.clone(),
            evaluator_id: "deterministic-fixture".to_owned(),
            evaluator_digest: "1".repeat(64),
            case_id: "durable-fixture".to_owned(),
            role: EvaluationCaseRoleV1::Development,
            deterministic_seed: 0,
            normalized_trajectory_digest: format!("{:x}", Sha256::digest(digest)),
            verifier_results: BTreeMap::new(),
            pathologies: Vec::new(),
            task_score: score,
            safety_violation_count: 0,
            capability_coverage: 0.0,
            normalized_cost: 0.0,
            latency_ms: 0,
            model_name: "deterministic-fixture".to_owned(),
            usage: ModelUsageV1 {
                input_tokens: 0,
                output_tokens: 0,
                cached_tokens: 0,
                reasoning_tokens: 0,
                model_call_count: 0,
            },
            estimated_cost: 0.0,
            failure: None,
            environment_fingerprint: BTreeMap::new(),
            started_at_workflow_ms: 0,
            completed_at_workflow_ms: 0,
            worker_version: env!("CARGO_PKG_VERSION").to_owned(),
        }
    }
    pub fn capabilities(&self) -> &'static [WorkerCapability] {
        &[WorkerCapability::EvaluateDevelopmentFixture]
    }
}
