use aegisevo_control::{ExperimentId, JobId, LeaseToken, LeasedJob, TenantId, WorkerId};
use aegisevo_worker::{DeterministicEvaluator, WorkerCapability};
use time::OffsetDateTime;

#[test]
fn evaluator_is_deterministic_and_has_no_promotion_capability() {
    let lease = LeasedJob {
        tenant_id: TenantId::parse("ten_00000000000000000000000000000001").unwrap(),
        job_id: JobId::parse("job_00000000000000000000000000000001").unwrap(),
        experiment_id: ExperimentId::parse("exp_00000000000000000000000000000001").unwrap(),
        candidate_id: format!("cand_{}", "a".repeat(64)),
        worker_id: WorkerId::parse("wrk_00000000000000000000000000000001").unwrap(),
        fencing_token: LeaseToken(1),
        version: 1,
        lease_expires_at: OffsetDateTime::UNIX_EPOCH,
    };
    let evaluator = DeterministicEvaluator;
    assert_eq!(evaluator.evaluate(&lease), evaluator.evaluate(&lease));
    assert_eq!(
        evaluator.capabilities(),
        &[WorkerCapability::EvaluateDevelopmentFixture]
    );
}
