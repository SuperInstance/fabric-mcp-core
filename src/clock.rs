//! Dual-time clock: monotonic `t_plus_ms` plus a derived wall clock.

use crate::error::Error;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// One sample of the fabric clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FabricTimestamp {
    /// Milliseconds elapsed since this clock started. Canonical order.
    pub t_plus_ms: u64,
    /// Wall-clock milliseconds since the Unix epoch, derived as
    /// `boot_wall_unix_ms + t_plus_ms`.
    pub wall_unix_ms: u64,
}

/// Monotonic T-plus clock with a boot wall-clock anchor.
///
/// `t_plus_ms` comes from [`Instant`] and is immune to system-clock jumps.
/// The wall clock is the boot Unix time plus the monotonic delta, so a later
/// NTP step does not rewrite event order.
#[derive(Clone, Debug)]
pub struct FabricClock {
    start: Instant,
    boot_wall_unix_ms: u64,
}

impl FabricClock {
    /// Start a clock at the current Instant and SystemTime.
    pub fn start() -> Result<Self, Error> {
        let boot_wall_unix_ms = unix_ms_now()?;
        Ok(Self {
            start: Instant::now(),
            boot_wall_unix_ms,
        })
    }

    /// Start a clock with a caller-supplied boot wall time.
    ///
    /// Used by tests that need a frozen wall anchor. The monotonic component
    /// still comes from [`Instant`].
    pub fn start_with_boot_wall(boot_wall_unix_ms: u64) -> Self {
        Self {
            start: Instant::now(),
            boot_wall_unix_ms,
        }
    }

    /// Unix milliseconds captured at clock start.
    pub fn boot_wall_unix_ms(&self) -> u64 {
        self.boot_wall_unix_ms
    }

    /// Sample both time dimensions.
    pub fn now(&self) -> FabricTimestamp {
        let t_plus_ms = self.start.elapsed().as_millis() as u64;
        FabricTimestamp {
            t_plus_ms,
            wall_unix_ms: self.boot_wall_unix_ms.saturating_add(t_plus_ms),
        }
    }
}

/// Build a timestamp from an explicit T-plus value and boot wall anchor.
///
/// `[design]` Manual timestamps let deadline and filter tests stay
/// deterministic without sleeping.
pub fn manual_timestamp(boot_wall_unix_ms: u64, t_plus_ms: u64) -> FabricTimestamp {
    FabricTimestamp {
        t_plus_ms,
        wall_unix_ms: boot_wall_unix_ms.saturating_add(t_plus_ms),
    }
}

fn unix_ms_now() -> Result<u64, Error> {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| Error::Clock(e.to_string()))?;
    Ok(dur.as_millis() as u64)
}
