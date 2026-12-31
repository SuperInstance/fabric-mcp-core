# RESULTS — fabric-mcp-core 0.1.0

Measured 2026-12-31 after the pre-registration freeze.
`PRE-REGISTRATION.md` sha256 `35882af9909f77d2aef40bae04fc10de2463d237996a3a7cc2aa9c12906c308d`.
The freeze was recorded before the first `cargo test`. `target/` did not
exist at freeze time. Thresholds were not moved after the first run.

MCP stdio transport and SQLite persistence are later sprints. They are not
cells of this run.

## Toolchains

| Toolchain | Command | Result |
|---|---|---|
| stable rustc 1.99.1 | `cargo test` | 16/16 (14 integration + 2 doctest) |
| stable rustc 1.99.1 | `cargo test --all-targets` | 14/14 (CI shape, no doctest) |
| MSRV rustc 1.70.0 | `cargo +1.70.0 test` | 16/16 |
| MSRV rustc 1.70.0 | `cargo +1.70.0 test --all-targets` | 14/14 |
| stable | `cargo clippy --all-targets -- -D warnings` | clean |
| stable | `cargo fmt --check` | clean |

The lib unit-test binary ran 0/0 tests. That zero is an empty binary, not
an extra passing check.

Integration split of the 14: core 5/5, freeze 1/1, kills 3/3, sprint1 5/5.

## Kill battery

A kill HOLDS only when every frozen clause is true.

| Kill | Measured | Denominator | Verdict |
|---|---|---|---|
| K-DEADLINE | clauses 3/3 held | 3 clauses | HOLDS |
| K-FILTER | mismatch 0/7 | 7 filters | HOLDS |
| K-STATE | legal 3/3, illegal refusals 5/5 | 3 legal + 5 illegal | HOLDS |

K-DEADLINE detail, manual timestamps, boot wall `1_000_000`:

- `check_deadlines(now = 1000)`: `c_due` Active, `c_later` Active, `c_done`
  Completed, overdue events 0.
- `check_deadlines(now = 1001)`: `c_due` Failed, `c_later` Active, `c_done`
  Completed, overdue events 1, channel `commitment`, event_type `overdue`,
  key = `c_due` id.
- second `check_deadlines(now = 1001)`: overdue events still 1, `c_due`
  stays Failed.

K-FILTER printed `K-FILTER mismatch 0/7`.
K-STATE printed `K-STATE legal 3/3 illegal refusals 5/5`.

## Sprint-1 acceptance (ROADMAP), not a kill

| Check | Measured |
|---|---|
| `t_plus_ms` non-decreasing across 32 samples | pass |
| after ≥2 ms sleep, later `t_plus_ms` strictly greater | pass |
| `wall_unix_ms == boot_wall_unix_ms + t_plus_ms` | pass |
| empty required fields rejected | 5/5 |
| confidence outside `[0, 1]` or non-finite rejected | 5/5 |

## Extra core checks, not kills

| Check | Measured |
|---|---|
| ring capacity 2 pops oldest | pass |
| heartbeat online at 120_000 ms, offline at 120_001 ms | pass |
| chord keeps newest event per channel | pass |
| empty filter lists mean no restriction | pass |
| default query limit 100 | pass |
| PRE-REGISTRATION.md still matches freeze hash | pass |

## What this run does not cover

- MCP stdio / JSON-RPC
- SQLite persistence
- tokio background loops
- WorkspaceWatcher
- Channel registry
- crates.io publish
