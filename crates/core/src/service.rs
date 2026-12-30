use std::future::Future;

use futures_core::Stream;

use crate::dto::{
    ApiError, ConsentStatus, Exercise, ExerciseId, GiveConsentRequest, HintEvent, NextHintRequest,
    PackSummary, RecordProgressRequest,
};

/// The application operations used by both shells. Implementations own content,
/// learner state, and consent; the shells only translate transport.
pub trait CoreService: Send + Sync {
    fn list_packs(&self) -> impl Future<Output = Result<Vec<PackSummary>, ApiError>> + Send;

    fn get_exercise(
        &self,
        id: ExerciseId,
    ) -> impl Future<Output = Result<Exercise, ApiError>> + Send;

    /// Yields ordered chunks, then one terminal event. Preflight failures are
    /// error events too. Dropping the stream must stop the underlying work.
    /// Authored requests can use a session-scoped [`crate::authored_hints::AuthoredHintLadder`].
    fn next_hint(&self, request: NextHintRequest) -> impl Stream<Item = HintEvent> + Send;

    fn record_progress(
        &self,
        request: RecordProgressRequest,
    ) -> impl Future<Output = Result<(), ApiError>> + Send;

    fn consent_status(&self) -> impl Future<Output = Result<ConsentStatus, ApiError>> + Send;

    fn give_consent(
        &self,
        request: GiveConsentRequest,
    ) -> impl Future<Output = Result<ConsentStatus, ApiError>> + Send;

    fn withdraw_consent(&self) -> impl Future<Output = Result<ConsentStatus, ApiError>> + Send;
}
