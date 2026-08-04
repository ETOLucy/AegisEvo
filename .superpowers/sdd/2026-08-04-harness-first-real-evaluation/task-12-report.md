# Task 12 report

Implemented strict three-arm paired report aggregation and the local `aegisevo report` command.
Reports include paired bootstrap differences, resolved and mean scores, safety, token categories,
calls, latency, estimated cost, failure distribution, and separately counted infrastructure
invalidations. Development and final reports are explicitly staged; stage mismatches fail closed.

TDD evidence:

- RED domain: report types were absent.
- GREEN domain: `cargo test -p aegisevo-domain --test report`, 4 passed.
- RED CLI: `report` was an unrecognized command.
- GREEN CLI: full CLI integration suite, 4 passed.

Workspace all-target check, formatting, diff check, documentation scan, and all-target/all-feature
Clippy with warnings denied passed.
