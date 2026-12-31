use std::{collections::BTreeSet, sync::Mutex};

use clew_ai::{CompletionEvent, FakeScenario, HintProvenance};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio_stream::StreamExt;

use super::*;
use crate::dto::ExerciseId;

const INVENTORY: &str = include_str!("../../../../docs/privacy/ai-data-inventory.md");

fn field_table() -> Vec<&'static str> {
    let mut lines = INVENTORY.lines();
    lines
        .find(|line| *line == "## Fields per feature")
        .expect("inventory must have a Fields per feature section");
    lines
        .skip_while(|line| line.trim().is_empty())
        .take_while(|line| line.starts_with('|'))
        .collect()
}

fn cells(row: &str) -> Vec<&str> {
    row.trim_matches('|').split('|').map(str::trim).collect()
}

#[test]
fn disclosure_changes_require_a_new_inventory_version() {
    let version = INVENTORY
        .lines()
        .find_map(|line| line.strip_prefix("- Inventory version: **"))
        .unwrap();
    let (version, suffix) = version.split_once("**").unwrap();
    assert_eq!(version.parse::<u32>().unwrap(), INVENTORY_VERSION);
    assert_eq!(suffix, format!(" (consent version {INVENTORY_VERSION})"));
    // Keep previous fingerprints immutable; add one only for a new version.
    let expected = match INVENTORY_VERSION {
        3 => "804e824fe4aefbc54a02a84394e008602b82596c8f0a493f3725f38c924fb465",
        version => panic!("missing disclosure fingerprint for inventory version {version}"),
    };
    let actual: String = Sha256::digest(INVENTORY.lines().collect::<Vec<_>>().join("\n"))
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(
        actual, expected,
        "AI data inventory disclosure changed without a version bump"
    );
}

fn exercise() -> Exercise {
    Exercise {
        id: ExerciseId("math:rectangle".into()),
        markdown: "Find the area.".into(),
        language: "en".into(),
        title: "Not sent".into(),
        completed: true,
    }
}

fn input(exercise: &Exercise) -> HintInput<'_> {
    HintInput {
        exercise,
        reply_language: None,
        level: HintLevel::L2,
        history: &[],
        authored_ladder: &[],
        authored_solution: "Area = length times width.",
        learner_message: None,
    }
}

fn grant(gate: &ConsentGate) {
    assert!(
        gate.give_consent(GiveConsentRequest {
            inventory_version: INVENTORY_VERSION,
        })
        .unwrap()
        .granted
    );
}

#[derive(Default)]
struct RecordingFake {
    fake: FakeProvider,
    payloads: Mutex<Vec<Value>>,
}

impl Provider for RecordingFake {
    fn complete(&self, request: HintRequest, cancel: CancellationToken) -> CompletionStream {
        self.payloads
            .lock()
            .unwrap()
            .push(serde_json::to_value(&request).unwrap());
        self.fake.complete(request, cancel)
    }
}

#[tokio::test]
async fn dispatched_hint_payload_matches_inventory_with_or_without_optional_message() {
    let dir = tempfile::tempdir().unwrap();
    let gate = ConsentGate::open(dir.path()).unwrap();
    grant(&gate);
    let provider = RecordingFake::default();
    let exercise = exercise();
    let history = [PriorHint {
        markdown: "Consider the units.".into(),
        provenance: HintProvenance::Authored,
    }];
    let ladder = ["Consider the units.".into()];

    for (reply_language, learner_message) in [(None, None), (Some("fr"), Some("A clue?"))] {
        let mut events = gate
            .dispatch_hint(
                &provider,
                HintInput {
                    reply_language,
                    learner_message,
                    history: &history,
                    authored_ladder: &ladder,
                    ..input(&exercise)
                },
            )
            .unwrap();
        assert!(matches!(
            events.next().await,
            Some(CompletionEvent::Delta(_))
        ));
        assert!(matches!(
            events.next().await,
            Some(CompletionEvent::Delta(_))
        ));
        assert_eq!(events.next().await, Some(CompletionEvent::End));
    }

    let table = field_table();
    let column = cells(table[0])
        .iter()
        .position(|column| column.starts_with("AI hint ("))
        .unwrap();
    let allowed_fields = |with_message| {
        table[2..]
            .iter()
            .filter_map(|row| {
                let columns = cells(row);
                match columns[column] {
                    "✅" => Some(columns[0].trim_matches('`')),
                    "optional" if with_message => Some(columns[0].trim_matches('`')),
                    "optional" | "—" => None,
                    marker => panic!("unexpected inventory marker {marker}"),
                }
            })
            .collect::<BTreeSet<_>>()
    };
    let payloads = provider.payloads.into_inner().unwrap();
    assert_eq!(payloads.len(), 2);
    for (index, payload) in payloads.iter().enumerate() {
        let actual: BTreeSet<_> = payload
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(actual, allowed_fields(index == 1), "AI hint payload fields");
        assert_eq!(
            payload["exercise"],
            json!({"id": "math:rectangle", "markdown": "Find the area."})
        );
        assert_eq!(
            payload["hint_history"],
            json!([{"markdown": "Consider the units.", "provenance": "authored"}])
        );
        assert_eq!(payload["pack_language"], "en");
        assert_eq!(payload["hint_level"], "L2");
    }
    assert_eq!(payloads[0]["reply_language"], "en");
    assert_eq!(payloads[1]["reply_language"], "fr");
    assert_eq!(payloads[1]["learner_message"], "A clue?");
}

#[test]
fn absent_stale_or_future_consent_never_dispatches() {
    let dir = tempfile::tempdir().unwrap();
    let provider = RecordingFake::default();
    let exercise = exercise();
    for version in [
        None,
        Some(INVENTORY_VERSION - 1),
        Some(INVENTORY_VERSION + 1),
    ] {
        if let Some(version) = version {
            fs::write(
                dir.path().join("consent.yaml"),
                format!("inventory_version: {version}\ngranted_at_unix_seconds: 1\n"),
            )
            .unwrap();
        }
        let gate = ConsentGate::open(dir.path()).unwrap();
        assert_eq!(
            gate.status().unwrap(),
            ConsentStatus {
                inventory_version: INVENTORY_VERSION,
                granted: false
            },
        );
        assert!(matches!(
            gate.dispatch_hint(&provider, input(&exercise)),
            Err(ApiError {
                code: ApiErrorCode::ConsentRequired
            }),
        ));
        let error = gate
            .give_consent(GiveConsentRequest {
                inventory_version: INVENTORY_VERSION - 1,
            })
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    }
    assert!(provider.payloads.into_inner().unwrap().is_empty());
}

#[tokio::test]
async fn withdrawal_cancels_running_and_unpolled_requests_even_after_regrant() {
    let dir = tempfile::tempdir().unwrap();
    let gate = ConsentGate::open(dir.path()).unwrap();
    let now = || {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
    };
    let before = now();
    grant(&gate);
    let path = dir.path().join("consent.yaml");
    let record: ConsentRecord = serde_yaml_ng::from_reader(File::open(&path).unwrap()).unwrap();
    assert_eq!(record.inventory_version, INVENTORY_VERSION);
    assert!((before..=now()).contains(&record.granted_at_unix_seconds));
    drop(gate);
    let gate = ConsentGate::open(dir.path()).unwrap();
    assert!(gate.status().unwrap().granted);

    let exercise = exercise();
    let provider = FakeProvider::new(FakeScenario::SlowStream(std::time::Duration::from_secs(60)));
    let mut running = gate.simulate_hint(&provider, input(&exercise)).unwrap();
    let mut unpolled = gate.simulate_hint(&provider, input(&exercise)).unwrap();
    assert!(matches!(
        running.next().await,
        Some(CompletionEvent::Delta(_))
    ));
    assert!(!gate.withdraw_consent().unwrap().granted);
    assert!(!path.exists());
    assert!(
        !ConsentGate::open(dir.path())
            .unwrap()
            .status()
            .unwrap()
            .granted
    );
    assert!(matches!(
        gate.simulate_hint(&provider, input(&exercise)),
        Err(ApiError {
            code: ApiErrorCode::ConsentRequired
        }),
    ));
    grant(&gate);
    for stream in [&mut running, &mut unpolled] {
        assert_eq!(stream.next().await, Some(CompletionEvent::Cancelled));
        assert_eq!(stream.next().await, None);
    }
}

#[test]
fn unreadable_consent_is_an_error_not_an_active_grant() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("consent.yaml"), "inventory_version: [").unwrap();
    assert!(
        matches!(ConsentGate::open(dir.path()), Err(error) if error.kind() == io::ErrorKind::InvalidData)
    );
}

#[cfg(unix)]
#[test]
fn withdrawal_clears_the_grant_when_its_directory_denies_deletion() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let gate = ConsentGate::open(dir.path()).unwrap();
    grant(&gate);
    let permissions = fs::metadata(dir.path()).unwrap().permissions();
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o500)).unwrap();
    let withdrawal = gate.withdraw_consent();
    fs::set_permissions(dir.path(), permissions).unwrap();
    assert!(!withdrawal.unwrap().granted);
    assert!(
        !ConsentGate::open(dir.path())
            .unwrap()
            .status()
            .unwrap()
            .granted
    );
}
