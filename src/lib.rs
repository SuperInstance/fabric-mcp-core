#![forbid(unsafe_code)]
#![deny(missing_docs)]

//! Std-only temporal core for fabric-mcp.
//!
//! This crate is the in-process engine: a dual clock, a ring-buffer event
//! bus, a commitment state machine, and an agent heartbeat registry. It does
//! **not** speak MCP stdio and it does **not** persist to SQLite. Those are
//! later sprints.
//!
//! ```
//! use fabric_mcp_core::{
//!     manual_timestamp, CommitmentDraft, CommitmentEngine, CommitmentStatus,
//!     EventBus, EventDraft, EventFilter,
//! };
//!
//! let bus = EventBus::new(8).unwrap();
//! let t0 = manual_timestamp(1_000_000, 0);
//! bus.push(
//!     EventDraft {
//!         agent: "a1".into(),
//!         channel: "file".into(),
//!         event_type: "write".into(),
//!         key: "src/lib.rs".into(),
//!         value: "{\"n\":1}".into(),
//!         confidence: Some(1.0),
//!         payload_hash: None,
//!     },
//!     t0,
//! )
//! .unwrap();
//!
//! let hits = bus.query(&EventFilter {
//!     channels: vec!["file".into()],
//!     ..EventFilter::default()
//! });
//! assert_eq!(hits.len(), 1);
//!
//! let engine = CommitmentEngine::new();
//! let c = engine
//!     .commit(
//!         CommitmentDraft {
//!             agent: "a1".into(),
//!             deadline_seconds: 1,
//!             goal: "ship".into(),
//!             deliverable: "core".into(),
//!             blockers: vec![],
//!             parent_id: None,
//!         },
//!         t0,
//!     )
//!     .unwrap();
//! let done = engine
//!     .resolve(&c.id, CommitmentStatus::Completed, "a1")
//!     .unwrap();
//! assert_eq!(done.status, CommitmentStatus::Completed);
//! ```

pub mod agent;
pub mod bus;
pub mod clock;
pub mod commitment;
pub mod error;
pub mod event;

pub use agent::{AgentRecord, AgentRegistry, ONLINE_WINDOW_MS};
pub use bus::EventBus;
pub use clock::{manual_timestamp, FabricClock, FabricTimestamp};
pub use commitment::{Commitment, CommitmentDraft, CommitmentEngine, CommitmentStatus};
pub use error::Error;
pub use event::{Event, EventDraft, EventFilter, DEFAULT_QUERY_LIMIT};

#[doc = include_str!("../README.md")]
const _: () = ();
