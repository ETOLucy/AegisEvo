use aegisevo_domain::canonical_json;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{ControlError, CorrelationId, Principal};

const MAX_STORED_RESPONSE_BYTES: usize = 64 * 1024;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct IdempotencyKey(String);

impl IdempotencyKey {
    pub fn parse(value: impl Into<String>) -> Result<Self, ControlError> {
        let value = value.into();
        if value.is_empty()
            || value.len() > 128
            || !value.bytes().all(|byte| (0x21..=0x7e).contains(&byte))
        {
            return Err(ControlError::InvalidArgument("invalid idempotency key"));
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct RouteId(String);

impl RouteId {
    pub fn parse(value: impl Into<String>) -> Result<Self, ControlError> {
        let value = value.into();
        if value.is_empty()
            || value.len() > 128
            || !value.bytes().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(&byte)
            })
        {
            return Err(ControlError::InvalidArgument("invalid route_id"));
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequestDigest(String);

impl RequestDigest {
    pub fn for_json<T: Serialize>(value: &T) -> Result<Self, ControlError> {
        let bytes =
            canonical_json(value).map_err(|_| ControlError::InvalidArgument("invalid JSON"))?;
        Ok(Self(hex::encode(Sha256::digest(bytes))))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommandContext {
    pub principal: Principal,
    pub route_id: RouteId,
    pub idempotency_key: IdempotencyKey,
    pub correlation_id: CorrelationId,
    pub request_digest: RequestDigest,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredCommandResponse {
    pub status: u16,
    pub body: serde_json::Value,
}

impl StoredCommandResponse {
    pub fn new(status: u16, body: serde_json::Value) -> Result<Self, ControlError> {
        let response = Self { status, body };
        let size = serde_json::to_vec(&response)
            .map_err(|_| ControlError::Internal)?
            .len();
        if size > MAX_STORED_RESPONSE_BYTES {
            return Err(ControlError::InvalidArgument(
                "stored response exceeds 64 KiB",
            ));
        }
        Ok(response)
    }
}
