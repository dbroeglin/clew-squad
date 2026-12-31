//! Hint dispatch for one learner session (ADR-0017, POL-HINT-03).

use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
};

use async_stream::stream;
use clew_ai::{
    CancellationToken, CompletionEvent, FakeProvider, HintExercise, HintRequest, PriorHint,
    Provider, ProviderError,
};
use clew_content::Exercise;
use futures_core::Stream;
use futures_util::StreamExt;

use crate::dto::{ApiError, ApiErrorCode, HintEvent, HintLevel, HintMode, NextHintRequest};

/// Hint state for one learner session, shared by every intent.
///
/// Authored requests return the next authored hint verbatim and never call the
/// provider. AI requests follow the hint stream contract and go to `P`; M1
/// builds this service with [`FakeProvider`] only, so no live inference runs.
pub struct HintService<P> {
    provider: P,
    sessions: Mutex<HashMap<String, Shown>>,
}

#[derive(Default)]
struct Shown {
    authored: usize,
    ai: Vec<(String, HintLevel)>,
    ai_in_flight: bool,
}

struct AiReservation<'a, P: Provider> {
    service: &'a HintService<P>,
    key: &'a str,
}

impl<P: Provider> Drop for AiReservation<'_, P> {
    fn drop(&mut self) {
        self.service.lock().get_mut(self.key).unwrap().ai_in_flight = false;
    }
}

impl HintService<FakeProvider> {
    /// The M1 service: authored hints, with simulated AI paths only.
    pub fn offline() -> Self {
        Self::new(FakeProvider::default())
    }
}

impl<P: Provider> HintService<P> {
    pub fn new(provider: P) -> Self {
        Self {
            provider,
            sessions: Mutex::default(),
        }
    }

    /// `exercise` is the resolved `request.exercise_id`. `consent` is the
    /// caller's current cloud AI consent check (ADR-0014); authored requests
    /// ignore it. A request dropped before its first poll changes nothing.
    /// An overlapping AI request for the same exercise yields `InvalidRequest`.
    pub fn next_hint<'a>(
        &'a self,
        exercise: &'a Exercise,
        pack_language: &'a str,
        request: NextHintRequest,
        consent: bool,
    ) -> impl Stream<Item = HintEvent> + Send + 'a {
        stream! {
            let key = request.exercise_id.0;
            let ladder = exercise.solution.as_ref().map_or(&[][..], |s| s.hints.as_slice());
            match request.mode {
                HintMode::Authored => {
                    let hint = {
                        let mut sessions = self.lock();
                        let shown = sessions.entry(key).or_default();
                        let hint = ladder.get(shown.authored);
                        // A blank authored body cannot be streamed as a non-empty chunk.
                        let usable = hint.is_some_and(|hint| !hint.body.trim().is_empty());
                        shown.authored += usize::from(usable);
                        hint.map(|hint| (hint, usable))
                    };
                    match hint {
                        Some((_, false)) => yield error(ApiErrorCode::PackLoadFailed),
                        Some((hint, true)) => {
                            yield HintEvent::Chunk {
                                markdown: hint.body.clone(),
                                level: level(hint.level),
                                provenance: crate::dto::HintProvenance::Authored,
                            };
                            yield HintEvent::End;
                        }
                        None => yield error(ApiErrorCode::NoAuthoredHint),
                    }
                }
                HintMode::Ai => {
                    let prepared = {
                        let mut sessions = self.lock();
                        let shown = sessions.entry(key.clone()).or_default();
                        if shown.authored < ladder.len() || shown.ai_in_flight {
                            Err(ApiErrorCode::InvalidRequest)
                        } else if !consent {
                            Err(ApiErrorCode::ConsentRequired)
                        } else {
                            let payload = ai_request(&key, exercise, pack_language, request.reply_language, shown);
                            shown.ai_in_flight = true;
                            Ok(payload)
                        }
                    };
                    let (hint_level, payload) = match prepared {
                        Ok(prepared) => prepared,
                        Err(code) => {
                            yield error(code);
                            return;
                        }
                    };
                    let reservation = AiReservation { service: self, key: &key };
                    let terminal = {
                        let cancel = CancellationToken::new();
                        let mut completion = self.provider.complete(payload, cancel.clone());
                        let _cancel_on_drop = cancel.drop_guard();
                        let mut markdown = String::new();
                        loop {
                            match completion.next().await {
                                Some(CompletionEvent::Delta(delta)) if delta.is_empty() => {}
                                Some(CompletionEvent::Delta(delta)) => {
                                    markdown.push_str(&delta);
                                    yield HintEvent::Chunk {
                                        markdown: delta,
                                        level: hint_level,
                                        provenance: crate::dto::HintProvenance::Ai,
                                    };
                                }
                                Some(CompletionEvent::End) if markdown.is_empty() => {
                                    break error(ApiErrorCode::ProviderFailed);
                                }
                                Some(CompletionEvent::End) => {
                                    self.lock().get_mut(&key).unwrap().ai.push((markdown, hint_level));
                                    break HintEvent::End;
                                }
                                Some(CompletionEvent::Error(provider_error)) => {
                                    break error(api_code(provider_error));
                                }
                                Some(CompletionEvent::Cancelled) => break HintEvent::Cancelled,
                                None => break error(ApiErrorCode::TransportFailed),
                            }
                        }
                    };
                    drop(reservation);
                    yield terminal;
                }
            }
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Shown>> {
        self.sessions.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// An extra AI hint goes one level above the last shown hint, capped at L4
/// (ADR-0017). The payload holds only the inventory v3 hint fields.
fn ai_request(
    id: &str,
    exercise: &Exercise,
    pack_language: &str,
    reply_language: Option<String>,
    shown: &Shown,
) -> (HintLevel, HintRequest) {
    let ladder = exercise
        .solution
        .as_ref()
        .map_or(&[][..], |s| s.hints.as_slice());
    let authored = ladder[..shown.authored].iter().map(|hint| {
        (
            hint.body.clone(),
            level(hint.level),
            clew_ai::HintProvenance::Authored,
        )
    });
    let ai = shown
        .ai
        .iter()
        .map(|(markdown, level)| (markdown.clone(), *level, clew_ai::HintProvenance::Ai));
    let history: Vec<_> = authored.chain(ai).collect();
    let hint_level = match history.last().map(|(_, level, _)| *level) {
        None => HintLevel::L1,
        Some(HintLevel::L1) => HintLevel::L2,
        Some(HintLevel::L2) => HintLevel::L3,
        Some(HintLevel::L3 | HintLevel::L4) => HintLevel::L4,
    };
    let markdown = std::iter::once(format!(
        "# {}\n\n{}",
        exercise.title,
        exercise.statement.trim_matches('\n')
    ))
    .chain(
        exercise
            .parts
            .iter()
            .map(|part| format!("## {}\n\n{}", part.title, part.body.trim_matches('\n'))),
    )
    .collect::<Vec<_>>()
    .join("\n\n");
    let payload = HintRequest {
        exercise: HintExercise {
            id: id.to_owned(),
            markdown,
        },
        pack_language: pack_language.to_owned(),
        reply_language: reply_language.unwrap_or_else(|| pack_language.to_owned()),
        hint_level: match hint_level {
            HintLevel::L1 => clew_ai::HintLevel::L1,
            HintLevel::L2 => clew_ai::HintLevel::L2,
            HintLevel::L3 => clew_ai::HintLevel::L3,
            HintLevel::L4 => clew_ai::HintLevel::L4,
        },
        hint_history: history
            .into_iter()
            .map(|(markdown, _, provenance)| PriorHint {
                markdown,
                provenance,
            })
            .collect(),
        authored_ladder: ladder.iter().map(|hint| hint.body.clone()).collect(),
        authored_solution: exercise
            .solution
            .as_ref()
            .and_then(|s| s.authored.as_ref())
            .map_or_else(String::new, |s| s.body.clone()),
        learner_message: None,
    };
    (hint_level, payload)
}

fn level(level: clew_content::HintLevel) -> HintLevel {
    match level {
        clew_content::HintLevel::L1 => HintLevel::L1,
        clew_content::HintLevel::L2 => HintLevel::L2,
        clew_content::HintLevel::L3 => HintLevel::L3,
        clew_content::HintLevel::L4 => HintLevel::L4,
    }
}

fn api_code(error: ProviderError) -> ApiErrorCode {
    match error {
        ProviderError::MissingToken | ProviderError::Authentication => ApiErrorCode::NotSignedIn,
        ProviderError::QuotaExhausted | ProviderError::RateLimited => {
            ApiErrorCode::QuotaOrEntitlement
        }
        ProviderError::TransportLost | ProviderError::TimedOut => ApiErrorCode::NetworkUnavailable,
        ProviderError::IncompleteReply
        | ProviderError::SetupFailed
        | ProviderError::RuntimeOverride
        | ProviderError::RuntimeFailed => ApiErrorCode::ProviderFailed,
    }
}

fn error(code: ApiErrorCode) -> HintEvent {
    HintEvent::Error {
        error: ApiError { code },
    }
}
