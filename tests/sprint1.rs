//! ROADMAP Sprint-1 acceptance: clock samples and event validation.
//! Kill fixtures live in tests/kills.rs. These checks are not kills.

use fabric_mcp_core::{Error, EventDraft, FabricClock};
use std::thread;
use std::time::Duration;

fn draft() -> EventDraft {
    EventDraft {
        agent: "a1".to_string(),
        channel: "file".to_string(),
        event_type: "write".to_string(),
        key: "src/lib.rs".to_string(),
        value: "{\"n\":1}".to_string(),
        confidence: Some(1.0),
        payload_hash: None,
    }
}

#[test]
fn clock_samples_are_non_decreasing() {
    let clock = FabricClock::start_with_boot_wall(1_000_000);
    let mut prev = clock.now();
    for _ in 0..32 {
        let next = clock.now();
        assert!(
            next.t_plus_ms >= prev.t_plus_ms,
            "t_plus_ms went backwards: {} then {}",
            prev.t_plus_ms,
            next.t_plus_ms
        );
        prev = next;
    }
}

#[test]
fn clock_sleep_at_least_2ms_is_strictly_greater() {
    let clock = FabricClock::start_with_boot_wall(1_000_000);
    let first = clock.now();
    thread::sleep(Duration::from_millis(2));
    let later = clock.now();
    assert!(
        later.t_plus_ms > first.t_plus_ms,
        "after >=2ms sleep, t_plus_ms {} was not > {}",
        later.t_plus_ms,
        first.t_plus_ms
    );
}

#[test]
fn clock_wall_equals_boot_plus_t_plus() {
    let clock = FabricClock::start_with_boot_wall(1_000_000);
    for _ in 0..8 {
        let sample = clock.now();
        assert_eq!(
            sample.wall_unix_ms,
            clock.boot_wall_unix_ms() + sample.t_plus_ms
        );
    }
}

#[test]
fn validation_rejects_empty_required_fields() {
    let fields = ["agent", "channel", "event_type", "key", "value"];
    let mut rejected = 0usize;
    for field in fields {
        let mut d = draft();
        match field {
            "agent" => d.agent.clear(),
            "channel" => d.channel.clear(),
            "event_type" => d.event_type.clear(),
            "key" => d.key.clear(),
            "value" => d.value.clear(),
            _ => unreachable!(),
        }
        match d.validate() {
            Err(Error::InvalidParams(_)) => rejected += 1,
            other => panic!("empty {field} produced {other:?}"),
        }
    }
    assert_eq!(rejected, 5, "empty required fields rejected {rejected}/5");
}

#[test]
fn validation_rejects_confidence_outside_unit_interval() {
    let bad = [-0.1, 1.1, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
    let mut rejected = 0usize;
    for confidence in bad {
        let mut d = draft();
        d.confidence = Some(confidence);
        match d.validate() {
            Err(Error::InvalidParams(_)) => rejected += 1,
            other => panic!("confidence {confidence} produced {other:?}"),
        }
    }
    assert_eq!(rejected, 5, "bad confidence rejected {rejected}/5");

    let mut missing = draft();
    missing.confidence = None;
    assert_eq!(missing.validate().unwrap(), 1.0);

    let mut zero = draft();
    zero.confidence = Some(0.0);
    assert_eq!(zero.validate().unwrap(), 0.0);

    let mut one = draft();
    one.confidence = Some(1.0);
    assert_eq!(one.validate().unwrap(), 1.0);
}
