from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
from typing import cast

ROLES = {"development", "hidden_validation", "sealed_final"}
REQUIRED_FIELDS = {
    "org",
    "repo",
    "pull_number",
    "base_commit",
    "test_patch",
    "patch",
    "language",
    "test_command",
    "setup_commands",
}


def _text(instance: dict[str, object], field: str) -> str:
    value = instance.get(field)
    if not isinstance(value, str) or not value:
        raise ValueError(f"{field} must be a non-empty string")
    return value


def _digest(value: str) -> str:
    return hashlib.sha256(value.encode("utf-8")).hexdigest()


def convert_instance(instance: dict[str, object], role: str) -> dict[str, object]:
    missing = sorted(REQUIRED_FIELDS - set(instance))
    if missing:
        raise ValueError(f"missing required field: {missing[0]}")
    if role not in ROLES:
        raise ValueError("role is invalid")
    language = _text(instance, "language")
    if language.casefold() not in ("rust", "python"):
        raise ValueError("only Rust and Python benchmark records are supported")
    organization = _text(instance, "org")
    repository = _text(instance, "repo")
    target_commit = _text(instance, "base_commit")
    test_patch = _text(instance, "test_patch")
    gold_patch = _text(instance, "patch")
    pull_number = instance["pull_number"]
    if not isinstance(pull_number, int) or isinstance(pull_number, bool) or pull_number <= 0:
        raise ValueError("pull_number must be a positive integer")
    test_command = instance["test_command"]
    if (
        not isinstance(test_command, list)
        or not test_command
        or not all(isinstance(value, str) and value for value in test_command)
        or test_command[0] not in ("cargo", "python", "pytest", "pip")
    ):
        raise ValueError("test_command must be a non-empty cargo/python/pytest/pip command")
    arguments = cast(list[str], test_command)[1:]
    setup_commands = instance["setup_commands"]
    if not isinstance(setup_commands, list):
        raise TypeError("setup_commands must be a list of cargo/python/pytest/pip commands")
    setup_actions: list[dict[str, object]] = []
    for command in setup_commands:
        if (
            not isinstance(command, list)
            or len(command) < 2
            or not all(isinstance(value, str) and value for value in command)
            or command[0] not in ("cargo", "python", "pytest", "pip")
        ):
            raise ValueError("setup_commands must contain only non-empty cargo/python/pytest/pip commands")
        setup_actions.append(
            {"tool": command[0], "arguments": cast(list[str], command)[1:]}
        )
    return {
        "schema_version": "benchmark-case/v1",
        "benchmark_id": "multi-swe-bench",
        "case_id": f"{organization}/{repository}#{pull_number}",
        "role": role,
        "source": {
            "organization": organization,
            "repository": repository,
            "pull_number": pull_number,
            "language": language,
        },
        "target_commit": target_commit,
        "platform": "linux",
        "setup_actions": setup_actions,
        "official_test": {"tool": test_command[0], "arguments": arguments},
        "test_patch": test_patch,
        "gold_patch": gold_patch,
        "content_digests": {
            "target_commit": _digest(target_commit),
            "test_patch": _digest(test_patch),
            "gold_patch": _digest(gold_patch),
        },
    }


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Import local Multi-SWE-bench JSONL")
    parser.add_argument("--input", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--role", choices=sorted(ROLES), required=True)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    if args.output.exists():
        raise FileExistsError(f"refusing to overwrite {args.output}")
    converted: list[str] = []
    for line_number, line in enumerate(args.input.read_text(encoding="utf-8").splitlines(), 1):
        if not line.strip():
            continue
        value = json.loads(line)
        if not isinstance(value, dict):
            raise TypeError(f"line {line_number} must contain an object")
        converted.append(json.dumps(convert_instance(value, args.role), sort_keys=True))
    args.output.write_text("\n".join(converted) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())



