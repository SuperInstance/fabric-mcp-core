//! Additional core checks that are not frozen kills.

use fabric_mcp_core::{
    manual_timestamp, AgentRegistry, EventBus, EventDraft, EventFilter, ONLINE_WINDOW_MS,
};

const BOOT: u64 = 1_000_000;

fn draft(channel: &str, key: &str) -> EventDraft {
    EventDraft {
        agent: "a1".to_string(),
        channel: channel.to_string(),
        event_type: "write".to_string(),
        key: key.to_string(),
        value: "v".to_string(),
        confidence: Some(1.0),
        payload_hash: None,
    }
}

#[test]
fn ring_pops_oldest_at_capacity() {
    let bus = EventBus::new(2).unwrap();
    bus.push(draft("file", "a"), manual_timestamp(BOOT, 1))
        .unwrap();
    bus.push(draft("file", "b"), manual_timestamp(BOOT, 2))
        .unwrap();
    bus.push(draft("file", "c"), manual_timestamp(BOOT, 3))
        .unwrap();
    assert_eq!(bus.len(), 2);
    let keys: Vec<String> = bus
        .query(&EventFilter::default())
        .into_iter()
        .map(|e| e.key)
        .collect();
    assert_eq!(keys, vec!["c".to_string(), "b".to_string()]);
}

#[test]
fn heartbeat_online_window_is_inclusive_at_120s() {
    let registry = AgentRegistry::new();
    registry
        .heartbeat(
            "a1",
            Some("task".to_string()),
            vec!["file".to_string()],
            manual_timestamp(BOOT, 0),
        )
        .unwrap();
    let at_window = registry.online(manual_timestamp(BOOT, ONLINE_WINDOW_MS));
    assert_eq!(at_window.len(), 1);
    let past = registry.online(manual_timestamp(BOOT, ONLINE_WINDOW_MS + 1));
    assert_eq!(past.len(), 0);
    assert_eq!(
        registry.prune_stale(manual_timestamp(BOOT, ONLINE_WINDOW_MS + 1)),
        1
    );
    assert!(registry.get("a1").is_none());
}

#[test]
fn chord_keeps_newest_event_per_channel() {
    let bus = EventBus::new(8).unwrap();
    bus.push(draft("file", "old"), manual_timestamp(BOOT, 1))
        .unwrap();
    bus.push(draft("git", "g"), manual_timestamp(BOOT, 2))
        .unwrap();
    bus.push(draft("file", "new"), manual_timestamp(BOOT, 3))
        .unwrap();
    let chord = bus.chord();
    assert_eq!(chord.len(), 2);
    assert_eq!(chord[0].channel, "file");
    assert_eq!(chord[0].key, "new");
    assert_eq!(chord[1].channel, "git");
    assert_eq!(chord[1].key, "g");
}

#[test]
fn empty_filter_lists_mean_no_restriction() {
    let bus = EventBus::new(8).unwrap();
    bus.push(draft("file", "a"), manual_timestamp(BOOT, 1))
        .unwrap();
    bus.push(draft("git", "b"), manual_timestamp(BOOT, 2))
        .unwrap();
    let hits = bus.query(&EventFilter::default());
    assert_eq!(hits.len(), 2);
}

#[test]
fn default_query_limit_is_100() {
    let bus = EventBus::new(128).unwrap();
    for i in 0..110 {
        bus.push(draft("file", &format!("k{i}")), manual_timestamp(BOOT, i))
            .unwrap();
    }
    let hits = bus.query(&EventFilter::default());
    assert_eq!(hits.len(), 100);
    assert_eq!(EventFilter::default().effective_limit(), 100);
}
