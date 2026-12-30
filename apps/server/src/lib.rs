//! Web shell (ADR-0002, ADR-0015): maps HTTP/SSE to [`CoreService`] and serves
//! the built UI to one learner on loopback only.

pub mod ai;
pub mod api;
pub mod cli;
pub mod security;
pub mod unavailable;

use std::{io, net::Ipv4Addr, path::Path};

use axum::{Router, middleware::from_fn_with_state};
use tokio::net::TcpListener;
use tower_http::services::ServeDir;

pub use security::Security;

/// The only address the server listens on. There is deliberately no option
/// to change it: network access is deferred to multi-user web mode.
pub const LOOPBACK: Ipv4Addr = Ipv4Addr::LOCALHOST;

/// Binds `127.0.0.1:<port>`; port 0 picks a free port.
pub async fn bind(port: u16) -> io::Result<TcpListener> {
    TcpListener::bind((LOOPBACK, port)).await
}

/// The complete application: `/api` routes and the static UI, all behind the
/// localhost guard.
pub fn app(api: Router, ui_dir: &Path, security: Security) -> Router {
    Router::new()
        .nest("/api", api)
        .fallback_service(ServeDir::new(ui_dir))
        .layer(from_fn_with_state(security, security::guard))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn binds_to_loopback_only() {
        let listener = bind(0).await.unwrap();
        let address = listener.local_addr().unwrap();
        assert_eq!(address.ip(), LOOPBACK);
        assert_ne!(address.port(), 0);
    }
}
