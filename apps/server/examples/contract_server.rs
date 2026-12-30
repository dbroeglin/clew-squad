//! Test-only server for the shared `CoreApi` contract suite (HTTP adapter).
//! Serves the real router and localhost guard over a scripted core seeded
//! with `contractData` (ui/tests/core-api-contract.ts). Prints the launch URL.
//!
//! Usage: contract_server <normal|providerError|disconnected|stalled>

use std::{
    collections::{HashMap, HashSet},
    io::Write,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use clew_core::{
    dto::{
        ApiError, ApiErrorCode, ConsentStatus, Exercise, ExerciseId, ExerciseSummary,
        GiveConsentRequest, HintEvent, HintLevel, HintMode, HintProvenance, NextHintRequest,
        PackSummary, ProgressEvent, RecordProgressRequest,
    },
    service::CoreService,
};
use clew_server::{Security, api, app, bind};
use futures_core::Stream;
use tokio::sync::Notify;

const PACK: &str = "contract.pt.maths";
const AUTHORED: &str = "contract.pt.maths:authored";
const AI: &str = "contract.pt.maths:ai";
const AUTHORED_MARKDOWN: &str = "Soit $u_n = 1/n$. Étudier sa limite.";
const HINTS: [(&str, HintLevel); 2] = [
    ("Identifiez le terme général.", HintLevel::L1),
    ("Comparez-le à $\\varepsilon$.", HintLevel::L2),
];
const AI_CHUNKS: [&str; 2] = ["Commencez par ", "isoler $x$."];
const INVENTORY_VERSION: u32 = 2;

#[derive(Clone, Copy)]
enum Scenario {
    Normal,
    ProviderError,
    Disconnected,
    Stalled,
}

#[derive(Default)]
struct Learner {
    consent: bool,
    completed: HashSet<String>,
    authored_served: HashMap<String, usize>,
}

struct Scripted {
    scenario: Scenario,
    learner: Mutex<Learner>,
    hint_requests: AtomicUsize,
    stopped: Arc<Stopped>,
}

#[derive(Default)]
struct Stopped {
    flag: AtomicBool,
    notify: Notify,
}

/// Dropped with the hint stream, i.e. when the server stops the producer.
struct StopSignal(Arc<Stopped>);

impl Drop for StopSignal {
    fn drop(&mut self) {
        self.0.flag.store(true, Ordering::SeqCst);
        self.0.notify.notify_waiters();
    }
}

fn error(code: ApiErrorCode) -> ApiError {
    ApiError { code }
}

fn chunk(markdown: &str, level: HintLevel, provenance: HintProvenance) -> HintEvent {
    HintEvent::Chunk {
        markdown: markdown.into(),
        level,
        provenance,
    }
}

impl Scripted {
    fn learner(&self) -> std::sync::MutexGuard<'_, Learner> {
        self.learner.lock().expect("learner lock")
    }

    fn known(id: &str) -> Result<(), ApiError> {
        [AUTHORED, AI]
            .contains(&id)
            .then_some(())
            .ok_or(error(ApiErrorCode::NotFound))
    }

    fn consent(&self) -> ConsentStatus {
        ConsentStatus {
            inventory_version: INVENTORY_VERSION,
            granted: self.learner().consent,
        }
    }

    /// The events decided before any AI work starts.
    fn preflight(&self, request: &NextHintRequest) -> Result<Option<HintEvent>, ApiError> {
        let id = request.exercise_id.0.as_str();
        Self::known(id)?;
        let mut learner = self.learner();
        let consent = learner.consent;
        let ladder: &[_] = if id == AUTHORED { &HINTS } else { &[] };
        let served = learner.authored_served.entry(id.to_owned()).or_default();
        match request.mode {
            HintMode::Authored => {
                let &(markdown, level) = ladder
                    .get(*served)
                    .ok_or(error(ApiErrorCode::NoAuthoredHint))?;
                *served += 1;
                Ok(Some(chunk(markdown, level, HintProvenance::Authored)))
            }
            HintMode::Ai if !consent => Err(error(ApiErrorCode::ConsentRequired)),
            HintMode::Ai if *served < ladder.len() => Err(error(ApiErrorCode::InvalidRequest)),
            HintMode::Ai => Ok(None),
        }
    }
}

impl CoreService for Scripted {
    async fn list_packs(&self) -> Result<Vec<PackSummary>, ApiError> {
        let exercise = |id: &str, title: &str| ExerciseSummary {
            id: ExerciseId(id.into()),
            title: title.into(),
        };
        Ok(vec![PackSummary {
            id: PACK.into(),
            title: "Contract pack".into(),
            language: "fr".into(),
            exercises: vec![
                exercise(AUTHORED, "Authored exercise"),
                exercise(AI, "AI exercise"),
            ],
        }])
    }

    async fn get_exercise(&self, id: ExerciseId) -> Result<Exercise, ApiError> {
        Self::known(&id.0)?;
        let (title, markdown) = if id.0 == AUTHORED {
            ("Authored exercise", AUTHORED_MARKDOWN)
        } else {
            ("AI exercise", "Résoudre $2x = 4$.")
        };
        Ok(Exercise {
            completed: self.learner().completed.contains(&id.0),
            id,
            title: title.into(),
            language: "fr".into(),
            markdown: markdown.into(),
        })
    }

    fn next_hint(&self, request: NextHintRequest) -> impl Stream<Item = HintEvent> + Send {
        self.hint_requests.fetch_add(1, Ordering::SeqCst);
        let preflight = self.preflight(&request);
        let scenario = self.scenario;
        let stopped = self.stopped.clone();
        async_stream::stream! {
            match preflight {
                Err(error) => yield HintEvent::Error { error },
                Ok(Some(authored)) => {
                    yield authored;
                    yield HintEvent::End;
                }
                Ok(None) => {
                    let _signal = StopSignal(stopped);
                    yield chunk(AI_CHUNKS[0], HintLevel::L1, HintProvenance::Ai);
                    match scenario {
                        Scenario::Normal => {
                            yield chunk(AI_CHUNKS[1], HintLevel::L1, HintProvenance::Ai);
                            yield HintEvent::End;
                        }
                        Scenario::ProviderError => yield HintEvent::Error {
                            error: error(ApiErrorCode::NetworkUnavailable),
                        },
                        // The transport ends without a terminal frame.
                        Scenario::Disconnected => {}
                        Scenario::Stalled => std::future::pending::<()>().await,
                    }
                }
            }
        }
    }

    async fn record_progress(&self, request: RecordProgressRequest) -> Result<(), ApiError> {
        Self::known(&request.exercise_id.0)?;
        if matches!(request.event, ProgressEvent::Completed) {
            self.learner().completed.insert(request.exercise_id.0);
        }
        Ok(())
    }

    async fn consent_status(&self) -> Result<ConsentStatus, ApiError> {
        Ok(self.consent())
    }

    async fn give_consent(&self, request: GiveConsentRequest) -> Result<ConsentStatus, ApiError> {
        if request.inventory_version != INVENTORY_VERSION {
            return Err(error(ApiErrorCode::ConsentVersionMismatch));
        }
        self.learner().consent = true;
        Ok(self.consent())
    }

    async fn withdraw_consent(&self) -> Result<ConsentStatus, ApiError> {
        self.learner().consent = false;
        Ok(self.consent())
    }
}

/// Test probes for `hintRequestsStarted` and `waitForHintCancellation`.
fn probes(core: Arc<Scripted>) -> Router {
    Router::new()
        .route(
            "/hint-requests",
            get(|State(core): State<Arc<Scripted>>| async move {
                Json(core.hint_requests.load(Ordering::SeqCst))
            }),
        )
        .route(
            "/hint-stopped",
            get(|State(core): State<Arc<Scripted>>| async move {
                let stopped = &core.stopped;
                let wait = async {
                    loop {
                        let notified = stopped.notify.notified();
                        if stopped.flag.load(Ordering::SeqCst) {
                            break;
                        }
                        notified.await;
                    }
                };
                match tokio::time::timeout(Duration::from_secs(5), wait).await {
                    Ok(()) => StatusCode::NO_CONTENT,
                    Err(_) => StatusCode::GATEWAY_TIMEOUT,
                }
            }),
        )
        .with_state(core)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let scenario = match std::env::args().nth(1).as_deref() {
        Some("normal") => Scenario::Normal,
        Some("providerError") => Scenario::ProviderError,
        Some("disconnected") => Scenario::Disconnected,
        Some("stalled") => Scenario::Stalled,
        other => return Err(format!("unknown scenario: {other:?}").into()),
    };
    let core = Arc::new(Scripted {
        scenario,
        learner: Mutex::default(),
        hint_requests: AtomicUsize::new(0),
        stopped: Arc::default(),
    });
    let listener = bind(0).await?;
    let security = Security::new(listener.local_addr()?.port())?;
    let routes = api::router(core.clone()).nest("/__contract", probes(core));
    let router = app(routes, std::path::Path::new("ui/dist"), security.clone());
    let mut stdout = std::io::stdout();
    writeln!(stdout, "{}", security.launch_url())?;
    stdout.flush()?;
    axum::serve(listener, router).await?;
    Ok(())
}
