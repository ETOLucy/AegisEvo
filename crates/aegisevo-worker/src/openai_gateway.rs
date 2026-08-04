use std::time::{Duration, Instant};

use aegisevo_protocol::ModelUsageV1;
use async_trait::async_trait;
use reqwest::{Client, StatusCode, Url};
use serde::{Deserialize, Serialize};

use crate::{ModelConfig, ModelError, ModelGateway, ModelRequest, ModelResponse};

const MAX_REQUEST_BYTES: usize = 1_048_576;
const MAX_RESPONSE_BYTES: usize = 1_048_576;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModelPricing {
    pub input_per_million: f64,
    pub cached_input_per_million: f64,
    pub output_per_million: f64,
}

pub struct OpenAiModelGateway {
    config: ModelConfig,
    client: Client,
    response_url: Url,
    pricing: ModelPricing,
}

impl OpenAiModelGateway {
    pub fn new(config: ModelConfig, pricing: ModelPricing) -> Result<Self, ModelError> {
        let endpoint = config.endpoint().ok_or(ModelError::InvalidConfiguration)?;
        let mut response_url =
            Url::parse(endpoint).map_err(|_| ModelError::InvalidConfiguration)?;
        let path = format!("{}/responses", response_url.path().trim_end_matches('/'));
        response_url.set_path(&path);
        response_url.set_query(None);
        response_url.set_fragment(None);
        let mut client_builder = Client::builder().timeout(Duration::from_secs(120));
        if let Some(proxy) = config.proxy() {
            client_builder = client_builder
                .proxy(reqwest::Proxy::all(proxy).map_err(|_| ModelError::InvalidConfiguration)?);
        } else {
            client_builder = client_builder.no_proxy();
        }
        let client = client_builder
            .build()
            .map_err(|_| ModelError::InvalidConfiguration)?;
        Ok(Self {
            config,
            client,
            response_url,
            pricing,
        })
    }

    fn estimated_cost(&self, usage: &ModelUsageV1) -> f64 {
        let uncached = usage.input_tokens.saturating_sub(usage.cached_tokens) as f64;
        let cached = usage.cached_tokens as f64;
        let output = usage.output_tokens as f64;
        (uncached * self.pricing.input_per_million
            + cached * self.pricing.cached_input_per_million
            + output * self.pricing.output_per_million)
            / 1_000_000.0
    }
}

#[derive(Serialize)]
struct ResponsesRequest<'a> {
    model: &'a str,
    instructions: &'a str,
    input: &'a str,
    max_output_tokens: u32,
    store: bool,
}

#[derive(Deserialize)]
struct ResponsesResponse {
    model: String,
    output: Vec<ResponseOutput>,
    usage: ResponseUsage,
}

#[derive(Deserialize)]
struct ResponseOutput {
    #[serde(default)]
    content: Vec<ResponseContent>,
}

#[derive(Deserialize)]
struct ResponseContent {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    text: String,
}

#[derive(Deserialize)]
struct ResponseUsage {
    input_tokens: u64,
    output_tokens: u64,
    #[serde(default)]
    input_tokens_details: InputTokenDetails,
    #[serde(default)]
    output_tokens_details: OutputTokenDetails,
}

#[derive(Default, Deserialize)]
struct InputTokenDetails {
    #[serde(default)]
    cached_tokens: u64,
}

#[derive(Default, Deserialize)]
struct OutputTokenDetails {
    #[serde(default)]
    reasoning_tokens: u64,
}

#[async_trait]
impl ModelGateway for OpenAiModelGateway {
    async fn respond(&self, request: &ModelRequest) -> Result<ModelResponse, ModelError> {
        if request.remaining_call_budget == 0
            || request.max_output_tokens == 0
            || u64::from(request.max_output_tokens) > request.remaining_token_budget
        {
            return Err(ModelError::BudgetExceeded);
        }
        let payload = ResponsesRequest {
            model: self.config.model_name(),
            instructions: &request.system_instruction,
            input: &request.input,
            max_output_tokens: request.max_output_tokens,
            store: false,
        };
        let encoded = serde_json::to_vec(&payload).map_err(|_| ModelError::InvalidResponse)?;
        if encoded.len() > MAX_REQUEST_BYTES {
            return Err(ModelError::BudgetExceeded);
        }

        let started = Instant::now();
        let mut response = self
            .client
            .post(self.response_url.clone())
            .bearer_auth(self.config.credential())
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(encoded)
            .send()
            .await
            .map_err(|_| ModelError::Transport)?;
        if response.status() == StatusCode::TOO_MANY_REQUESTS {
            return Err(ModelError::RateLimited);
        }
        if !response.status().is_success() {
            return Err(ModelError::InvalidResponse);
        }

        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| ModelError::Transport)? {
            if bytes.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
                return Err(ModelError::InvalidResponse);
            }
            bytes.extend_from_slice(&chunk);
        }
        let parsed: ResponsesResponse =
            serde_json::from_slice(&bytes).map_err(|_| ModelError::InvalidResponse)?;
        if parsed.model != self.config.model_name() {
            return Err(ModelError::InvalidResponse);
        }
        let assistant_text = parsed
            .output
            .iter()
            .flat_map(|output| &output.content)
            .filter(|content| content.kind == "output_text")
            .map(|content| content.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        if assistant_text.is_empty() {
            return Err(ModelError::InvalidResponse);
        }
        let usage = ModelUsageV1 {
            input_tokens: parsed.usage.input_tokens,
            output_tokens: parsed.usage.output_tokens,
            cached_tokens: parsed.usage.input_tokens_details.cached_tokens,
            reasoning_tokens: parsed.usage.output_tokens_details.reasoning_tokens,
            model_call_count: 1,
        };
        Ok(ModelResponse {
            model_name: parsed.model,
            assistant_text,
            estimated_cost: self.estimated_cost(&usage),
            usage,
            latency_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            correlation_id: request.correlation_id.clone(),
        })
    }
}
