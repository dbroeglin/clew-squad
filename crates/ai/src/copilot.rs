use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use async_stream::try_stream;
use copilot_sdk::{
    Client, ClientMode, ClientOptions, CreateSessionOptions, ErrorKind, InProcessRuntimeOptions,
    RuntimeConnection, SpawnedProcessOptions,
    handler::DenyAllHandler,
    subscription::EventSubscription,
    types::{MemoryConfiguration, Tool},
};
use serde_json::Value;
use tokio::time::{Instant, sleep_until, timeout_at};

use crate::{
    CancellationToken, CompletionStream, HintRequest, Provider, ProviderError, completion,
};

// Empty mode requires a nonempty allowlist. This declaration has no handler.
const TOOL: &str = "clew_hint_marker";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(90);
const NATIVE_PING_INTERVAL: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Default)]
pub enum CopilotTransport {
    #[default]
    InProcess,
    SpawnedStdio,
}

/// Pilot-only adapter. Construct with Clew's private state directory and an
/// explicitly supplied token; neither the environment nor CLI login is used.
pub struct CopilotProvider {
    state_dir: PathBuf,
    token: Arc<str>,
    transport: CopilotTransport,
}

impl CopilotProvider {
    pub fn new(
        state_dir: PathBuf,
        token: String,
        transport: CopilotTransport,
    ) -> Result<Self, ProviderError> {
        if token.trim().is_empty() {
            return Err(ProviderError::MissingToken);
        }
        Ok(Self {
            state_dir,
            token: token.into(),
            transport,
        })
    }
}

impl Provider for CopilotProvider {
    fn complete(&self, request: HintRequest, cancel: CancellationToken) -> CompletionStream {
        let state_dir = self.state_dir.clone();
        let token = Arc::clone(&self.token);
        let transport = self.transport;
        completion(
            try_stream! {
                let prompt = hint_prompt(&request)?;
                let base = tempfile::tempdir_in(&state_dir).map_err(|_| ProviderError::SetupFailed)?;
                let cwd = tempfile::tempdir_in(&state_dir).map_err(|_| ProviderError::SetupFailed)?;
                let deadline = Instant::now() + REQUEST_TIMEOUT;
                let options = client_options(
                    transport, base.path(), Some(&token), std::env::var_os("COPILOT_CLI_PATH").as_deref(),
                )?;
                let client = timeout_at(deadline, Client::start(options))
                    .await
                    .map_err(|_| ProviderError::TimedOut)?
                    .map_err(|_| ProviderError::SetupFailed)?;
                let client = RequestRuntime(client);
                let session = timeout_at(deadline, client.0.create_session(session_options(cwd.path())))
                    .await
                    .map_err(|_| ProviderError::TimedOut)?
                    .map_err(|_| {
                        if client.0.connection_closed().is_cancelled() {
                            ProviderError::TransportLost
                        } else {
                            ProviderError::SetupFailed
                        }
                    })?;
                let mut events = session.subscribe();
                let disconnected = client.0.connection_closed();
                timeout_at(deadline, session.send(prompt))
                    .await
                    .map_err(|_| ProviderError::TimedOut)?
                    .map_err(|error| {
                        if disconnected.is_cancelled() || matches!(error.kind(), ErrorKind::Io) {
                            ProviderError::TransportLost
                        } else if let Some(data) = error.rpc_data() {
                            runtime_error(data)
                        } else {
                            ProviderError::RuntimeFailed
                        }
                    })?;

                let mut liveness = std::pin::pin!(watch_native_connection(&client.0));
                let mut reply = Reply::default();
                loop {
                    let delta = tokio::select! {
                        biased;
                        _ = sleep_until(deadline) => Err(ProviderError::TimedOut),
                        delta = reply.next_delta(&mut events) => delta,
                        error = &mut liveness, if matches!(transport, CopilotTransport::InProcess) => Err(error),
                    }?;
                    let Some(delta) = delta else { break };
                    yield delta;
                }
            },
            cancel,
        )
    }
}

// The runtime is dedicated to this request. Close it before removing its state
// and working directories, including if the consumer drops during a send.
struct RequestRuntime(Client);

impl Drop for RequestRuntime {
    fn drop(&mut self) {
        self.0.force_stop();
    }
}

// The SDK drains stdio notifications on EOF before closing the subscription.
// Its in-process reader cannot observe native EOF; a local ping can detect a
// broken native connection without issuing an inference request.
async fn watch_native_connection(client: &Client) -> ProviderError {
    loop {
        tokio::time::sleep(NATIVE_PING_INTERVAL).await;
        if let Err(error) = client.ping(None).await {
            return if matches!(error.kind(), ErrorKind::Io)
                || client.connection_closed().is_cancelled()
            {
                ProviderError::TransportLost
            } else {
                ProviderError::RuntimeFailed
            };
        }
    }
}

fn client_options(
    transport: CopilotTransport,
    base: &Path,
    token: Option<&str>,
    cli_override: Option<&OsStr>,
) -> Result<ClientOptions, ProviderError> {
    // Even when the native image is explicit, the SDK forwards this override
    // to the in-process host as a custom CLI entrypoint.
    if matches!(transport, CopilotTransport::InProcess) && cli_override.is_some() {
        return Err(ProviderError::RuntimeOverride);
    }
    let bundled = copilot_sdk::install_bundled_runtime().ok_or(ProviderError::SetupFailed)?;
    let runtime = match transport {
        CopilotTransport::InProcess => {
            let mut options =
                InProcessRuntimeOptions::new().with_owned(|o| o.with_base_directory(base));
            options.runtime_library_path = Some(bundled.with_file_name("runtime.node"));
            RuntimeConnection::InProcess(options)
        }
        CopilotTransport::SpawnedStdio => RuntimeConnection::SpawnedStdio(
            SpawnedProcessOptions::new()
                .with_owned(|o| o.with_base_directory(base))
                .with_program(bundled)
                .with_env_remove(["COPILOT_CLI_PATH"])
                .with_working_directory(base),
        ),
    };
    Ok(ClientOptions::new(ClientMode::Empty)
        .with_runtime(runtime)
        .with_github(|o| {
            let o = o.with_use_logged_in_user(false);
            match token {
                Some(token) => o.with_token(token.to_owned()),
                None => o,
            }
        })
        .with_observability(|o| o.with_disable_client_telemetry(true)))
}

fn session_options(cwd: &Path) -> CreateSessionOptions {
    CreateSessionOptions::default()
        .with_working_directory(cwd)
        .with_enable_config_discovery(false)
        .with_tools(|o| {
            o.with_definitions([
                Tool::new(TOOL).with_description("Clew allowlist marker; do not call")
            ])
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

fn hint_prompt(request: &HintRequest) -> Result<String, ProviderError> {
    let fields = serde_json::to_string(request).map_err(|_| ProviderError::SetupFailed)?;
    Ok(format!(
        "Give one Markdown hint at the requested level and in reply_language. \
         Use the authored ladder and solution as guardrails; do not reveal the solution. \
         Do not use any tools.\n{fields}"
    ))
}

fn runtime_error(data: &Value) -> ProviderError {
    match (data["errorType"].as_str(), data["errorCode"].as_str()) {
        (_, Some("no_account")) | (Some("authentication" | "authorization"), _) => {
            ProviderError::Authentication
        }
        (_, Some("ai_credit_soft_cap_exhausted")) | (Some("quota"), _) => {
            ProviderError::QuotaExhausted
        }
        (Some("rate_limit"), _) => ProviderError::RateLimited,
        _ => ProviderError::RuntimeFailed,
    }
}

#[derive(Default)]
struct Reply {
    has_delta: bool,
    has_final: bool,
}

#[derive(Debug, PartialEq, Eq)]
enum ReplyEvent<'a> {
    Pending,
    Delta(&'a str),
    End,
}

impl Reply {
    async fn next_delta(
        &mut self,
        events: &mut EventSubscription,
    ) -> Result<Option<String>, ProviderError> {
        loop {
            let event = events
                .recv()
                .await
                .map_err(|_| ProviderError::TransportLost)?;
            match self.observe(&event.event_type, &event.data)? {
                ReplyEvent::Delta(text) => return Ok(Some(text.to_owned())),
                ReplyEvent::End => return Ok(None),
                ReplyEvent::Pending => {}
            }
        }
    }

    fn observe<'a>(
        &mut self,
        kind: &str,
        data: &'a Value,
    ) -> Result<ReplyEvent<'a>, ProviderError> {
        match kind {
            "assistant.message_delta" => {
                if let Some(text) = data["deltaContent"].as_str().filter(|s| !s.is_empty()) {
                    self.has_delta = true;
                    return Ok(ReplyEvent::Delta(text));
                }
            }
            "assistant.message" => self.has_final = true,
            "session.error" => return Err(runtime_error(data)),
            "session.idle" => {
                if self.has_delta
                    && self.has_final
                    && matches!(data.get("aborted"), None | Some(Value::Bool(false)))
                {
                    return Ok(ReplyEvent::End);
                }
                return Err(ProviderError::IncompleteReply);
            }
            _ => {}
        }
        Ok(ReplyEvent::Pending)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tokio::io::{
        AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader,
    };

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    async fn write_message(
        writer: &mut (impl AsyncWrite + Unpin),
        message: Value,
    ) -> std::io::Result<()> {
        let body = message.to_string();
        writer
            .write_all(format!("Content-Length: {}\r\n\r\n{body}", body.len()).as_bytes())
            .await
    }

    async fn read_request(
        reader: &mut (impl AsyncBufRead + Unpin),
        method: &str,
    ) -> Result<Value, Box<dyn std::error::Error>> {
        tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).await? == 0 {
                        return Err("runtime stream closed before expected request".into());
                    }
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
                if message["method"] == method {
                    return Ok::<_, Box<dyn std::error::Error>>(message);
                }
            }
        })
        .await?
    }

    #[tokio::test]
    async fn both_runtimes_expose_only_clew_tools_without_inference() -> TestResult {
        for transport in [CopilotTransport::InProcess, CopilotTransport::SpawnedStdio] {
            let base = tempfile::tempdir()?;
            let cwd = tempfile::tempdir()?;
            let options = client_options(transport, base.path(), None, None)
                .map_err(|err| format!("{err:?}"))?;
            let client = RequestRuntime(Client::start(options).await?);
            let session = client.0.create_session(session_options(cwd.path())).await?;
            let rpc = session.rpc();
            let tools = rpc.tools();
            tools.initialize_and_validate().await?;
            let metadata = tools
                .get_current_metadata()
                .await?
                .tools
                .ok_or("no tool inventory")?;
            let names: Vec<_> = metadata.iter().map(|tool| tool.name.as_str()).collect();
            assert_eq!(names, [TOOL], "{transport:?}");
        }
        Ok(())
    }

    #[test]
    fn runtime_options_do_not_delegate_to_cli_override() -> TestResult {
        use copilot_sdk::CliProgram;

        let base = tempfile::tempdir()?;
        let override_path = Some(OsStr::new("other-copilot"));
        assert!(matches!(
            client_options(
                CopilotTransport::InProcess,
                base.path(),
                None,
                override_path
            ),
            Err(ProviderError::RuntimeOverride)
        ));
        let options = client_options(
            CopilotTransport::SpawnedStdio,
            base.path(),
            Some("test-token"),
            override_path,
        )
        .map_err(|err| format!("{err:?}"))?;
        assert_eq!(options.github.use_logged_in_user, Some(false));
        assert_eq!(options.github.token.as_deref(), Some("test-token"));
        assert!(options.observability.disable_client_telemetry);
        let Some(RuntimeConnection::SpawnedStdio(process)) = options.runtime else {
            return Err("expected stdio transport".into());
        };
        let CliProgram::Path(program) = process.program else {
            return Err("expected an explicit bundled executable".into());
        };
        assert_eq!(Some(program), copilot_sdk::install_bundled_runtime());
        assert!(
            process
                .env_remove
                .iter()
                .any(|name| name == "COPILOT_CLI_PATH")
        );
        Ok(())
    }

    #[tokio::test]
    async fn production_session_sends_restricted_options_on_wire() -> TestResult {
        let (client_io, runtime_io) = tokio::io::duplex(1 << 20);
        let (client_read, client_write) = tokio::io::split(client_io);
        let (runtime_read, _runtime_write) = tokio::io::split(runtime_io);
        let cwd = tempfile::tempdir()?;
        let client = Client::from_streams(
            ClientMode::Empty,
            client_read,
            client_write,
            cwd.path().into(),
        )?;
        let options = session_options(cwd.path());
        let create = tokio::spawn(async move { client.create_session(options).await });
        let request = read_request(&mut BufReader::new(runtime_read), "session.create").await;
        create.abort();
        let params = &request?["params"];
        assert_eq!(params["hooks"]["enableHostHooks"], json!(false), "{params}");
        assert_eq!(
            params["hooks"]["enableRepositoryHooks"],
            json!(false),
            "{params}"
        );
        assert_eq!(params["enableConfigDiscovery"], json!(false), "{params}");
        assert_eq!(params["skills"]["enabled"], json!(false), "{params}");
        assert_eq!(
            params["state"]["memory"]["enabled"],
            json!(false),
            "{params}"
        );
        assert_eq!(params["agents"]["definitions"], json!([]), "{params}");
        assert_eq!(
            params["agents"]["includedBuiltinAgents"],
            json!([]),
            "{params}"
        );
        assert_eq!(params["workingDirectory"], json!(cwd.path()), "{params}");
        Ok(())
    }

    #[tokio::test]
    async fn eof_drains_queued_deltas_and_distinguishes_complete_replies() -> TestResult {
        for complete in [false, true] {
            let (client_io, runtime_io) = tokio::io::duplex(1 << 20);
            let (read, write) = tokio::io::split(client_io);
            let (runtime_read, mut runtime_write) = tokio::io::split(runtime_io);
            let cwd = tempfile::tempdir()?;
            let client = Client::from_streams(ClientMode::Empty, read, write, cwd.path().into())?;
            let options = session_options(cwd.path());
            let create = tokio::spawn(async move { client.create_session(options).await });
            let mut reader = BufReader::new(runtime_read);
            let request = read_request(&mut reader, "session.create").await?;
            let sid = request["params"]["sessionId"]
                .as_str()
                .unwrap_or("test-session");
            write_message(
                &mut runtime_write,
                json!({
                    "jsonrpc": "2.0", "id": request["id"], "result": {"sessionId": sid}
                }),
            )
            .await?;
            let update = read_request(&mut reader, "session.options.update").await?;
            write_message(
                &mut runtime_write,
                json!({
                    "jsonrpc": "2.0", "id": update["id"], "result": {"success": true}
                }),
            )
            .await?;
            let event = |id, kind, data| {
                json!({
                    "jsonrpc": "2.0", "method": "session.event", "params": {
                        "sessionId": sid, "event": {
                            "id": id, "type": kind, "timestamp": "2026-01-01T00:00:00Z", "data": data
                        }
                    }
                })
            };
            let mut messages = vec![event(
                "delta",
                "assistant.message_delta",
                json!({"deltaContent": "Use "}),
            )];
            if complete {
                messages.push(event(
                    "final",
                    "assistant.message",
                    json!({"content": "Use the units."}),
                ));
                messages.push(event("idle", "session.idle", json!({"aborted": false})));
            }
            let session = tokio::time::timeout(Duration::from_secs(3), create)
                .await
                .map_err(|_| "mock session creation timed out")???;
            let mut events = session.subscribe();
            for message in messages {
                write_message(&mut runtime_write, message).await?;
            }
            runtime_write.shutdown().await?;
            drop(runtime_write);
            let mut reply = Reply::default();
            assert_eq!(
                tokio::time::timeout(Duration::from_secs(3), reply.next_delta(&mut events))
                    .await
                    .map_err(|_| "mock runtime delta timed out")?,
                Ok(Some("Use ".into()))
            );
            assert_eq!(
                tokio::time::timeout(Duration::from_secs(3), reply.next_delta(&mut events))
                    .await
                    .map_err(|_| format!(
                        "mock runtime terminal event timed out (complete={complete})"
                    ))?,
                if complete {
                    Ok(None)
                } else {
                    Err(ProviderError::TransportLost)
                },
            );
        }
        Ok(())
    }

    #[test]
    fn prompt_uses_only_hint_inventory_fields() -> TestResult {
        let mut request = crate::tests::request();
        let payload = |request: &HintRequest| -> Result<Value, Box<dyn std::error::Error>> {
            let prompt = hint_prompt(request).map_err(|error| format!("{error:?}"))?;
            let (_, fields) = prompt.split_once('\n').ok_or("missing prompt payload")?;
            Ok(serde_json::from_str(fields)?)
        };
        assert_eq!(
            payload(&request)?,
            json!({
                "exercise": {"id": "math:rectangle", "markdown": "Find the area."},
                "pack_language": "en",
                "reply_language": "fr",
                "hint_level": "L2",
                "hint_history": [{"markdown": "Consider the units.", "provenance": "authored"}],
                "authored_ladder": ["Consider the units."],
                "authored_solution": "Area = length × width.",
                "learner_message": "Where do I start?"
            })
        );
        request.learner_message = None;
        assert!(payload(&request)?.get("learner_message").is_none());
        Ok(())
    }

    #[test]
    fn idle_requires_real_deltas_and_a_final_message_without_abort() {
        for (delta, final_message, aborted, expected) in [
            ("Use ", true, false, Ok(ReplyEvent::End)),
            ("", true, false, Err(ProviderError::IncompleteReply)),
            ("Use ", false, false, Err(ProviderError::IncompleteReply)),
            ("Use ", true, true, Err(ProviderError::IncompleteReply)),
        ] {
            let mut reply = Reply::default();
            assert_eq!(
                reply.observe("assistant.message_delta", &json!({"deltaContent": delta})),
                Ok(if delta.is_empty() {
                    ReplyEvent::Pending
                } else {
                    ReplyEvent::Delta(delta)
                }),
            );
            if final_message {
                assert_eq!(
                    reply.observe("assistant.message", &json!({})),
                    Ok(ReplyEvent::Pending)
                );
            }
            assert_eq!(
                reply.observe("session.idle", &json!({"aborted": aborted})),
                expected
            );
        }
    }
}
