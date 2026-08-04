use thiserror::Error;

#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum ControlError {
    #[error("invalid argument: {0}")]
    InvalidArgument(&'static str),
    #[error("authentication required")]
    Unauthenticated,
    #[error("permission denied")]
    PermissionDenied,
    #[error("resource not found")]
    NotFound,
    #[error("optimistic version conflict")]
    VersionConflict,
    #[error("idempotency key was reused with different input")]
    IdempotencyConflict,
    #[error("worker lease was lost")]
    LeaseLost,
    #[error("service unavailable")]
    Unavailable,
    #[error("internal control-plane error")]
    Internal,
}
