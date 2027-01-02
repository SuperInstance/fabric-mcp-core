# fabric-mcp-core

In-process temporal core for the fabric-mcp design: a dual clock, a
ring-buffer event bus, a commitment state machine, and an agent heartbeat
registry.

This crate is a library. It does not speak MCP stdio, and it does not
persist to SQLite. Those belong to later sprints of the fabric-mcp
roadmap. The Windows design tree under `/mnt/c/Users/casey/fabric-mcp/`
is the source spec; copies of the four design documents live in
`docs/source/`.

## What a stranger can verify

Clone the repository and run:

```text
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

Those commands re-derive the frozen kill battery in `PRE-REGISTRATION.md`:

- deadline expiry: equality at the deadline stays Active; one millisecond
  later the overdue commitment is Failed and one `commitment` / `overdue`
  event is on the bus;
- filter correctness: 7/7 planted queries match the frozen `(t_plus_ms, key)`
  rows, mismatch 0/7;
- state machine: legal transitions 3/3, illegal refusals 5/5, status
  unchanged on every refusal.

```rust
use fabric_mcp_core::{
    manual_timestamp, CommitmentDraft, CommitmentEngine, CommitmentStatus,
    EventBus, EventDraft, EventFilter,
};

let bus = EventBus::new(8).unwrap();
let t0 = manual_timestamp(1_000_000, 0);
bus.push(
    EventDraft {
        agent: "a1".into(),
        channel: "file".into(),
        event_type: "write".into(),
        key: "src/lib.rs".into(),
        value: "{\"n\":1}".into(),
        confidence: Some(1.0),
        payload_hash: None,
    },
    t0,
)
.unwrap();

let hits = bus.query(&EventFilter {
    channels: vec!["file".into()],
    ..EventFilter::default()
});
assert_eq!(hits.len(), 1);

let engine = CommitmentEngine::new();
let c = engine
    .commit(
        CommitmentDraft {
            agent: "a1".into(),
            deadline_seconds: 1,
            goal: "ship".into(),
            deliverable: "core".into(),
            blockers: vec![],
            parent_id: None,
        },
        t0,
    )
    .unwrap();
let done = engine
    .resolve(&c.id, CommitmentStatus::Completed, "a1")
    .unwrap();
assert_eq!(done.status, CommitmentStatus::Completed);
```

## What this crate contains

| Primitive | Role |
|---|---|
| `FabricClock` | Monotonic `t_plus_ms` from `Instant`, plus `wall_unix_ms = boot + t_plus_ms` |
| `EventBus` | `VecDeque` ring, O(1) push, newest-to-oldest `query` |
| `EventFilter` | Channel, agent, event type, inclusive time range, key prefix, payload prefix |
| `CommitmentEngine` | Active → Completed / Failed / Cancelled; `check_deadlines` |
| `AgentRegistry` | Heartbeats; online iff last heartbeat is within 120_000 ms |

Zero third-party dependencies. `#![forbid(unsafe_code)]`. MSRV 1.70.
`publish = false` at the 0.1.0 session. Dual license MIT OR Apache-2.0. Subsequently published on crates.io (max 0.1.0 at this prose correction).

## Spec versus this core

ROADMAP Sprint 1 names the clock and the `Event` model, and it names
`tokio`, `serde`, `chrono`, and `uuid`. This deliverable is std-only, so
those crates are not used. That substitution is `[design]`.

The task for this repository also asked for the INTERNAL_MECHANICS
primitives: ring-buffer bus, commitment engine, and agent registry. Those
are in this core as in-memory methods. ROADMAP still places SQLite,
the 5-second deadline loop, the heartbeat janitor, MCP stdio, and the
workspace watcher in later sprints.

PROTOCOL_SPEC `BusFull` is not raised. At capacity the ring pops the
oldest event, matching INTERNAL_MECHANICS. Channel registration is
Sprint 5; this core accepts any non-empty channel string.

Open choices the spec leaves free are listed as `[design]` in
`PRE-REGISTRATION.md`. Measured results are in `RESULTS.md`.

## Later sprints, not in this crate

- MCP stdio / JSON-RPC tools (`emit`, `commit`, `resolve`, `query`,
  `heartbeat`) and resources (`fabric://now`, `fabric://agents`, …)
- SQLite persistence
- tokio runtime and background 5 s / janitor loops
- WorkspaceWatcher 500 ms debounce
- Channel registry
- crates.io publish

## License

MIT OR Apache-2.0 — see [`LICENSE-MIT`](LICENSE-MIT) and [`LICENSE-APACHE`](LICENSE-APACHE).
