//! AI provider boundary, independent of learner state.

#[cfg(feature = "copilot")]
mod copilot;
mod fake;

use std::{future::poll_fn, pin::Pin};

use async_stream::stream;
use futures_core::Stream;
use serde::Serialize;

#[cfg(feature = "copilot")]
pub use copilot::{CopilotProvider, CopilotTransport};
pub use fake::{FakeProvider, FakeScenario};
pub use tokio_util::sync::CancellationToken;

/// Cloud AI hint fields allowlisted by inventory v3. Consent and hint policy
/// are checked by the caller before invoking a live provider.
#[derive(Clone, Serialize)]
pub struct HintRequest {
    pub exercise: HintExercise,
    pub pack_language: String,
    pub reply_language: String,
    pub hint_level: HintLevel,
    pub hint_history: Vec<PriorHint>,
    pub authored_ladder: Vec<String>,
    pub authored_solution: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub learner_message: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct HintExercise {
    pub id: String,
    pub markdown: String,
}

#[derive(Clone, Copy, Serialize)]
pub enum HintLevel {
    L1,
    L2,
    L3,
    L4,
}

#[derive(Clone, Serialize)]
pub struct PriorHint {
    pub markdown: String,
    pub provenance: HintProvenance,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum HintProvenance {
    Authored,
    Ai,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderError {
    MissingToken,
    Authentication,
    QuotaExhausted,
    RateLimited,
    TransportLost,
    IncompleteReply,
    TimedOut,
    SetupFailed,
    RuntimeOverride,
    RuntimeFailed,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CompletionEvent {
    Delta(String),
    End,
    Error(ProviderError),
    Cancelled,
}

pub type CompletionStream = Pin<Box<dyn Stream<Item = CompletionEvent> + Send>>;

pub trait Provider: Send + Sync {
    /// Ordered Markdown deltas followed by exactly one terminal event. The
    /// caller owns hint-level and provenance tags. Dropping stops the request.
    fn complete(&self, request: HintRequest, cancel: CancellationToken) -> CompletionStream;
}

fn completion(
    chunks: impl Stream<Item = Result<String, ProviderError>> + Send + 'static,
    cancel: CancellationToken,
) -> CompletionStream {
    Box::pin(stream! {
        let terminal = {
            let mut chunks = std::pin::pin!(chunks);
            loop {
                let next = tokio::select! {
                    biased;
                    _ = cancel.cancelled() => break CompletionEvent::Cancelled,
                    next = poll_fn(|cx| chunks.as_mut().poll_next(cx)) => next,
                };
                match next {
                    Some(Ok(text)) => yield CompletionEvent::Delta(text),
                    Some(Err(error)) => break CompletionEvent::Error(error),
                    None => break CompletionEvent::End,
                }
            }
        };
        yield terminal;
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use tokio_stream::StreamExt;

    pub(crate) fn request() -> HintRequest {
        HintRequest {
            exercise: HintExercise {
                id: "math:rectangle".into(),
                markdown: "Find the area.".into(),
            },
            pack_language: "en".into(),
            reply_language: "fr".into(),
            hint_level: HintLevel::L2,
            hint_history: vec![PriorHint {
                markdown: "Consider the units.".into(),
                provenance: HintProvenance::Authored,
            }],
            authored_ladder: vec!["Consider the units.".into()],
            authored_solution: "Area = length × width.".into(),
            learner_message: Some("Where do I start?".into()),
        }
    }

    #[tokio::test]
    async fn fake_stream_preserves_order_and_terminates_once() {
        use CompletionEvent::{Delta, End, Error};
        let first = || Delta("Start by ".into());
        for (scenario, expected) in [
            (
                FakeScenario::Complete,
                vec![first(), Delta("listing what you know.".into()), End],
            ),
            (
                FakeScenario::QuotaExhausted,
                vec![Error(ProviderError::QuotaExhausted)],
            ),
            (
                FakeScenario::NetworkLoss,
                vec![first(), Error(ProviderError::TransportLost)],
            ),
            (
                FakeScenario::PartialReply,
                vec![first(), Error(ProviderError::IncompleteReply)],
            ),
        ] {
            let provider: Box<dyn Provider> = Box::new(FakeProvider::new(scenario));
            let events: Vec<_> = provider
                .complete(request(), CancellationToken::new())
                .collect()
                .await;
            assert_eq!(events, expected, "{scenario:?}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn slow_fake_waits_and_wakes_on_cancellation() {
        let delay = Duration::from_secs(10);
        let provider = FakeProvider::new(FakeScenario::SlowStream(delay));
        let cancel = CancellationToken::new();
        let mut events = provider.complete(request(), cancel.clone());
        assert!(matches!(
            events.next().await,
            Some(CompletionEvent::Delta(_))
        ));
        assert!(
            tokio::time::timeout(delay / 2, events.next())
                .await
                .is_err()
        );
        cancel.cancel();
        assert_eq!(events.next().await, Some(CompletionEvent::Cancelled));
        assert_eq!(events.next().await, None);

        assert_eq!(
            provider
                .complete(request(), cancel)
                .collect::<Vec<_>>()
                .await,
            vec![CompletionEvent::Cancelled],
        );
    }
}
