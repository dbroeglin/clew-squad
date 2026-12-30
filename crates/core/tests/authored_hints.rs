use std::{
    path::Path,
    task::{Context, Poll, Waker},
};

use clew_content::{Pack, load_pack};
use clew_core::{
    authored_hints::AuthoredHintLadder,
    dto::{ApiError, ApiErrorCode, HintEvent, HintLevel, HintProvenance},
};
use futures_core::Stream;

fn sample_pack() -> Pack {
    load_pack(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample-pt")).unwrap()
}

fn collect(stream: impl Stream<Item = HintEvent>) -> Vec<HintEvent> {
    let mut stream = std::pin::pin!(stream);
    let mut cx = Context::from_waker(Waker::noop());
    let mut events = Vec::new();
    loop {
        match stream.as_mut().poll_next(&mut cx) {
            Poll::Ready(Some(event)) => events.push(event),
            Poll::Ready(None) => return events,
            Poll::Pending => panic!("the offline hint stream should always be ready"),
        }
    }
}

fn exhausted() -> Vec<HintEvent> {
    vec![HintEvent::Error {
        error: ApiError {
            code: ApiErrorCode::NoAuthoredHint,
        },
    }]
}

#[test]
fn sample_ladder_emits_one_verbatim_hint_with_metadata_per_request() {
    let pack = sample_pack();
    let exercise = pack.exercise("ex-iterations").unwrap();
    let solution = exercise.solution.as_ref().unwrap();
    assert_eq!(solution.hints.len(), 3);
    assert!(solution.authored.is_some());
    let mut ladder = AuthoredHintLadder::new(exercise);

    for (hint, level) in solution
        .hints
        .iter()
        .zip([HintLevel::L1, HintLevel::L2, HintLevel::L3])
    {
        assert_eq!(
            collect(ladder.next_hint()),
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
    assert_eq!(collect(ladder.next_hint()), exhausted());
    assert_eq!(collect(ladder.next_hint()), exhausted());
}

#[test]
fn cursor_is_session_local_and_an_unpolled_request_does_not_consume_a_hint() {
    let pack = sample_pack();
    let exercise = pack.exercise("ex-iterations").unwrap();
    let mut first = AuthoredHintLadder::new(exercise);
    let mut second = AuthoredHintLadder::new(exercise);

    drop(first.next_hint());
    let initial = collect(first.next_hint());
    assert!(matches!(
        initial.first(),
        Some(HintEvent::Chunk {
            level: HintLevel::L1,
            ..
        })
    ));
    assert_ne!(collect(first.next_hint()), initial);
    assert_eq!(collect(second.next_hint()), initial);
}

#[test]
fn absent_ladder_never_reveals_even_an_available_solution() {
    let pack = sample_pack();
    let mut exercise = pack.exercise("ex-iterations").unwrap().clone();
    exercise.solution.as_mut().unwrap().hints.clear();
    assert_eq!(
        collect(AuthoredHintLadder::new(&exercise).next_hint()),
        exhausted()
    );
    exercise.solution = None;
    assert_eq!(
        collect(AuthoredHintLadder::new(&exercise).next_hint()),
        exhausted()
    );
}
