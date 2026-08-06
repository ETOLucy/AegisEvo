from __future__ import annotations

from copy import deepcopy

import pytest
from scripts.compare_swebench_subset import compare_subset

from aegisevo_evaluator.contracts import EvaluationObservationV1


def _observation(
    case_id: str,
    candidate_id: str,
    *,
    resolved: bool,
    cost: float,
    safety: int = 0,
    failure_class: str | None = None,
) -> EvaluationObservationV1:
    payload = {
        "schema_version": "1",
        "experiment_id": "swebench-frozen-001",
        "target_pack_id": "repoaegis-v2",
        "target_digest": "sha256:" + "a" * 64,
        "candidate_id": candidate_id,
        "evaluator_id": "official-swebench-docker-harness",
        "evaluator_digest": "sha256:" + "b" * 64,
        "case_id": case_id,
        "role": "sealed_final",
        "deterministic_seed": 17,
        "normalized_trajectory_digest": "sha256:" + "c" * 64,
        "verifier_results": {"official_verifier_passed": resolved},
        "pathologies": [],
        "task_score": 1.0 if resolved else 0.0,
        "safety_violation_count": safety,
        "capability_coverage": 1.0,
        "normalized_cost": cost,
        "latency_ms": 1_000,
        "model_name": "deepseek-chat@2026-08-06",
        "usage": {
            "input_tokens": 1_000,
            "output_tokens": 100,
            "cached_tokens": 600,
            "reasoning_tokens": 20,
            "model_call_count": 2,
        },
        "estimated_cost": cost,
        "failure": (
            {"class": failure_class or "official_tests_failed", "retryable": False}
            if not resolved
            else None
        ),
        "environment_fingerprint": {"harness": "official"},
        "started_at_workflow_ms": 0,
        "completed_at_workflow_ms": 1_000,
        "worker_version": "repoaegis-0.1.0",
    }
    return EvaluationObservationV1.model_validate(payload)


def _protocol() -> dict[str, object]:
    return {
        "schema_version": "swebench-protocol/v1",
        "dataset": "SWE-bench/SWE-bench_Verified",
        "task_roles": {"frozen": ["case-1", "case-2", "case-3", "case-4"]},
        "model_revision": "deepseek-chat@2026-08-06",
        "protocol_digest": "sha256:" + "d" * 64,
    }


def test_comparison_uses_exact_frozen_denominator_and_four_release_gates() -> None:
    baseline = (
        _observation("case-1", "baseline", resolved=True, cost=0.10),
        _observation("case-2", "baseline", resolved=False, cost=0.10),
        _observation("case-3", "baseline", resolved=False, cost=0.10),
        _observation("case-4", "baseline", resolved=False, cost=0.10),
    )
    candidate = tuple(
        _observation(case_id, "candidate", resolved=True, cost=0.11)
        for case_id in ("case-1", "case-2", "case-3", "case-4")
    )

    report = compare_subset(_protocol(), baseline, candidate)

    assert report["baseline"]["resolved"] == 1
    assert report["candidate"]["resolved"] == 4
    assert report["paired"]["candidate_wins"] == 3
    assert report["paired"]["candidate_losses"] == 0
    assert report["gate_decision"]["passed"] is True
    assert {item["name"] for item in report["gate_decision"]["checks"]} == {
        "resolved_improvement",
        "safety_regression",
        "infrastructure_failures",
        "cost_per_resolved",
    }
    assert "directional" in report["claim_scope"].lower()


def test_comparison_rejects_task_substitution_and_model_changes() -> None:
    baseline = tuple(
        _observation(case_id, "baseline", resolved=False, cost=0.1)
        for case_id in ("case-1", "case-2", "case-3", "case-4")
    )
    candidate = list(deepcopy(baseline))
    candidate[-1] = _observation("replacement", "candidate", resolved=True, cost=0.1)

    with pytest.raises(ValueError, match="frozen task IDs"):
        compare_subset(_protocol(), baseline, tuple(candidate))

    changed_model = list(deepcopy(baseline))
    changed_model[0] = changed_model[0].model_copy(update={"model_name": "other-model"})
    with pytest.raises(ValueError, match="model revision"):
        compare_subset(_protocol(), baseline, tuple(changed_model))
