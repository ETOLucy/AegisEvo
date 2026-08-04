use aegisevo_control::{ControlError, CorrelationId, ExperimentId, TenantId};

#[test]
fn runtime_ids_require_the_right_prefix_and_128_bits() {
    assert!(TenantId::parse("ten_00000000000000000000000000000001").is_ok());
    assert!(ExperimentId::parse("exp_00000000000000000000000000000001").is_ok());
    assert_eq!(
        TenantId::parse("exp_00000000000000000000000000000001"),
        Err(ControlError::InvalidArgument("invalid tenant_id"))
    );
    assert!(CorrelationId::parse("cor_short").is_err());
}
