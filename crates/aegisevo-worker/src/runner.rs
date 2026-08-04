use std::time::Duration;

use aegisevo_control::{ClaimJob, ControlError, TenantId, WorkerId};
use aegisevo_protocol::EvaluationObservationV1;
use aegisevo_storage::PgStore;
use async_trait::async_trait;

use crate::{DeterministicEvaluator, HarnessRunner};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WorkerOutcome {
    Idle,
    Completed { job_id: String },
    LeaseLost { job_id: String },
}

#[async_trait]
pub trait EvaluationEngine: Clone + Send + Sync + 'static {
    async fn evaluate_job(
        &self,
        job: &aegisevo_control::LeasedJob,
    ) -> Result<EvaluationObservationV1, ControlError>;
}

#[async_trait]
impl EvaluationEngine for DeterministicEvaluator {
    async fn evaluate_job(
        &self,
        job: &aegisevo_control::LeasedJob,
    ) -> Result<EvaluationObservationV1, ControlError> {
        Ok(self.evaluate(job))
    }
}

#[async_trait]
impl EvaluationEngine for HarnessRunner {
    async fn evaluate_job(
        &self,
        job: &aegisevo_control::LeasedJob,
    ) -> Result<EvaluationObservationV1, ControlError> {
        self.evaluate_leased(job).await
    }
}

#[derive(Clone)]
pub struct WorkerRunner<E = DeterministicEvaluator> {
    store: PgStore,
    tenant_id: TenantId,
    worker_id: WorkerId,
    evaluator: E,
}

impl WorkerRunner<DeterministicEvaluator> {
    pub fn new(store: PgStore, tenant_id: TenantId, worker_id: WorkerId) -> Self {
        Self {
            store,
            tenant_id,
            worker_id,
            evaluator: DeterministicEvaluator,
        }
    }
}

impl<E: EvaluationEngine> WorkerRunner<E> {
    pub fn with_evaluator(
        store: PgStore,
        tenant_id: TenantId,
        worker_id: WorkerId,
        evaluator: E,
    ) -> Self {
        Self {
            store,
            tenant_id,
            worker_id,
            evaluator,
        }
    }

    pub async fn run_once(&self) -> Result<WorkerOutcome, ControlError> {
        let command = ClaimJob::new(self.worker_id.clone(), Duration::from_secs(30))?;
        let lease = match self.store.claim_job(&self.tenant_id, &command).await {
            Ok(v) => v,
            Err(ControlError::NotFound) => return Ok(WorkerOutcome::Idle),
            Err(e) => return Err(e),
        };
        let observation = self.evaluator.evaluate_job(&lease).await?;
        match self.store.complete_job(&lease, &observation).await {
            Ok(_) => Ok(WorkerOutcome::Completed {
                job_id: lease.job_id.to_string(),
            }),
            Err(ControlError::LeaseLost) => Ok(WorkerOutcome::LeaseLost {
                job_id: lease.job_id.to_string(),
            }),
            Err(e) => Err(e),
        }
    }
}
