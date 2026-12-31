//! Frozen kill battery from PRE-REGISTRATION.md.
//! Thresholds and fixtures are not retuned after the first run.

use fabric_mcp_core::{
    manual_timestamp, CommitmentDraft, CommitmentEngine, CommitmentStatus, Error, EventBus,
    EventDraft, EventFilter,
};

const BOOT: u64 = 1_000_000;

fn event(agent: &str, channel: &str, event_type: &str, key: &str, value: &str) -> EventDraft {
    EventDraft {
        agent: agent.to_string(),
        channel: channel.to_string(),
        event_type: event_type.to_string(),
        key: key.to_string(),
        value: value.to_string(),
        confidence: Some(1.0),
        payload_hash: None,
    }
}

fn commit_draft(agent: &str, deadline_seconds: u64) -> CommitmentDraft {
    CommitmentDraft {
        agent: agent.to_string(),
        deadline_seconds,
        goal: "goal".to_string(),
        deliverable: "deliverable".to_string(),
        blockers: vec![],
        parent_id: None,
    }
}

fn overdue_events(bus: &EventBus) -> Vec<fabric_mcp_core::Event> {
    bus.query(&EventFilter {
        channels: vec!["commitment".to_string()],
        event_types: vec!["overdue".to_string()],
        limit: Some(16),
        ..EventFilter::default()
    })
}

#[test]
fn k_deadline_expiry() {
    let bus = EventBus::new(16).expect("bus");
    let engine = CommitmentEngine::new();
    let t0 = manual_timestamp(BOOT, 0);

    let c_due = engine.commit(commit_draft("a1", 1), t0).expect("c_due");
    let c_later = engine.commit(commit_draft("a1", 5), t0).expect("c_later");
    let c_done = engine.commit(commit_draft("a1", 1), t0).expect("c_done");
    engine
        .resolve(&c_done.id, CommitmentStatus::Completed, "a1")
        .expect("resolve c_done");

    assert_eq!(c_due.deadline.t_plus_ms, 1000);
    assert_eq!(c_later.deadline.t_plus_ms, 5000);
    assert_eq!(c_done.deadline.t_plus_ms, 1000);

    // Clause 1: equality is not overdue.
    let expired = engine
        .check_deadlines(manual_timestamp(BOOT, 1000), &bus)
        .expect("check 1000");
    assert!(expired.is_empty(), "clause 1 expired count");
    assert_eq!(
        engine.get(&c_due.id).unwrap().status,
        CommitmentStatus::Active
    );
    assert_eq!(
        engine.get(&c_later.id).unwrap().status,
        CommitmentStatus::Active
    );
    assert_eq!(
        engine.get(&c_done.id).unwrap().status,
        CommitmentStatus::Completed
    );
    assert_eq!(overdue_events(&bus).len(), 0, "clause 1 overdue events");

    // Clause 2: strict > expires only c_due.
    let expired = engine
        .check_deadlines(manual_timestamp(BOOT, 1001), &bus)
        .expect("check 1001");
    assert_eq!(expired.len(), 1, "clause 2 expired count");
    assert_eq!(expired[0].id, c_due.id);
    assert_eq!(
        engine.get(&c_due.id).unwrap().status,
        CommitmentStatus::Failed
    );
    assert_eq!(
        engine.get(&c_later.id).unwrap().status,
        CommitmentStatus::Active
    );
    assert_eq!(
        engine.get(&c_done.id).unwrap().status,
        CommitmentStatus::Completed
    );
    let overdue = overdue_events(&bus);
    assert_eq!(overdue.len(), 1, "clause 2 overdue events");
    assert_eq!(overdue[0].channel, "commitment");
    assert_eq!(overdue[0].event_type, "overdue");
    assert_eq!(overdue[0].key, c_due.id);

    // Clause 3: second check emits nothing further.
    let expired = engine
        .check_deadlines(manual_timestamp(BOOT, 1001), &bus)
        .expect("second check 1001");
    assert!(expired.is_empty(), "clause 3 expired count");
    assert_eq!(
        engine.get(&c_due.id).unwrap().status,
        CommitmentStatus::Failed
    );
    assert_eq!(
        overdue_events(&bus).len(),
        1,
        "clause 3 total overdue events"
    );
}

fn planted_bus() -> EventBus {
    let bus = EventBus::new(16).expect("bus");
    let rows = [
        (10, "a1", "file", "write", "src/a.rs", "{\"n\":1}"),
        (20, "a1", "file", "write", "src/b.rs", "{\"n\":2}"),
        (30, "a2", "git", "commit", "abc", "{\"n\":3}"),
        (40, "a1", "commitment", "start", "c1", "{\"goal\":\"x\"}"),
        (50, "a2", "file", "write", "src/a.rs", "{\"n\":1}"),
    ];
    for (t, agent, channel, event_type, key, value) in rows {
        bus.push(
            event(agent, channel, event_type, key, value),
            manual_timestamp(BOOT, t),
        )
        .expect("push");
    }
    bus
}

fn ids(events: &[fabric_mcp_core::Event]) -> Vec<(u64, String)> {
    events
        .iter()
        .map(|e| (e.timestamp.t_plus_ms, e.key.clone()))
        .collect()
}

type FilterCase = (&'static str, EventFilter, Vec<(u64, &'static str)>);

#[test]
fn k_filter_correctness() {
    let bus = planted_bus();
    let cases: Vec<FilterCase> = vec![
        (
            "channels=[file]",
            EventFilter {
                channels: vec!["file".to_string()],
                ..EventFilter::default()
            },
            vec![(50, "src/a.rs"), (20, "src/b.rs"), (10, "src/a.rs")],
        ),
        (
            "agents=[a1]",
            EventFilter {
                agents: vec!["a1".to_string()],
                ..EventFilter::default()
            },
            vec![(40, "c1"), (20, "src/b.rs"), (10, "src/a.rs")],
        ),
        (
            "since=20,until=40",
            EventFilter {
                since_t_plus_ms: Some(20),
                until_t_plus_ms: Some(40),
                ..EventFilter::default()
            },
            vec![(40, "c1"), (30, "abc"), (20, "src/b.rs")],
        ),
        (
            "key_prefix=src/",
            EventFilter {
                key_prefix: Some("src/".to_string()),
                ..EventFilter::default()
            },
            vec![(50, "src/a.rs"), (20, "src/b.rs"), (10, "src/a.rs")],
        ),
        (
            "payload_prefix={\"n\":1}",
            EventFilter {
                payload_prefix: Some("{\"n\":1}".to_string()),
                ..EventFilter::default()
            },
            vec![(50, "src/a.rs"), (10, "src/a.rs")],
        ),
        (
            "channels=[file],limit=2",
            EventFilter {
                channels: vec!["file".to_string()],
                limit: Some(2),
                ..EventFilter::default()
            },
            vec![(50, "src/a.rs"), (20, "src/b.rs")],
        ),
        (
            "event_types=[commit]",
            EventFilter {
                event_types: vec!["commit".to_string()],
                ..EventFilter::default()
            },
            vec![(30, "abc")],
        ),
    ];

    let mut mismatches = 0usize;
    for (name, filter, expected) in &cases {
        let got = ids(&bus.query(filter));
        let want: Vec<(u64, String)> = expected
            .iter()
            .map(|(t, k)| (*t, (*k).to_string()))
            .collect();
        if got != want {
            mismatches += 1;
            eprintln!("K-FILTER mismatch {name}: got {got:?} want {want:?}");
        }
    }
    eprintln!("K-FILTER mismatch {mismatches}/{}", cases.len());
    assert_eq!(cases.len(), 7);
    assert_eq!(mismatches, 0, "K-FILTER HOLDS iff mismatch 0/7");
}

fn fresh_active(engine: &CommitmentEngine) -> fabric_mcp_core::Commitment {
    engine
        .commit(commit_draft("a1", 30), manual_timestamp(BOOT, 0))
        .expect("commit")
}

#[test]
fn k_state_illegal_transition_refusal() {
    let mut legal_ok = 0usize;
    let legal_targets = [
        CommitmentStatus::Completed,
        CommitmentStatus::Failed,
        CommitmentStatus::Cancelled,
    ];
    for target in legal_targets {
        let engine = CommitmentEngine::new();
        let c = fresh_active(&engine);
        let resolved = engine.resolve(&c.id, target, "a1").expect("legal resolve");
        assert_eq!(resolved.status, target);
        assert_eq!(engine.get(&c.id).unwrap().status, target);
        legal_ok += 1;
    }

    let mut illegal_refused = 0usize;

    // Completed then Failed / Cancelled.
    for next in [CommitmentStatus::Failed, CommitmentStatus::Cancelled] {
        let engine = CommitmentEngine::new();
        let c = fresh_active(&engine);
        engine
            .resolve(&c.id, CommitmentStatus::Completed, "a1")
            .unwrap();
        let err = engine.resolve(&c.id, next, "a1").unwrap_err();
        assert_eq!(
            err,
            Error::IllegalTransition {
                from: "completed",
                to: next.as_str(),
            }
        );
        assert_eq!(
            engine.get(&c.id).unwrap().status,
            CommitmentStatus::Completed
        );
        illegal_refused += 1;
    }

    // Failed then Completed.
    {
        let engine = CommitmentEngine::new();
        let c = fresh_active(&engine);
        engine
            .resolve(&c.id, CommitmentStatus::Failed, "a1")
            .unwrap();
        let err = engine
            .resolve(&c.id, CommitmentStatus::Completed, "a1")
            .unwrap_err();
        assert_eq!(
            err,
            Error::IllegalTransition {
                from: "failed",
                to: "completed",
            }
        );
        assert_eq!(engine.get(&c.id).unwrap().status, CommitmentStatus::Failed);
        illegal_refused += 1;
    }

    // Cancelled then Completed.
    {
        let engine = CommitmentEngine::new();
        let c = fresh_active(&engine);
        engine
            .resolve(&c.id, CommitmentStatus::Cancelled, "a1")
            .unwrap();
        let err = engine
            .resolve(&c.id, CommitmentStatus::Completed, "a1")
            .unwrap_err();
        assert_eq!(
            err,
            Error::IllegalTransition {
                from: "cancelled",
                to: "completed",
            }
        );
        assert_eq!(
            engine.get(&c.id).unwrap().status,
            CommitmentStatus::Cancelled
        );
        illegal_refused += 1;
    }

    // Active then Completed by a2.
    {
        let engine = CommitmentEngine::new();
        let c = fresh_active(&engine);
        let err = engine
            .resolve(&c.id, CommitmentStatus::Completed, "a2")
            .unwrap_err();
        assert_eq!(err, Error::Unauthorized);
        assert_eq!(engine.get(&c.id).unwrap().status, CommitmentStatus::Active);
        illegal_refused += 1;
    }

    eprintln!("K-STATE legal {legal_ok}/3 illegal refusals {illegal_refused}/5");
    assert_eq!(legal_ok, 3, "K-STATE legal successes 3/3");
    assert_eq!(illegal_refused, 5, "K-STATE illegal refusals 5/5");
}
