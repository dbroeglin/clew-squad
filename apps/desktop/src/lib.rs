//! Desktop shell (ADR-0002): maps Tauri commands and channels to the core API.

pub mod ipc;

use tauri::{Builder, Manager, Runtime, ipc::Invoke, webview::PageLoadEvent};

/// The app's command handler. Each command also needs its ACL permission
/// (`build.rs`, `capabilities/`).
pub fn handler<R: Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        ipc::list_packs,
        ipc::get_exercise,
        ipc::next_hint,
        ipc::cancel_hint,
        ipc::record_progress,
        ipc::consent_status,
        ipc::give_consent,
        ipc::withdraw_consent,
    ]
}

/// A builder with the core state. Callers add [`handler`] and their setup.
pub fn builder<R: Runtime>(core: ipc::Core) -> Builder<R> {
    shell::<R>().manage(core)
}

/// A builder without the core state, for callers that manage an [`ipc::Core`]
/// in their setup once app paths are known.
pub fn shell<R: Runtime>() -> Builder<R> {
    Builder::<R>::new()
        .manage(ipc::HintStreams::default())
        .on_page_load(|webview, payload| {
            // A reloaded page can no longer receive or cancel its old streams.
            if payload.event() == PageLoadEvent::Started {
                webview
                    .state::<ipc::HintStreams>()
                    .cancel_webview(webview.label());
            }
        })
}
