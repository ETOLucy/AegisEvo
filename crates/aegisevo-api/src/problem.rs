use aegisevo_control::ControlError;
use axum::{
    Json,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Problem {
    #[serde(rename = "type")]
    pub type_uri: &'static str,
    pub title: &'static str,
    pub status: u16,
    pub code: &'static str,
    pub correlation_id: String,
}

impl Problem {
    pub fn new(
        status: StatusCode,
        code: &'static str,
        title: &'static str,
        correlation_id: String,
    ) -> Self {
        Self {
            type_uri: "about:blank",
            title,
            status: status.as_u16(),
            code,
            correlation_id,
        }
    }

    pub fn from_control(error: ControlError, correlation_id: String) -> Self {
        match error {
            ControlError::InvalidArgument(_) => Self::new(
                StatusCode::BAD_REQUEST,
                "invalid_argument",
                "Invalid request",
                correlation_id,
            ),
            ControlError::Unauthenticated => Self::new(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
                "Authentication required",
                correlation_id,
            ),
            ControlError::PermissionDenied => Self::new(
                StatusCode::FORBIDDEN,
                "permission_denied",
                "Permission denied",
                correlation_id,
            ),
            ControlError::NotFound => Self::new(
                StatusCode::NOT_FOUND,
                "not_found",
                "Resource not found",
                correlation_id,
            ),
            ControlError::VersionConflict => Self::new(
                StatusCode::CONFLICT,
                "version_conflict",
                "Version conflict",
                correlation_id,
            ),
            ControlError::IdempotencyConflict => Self::new(
                StatusCode::CONFLICT,
                "idempotency_conflict",
                "Idempotency conflict",
                correlation_id,
            ),
            ControlError::LeaseLost => Self::new(
                StatusCode::CONFLICT,
                "lease_lost",
                "Lease lost",
                correlation_id,
            ),
            ControlError::Unavailable => Self::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "unavailable",
                "Service unavailable",
                correlation_id,
            ),
            ControlError::Internal => Self::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "Internal error",
                correlation_id,
            ),
        }
    }
}

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        let status = StatusCode::from_u16(self.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let mut response = (status, Json(self)).into_response();
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/problem+json"),
        );
        response
    }
}
