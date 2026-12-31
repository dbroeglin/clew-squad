use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use clew_learner::{
    Event, ExerciseProgress, HintLevel, HintProvenance, ProgressEvent, ProgressStore,
    ReplayWarning, ShownHint,
};
use serde_json::{Value, json};
use tempfile::tempdir;
use time::OffsetDateTime;

const EXERCISE: &str = "sample:exercise-1";

fn event_file(root: &Path, device: &str, month: &str) -> PathBuf {
    root.join("devices")
        .join(device)
        .join("events")
        .join(format!("{month}.jsonl"))
}

fn month(timestamp: OffsetDateTime) -> String {
    format!("{:04}-{:02}", timestamp.year(), u8::from(timestamp.month()))
}

fn recorded_file(root: &Path, event: &Event) -> PathBuf {
    event_file(root, &event.device_id, &month(event.timestamp))
}

#[test]
fn persists_only_event_metadata_and_restores_progress_with_a_new_store() {
    let dir = tempdir().unwrap();
    let store = ProgressStore::new(dir.path(), "desktop").unwrap();
    assert!(store.load().unwrap().events.is_empty());
    let opened = store.record(EXERCISE, ProgressEvent::Opened).unwrap();
    let hint = store
        .record(
            EXERCISE,
            ProgressEvent::HintShown {
                level: HintLevel::L2,
                provenance: HintProvenance::Authored,
            },
        )
        .unwrap();
    let completed = store.record(EXERCISE, ProgressEvent::Completed).unwrap();
    for (record, event) in [
        (opened, json!({"kind": "opened"})),
        (
            hint,
            json!({"kind": "hintShown", "level": "l2", "provenance": "authored"}),
        ),
        (completed, json!({"kind": "completed"})),
    ] {
        let contents = fs::read_to_string(recorded_file(dir.path(), &record)).unwrap();
        assert!(contents.ends_with('\n'));
        let expected = json!({
            "id": record.id.to_string(),
            "timestamp": serde_json::to_value(&record).unwrap()["timestamp"],
            "deviceId": "desktop",
            "exerciseId": EXERCISE,
            "event": event,
        });
        assert!(
            contents
                .lines()
                .map(|line| serde_json::from_str::<Value>(line).unwrap())
                .any(|value| value == expected),
            "missing exact metadata record {expected} in {contents}"
        );
    }

    let restarted = ProgressStore::new(dir.path(), "desktop").unwrap();
    let log = restarted.load().unwrap();
    assert_eq!(log.events.len(), 3);
    assert!(log.warnings.is_empty());
    assert_eq!(
        log.progress()[EXERCISE],
        ExerciseProgress {
            opened: true,
            completed: true,
            hints: vec![ShownHint {
                level: HintLevel::L2,
                provenance: HintProvenance::Authored,
            }],
        }
    );
}

fn fixture(device: &str, suffix: u8, timestamp: &str, event: Value) -> String {
    json!({
        "id": format!("01JGFJJZ00000000000000000{suffix}"),
        "timestamp": timestamp,
        "deviceId": device,
        "exerciseId": EXERCISE,
        "event": event,
    })
    .to_string()
}

fn write_file(path: &Path, contents: impl AsRef<[u8]>) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

#[test]
fn legacy_json_lines_round_trip_without_changing_bytes() {
    let dir = tempdir().unwrap();
    let lines = [
        r#"{"id":"01JGFJJZ000000000000000001","timestamp":"2026-12-01T00:00:00Z","deviceId":"desktop","exerciseId":"sample:exercise-1","event":{"kind":"opened"}}"#,
        r#"{"id":"01JGFJJZ000000000000000002","timestamp":"2026-12-01T00:00:00.100Z","deviceId":"desktop","exerciseId":"sample:exercise-1","event":{"kind":"opened"}}"#,
        r#"{"id":"01JGFJJZ000000000000000003","timestamp":"2026-12-01T00:00:00.123400Z","deviceId":"desktop","exerciseId":"sample:exercise-1","event":{"kind":"opened"}}"#,
        r#"{"id":"01JGFJJZ000000000000000004","timestamp":"2026-12-01T00:00:00.123456700Z","deviceId":"desktop","exerciseId":"sample:exercise-1","event":{"kind":"opened"}}"#,
    ];
    let original = format!("{}\n", lines.join("\n"));
    let path = event_file(dir.path(), "desktop", "2026-12");
    write_file(&path, &original);

    let log = ProgressStore::new(dir.path(), "desktop")
        .unwrap()
        .load()
        .unwrap();
    assert!(log.warnings.is_empty());
    assert_eq!(
        log.events
            .iter()
            .map(|event| event.timestamp.nanosecond())
            .collect::<Vec<_>>(),
        [0, 100_000_000, 123_400_000, 123_456_700]
    );
    let mut rewritten = Vec::new();
    for event in log.events {
        serde_json::to_writer(&mut rewritten, &event).unwrap();
        rewritten.push(b'\n');
    }
    assert_eq!(rewritten, original.as_bytes());
    assert_eq!(fs::read(path).unwrap(), original.as_bytes());
}

#[test]
fn merges_all_devices_and_months_by_instant_then_ulid() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let completed = fixture(
        "desktop",
        1,
        "2026-12-01T00:00:01Z",
        json!({"kind": "completed"}),
    );
    let authored = fixture(
        "desktop",
        3,
        "2026-12-01T01:00:00+01:00",
        json!({"kind": "hintShown", "level": "l1", "provenance": "authored"}),
    );
    let ai = fixture(
        "laptop",
        2,
        "2026-12-01T00:00:00Z",
        json!({"kind": "hintShown", "level": "l3", "provenance": "ai"}),
    );
    let opened = fixture(
        "desktop",
        4,
        "2026-11-30T23:59:59Z",
        json!({"kind": "opened"}),
    );
    write_file(
        &event_file(root, "desktop", "2026-12"),
        format!("{completed}\n{authored}\n"),
    );
    write_file(
        &event_file(root, "desktop", "2026-12.backup"),
        format!("{authored}\n"),
    );
    write_file(
        &event_file(root, "desktop", "2026-11"),
        format!("{opened}\n"),
    );
    write_file(&event_file(root, "laptop", "2026-12"), format!("{ai}\n"));

    let log = ProgressStore::new(root, "reader").unwrap().load().unwrap();
    let suffixes: Vec<_> = log
        .events
        .iter()
        .map(|event| event.id.to_string().pop().unwrap())
        .collect();
    assert_eq!(suffixes, ['4', '2', '3', '1']);
    assert_eq!(
        log.progress()[EXERCISE].hints,
        [
            ShownHint {
                level: HintLevel::L3,
                provenance: HintProvenance::Ai
            },
            ShownHint {
                level: HintLevel::L1,
                provenance: HintProvenance::Authored
            },
        ]
    );
}

#[test]
fn reports_a_corrupt_final_line_without_hiding_good_records_or_rewriting_the_log() {
    let dir = tempdir().unwrap();
    let store = ProgressStore::new(dir.path(), "desktop").unwrap();
    let completed = store.record(EXERCISE, ProgressEvent::Completed).unwrap();
    let path = recorded_file(dir.path(), &completed);
    let mut original = fs::read(&path).unwrap();
    original.extend_from_slice(b"{\"timestamp\":\xff");
    fs::write(&path, &original).unwrap();

    let log = store.load().unwrap();
    assert!(log.progress()[EXERCISE].completed);
    assert_eq!(
        log.warnings,
        [ReplayWarning {
            path: path.clone(),
            line: 2
        }]
    );
    if recorded_file(dir.path(), &completed)
        == event_file(dir.path(), "desktop", &month(OffsetDateTime::now_utc()))
    {
        let err = store.record(EXERCISE, ProgressEvent::Opened).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::InvalidData);
    }
    assert_eq!(fs::read(path).unwrap(), original);
}

#[test]
fn fails_on_interior_corruption_instead_of_returning_partial_progress() {
    let dir = tempdir().unwrap();
    let path = event_file(dir.path(), "desktop", "2026-12");
    let good = fixture(
        "desktop",
        1,
        "2026-12-01T00:00:00Z",
        json!({"kind": "opened"}),
    );
    write_file(&path, format!("{good}\nnot JSON\n{good}\n"));
    let store = ProgressStore::new(dir.path(), "desktop").unwrap();
    let err = store.load().unwrap_err();
    assert_eq!(err.kind(), ErrorKind::InvalidData);
    assert!(err.to_string().contains(&format!("{}:2", path.display())));
}

#[test]
fn malformed_timestamp_separator_is_reported_as_corruption() {
    let dir = tempdir().unwrap();
    let path = event_file(dir.path(), "desktop", "2026-12");
    let malformed = fixture(
        "desktop",
        1,
        "2026-12-01X00:00:00Z",
        json!({"kind": "opened"}),
    );
    write_file(&path, format!("{malformed}\n"));

    let store = ProgressStore::new(dir.path(), "desktop").unwrap();
    let log = store.load().unwrap();
    assert!(log.events.is_empty());
    assert_eq!(log.warnings, [ReplayWarning { path, line: 1 }]);
}
