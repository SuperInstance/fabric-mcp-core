//! Ring-buffer event bus with O(1) push and newest-to-oldest query.

use crate::clock::FabricTimestamp;
use crate::error::Error;
use crate::event::{Event, EventDraft, EventFilter};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::RwLock;

/// In-memory ring buffer of events.
///
/// Push is O(1): at capacity the oldest event is dropped. Query walks newest
/// to oldest and stops at the filter limit. The lock is `std::sync::RwLock`
/// (`[design]`; INTERNAL_MECHANICS names `tokio::sync::RwLock`).
pub struct EventBus {
    capacity: usize,
    inner: RwLock<VecDeque<Event>>,
    next_id: AtomicU64,
}

impl EventBus {
    /// Create a bus that retains at most `capacity` events.
    pub fn new(capacity: usize) -> Result<Self, Error> {
        if capacity == 0 {
            return Err(Error::InvalidParams(
                "event bus capacity must be > 0".to_string(),
            ));
        }
        Ok(Self {
            capacity,
            inner: RwLock::new(VecDeque::with_capacity(capacity)),
            next_id: AtomicU64::new(1),
        })
    }

    /// Configured ring capacity.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Number of events currently retained.
    pub fn len(&self) -> usize {
        self.read_buf().len()
    }

    /// True when the ring holds no events.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Validate, stamp, and append an event. Drops the oldest event when full.
    pub fn push(&self, draft: EventDraft, timestamp: FabricTimestamp) -> Result<Event, Error> {
        let confidence = draft.validate()?;
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let event = Event {
            event_id: format!("evt-{id:016x}"),
            timestamp,
            agent: draft.agent,
            channel: draft.channel,
            event_type: draft.event_type,
            key: draft.key,
            value: draft.value,
            confidence,
            payload_hash: draft.payload_hash,
        };
        let mut buf = self.write_buf();
        if buf.len() == self.capacity {
            buf.pop_front();
        }
        buf.push_back(event.clone());
        Ok(event)
    }

    /// Newest event, if any.
    pub fn latest(&self) -> Option<Event> {
        self.read_buf().back().cloned()
    }

    /// Filter the ring newest-to-oldest, stopping at the effective limit.
    pub fn query(&self, filter: &EventFilter) -> Vec<Event> {
        let limit = filter.effective_limit();
        if limit == 0 {
            return Vec::new();
        }
        let buf = self.read_buf();
        let mut out = Vec::new();
        for event in buf.iter().rev() {
            if filter.matches(event) {
                out.push(event.clone());
                if out.len() == limit {
                    break;
                }
            }
        }
        out
    }

    /// Most recent event per channel, newest channel first.
    ///
    /// This is the in-memory "chord" named by `fabric://now`. The MCP resource
    /// itself is a later sprint.
    pub fn chord(&self) -> Vec<Event> {
        let buf = self.read_buf();
        let mut seen = Vec::new();
        let mut out = Vec::new();
        for event in buf.iter().rev() {
            if seen.iter().any(|c: &String| c == &event.channel) {
                continue;
            }
            seen.push(event.channel.clone());
            out.push(event.clone());
        }
        out
    }

    fn read_buf(&self) -> std::sync::RwLockReadGuard<'_, VecDeque<Event>> {
        self.inner.read().unwrap_or_else(|p| p.into_inner())
    }

    fn write_buf(&self) -> std::sync::RwLockWriteGuard<'_, VecDeque<Event>> {
        self.inner.write().unwrap_or_else(|p| p.into_inner())
    }
}
