//! Event record, draft validation, and query filter.

use crate::clock::FabricTimestamp;
use crate::error::Error;

/// Default query limit from PROTOCOL_SPEC `query.limit`.
pub const DEFAULT_QUERY_LIMIT: usize = 100;

/// A published event on the temporal bus.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// Bus-assigned identifier.
    pub event_id: String,
    /// Clock sample at publish time.
    pub timestamp: FabricTimestamp,
    /// Publishing agent.
    pub agent: String,
    /// Channel namespace.
    pub channel: String,
    /// Category within the channel.
    pub event_type: String,
    /// Object identifier (path, test name, commitment id, ...).
    pub key: String,
    /// Structured payload stored as text.
    ///
    /// `[design]` The protocol names a JSON object. This std-only core stores
    /// the payload as a string and does not parse it.
    pub value: String,
    /// Agent confidence in `[0.0, 1.0]`.
    pub confidence: f64,
    /// Optional hash of large binary data stored externally.
    pub payload_hash: Option<String>,
}

/// Caller-supplied event fields before the bus stamps id and time.
#[derive(Clone, Debug, PartialEq)]
pub struct EventDraft {
    /// Publishing agent.
    pub agent: String,
    /// Channel namespace.
    pub channel: String,
    /// Category within the channel.
    pub event_type: String,
    /// Object identifier.
    pub key: String,
    /// Payload text.
    pub value: String,
    /// Confidence in `[0.0, 1.0]`. `None` defaults to `1.0` (`[design]`).
    pub confidence: Option<f64>,
    /// Optional external payload hash.
    pub payload_hash: Option<String>,
}

impl EventDraft {
    /// Validate required fields and confidence.
    pub fn validate(&self) -> Result<f64, Error> {
        require_nonempty("agent", &self.agent)?;
        require_nonempty("channel", &self.channel)?;
        require_nonempty("event_type", &self.event_type)?;
        require_nonempty("key", &self.key)?;
        require_nonempty("value", &self.value)?;
        let confidence = self.confidence.unwrap_or(1.0);
        if !confidence.is_finite() || !(0.0..=1.0).contains(&confidence) {
            return Err(Error::InvalidParams(
                "confidence must be a finite number in [0.0, 1.0]".to_string(),
            ));
        }
        Ok(confidence)
    }
}

/// Multi-dimensional slice of the event stream.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EventFilter {
    /// Inclusive lower bound on `t_plus_ms`. `[design]` inclusive.
    pub since_t_plus_ms: Option<u64>,
    /// Inclusive upper bound on `t_plus_ms`. `[design]` inclusive.
    pub until_t_plus_ms: Option<u64>,
    /// Restrict to these channels. Empty means no restriction. `[design]`
    pub channels: Vec<String>,
    /// Restrict to these agents. Empty means no restriction. `[design]`
    pub agents: Vec<String>,
    /// Restrict to these event types. Empty means no restriction. `[design]`
    pub event_types: Vec<String>,
    /// Keep events whose `key` starts with this prefix.
    pub key_prefix: Option<String>,
    /// Keep events whose `value` starts with this prefix.
    pub payload_prefix: Option<String>,
    /// Maximum events to return. `None` uses [`DEFAULT_QUERY_LIMIT`].
    pub limit: Option<usize>,
}

impl EventFilter {
    /// Effective limit after applying the protocol default.
    pub fn effective_limit(&self) -> usize {
        self.limit.unwrap_or(DEFAULT_QUERY_LIMIT)
    }

    /// True when `event` survives every populated clause.
    pub fn matches(&self, event: &Event) -> bool {
        if let Some(since) = self.since_t_plus_ms {
            if event.timestamp.t_plus_ms < since {
                return false;
            }
        }
        if let Some(until) = self.until_t_plus_ms {
            if event.timestamp.t_plus_ms > until {
                return false;
            }
        }
        if !self.channels.is_empty() && !self.channels.iter().any(|c| c == &event.channel) {
            return false;
        }
        if !self.agents.is_empty() && !self.agents.iter().any(|a| a == &event.agent) {
            return false;
        }
        if !self.event_types.is_empty() && !self.event_types.iter().any(|t| t == &event.event_type)
        {
            return false;
        }
        if let Some(prefix) = &self.key_prefix {
            if !event.key.starts_with(prefix) {
                return false;
            }
        }
        if let Some(prefix) = &self.payload_prefix {
            if !event.value.starts_with(prefix) {
                return false;
            }
        }
        true
    }
}

fn require_nonempty(field: &str, value: &str) -> Result<(), Error> {
    if value.is_empty() {
        Err(Error::InvalidParams(format!("{field} must be non-empty")))
    } else {
        Ok(())
    }
}
