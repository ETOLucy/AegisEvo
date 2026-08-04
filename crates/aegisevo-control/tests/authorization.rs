use std::collections::BTreeSet;

use aegisevo_control::{ControlError, Principal, PrincipalId, Role, TenantId, TokenFingerprint};

#[test]
fn role_check_is_enforced_inside_control_types() {
    let principal = Principal {
        principal_id: PrincipalId::parse("prn_00000000000000000000000000000001").unwrap(),
        tenant_id: TenantId::parse("ten_00000000000000000000000000000001").unwrap(),
        roles: BTreeSet::from([Role::Viewer]),
        token_fingerprint: TokenFingerprint::parse("a".repeat(64)).unwrap(),
    };

    assert_eq!(
        principal.require(Role::Operator),
        Err(ControlError::PermissionDenied)
    );
    assert_eq!(principal.require(Role::Viewer), Ok(()));
}
