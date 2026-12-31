//! Test-only server for the shared `CoreApi` contract suite (HTTP adapter).
//! Serves the real router and localhost guard over the scripted contract core
//! (`clew_core::contract`). Prints the launch URL.
//!
//! Usage: contract_server <normal|providerError|disconnected|stalled>

use std::{io::Write, sync::Arc, time::Duration};

use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use clew_core::contract::{Scenario, ScriptedCore};
use clew_server::{Security, api, app, bind};

/// Test probes for `hintRequestsStarted` and `waitForHintCancellation`.
fn probes(core: Arc<ScriptedCore>) -> Router {
    Router::new()
        .route(
            "/hint-requests",
            get(|State(core): State<Arc<ScriptedCore>>| async move { Json(core.hint_requests()) }),
        )
        .route(
            "/hint-stopped",
            get(|State(core): State<Arc<ScriptedCore>>| async move {
                let wait = async {
                    while !core.hint_stopped() {
                        tokio::time::sleep(Duration::from_millis(10)).await;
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
    let name = std::env::args().nth(1);
    let scenario = name
        .as_deref()
        .and_then(Scenario::parse)
        .ok_or_else(|| format!("unknown scenario: {name:?}"))?;
    let core = Arc::new(ScriptedCore::new(scenario));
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
