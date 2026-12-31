# Implementation Roadmap: FABRIC-MCP v0.1.0

This roadmap breaks down the implementation of the FABRIC-MCP server into 5 actionable technical sprints. The goal is to move from a shell to a fully functional MCP server providing an Event Bus, Commitment Engine, and Situational Context.

## Sprint 1: Core Foundation & Temporal Engine
**Sprint Goal:** Establish the basic project structure, the monotonic T-plus clock, and the fundamental Event data model.

**Files to Create/Modify:**
- `Cargo.toml`: Project dependencies (`tokio`, `serde`, `chrono`, `uuid`, `thiserror`, etc.).
- `src/main.rs`: Entry point and initialization logic.
- `src/clock.rs`: `FabricClock` implementation.
- `src/event.rs`: `Event` and `FabricTimestamp` structures and validation.
- `src/error.rs`: Custom error types for the system.

**Core Logic:**
- Implement `FabricClock` using `std::time::Instant` for `t_plus_ms` and `chrono::Utc` for `wall_clock`.
- Define the `Event` schema with strict validation for `confidence`, `agent`, and `channel` constraints.
- Set up the async `tokio` runtime in `main.rs`.

**Verification Step:**
- Create a small test module that instantiates `FabricClock`, generates several `Event`s, and verifies that `t_plus_ms` is strictly monotonic and `wall_clock` is correctly derived.

---

## Sprint 2: The Event Bus & Persistence
**Sprint Goal:** Implement the high-speed in-memory ring buffer and the SQLite persistence layer.

**Files to Create/Modify:**
- `src/bus.rs`: `EventBus` with `RwLock<VecDeque<Event>>`.
- `src/store.rs`: `Store` trait and `SQLiteStore` implementation.
- `src/event.rs`: Add `EventFilter` for bus queries.

**Core Logic:**
- `EventBus`: Implement `push` (O(1) with capacity management) and `query` (iterator-based filtering).
- `SQLiteStore`: Implement the `Store` trait using `rusqlite` to persist events and commitments (schema setup).
- Ensure the `EventBus` can be queried by `t_plus_ms` ranges and channel/agent filters.

**Verification Step:**
- Unit test `EventBus` for ring-buffer behavior (popping oldest when at capacity).
- Integration test: Push 100 events, restart the application (simulated), and verify they are reloadable from `SQLiteStore`.

---

## Sprint 3: Commitment Engine & Task Management
**Sprint Goal:** Implement the T-minus promise system and the background deadline checker.

**Files to Create/Modify:**
- `src/commitment.rs`: `Commitment` and `CommitmentEngine` logic.
- `src/agent.rs`: `AgentRegistry` for tracking presence and heartbeats.
- `src/main.rs`: Add `deadline_checker` and `heartbeat_janitor` tokio tasks.

**Core Logic:**
- `CommitmentEngine`: Implement CRUD for commitments and the logic to transition status to `Failed` if a deadline passes.
- `Deadline Checker`: A background loop that runs every 5s, checking for overdue commitments and emitting `commitment.overdue` events to the `EventBus`.
- `AgentRegistry`: Handle agent heartbeats and prune stale agents.

**Verification Step:**
- Create a commitment with a deadline 2 seconds in the future. Wait 5 seconds and verify that an `overdue` event appears in the `EventBus` and the commitment status is updated in `SQLiteStore`.

---

## Sprint 4: MCP Protocol & Tooling
**Sprint Goal:** Implement the Model Context Protocol (MCP) interface to expose the system to LLM agents.

**Files to Create/Modify:**
- `src/protocol.rs`: JSON-RPC 2.0 framing and request routing.
- `src/server.rs`: MCP lifecycle (initialize, capabilities).
- `src/tools.rs`: Implementation of `emit`, `commit`, `resolve`, and `query` tools.
- `src/resources.rs`: Implementation of `fabric://now` resource.

**Core Logic:**
- Implement the stdio transport for JSON-RPC communication.
- Map MCP `tools/call` requests to `EventBus` and `CommitmentEngine` methods.
- Implement the `fabric://now` resource to return the latest $N$ events as a compressed snapshot.

**Verification Step:**
- Use an MCP client (or a simple python script) to:
    1. Call `initialize`.
    2. Call `tools/call` with `emit` to publish an event.
    3. Call `resources/read` for `fabric://now` to see the event.

---

## Sprint 5: Environmental Awareness & Final Integration
**Sprint Goal:** Add filesystem/git watching and finalize the system.

**Files to Create/Modify:**
- `src/watcher.rs`: `WorkspaceWatcher` using the `notify` crate.
- `src/channel.rs`: Channel registry and access control.
- `tests/integration_tests.rs`: Full system end-to-end tests.

**Core Logic:**
- `WorkspaceWatcher`: Monitor the workspace directory and emit `file.write` or `git.commit` events onto the `EventBus`.
- Implement debouncing for filesystem events to prevent event storms.
- Finalize error handling and ensure clean shutdown on SIGINT/SIGTERM.

**Verification Step:**
- Run the server in a workspace. Modify a file. Verify via the MCP `query` tool that a `file.write` event was automatically emitted to the bus.
- Run full suite of integration tests in `tests/`.
