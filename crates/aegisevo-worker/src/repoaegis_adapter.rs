use async_trait::async_trait;
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RepoAegisError {
    #[error("repoaegis adapter HTTP error: {0}")]
    Http(String),
    #[error("repoaegis returned {status}: {body}")]
    Response { status: u16, body: String },
    #[error("repoaegis response could not be decoded: {0}")]
    Decode(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RepoAegisTask {
    pub task_id: String,
    pub status: String,
    #[serde(default)]
    pub plan_hash: Option<String>,
    #[serde(default)]
    pub changed_files: Vec<String>,
    #[serde(default)]
    pub allowed_tools: Vec<String>,
    #[serde(default)]
    pub pr_draft_title: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreateTaskRequest {
    pub repo_id: String,
    pub commit_sha: String,
    pub base_branch: String,
    pub issue: IssueRequest,
}

#[derive(Debug, Clone, Serialize)]
pub struct IssueRequest {
    pub title: String,
    pub body: String,
    pub number: u64,
}

#[derive(Debug, Clone, Serialize)]
struct ApprovalRequest {
    approved: bool,
    plan_hash: String,
    target_commit: String,
    allowed_tools: Vec<String>,
    reason: String,
}

#[async_trait]
pub trait RepoAegisAdapter: Send + Sync {
    async fn create_task(
        &self,
        request: &CreateTaskRequest,
        token: &str,
    ) -> Result<RepoAegisTask, RepoAegisError>;
    async fn get_task(&self, task_id: &str, token: &str) -> Result<RepoAegisTask, RepoAegisError>;
    async fn approve_task(
        &self,
        task_id: &str,
        plan_hash: &str,
        target_commit: &str,
        allowed_tools: &[String],
        token: &str,
    ) -> Result<RepoAegisTask, RepoAegisError>;
}

#[derive(Clone)]
pub struct HttpRepoAegisAdapter {
    base_url: String,
    client: Client,
}

impl HttpRepoAegisAdapter {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            client: Client::builder()
                .no_proxy()
                .build()
                .expect("static RepoAegis client configuration must be valid"),
        }
    }
}

#[async_trait]
impl RepoAegisAdapter for HttpRepoAegisAdapter {
    async fn create_task(
        &self,
        request: &CreateTaskRequest,
        token: &str,
    ) -> Result<RepoAegisTask, RepoAegisError> {
        let response = self
            .client
            .post(format!("{}/v1/tasks", self.base_url))
            .bearer_auth(token)
            .json(request)
            .send()
            .await
            .map_err(|error| RepoAegisError::Http(error.to_string()))?;
        decode_task(response).await
    }

    async fn get_task(&self, task_id: &str, token: &str) -> Result<RepoAegisTask, RepoAegisError> {
        let response = self
            .client
            .get(format!("{}/v1/tasks/{task_id}", self.base_url))
            .bearer_auth(token)
            .send()
            .await
            .map_err(|error| RepoAegisError::Http(error.to_string()))?;
        decode_task(response).await
    }

    async fn approve_task(
        &self,
        task_id: &str,
        plan_hash: &str,
        target_commit: &str,
        allowed_tools: &[String],
        token: &str,
    ) -> Result<RepoAegisTask, RepoAegisError> {
        let request = ApprovalRequest {
            approved: true,
            plan_hash: plan_hash.to_string(),
            target_commit: target_commit.to_string(),
            allowed_tools: allowed_tools.to_vec(),
            reason: "approved by governed AegisEvo promotion".to_string(),
        };
        let response = self
            .client
            .post(format!("{}/v1/tasks/{task_id}/approval", self.base_url))
            .bearer_auth(token)
            .json(&request)
            .send()
            .await
            .map_err(|error| RepoAegisError::Http(error.to_string()))?;
        decode_task(response).await
    }
}

async fn decode_task(response: reqwest::Response) -> Result<RepoAegisTask, RepoAegisError> {
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| RepoAegisError::Http(error.to_string()))?;
    if status != StatusCode::CREATED && status != StatusCode::OK {
        return Err(RepoAegisError::Response {
            status: status.as_u16(),
            body,
        });
    }
    serde_json::from_str(&body).map_err(|error| RepoAegisError::Decode(format!("{error}: {body}")))
}
