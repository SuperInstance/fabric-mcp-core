# Engineering Onboarding Guide

Welcome to the FABRIC-MCP project! We are excited to have you join our team of engineers building the next generation of temporal, event-driven agent infrastructure.

This guide is designed to get you up to speed with our codebase, architecture, and development workflow as quickly as possible.

## 1. Project Brief

**FABRIC-MCP** is a Model Context Protocol (MCP) server implementation designed for high-fidelity, temporal agent interactions. Unlike standard state-based MCP implementations, FABRIC-MCP treats the world as a continuous stream of events.

### Core Pillars:
- **Temporal Awareness:** Using a monotonic `FabricClock` to ensure strict event ordering.
- **Event-Driven State:** A high-speed `EventBus` that allows agents to query the history of the environment.
- **Commitment Tracking:** A `CommitmentEngine` that manages agent intentions and deadlines via a formal state machine.
- **Filesystem Bridge:** A `WorkspaceWatcher` that translates physical file changes into the virtual temporal event stream.

## 2. Local Setup

### Prerequisites
To contribute to this project, you will need the following installed on your local machine:
- **Rust Toolchain:** Latest stable version (managed via `rustup`).
- **Cargo:** Included with the Rust toolchain.
- **Git:** For version control.

### Getting Started
1. **Clone the Repository:**
   ```bash
   git clone <repository-url>
   cd fabric-mcp
   ```

2. **Build the Project:**
   Verify your environment by building the project from scratch:
   ```bash
   cargo build
   ```

3. **Run Tests:**
   Ensure all existing functionality is intact:
   ```bash
   cargo test
   ```

## 3. Architecture Overview

The system is built around four primary components. For a deep dive into the mathematical and concurrency models of these components, please refer to [INTERNAL_MECHANICS.md](./docs/architecture/INTERNAL_MECHANICS.md).

- **`EventBus`**: A ring-buffer-based stream of `Event` objects. It uses `tokio::sync::RwLock` to allow high-concurrency reads by multiple agents while maintaining a strict O(1) ingestion latency.
- **`FabricClock`**: A dual-time primitive providing both a monotonic `t_plus_ms` (for internal ordering) and a human-readable `wall_clock` (for logging/persistence).
- **`CommitmentEngine`**: A state machine that tracks agent "promises," moving them from `Active` to `Completed`, `Failed` (via deadline expiration), or `Cancelled`.
- **`WorkspaceWatcher`**: A debounced filesystem observer that converts OS-level file events into `fabric` namespace events.

## 4. First 4 Hours

Your goal for your first few hours is to achieve a "running state" and verify you can interact with the system.

### Checklist:
- [ ] **Step 1: Run the Server**
  Compile and launch the server in your terminal:
  ```bash
  cargo run
  ```
- [ ] **Step 2: Verify Tool Availability**
  Use an MCP client (or a simple mock client script) to list available tools. You should see the core toolset (e.g., `emit`, `query_bus`).
- [ ] **Step 3: Test the `emit` tool**
  Manually trigger a tool call to emit a test event and verify it appears in the `EventBus`.
- [ ] **Step 4: Explore the Documentation**
  Review the `docs/` directory to understand the protocol and implementation roadmap.

## 5. Development Workflow

### Coding Standards
- **Rust Idioms:** We follow standard Rust API guidelines. Prefer `Result` for error handling and avoid `unwrap()` in production code.
- **Async/Await:** The project is built on `tokio`. Ensure all async operations are non-blocking and properly awaited.
- **Documentation:** All new public functions and modules must have doc comments (`///`).

### Testing Expectations
- **Unit Tests:** Write unit tests for all new logic in the same module (using `#[cfg(test)]`).
- **Integration Tests:** New features involving the `EventBus` or `CommitmentEngine` should include integration tests to verify temporal correctness.
- **CI:** All PRs must pass the existing test suite before being considered for review.

### Contributing
1. **Create a Branch:** `git checkout -b feature/your-feature-name`
2. **Implement & Test:** Write your code and accompanying tests.
3. **Submit PR:** Provide a clear description of the change and any architectural implications.

---
*Happy Hacking! If you run into blockers, reach out to the engineering lead on Telegram.*
