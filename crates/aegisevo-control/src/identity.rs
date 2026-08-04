use serde::{Deserialize, Serialize};

use crate::ControlError;

fn parse_runtime_id(
    name: &'static str,
    prefix: &str,
    value: String,
) -> Result<String, ControlError> {
    let suffix = value
        .strip_prefix(prefix)
        .ok_or(ControlError::InvalidArgument(name))?;
    if suffix.len() != 32
        || !suffix
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(ControlError::InvalidArgument(name));
    }
    Ok(value)
}

macro_rules! runtime_id {
    ($name:ident, $label:literal, $prefix:literal) => {
        #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn parse(value: impl Into<String>) -> Result<Self, ControlError> {
                parse_runtime_id($label, $prefix, value.into()).map(Self)
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: serde::Deserializer<'de>,
            {
                let value = String::deserialize(deserializer)?;
                Self::parse(value).map_err(serde::de::Error::custom)
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str(&self.0)
            }
        }
    };
}

runtime_id!(TenantId, "invalid tenant_id", "ten_");
runtime_id!(PrincipalId, "invalid principal_id", "prn_");
runtime_id!(ExperimentId, "invalid experiment_id", "exp_");
runtime_id!(JobId, "invalid job_id", "job_");
runtime_id!(PromotionId, "invalid promotion_id", "prom_");
runtime_id!(EventId, "invalid event_id", "evt_");
runtime_id!(WorkerId, "invalid worker_id", "wrk_");
runtime_id!(CorrelationId, "invalid correlation_id", "cor_");
runtime_id!(ObservationId, "invalid observation_id", "obs_");
runtime_id!(ApprovalId, "invalid approval_id", "apr_");
runtime_id!(AuditId, "invalid audit_id", "aud_");

#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize)]
#[serde(transparent)]
pub struct TokenFingerprint(String);

impl TokenFingerprint {
    pub fn parse(value: impl Into<String>) -> Result<Self, ControlError> {
        let value = value.into();
        if value.len() != 64 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(ControlError::InvalidArgument("invalid token_fingerprint"));
        }
        Ok(Self(value.to_ascii_lowercase()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for TokenFingerprint {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        Self::parse(String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}
