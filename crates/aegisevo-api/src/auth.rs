use aegisevo_control::{ControlError, IdSource, Principal, RandomIdSource};
use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::{ApiState, Problem};

#[derive(Clone, Default)]
pub struct LocalTokenAuthenticator {
    entries: Vec<([u8; 32], Principal)>,
}

impl LocalTokenAuthenticator {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn from_digest_hex(entries: Vec<(String, Principal)>) -> Result<Self, ControlError> {
        let mut parsed = Vec::with_capacity(entries.len());
        for (digest, principal) in entries {
            let bytes = hex::decode(digest)
                .map_err(|_| ControlError::InvalidArgument("invalid token digest"))?;
            let digest: [u8; 32] = bytes
                .try_into()
                .map_err(|_| ControlError::InvalidArgument("invalid token digest"))?;
            parsed.push((digest, principal));
        }
        Ok(Self { entries: parsed })
    }

    fn authenticate(&self, bearer: &str) -> Option<Principal> {
        let candidate = Sha256::digest(bearer.as_bytes());
        let mut found = None;
        for (digest, principal) in &self.entries {
            if bool::from(candidate.as_slice().ct_eq(digest)) {
                found = Some(principal.clone());
            }
        }
        found
    }
}

pub async fn authenticate(
    State(state): State<ApiState>,
    mut request: Request,
    next: Next,
) -> Result<Response, Problem> {
    let correlation = RandomIdSource.correlation_id();
    let header = request
        .headers()
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok());
    let bearer = header
        .and_then(|value| value.strip_prefix("Bearer "))
        .filter(|v| !v.is_empty());
    let principal = bearer
        .and_then(|value| state.authenticator.authenticate(value))
        .ok_or_else(|| {
            Problem::from_control(ControlError::Unauthenticated, correlation.to_string())
        })?;
    request.extensions_mut().insert(principal);
    request.extensions_mut().insert(correlation);
    Ok(next.run(request).await)
}
