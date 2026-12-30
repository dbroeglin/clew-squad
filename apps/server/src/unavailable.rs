//! Placeholder core used by the binary until the M1 core service lands
//! (hint ladder #11/#12, consent gate #13, progress #14).

use clew_core::{
    dto::{
        ApiError, ApiErrorCode, ConsentStatus, Exercise, ExerciseId, GiveConsentRequest, HintEvent,
        NextHintRequest, PackSummary, RecordProgressRequest,
    },
    service::CoreService,
};
use futures_core::Stream;

const UNAVAILABLE: ApiError = ApiError {
    code: ApiErrorCode::Internal,
};

/// Answers every operation with an `internal` error; produces no AI traffic.
pub struct UnavailableCore;

impl CoreService for UnavailableCore {
    async fn list_packs(&self) -> Result<Vec<PackSummary>, ApiError> {
        Err(UNAVAILABLE)
    }

    async fn get_exercise(&self, _id: ExerciseId) -> Result<Exercise, ApiError> {
        Err(UNAVAILABLE)
    }

    fn next_hint(&self, _request: NextHintRequest) -> impl Stream<Item = HintEvent> + Send {
        async_stream::stream! {
            yield HintEvent::Error { error: UNAVAILABLE };
        }
    }

    async fn record_progress(&self, _request: RecordProgressRequest) -> Result<(), ApiError> {
        Err(UNAVAILABLE)
    }

    async fn consent_status(&self) -> Result<ConsentStatus, ApiError> {
        Err(UNAVAILABLE)
    }

    async fn give_consent(&self, _request: GiveConsentRequest) -> Result<ConsentStatus, ApiError> {
        Err(UNAVAILABLE)
    }

    async fn withdraw_consent(&self) -> Result<ConsentStatus, ApiError> {
        Err(UNAVAILABLE)
    }
}
