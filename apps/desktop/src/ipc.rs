//! Tauri mapping of [`CoreService`] (ADR-0002): one command per unary
//! operation, and a per-call [`Channel`] for the hint stream.
//!
//! A hint stream is `next_hint(request, onEvent)`: the command sends each
//! [`HintEvent`] on the caller's channel, always ending with exactly one
//! terminal event, and resolves with the number of events it sent.
//! `cancel_hint(stream)` stops it, where `stream` is the channel ID. Channels
//! deliver only to the webview that made the call, so no global events or
//! event permissions are needed.

use std::{
    collections::HashMap,
    future::Future,
    pin::{Pin, pin},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use clew_core::{
    dto::{
        ApiError, ApiErrorCode, ConsentStatus, Exercise, ExerciseId, GiveConsentRequest, HintEvent,
        NextHintRequest, PackSummary, RecordProgressRequest,
    },
    service::CoreService,
};
use futures_core::Stream;
use futures_util::StreamExt;
use tauri::{Runtime, State, Webview, ipc::Channel};
use tokio_util::sync::CancellationToken;

/// The app commands, in the order of `ipc::handler`. `build.rs` grants the
/// same list through the app ACL manifest.
pub const COMMANDS: [&str; 8] = [
    "list_packs",
    "get_exercise",
    "next_hint",
    "cancel_hint",
    "record_progress",
    "consent_status",
    "give_consent",
    "withdraw_consent",
];

type Reply<'a, T> = Pin<Box<dyn Future<Output = Result<T, ApiError>> + Send + 'a>>;
type Events<'a> = Pin<Box<dyn Stream<Item = HintEvent> + Send + 'a>>;

/// Object-safe [`CoreService`], so the commands need not be generic.
pub trait DesktopCore: Send + Sync {
    fn list_packs(&self) -> Reply<'_, Vec<PackSummary>>;
    fn get_exercise(&self, id: ExerciseId) -> Reply<'_, Exercise>;
    fn next_hint(&self, request: NextHintRequest) -> Events<'_>;
    fn record_progress(&self, request: RecordProgressRequest) -> Reply<'_, ()>;
    fn consent_status(&self) -> Reply<'_, ConsentStatus>;
    fn give_consent(&self, request: GiveConsentRequest) -> Reply<'_, ConsentStatus>;
    fn withdraw_consent(&self) -> Reply<'_, ConsentStatus>;
}

impl<S: CoreService> DesktopCore for S {
    fn list_packs(&self) -> Reply<'_, Vec<PackSummary>> {
        Box::pin(CoreService::list_packs(self))
    }
    fn get_exercise(&self, id: ExerciseId) -> Reply<'_, Exercise> {
        Box::pin(CoreService::get_exercise(self, id))
    }
    fn next_hint(&self, request: NextHintRequest) -> Events<'_> {
        Box::pin(CoreService::next_hint(self, request))
    }
    fn record_progress(&self, request: RecordProgressRequest) -> Reply<'_, ()> {
        Box::pin(CoreService::record_progress(self, request))
    }
    fn consent_status(&self) -> Reply<'_, ConsentStatus> {
        Box::pin(CoreService::consent_status(self))
    }
    fn give_consent(&self, request: GiveConsentRequest) -> Reply<'_, ConsentStatus> {
        Box::pin(CoreService::give_consent(self, request))
    }
    fn withdraw_consent(&self) -> Reply<'_, ConsentStatus> {
        Box::pin(CoreService::withdraw_consent(self))
    }
}

/// Managed state: the core service behind the commands.
pub struct Core(Arc<dyn DesktopCore>);

impl Core {
    pub fn new<S: CoreService + 'static>(core: Arc<S>) -> Self {
        Self(core)
    }
}

/// At most this many cancellations may wait for a stream that has not
/// registered yet, so a misbehaving page cannot grow the map without bound.
const MAX_EARLY_CANCELS: usize = 64;

type StreamKey = (String, u32);

enum Slot {
    Running(CancellationToken),
    /// `cancel_hint` overtook its `next_hint` (separate IPC calls race).
    CancelledEarly,
}

/// Managed state: the running hint streams, by webview label and channel ID.
#[derive(Default)]
pub struct HintStreams(Mutex<HashMap<StreamKey, Slot>>);

/// Removes its stream from [`HintStreams`] when the stream ends.
struct Registration<'a> {
    streams: &'a HintStreams,
    key: StreamKey,
    token: CancellationToken,
}

impl Drop for Registration<'_> {
    fn drop(&mut self) {
        self.streams.lock().remove(&self.key);
    }
}

impl HintStreams {
    fn lock(&self) -> MutexGuard<'_, HashMap<StreamKey, Slot>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `Ok(None)` if the stream was already cancelled; an error if the
    /// channel ID is already streaming.
    fn register(&self, key: StreamKey) -> Result<Option<Registration<'_>>, ApiError> {
        let mut slots = self.lock();
        match slots.get(&key) {
            Some(Slot::Running(_)) => Err(ApiError {
                code: ApiErrorCode::InvalidRequest,
            }),
            Some(Slot::CancelledEarly) => {
                slots.remove(&key);
                Ok(None)
            }
            None => {
                let token = CancellationToken::new();
                slots.insert(key.clone(), Slot::Running(token.clone()));
                Ok(Some(Registration {
                    streams: self,
                    key,
                    token,
                }))
            }
        }
    }

    fn cancel(&self, key: StreamKey) {
        let mut slots = self.lock();
        match slots.get(&key) {
            Some(Slot::Running(token)) => token.cancel(),
            Some(Slot::CancelledEarly) => {}
            None => {
                let early = slots
                    .values()
                    .filter(|slot| matches!(slot, Slot::CancelledEarly))
                    .count();
                if early < MAX_EARLY_CANCELS {
                    slots.insert(key, Slot::CancelledEarly);
                }
            }
        }
    }

    /// Stops every stream of a webview, e.g. when its page reloads.
    pub fn cancel_webview(&self, label: &str) {
        self.lock().retain(|(webview, _), slot| {
            if webview != label {
                return true;
            }
            if let Slot::Running(token) = slot {
                token.cancel();
            }
            false
        });
    }
}

/// Sends `events` until one terminal event has been sent, and returns the
/// number sent. A cancellation sends `cancelled`; a stream that ends without
/// a terminal event sends a `transportFailed` error. Stops early, dropping the
/// stream and so its producer, if `send` reports the receiver is gone.
pub async fn forward_hint(
    events: impl Stream<Item = HintEvent>,
    cancelled: impl Future<Output = ()>,
    mut send: impl FnMut(HintEvent) -> bool,
) -> u32 {
    let mut events = pin!(events);
    let mut cancelled = pin!(cancelled);
    let mut sent = 0;
    loop {
        let event = tokio::select! {
            biased;
            () = &mut cancelled => HintEvent::Cancelled,
            next = events.next() => next.unwrap_or(HintEvent::Error {
                error: ApiError { code: ApiErrorCode::TransportFailed },
            }),
        };
        let terminal = !matches!(event, HintEvent::Chunk { .. });
        if !send(event) {
            return sent;
        }
        sent += 1;
        if terminal {
            return sent;
        }
    }
}

#[tauri::command]
pub async fn list_packs(core: State<'_, Core>) -> Result<Vec<PackSummary>, ApiError> {
    core.0.list_packs().await
}

#[tauri::command]
pub async fn get_exercise(core: State<'_, Core>, id: ExerciseId) -> Result<Exercise, ApiError> {
    core.0.get_exercise(id).await
}

#[tauri::command]
pub async fn record_progress(
    core: State<'_, Core>,
    request: RecordProgressRequest,
) -> Result<(), ApiError> {
    core.0.record_progress(request).await
}

#[tauri::command]
pub async fn consent_status(core: State<'_, Core>) -> Result<ConsentStatus, ApiError> {
    core.0.consent_status().await
}

#[tauri::command]
pub async fn give_consent(
    core: State<'_, Core>,
    request: GiveConsentRequest,
) -> Result<ConsentStatus, ApiError> {
    core.0.give_consent(request).await
}

#[tauri::command]
pub async fn withdraw_consent(core: State<'_, Core>) -> Result<ConsentStatus, ApiError> {
    core.0.withdraw_consent().await
}

/// Streams one hint on `on_event` and resolves, after the terminal event, with
/// the number of events sent. Resolves with 0, without calling the core, if
/// the stream was cancelled before it started.
#[tauri::command]
pub async fn next_hint<R: Runtime>(
    webview: Webview<R>,
    core: State<'_, Core>,
    streams: State<'_, HintStreams>,
    request: NextHintRequest,
    on_event: Channel<HintEvent>,
) -> Result<u32, ApiError> {
    let key = (webview.label().to_owned(), on_event.id());
    let Some(registration) = streams.register(key)? else {
        return Ok(0);
    };
    let events = core.0.next_hint(request);
    Ok(
        forward_hint(events, registration.token.cancelled(), |event| {
            on_event.send(event).is_ok()
        })
        .await,
    )
}

/// Cancels the calling webview's hint stream on channel `stream`.
#[tauri::command]
pub fn cancel_hint<R: Runtime>(webview: Webview<R>, streams: State<'_, HintStreams>, stream: u32) {
    streams.cancel((webview.label().to_owned(), stream));
}

#[cfg(test)]
mod tests {
    use super::*;
    use clew_core::dto::{HintLevel, HintProvenance};
    use futures_util::stream;

    fn chunk(markdown: &str) -> HintEvent {
        HintEvent::Chunk {
            markdown: markdown.into(),
            level: HintLevel::L1,
            provenance: HintProvenance::Ai,
        }
    }

    async fn collect(
        events: impl Stream<Item = HintEvent>,
        cancelled: impl Future<Output = ()>,
    ) -> (u32, Vec<HintEvent>) {
        let mut sent = Vec::new();
        let count = forward_hint(events, cancelled, |event| {
            sent.push(event);
            true
        })
        .await;
        (count, sent)
    }

    #[tokio::test]
    async fn stops_after_the_first_terminal_event() {
        let events = stream::iter([chunk("a"), HintEvent::End, chunk("late")]);
        let (count, sent) = collect(events, std::future::pending()).await;
        assert_eq!(sent, [chunk("a"), HintEvent::End]);
        assert_eq!(count, 2);
    }

    #[tokio::test]
    async fn a_stream_without_a_terminal_event_keeps_its_chunks_and_fails() {
        let (count, sent) = collect(stream::iter([chunk("a")]), std::future::pending()).await;
        let failed = HintEvent::Error {
            error: ApiError {
                code: ApiErrorCode::TransportFailed,
            },
        };
        assert_eq!(sent, [chunk("a"), failed]);
        assert_eq!(count, 2);
    }

    #[tokio::test]
    async fn cancellation_drops_a_stalled_producer_and_sends_cancelled() {
        struct Dropped(Arc<std::sync::atomic::AtomicBool>);
        impl Drop for Dropped {
            fn drop(&mut self) {
                self.0.store(true, std::sync::atomic::Ordering::SeqCst);
            }
        }
        let dropped = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let guard = Dropped(dropped.clone());
        let events = async_stream::stream! {
            let _guard = guard;
            yield chunk("a");
            std::future::pending::<()>().await;
        };
        let token = CancellationToken::new();
        let mut sent = Vec::new();
        let count = forward_hint(events, token.cancelled(), |event| {
            if matches!(event, HintEvent::Chunk { .. }) {
                token.cancel();
            }
            sent.push(event);
            true
        })
        .await;
        assert_eq!(sent, [chunk("a"), HintEvent::Cancelled]);
        assert_eq!(count, 2);
        assert!(dropped.load(std::sync::atomic::Ordering::SeqCst));
    }

    #[tokio::test]
    async fn a_closed_receiver_stops_the_stream() {
        let events = stream::iter([chunk("a"), chunk("b"), HintEvent::End]);
        let count = forward_hint(events, std::future::pending(), |_| false).await;
        assert_eq!(count, 0);
    }

    #[test]
    fn a_cancel_that_overtakes_its_stream_prevents_dispatch() {
        let streams = HintStreams::default();
        let key = ("main".to_owned(), 7);
        streams.cancel(key.clone());
        assert!(streams.register(key.clone()).unwrap().is_none());
        // The early cancellation is consumed; a later stream may reuse the key.
        assert!(streams.register(key).unwrap().is_some());
    }

    #[test]
    fn a_channel_streams_once_at_a_time_and_is_released_after() {
        let streams = HintStreams::default();
        let key = ("main".to_owned(), 7);
        let running = streams.register(key.clone()).unwrap().unwrap();
        assert_eq!(
            streams.register(key.clone()).err().map(|e| e.code),
            Some(ApiErrorCode::InvalidRequest)
        );
        drop(running);
        assert!(streams.lock().is_empty());
        assert!(streams.register(key).unwrap().is_some());
    }

    #[test]
    fn streams_are_scoped_to_their_webview() {
        let streams = HintStreams::default();
        let main = streams.register(("main".into(), 1)).unwrap().unwrap();
        let other = streams.register(("other".into(), 1)).unwrap().unwrap();
        streams.cancel(("other".into(), 2));
        streams.cancel_webview("main");
        assert!(main.token.is_cancelled());
        assert!(!other.token.is_cancelled());
        assert!(streams.lock().keys().all(|(webview, _)| webview == "other"));
    }

    #[test]
    fn every_command_is_in_the_acl_manifest_and_granted_to_the_main_window() {
        let build = include_str!("../build.rs");
        let capability = include_str!("../capabilities/core-api.json");
        for command in COMMANDS {
            assert!(
                build.contains(&format!("\"{command}\"")),
                "{command} not in build.rs"
            );
            let permission = format!("\"allow-{}\"", command.replace('_', "-"));
            assert!(capability.contains(&permission), "{permission} not granted");
        }
    }

    #[test]
    fn early_cancellations_are_bounded() {
        let streams = HintStreams::default();
        for id in 0..(MAX_EARLY_CANCELS as u32 + 10) {
            streams.cancel(("main".into(), id));
        }
        assert_eq!(streams.lock().len(), MAX_EARLY_CANCELS);
    }
}
