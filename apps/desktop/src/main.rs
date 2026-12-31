#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;

use clew_core::unavailable::UnavailableCore;
use clew_desktop::{builder, handler, ipc::Core};

fn main() {
    // Seam: replace with the M1 core service (#12, #13, #14) when it exists.
    builder::<tauri::Wry>(Core::new(Arc::new(UnavailableCore)))
        .invoke_handler(handler())
        .setup(|app| {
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
