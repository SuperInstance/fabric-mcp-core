# Changelog

## 0.1.1 — 2027-01-01

Prose hygiene patch. No code change. Present-tense unpublished claims
are corrected to publication truth: `fabric-mcp-core` 0.1.0 is live on crates.io.
Historical build-session measurements and dated HTTP 404 records stay.
`src/` and `tests/` are unchanged.

## 0.1.0 — 2026-12-31

- First unpublished crate at the 0.1.0 session. Subsequently published on crates.io.
- Std-only temporal core: `FabricClock`, ring-buffer `EventBus` with
  `EventFilter`, `CommitmentEngine`, `AgentRegistry`.
- Pre-registered kill battery: deadline expiry, filter correctness,
  illegal-transition refusal.
- MCP stdio transport and SQLite persistence are later sprints and are
  not in this crate.
