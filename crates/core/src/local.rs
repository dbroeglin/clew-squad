//! The M1 core for one local learner: loaded packs, the progress event log,
//! the consent gate and the hint service (architecture §6, ADR-0015).

use std::{
    collections::HashSet,
    fmt::Display,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    pin::pin,
    time::Duration,
};

use clew_ai::FakeProvider;
pub use clew_ai::FakeScenario;
use clew_content::{Exercise as PackExercise, Pack, load_pack};
use clew_learner::ProgressStore;
use futures_core::Stream;
use futures_util::StreamExt;

use crate::{
    consent::{ConsentGate, INVENTORY_VERSION},
    dto::{
        ApiError, ApiErrorCode, ConsentStatus, Exercise, ExerciseId, ExerciseSummary,
        GiveConsentRequest, HintEvent, HintLevel, HintProvenance, NextHintRequest, PackSummary,
        ProgressEvent, RecordProgressRequest,
    },
    hints::{HintService, exercise_markdown},
    service::CoreService,
};

/// One process serves one learner profile (NFR-DEVICE-01, ADR-0015).
pub const PROFILE: &str = "default";

/// Selects the simulated AI scenario at startup.
pub const FAKE_AI_ENV: &str = "CLEW_FAKE_AI";

/// How long the `slow` scenario waits after its first chunk.
const SLOW_STREAM_DELAY: Duration = Duration::from_secs(30);

/// Parses a [`FAKE_AI_ENV`] value. An unset or empty value is `complete`.
pub fn fake_scenario(value: Option<&str>) -> Result<FakeScenario, String> {
    Ok(match value.unwrap_or("") {
        "" | "complete" => FakeScenario::Complete,
        "network-loss" => FakeScenario::NetworkLoss,
        "partial" => FakeScenario::PartialReply,
        "quota" => FakeScenario::QuotaExhausted,
        "slow" => FakeScenario::SlowStream(SLOW_STREAM_DELAY),
        other => {
            return Err(format!(
                "invalid {FAKE_AI_ENV}={other}; expected complete, network-loss, partial, quota or slow"
            ));
        }
    })
}

/// The production [`CoreService`]. M1 builds it with [`FakeProvider`] only,
/// so no live inference can run.
pub struct LocalCore {
    packs: Vec<Pack>,
    all_packs_failed: bool,
    progress: ProgressStore,
    consent: ConsentGate,
    hints: HintService<FakeProvider>,
}

impl LocalCore {
    /// Loads every pack in the subfolders of `pack_dirs`, in order; a missing
    /// folder is skipped. A pack that fails to load, or repeats an earlier
    /// pack's ID, is reported on stderr and left out. Learner data goes in
    /// `data_dir/learner/<PROFILE>/` with the device ID in `data_dir/device-id`.
    pub fn open(pack_dirs: &[PathBuf], data_dir: &Path, ai: FakeScenario) -> io::Result<Self> {
        let (packs, all_packs_failed) = load_packs(pack_dirs)?;
        let profile_dir = data_dir.join("learner").join(PROFILE);
        fs::create_dir_all(&profile_dir)?;
        Ok(Self {
            packs,
            all_packs_failed,
            progress: ProgressStore::new(&profile_dir, device_id(data_dir)?)?,
            consent: ConsentGate::open(&profile_dir)?,
            hints: HintService::new(FakeProvider::new(ai)),
        })
    }

    fn find(&self, id: &ExerciseId) -> Result<(&Pack, &PackExercise), ApiError> {
        id.0.split_once(':')
            .and_then(|(pack_id, item_id)| {
                let pack = self.packs.iter().find(|p| p.manifest.id == pack_id)?;
                Some((pack, pack.exercise(item_id)?))
            })
            .ok_or(ApiError {
                code: ApiErrorCode::NotFound,
            })
    }
}

impl CoreService for LocalCore {
    async fn list_packs(&self) -> Result<Vec<PackSummary>, ApiError> {
        if self.all_packs_failed {
            return Err(ApiError {
                code: ApiErrorCode::PackLoadFailed,
            });
        }
        Ok(self
            .packs
            .iter()
            .map(|pack| PackSummary {
                id: pack.manifest.id.clone(),
                title: pack.manifest.title.clone(),
                language: pack.manifest.language.clone(),
                exercises: pack
                    .chapters
                    .iter()
                    .flat_map(|chapter| &chapter.exercises)
                    .map(|exercise| ExerciseSummary {
                        id: ExerciseId(format!("{}:{}", pack.manifest.id, exercise.id)),
                        title: exercise.title.clone(),
                    })
                    .collect(),
            })
            .collect())
    }

    async fn get_exercise(&self, id: ExerciseId) -> Result<Exercise, ApiError> {
        let (pack, exercise) = self.find(&id)?;
        let log = self.progress.load().map_err(internal)?;
        for warning in &log.warnings {
            eprintln!(
                "clew: skipped a malformed final learner event at {}:{}",
                warning.path.display(),
                warning.line
            );
        }
        let completed = log
            .progress()
            .get(&id.0)
            .is_some_and(|progress| progress.completed);
        Ok(Exercise {
            title: exercise.title.clone(),
            language: pack.manifest.language.clone(),
            markdown: exercise_markdown(exercise),
            completed,
            id,
        })
    }

    fn next_hint(&self, request: NextHintRequest) -> impl Stream<Item = HintEvent> + Send {
        let found = self.find(&request.exercise_id);
        async_stream::stream! {
            match found {
                Err(error) => yield HintEvent::Error { error },
                Ok((pack, exercise)) => {
                    let mut events = pin!(self.hints.next_hint(
                        exercise,
                        &pack.manifest.language,
                        request,
                        &self.consent,
                    ));
                    while let Some(event) = events.next().await {
                        yield event;
                    }
                }
            }
        }
    }

    async fn record_progress(&self, request: RecordProgressRequest) -> Result<(), ApiError> {
        self.find(&request.exercise_id)?;
        let event = match request.event {
            ProgressEvent::Opened => clew_learner::ProgressEvent::Opened,
            ProgressEvent::HintShown { level, provenance } => {
                clew_learner::ProgressEvent::HintShown {
                    level: match level {
                        HintLevel::L1 => clew_learner::HintLevel::L1,
                        HintLevel::L2 => clew_learner::HintLevel::L2,
                        HintLevel::L3 => clew_learner::HintLevel::L3,
                        HintLevel::L4 => clew_learner::HintLevel::L4,
                    },
                    provenance: match provenance {
                        HintProvenance::Authored => clew_learner::HintProvenance::Authored,
                        HintProvenance::Ai => clew_learner::HintProvenance::Ai,
                    },
                }
            }
            ProgressEvent::Completed => clew_learner::ProgressEvent::Completed,
        };
        self.progress
            .record(request.exercise_id.0, event)
            .map(drop)
            .map_err(internal)
    }

    async fn consent_status(&self) -> Result<ConsentStatus, ApiError> {
        self.consent.status().map_err(internal)
    }

    async fn give_consent(&self, request: GiveConsentRequest) -> Result<ConsentStatus, ApiError> {
        if request.inventory_version != INVENTORY_VERSION {
            return Err(ApiError {
                code: ApiErrorCode::ConsentVersionMismatch,
            });
        }
        self.consent.give_consent(request).map_err(internal)
    }

    async fn withdraw_consent(&self) -> Result<ConsentStatus, ApiError> {
        self.consent.withdraw_consent().map_err(internal)
    }
}

/// Details go to stderr only; the UI gets a stable code.
fn internal(error: impl Display) -> ApiError {
    eprintln!("clew: {error}");
    ApiError {
        code: ApiErrorCode::Internal,
    }
}

/// Returns the loaded packs and whether every discovered pack failed.
fn load_packs(pack_dirs: &[PathBuf]) -> io::Result<(Vec<Pack>, bool)> {
    let mut packs = Vec::new();
    let mut ids = HashSet::new();
    let mut failed = 0;
    for dir in pack_dirs {
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        let mut roots = Vec::new();
        for entry in entries {
            let entry = entry?;
            let hidden = entry.file_name().to_string_lossy().starts_with('.');
            if !hidden && entry.file_type()?.is_dir() {
                roots.push(entry.path());
            }
        }
        roots.sort();
        for root in roots {
            match load_pack(&root) {
                Ok(pack) if ids.insert(pack.manifest.id.clone()) => packs.push(pack),
                Ok(pack) => {
                    failed += 1;
                    eprintln!(
                        "clew: skipped pack {}: pack ID {} is already loaded",
                        root.display(),
                        pack.manifest.id
                    );
                }
                Err(error) => {
                    failed += 1;
                    eprintln!("clew: cannot load pack {}:\n{error}", root.display());
                }
            }
        }
    }
    let all_failed = packs.is_empty() && failed > 0;
    Ok((packs, all_failed))
}

/// A machine-local ID, created once. It stays outside the learner space so a
/// synced profile never carries it to another device (ADR-0012).
fn device_id(data_dir: &Path) -> io::Result<String> {
    let path = data_dir.join("device-id");
    match fs::read_to_string(&path) {
        Ok(id) => return Ok(id.trim().to_owned()),
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        Err(_) => {}
    }
    let id = ulid::Ulid::from_datetime(std::time::SystemTime::now()).to_string();
    let mut file = tempfile::NamedTempFile::new_in(data_dir)?;
    file.write_all(id.as_bytes())?;
    file.as_file().sync_all()?;
    match file.persist_noclobber(&path) {
        Ok(_) => Ok(id),
        // Another process created it first.
        Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {
            Ok(fs::read_to_string(&path)?.trim().to_owned())
        }
        Err(error) => Err(error.error),
    }
}
