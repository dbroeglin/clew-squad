//! Test-only desktop app for the shared `CoreApi` contract suite (Tauri
//! adapter). Its page, `ui/dist-contract` (built by
//! `ui/tests/tauri-adapter.test.mjs`), runs the suite in a real webview
//! against the app's real commands, capabilities and CSP, over the scripted
//! contract core. The page reports one JSON line on stdout, then the app exits.
//! With `CLEW_CONTRACT_VISIBLE` set, the window is shown and stays open.

use std::{sync::Arc, time::Duration};

use clew_core::contract::{Scenario, ScriptedCore};
use clew_desktop::{builder, handler, ipc::Core};
use tauri::{AppHandle, Manager, State, Wry, ipc::Invoke};

struct Contract(Arc<ScriptedCore>);

/// Starts a contract case with a fresh learner in `scenario`.
#[tauri::command]
fn contract_reset(contract: State<'_, Contract>, scenario: String) -> Result<(), String> {
    let scenario = Scenario::parse(&scenario).ok_or(format!("unknown scenario: {scenario}"))?;
    contract.0.reset(scenario);
    Ok(())
}

#[tauri::command]
fn contract_hint_requests(contract: State<'_, Contract>) -> usize {
    contract.0.hint_requests()
}

/// Waits up to 5 s for the shell to drop the AI producer.
#[tauri::command]
async fn contract_hint_stopped(contract: State<'_, Contract>) -> Result<bool, ()> {
    for _ in 0..500 {
        if contract.0.hint_stopped() {
            return Ok(true);
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    Ok(false)
}

#[tauri::command]
fn contract_report(app: AppHandle, report: String) {
    println!("{report}");
    if !visible() {
        app.exit(0);
    }
}

fn visible() -> bool {
    std::env::var_os("CLEW_CONTRACT_VISIBLE").is_some()
}

fn contract_handler() -> impl Fn(Invoke<Wry>) -> bool {
    tauri::generate_handler![
        contract_reset,
        contract_hint_requests,
        contract_hint_stopped,
        contract_report,
    ]
}

fn main() {
    let core = Arc::new(ScriptedCore::new(Scenario::Normal));
    let app_commands = handler::<Wry>();
    let contract_commands = contract_handler();
    builder::<Wry>(Core::new(core.clone()))
        .manage(Contract(core))
        .invoke_handler(move |invoke| {
            if invoke.message.command().starts_with("contract_") {
                contract_commands(invoke)
            } else {
                app_commands(invoke)
            }
        })
        .setup(|app| {
            app.add_capability(include_str!("capability.json"))?;
            if visible() {
                app.get_webview_window("main")
                    .ok_or("missing main window")?
                    .show()?;
            }
            Ok(())
        })
        .run(tauri::generate_context!(
            "examples/contract_desktop/tauri.conf.json"
        ))
        .expect("could not run the contract app");
}
