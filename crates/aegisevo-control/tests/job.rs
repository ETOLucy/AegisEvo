use std::time::Duration;

use aegisevo_control::{ClaimJob, ControlError, LeaseToken, WorkerId};

#[test]
fn lease_duration_and_fencing_tokens_are_bounded() {
    let worker = WorkerId::parse("wrk_00000000000000000000000000000001").unwrap();
    assert!(ClaimJob::new(worker.clone(), Duration::from_secs(30)).is_ok());
    assert!(ClaimJob::new(worker, Duration::ZERO).is_err());
    assert_eq!(LeaseToken(u64::MAX).next(), Err(ControlError::LeaseLost));
}
