use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{ControlError, PrincipalId, TenantId, TokenFingerprint};

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Viewer,
    Operator,
    Evaluator,
    Approver,
    ReleaseManager,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Principal {
    pub principal_id: PrincipalId,
    pub tenant_id: TenantId,
    pub roles: BTreeSet<Role>,
    pub token_fingerprint: TokenFingerprint,
}

impl Principal {
    pub fn require(&self, role: Role) -> Result<(), ControlError> {
        self.roles
            .contains(&role)
            .then_some(())
            .ok_or(ControlError::PermissionDenied)
    }
}
