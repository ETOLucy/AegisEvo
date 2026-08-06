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
) -> dict[str, Any]:
    requested = calibration_count + development_count + frozen_count
    if min(calibration_count, development_count, frozen_count) < 1:
        raise ValueError("every task role requires at least one instance")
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
    body: dict[str, Any] = {
        "schema_version": "swebench-protocol/v1",
        "dataset": "SWE-bench/SWE-bench_Verified",
        "split": "test",
        "selection_seed": seed,
        "task_roles": roles,
        "repoaegis_commit": _hex_commit(repoaegis_commit),
        "target_pack_digest": _canonical_digest(target_pack_digest),
        "model_revision": _text(model_revision, "model revision"),
        "arms": ["baseline", "candidate"],
        "maximum_spend_cny": _positive_decimal_text(maximum_spend_cny),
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


def _positive_decimal_text(value: str) -> str:
    from decimal import Decimal, InvalidOperation

    try:
        amount = Decimal(value)
    except InvalidOperation as error:
        raise ValueError("maximum spend must be a decimal") from error
    if amount <= 0:
        raise ValueError("maximum spend must be positive")
    return format(amount, "f")


def _canonical_bytes(value: object) -> bytes:
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode(
        "utf-8"
    )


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
    parser.add_argument("--development-count", type=int, default=10)
    parser.add_argument("--frozen-count", type=int, default=30)
    parser.add_argument("--repoaegis-commit", required=True)
    parser.add_argument("--target-pack-digest", required=True)
    parser.add_argument("--model-revision", required=True)
    parser.add_argument("--maximum-spend-cny", required=True)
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
        maximum_spend_cny=args.maximum_spend_cny,
    )
    print(f"protocol_digest={protocol['protocol_digest']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
