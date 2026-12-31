# PRE-REGISTRATION — fabric-mcp-core 0.1.0

**Frozen:** 2026-12-31, before the first `cargo test`.
**Status:** kill text and fixtures below are not moved after measurement. A failed kill is a deliverable. Thresholds are not retuned.
**Scope:** std-only temporal core. MCP stdio transport and SQLite persistence are later sprints and are not kill cells of this run.

## Source identities (sha256 of the copied design docs)

- `docs/source/INTERNAL_MECHANICS.md` `1ff26a341a69d16cc9bc2df867b39913cca1a930eea16474e2a55d52aa915115`
- `docs/source/PROTOCOL_SPEC.md` `5751c5c2842c1f7cb3862bafb2c7d72cc06d45cb5a1a19131bbc77aa691d6778`
- `docs/source/ROADMAP.md` `478b54a158e720d88939bf7bff59af885a95c909eb6408a8e6d0640fcd0e531b`
- `docs/source/ONBOARDING.md` `a5ffad2cb6d8c9e5911ada457400cbd7baa0340a4d0e04dfe9c8ff7a49449cf5`

Windows originals under `/mnt/c/Users/casey/fabric-mcp/` are not modified.

## What this crate is

The ROADMAP Sprint-1 clock and event model, plus the INTERNAL_MECHANICS primitives the task named for this core: `FabricClock`, ring-buffer `EventBus` with `EventFilter`, `CommitmentEngine`, `AgentRegistry`. Zero third-party dependencies. `#![forbid(unsafe_code)]`. MSRV 1.70. `publish = false`.

ROADMAP Sprint 1 named `tokio`, `serde`, `chrono`, and `uuid`. This core does not take those crates. That substitution is `[design]`, required by the std-only / zero-deps constraint of this deliverable.

## Open choices recorded as `[design]`

These are not spec pins. They are frozen here so tests do not invent them later.

1. Time-range filters are inclusive on both `since_t_plus_ms` and `until_t_plus_ms`.
2. An empty `channels` / `agents` / `event_types` list means "no restriction".
3. Default query `limit` is 100, matching PROTOCOL_SPEC.
4. Query results iterate newest to oldest and stop at `limit`.
5. Ring overflow pops the oldest event. PROTOCOL_SPEC `BusFull` is not raised by this core.
6. Channel registry is Sprint 5. This core accepts any non-empty channel string.
7. Event `value` is stored as a string. Prefix match on that string is `payload_prefix`. Key prefix match is `key_prefix`.
8. Missing `confidence` defaults to `1.0`. Values outside `[0.0, 1.0]` and NaN are `InvalidParams`.
9. Event ids are `evt-` plus a zero-padded counter. Commitment ids are `cmt-` plus a zero-padded counter. Not RFC 4122.
10. `wall_unix_ms = boot_wall_unix_ms + t_plus_ms`. `t_plus_ms` is milliseconds since clock start and is non-decreasing. Two samples in the same millisecond may share a value.
11. Deadline comparison is the INTERNAL_MECHANICS predicate: overdue iff `status == Active` and `now.t_plus_ms > deadline.t_plus_ms`. Equality is not overdue.
12. `deadline_seconds` is added as `deadline_seconds * 1000` to `created.t_plus_ms`.
13. The 5-second deadline loop and the heartbeat janitor are later-sprint background tasks. This core exposes `check_deadlines(now)` and `online(now)` for the caller to invoke.
14. An agent is online iff `now.t_plus_ms - last_heartbeat.t_plus_ms <= 120_000`, matching `fabric://agents` "active within the last 120s". A heartbeat at exactly 120_000 ms remains online.
15. Resolve authorization: only the creating agent may resolve. A different agent is `Unauthorized`.
16. Terminal statuses `Completed`, `Failed`, and `Cancelled` accept no further transition.

## Kill battery (frozen)

A kill HOLDS only when every clause of that kill is true. Partial success is FAIL.

### K-DEADLINE — deadline-expiry kill

Fixture, manual timestamps, boot wall `1_000_000`:

- `c_due`: created at `t_plus_ms = 0`, `deadline_seconds = 1`, so deadline `t_plus_ms = 1000`.
- `c_later`: created at `t_plus_ms = 0`, `deadline_seconds = 5`, so deadline `t_plus_ms = 5000`.
- `c_done`: created at `t_plus_ms = 0`, `deadline_seconds = 1`, resolved `Completed` at `t_plus_ms = 500` by the owner.

Checks:

1. `check_deadlines(now = 1000)` leaves `c_due` **Active**, `c_later` **Active**, `c_done` **Completed**. Overdue events emitted: **0**.
2. `check_deadlines(now = 1001)` sets `c_due` to **Failed**, leaves `c_later` **Active**, leaves `c_done` **Completed**. Overdue events emitted: **1**, channel `commitment`, event_type `overdue`, key = `c_due` id.
3. A second `check_deadlines(now = 1001)` emits **0** further overdue events. `c_due` stays **Failed**.

K-DEADLINE HOLDS iff clauses 1–3 all hold.

### K-FILTER — filter-correctness kill

Bus capacity 16. Five events pushed in this order, each with the given `t_plus_ms`:

| seq | t_plus_ms | agent | channel | event_type | key | value |
|---|---|---|---|---|---|---|
| 1 | 10 | a1 | file | write | src/a.rs | `{"n":1}` |
| 2 | 20 | a1 | file | write | src/b.rs | `{"n":2}` |
| 3 | 30 | a2 | git | commit | abc | `{"n":3}` |
| 4 | 40 | a1 | commitment | start | c1 | `{"goal":"x"}` |
| 5 | 50 | a2 | file | write | src/a.rs | `{"n":1}` |

Expected query results, newest to oldest, identified by `(t_plus_ms, key)`:

| filter | expected |
|---|---|
| channels=`[file]` | (50, src/a.rs), (20, src/b.rs), (10, src/a.rs) |
| agents=`[a1]` | (40, c1), (20, src/b.rs), (10, src/a.rs) |
| since=20, until=40 | (40, c1), (30, abc), (20, src/b.rs) |
| key_prefix=`src/` | (50, src/a.rs), (20, src/b.rs), (10, src/a.rs) |
| payload_prefix=`{"n":1}` | (50, src/a.rs), (10, src/a.rs) |
| channels=`[file]`, limit=2 | (50, src/a.rs), (20, src/b.rs) |
| event_types=`[commit]` | (30, abc) |

K-FILTER HOLDS iff every row matches exactly (same length, same order, same `(t_plus_ms, key)`). Mismatch count must be **0/7**.

### K-STATE — illegal-transition refusal kill

Owner agent `a1`, other agent `a2`.

Legal transitions, each from a fresh Active commitment:

- Active → Completed by owner: succeeds, status Completed
- Active → Failed by owner: succeeds, status Failed
- Active → Cancelled by owner: succeeds, status Cancelled

Illegal attempts, each on a fresh commitment after the named setup:

- Completed then Failed by owner: refused `IllegalTransition`, status stays Completed
- Completed then Cancelled by owner: refused `IllegalTransition`, status stays Completed
- Failed then Completed by owner: refused `IllegalTransition`, status stays Failed
- Cancelled then Completed by owner: refused `IllegalTransition`, status stays Cancelled
- Active then Completed by `a2`: refused `Unauthorized`, status stays Active

K-STATE HOLDS iff legal successes = **3/3** and illegal refusals = **5/5**, with status unchanged on every refusal.

## Sprint-1 acceptance (ROADMAP), not a kill

- `FabricClock` samples are non-decreasing in `t_plus_ms`.
- After a sleep of at least 2 ms, a later sample has strictly greater `t_plus_ms`.
- `wall_unix_ms == boot_wall_unix_ms + t_plus_ms` on every sample.
- Event validation rejects empty required fields and confidence outside `[0, 1]`.

## What is NOT in this run

- MCP stdio / JSON-RPC tools and resources
- SQLite persistence
- tokio runtime and background 5s / janitor loops
- WorkspaceWatcher debounce
- Channel registry
- crates.io publish
