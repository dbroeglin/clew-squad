#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{path::PathBuf, sync::Arc};

use clew_core::local::{FAKE_AI_ENV, LocalCore, fake_scenario};
use clew_desktop::{handler, ipc::Core, shell};
use tauri::Manager;

/// Overrides the app data dir, e.g. for a clean first-run demo.
const DATA_DIR_ENV: &str = "CLEW_DATA_DIR";

fn main() {
    shell::<tauri::Wry>()
        .invoke_handler(handler())
        .setup(|app| {
            let data_dir = match std::env::var_os(DATA_DIR_ENV) {
                Some(dir) if !dir.is_empty() => PathBuf::from(dir),
                _ => app.path().app_data_dir()?,
            };
            let ai = fake_scenario(std::env::var(FAKE_AI_ENV).ok().as_deref())?;
            // The bundled sample pack first, then packs the learner installed.
            let pack_dirs = [
                app.path().resource_dir()?.join("packs"),
                data_dir.join("packs"),
            ];
            let core = LocalCore::open(&pack_dirs, &data_dir, ai).map_err(|error| {
                format!(
                    "cannot open learner data in {}: {error}",
                    data_dir.display()
                )
            })?;
            app.manage(Core::new(Arc::new(core)));

            let config = app
                .config()
                .app
                .windows
                .iter()
                .find(|window| window.label == "main")
                .ok_or("missing desktop main window configuration")?;
            tauri::WebviewWindowBuilder::from_config(app, config)?
                .on_document_title_changed(|window, title| {
                    if let Err(error) = window.set_title(&title) {
                        eprintln!("Could not update the desktop window title: {error}");
                    }
                })
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("could not run the Clew desktop app");
}
