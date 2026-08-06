from __future__ import annotations

import argparse
import json
import os
from collections.abc import Mapping, Sequence
from pathlib import Path
from typing import Any

from aegisevo_evaluator.contracts import EvaluationObservationV1


def convert_official_result(
    report: Mapping[str, object], generation_evidence: Mapping[str, object]
) -> EvaluationObservationV1:
    resolved = report.get("resolved")
    if not isinstance(resolved, bool):
        raise ValueError(  # noqa: TRY004 - external JSON has the wrong shape
            "official report requires a structured resolved decision"
        )
    applied = report.get("patch_successfully_applied")
    if not isinstance(applied, bool):
        raise ValueError(  # noqa: TRY004 - external JSON has the wrong shape
            "official report requires patch_successfully_applied"
        )
    if resolved and not applied:
        raise ValueError("official report cannot resolve an unapplied patch")

    failure: dict[str, object] | None
    if resolved:
        failure = None
    elif not applied:
        failure = {"class": "official_patch_apply_failed", "retryable": False}
    else:
        failure = {"class": "official_tests_failed", "retryable": False}
    payload = {
        **generation_evidence,
        "verifier_results": {"official_verifier_passed": resolved},
        "task_score": 1.0 if resolved else 0.0,
        "failure": failure,
    }
    return EvaluationObservationV1.model_validate(payload)


def import_reports(
    reports: Mapping[str, Mapping[str, object]],
    evidence: Sequence[Mapping[str, object]],
) -> tuple[EvaluationObservationV1, ...]:
    observations: list[EvaluationObservationV1] = []
    seen: set[str] = set()
    for item in evidence:
        case_id = item.get("case_id")
        if not isinstance(case_id, str) or not case_id:
            raise ValueError("generation evidence requires case_id")
        if case_id in seen:
            raise ValueError(f"duplicate generation evidence: {case_id}")
        seen.add(case_id)
        report = reports.get(case_id)
        if report is None:
            raise ValueError(f"official report is missing instance: {case_id}")
        observations.append(convert_official_result(report, item))
    unexpected = set(reports) - seen
    if unexpected:
        raise ValueError(f"official report contains unexpected instance: {min(unexpected)}")
    return tuple(observations)


def _read_evidence(path: Path) -> list[dict[str, object]]:
    return [_object(json.loads(line), "generation evidence") for line in _lines(path)]


def _read_reports(path: Path) -> dict[str, dict[str, object]]:
    value = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(value, dict):
        raise ValueError(  # noqa: TRY004 - external JSON has the wrong shape
            "official report root must be an object"
        )
    reports: dict[str, dict[str, object]] = {}
    for instance_id, report in value.items():
        if not isinstance(instance_id, str) or not instance_id:
            raise ValueError("official report instance ID must be a non-empty string")
        reports[instance_id] = _object(report, f"official report {instance_id}")
    return reports


def _object(value: object, label: str) -> dict[str, Any]:
    if not isinstance(value, dict):
        raise ValueError(f"{label} must be an object")  # noqa: TRY004
    return value


def _lines(path: Path) -> list[str]:
    return [line for line in path.read_text(encoding="utf-8").splitlines() if line.strip()]


def _write_observations(path: Path, observations: Sequence[EvaluationObservationV1]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_name(f".{path.name}.tmp")
    payload = "".join(
        json.dumps(
            observation.model_dump(mode="json", by_alias=True),
            ensure_ascii=False,
            sort_keys=True,
            separators=(",", ":"),
        )
        + "\n"
        for observation in observations
    )
    temporary.write_text(payload, encoding="utf-8")
    os.replace(temporary, path)


def _parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="Import official SWE-bench harness reports")
    parser.add_argument("--official-report", type=Path, required=True)
    parser.add_argument("--generation-evidence", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    return parser


def main(arguments: Sequence[str] | None = None) -> int:
    args = _parser().parse_args(arguments)
    observations = import_reports(
        _read_reports(args.official_report),
        _read_evidence(args.generation_evidence),
    )
    _write_observations(args.output, observations)
    print(f"imported_observations={len(observations)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
