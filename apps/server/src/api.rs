//! HTTP mapping of [`CoreService`]: JSON for unary calls, SSE for hints.

use std::{convert::Infallible, pin::pin, sync::Arc};

use async_stream::stream;
use axum::{
    Json, Router,
    extract::{Path, State, rejection::JsonRejection},
    http::StatusCode,
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
    routing::{get, post},
};
use clew_core::{
    dto::{ApiError, ApiErrorCode, ExerciseId, HintEvent},
    service::CoreService,
};
use futures_util::StreamExt;
use serde_json::to_string;

/// SSE event name for every hint frame. The data is one JSON `HintEvent`.
pub const HINT_EVENT: &str = "hint";

/// Routes relative to `/api`. Unknown routes return a `notFound` `ApiError`.
pub fn router<S: CoreService + 'static>(service: Arc<S>) -> Router {
    Router::new()
        .route("/packs", get(list_packs::<S>))
        .route("/exercises/{id}", get(get_exercise::<S>))
        .route("/hints", post(next_hint::<S>))
        .route("/progress", post(record_progress::<S>))
        .route(
            "/consent",
            get(consent_status::<S>)
                .post(give_consent::<S>)
                .delete(withdraw_consent::<S>),
        )
        .fallback(|| async { Failure(ApiErrorCode::NotFound) })
        .with_state(service)
}

/// An `ApiError` body with an informative status. Adapters read the body.
pub struct Failure(pub ApiErrorCode);

impl From<ApiError> for Failure {
    fn from(error: ApiError) -> Self {
        Self(error.code)
    }
}

impl From<JsonRejection> for Failure {
    fn from(_: JsonRejection) -> Self {
        Self(ApiErrorCode::InvalidRequest)
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        use ApiErrorCode::*;
        let status = match self.0 {
            NotFound => StatusCode::NOT_FOUND,
            InvalidRequest => StatusCode::BAD_REQUEST,
            NoAuthoredHint | ConsentRequired | ConsentVersionMismatch | NotSignedIn => {
                StatusCode::CONFLICT
            }
            QuotaOrEntitlement => StatusCode::TOO_MANY_REQUESTS,
            NetworkUnavailable | ProviderFailed | TransportFailed => StatusCode::BAD_GATEWAY,
            PackLoadFailed | Internal => StatusCode::INTERNAL_SERVER_ERROR,
        };
        (status, Json(ApiError { code: self.0 })).into_response()
    }
}

type Service<S> = State<Arc<S>>;
type Body<T> = Result<Json<T>, JsonRejection>;

async fn list_packs<S: CoreService>(State(core): Service<S>) -> Result<impl IntoResponse, Failure> {
    Ok(Json(core.list_packs().await?))
}

async fn get_exercise<S: CoreService>(
    State(core): Service<S>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, Failure> {
    Ok(Json(core.get_exercise(ExerciseId(id)).await?))
}

async fn record_progress<S: CoreService>(
    State(core): Service<S>,
    body: Body<clew_core::dto::RecordProgressRequest>,
) -> Result<impl IntoResponse, Failure> {
    core.record_progress(body?.0).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn consent_status<S: CoreService>(
    State(core): Service<S>,
) -> Result<impl IntoResponse, Failure> {
    Ok(Json(core.consent_status().await?))
}

async fn give_consent<S: CoreService>(
    State(core): Service<S>,
    body: Body<clew_core::dto::GiveConsentRequest>,
) -> Result<impl IntoResponse, Failure> {
    Ok(Json(core.give_consent(body?.0).await?))
}

async fn withdraw_consent<S: CoreService>(
    State(core): Service<S>,
) -> Result<impl IntoResponse, Failure> {
    Ok(Json(core.withdraw_consent().await?))
}

/// Streams the core's hint events as SSE `hint` frames and stops after the
/// terminal event. A client disconnect drops the core stream, which stops
/// the underlying work. A malformed request is a 400 with an `ApiError` body.
async fn next_hint<S: CoreService + 'static>(
    State(core): Service<S>,
    body: Body<clew_core::dto::NextHintRequest>,
) -> Result<impl IntoResponse, Failure> {
    let request = body?.0;
    let frames = stream! {
        let mut events = pin!(core.next_hint(request));
        while let Some(event) = events.next().await {
            let terminal = !matches!(event, HintEvent::Chunk { .. });
            let Ok(data) = to_string(&event) else { break };
            yield Ok::<_, Infallible>(Event::default().event(HINT_EVENT).data(data));
            if terminal {
                break;
            }
        }
    };
    Ok(Sse::new(frames).keep_alive(KeepAlive::default()))
}
