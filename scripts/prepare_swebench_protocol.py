from __future__ import annotations

import argparse
import hashlib
import json
import os
from collections import defaultdict
from collections.abc import Sequence
from pathlib import Path
from typing import Any

REQUIRED_FIELDS = {"instance_id", "repo", "base_commit", "problem_statement"}
FORBIDDEN_AGENT_FIELDS = {"patch", "test_patch", "FAIL_TO_PASS", "PASS_TO_PASS"}
GENERATION_CONFIG_BOUNDS = {
    "max_context_rounds": (1, 5),
    "max_context_tool_calls": (1, 20),
    "max_iterations": (1, 10),
    "max_patch_attempts": (1, 5),
}
BASELINE_GENERATION_CONFIG = {
    "max_context_rounds": 1,
    "max_context_tool_calls": 8,
    "max_iterations": 3,
    "max_patch_attempts": 3,
}
USAGE_EVIDENCE_FIELDS = [
    "recorded_at",
    "timezone",
    "model_revision",
    "cache_hit_input_tokens",
    "cache_miss_input_tokens",
    "output_tokens",
    "rates_cny_per_million",
    "computed_cost_cny",
    "evidence_precision",
]


def prepare_protocol(
    instances: list[dict[str, object]],
    *,
    output_directory: Path,
    seed: int,
    calibration_count: int,
    development_count: int,
    frozen_count: int,
    repoaegis_commit: str,
    target_pack_digest: str,
    model_revision: str,
    maximum_spend_cny: str,
    generation_seed: int,
    per_task_budget_cny: str,
    maximum_call_cost_cny: str,
    cache_hit_input_cny_per_million: str,
    cache_miss_input_cny_per_million: str,
    output_cny_per_million: str,
    baseline_count: int | None = None,
    pricing_observed_at: str = "2026-08-06",
    pricing_timezone: str = "Asia/Shanghai",
    model_api_style: str = "chat-json",
) -> dict[str, Any]:
    requested = calibration_count + development_count + frozen_count
    if calibration_count < 1 or frozen_count < 1 or development_count < 0:
        raise ValueError(
            "calibration and frozen roles require instances; development may be zero"
        )
    if baseline_count is None:
        baseline_count = min(4, frozen_count)
    if baseline_count < 1 or baseline_count > frozen_count:
        raise ValueError("baseline count must be between one and the frozen task count")
    if len(instances) < requested:
        raise ValueError("dataset does not contain enough instances")
    normalized = [_agent_record(instance) for instance in instances]
    instance_ids = [record["instance_id"] for record in normalized]
    if len(instance_ids) != len(set(instance_ids)):
        raise ValueError("dataset instance IDs must be unique")

    ranked = _stratified_selection(normalized, requested=requested, seed=seed)
    calibration_end = calibration_count
    development_end = calibration_end + development_count
    roles = {
        "calibration": [record["instance_id"] for record in ranked[:calibration_end]],
        "development": [
            record["instance_id"] for record in ranked[calibration_end:development_end]
        ],
        "frozen": [record["instance_id"] for record in ranked[development_end:]],
    }
    baseline_task_ids = roles["frozen"][:baseline_count]
    if generation_seed < 0:
        raise ValueError("generation seed must not be negative")
    maximum_spend = _positive_decimal_text(maximum_spend_cny)
    per_task_budget = _positive_decimal_text(per_task_budget_cny)
    maximum_call_cost = _positive_decimal_text(maximum_call_cost_cny)
    from decimal import Decimal

    if Decimal(maximum_call_cost) > Decimal(per_task_budget):
        raise ValueError("maximum call cost cannot exceed the per-task budget")
    if Decimal(per_task_budget) > Decimal(maximum_spend):
        raise ValueError("per-task budget cannot exceed maximum spend")

    rates = {
        "cache_hit_input": _nonnegative_decimal_text(
            cache_hit_input_cny_per_million
        ),
        "cache_miss_input": _nonnegative_decimal_text(
            cache_miss_input_cny_per_million
        ),
        "output": _nonnegative_decimal_text(output_cny_per_million),
    }
    baseline_arm: dict[str, Any] = {
        "status": "ready",
        "mode": "direct_generation",
        "task_ids": baseline_task_ids,
        "generation_seed": generation_seed,
        "per_task_budget_cny": per_task_budget,
        "generation_config": BASELINE_GENERATION_CONFIG,
        "generation_config_digest": generation_config_digest(
            BASELINE_GENERATION_CONFIG
        ),
    }
    if development_count == 0:
        candidate_arm: dict[str, Any] = {
            "status": "ready",
            "mode": "repoaegis",
            "task_ids": roles["frozen"],
            "generation_seed": generation_seed,
            "per_task_budget_cny": per_task_budget,
            "generation_config": BASELINE_GENERATION_CONFIG,
            "generation_config_digest": generation_config_digest(
                BASELINE_GENERATION_CONFIG
            ),
        }
    else:
        candidate_arm = {
            "status": "pending_development_analysis",
            "mode": "repoaegis",
            "task_ids": roles["frozen"],
            "generation_seed": generation_seed,
            "per_task_budget_cny": per_task_budget,
            "allowed_change_count": 1,
            "allowed_generation_config_fields": sorted(
                BASELINE_GENERATION_CONFIG
            ),
        }

    body: dict[str, Any] = {
        "schema_version": "swebench-protocol/v1",
        "dataset": "SWE-bench/SWE-bench_Verified",
        "split": "test",
        "selection_seed": seed,
        "task_roles": roles,
        "repoaegis_commit": _hex_commit(repoaegis_commit),
        "target_pack_digest": _canonical_digest(target_pack_digest),
        "model_revision": _text(model_revision, "model revision"),
        "model_api_style": _model_api_style(model_api_style),
        "provider_sampling": {
            "temperature": 0,
            "provider_seed_supported": False,
            "generation_seed_scope": "orchestration_only",
        },
        "arms": {
            "baseline": baseline_arm,
            "candidate": candidate_arm,
        },
        "maximum_spend_cny": maximum_spend,
        "maximum_call_cost_cny": maximum_call_cost,
        "cost_rates_cny_per_million": rates,
        "pricing_evidence": {
            "model_revision": _text(model_revision, "model revision"),
            "observed_at": _text(pricing_observed_at, "pricing observed at"),
            "timezone": _text(pricing_timezone, "pricing timezone"),
            "rates_cny_per_million": rates,
        },
        "usage_evidence_fields": USAGE_EVIDENCE_FIELDS,
        "statistical_significance": {
            "enabled": False,
            "reason": "sample_too_small",
        },
        "automatic_promotion": {
            "enabled": False,
            "reason": "interview_scale_directional_evaluation",
        },
        "authority": "official-swebench-docker-harness",
    }
    digest = hashlib.sha256(_canonical_bytes(body)).hexdigest()
    protocol = {**body, "protocol_digest": f"sha256:{digest}"}

    output_directory.mkdir(parents=True, exist_ok=True)
    selected = {record["instance_id"]: record for record in ranked}
    ordered_records = [selected[instance_id] for role in roles.values() for instance_id in role]
    _atomic_write(output_directory / "protocol.json", _pretty_bytes(protocol))
    _atomic_write(
        output_directory / "agent-tasks.jsonl",
        b"".join(_canonical_bytes(record) + b"\n" for record in ordered_records),
    )
    return protocol


def _stratified_selection(
    records: list[dict[str, str]], *, requested: int, seed: int
) -> list[dict[str, str]]:
    by_repository: dict[str, list[dict[str, str]]] = defaultdict(list)
    for record in records:
        by_repository[record["repo"]].append(record)
    repositories = sorted(by_repository)

    quotas = dict.fromkeys(repositories, 0)
    if requested >= len(repositories):
        for repository in repositories:
            quotas[repository] = 1
    else:
        for repository in sorted(
            repositories, key=lambda value: (_seeded_digest(seed, value), value)
        )[:requested]:
            quotas[repository] = 1

    remaining = requested - sum(quotas.values())
    while remaining:
        eligible = [
            repository
            for repository in repositories
            if quotas[repository] < len(by_repository[repository])
        ]
        repository = min(
            eligible,
            key=lambda value: (
                -len(by_repository[value]) / (quotas[value] + 1),
                _seeded_digest(seed, value),
                value,
            ),
        )
        quotas[repository] += 1
        remaining -= 1

    selected: list[dict[str, str]] = []
    for repository in repositories:
        ranked_repository = sorted(
            by_repository[repository],
            key=lambda record: (
                _seeded_digest(seed, record["instance_id"]),
                record["instance_id"],
            ),
        )
        selected.extend(ranked_repository[: quotas[repository]])
    return sorted(
        selected,
        key=lambda record: (
            _seeded_digest(seed, f"role:{record['instance_id']}"),
            record["instance_id"],
        ),
    )


def _seeded_digest(seed: int, value: str) -> str:
    return hashlib.sha256(f"{seed}:{value}".encode()).hexdigest()


def _agent_record(instance: dict[str, object]) -> dict[str, str]:
    missing = sorted(REQUIRED_FIELDS - set(instance))
    if missing:
        raise ValueError(f"missing required field: {missing[0]}")
    record = {field: _text(instance[field], field) for field in sorted(REQUIRED_FIELDS)}
    if FORBIDDEN_AGENT_FIELDS & set(record):
        raise AssertionError("agent record contains benchmark answer material")
    return record


def _text(value: object, field: str) -> str:
    if not isinstance(value, str) or not value.strip():
        raise ValueError(f"{field} must be a non-empty string")
    return value


def _hex_commit(value: str) -> str:
    if len(value) not in {40, 64} or any(character not in "0123456789abcdef" for character in value):
        raise ValueError("RepoAegis commit must be lowercase hexadecimal")
    return value


def _canonical_digest(value: str) -> str:
    prefix, separator, digest = value.partition(":")
    if prefix != "sha256" or separator != ":" or len(digest) != 64:
        raise ValueError("target pack digest must be canonical sha256")
    if any(character not in "0123456789abcdef" for character in digest):
        raise ValueError("target pack digest must be canonical sha256")
    return value


def _model_api_style(value: str) -> str:
    if value not in {"responses", "chat-json"}:
        raise ValueError("model API style must be responses or chat-json")
    return value


def _positive_decimal_text(value: str) -> str:
    from decimal import Decimal, InvalidOperation

    try:
        amount = Decimal(value)
    except InvalidOperation as error:
        raise ValueError("maximum spend must be a decimal") from error
    if amount <= 0:
        raise ValueError("maximum spend must be positive")
    return format(amount, "f")


def _nonnegative_decimal_text(value: str) -> str:
    from decimal import Decimal, InvalidOperation

    try:
        amount = Decimal(value)
    except InvalidOperation as error:
        raise ValueError("cost rate must be a decimal") from error
    if amount < 0:
        raise ValueError("cost rate must not be negative")
    return format(amount, "f")


def _canonical_bytes(value: object) -> bytes:
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode(
        "utf-8"
    )


def generation_config_digest(config: dict[str, int]) -> str:
    validate_generation_config(config)
    return f"sha256:{hashlib.sha256(_canonical_bytes(config)).hexdigest()}"


def validate_generation_config(config: dict[str, int]) -> None:
    if set(config) != set(GENERATION_CONFIG_BOUNDS):
        raise ValueError("generation config fields do not match the frozen schema")
    for field, (minimum, maximum) in GENERATION_CONFIG_BOUNDS.items():
        value = config[field]
        if isinstance(value, bool) or not isinstance(value, int):
            raise TypeError(f"{field} must be an integer")
        if not minimum <= value <= maximum:
            raise ValueError(f"{field} must be between {minimum} and {maximum}")


def _pretty_bytes(value: object) -> bytes:
    return (json.dumps(value, ensure_ascii=False, sort_keys=True, indent=2) + "\n").encode(
        "utf-8"
    )


def _atomic_write(path: Path, payload: bytes) -> None:
    temporary = path.with_name(f".{path.name}.tmp")
    temporary.write_bytes(payload)
    os.replace(temporary, path)


def _read_jsonl(path: Path) -> list[dict[str, object]]:
    records: list[dict[str, object]] = []
    for line_number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if not line.strip():
            continue
        value = json.loads(line)
        if not isinstance(value, dict):
            raise ValueError(  # noqa: TRY004 - decoded JSON has the wrong shape
                f"line {line_number} must contain an object"
            )
        records.append(value)
    return records


def _parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="Freeze a safe SWE-bench subset protocol")
    parser.add_argument("--input", type=Path, required=True)
    parser.add_argument("--output-directory", type=Path, required=True)
    parser.add_argument("--seed", type=int, default=17)
    parser.add_argument("--calibration-count", type=int, default=2)
    parser.add_argument("--development-count", type=int, default=0)
    parser.add_argument("--frozen-count", type=int, default=8)
    parser.add_argument("--baseline-count", type=int, default=4)
    parser.add_argument("--repoaegis-commit", required=True)
    parser.add_argument("--target-pack-digest", required=True)
    parser.add_argument("--model-revision", required=True)
    parser.add_argument(
        "--model-api-style",
        choices=("responses", "chat-json"),
        default="chat-json",
    )
    parser.add_argument("--maximum-spend-cny", required=True)
    parser.add_argument("--generation-seed", type=int, required=True)
    parser.add_argument("--per-task-budget-cny", required=True)
    parser.add_argument("--maximum-call-cost-cny", required=True)
    parser.add_argument("--cache-hit-input-cny-per-million", required=True)
    parser.add_argument("--cache-miss-input-cny-per-million", required=True)
    parser.add_argument("--output-cny-per-million", required=True)
    parser.add_argument("--pricing-observed-at", default="2026-08-06")
    parser.add_argument("--pricing-timezone", default="Asia/Shanghai")
    return parser


def main(arguments: Sequence[str] | None = None) -> int:
    args = _parser().parse_args(arguments)
    protocol = prepare_protocol(
        _read_jsonl(args.input),
        output_directory=args.output_directory,
        seed=args.seed,
        calibration_count=args.calibration_count,
        development_count=args.development_count,
        frozen_count=args.frozen_count,
        repoaegis_commit=args.repoaegis_commit,
        target_pack_digest=args.target_pack_digest,
        model_revision=args.model_revision,
        model_api_style=args.model_api_style,
        maximum_spend_cny=args.maximum_spend_cny,
        generation_seed=args.generation_seed,
        per_task_budget_cny=args.per_task_budget_cny,
        maximum_call_cost_cny=args.maximum_call_cost_cny,
        cache_hit_input_cny_per_million=args.cache_hit_input_cny_per_million,
        cache_miss_input_cny_per_million=args.cache_miss_input_cny_per_million,
        output_cny_per_million=args.output_cny_per_million,
        baseline_count=args.baseline_count,
        pricing_observed_at=args.pricing_observed_at,
        pricing_timezone=args.pricing_timezone,
    )
    print(f"protocol_digest={protocol['protocol_digest']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
