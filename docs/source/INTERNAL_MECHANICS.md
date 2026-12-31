# Internal Architecture Reference: Event Bus, Clock, and Commitments

This document provides a deep dive into the internal mechanics of the core temporal and event-driven primitives in FABRIC-MCP.

## 1. EventBus: High-Speed Temporal Streaming

The `EventBus` is the central nervous system of FABRIC-MCP. It provides a time-ordered, ring-buffer-like stream of state changes that agents can query to build situational context.

### 1.1 Concurrency & Locking Model
To balance high-throughput event ingest with complex analytical queries, the `EventBus` utilizes a specialized concurrency model:

- **`tokio::sync::RwLock`**: The primary mechanism for protecting the `VecDeque<Event>` buffer.
- **Read-Heavy Optimization**: Since agents frequently query the bus (e.g., `latest()`, `query()`, `chord()`) but the frequency of `push()` operations is relatively lower than read volume when multiple agents are active, `RwLock` allows multiple concurrent readers.
- **O(1) Ingest**: The `push` operation is designed for minimal latency. If the buffer reaches its defined `capacity`, the oldest event is popped to maintain the ring-buffer property.
- **O(K) Query**: Queries iterate from the newest to the oldest event in the `VecDeque`. This ensures that the most relevant (recent) data is returned first and allowing the engine to terminate early once the `limit` is reached.

### 1.2 Query Logic & Filtering
Queries are executed via the `EventFilter` struct, allowing for multi-dimensional slicing of the event stream:

- **Temporal Slicing**: Using `since_t_plus_ms` and `until_t_plus_ms` to filter events within a specific windows of the monotonic clock.
- **Namespace Filtering**: Narrowing results to specific `channels` (e.g., `git`, `file`, `commitment`) or specific `agents`.
- **Key Prefixing**: Allowing for hierarchical discovery (e.g., querying all events for a specific directory prefix).

### 1.3 Event Flow Diagram

```mermaid
sequenceDiagram
    participant W as WorkspaceWatcher / Agent
    participant B as EventBus
    participant R as Reader (Agent/Resource)

    W->>B: push(Event)
    Note over B: Acquire Write Lock
    Note over B: If at capacity, pop_front()
    Note over B: push_back(Event)
    Note over B: Release Write Lock

    R->>B: query(EventFilter)
    Note over B: Acquire Read Lock
    Note over B: Iterate newest -> oldest
    Note over B: Apply filters (time, channel, key)
    Note over B: Collect up to limit
    B-->>R: Vec<Event>
    Note over B: Release Read Lock
```

---

## 2. FabricClock: The Dual-Time Primitive

The `FabricClock` provides the temporal foundation for the entire system, solving the problem of drift and non-monotonicity in distributed agent environments by providing two distinct time dimensions.

### 2.1 Monotonic T-Plus vs. Wall-Clock
Every `FabricTimestamp` contains two components:

1.  **`t_plus_ms` (The Canonical Order)**:
    - Measured as milliseconds elapsed since the `FabricMcpServer` process started.
    - **Purpose**: Guarantees strict monotonic ordering of events regardless of system clock adjustments (NTP slews, manual changes).
    - **Usage**: Used for all internal logic, ring buffer ordering, and deadline calculations.

2.  **`wall_clock` (The Human Reference)**:
    - An absolute `DateTime<Utc>` captured at server boot and incremented based on the monotonic delta.
    - **Purpose**: Provides a reference for persistence (SQLite), cross-session correlation, and human-readable logging.
    - **Usage**: Used for database storage and presenting time to the user.

### 2.2 Implementation Detail
The clock is implemented using `std::time::Instant` for the monotonic component to ensure immunity to system time jumps.

---

## 3. CommitmentEngine: The T-Minus State Machine

The `CommitmentEngine` manages "promises" made by agents. It transforms implicit intent into explicit, time-bounded obligations.

### 3.1 Commitment Lifecycle (State Machine)
A `Commitment` moves through a strictly defined set of states:

- **`Active`**: The default state upon creation. The agent is currently working towards the `deliverable`.
- **`Completed`**: The agent has explicitly resolved the commitment as successful.
- **`Failed`**: 
  - Transitioned manually by the agent if it cannot fulfill the goal.
  - Transitioned automatically by the `deadline_checker` if `now.t_plus_ms > deadline.t_plus_ms` while the status is `Active`.
- **`Cancelled`**: The commitment was aborted by a human or a higher-order system orchestrator.

### 3.2 The Deadline Checker Loop
The `CommitmentEngine` runs a background task (spawned in `main.rs`) that periodically audits the system state.

```mermaid
graph TD
    Start((Loop Start)) --> Tick[Wait 5s Interval]
    Tick --> Fetch[Load all Active Commitments from Store]
    Fetch --> Compare{deadline.t_plus < clock.now?}
    Compare -- Yes --> Transition[Set Status = Failed]
    Transition --> Emit[Push 'commitment.overdue' Event to Bus]
    Emit --> Next[Next Iteration]
    Compare -- No --> Next
    Next --> Tick
```

---

## 4. WorkspaceWatcher: Debounced Event Emission

The `WorkspaceWatcher` bridge the gap between the physical filesystem and the virtual event bus.

### 4.1 Debouncing Mechanism
Filesystem events (especially in large projects) can be extremely "chatty." To prevent the `EventBus` from being flooded and to ensure agents don't react to intermediate, partial file writes, the watcher implements a **500ms debounce**.

- **Wait-and-Verify**: When a file change is detected via the `notify` crate, the watcher does not immediately emit an event. Instead, it waits for a period of quiescence (500ms of no further changes to that specific file/path).
- **Event Batching**: This effectively batches a "burst" of writes into a single `file.write` event, representing the final state of the file after the operation completes.

### 4.2 Event Types Emitted
| Event Type | Trigger | Key Format |
| :--- | :--- | :--- |
| `file.write` | File content modification (debounced) | Relative path |
| `file.create` | New file creation | Relative path |
| `file.delete` | File removal | Relative path |
| `git.commit` | Change in `.git/refs/heads` | `git` channel |
| `git.branch` | Change in `HEAD` | `git` channel |
