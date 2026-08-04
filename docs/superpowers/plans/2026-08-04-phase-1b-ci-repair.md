# Phase 1B CI Repair Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Restore a green Phase 1B CI gate by isolating PostgreSQL tests, narrowly handling the inactive RSA advisory, and preventing publication of private endpoint metadata.

**Architecture:** Keep portable workspace tests independent of PostgreSQL and run all SQLx integration tests only behind the existing `postgres-integration` feature. Preserve `cargo audit` as a blocking gate with one documented inactive-dependency exception. Extend the existing Python documentation checker so CI and publication boundaries remain executable policy.

**Tech Stack:** Rust 1.97.1, SQLx 0.8.6, GitHub Actions, Python 3.12, pytest, Ruff, mypy, cargo-audit 0.22.2

## Global Constraints

- Do not remove or weaken the PostgreSQL 17 integration job.
- Ignore only `RUSTSEC-2023-0071`; no severity threshold or wildcard audit exception.
- The exception is valid only while `cargo tree -i rsa -e normal` reports no active dependency path.
- Never print matching credential, endpoint, base URL, proxy, or request-header values.
- Preserve all existing tracked user changes.
- Follow red-green TDD for checker behavior and integration-test gating.

---

### Task 1: Gate the API PostgreSQL integration test

**Files:**
- Modify: `crates/aegisevo-api/tests/api_flow.rs:1`
- Test: `python/tests/test_documentation.py`

**Interfaces:**
- Consumes: Cargo feature `postgres-integration` from `crates/aegisevo-api/Cargo.toml`.
- Produces: An API integration-test target that is empty without the feature and executes with the feature.

- [ ] **Step 1: Add a failing source-boundary test**

Add to `python/tests/test_documentation.py`:

```python
API_FLOW_TEST = REPOSITORY_ROOT / "crates" / "aegisevo-api" / "tests" / "api_flow.rs"


def test_api_database_flow_requires_postgres_integration_feature() -> None:
    source = API_FLOW_TEST.read_text(encoding="utf-8")
    assert source.startswith('#![cfg(feature = "postgres-integration")]\n')
```

- [ ] **Step 2: Run the test and verify RED**

Run:

```powershell
python -m pytest python/tests/test_documentation.py::test_api_database_flow_requires_postgres_integration_feature -q
```

Expected: FAIL because `api_flow.rs` begins with `use`, not the feature gate.

- [ ] **Step 3: Add the minimal crate-level gate**

Insert at line 1 of `crates/aegisevo-api/tests/api_flow.rs`:

```rust
#![cfg(feature = "postgres-integration")]
```

- [ ] **Step 4: Verify portable and feature-enabled compilation**

Run:

```powershell
python -m pytest python/tests/test_documentation.py::test_api_database_flow_requires_postgres_integration_feature -q
cargo test -p aegisevo-api --test api_flow
cargo test -p aegisevo-api --features postgres-integration --test api_flow --no-run
```

Expected: pytest PASS; the no-feature Rust target runs zero tests without requesting
`DATABASE_URL`; feature-enabled test compilation succeeds.

- [ ] **Step 5: Commit**

```powershell
git add crates/aegisevo-api/tests/api_flow.rs python/tests/test_documentation.py
git commit -m "fix: isolate API postgres integration test"
```

---

### Task 2: Make the CI database boundary executable policy

**Files:**
- Modify: `scripts/check_docs.py`
- Modify: `python/tests/test_documentation.py`
- Verify: `.github/workflows/ci.yml`

**Interfaces:**
- Consumes: Workflow text and API integration-test source.
- Produces: `check_phase_1b_ci_boundaries(workflow: str, api_flow_source: str) -> list[str]`.

- [ ] **Step 1: Write failing unit tests for the boundary checker**

Import `check_phase_1b_ci_boundaries` and add:

```python
def test_ci_boundary_checker_rejects_ungated_database_test() -> None:
    workflow = CI_WORKFLOW.read_text(encoding="utf-8")
    errors = check_phase_1b_ci_boundaries(workflow, "use sqlx::PgPool;\n")
    assert "API database integration test is not feature-gated" in errors


def test_ci_boundary_checker_rejects_missing_postgres_environment() -> None:
    workflow = CI_WORKFLOW.read_text(encoding="utf-8").replace(
        "      DATABASE_URL:", "      REMOVED_DATABASE_URL:"
    )
    api_source = '#![cfg(feature = "postgres-integration")]\n'
    errors = check_phase_1b_ci_boundaries(workflow, api_source)
    assert "PostgreSQL CI job is missing DATABASE_URL" in errors
```

- [ ] **Step 2: Run the focused tests and verify RED**

Run:

```powershell
python -m pytest python/tests/test_documentation.py -k "ci_boundary_checker" -q
```

Expected: collection ERROR because `check_phase_1b_ci_boundaries` does not exist.

- [ ] **Step 3: Implement the checker**

Add to `scripts/check_docs.py`:

```python
def check_phase_1b_ci_boundaries(workflow: str, api_flow_source: str) -> list[str]:
    errors: list[str] = []
    if not api_flow_source.startswith('#![cfg(feature = "postgres-integration")]\n'):
        errors.append("API database integration test is not feature-gated")
    required = {
        "PostgreSQL CI job is missing DATABASE_URL": "DATABASE_URL:",
        "storage integration tests do not enable postgres-integration": (
            "cargo test -p aegisevo-storage --features postgres-integration"
        ),
        "API integration tests do not enable postgres-integration": (
            "cargo test -p aegisevo-api --features postgres-integration"
        ),
    }
    errors.extend(message for message, marker in required.items() if marker not in workflow)
    return errors
```

In `run()`, load `.github/workflows/ci.yml` and `crates/aegisevo-api/tests/api_flow.rs`, then extend
the error list with this checker.

- [ ] **Step 4: Verify the checker and repository**

Run:

```powershell
python -m pytest python/tests/test_documentation.py -k "ci_boundary_checker or api_database_flow" -q
python scripts/check_docs.py
```

Expected: all selected tests PASS and documentation checks pass.

- [ ] **Step 5: Commit**

```powershell
git add scripts/check_docs.py python/tests/test_documentation.py
git commit -m "test: enforce phase 1b CI boundaries"
```

---

### Task 3: Add the narrow RustSec exception

**Files:**
- Modify: `.github/workflows/ci.yml:118`
- Modify: `docs/release/phase-1b-report.md`
- Modify: `python/tests/test_documentation.py`

**Interfaces:**
- Consumes: `cargo-audit` advisory identifier and the inactive dependency evidence.
- Produces: A blocking audit command with exactly one reviewed exception.

- [ ] **Step 1: Strengthen the CI documentation test**

Extend `test_ci_runs_portable_and_postgres_phase_1b_gates`:

```python
assert "cargo audit --ignore RUSTSEC-2023-0071" in workflow
assert workflow.count("--ignore RUSTSEC-") == 1
assert "cargo tree -i rsa -e normal" in workflow
```

- [ ] **Step 2: Run the test and verify RED**

Run:

```powershell
python -m pytest python/tests/test_documentation.py::test_ci_runs_portable_and_postgres_phase_1b_gates -q
```

Expected: FAIL because CI still runs plain `cargo audit`.

- [ ] **Step 3: Update the audit step**

Replace the Rust audit step with:

```yaml
      - name: Verify inactive RSA advisory path
        shell: bash
        run: |
          if cargo tree -i rsa -e normal 2>&1 | grep -q '^rsa '; then
            echo "RUSTSEC-2023-0071 exception is invalid: rsa is active" >&2
            exit 1
          fi

      - name: Audit Rust dependencies
        # RUSTSEC-2023-0071 is lockfile-only through disabled sqlx-mysql.
        run: cargo audit --ignore RUSTSEC-2023-0071
```

The check intentionally fails if an active inverse dependency tree appears.

- [ ] **Step 4: Document the review condition**

Add a `Dependency Audit Exception` section to `docs/release/phase-1b-report.md` that records the
advisory, inactive `sqlx-mysql` origin, verification command, MySQL re-review trigger, and removal
condition when dependency resolution changes.

- [ ] **Step 5: Verify the active dependency graph and tests**

Run:

```powershell
cargo tree -i rsa -e normal
python -m pytest python/tests/test_documentation.py::test_ci_runs_portable_and_postgres_phase_1b_gates -q
python scripts/check_docs.py
```

Expected: Cargo prints `nothing to print`; Python checks PASS.

- [ ] **Step 6: Commit**

```powershell
git add .github/workflows/ci.yml docs/release/phase-1b-report.md python/tests/test_documentation.py
git commit -m "ci: document inactive RSA advisory exception"
```

---

### Task 4: Block private endpoint metadata from publication

**Files:**
- Modify: `scripts/check_docs.py`
- Modify: `python/tests/test_publication_safety.py`

**Interfaces:**
- Consumes: Publication candidate bytes.
- Produces: Pattern categories that reject endpoint configuration without printing matched values.

- [ ] **Step 1: Add failing privacy-scanner tests**

Add parameterized cases:

```python
@pytest.mark.parametrize(
    ("content", "kind"),
    [
        ("OPENAI_" + "BASE_URL=" + "https://" + "private.example/v1", "private model endpoint"),
        ("OPENAI_" + "API_BASE=" + "https://" + "private.example", "private model endpoint"),
        ("HTTPS_" + "PROXY=" + "http://" + "proxy.internal:8080", "private proxy configuration"),
        ('"base_' + 'url": "' + "https://" + 'private.example/v1"', "private model endpoint"),
    ],
)
def test_publication_scanner_rejects_private_connection_metadata(
    tmp_path: Path, content: str, kind: str
) -> None:
    path = tmp_path / "candidate.txt"
    path.write_text(content, encoding="utf-8")
    findings = scan_paths([path])
    assert [finding.kind for finding in findings] == [kind]
```

- [ ] **Step 2: Run and verify RED**

Run:

```powershell
python -m pytest python/tests/test_publication_safety.py -k private_connection_metadata -q
```

Expected: FAIL because only the loopback proxy pattern exists.

- [ ] **Step 3: Add category-only patterns**

Extend `FORBIDDEN_PATTERNS` with case-insensitive patterns matching assignment or structured keys
for `OPENAI_BASE_URL`, `OPENAI_API_BASE`, `base_url`, `HTTP_PROXY`, and `HTTPS_PROXY`. Match the
configuration key and value shape, but retain only the category in `PublicationFinding`.

Use:

```python
"private model endpoint": re.compile(
    r"(?i)(?:OPENAI_(?:BASE_URL|API_BASE)|[\"']base_url[\"'])\s*[:=]\s*[\"']?https?://"
),
"private proxy configuration": re.compile(
    r"(?i)(?:HTTP_PROXY|HTTPS_PROXY)\s*=\s*[\"']?https?://"
),
```

- [ ] **Step 4: Verify no matched value is printed**

Add an assertion that formats the finding exactly as the CLI does and confirms the private host is
absent:

```python
message = f"{findings[0].path.name} contains {findings[0].kind}"
assert "private.example" not in message
```

Run:

```powershell
python -m pytest python/tests/test_publication_safety.py -q
python scripts/check_docs.py
```

Expected: all tests PASS and the current repository has no publication finding.

- [ ] **Step 5: Commit**

```powershell
git add scripts/check_docs.py python/tests/test_publication_safety.py
git commit -m "security: block private endpoint publication"
```

---

### Task 5: Run the complete release gate

**Files:**
- Verify only; modify a task-owned file only if a command exposes a regression.

**Interfaces:**
- Consumes: Tasks 1-4.
- Produces: Fresh local release evidence and a remote-ready commit series.

- [ ] **Step 1: Run formatting and static checks**

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
python -m ruff check python scripts
python -m mypy python/aegisevo_evaluator scripts/check_docs.py scripts/build_brand_assets.py scripts/validate_logo_assets.py
```

Expected: all commands exit 0 with no warnings promoted to errors.

- [ ] **Step 2: Run portable tests**

```powershell
cargo test --workspace
python -m pytest python/tests -q
```

Expected: all tests pass; no `DATABASE_URL must be set` failure.

- [ ] **Step 3: Regenerate and compare contracts**

```powershell
cargo run -p aegisevo-cli -- contracts export --output .generated-contracts
python scripts/check_docs.py --generated-contracts .generated-contracts
python scripts/validate_logo_assets.py docs/brand
```

Expected: generated contracts match and documentation/privacy checks pass.

- [ ] **Step 4: Run dependency checks**

```powershell
cargo tree -i rsa -e normal
cargo audit --ignore RUSTSEC-2023-0071
python -m pip_audit python --strict --progress-spinner off
```

Expected: no active RSA path; no non-ignored Rust advisory; Python audit exits 0.

- [ ] **Step 5: Run PostgreSQL integration tests when PostgreSQL 17 is available**

```powershell
cargo test -p aegisevo-storage --features postgres-integration
cargo test -p aegisevo-api --features postgres-integration
```

Expected: all database integration tests pass. If local PostgreSQL is unavailable, record that the
GitHub PostgreSQL 17 job remains the required final evidence and do not claim local database
verification.

- [ ] **Step 6: Review repository state**

```powershell
git status --short
git log -5 --oneline
```

Expected: no unexpected generated files or unrelated staged changes.
