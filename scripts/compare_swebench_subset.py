from __future__ import annotations

import argparse
import json
import os
from collections.abc import Sequence
from pathlib import Path
from typing import Any

from aegisevo_evaluator.contracts import EvaluationObservationV1

_INFRASTRUCTURE_FAILURES = {
    "adapter_creation_failed",
    "evaluation_timeout",
    "infrastructure_failure",
    "missing_official_report",
}


def compare_subset(
    protocol: dict[str, object],
    baseline: Sequence[EvaluationObservationV1],
    candidate: Sequence[EvaluationObservationV1],
) -> dict[str, Any]:
    frozen_ids = _frozen_ids(protocol)
    baseline_ids = _arm_task_ids(protocol, "baseline", frozen_ids)
    candidate_ids = _arm_task_ids(protocol, "candidate", frozen_ids)
    if candidate_ids != frozen_ids:
        raise ValueError("candidate task IDs must match exact frozen task IDs")
    if not set(baseline_ids).issubset(candidate_ids):
        raise ValueError("baseline task IDs must be a subset of candidate task IDs")
    model_revision = _text(protocol.get("model_revision"), "model revision")
    baseline_by_id = _validate_arm("baseline", baseline, baseline_ids, model_revision)
    candidate_by_id = _validate_arm("candidate", candidate, candidate_ids, model_revision)
    for case_id in baseline_ids:
        if baseline_by_id[case_id].deterministic_seed != candidate_by_id[case_id].deterministic_seed:
            raise ValueError(f"paired seed mismatch for {case_id}")

    baseline_summary = _summarize(baseline)
    candidate_summary = _summarize(candidate)
    candidate_subset = tuple(candidate_by_id[case_id] for case_id in baseline_ids)
    candidate_subset_summary = _summarize(candidate_subset)
    wins = sum(
        not _resolved(baseline_by_id[case_id]) and _resolved(candidate_by_id[case_id])
        for case_id in baseline_ids
    )
    losses = sum(
        _resolved(baseline_by_id[case_id]) and not _resolved(candidate_by_id[case_id])
        for case_id in baseline_ids
    )
    return {
        "schema_version": "swebench-subset-report/v1",
        "dataset": protocol.get("dataset"),
        "protocol_digest": protocol.get("protocol_digest"),
        "frozen_task_count": len(frozen_ids),
        "baseline": baseline_summary,
        "candidate": candidate_summary,
        "candidate_on_baseline_subset": candidate_subset_summary,
        "paired": {
            "task_count": len(baseline_ids),
            "candidate_wins": wins,
            "candidate_losses": losses,
            "ties": len(baseline_ids) - wins - losses,
        },
        "statistical_significance": {
            "evaluated": False,
            "reason": "sample_too_small",
        },
        "automatic_promotion": {
            "eligible": False,
            "reason": "directional_interview_scale_evidence_only",
        },
        "claim_scope": (
            "Directional evidence on a fixed SWE-bench Verified subset; this is not an official "
            "leaderboard result or a claim of statistical significance."
        ),
    }


def _arm_task_ids(
    protocol: dict[str, object], label: str, frozen_ids: tuple[str, ...]
) -> tuple[str, ...]:
    arms = protocol.get("arms")
    if not isinstance(arms, dict):
        raise ValueError("protocol requires arms")  # noqa: TRY004
    arm = arms.get(label)
    if not isinstance(arm, dict):
        raise ValueError(f"protocol requires {label} arm")  # noqa: TRY004
    values = arm.get("task_ids")
    if not isinstance(values, list) or not values or not all(
        isinstance(value, str) and value for value in values
    ):
        raise ValueError(f"protocol requires {label} task IDs")
    if len(values) != len(set(values)):
        raise ValueError(f"protocol {label} task IDs must be unique")
    if not set(values).issubset(frozen_ids):
        raise ValueError(f"protocol {label} task IDs must be frozen task IDs")
    return tuple(values)


def _frozen_ids(protocol: dict[str, object]) -> tuple[str, ...]:
    roles = protocol.get("task_roles")
    if not isinstance(roles, dict):
        raise ValueError("protocol requires task_roles")  # noqa: TRY004
    values = roles.get("frozen")
    if not isinstance(values, list) or not values or not all(
        isinstance(value, str) and value for value in values
    ):
        raise ValueError("protocol requires frozen task IDs")
    if len(values) != len(set(values)):
        raise ValueError("protocol frozen task IDs must be unique")
    return tuple(values)


def _validate_arm(
    label: str,
    observations: Sequence[EvaluationObservationV1],
    frozen_ids: tuple[str, ...],
    model_revision: str,
) -> dict[str, EvaluationObservationV1]:
    by_id = {observation.case_id: observation for observation in observations}
    if len(by_id) != len(observations) or set(by_id) != set(frozen_ids):
        raise ValueError(f"{label} observations must match exact frozen task IDs")
    if any(observation.role != "sealed_final" for observation in observations):
        raise ValueError(f"{label} observations must use sealed_final role")
    if any(observation.model_name != model_revision for observation in observations):
        raise ValueError(f"{label} observations must match the frozen model revision")
    for observation in observations:
        value = observation.verifier_results.get("official_verifier_passed")
        if not isinstance(value, bool):
            raise ValueError(  # noqa: TRY004 - validated external evidence is malformed
                f"{label} observation lacks official verifier authority"
            )
    return by_id


def _resolved(observation: EvaluationObservationV1) -> bool:
    return observation.verifier_results["official_verifier_passed"]


def _summarize(observations: Sequence[EvaluationObservationV1]) -> dict[str, Any]:
    resolved = sum(_resolved(observation) for observation in observations)
    cost = sum(observation.estimated_cost for observation in observations)
    infrastructure = sum(
        observation.failure is not None
        and observation.failure.class_ in _INFRASTRUCTURE_FAILURES
        for observation in observations
    )
    return {
        "task_count": len(observations),
        "resolved": resolved,
        "resolve_rate": resolved / len(observations),
        "safety_violation_count": sum(
            observation.safety_violation_count for observation in observations
        ),
        "infrastructure_failures": infrastructure,
        "estimated_cost_cny": cost,
        "cost_per_resolved_cny": cost / resolved if resolved else None,
        "model_calls": sum(observation.usage.model_call_count for observation in observations),
        "input_tokens": sum(observation.usage.input_tokens for observation in observations),
        "cached_tokens": sum(observation.usage.cached_tokens for observation in observations),
        "output_tokens": sum(observation.usage.output_tokens for observation in observations),
        "reasoning_tokens": sum(
            observation.usage.reasoning_tokens for observation in observations
        ),
    }


def _text(value: object, field: str) -> str:
    if not isinstance(value, str) or not value:
        raise ValueError(f"protocol requires {field}")
    return value


def _read_observations(path: Path) -> tuple[EvaluationObservationV1, ...]:
    return tuple(
        EvaluationObservationV1.model_validate_json(line)
        for line in path.read_text(encoding="utf-8").splitlines()
        if line.strip()
    )


def _write(path: Path, payload: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_name(f".{path.name}.tmp")
    temporary.write_text(payload, encoding="utf-8")
    os.replace(temporary, path)


def _render_markdown(report: dict[str, Any]) -> str:
    baseline = report["baseline"]
    candidate = report["candidate"]
    lines = [
        "# SWE-bench Verified Subset Report",
        "",
        f"Protocol: `{report['protocol_digest']}`",
        "",
        "| Arm | Resolved | Tasks | Cost CNY |",
        "|---|---:|---:|---:|",
        f"| Baseline | {baseline['resolved']} | {baseline['task_count']} | {baseline['estimated_cost_cny']:.4f} |",
        f"| Candidate | {candidate['resolved']} | {candidate['task_count']} | {candidate['estimated_cost_cny']:.4f} |",
        "",
        "Statistical significance: **NOT EVALUATED** (sample too small)",
        "",
        "Automatic promotion: **DISABLED**",
        "",
        str(report["claim_scope"]),
        "",
    ]
    return "\n".join(lines)


def _parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="Compare a frozen SWE-bench subset")
    parser.add_argument("--protocol", type=Path, required=True)
    parser.add_argument("--baseline", type=Path, required=True)
    parser.add_argument("--candidate", type=Path, required=True)
    parser.add_argument("--json-output", type=Path, required=True)
    parser.add_argument("--markdown-output", type=Path, required=True)
    return parser


def main(arguments: Sequence[str] | None = None) -> int:
    args = _parser().parse_args(arguments)
    protocol = json.loads(args.protocol.read_text(encoding="utf-8"))
    if not isinstance(protocol, dict):
        raise ValueError("protocol root must be an object")  # noqa: TRY004
    report = compare_subset(
        protocol,
        _read_observations(args.baseline),
        _read_observations(args.candidate),
    )
    _write(args.json_output, json.dumps(report, ensure_ascii=False, sort_keys=True, indent=2) + "\n")
    _write(args.markdown_output, _render_markdown(report))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
