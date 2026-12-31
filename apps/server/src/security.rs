//! Localhost hardening (ADR-0015): loopback-only `Host`, same-origin `Origin`
//! and a per-launch session token exchanged for an `HttpOnly` cookie.

use std::sync::Arc;

use axum::{
    extract::{Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use subtle::ConstantTimeEq;

use crate::LOOPBACK;

const TOKEN_BYTES: usize = 32;

/// Per-launch security context for one server bound to `127.0.0.1:<port>`.
#[derive(Clone)]
pub struct Security(Arc<Inner>);

struct Inner {
    token: String,
    host: String,
    origin: String,
    cookie_name: String,
}

impl Security {
    /// Creates a context with a fresh random session token.
    pub fn new(port: u16) -> Result<Self, getrandom::Error> {
        let mut bytes = [0u8; TOKEN_BYTES];
        getrandom::fill(&mut bytes)?;
        let token = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        Ok(Self::with_token(port, token))
    }

    fn with_token(port: u16, token: String) -> Self {
        let host = format!("{LOOPBACK}:{port}");
        Self(Arc::new(Inner {
            origin: format!("http://{host}"),
            // Cookies are not isolated by port, so instances must not clobber each other.
            cookie_name: format!("clew_session_{port}"),
            token,
            host,
        }))
    }

    /// The URL to open once; it carries the token and is exchanged for a cookie.
    pub fn launch_url(&self) -> String {
        format!("{}/?token={}", self.0.origin, self.0.token)
    }

    fn token_matches(&self, candidate: &str) -> bool {
        candidate.as_bytes().ct_eq(self.0.token.as_bytes()).into()
    }

    fn host_allowed(&self, request: &Request) -> bool {
        let mut hosts = request.headers().get_all(header::HOST).iter();
        let host_ok = matches!(
            (hosts.next(), hosts.next()),
            (Some(host), None) if host.as_bytes() == self.0.host.as_bytes()
        );
        // An absolute-form request target must name the same authority.
        let authority_ok = request
            .uri()
            .authority()
            .is_none_or(|authority| authority.as_str() == self.0.host);
        host_ok && authority_ok
    }

    fn origin_allowed(&self, request: &Request) -> bool {
        let mut origins = request.headers().get_all(header::ORIGIN).iter();
        match (origins.next(), origins.next()) {
            (Some(origin), None) => origin.as_bytes() == self.0.origin.as_bytes(),
            // Browsers always send Origin on unsafe methods; require it there.
            (None, _) => matches!(*request.method(), Method::GET | Method::HEAD),
            _ => false,
        }
    }

    fn cookie_valid(&self, headers: &HeaderMap) -> bool {
        headers
            .get_all(header::COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(';'))
            .filter_map(|pair| pair.trim().split_once('='))
            .any(|(name, value)| name == self.0.cookie_name && self.token_matches(value))
    }

    fn session_cookie(&self) -> HeaderValue {
        let cookie = format!(
            "{}={}; Path=/; HttpOnly; SameSite=Strict",
            self.0.cookie_name, self.0.token
        );
        HeaderValue::from_str(&cookie).expect("hex token and fixed attributes are valid")
    }
}

/// Middleware for every route. Wrong `Host`/`Origin` get 403; a missing or
/// invalid session gets 401.
pub async fn guard(State(security): State<Security>, request: Request, next: Next) -> Response {
    let mut response = check(&security, request, next).await;
    let headers = response.headers_mut();
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("frame-ancestors 'none'"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

async fn check(security: &Security, request: Request, next: Next) -> Response {
    if !security.host_allowed(&request) || !security.origin_allowed(&request) {
        return (StatusCode::FORBIDDEN, "Forbidden").into_response();
    }
    if let Some(token) = launch_token(&request) {
        if !security.token_matches(token) {
            return unauthorized();
        }
        let mut response = (StatusCode::SEE_OTHER, [(header::LOCATION, "/")]).into_response();
        response
            .headers_mut()
            .insert(header::SET_COOKIE, security.session_cookie());
        return response;
    }
    if security.cookie_valid(request.headers()) {
        next.run(request).await
    } else {
        unauthorized()
    }
}

/// The token query parameter, only on `GET /` (the printed launch URL).
fn launch_token(request: &Request) -> Option<&str> {
    if request.method() != Method::GET || request.uri().path() != "/" {
        return None;
    }
    request
        .uri()
        .query()?
        .split('&')
        .find_map(|pair| pair.strip_prefix("token="))
}

fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        "Unauthorized: open the URL printed by clew-server.",
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use axum::{Router, body::Body, middleware::from_fn_with_state, routing::get};
    use tower::ServiceExt;

    use super::*;

    const PORT: u16 = 4321;
    const TOKEN: &str = "0123456789abcdef";
    const HOST: &str = "127.0.0.1:4321";
    const ORIGIN: &str = "http://127.0.0.1:4321";
    const COOKIE: &str = "clew_session_4321=0123456789abcdef";

    fn app() -> Router {
        let security = Security::with_token(PORT, TOKEN.into());
        Router::new()
            .route("/", get(|| async { "ui" }))
            .route(
                "/api/thing",
                get(|| async { "read" }).post(|| async { "write" }),
            )
            .layer(from_fn_with_state(security, guard))
    }

    fn request(method: Method, uri: &str, headers: &[(&str, &str)]) -> Request {
        let mut builder = Request::builder().method(method).uri(uri);
        for (name, value) in headers {
            builder = builder.header(*name, *value);
        }
        builder.body(Body::empty()).unwrap()
    }

    async fn send(request: Request) -> Response {
        app().oneshot(request).await.unwrap()
    }

    async fn status(method: Method, uri: &str, headers: &[(&str, &str)]) -> StatusCode {
        send(request(method, uri, headers)).await.status()
    }

    #[tokio::test]
    async fn launch_url_token_is_exchanged_for_a_strict_http_only_cookie() {
        let response = send(request(
            Method::GET,
            "/?token=0123456789abcdef",
            &[("host", HOST)],
        ))
        .await;
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(response.headers()[header::LOCATION], "/");
        assert_eq!(
            response.headers()[header::SET_COOKIE],
            "clew_session_4321=0123456789abcdef; Path=/; HttpOnly; SameSite=Strict"
        );
        assert_eq!(response.headers()[header::REFERRER_POLICY], "no-referrer");
        assert_eq!(
            Security::with_token(PORT, TOKEN.into()).launch_url(),
            "http://127.0.0.1:4321/?token=0123456789abcdef"
        );
    }

    #[tokio::test]
    async fn valid_session_reaches_routes() {
        let cookies = "theme=dark; clew_session_4321=0123456789abcdef";
        let read = [("host", HOST), ("cookie", cookies)];
        assert_eq!(
            status(Method::GET, "/api/thing", &read).await,
            StatusCode::OK
        );
        let write = [("host", HOST), ("cookie", COOKIE), ("origin", ORIGIN)];
        assert_eq!(
            status(Method::POST, "/api/thing", &write).await,
            StatusCode::OK
        );
    }

    #[tokio::test]
    async fn missing_or_invalid_token_gets_401() {
        for headers in [
            &[("host", HOST)][..],
            &[
                ("host", HOST),
                ("cookie", "clew_session_4321=0123456789abcdee"),
            ],
            &[("host", HOST), ("cookie", "clew_session_4321=")],
            &[
                ("host", HOST),
                ("cookie", "clew_session_4321=0123456789abcdef0"),
            ],
            // A session cookie for another instance's port is not ours.
            &[
                ("host", HOST),
                ("cookie", "clew_session_4322=0123456789abcdef"),
            ],
        ] {
            assert_eq!(
                status(Method::GET, "/api/thing", headers).await,
                StatusCode::UNAUTHORIZED,
                "{headers:?}"
            );
        }
        for uri in ["/?token=wrong", "/?token=", "/?other=1"] {
            assert_eq!(
                status(Method::GET, uri, &[("host", HOST)]).await,
                StatusCode::UNAUTHORIZED,
                "{uri}"
            );
        }
        // The token is only accepted on the launch URL, never as an API credential.
        let api = "/api/thing?token=0123456789abcdef";
        assert_eq!(
            status(Method::GET, api, &[("host", HOST)]).await,
            StatusCode::UNAUTHORIZED
        );
    }

    #[tokio::test]
    async fn wrong_host_gets_403_even_with_a_valid_session() {
        for host in [
            "localhost:4321",
            "127.0.0.1:4322",
            "127.0.0.1",
            "attacker.example:4321",
            "127.0.0.1:4321.attacker.example",
            "",
        ] {
            let headers = [("host", host), ("cookie", COOKIE)];
            assert_eq!(
                status(Method::GET, "/api/thing", &headers).await,
                StatusCode::FORBIDDEN,
                "{host}"
            );
        }
        let no_host = [("cookie", COOKIE)];
        assert_eq!(
            status(Method::GET, "/api/thing", &no_host).await,
            StatusCode::FORBIDDEN
        );
        let launch = [("host", "attacker.example:4321")];
        assert_eq!(
            status(Method::GET, "/?token=0123456789abcdef", &launch).await,
            StatusCode::FORBIDDEN
        );
        let duplicate = [
            ("host", HOST),
            ("host", "attacker.example"),
            ("cookie", COOKIE),
        ];
        assert_eq!(
            status(Method::GET, "/api/thing", &duplicate).await,
            StatusCode::FORBIDDEN
        );
        let absolute = [("host", HOST), ("cookie", COOKIE)];
        assert_eq!(
            status(
                Method::GET,
                "http://attacker.example:4321/api/thing",
                &absolute
            )
            .await,
            StatusCode::FORBIDDEN
        );
    }

    #[tokio::test]
    async fn wrong_or_missing_origin_gets_403() {
        for origin in [
            "http://attacker.example",
            "http://localhost:4321",
            "https://127.0.0.1:4321",
            "http://127.0.0.1:4322",
            "null",
        ] {
            for method in [Method::GET, Method::POST] {
                let headers = [("host", HOST), ("cookie", COOKIE), ("origin", origin)];
                assert_eq!(
                    status(method.clone(), "/api/thing", &headers).await,
                    StatusCode::FORBIDDEN,
                    "{method} {origin}"
                );
            }
        }
        let no_origin = [("host", HOST), ("cookie", COOKIE)];
        assert_eq!(
            status(Method::POST, "/api/thing", &no_origin).await,
            StatusCode::FORBIDDEN
        );
        let twice = [
            ("host", HOST),
            ("cookie", COOKIE),
            ("origin", ORIGIN),
            ("origin", ORIGIN),
        ];
        assert_eq!(
            status(Method::POST, "/api/thing", &twice).await,
            StatusCode::FORBIDDEN
        );
    }

    #[tokio::test]
    async fn fresh_tokens_are_random_and_long() {
        let [a, b] = [Security::new(1).unwrap(), Security::new(1).unwrap()];
        assert_ne!(a.0.token, b.0.token);
        assert_eq!(a.0.token.len(), TOKEN_BYTES * 2);
    }
}
