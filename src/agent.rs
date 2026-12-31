//! Agent presence via heartbeats.

use crate::clock::FabricTimestamp;
use crate::error::Error;
use std::collections::HashMap;
use std::sync::RwLock;

/// PROTOCOL_SPEC `fabric://agents`: active within the last 120 seconds.
pub const ONLINE_WINDOW_MS: u64 = 120_000;

/// Last heartbeat recorded for one agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentRecord {
    /// Agent identifier.
    pub agent: String,
    /// Optional current task label.
    pub current_task: Option<String>,
    /// Channels the agent named on the last heartbeat.
    pub channels: Vec<String>,
    /// Clock sample of the last heartbeat.
    pub last_heartbeat: FabricTimestamp,
}

/// Heartbeat registry.
pub struct AgentRegistry {
    inner: RwLock<HashMap<String, AgentRecord>>,
}

impl AgentRegistry {
    /// Empty registry.
    pub fn new() -> Self {
        Self {
            inner: RwLock::new(HashMap::new()),
        }
    }

    /// Record or refresh an agent's heartbeat.
    pub fn heartbeat(
        &self,
        agent: &str,
        current_task: Option<String>,
        channels: Vec<String>,
        now: FabricTimestamp,
    ) -> Result<AgentRecord, Error> {
        if agent.is_empty() {
            return Err(Error::InvalidParams("agent must be non-empty".to_string()));
        }
        let record = AgentRecord {
            agent: agent.to_string(),
            current_task,
            channels,
            last_heartbeat: now,
        };
        self.write_map().insert(agent.to_string(), record.clone());
        Ok(record)
    }

    /// Agents whose last heartbeat is within [`ONLINE_WINDOW_MS`] of `now`.
    ///
    /// The comparison is inclusive at exactly 120_000 ms. `[design]`
    pub fn online(&self, now: FabricTimestamp) -> Vec<AgentRecord> {
        let mut out: Vec<AgentRecord> = self
            .read_map()
            .values()
            .filter(|r| is_online(r, now))
            .cloned()
            .collect();
        out.sort_by(|a, b| a.agent.cmp(&b.agent));
        out
    }

    /// Drop agents whose last heartbeat is older than the online window.
    ///
    /// The background janitor loop is a later sprint. `[design]`
    pub fn prune_stale(&self, now: FabricTimestamp) -> usize {
        let mut map = self.write_map();
        let before = map.len();
        map.retain(|_, r| is_online(r, now));
        before - map.len()
    }

    /// Fetch one agent record, including stale agents.
    pub fn get(&self, agent: &str) -> Option<AgentRecord> {
        self.read_map().get(agent).cloned()
    }

    fn read_map(&self) -> std::sync::RwLockReadGuard<'_, HashMap<String, AgentRecord>> {
        self.inner.read().unwrap_or_else(|p| p.into_inner())
    }

    fn write_map(&self) -> std::sync::RwLockWriteGuard<'_, HashMap<String, AgentRecord>> {
        self.inner.write().unwrap_or_else(|p| p.into_inner())
    }
}

impl Default for AgentRegistry {
    fn default() -> Self {
        Self::new()
    }
}

fn is_online(record: &AgentRecord, now: FabricTimestamp) -> bool {
    now.t_plus_ms
        .saturating_sub(record.last_heartbeat.t_plus_ms)
        <= ONLINE_WINDOW_MS
}
