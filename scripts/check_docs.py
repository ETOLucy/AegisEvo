from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from collections.abc import Iterable
from dataclasses import dataclass
from pathlib import Path
from typing import cast

import tomllib
import yaml

REPOSITORY_ROOT = Path(__file__).resolve().parents[1]
CONTRACT_NAMES = (
    "benchmark-case.schema.json",
    "candidate-genome.schema.json",
    "evaluation-observation.schema.json",
    "problem.schema.json",
)
LINK_PATTERN = re.compile(r"\[[^\]]+\]\(([^)]+)\)")
EXTERNAL_LINK_PATTERN = re.compile(r"^[A-Za-z][A-Za-z0-9+.-]*:")
FORBIDDEN_PATTERNS = {
    "credential-shaped OpenAI key": re.compile(r"\bsk-[A-Za-z0-9_-]{20,}\b"),
    "credential-shaped GitHub token": re.compile(
        r"\b(?:github_pat_|gh[pousr]_)[A-Za-z0-9_]{20,}\b"
    ),
    "private loopback proxy": re.compile(r"http://127\.0\.0\.1:\d+"),
    "private Windows user path": re.compile(r"[A-Za-z]:\\Users\\[^\\\s]+"),
    "private model endpoint": re.compile(
        r"(?i)(?:OPENAI_(?:BASE_URL|API_BASE)|[\"']?base_url[\"']?)\s*[:=]\s*[\"']?https?://"
    ),
    "private proxy configuration": re.compile(
        r"(?i)[\"']?(?:HTTP_PROXY|HTTPS_PROXY)[\"']?\s*[:=]\s*[\"']?https?://"
    ),
}
MAX_PUBLICATION_FILE_BYTES = 5_000_000
MAX_PHASE_1B_EVIDENCE_BYTES = 16_384
PHASE_1B_EVIDENCE_KEYS = {
    "schema_version",
    "tenant_isolation",
    "idempotent_replay",
    "restart_recovery",
    "worker_lease_fencing",
    "transactional_outbox",
    "governed_promotion",
    "live_model_calls",
}
FORBIDDEN_PAYLOAD_DIRECTORIES = {
    "hidden",
    "model-output",
    "model-outputs",
    "model_outputs",
    "sealed",
    "trajectories",
}


@dataclass(frozen=True)
class PublicationFinding:
    path: Path
    kind: str


def load_json_object(path: Path) -> dict[str, object]:
    value = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(value, dict):
        raise TypeError(f"{path} must contain a JSON object")
    return cast(dict[str, object], value)


def check_demo_metrics(readme: str, evidence: dict[str, object]) -> list[str]:
    required = {
        "candidate_count": f"{evidence['candidate_count']} candidates",
        "case_count": f"{evidence['case_count']} cases",
        "niche_count": f"{evidence['niche_count']} pathology niches",
    }
    return [
        f"README is missing generated {name}: {value}"
        for name, value in required.items()
        if value not in readme
    ]


def check_phase_1b_evidence(path: Path) -> list[str]:
    if not path.is_file():
        return ["Phase 1B evidence is missing"]
    if path.stat().st_size > MAX_PHASE_1B_EVIDENCE_BYTES:
        return ["Phase 1B evidence is oversized"]
    evidence = load_json_object(path)
    errors: list[str] = []
    if set(evidence) != PHASE_1B_EVIDENCE_KEYS:
        errors.append("Phase 1B evidence keys do not match the bounded contract")
    if evidence.get("schema_version") != "phase-1b/v1":
        errors.append("Phase 1B evidence has an incompatible schema version")
    for key in PHASE_1B_EVIDENCE_KEYS - {"schema_version", "live_model_calls"}:
        if evidence.get(key) is not True:
            errors.append(f"Phase 1B evidence did not prove {key}")
    if evidence.get("live_model_calls") != 0:
        errors.append("Phase 1B evidence must record zero live model calls")
    return errors


def check_phase_1b_ci_boundaries(workflow: str, api_flow_source: str) -> list[str]:
    errors: list[str] = []
    if not api_flow_source.startswith('#![cfg(feature = "postgres-integration")]\n'):
        errors.append("API database integration test is not feature-gated")
    try:
        parsed = yaml.safe_load(workflow)
    except yaml.YAMLError:
        return [*errors, "CI workflow is invalid YAML"]
    if not isinstance(parsed, dict) or not isinstance(parsed.get("jobs"), dict):
        return [*errors, "CI workflow is missing jobs"]

    jobs = cast(dict[object, object], parsed["jobs"])
    postgres_job = jobs.get("postgres-integration")
    portable_job = jobs.get("portable")
    if not isinstance(postgres_job, dict):
        return [*errors, "PostgreSQL CI job is missing"]

    postgres_env = postgres_job.get("env")
    if not isinstance(postgres_env, dict) or "DATABASE_URL" not in postgres_env:
        errors.append("PostgreSQL CI job is missing DATABASE_URL")

    def run_lines(job: object) -> list[str]:
        if not isinstance(job, dict) or not isinstance(job.get("steps"), list):
            return []
        lines: list[str] = []
        for step in job["steps"]:
            if isinstance(step, dict) and isinstance(step.get("run"), str):
                lines.extend(line.strip() for line in step["run"].splitlines())
        return lines

    postgres_lines = run_lines(postgres_job)
    required_commands = {
        "storage integration tests do not enable postgres-integration": (
            "cargo test -p aegisevo-storage --features postgres-integration"
        ),
        "API integration tests do not enable postgres-integration": (
            "cargo test -p aegisevo-api --features postgres-integration"
        ),
    }
    errors.extend(
        message for message, command in required_commands.items() if command not in postgres_lines
    )

    portable_lines = run_lines(portable_job)
    portable_test_lines = [line for line in portable_lines if line.startswith("cargo test --workspace")]
    if any(
        "--all-features" in line or "postgres-integration" in line
        for line in portable_test_lines
    ):
        errors.append("portable Rust tests enable database integration features")
    elif "cargo test --workspace" not in portable_test_lines:
        errors.append("portable Rust tests are missing the workspace test command")
    return errors


def check_relative_links(markdown_files: Iterable[Path], root: Path) -> list[str]:
    errors: list[str] = []
    for markdown_file in markdown_files:
        content = markdown_file.read_text(encoding="utf-8")
        for target in LINK_PATTERN.findall(content):
            if target.startswith("#") or EXTERNAL_LINK_PATTERN.match(target):
                continue
            path_text = target.split("#", maxsplit=1)[0]
            if not path_text:
                continue
            resolved = (markdown_file.parent / path_text).resolve()
            if not resolved.exists():
                errors.append(
                    f"{markdown_file.relative_to(root).as_posix()} has missing link: {target}"
                )
    return errors


def check_generated_contracts(committed: Path, generated: Path) -> list[str]:
    errors: list[str] = []
    for name in CONTRACT_NAMES:
        committed_path = committed / name
        generated_path = generated / name
        if not generated_path.is_file():
            errors.append(f"generated contract is missing: {name}")
        elif not committed_path.is_file():
            errors.append(f"committed contract is missing: {name}")
        elif committed_path.read_bytes() != generated_path.read_bytes():
            errors.append(f"generated contract differs: {name}")

    extras = sorted(
        path.name
        for path in generated.iterdir()
        if path.is_file() and path.name not in CONTRACT_NAMES
    )
    errors.extend(f"unexpected generated contract: {name}" for name in extras)
    return errors


def workspace_members(root: Path) -> list[str]:
    with (root / "Cargo.toml").open("rb") as manifest:
        workspace = tomllib.load(manifest)["workspace"]
    patterns = cast(list[str], workspace["members"])
    members: set[str] = set()
    for pattern in patterns:
        for candidate in root.glob(pattern):
            if (candidate / "Cargo.toml").is_file():
                members.add(candidate.name)
    return sorted(members)


def check_workspace_documentation(architecture: str, root: Path) -> list[str]:
    return [
        f"architecture is missing workspace member: {member}"
        for member in workspace_members(root)
        if f"`{member}`" not in architecture
    ]


def check_forbidden_content(markdown_files: Iterable[Path], root: Path) -> list[str]:
    errors: list[str] = []
    for markdown_file in markdown_files:
        content = markdown_file.read_text(encoding="utf-8")
        for name, pattern in FORBIDDEN_PATTERNS.items():
            if pattern.search(content):
                errors.append(
                    f"{markdown_file.relative_to(root).as_posix()} contains {name}"
                )
    return errors


def scan_paths(
    paths: Iterable[Path],
    *,
    root: Path | None = None,
) -> list[PublicationFinding]:
    findings: list[PublicationFinding] = []
    for path in sorted(paths):
        if not path.is_file():
            continue
        relative = path.relative_to(root) if root is not None else Path(path.name)
        lowered_parts = {part.lower() for part in relative.parts}
        lowered_name = relative.name.lower()
        if (
            lowered_name == ".env"
            or lowered_name.startswith(".env.")
            and lowered_name != ".env.example"
        ):
            findings.append(PublicationFinding(path, "environment file"))
            continue
        forbidden_directories = lowered_parts & FORBIDDEN_PAYLOAD_DIRECTORIES
        if forbidden_directories:
            kind = ", ".join(sorted(forbidden_directories))
            findings.append(PublicationFinding(path, f"forbidden payload path: {kind}"))
            continue

        data = path.read_bytes()
        if len(data) > MAX_PUBLICATION_FILE_BYTES:
            findings.append(PublicationFinding(path, "oversized publication file"))
            continue
        content = data.decode("utf-8", errors="ignore")
        for kind, pattern in FORBIDDEN_PATTERNS.items():
            if pattern.search(content):
                findings.append(PublicationFinding(path, kind))
                break
    return findings


def scan_publication_tree(root: Path) -> list[PublicationFinding]:
    command = [
        "git",
        "-c",
        f"safe.directory={root.resolve().as_posix()}",
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
    ]
    result = subprocess.run(command, cwd=root, check=False, capture_output=True)
    if result.returncode != 0:
        raise RuntimeError("git could not enumerate the publication tree")
    paths = [
        root / Path(raw_path.decode("utf-8"))
        for raw_path in result.stdout.split(b"\0")
        if raw_path
    ]
    return scan_paths(paths, root=root)


def check_contract_tree_clean(root: Path) -> list[str]:
    commands = [
        ["git", "diff", "--quiet", "--", "contracts/v1"],
        ["git", "diff", "--cached", "--quiet", "--", "contracts/v1"],
    ]
    for command in commands:
        result = subprocess.run(command, cwd=root, check=False)
        if result.returncode not in (0, 1):
            return ["git could not inspect generated contract state"]
        if result.returncode == 1:
            return ["generated contract tree has an uncommitted diff"]
    return []


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Validate AegisEvo documentation evidence")
    parser.add_argument(
        "--generated-contracts",
        type=Path,
        help="compare a freshly generated contract directory with contracts/v1",
    )
    return parser.parse_args()


def run(generated_contracts: Path | None = None) -> list[str]:
    readme_path = REPOSITORY_ROOT / "README.md"
    architecture_path = REPOSITORY_ROOT / "docs" / "architecture.md"
    workflow_path = REPOSITORY_ROOT / ".github" / "workflows" / "ci.yml"
    api_flow_path = REPOSITORY_ROOT / "crates" / "aegisevo-api" / "tests" / "api_flow.rs"
    evidence_path = REPOSITORY_ROOT / "docs" / "evidence" / "phase-1a-demo.json"
    phase_1b_evidence_path = (
        REPOSITORY_ROOT / "docs" / "evidence" / "phase-1b-durable-demo.json"
    )
    markdown_files = [readme_path, *sorted((REPOSITORY_ROOT / "docs").rglob("*.md"))]

    readme = readme_path.read_text(encoding="utf-8")
    architecture = architecture_path.read_text(encoding="utf-8")
    workflow = workflow_path.read_text(encoding="utf-8")
    api_flow_source = api_flow_path.read_text(encoding="utf-8")
    evidence = load_json_object(evidence_path)
    errors = check_demo_metrics(readme, evidence)
    errors.extend(check_phase_1b_evidence(phase_1b_evidence_path))
    errors.extend(check_phase_1b_ci_boundaries(workflow, api_flow_source))
    errors.extend(check_relative_links(markdown_files, REPOSITORY_ROOT))
    errors.extend(check_workspace_documentation(architecture, REPOSITORY_ROOT))
    errors.extend(check_forbidden_content(markdown_files, REPOSITORY_ROOT))
    errors.extend(
        f"{finding.path.relative_to(REPOSITORY_ROOT).as_posix()} contains {finding.kind}"
        for finding in scan_publication_tree(REPOSITORY_ROOT)
    )
    errors.extend(check_contract_tree_clean(REPOSITORY_ROOT))
    if generated_contracts is not None:
        errors.extend(
            check_generated_contracts(
                REPOSITORY_ROOT / "contracts" / "v1",
                generated_contracts.resolve(),
            )
        )
    return errors


def main() -> int:
    args = parse_args()
    errors = run(args.generated_contracts)
    if errors:
        for error in errors:
            print(f"error: {error}", file=sys.stderr)
        return 1
    print("documentation checks passed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
