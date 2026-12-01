use kv_pool::trace::{Command, TracedCache};
fn pressure() -> TracedCache {
    let mut trace = TracedCache::new(4);
    for command in [
        Command::Allocate {
            request: 1,
            count: 2,
        },
        Command::Insert {
            request: 1,
            key: vec![1, 2],
            pages: vec![0, 1],
        },
        Command::Allocate {
            request: 2,
            count: 2,
        },
        Command::Insert {
            request: 2,
            key: vec![1, 3],
            pages: vec![2, 3],
        },
        Command::Lock { node: 1 },
        Command::Evict { count: 4 },
        Command::Allocate {
            request: 3,
            count: 4,
        }, // exhaustion is recorded too
        Command::Match { key: vec![1, 2] },
        Command::Unlock { node: 1 },
        Command::Evict { count: 4 },
    ] {
        trace.execute(command).unwrap();
    }
    trace
}
#[test]
fn trace_replay_preserves_state_outcomes_and_splits_under_pressure() {
    let trace = pressure();
    let text = trace.json_lines().unwrap();
    assert!(text.contains("\"split\":"));
    assert!(text.contains("Exhausted"));
    assert_eq!(trace.cache().available(), 4);
    let replay = TracedCache::replay(&text).unwrap();
    assert_eq!(replay.json_lines().unwrap(), text);
    replay.cache().check().unwrap();
}
#[test]
fn trace_replay_rejects_tampering_and_truncation() {
    let text = pressure().json_lines().unwrap();
    assert!(TracedCache::replay(&text.replace("Exhausted", "Ownership")).is_err());
    let lines: Vec<_> = text.lines().collect();
    assert!(TracedCache::replay(&lines[..lines.len() - 1].join("\n")).is_err());
    let without_split = lines
        .iter()
        .filter(|line| !line.starts_with("{\"sequence\"") || !line.contains("\"split\""))
        .copied()
        .collect::<Vec<_>>()
        .join("\n");
    assert!(TracedCache::replay(&without_split).is_err());
    assert!(TracedCache::replay("invalid").is_err());
    assert!(TracedCache::replay(&(text + "{}\n")).is_err());
}
#[test]
fn trace_empty_cache_and_request_free_round_trip() {
    let mut trace = TracedCache::new(2);
    let empty = trace.json_lines().unwrap();
    assert_eq!(
        TracedCache::replay(&empty).unwrap().json_lines().unwrap(),
        empty
    );
    trace
        .execute(Command::Allocate {
            request: 1,
            count: 2,
        })
        .unwrap();
    trace
        .execute(Command::Free {
            request: 1,
            pages: vec![0, 1],
        })
        .unwrap();
    trace.execute(Command::Unlock { node: 99 }).unwrap();
    let text = trace.json_lines().unwrap();
    assert_eq!(TracedCache::replay(&text).unwrap().cache().available(), 2);
}
