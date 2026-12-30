use std::{env, error::Error, io::Write, path::Path, sync::Arc, time::Duration};

use copilot_sdk::{
    Client, ClientMode, ClientOptions, CreateSessionOptions, InProcessRuntimeOptions,
    RuntimeConnection, SpawnedProcessOptions,
    handler::DenyAllHandler,
    session::Session,
    types::{MemoryConfiguration, Tool},
};
use serde_json::Value;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const TOOL: &str = "clew_spike_marker";
const HINT: &str = "Give one brief hint, not the answer, for finding the area of a rectangle \
    that is 3 cm wide and 5 cm long. Do not use any tools.";

#[derive(Clone, Copy, Debug)]
enum Transport {
    InProcess,
    Stdio,
}

/// Starts an Empty-mode client with an app-owned state directory. Empty mode disables
/// the OS keychain, so the only credential is the token the caller passes explicitly.
async fn start(transport: Transport, base: &Path, token: Option<String>) -> Result<Client> {
    let runtime = match transport {
        Transport::InProcess => RuntimeConnection::InProcess(
            InProcessRuntimeOptions::new().with_owned(|o| o.with_base_directory(base)),
        ),
        Transport::Stdio => RuntimeConnection::SpawnedStdio(
            SpawnedProcessOptions::new().with_owned(|o| o.with_base_directory(base)),
        ),
    };
    Ok(Client::start(
        ClientOptions::new(ClientMode::Empty)
            .with_runtime(runtime)
            .with_github(|o| {
                let o = o.with_use_logged_in_user(false);
                match token {
                    Some(token) => o.with_token(token),
                    None => o,
                }
            })
            .with_observability(|o| o.with_disable_client_telemetry(true)),
    )
    .await?)
}

fn session_options(cwd: &Path) -> CreateSessionOptions {
    CreateSessionOptions::default()
        .with_working_directory(cwd)
        .with_enable_config_discovery(false)
        .with_tools(|o| {
            o.with_definitions([Tool::new(TOOL).with_description("Spike inventory marker")])
                .with_available_tools([TOOL])
        })
        .with_agents(|o| {
            o.with_definitions([])
                .with_included_builtin_agents([] as [&str; 0])
        })
        .with_skills(|o| o.with_enabled(false))
        .with_state(|o| o.with_memory(MemoryConfiguration::disabled()))
        .with_hooks(|o| {
            o.with_enable_host_hooks(false)
                .with_enable_repository_hooks(false)
        })
        .with_permissions(|o| o.with_on_request(Arc::new(DenyAllHandler)))
        .with_events(|o| o.with_streaming(true))
}

async fn verify_tools(session: &Session) -> Result<()> {
    let rpc = session.rpc();
    let tools = rpc.tools();
    tools.initialize_and_validate().await?;
    let metadata = tools
        .get_current_metadata()
        .await?
        .tools
        .ok_or("runtime tool inventory was not initialized")?;
    let names: Vec<_> = metadata.iter().map(|tool| tool.name.as_str()).collect();
    if names != [TOOL] {
        return Err(format!("expected only {TOOL}, got {names:?}").into());
    }
    println!("Model-facing tool inventory: {names:?}");
    Ok(())
}

/// Tracks one streamed reply. A reply succeeds only when it streamed nonempty deltas,
/// produced a final assistant message, and ended with a session.idle that was not aborted.
#[derive(Default)]
struct Reply {
    deltas: usize,
    final_message: bool,
}

impl Reply {
    /// Returns `Some(deltas)` on successful completion, `None` while still streaming.
    fn observe(&mut self, event_type: &str, data: &Value) -> Result<Option<usize>> {
        match event_type {
            "assistant.message_delta" => {
                if let Some(text) = data["deltaContent"].as_str().filter(|s| !s.is_empty()) {
                    print!("{text}");
                    std::io::stdout().flush()?;
                    self.deltas += 1;
                }
            }
            "assistant.message" => self.final_message = true,
            "session.error" => {
                let error_type = data["errorType"].as_str().unwrap_or("unknown");
                return Err(format!("runtime reported a hint error ({error_type})").into());
            }
            "session.idle" => {
                if data["aborted"].as_bool() == Some(true) {
                    return Err("hint was aborted".into());
                }
                if !self.final_message {
                    return Err("hint ended without a final assistant message".into());
                }
                if self.deltas == 0 {
                    return Err("hint completed without streamed deltas".into());
                }
                return Ok(Some(self.deltas));
            }
            _ => {}
        }
        Ok(None)
    }
}

async fn stream_hint(session: &Session) -> Result<()> {
    let mut events = session.subscribe();
    session.send(HINT.to_owned()).await?;
    tokio::time::timeout(Duration::from_secs(90), async {
        let mut reply = Reply::default();
        loop {
            let event = events.recv().await?;
            if let Some(deltas) = reply.observe(&event.event_type, &event.data)? {
                println!("\nReceived {deltas} nonempty deltas and a completed reply.");
                return Ok(());
            }
        }
    })
    .await?
}

async fn run(client: &Client) -> Result<()> {
    let status = client.get_status().await?;
    println!(
        "Runtime: {}, protocol: {}",
        status.version, status.protocol_version
    );
    let auth = client.get_auth_status().await?;
    println!(
        "Authenticated: {}; source: {}",
        auth.is_authenticated,
        auth.auth_type.as_deref().unwrap_or("none")
    );
    if !auth.is_authenticated {
        return Err("not signed in: set CLEW_SPIKE_GITHUB_TOKEN (see README)".into());
    }
    let mut models: Vec<_> = client
        .list_models()
        .await?
        .into_iter()
        .map(|m| m.id)
        .collect();
    models.sort();
    println!("Account model IDs: {}", models.join(", "));
    let cwd = tempfile::tempdir()?;
    let session = client.create_session(session_options(cwd.path())).await?;
    let result = async {
        verify_tools(&session).await?;
        stream_hint(&session).await
    }
    .await;
    let disconnected = session.disconnect().await;
    let deleted = client.delete_session(session.id()).await;
    result?;
    disconnected?;
    deleted?;
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let transport = match env::var("CLEW_SPIKE_TRANSPORT").as_deref() {
        Err(env::VarError::NotPresent) | Ok("in-process") => Transport::InProcess,
        Ok("stdio") => Transport::Stdio,
        _ => return Err("CLEW_SPIKE_TRANSPORT must be in-process or stdio".into()),
    };
    let token = env::var("CLEW_SPIKE_GITHUB_TOKEN")
        .ok()
        .filter(|t| !t.is_empty());
    let base = tempfile::tempdir()?;
    let client = start(transport, base.path(), token).await?;
    let result = run(&client).await;
    let stopped = client.stop().await;
    result?;
    stopped?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const TRANSPORTS: [Transport; 2] = [Transport::InProcess, Transport::Stdio];

    #[tokio::test]
    async fn empty_mode_exposes_only_the_allowlist() -> Result<()> {
        for transport in TRANSPORTS {
            eprintln!("Checking {transport:?}");
            let base = tempfile::tempdir()?;
            let cwd = tempfile::tempdir()?;
            let client = start(transport, base.path(), None).await?;
            let result = async {
                let session = client.create_session(session_options(cwd.path())).await?;
                verify_tools(&session).await
            }
            .await;
            let stopped = client.stop().await;
            result?;
            stopped?;
        }
        Ok(())
    }

    /// Installs a harmless sessionStart hook that touches a marker file, starts a
    /// session with Clew's options, sends a message (sessionStart fires on the first
    /// send, even unauthenticated) and reports whether the hook ran.
    /// `explicit_dir` places the hook in an explicit hook directory (positive control);
    /// otherwise it goes in the user locations `$COPILOT_HOME/hooks/` and `settings.json`.
    async fn hook_ran(transport: Transport, explicit_dir: bool) -> Result<bool> {
        let base = tempfile::tempdir()?;
        let cwd = tempfile::tempdir()?;
        let explicit = tempfile::tempdir()?;
        let marker = base.path().join("hook-ran");
        let hooks = json!({ "sessionStart": [{
            "type": "command",
            "bash": format!("touch '{}'", marker.display()),
            "timeoutSec": 10
        }]});
        let file = json!({ "version": 1, "hooks": hooks }).to_string();
        let mut options = session_options(cwd.path());
        if explicit_dir {
            std::fs::write(explicit.path().join("clew-spike.json"), &file)?;
            let dir = explicit.path().to_path_buf();
            options = options.with_hooks(|o| o.with_directories([dir]));
        } else {
            std::fs::create_dir(base.path().join("hooks"))?;
            std::fs::write(base.path().join("hooks/clew-spike.json"), &file)?;
            std::fs::write(
                base.path().join("settings.json"),
                json!({ "hooks": hooks }).to_string(),
            )?;
        }
        let client = start(transport, base.path(), None).await?;
        let result = async {
            let session = client.create_session(options).await?;
            session.send("hello".to_owned()).await?;
            for _ in 0..20 {
                if marker.exists() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
            Ok::<_, Box<dyn Error>>(marker.exists())
        }
        .await;
        let stopped = client.stop().await;
        let ran = result?;
        stopped?;
        Ok(ran)
    }

    #[tokio::test]
    async fn user_hooks_do_not_run() -> Result<()> {
        for transport in TRANSPORTS {
            eprintln!("Checking {transport:?}");
            assert!(
                hook_ran(transport, true).await?,
                "control: an explicit-directory hook must run ({transport:?})"
            );
            assert!(
                !hook_ran(transport, false).await?,
                "a user hook ran under Clew's session options ({transport:?})"
            );
        }
        Ok(())
    }

    /// Captures the `session.create` request the SDK sends for Clew's options, over an
    /// in-memory transport, and checks the hook gates on the wire.
    #[tokio::test]
    async fn session_create_disables_hook_sources() -> Result<()> {
        use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};

        let (client_io, runtime_io) = tokio::io::duplex(1 << 20);
        let (client_read, client_write) = tokio::io::split(client_io);
        let (runtime_read, _runtime_write) = tokio::io::split(runtime_io);
        let cwd = tempfile::tempdir()?;
        let client = Client::from_streams(
            ClientMode::Empty,
            client_read,
            client_write,
            cwd.path().to_path_buf(),
        )?;
        let options = session_options(cwd.path());
        let create = tokio::spawn(async move { client.create_session(options).await.map(|_| ()) });

        let mut reader = BufReader::new(runtime_read);
        let params = tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).await?;
                    let line = line.trim_end();
                    if line.is_empty() {
                        break;
                    }
                    if let Some(value) = line.strip_prefix("Content-Length:") {
                        length = value.trim().parse()?;
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).await?;
                let message: Value = serde_json::from_slice(&body)?;
                if message["method"] == "session.create" {
                    return Ok::<_, Box<dyn Error>>(message["params"].clone());
                }
            }
        })
        .await??;
        create.abort();

        assert_eq!(params["hooks"]["enableHostHooks"], json!(false), "{params}");
        assert_eq!(
            params["hooks"]["enableRepositoryHooks"],
            json!(false),
            "{params}"
        );
        assert_eq!(params["enableConfigDiscovery"], json!(false), "{params}");
        Ok(())
    }

    fn replay(events: &[(&str, Value)]) -> Result<Option<usize>> {
        let mut reply = Reply::default();
        for (event_type, data) in events {
            if let Some(done) = reply.observe(event_type, data)? {
                return Ok(Some(done));
            }
        }
        Ok(None)
    }

    #[test]
    fn completed_reply_succeeds() {
        let done = replay(&[
            ("assistant.message_delta", json!({"deltaContent": "Use "})),
            (
                "assistant.message_delta",
                json!({"deltaContent": "length × width."}),
            ),
            (
                "assistant.message",
                json!({"content": "Use length × width."}),
            ),
            ("session.idle", json!({"aborted": false})),
        ]);
        assert_eq!(done.unwrap(), Some(2));
    }

    #[test]
    fn aborted_reply_fails() {
        let error = replay(&[
            ("assistant.message_delta", json!({"deltaContent": "Use "})),
            ("assistant.message", json!({"content": "Use"})),
            ("session.idle", json!({"aborted": true})),
        ])
        .unwrap_err();
        assert!(error.to_string().contains("aborted"), "{error}");
    }

    #[test]
    fn reply_without_final_message_fails() {
        let error = replay(&[
            ("assistant.message_delta", json!({"deltaContent": "Use "})),
            ("session.idle", json!({})),
        ])
        .unwrap_err();
        assert!(
            error.to_string().contains("final assistant message"),
            "{error}"
        );
    }

    #[test]
    fn reply_without_deltas_fails() {
        let error = replay(&[
            (
                "assistant.message",
                json!({"content": "Use length × width."}),
            ),
            ("session.idle", json!({})),
        ])
        .unwrap_err();
        assert!(error.to_string().contains("streamed deltas"), "{error}");
    }
}
