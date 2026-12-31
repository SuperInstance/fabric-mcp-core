# Protocol & API Reference

This document serves as the formal technical specification for the FABRIC-MCP external interface. It defines the JSON-RPC tools and URI-based resources available to Model Context Protocol (MCP) clients.

## 1. Overview

FABRIC-MCP is a temporal event bus and commitment engine. It operates via the standard MCP `stdio` transport, allowing LLM agents to publish state changes, make time-bounded promises (commitments), and query the situational "chord" of the workspace.

---

## 2. Tools Reference

Tools are invoked via the MCP `tools/call` method. All tool responses follow the standard MCP JSON-RPC error/success patterns.

### 2.1 `emit`
**Purpose:** Publish an atomic event to the temporal bus.

**Input Schema:**
```json
{
  "type": "object",
  "properties": {
    "agent": {
      "type": "string",
      "description": "Agent ID. Use 'human' for user actions."
    },
    "channel": {
      "type": "string",
      "description": "Channel namespace (e.g., 'git', 'file', 'test', 'llm', 'agent', 'human', 'commitment')."
    },
    "event_type": {
      "type": "string",
      "description": "Category within channel (e.g., 'write', 'read', 'pass', 'fail', 'start', 'stop', 'heartbeat', 'alarm')."
    },
    "key": {
      "type": "string",
      "description": "The object identifier (e.g., file path, test name, commit hash)."
    },
    "value": {
      "type": "object",
      "description": "Structured payload containing event metadata."
    },
    "confidence": {
      "type": "number",
      "minimum": 0,
      "maximum": 1,
      "description": "Agent confidence in event accuracy (0.0 to 1.0)."
    },
    "payload_hash": {
      "type": "string",
      "description": "Optional hash of large binary data stored externally."
    }
  },
  "required": ["agent", "channel", "event_type", "key", "value"]
}
```

**Output Example:**
```json
{
  "content": [{
    "type": "text",
    "text": "{\"success\": true, \"event_id\": \"550e8400-e29b-41d4-a716-446655440000\", \"timestamp\": \"T+48291.234\"}"
  }]
}
```

**Errors:**
- `INVALID_PARAMS`: If `confidence` is out of range or required fields are missing.
- `INVALID_PARAMS`: If the `channel` is not registered.

---

### 2.2 `commit`
**Purpose:** Create a time-bounded promise (T-Minus commitment) to the system.

**Input Schema:**
```json
{
  "type": "object",
  "properties": {
    "agent": { "type": "string", "description": "The agent making the promise." },
    "deadline_seconds": { "type": "integer", "description": "Seconds from T-now until deadline." },
    "goal": { "type": "string", "description": "Human-readable intent." },
    "deliverable": { "type": "string", "description": "Measurable exit condition." },
    "blockers": { "type": "array", "items": { "type": "string" }, "description": "IDs of blocking commitments." },
    "parent_id": { "type": "string", "description": "Optional parent commitment ID." }
  },
  "required": ["agent", "deadline_seconds", "goal", "deliverable"]
}
```

**Output Example:**
```json
{
  "content": [{
    "type": "text",
    "text": "{\"commitment_id\": \"commit-uuid-123\", \"deadline\": \"T+600.000\", \"status\": \"active\"}"
  }]
}
```

---

### 2.3 `resolve`
**Purpose:** Finalize a commitment by marking it as `completed`, `failed`, or `cancelled`.

**Input Schema:**
```json
{
  "type": "object",
  "properties": {
    "commitment_id": { "type": "string" },
    "status": { "type": "string", "enum": ["completed", "failed", "cancelled"] },
    "agent": { "type": "string", "description": "Agent ID performing the resolution." }
  },
  "required": ["commitment_id", "status", "agent"]
}
```

**Authorization:** Only the agent that created the commitment can call `resolve`.
**Errors:**
- `FORBIDDEN`: If an agent attempts to resolve a commitment owned by another agent.

---

### 2.4 `query`
**Purpose:** Search the temporal event history using filters.

**Input Schema:**
```json
{
  "type": "object",
  "properties": {
    "since_seconds_ago": { "type": "integer" },
    "channels": { "type": "array", "items": { "type": "string" } },
    "agents": { "type": "array", "items": { "type": "string" } },
    "event_types": { "type": "array", "items": { "type": "string" } },
    "key_prefix": { "type": "string" },
    "limit": { "type": "integer", "default": 100 }
  }
}
```

**Output Example:**
```json
{
  "content": [{
    "type": "text",
    "text": "{\"events\": [...], \"count\": 42}"
  }]
}
```

---

### 2.5 `heartbeat`
**Purpose:** Signal agent presence and current task state.

**Input Schema:**
```json
{
  "type": "object",
  "properties": {
    "agent": { "type": "string" },
    "current_task": { "type": "string" },
    "channels": { "type": "array", "items": { "type": "string" } }
  },
  "required": ["agent"]
}
```

**Output Example:**
```json
{
  "content": [{
    "type": "text",
    "text": "{\"acknowledged\": true, \"server_time\": \"T+48291.234\"}"
  }]
}
```

---

## 3. Resources Reference

Resources are read-only URIs accessed via `resources/read`.

### 3.1 `fabric://now`
**Description:** Returns the current "Situational Chord" — a high-density snapshot of recent activity.
**Format:** `application/json`
**Content Structure:**
- `timestamp`: Current T-plus time.
- `chord`: Most recent event per channel.
- `active_commitments`: List of all non-finalized commitments.
- `online_agents`: List of currently active agents (based on heartbeats).

### 3.2 `fabric://history`
**Description:** Browses the event stream within a specific time window.
**URI Template:** `fabric://history?window={seconds}`
**Example:** `fabric://history?window=60` (last minute of events).

### 3.3 `fabric://commitments/active`
**Description:** Returns all active (non-completed/failed) commitments, sorted by earliest deadline.

### 3.4 `fabric://commitments/mine?agent={agent_id}`
**Description:** Returns active commitments specifically belonging to the requested agent.

### 3.5 `fabric://agents`
**Description:** Returns a list of all agents currently registered in the `AgentRegistry` (active within the last 120s).

---

## 4. Error Mapping

FABRIC-MCP maps internal errors to standard JSON-RPC/MCP error codes to ensure compatibility with all MCP clients.

| Internal Error | MCP Error Code | Description |
| :--- | :--- | :--- |
| `InvalidParams` | `-32602` | Provided tool arguments fail validation (e.g. range, required fields). |
| `Unauthorized` | `-32001` | Agent attempted to resolve a commitment it does not own. |
| `NotFound` | `-32602` | The requested resource (e.g. commitment ID) does not exist. |
| `BusFull` | `-32603` | Internal error: The event ring buffer has reached capacity and cannot accept more. |
| `StoreError` | `-32603` | Internal error: Database/Persistence failure. |
