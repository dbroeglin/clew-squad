use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

use clew_ai::{
    CancellationToken, CompletionStream, FakeProvider, HintExercise, HintRequest, PriorHint,
    Provider,
};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};

use crate::dto::{ApiError, ApiErrorCode, ConsentStatus, Exercise, GiveConsentRequest, HintLevel};

pub const INVENTORY_VERSION: u32 = 3;

#[derive(Serialize, Deserialize)]
struct ConsentRecord {
    inventory_version: u32,
    granted_at_unix_seconds: u64,
}

/// The service owns one gate per local learner profile. The profile directory
/// must already exist and must not be synced.
pub struct ConsentGate {
    path: PathBuf,
    grant: Mutex<Option<CancellationToken>>,
}

/// Inputs for the sole M1 simulation, an AI hint. Learner progress and profile
/// data are not inputs to the payload builder.
pub struct HintInput<'a> {
    pub exercise: &'a Exercise,
    pub reply_language: Option<&'a str>,
    pub level: HintLevel,
    pub history: &'a [PriorHint],
    pub authored_ladder: &'a [String],
    pub authored_solution: &'a str,
    pub learner_message: Option<&'a str>,
}

impl HintInput<'_> {
    fn into_request(self) -> HintRequest {
        HintRequest {
            exercise: HintExercise {
                id: self.exercise.id.0.clone(),
                markdown: self.exercise.markdown.clone(),
            },
            pack_language: self.exercise.language.clone(),
            reply_language: self
                .reply_language
                .unwrap_or(&self.exercise.language)
                .to_owned(),
            hint_level: match self.level {
                HintLevel::L1 => clew_ai::HintLevel::L1,
                HintLevel::L2 => clew_ai::HintLevel::L2,
                HintLevel::L3 => clew_ai::HintLevel::L3,
                HintLevel::L4 => clew_ai::HintLevel::L4,
            },
            hint_history: self.history.to_vec(),
            authored_ladder: self.authored_ladder.to_vec(),
            authored_solution: self.authored_solution.to_owned(),
            learner_message: self.learner_message.map(str::to_owned),
        }
    }
}

impl ConsentGate {
    pub fn open(profile_dir: &Path) -> io::Result<Self> {
        let path = profile_dir.join("consent.yaml");
        let grant = match File::open(&path) {
            Ok(file) => {
                let record: Option<ConsentRecord> = serde_yaml_ng::from_reader(file)
                    .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
                record
                    .filter(|record| record.inventory_version == INVENTORY_VERSION)
                    .map(|_| CancellationToken::new())
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        Ok(Self {
            path,
            grant: Mutex::new(grant),
        })
    }

    fn grant(&self) -> io::Result<MutexGuard<'_, Option<CancellationToken>>> {
        self.grant
            .lock()
            .map_err(|_| io::Error::other("consent state unavailable"))
    }

    pub fn status(&self) -> io::Result<ConsentStatus> {
        Ok(status(self.grant()?.is_some()))
    }

    pub fn give_consent(&self, request: GiveConsentRequest) -> io::Result<ConsentStatus> {
        if request.inventory_version != INVENTORY_VERSION {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("consent must be given for inventory version {INVENTORY_VERSION}"),
            ));
        }

        let mut grant = self.grant()?;
        let record = ConsentRecord {
            inventory_version: INVENTORY_VERSION,
            granted_at_unix_seconds: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(io::Error::other)?
                .as_secs(),
        };
        let mut file = tempfile::NamedTempFile::new_in(
            self.path.parent().expect("consent file has a parent"),
        )?;
        serde_yaml_ng::to_writer(file.as_file_mut(), &record).map_err(io::Error::other)?;
        file.as_file().sync_all()?;
        file.persist(&self.path).map_err(|error| error.error)?;
        grant.get_or_insert_with(CancellationToken::new);
        Ok(status(true))
    }

    pub fn withdraw_consent(&self) -> io::Result<ConsentStatus> {
        let mut grant = self.grant()?;
        if let Some(token) = grant.take() {
            token.cancel();
        }
        match fs::remove_file(&self.path) {
            Ok(()) => Ok(status(false)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(status(false)),
            Err(delete_error) => {
                // A directory can deny deletion while the existing file is writable.
                // An empty YAML document is a revocation marker, not a grant.
                File::options()
                    .write(true)
                    .truncate(true)
                    .open(&self.path)
                    .and_then(|file| file.sync_all())
                    .map_err(|clear_error| {
                        io::Error::new(
                            clear_error.kind(),
                            format!(
                                "consent revoked in memory only: cannot remove record ({delete_error}) \
                                 or clear it ({clear_error})"
                            ),
                        )
                    })?;
                Ok(status(false))
            }
        }
    }

    /// M1 dispatches only to the fake, even if the Copilot adapter is built.
    pub fn simulate_hint(
        &self,
        provider: &FakeProvider,
        input: HintInput<'_>,
    ) -> Result<CompletionStream, ApiError> {
        self.dispatch_hint(provider, input)
    }

    /// The only AI dispatch path: checks the current grant and builds the
    /// payload. Withdrawal or dropping the returned stream cancels the request.
    pub(crate) fn dispatch_hint(
        &self,
        provider: &dyn Provider,
        input: HintInput<'_>,
    ) -> Result<CompletionStream, ApiError> {
        let grant = self.grant().map_err(|_| ApiError {
            code: ApiErrorCode::Internal,
        })?;
        let cancel = grant
            .as_ref()
            .ok_or(ApiError {
                code: ApiErrorCode::ConsentRequired,
            })?
            .child_token();
        let mut completion = provider.complete(input.into_request(), cancel.clone());
        let cancel_on_drop = cancel.drop_guard();
        Ok(Box::pin(async_stream::stream! {
            let _cancel_on_drop = cancel_on_drop;
            while let Some(event) = completion.next().await {
                yield event;
            }
        }))
    }
}

fn status(granted: bool) -> ConsentStatus {
    ConsentStatus {
        inventory_version: INVENTORY_VERSION,
        granted,
    }
}

#[cfg(test)]
mod tests;
