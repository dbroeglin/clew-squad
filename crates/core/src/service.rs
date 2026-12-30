use std::future::Future;

use crate::dto::{
    ApiError, ConsentStatus, Exercise, ExerciseId, GiveConsentRequest, PackSummary,
    RecordProgressRequest,
};

/// The application operations used by both shells. Implementations own content,
/// learner state, and consent; the shells only translate transport.
pub trait CoreService: Send + Sync {
    fn list_packs(&self) -> impl Future<Output = Result<Vec<PackSummary>, ApiError>> + Send;

    fn get_exercise(
        &self,
        id: ExerciseId,
    ) -> impl Future<Output = Result<Exercise, ApiError>> + Send;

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
