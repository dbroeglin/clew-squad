use std::{process::ExitCode, sync::Arc};

use clew_core::local::{FAKE_AI_ENV, LocalCore, fake_scenario};
use clew_server::{
    Security, ai, api, app, bind,
    cli::{self, Command},
};

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("clew-server: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), String> {
    let options = match cli::parse(std::env::args().skip(1))? {
        Command::Help => {
            println!("{}", cli::USAGE);
            return Ok(());
        }
        Command::Run(options) => options,
    };
    ai::ensure_isolated(ai::CONFIGURED)?;
    let ai = fake_scenario(std::env::var(FAKE_AI_ENV).ok().as_deref())?;
    if !options.ui_dir.join("index.html").is_file() {
        return Err(format!(
            "no built UI in {}; run `pnpm build` in ui/ or pass --ui-dir",
            options.ui_dir.display()
        ));
    }
    let data_dir = match options.data_dir {
        Some(dir) => dir,
        None => cli::default_data_dir()?,
    };
    let core = LocalCore::open(&[options.packs_dir, data_dir.join("packs")], &data_dir, ai)
        .map_err(|error| {
            format!(
                "cannot open learner data in {}: {error}",
                data_dir.display()
            )
        })?;
    let listener = bind(options.port)
        .await
        .map_err(|error| format!("cannot listen on 127.0.0.1:{}: {error}", options.port))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let security = Security::new(port).map_err(|e| format!("cannot create session token: {e}"))?;
    let router = app(
        api::router(Arc::new(core)),
        &options.ui_dir,
        security.clone(),
    );
    println!(
        "Clew is running. Open this URL in your browser:\n{}",
        security.launch_url()
    );
    axum::serve(listener, router)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .map_err(|error| error.to_string())
}
