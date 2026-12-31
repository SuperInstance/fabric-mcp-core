//! T-minus commitment state machine and deadline checker.

use crate::bus::EventBus;
use crate::clock::FabricTimestamp;
use crate::error::Error;
use crate::event::EventDraft;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::RwLock;

/// Lifecycle of a promise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommitmentStatus {
    /// The agent is working toward the deliverable.
    Active,
    /// The owner resolved the commitment as successful.
    Completed,
    /// The owner failed it, or the deadline checker expired it.
    Failed,
    /// A human or orchestrator aborted it.
    Cancelled,
}

impl CommitmentStatus {
    /// Protocol spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            CommitmentStatus::Active => "active",
            CommitmentStatus::Completed => "completed",
            CommitmentStatus::Failed => "failed",
            CommitmentStatus::Cancelled => "cancelled",
        }
    }

    /// True for Completed, Failed, and Cancelled.
    pub fn is_terminal(self) -> bool {
        !matches!(self, CommitmentStatus::Active)
    }
}

/// A time-bounded promise.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commitment {
    /// Engine-assigned identifier.
    pub id: String,
    /// Agent that made the promise.
    pub agent: String,
    /// Human-readable intent.
    pub goal: String,
    /// Measurable exit condition.
    pub deliverable: String,
    /// Ids of blocking commitments.
    pub blockers: Vec<String>,
    /// Optional parent commitment.
    pub parent_id: Option<String>,
    /// Creation timestamp.
    pub created: FabricTimestamp,
    /// Deadline timestamp. `t_plus_ms = created.t_plus_ms + deadline_seconds * 1000`.
    pub deadline: FabricTimestamp,
    /// Current status.
    pub status: CommitmentStatus,
}

/// Fields required to open a commitment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitmentDraft {
    /// Agent making the promise.
    pub agent: String,
    /// Seconds from T-now until the deadline.
    pub deadline_seconds: u64,
    /// Human-readable intent.
    pub goal: String,
    /// Measurable exit condition.
    pub deliverable: String,
    /// Blocking commitment ids.
    pub blockers: Vec<String>,
    /// Optional parent id.
    pub parent_id: Option<String>,
}

/// In-memory commitment store and state machine.
pub struct CommitmentEngine {
    inner: RwLock<HashMap<String, Commitment>>,
    next_id: AtomicU64,
}

impl CommitmentEngine {
    /// Empty engine.
    pub fn new() -> Self {
        Self {
            inner: RwLock::new(HashMap::new()),
            next_id: AtomicU64::new(1),
        }
    }

    /// Open an Active commitment. Deadline is `now + deadline_seconds`.
    pub fn commit(
        &self,
        draft: CommitmentDraft,
        now: FabricTimestamp,
    ) -> Result<Commitment, Error> {
        require_nonempty("agent", &draft.agent)?;
        require_nonempty("goal", &draft.goal)?;
        require_nonempty("deliverable", &draft.deliverable)?;
        let delta_ms = draft
            .deadline_seconds
            .checked_mul(1000)
            .ok_or_else(|| Error::InvalidParams("deadline_seconds overflow".to_string()))?;
        let deadline_t = now
            .t_plus_ms
            .checked_add(delta_ms)
            .ok_or_else(|| Error::InvalidParams("deadline t_plus_ms overflow".to_string()))?;
        let id_n = self.next_id.fetch_add(1, Ordering::Relaxed);
        let commitment = Commitment {
            id: format!("cmt-{id_n:016x}"),
            agent: draft.agent,
            goal: draft.goal,
            deliverable: draft.deliverable,
            blockers: draft.blockers,
            parent_id: draft.parent_id,
            created: now,
            deadline: FabricTimestamp {
                t_plus_ms: deadline_t,
                wall_unix_ms: now.wall_unix_ms.saturating_add(delta_ms),
            },
            status: CommitmentStatus::Active,
        };
        self.write_map()
            .insert(commitment.id.clone(), commitment.clone());
        Ok(commitment)
    }

    /// Resolve an Active commitment. Only the creating agent may resolve.
    pub fn resolve(
        &self,
        commitment_id: &str,
        status: CommitmentStatus,
        agent: &str,
    ) -> Result<Commitment, Error> {
        if !status.is_terminal() {
            return Err(Error::InvalidParams(
                "resolve status must be completed, failed, or cancelled".to_string(),
            ));
        }
        let mut map = self.write_map();
        let commitment = map.get_mut(commitment_id).ok_or(Error::NotFound)?;
        if commitment.agent != agent {
            return Err(Error::Unauthorized);
        }
        if commitment.status.is_terminal() {
            return Err(Error::IllegalTransition {
                from: commitment.status.as_str(),
                to: status.as_str(),
            });
        }
        commitment.status = status;
        Ok(commitment.clone())
    }

    /// Fetch one commitment.
    pub fn get(&self, commitment_id: &str) -> Option<Commitment> {
        self.read_map().get(commitment_id).cloned()
    }

    /// Active commitments sorted by earliest deadline, then id.
    pub fn active(&self) -> Vec<Commitment> {
        let mut out: Vec<Commitment> = self
            .read_map()
            .values()
            .filter(|c| c.status == CommitmentStatus::Active)
            .cloned()
            .collect();
        out.sort_by(|a, b| {
            a.deadline
                .t_plus_ms
                .cmp(&b.deadline.t_plus_ms)
                .then_with(|| a.id.cmp(&b.id))
        });
        out
    }

    /// Fail every Active commitment whose deadline is strictly before `now`.
    ///
    /// Each expiry emits a `commitment` / `overdue` event keyed by commitment
    /// id. The 5-second background loop is a later sprint; the caller invokes
    /// this method. `[design]`
    pub fn check_deadlines(
        &self,
        now: FabricTimestamp,
        bus: &EventBus,
    ) -> Result<Vec<Commitment>, Error> {
        let mut expired = Vec::new();
        {
            let mut map = self.write_map();
            for commitment in map.values_mut() {
                if commitment.status == CommitmentStatus::Active
                    && now.t_plus_ms > commitment.deadline.t_plus_ms
                {
                    commitment.status = CommitmentStatus::Failed;
                    expired.push(commitment.clone());
                }
            }
        }
        expired.sort_by(|a, b| a.id.cmp(&b.id));
        for commitment in &expired {
            bus.push(
                EventDraft {
                    agent: commitment.agent.clone(),
                    channel: "commitment".to_string(),
                    event_type: "overdue".to_string(),
                    key: commitment.id.clone(),
                    value: "{\"status\":\"failed\"}".to_string(),
                    confidence: Some(1.0),
                    payload_hash: None,
                },
                now,
            )?;
        }
        Ok(expired)
    }

    fn read_map(&self) -> std::sync::RwLockReadGuard<'_, HashMap<String, Commitment>> {
        self.inner.read().unwrap_or_else(|p| p.into_inner())
    }

    fn write_map(&self) -> std::sync::RwLockWriteGuard<'_, HashMap<String, Commitment>> {
        self.inner.write().unwrap_or_else(|p| p.into_inner())
    }
}

impl Default for CommitmentEngine {
    fn default() -> Self {
        Self::new()
    }
}

fn require_nonempty(field: &str, value: &str) -> Result<(), Error> {
    if value.is_empty() {
        Err(Error::InvalidParams(format!("{field} must be non-empty")))
    } else {
        Ok(())
    }
}
