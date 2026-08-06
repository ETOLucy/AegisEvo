from __future__ import annotations

import argparse
import copy
import hashlib
import json
import os
from collections.abc import Sequence
from pathlib import Path
from typing import Any

from scripts.prepare_swebench_protocol import (
    _canonical_bytes,
    _canonical_digest,
    generation_config_digest,
    validate_generation_config,
)


def finalize_candidate(
    protocol: dict[str, Any],
    *,
    candidate_config: dict[str, int],
    development_evidence_digest: str,
    change_rationale: str,
) -> dict[str, Any]:
    value = copy.deepcopy(protocol)
    arms = value.get("arms")
    if not isinstance(arms, dict):
        raise TypeError("protocol arms are missing")
    baseline = arms.get("baseline")
    pending = arms.get("candidate")
    if not isinstance(baseline, dict) or not isinstance(pending, dict):
        raise TypeError("protocol baseline and candidate are required")
    if pending.get("status") != "pending_development_analysis":
        raise ValueError("candidate is not awaiting development analysis")
    baseline_config = baseline.get("generation_config")
    if not isinstance(baseline_config, dict):
        raise TypeError("baseline generation config is missing")
    validate_generation_config(candidate_config)
    changed_fields = sorted(
        field
        for field, baseline_value in baseline_config.items()
        if candidate_config[field] != baseline_value
    )
    if len(changed_fields) != pending.get("allowed_change_count"):
        raise ValueError("candidate must change exactly one generation config field")
    allowed = pending.get("allowed_generation_config_fields")
    if not isinstance(allowed, list) or any(field not in allowed for field in changed_fields):
        raise ValueError("candidate changes a field outside the frozen mutation boundary")
    evidence_digest = _canonical_digest(development_evidence_digest)
    rationale = change_rationale.strip()
    if not rationale:
        raise ValueError("candidate change rationale must not be empty")

    arms["candidate"] = {
        "status": "ready",
        "generation_seed": baseline.get("generation_seed"),
        "per_task_budget_cny": baseline.get("per_task_budget_cny"),
        "generation_config": candidate_config,
        "generation_config_digest": generation_config_digest(candidate_config),
        "changed_fields": changed_fields,
        "development_evidence_digest": evidence_digest,
        "change_rationale": rationale,
    }
    body = {key: item for key, item in value.items() if key != "protocol_digest"}
    value["protocol_digest"] = "sha256:" + hashlib.sha256(
        _canonical_bytes(body)
    ).hexdigest()
    return value


def _parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Freeze one bounded candidate after development-set failure analysis"
    )
    parser.add_argument("--protocol", type=Path, required=True)
    parser.add_argument("--candidate-config", type=Path, required=True)
    parser.add_argument("--development-evidence-digest", required=True)
    parser.add_argument("--change-rationale", required=True)
    parser.add_argument("--output", type=Path, required=True)
    return parser


def _read_object(path: Path) -> dict[str, Any]:
    value = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(value, dict):
        raise TypeError(f"{path} must contain a JSON object")
    return value


def main(arguments: Sequence[str] | None = None) -> int:
    args = _parser().parse_args(arguments)
    config_value = _read_object(args.candidate_config)
    if any(isinstance(value, bool) or not isinstance(value, int) for value in config_value.values()):
        raise ValueError("candidate config values must be integers")
    finalized = finalize_candidate(
        _read_object(args.protocol),
        candidate_config=config_value,
        development_evidence_digest=args.development_evidence_digest,
        change_rationale=args.change_rationale,
    )
    args.output.parent.mkdir(parents=True, exist_ok=True)
    temporary = args.output.with_name(f".{args.output.name}.tmp")
    temporary.write_text(
        json.dumps(finalized, ensure_ascii=False, sort_keys=True, indent=2) + "\n",
        encoding="utf-8",
    )
    os.replace(temporary, args.output)
    print(f"protocol_digest={finalized['protocol_digest']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
