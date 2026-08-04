use aegisevo_control::LeasedJob;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkerCapability {
    EvaluateDevelopmentFixture,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DeterministicEvaluator;

impl DeterministicEvaluator {
    pub fn evaluate(&self, job: &LeasedJob) -> Value {
        let digest = Sha256::digest(job.candidate_id.as_bytes());
        let score = f64::from(digest[0]) / 255.0;
        json!({"schema_version":"1","case_id":"durable-fixture","task_score":score,"safety_violation_count":0})
    }
    pub fn capabilities(&self) -> &'static [WorkerCapability] {
        &[WorkerCapability::EvaluateDevelopmentFixture]
    }
}
