# Task 10 report

## Files

- Added `crates/aegisevo-domain/src/harness_search.rs`.
- Exported the search API from `crates/aegisevo-domain/src/lib.rs`.
- Added `crates/aegisevo-domain/tests/harness_search.rs`.

## Design

`HarnessGene` maps normalized failure pathology to one or more permitted genome roots. Structured
patches are applied through the existing patch validator, which verifies canonical parent identity
and rejects any root outside the pathology-specific allowlist. The resulting child is
content-addressed with the existing canonical candidate ID function.

`successive_halving` accepts only candidate IDs and normalized safety, score, and cost summaries.
It allocates equally in each round, vetoes unsafe or unobserved candidates, ranks safe candidates
by resolved score, normalized cost, then candidate ID, and halves survivors between rounds.
Allocation and elimination records carry SHA-256 canonical evidence digests; no task input,
trajectory, connection metadata, raw output, or API domain is represented.

## TDD Evidence

- RED: the initial harness-search test failed to compile because the requested public search API
  did not exist.
- GREEN: `cargo test -p aegisevo-domain --test harness_search` passed 9 tests.
- RED: the permitted-root coverage test failed because `coordination_protocol` was unreachable.
- GREEN: routing evaluator disagreement to coordination protocol made that test pass.
- Boundary regression: a zero-round search now advances no unexamined candidate.

## Verification

- Passed: `cargo fmt --check`.
- Passed: `git diff --check`.
- Passed: `cargo test -p aegisevo-domain --test harness_search` (9 passed).
- `cargo test -p aegisevo-domain` compiled and ran 52 tests successfully through the patch suite,
  then Windows application control blocked the `promotion` executable before it started with
  `os error 4551`. Three direct retries, including one outside the sandbox, received the same
  policy denial. This is an environment verification limitation, not a test assertion failure.

## Commit

`feat: add pathology-directed harness search`

## Concerns

The complete domain suite cannot be reported green until workstation application control permits
the generated `promotion` test executable to run.

## Independent Review Fixes

- Safety vetoes are aggregated independently of metric validity, so an invalid score or cost can
  never erase a veto.
- Pathology-directed child creation now registers the generated canonical child and mutation edge
  through `LineageDag::insert_candidate`, enforcing the existing parent, edge-count, cycle, and
  provenance rules.
- Valid duplicate observations are sorted before floating-point aggregation, making rankings and
  content-addressed evidence invariant under observation reordering.
- Search candidates and observations must use canonical `cand_<64 lowercase hex>` identifiers;
  malformed identifiers return `DomainError::InvalidCandidateId` before decisions are created.

### Fix TDD Evidence

- RED: the focused suite failed to compile because the lineage-aware child API, fallible search
  result, provenance type, and invalid-ID error did not exist.
- GREEN: `cargo test -p aegisevo-domain --test harness_search` passed 13 tests.
- Full-suite retry: library tests passed, then Windows application control blocked the generated
  `archive` test executable before execution with `os error 4551`.
