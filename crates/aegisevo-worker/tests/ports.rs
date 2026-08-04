use std::{collections::BTreeMap, path::Path};

use aegisevo_protocol::ModelUsageV1;
use aegisevo_worker::{
    BenchmarkAdapter, BenchmarkCase, BenchmarkError, MaterializedCase, ModelError, ModelGateway,
    ModelRequest, ModelResponse, SandboxCommand, SandboxError, SandboxOutput, SandboxRunner,
    SandboxTool, VerifierOutcome,
};
use async_trait::async_trait;

struct FakeModel;

#[async_trait]
impl ModelGateway for FakeModel {
    async fn respond(&self, request: &ModelRequest) -> Result<ModelResponse, ModelError> {
        Ok(ModelResponse {
            model_name: "fixture-model".to_owned(),
            assistant_text: format!("handled {}", request.input),
            usage: ModelUsageV1 {
                input_tokens: 10,
                output_tokens: 4,
                cached_tokens: 2,
                reasoning_tokens: 1,
                model_call_count: 1,
            },
            latency_ms: 5,
            estimated_cost: 0.001,
            correlation_id: request.correlation_id.clone(),
        })
    }
}

struct FakeBenchmark;

#[async_trait]
impl BenchmarkAdapter for FakeBenchmark {
    async fn materialize(
        &self,
        case: &BenchmarkCase,
        destination: &Path,
    ) -> Result<MaterializedCase, BenchmarkError> {
        Ok(MaterializedCase {
            benchmark_id: case.benchmark_id.clone(),
            case_id: case.case_id.clone(),
            workspace: destination.to_path_buf(),
        })
    }

    async fn verify(&self, _case: &MaterializedCase) -> Result<VerifierOutcome, BenchmarkError> {
        Ok(VerifierOutcome {
            passed: true,
            score: 1.0,
        })
    }
}

struct FakeSandbox;

#[async_trait]
impl SandboxRunner for FakeSandbox {
    async fn run(&self, _command: &SandboxCommand) -> Result<SandboxOutput, SandboxError> {
        Ok(SandboxOutput {
            exit_code: Some(0),
            stdout: b"ok".to_vec(),
            stderr: Vec::new(),
            timed_out: false,
            truncated: false,
        })
    }
}

#[tokio::test]
async fn provider_neutral_ports_return_typed_results() {
    let request = ModelRequest {
        correlation_id: "correlation-1".to_owned(),
        system_instruction: "repair the repository".to_owned(),
        input: "inspect failure".to_owned(),
        max_output_tokens: 128,
        remaining_call_budget: 1,
        remaining_token_budget: 256,
    };
    let response = FakeModel.respond(&request).await.expect("model response");
    assert_eq!(response.model_name, "fixture-model");
    assert_eq!(response.usage.model_call_count, 1);

    let temporary = std::env::temp_dir().join("aegisevo-ports-fixture");
    let case = BenchmarkCase {
        benchmark_id: "fixture-benchmark".to_owned(),
        case_id: "case-1".to_owned(),
        target_revision: "revision-1".to_owned(),
        role: aegisevo_protocol::EvaluationCaseRoleV1::Development,
        frozen_protocol_digest: None,
    };
    let materialized = FakeBenchmark
        .materialize(&case, &temporary)
        .await
        .expect("materialized case");
    assert!(FakeBenchmark.verify(&materialized).await.unwrap().passed);

    let command = SandboxCommand {
        tool: SandboxTool::Test,
        arguments: vec!["official".to_owned()],
        working_directory: temporary,
        environment: BTreeMap::new(),
        timeout_ms: 1_000,
        output_limit_bytes: 1_024,
    };
    assert_eq!(
        FakeSandbox.run(&command).await.unwrap().stdout,
        b"ok".to_vec()
    );
}

#[test]
fn public_errors_expose_only_static_categories() {
    assert_eq!(ModelError::Transport.to_string(), "model transport error");
    assert_eq!(
        BenchmarkError::InvalidCase.to_string(),
        "invalid benchmark case"
    );
    assert_eq!(
        SandboxError::PolicyDenied.to_string(),
        "sandbox policy denied"
    );
}
