//! AI isolation check (ADR-0015): a Copilot client on the server must run in
//! `ClientMode::Empty` with Clew's tool allowlist, or the server refuses to
//! start. M1 uses the scripted FakeProvider only and has no Copilot client.

/// How the AI backend wired into the server is isolated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiBackend {
    /// Scripted FakeProvider: no AI traffic.
    Fake,
    /// Copilot SDK client in `ClientMode::Empty` with Clew's tool allowlist,
    /// as `clew_ai::CopilotProvider` builds it.
    CopilotEmptyMode,
    /// Any other Copilot client mode (CLI config, user tools or MCP servers).
    CopilotOtherMode,
}

/// The backend this build wires. Live AI is pilot scope (sign-in, #9).
pub const CONFIGURED: AiBackend = AiBackend::Fake;

pub fn ensure_isolated(backend: AiBackend) -> Result<(), String> {
    match backend {
        AiBackend::Fake | AiBackend::CopilotEmptyMode => Ok(()),
        AiBackend::CopilotOtherMode => Err(
            "refusing to start: the Copilot client must run in ClientMode::Empty (ADR-0015)".into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_copilot_outside_empty_mode() {
        assert!(ensure_isolated(AiBackend::CopilotOtherMode).is_err());
        assert!(ensure_isolated(AiBackend::CopilotEmptyMode).is_ok());
        assert_eq!(CONFIGURED, AiBackend::Fake);
        assert!(ensure_isolated(CONFIGURED).is_ok());
    }
}
