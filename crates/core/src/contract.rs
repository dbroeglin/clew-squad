//! Scripted core for the shared `CoreApi` contract suite
//! (`ui/tests/core-api-contract.ts`), seeded with its `contractData`. Test
//! support only: the shells' contract harnesses serve it through their real
//! transport mapping (`contract-fixture` feature).

use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

use futures_core::Stream;

use crate::{
    dto::{
        ApiError, ApiErrorCode, ConsentStatus, Exercise, ExerciseId, ExerciseSummary,
        GiveConsentRequest, HintEvent, HintLevel, HintMode, HintProvenance, NextHintRequest,
        PackSummary, ProgressEvent, RecordProgressRequest,
    },
    service::CoreService,
};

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

/// The contract suite's `HintScenario`, applied to AI hints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scenario {
    Normal,
    ProviderError,
    /// The core stream ends after the first chunk without a terminal event.
    Disconnected,
    /// The core stream never yields after the first chunk.
    Stalled,
}

impl Scenario {
    /// Parses the contract suite's scenario name.
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "normal" => Self::Normal,
            "providerError" => Self::ProviderError,
            "disconnected" => Self::Disconnected,
            "stalled" => Self::Stalled,
            _ => return None,
        })
    }
}

#[derive(Default)]
struct Learner {
    consent: bool,
    completed: HashSet<String>,
    authored_served: HashMap<String, usize>,
}

/// A fresh learner per [`ScriptedCore::reset`], plus test probes.
pub struct ScriptedCore {
    scenario: Mutex<Scenario>,
    learner: Mutex<Learner>,
    hint_requests: AtomicUsize,
    stopped: Mutex<Arc<AtomicBool>>,
}

/// Dropped with the hint stream, i.e. when the shell stops the producer.
struct StopSignal(Arc<AtomicBool>);

impl Drop for StopSignal {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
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

impl ScriptedCore {
    pub fn new(scenario: Scenario) -> Self {
        Self {
            scenario: Mutex::new(scenario),
            learner: Mutex::default(),
            hint_requests: AtomicUsize::new(0),
            stopped: Mutex::default(),
        }
    }

    /// Starts a new contract case: fresh learner state and probes.
    pub fn reset(&self, scenario: Scenario) {
        *lock(&self.scenario) = scenario;
        *lock(&self.learner) = Learner::default();
        self.hint_requests.store(0, Ordering::SeqCst);
        *lock(&self.stopped) = Arc::default();
    }

    /// `hintRequestsStarted`: hint requests that reached the core.
    pub fn hint_requests(&self) -> usize {
        self.hint_requests.load(Ordering::SeqCst)
    }

    /// `waitForHintCancellation`: whether the shell dropped the AI producer.
    pub fn hint_stopped(&self) -> bool {
        lock(&self.stopped).load(Ordering::SeqCst)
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
            granted: lock(&self.learner).consent,
        }
    }

    /// The events decided before any AI work starts.
    fn preflight(&self, request: &NextHintRequest) -> Result<Option<HintEvent>, ApiError> {
        let id = request.exercise_id.0.as_str();
        Self::known(id)?;
        let mut learner = lock(&self.learner);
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

impl CoreService for ScriptedCore {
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
            completed: lock(&self.learner).completed.contains(&id.0),
            id,
            title: title.into(),
            language: "fr".into(),
            markdown: markdown.into(),
        })
    }

    fn next_hint(&self, request: NextHintRequest) -> impl Stream<Item = HintEvent> + Send {
        self.hint_requests.fetch_add(1, Ordering::SeqCst);
        let preflight = self.preflight(&request);
        let scenario = *lock(&self.scenario);
        let stopped = lock(&self.stopped).clone();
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
            lock(&self.learner).completed.insert(request.exercise_id.0);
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
        lock(&self.learner).consent = true;
        Ok(self.consent())
    }

    async fn withdraw_consent(&self) -> Result<ConsentStatus, ApiError> {
        lock(&self.learner).consent = false;
        Ok(self.consent())
    }
}
