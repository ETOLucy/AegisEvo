use aegisevo_protocol::ModelUsageV1;
use async_trait::async_trait;
use thiserror::Error;

#[derive(Clone, Debug, PartialEq)]
pub struct ModelRequest {
    pub correlation_id: String,
    pub system_instruction: String,
    pub input: String,
    pub max_output_tokens: u32,
    pub remaining_call_budget: u32,
    pub remaining_token_budget: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModelResponse {
    pub model_name: String,
    pub assistant_text: String,
    pub usage: ModelUsageV1,
    pub latency_ms: u64,
    pub estimated_cost: f64,
    pub correlation_id: String,
}

#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum ModelError {
    #[error("model credential is missing")]
    MissingCredential,
    #[error("model provider rate limited the request")]
    RateLimited,
    #[error("model transport error")]
    Transport,
    #[error("model provider returned an invalid response")]
    InvalidResponse,
    #[error("model request exceeded its budget")]
    BudgetExceeded,
    #[error("model configuration is invalid")]
    InvalidConfiguration,
}

#[async_trait]
pub trait ModelGateway: Send + Sync {
    async fn respond(&self, request: &ModelRequest) -> Result<ModelResponse, ModelError>;
}
