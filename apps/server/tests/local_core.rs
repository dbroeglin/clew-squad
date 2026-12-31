//! #20 demo step 9: the production core through the HTTP adapter, on
//! 127.0.0.1 with the session token (FR-WEB-01, FR-WEB-02, NFR-SEC-01).

use std::{path::Path, sync::Arc};

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use clew_core::local::{FakeScenario, LocalCore};
use clew_server::{Security, api, app};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

const PORT: u16 = 4322;
const HOST: &str = "127.0.0.1:4322";
const ID: &str = "fr.prepa.pt.sample:ex-iterations";

fn server(data: &Path) -> (Router, String) {
    let packs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
    let core = LocalCore::open(&[packs], data, FakeScenario::Complete).unwrap();
    let security = Security::new(PORT).unwrap();
    let launch = security.launch_url();
    (app(api::router(Arc::new(core)), data, security), launch)
}

async fn cookie(router: &Router, launch: &str) -> String {
    let path = launch.strip_prefix(&format!("http://{HOST}")).unwrap();
    let response = router
        .clone()
        .oneshot(
            Request::get(path)
                .header(header::HOST, HOST)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let set = response.headers()[header::SET_COOKIE].to_str().unwrap();
    set.split(';').next().unwrap().to_owned()
}

async fn call(
    router: &Router,
    cookie: &str,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, String) {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::HOST, HOST)
        .header(header::ORIGIN, format!("http://{HOST}"))
        .header(header::COOKIE, cookie);
    if body.is_some() {
        request = request.header(header::CONTENT_TYPE, "application/json");
    }
    let body = body.map_or_else(Body::empty, |body| Body::from(body.to_string()));
    let response = router
        .clone()
        .oneshot(request.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

#[tokio::test]
async fn steps_4_to_8_pass_through_the_http_adapter() {
    let data = tempfile::tempdir().unwrap();
    let (router, launch) = server(data.path());
    let cookie = cookie(&router, &launch).await;

    let (status, packs) = call(&router, &cookie, "GET", "/api/packs", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(packs.contains(ID));

    let exercise = format!("/api/exercises/{ID}");
    let (status, body) = call(&router, &cookie, "GET", &exercise, None).await;
    assert_eq!(status, StatusCode::OK);
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["completed"], false);
    assert!(body["markdown"].as_str().unwrap().contains("$$"));

    let hint = json!({ "exerciseId": ID, "mode": "authored", "replyLanguage": null });
    let (status, events) = call(&router, &cookie, "POST", "/api/hints", Some(hint)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(events.contains(r#""provenance":"authored""#));
    assert!(events.contains(r#""kind":"end""#));

    let done = json!({ "exerciseId": ID, "event": { "kind": "completed" } });
    let (status, _) = call(&router, &cookie, "POST", "/api/progress", Some(done)).await;
    assert!(status.is_success());
    drop(router);

    // Restart with the same data dir.
    let (router, launch) = server(data.path());
    let cookie = self::cookie(&router, &launch).await;
    let (_, body) = call(&router, &cookie, "GET", &exercise, None).await;
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap()["completed"],
        true
    );
}
