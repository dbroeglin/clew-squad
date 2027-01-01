//! The composed M1 core against a temp data dir and `packs/sample-pt`
//! (#20 demo steps 2, 4–8 and 10).

use std::{
    fs,
    path::{Path, PathBuf},
};

use clew_content::load_pack;
use clew_core::{
    consent::INVENTORY_VERSION,
    dto::{
        ApiError, ApiErrorCode, ConsentStatus, ExerciseId, GiveConsentRequest, HintEvent,
        HintLevel, HintMode, HintProvenance, NextHintRequest, ProgressEvent, RecordProgressRequest,
    },
    local::{FakeScenario, LocalCore, fake_scenario},
    service::CoreService,
};
use futures_util::StreamExt;

const PACK: &str = "fr.prepa.pt.sample";
const ID: &str = "fr.prepa.pt.sample:ex-iterations";

fn packs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs")
}

fn open(data: &Path, ai: FakeScenario) -> LocalCore {
    LocalCore::open(&[packs()], data, ai).unwrap()
}

fn id() -> ExerciseId {
    ExerciseId(ID.into())
}

fn hint(mode: HintMode) -> NextHintRequest {
    NextHintRequest {
        exercise_id: id(),
        mode,
        reply_language: None,
    }
}

fn error(code: ApiErrorCode) -> ApiError {
    ApiError { code }
}

async fn grant(core: &LocalCore) {
    core.give_consent(GiveConsentRequest {
        inventory_version: INVENTORY_VERSION,
    })
    .await
    .unwrap();
}

async fn exhaust_ladder(core: &LocalCore) {
    for _ in 0..3 {
        let events: Vec<_> = core.next_hint(hint(HintMode::Authored)).collect().await;
        assert_eq!(events.last(), Some(&HintEvent::End));
    }
}

#[tokio::test]
async fn step_2_consent_is_versioned_persisted_and_withdrawable() {
    let data = tempfile::tempdir().unwrap();
    let core = open(data.path(), FakeScenario::Complete);
    let refused = ConsentStatus {
        inventory_version: 3,
        granted: false,
    };
    assert_eq!(core.consent_status().await, Ok(refused.clone()));
    assert_eq!(
        core.give_consent(GiveConsentRequest {
            inventory_version: INVENTORY_VERSION - 1
        })
        .await,
        Err(error(ApiErrorCode::ConsentVersionMismatch))
    );
    grant(&core).await;
    let record = data.path().join("learner/default/consent.yaml");
    assert!(record.is_file());
    drop(core);

    let core = open(data.path(), FakeScenario::Complete);
    assert!(core.consent_status().await.unwrap().granted);
    assert_eq!(core.withdraw_consent().await, Ok(refused));
    assert!(!record.exists());
}

#[tokio::test]
async fn step_4_lists_the_sample_pack_and_reads_its_markdown() {
    let data = tempfile::tempdir().unwrap();
    let core = open(data.path(), FakeScenario::Complete);
    let packs = core.list_packs().await.unwrap();
    assert_eq!(packs.len(), 1);
    assert_eq!(packs[0].id, PACK);
    assert_eq!(packs[0].language, "fr");
    assert!(packs[0].exercises.iter().any(|e| e.id == id()));

    let exercise = core.get_exercise(id()).await.unwrap();
    assert_eq!(exercise.title, "Itérations d'une matrice symétrique");
    assert!(!exercise.completed);
    assert!(exercise.markdown.starts_with("Soit\n\n$$\nA=\\frac{1}{6}"));
    assert!(
        exercise
            .markdown
            .contains("## Question 3\n\nDéterminer la limite de la suite $(X_n)$.")
    );
    for missing in [
        "fr.prepa.pt.sample:nope",
        "other:ex-iterations",
        "ex-iterations",
    ] {
        assert_eq!(
            core.get_exercise(ExerciseId(missing.into())).await,
            Err(error(ApiErrorCode::NotFound))
        );
    }
}

#[tokio::test]
async fn step_4_normalizes_crlf_exercise_markdown() {
    let root = tempfile::tempdir().unwrap();
    let pack = root.path().join("packs/sample-pt");
    let chapter = pack.join("chapters/01-reduction");
    fs::create_dir_all(&chapter).unwrap();
    fs::copy(packs().join("sample-pt/pack.yaml"), pack.join("pack.yaml")).unwrap();
    fs::write(
        chapter.join("index.md"),
        "---\r\nid: ch-reduction\r\n---\r\n# Reduction\r\n",
    )
    .unwrap();
    fs::write(
        chapter.join("iterations.md"),
        "---\r\nid: ex-iterations\r\n---\r\n# Iterations\r\n\r\nSoit\r\n\r\n$A$.\r\n",
    )
    .unwrap();
    let core = LocalCore::open(
        &[root.path().join("packs")],
        &root.path().join("data"),
        FakeScenario::Complete,
    )
    .unwrap();

    assert_eq!(
        core.get_exercise(id()).await.unwrap().markdown,
        "Soit\n\n$A$."
    );
}

#[tokio::test]
async fn step_4_a_broken_pack_is_skipped_or_reported_not_a_crash() {
    let broken = tempfile::tempdir().unwrap();
    fs::create_dir(broken.path().join("bad")).unwrap();
    fs::write(broken.path().join("bad/pack.yaml"), "format_version: [").unwrap();
    fs::write(broken.path().join(".DS_Store"), "").unwrap();
    let data = tempfile::tempdir().unwrap();

    let only_broken =
        LocalCore::open(&[broken.path().into()], data.path(), FakeScenario::Complete).unwrap();
    assert_eq!(
        only_broken.list_packs().await,
        Err(error(ApiErrorCode::PackLoadFailed))
    );
    drop(only_broken);

    // A bad user pack or a repeated ID does not hide the sample pack.
    let mixed = LocalCore::open(
        &[
            packs(),
            broken.path().into(),
            packs(),
            data.path().join("absent"),
        ],
        data.path(),
        FakeScenario::Complete,
    )
    .unwrap();
    let listed = mixed.list_packs().await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, PACK);
}

#[tokio::test]
async fn steps_5_and_6_authored_hints_are_verbatim_then_exhausted() {
    let data = tempfile::tempdir().unwrap();
    // Even a failing provider is never reached by authored requests.
    let core = open(data.path(), FakeScenario::QuotaExhausted);
    let pack = load_pack(packs().join("sample-pt")).unwrap();
    let ladder = &pack
        .exercise("ex-iterations")
        .unwrap()
        .solution
        .as_ref()
        .unwrap()
        .hints;

    for (authored, level) in ladder
        .iter()
        .zip([HintLevel::L1, HintLevel::L2, HintLevel::L3])
    {
        let events: Vec<_> = core.next_hint(hint(HintMode::Authored)).collect().await;
        assert_eq!(
            events,
            vec![
                HintEvent::Chunk {
                    markdown: authored.body.clone(),
                    level,
                    provenance: HintProvenance::Authored,
                },
                HintEvent::End,
            ]
        );
    }
    let exhausted: Vec<_> = core.next_hint(hint(HintMode::Authored)).collect().await;
    assert_eq!(
        exhausted,
        vec![HintEvent::Error {
            error: error(ApiErrorCode::NoAuthoredHint)
        }]
    );
    let unknown: Vec<_> = core
        .next_hint(NextHintRequest {
            exercise_id: ExerciseId("fr.prepa.pt.sample:nope".into()),
            ..hint(HintMode::Authored)
        })
        .collect()
        .await;
    assert_eq!(
        unknown,
        vec![HintEvent::Error {
            error: error(ApiErrorCode::NotFound)
        }]
    );
}

#[tokio::test]
async fn steps_7_and_8_progress_is_appended_and_survives_restart() {
    let data = tempfile::tempdir().unwrap();
    let core = open(data.path(), FakeScenario::Complete);
    for event in [
        ProgressEvent::Opened,
        ProgressEvent::HintShown {
            level: HintLevel::L1,
            provenance: HintProvenance::Authored,
        },
        ProgressEvent::Completed,
    ] {
        core.record_progress(RecordProgressRequest {
            exercise_id: id(),
            event,
        })
        .await
        .unwrap();
    }
    assert_eq!(
        core.record_progress(RecordProgressRequest {
            exercise_id: ExerciseId("fr.prepa.pt.sample:nope".into()),
            event: ProgressEvent::Completed,
        })
        .await,
        Err(error(ApiErrorCode::NotFound))
    );
    assert!(core.get_exercise(id()).await.unwrap().completed);
    let device = fs::read_to_string(data.path().join("device-id")).unwrap();
    let events = data
        .path()
        .join("learner/default/devices")
        .join(&device)
        .join("events");
    let logs: Vec<_> = fs::read_dir(&events).unwrap().collect();
    assert_eq!(logs.len(), 1);
    let log = fs::read_to_string(logs[0].as_ref().unwrap().path()).unwrap();
    assert_eq!(log.lines().count(), 3);
    // No content text is stored.
    assert!(!log.contains("Soit"));
    drop(core);

    let core = open(data.path(), FakeScenario::Complete);
    assert!(core.get_exercise(id()).await.unwrap().completed);
    assert_eq!(
        fs::read_to_string(data.path().join("device-id")).unwrap(),
        device
    );
}

#[tokio::test]
async fn step_10_network_loss_keeps_the_partial_reply_and_ends_with_a_typed_error() {
    let data = tempfile::tempdir().unwrap();
    let core = open(data.path(), FakeScenario::NetworkLoss);
    exhaust_ladder(&core).await;
    let refused: Vec<_> = core.next_hint(hint(HintMode::Ai)).collect().await;
    assert_eq!(
        refused,
        vec![HintEvent::Error {
            error: error(ApiErrorCode::ConsentRequired)
        }]
    );
    grant(&core).await;
    let events: Vec<_> = core.next_hint(hint(HintMode::Ai)).collect().await;
    assert!(matches!(
        events.as_slice(),
        [
            HintEvent::Chunk {
                level: HintLevel::L4,
                provenance: HintProvenance::Ai,
                ..
            },
            HintEvent::Error {
                error: ApiError {
                    code: ApiErrorCode::NetworkUnavailable
                }
            },
        ]
    ));
}

#[tokio::test]
async fn step_10_withdrawing_consent_ends_a_simulated_ai_stream() {
    let data = tempfile::tempdir().unwrap();
    let core = open(data.path(), fake_scenario(Some("slow")).unwrap());
    exhaust_ladder(&core).await;
    grant(&core).await;
    let mut stream = Box::pin(core.next_hint(hint(HintMode::Ai)));
    assert!(matches!(stream.next().await, Some(HintEvent::Chunk { .. })));
    core.withdraw_consent().await.unwrap();
    assert_eq!(stream.next().await, Some(HintEvent::Cancelled));
    assert_eq!(stream.next().await, None);
}

#[test]
fn fake_ai_scenarios_are_named_and_unknown_names_are_refused() {
    for (name, expected) in [
        (None, "Complete"),
        (Some(""), "Complete"),
        (Some("complete"), "Complete"),
        (Some("network-loss"), "NetworkLoss"),
        (Some("partial"), "PartialReply"),
        (Some("quota"), "QuotaExhausted"),
        (Some("slow"), "SlowStream"),
    ] {
        assert!(format!("{:?}", fake_scenario(name).unwrap()).starts_with(expected));
    }
    assert!(fake_scenario(Some("copilot")).is_err());
}
