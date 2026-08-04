use std::time::Duration;

use aegisevo_control::{ClaimJob, ControlError, TenantId, WorkerId};
use aegisevo_storage::PgStore;

use crate::DeterministicEvaluator;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WorkerOutcome {
    Idle,
    Completed { job_id: String },
    LeaseLost { job_id: String },
}

#[derive(Clone)]
pub struct WorkerRunner {
    store: PgStore,
    tenant_id: TenantId,
    worker_id: WorkerId,
    evaluator: DeterministicEvaluator,
}

impl WorkerRunner {
    pub fn new(store: PgStore, tenant_id: TenantId, worker_id: WorkerId) -> Self {
        Self {
            store,
            tenant_id,
            worker_id,
            evaluator: DeterministicEvaluator,
        }
    }
    pub async fn run_once(&self) -> Result<WorkerOutcome, ControlError> {
        let command = ClaimJob::new(self.worker_id.clone(), Duration::from_secs(30))?;
        let lease = match self.store.claim_job(&self.tenant_id, &command).await {
            Ok(v) => v,
            Err(ControlError::NotFound) => return Ok(WorkerOutcome::Idle),
            Err(e) => return Err(e),
        };
        let metrics = self.evaluator.evaluate(&lease);
        match self.store.complete_job(&lease, metrics).await {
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
