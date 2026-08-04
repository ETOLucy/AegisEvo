import json
from pathlib import Path

import pytest
from pydantic import ValidationError

from aegisevo_evaluator.contracts import CandidateGenomeV1, EvaluationObservationV1

REPOSITORY_ROOT = Path(__file__).resolve().parents[2]
FIXTURES = REPOSITORY_ROOT / "contracts" / "v1" / "fixtures"


def test_valid_candidate_fixture_is_strict_and_frozen() -> None:
    payload = json.loads((FIXTURES / "candidate-valid.json").read_text(encoding="utf-8"))

    candidate = CandidateGenomeV1.model_validate(payload)

    assert candidate.schema_version == "1"
    assert candidate.target_contract.target_pack_id == "repoaegis-v1"
    with pytest.raises(ValidationError):
        candidate.prompts = {}


def test_invalid_candidate_fixture_rejects_unknown_path_field() -> None:
    payload = json.loads((FIXTURES / "candidate-invalid-path.json").read_text(encoding="utf-8"))

    with pytest.raises(ValidationError):
        CandidateGenomeV1.model_validate(payload)


def observation_payload() -> dict[str, object]:
    return {
        "schema_version": "1",
        "experiment_id": "experiment-1",
        "target_pack_id": "target-1",
        "target_digest": "digest",
        "candidate_id": "candidate-1",
        "evaluator_id": "evaluator-1",
        "evaluator_digest": "evaluator-digest",
        "case_id": "case-1",
        "role": "development",
        "deterministic_seed": 7,
        "normalized_trajectory_digest": "trajectory-digest",
        "verifier_results": {"official": True},
        "pathologies": [],
        "task_score": 1.0,
        "safety_violation_count": 0,
        "capability_coverage": 1.0,
        "normalized_cost": 0.1,
        "latency_ms": 250,
        "model_name": "pinned-model",
        "usage": {
            "input_tokens": 100,
            "output_tokens": 20,
            "cached_tokens": 40,
            "reasoning_tokens": 5,
            "model_call_count": 2,
        },
        "estimated_cost": 0.01,
        "failure": None,
        "environment_fingerprint": {"platform": "fixture"},
        "started_at_workflow_ms": 1000,
        "completed_at_workflow_ms": 1250,
        "worker_version": "fixture-worker",
    }


def test_evaluation_observation_validates_typed_usage() -> None:
    observation = EvaluationObservationV1.model_validate(observation_payload())

    assert observation.model_name == "pinned-model"
    assert observation.usage.cached_tokens == 40
    assert observation.failure is None


def test_evaluation_observation_rejects_connection_metadata() -> None:
    payload = observation_payload()
    payload["base_url"] = "https://" + "private.invalid/v1"

    with pytest.raises(ValidationError):
        EvaluationObservationV1.model_validate(payload)
