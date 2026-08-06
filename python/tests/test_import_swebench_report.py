from __future__ import annotations

import pytest
from scripts.import_swebench_report import convert_official_result


def _generation_evidence() -> dict[str, object]:
    return {
        "schema_version": "1",
        "experiment_id": "swebench-frozen-001",
        "target_pack_id": "repoaegis-v2",
        "target_digest": "sha256:" + "a" * 64,
        "candidate_id": "candidate-baseline",
        "evaluator_id": "official-swebench-docker-harness",
        "evaluator_digest": "sha256:" + "b" * 64,
        "case_id": "django__django-11099",
        "role": "sealed_final",
        "deterministic_seed": 17,
        "normalized_trajectory_digest": "sha256:" + "c" * 64,
        "pathologies": [],
        "safety_violation_count": 0,
        "capability_coverage": 1.0,
        "normalized_cost": 0.25,
        "latency_ms": 25_000,
        "model_name": "deepseek-chat@2026-08-06",
        "usage": {
            "input_tokens": 10_000,
            "output_tokens": 1_000,
            "cached_tokens": 6_000,
            "reasoning_tokens": 200,
            "model_call_count": 4,
        },
        "estimated_cost": 0.08,
        "environment_fingerprint": {"platform": "linux", "harness": "official"},
        "started_at_workflow_ms": 1_000,
        "completed_at_workflow_ms": 26_000,
        "worker_version": "repoaegis-0.1.0",
    }


def test_official_resolved_is_the_only_quality_authority() -> None:
    converted = convert_official_result(
        {
            "patch_is_None": False,
            "patch_exists": True,
            "patch_successfully_applied": True,
            "resolved": True,
        },
        _generation_evidence(),
    )

    assert converted.task_score == 1.0
    assert converted.verifier_results == {"official_verifier_passed": True}
    assert converted.failure is None


@pytest.mark.parametrize(
    ("report", "failure_class"),
    [
        (
            {
                "patch_is_None": False,
                "patch_exists": True,
                "patch_successfully_applied": True,
                "resolved": False,
            },
            "official_tests_failed",
        ),
        (
            {
                "patch_is_None": False,
                "patch_exists": True,
                "patch_successfully_applied": False,
                "resolved": False,
            },
            "official_patch_apply_failed",
        ),
    ],
)
def test_official_failures_remain_in_the_denominator(
    report: dict[str, object], failure_class: str
) -> None:
    converted = convert_official_result(report, _generation_evidence())

    assert converted.task_score == 0.0
    assert converted.verifier_results == {"official_verifier_passed": False}
    assert converted.failure is not None
    assert converted.failure.class_ == failure_class
    assert converted.failure.retryable is False


def test_missing_structured_resolved_decision_is_rejected() -> None:
    with pytest.raises(ValueError, match="resolved"):
        convert_official_result(
            {
                "patch_exists": True,
                "patch_successfully_applied": True,
                "test_log": "all tests passed",
            },
            _generation_evidence(),
        )
