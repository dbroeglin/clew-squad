use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use async_stream::stream;
use clew_ai::{
    CancellationToken, CompletionStream, FakeProvider, FakeScenario, HintRequest, Provider,
};
use clew_content::{Exercise, Pack, load_pack};
use clew_core::{
    consent::{ConsentGate, INVENTORY_VERSION},
    dto::{
        ApiError, ApiErrorCode, ExerciseId, GiveConsentRequest, HintEvent, HintLevel, HintMode,
        HintProvenance, NextHintRequest,
    },
    hints::HintService,
};
use futures_core::Stream;
use futures_util::StreamExt;

const ID: &str = "fr.prepa.pt.sample:ex-iterations";

fn sample_pack() -> Pack {
    load_pack(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample-pt")).unwrap()
}

fn request(mode: HintMode) -> NextHintRequest {
    NextHintRequest {
        exercise_id: ExerciseId(ID.into()),
        mode,
        reply_language: None,
    }
}

async fn collect(stream: impl Stream<Item = HintEvent>) -> Vec<HintEvent> {
    stream.collect().await
}

fn error(code: ApiErrorCode) -> Vec<HintEvent> {
    vec![HintEvent::Error {
        error: ApiError { code },
    }]
}

/// Counts provider calls and records each payload.
#[derive(Clone, Default)]
struct Spy {
    calls: Arc<AtomicUsize>,
    last: Arc<std::sync::Mutex<Option<serde_json::Value>>>,
    cancel: Arc<std::sync::Mutex<Option<CancellationToken>>>,
    active: Arc<()>,
}

impl Provider for Spy {
    fn complete(&self, request: HintRequest, cancel: CancellationToken) -> CompletionStream {
        self.calls.fetch_add(1, Ordering::SeqCst);
        *self.last.lock().unwrap() = Some(serde_json::to_value(&request).unwrap());
        *self.cancel.lock().unwrap() = Some(cancel.clone());
        let mut completion = FakeProvider::new(FakeScenario::Complete).complete(request, cancel);
        let active = Arc::clone(&self.active);
        Box::pin(stream! {
            let _active = active;
            while let Some(event) = completion.next().await {
                yield event;
            }
        })
    }
}

/// A consent gate on its own profile directory.
struct Consent {
    gate: ConsentGate,
    _dir: tempfile::TempDir,
}

fn consent(granted: bool) -> Consent {
    let dir = tempfile::tempdir().unwrap();
    let gate = ConsentGate::open(dir.path()).unwrap();
    if granted {
        gate.give_consent(GiveConsentRequest {
            inventory_version: INVENTORY_VERSION,
        })
        .unwrap();
    }
    Consent { gate, _dir: dir }
}

async fn authored(service: &HintService<impl Provider>, exercise: &Exercise) -> Vec<HintEvent> {
    let consent = consent(true);
    collect(service.next_hint(exercise, "fr", request(HintMode::Authored), &consent.gate)).await
}

async fn ai(
    service: &HintService<impl Provider>,
    exercise: &Exercise,
    granted: bool,
) -> Vec<HintEvent> {
    let consent = consent(granted);
    collect(service.next_hint(exercise, "fr", request(HintMode::Ai), &consent.gate)).await
}

#[tokio::test]
async fn authored_requests_stream_the_ladder_verbatim_without_calling_the_provider() {
    let pack = sample_pack();
    let exercise = pack.exercise("ex-iterations").unwrap();
    let hints = &exercise.solution.as_ref().unwrap().hints;
    assert_eq!(hints.len(), 3);
    let spy = Spy::default();
    let service = HintService::new(spy.clone());

    for (hint, level) in hints
        .iter()
        .zip([HintLevel::L1, HintLevel::L2, HintLevel::L3])
    {
        assert_eq!(
            authored(&service, exercise).await,
            vec![
                HintEvent::Chunk {
                    markdown: hint.body.clone(),
                    level,
                    provenance: HintProvenance::Authored,
                },
                HintEvent::End,
            ],
        );
    }
    // Exhausted: no switch to AI, even with consent.
    assert_eq!(
        authored(&service, exercise).await,
        error(ApiErrorCode::NoAuthoredHint)
    );
    assert_eq!(
        authored(&service, exercise).await,
        error(ApiErrorCode::NoAuthoredHint)
    );
    assert_eq!(spy.calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn an_unpolled_request_does_not_consume_a_hint() {
    let pack = sample_pack();
    let exercise = pack.exercise("ex-iterations").unwrap();
    let service = HintService::offline();
    let consent = consent(false);
    drop(service.next_hint(exercise, "fr", request(HintMode::Authored), &consent.gate));
    assert!(matches!(
        authored(&service, exercise).await.first(),
        Some(HintEvent::Chunk {
            level: HintLevel::L1,
            ..
        })
    ));
}

#[tokio::test]
async fn dropping_an_active_ai_stream_cancels_the_provider_and_releases_the_reservation() {
    let pack = sample_pack();
    let mut exercise = pack.exercise("ex-iterations").unwrap().clone();
    exercise.solution.as_mut().unwrap().hints.clear();
    let spy = Spy::default();
    let service = HintService::new(spy.clone());
    let consent = consent(true);
    let mut active =
        Box::pin(service.next_hint(&exercise, "fr", request(HintMode::Ai), &consent.gate));

    assert!(matches!(active.next().await, Some(HintEvent::Chunk { .. })));
    let cancel = spy.cancel.lock().unwrap().clone().unwrap();
    assert!(!cancel.is_cancelled());
    assert_eq!(Arc::strong_count(&spy.active), 3);
    drop(active);
    assert!(cancel.is_cancelled());
    assert_eq!(Arc::strong_count(&spy.active), 2);
    let retry = ai(&service, &exercise, true).await;
    assert!(matches!(
        retry.first(),
        Some(HintEvent::Chunk {
            level: HintLevel::L1,
            ..
        })
    ));
    assert_eq!(retry.last(), Some(&HintEvent::End));
    assert_eq!(
        spy.last.lock().unwrap().as_ref().unwrap()["hint_history"],
        serde_json::json!([])
    );
}

#[tokio::test]
async fn overlapping_ai_requests_for_one_exercise_cannot_prepare_stale_history() {
    let pack = sample_pack();
    let mut exercise = pack.exercise("ex-iterations").unwrap().clone();
    exercise.solution.as_mut().unwrap().hints.clear();
    let spy = Spy::default();
    let service = HintService::new(spy.clone());
    let consent = consent(true);
    let mut active =
        Box::pin(service.next_hint(&exercise, "fr", request(HintMode::Ai), &consent.gate));
    let Some(HintEvent::Chunk {
        markdown: first,
        level: HintLevel::L1,
        ..
    }) = active.next().await
    else {
        panic!("expected the first AI chunk at L1");
    };

    assert_eq!(
        ai(&service, &exercise, true).await,
        error(ApiErrorCode::InvalidRequest)
    );
    assert_eq!(spy.calls.load(Ordering::SeqCst), 1);
    let Some(HintEvent::Chunk {
        markdown: second, ..
    }) = active.next().await
    else {
        panic!("expected another AI chunk");
    };
    assert_eq!(active.next().await, Some(HintEvent::End));
    let retry = ai(&service, &exercise, true).await;
    assert!(matches!(
        retry.first(),
        Some(HintEvent::Chunk {
            level: HintLevel::L2,
            ..
        })
    ));
    assert_eq!(retry.last(), Some(&HintEvent::End));
    assert_eq!(active.next().await, None);
    assert_eq!(spy.calls.load(Ordering::SeqCst), 2);
    assert_eq!(
        spy.last.lock().unwrap().as_ref().unwrap()["hint_history"],
        serde_json::json!([{ "markdown": first + &second, "provenance": "ai" }]),
    );
}

#[tokio::test]
async fn absent_ladder_never_reveals_an_available_solution() {
    let pack = sample_pack();
    let mut exercise = pack.exercise("ex-iterations").unwrap().clone();
    exercise.solution.as_mut().unwrap().hints.clear();
    assert_eq!(
        authored(&HintService::offline(), &exercise).await,
        error(ApiErrorCode::NoAuthoredHint)
    );
    exercise.solution = None;
    assert_eq!(
        authored(&HintService::offline(), &exercise).await,
        error(ApiErrorCode::NoAuthoredHint)
    );
}

#[tokio::test]
async fn ai_requests_are_refused_before_exhaustion_and_without_consent() {
    let pack = sample_pack();
    let exercise = pack.exercise("ex-iterations").unwrap();
    let spy = Spy::default();
    let service = HintService::new(spy.clone());

    for granted in [true, false] {
        assert_eq!(
            ai(&service, exercise, granted).await,
            error(ApiErrorCode::InvalidRequest)
        );
    }
    for _ in 0..3 {
        authored(&service, exercise).await;
    }
    assert_eq!(
        ai(&service, exercise, false).await,
        error(ApiErrorCode::ConsentRequired)
    );
    assert_eq!(spy.calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn simulated_ai_hints_follow_the_ladder_capped_at_l4() {
    let pack = sample_pack();
    let exercise = pack.exercise("ex-iterations").unwrap();
    let solution = exercise.solution.as_ref().unwrap();
    let spy = Spy::default();
    let service = HintService::new(spy.clone());
    for _ in 0..3 {
        authored(&service, exercise).await;
    }

    for _ in 0..2 {
        let events = ai(&service, exercise, true).await;
        assert_eq!(events.last(), Some(&HintEvent::End));
        assert!(events[..events.len() - 1].iter().all(|event| matches!(
            event,
            HintEvent::Chunk {
                level: HintLevel::L4,
                provenance: HintProvenance::Ai,
                ..
            }
        )));
    }
    assert_eq!(spy.calls.load(Ordering::SeqCst), 2);

    let payload = spy.last.lock().unwrap().clone().unwrap();
    assert_eq!(payload["exercise"]["id"], ID);
    assert_eq!(payload["hint_level"], "L4");
    assert_eq!(payload["pack_language"], "fr");
    assert_eq!(payload["reply_language"], "fr");
    assert_eq!(payload["authored_ladder"].as_array().unwrap().len(), 3);
    assert_eq!(
        payload["authored_solution"],
        solution.authored.as_ref().unwrap().body.as_str()
    );
    let history = payload["hint_history"].as_array().unwrap();
    assert_eq!(history.len(), 4);
    assert_eq!(history[0]["provenance"], "authored");
    assert_eq!(history[3]["provenance"], "ai");
    assert!(payload.get("learner_message").is_none());
    let markdown = payload["exercise"]["markdown"].as_str().unwrap();
    for part in &exercise.parts {
        assert!(markdown.contains(&format!(
            "## {}\n\n{}",
            part.title,
            part.body.trim_matches('\n')
        )));
    }
}

#[tokio::test]
async fn a_blank_authored_hint_is_a_typed_error_not_an_empty_chunk() {
    let pack = sample_pack();
    let mut exercise = pack.exercise("ex-iterations").unwrap().clone();
    exercise.solution.as_mut().unwrap().hints[0].body = "\n  \n".into();
    let service = HintService::offline();
    for _ in 0..2 {
        assert_eq!(
            authored(&service, &exercise).await,
            error(ApiErrorCode::PackLoadFailed)
        );
    }
}

#[tokio::test]
async fn without_a_ladder_the_first_ai_hint_is_l1_and_provider_errors_are_typed() {
    let pack = sample_pack();
    let mut exercise = pack.exercise("ex-iterations").unwrap().clone();
    exercise.solution.as_mut().unwrap().hints.clear();

    let events = ai(&HintService::offline(), &exercise, true).await;
    assert!(matches!(
        events.first(),
        Some(HintEvent::Chunk {
            level: HintLevel::L1,
            provenance: HintProvenance::Ai,
            ..
        })
    ));

    let quota = HintService::new(FakeProvider::new(FakeScenario::QuotaExhausted));
    for _ in 0..2 {
        assert_eq!(
            ai(&quota, &exercise, true).await,
            error(ApiErrorCode::QuotaOrEntitlement)
        );
    }
    let lost = HintService::new(FakeProvider::new(FakeScenario::NetworkLoss));
    let events = ai(&lost, &exercise, true).await;
    assert_eq!(events.len(), 2);
    assert_eq!(
        events.last(),
        error(ApiErrorCode::NetworkUnavailable).last()
    );
}

#[tokio::test]
async fn withdrawing_consent_cancels_an_in_flight_ai_hint() {
    let pack = sample_pack();
    let mut exercise = pack.exercise("ex-iterations").unwrap().clone();
    exercise.solution.as_mut().unwrap().hints.clear();
    let service = HintService::new(FakeProvider::new(FakeScenario::SlowStream(
        std::time::Duration::from_secs(60),
    )));
    let consent = consent(true);
    let mut active =
        Box::pin(service.next_hint(&exercise, "fr", request(HintMode::Ai), &consent.gate));
    assert!(matches!(active.next().await, Some(HintEvent::Chunk { .. })));

    consent.gate.withdraw_consent().unwrap();
    assert_eq!(active.next().await, Some(HintEvent::Cancelled));
    assert_eq!(active.next().await, None);
    drop(active);
    assert_eq!(
        collect(service.next_hint(&exercise, "fr", request(HintMode::Ai), &consent.gate)).await,
        error(ApiErrorCode::ConsentRequired)
    );
}
