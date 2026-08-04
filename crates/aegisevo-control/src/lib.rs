mod authz;
mod command;
mod error;
mod experiment;
mod identity;
mod job;
mod ports;
mod promotion;
mod telemetry;

pub use aegisevo_domain::PromotionStatus;
pub use authz::{Principal, Role};
pub use command::{CommandContext, IdempotencyKey, RequestDigest, RouteId, StoredCommandResponse};
pub use error::ControlError;
pub use experiment::{
    AddCandidate, CandidateView, CreateExperiment, ExperimentStatus, ExperimentView,
};
pub use identity::{
    ApprovalId, AuditId, CorrelationId, EventId, ExperimentId, JobId, ObservationId, PrincipalId,
    PromotionId, TenantId, TokenFingerprint, WorkerId,
};
pub use job::{
    ClaimJob, CompleteJob, CreateEvaluationJob, JobStatus, LeaseToken, LeasedJob, RenewLease,
};
pub use ports::{Clock, IdSource, RandomIdSource, SystemClock};
pub use promotion::{CreateApproval, CreatePromotion, PromotionView, TransitionPromotion};
pub use telemetry::{TelemetryAttribute, TelemetryError};
