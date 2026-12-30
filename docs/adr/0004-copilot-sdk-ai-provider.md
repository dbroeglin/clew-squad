# 0004. Copilot SDK v2 on the Rust side behind a provider abstraction

- Status: Accepted (runtime details pending spike)
- Date: 2026-12-30
- Deciders: Dominique Broeglin, Kaveh, Sucrose
- Requirements: FR-TUTOR-06..08, NFR-LOCAL-02, NFR-PRIV-04..05
- Issues: spike #1, #9, #10, epic #24

## Context

We want the Microsoft Copilot SDK v2 for AI (text, images, decisions), starting with GitHub Copilot inference only, while keeping moving parts minimal and BYOK possible later. AI cannot run in the browser.

Verified from the [SDK README](https://github.com/microsoft/copilot-sdk) and [Rust README](https://github.com/microsoft/copilot-sdk/tree/main/rust) on 2026-12-30:

- Rust crate `copilot-sdk` (`cargo add copilot-sdk`), Rust ≥ 1.94.
- Default feature `bundled-in-process`: the native Copilot runtime is bundled and loaded **in process** through a C ABI, JSON-RPC in memory. No separate Copilot CLI install and no Node.js. No crash isolation or sandbox.
- Alternatives: spawned child process (`RuntimeConnection::SpawnedStdio`/`SpawnedTcp`) or an external `copilot-runtime --server` over TCP.
- Linux runtime builds need OpenSSL 3 development files; static-CRT musl cannot `dlopen`.
- Auth: signed-in user (stored `copilot` CLI OAuth credentials), OAuth GitHub App user tokens, `COPILOT_GITHUB_TOKEN`/`GH_TOKEN`/`GITHUB_TOKEN`, or BYOK (OpenAI, Microsoft Foundry, Anthropic…). A Copilot subscription is required unless BYOK.
- Message attachments (images) are supported. Client telemetry can be disabled.
- [managed-copilot-sdk](https://github.com/patniko/managed-copilot-sdk) runs stock SDK agents behind a gateway (Aspire locally, Azure) where callers sign in with GitHub and use their own entitlement; it is TypeScript/Node-based.

**Unverified (spike required):** a non-coding client mode or reliable tool lock-down (examples use `ClientMode::CodingAgent`); packaging, signing and notarising the native runtime in Tauri bundles; redistribution terms; per-user isolation when one server serves several learners; model availability for Copilot Free/Education.

## Decision

- All AI runs in Rust (`crates/ai`). The UI calls feature-level operations (`next_hint`, `ask_tutor`), never models or prompts directly.
- `ai::Provider` trait with `CopilotProvider` (copilot-sdk, in-process runtime by default) and `FakeProvider` for tests. BYOK is a later provider configuration.
- Each learner signs in with their own GitHub account and Copilot entitlement (students via GitHub Education). Tokens are kept in the OS keychain.
- Tutor sessions disable all file, shell and network tools; the tutor gets only the tools we define.
- Hosting with managed-copilot-sdk is a reference for a future multi-user web deployment, not a v1 dependency.

## Consequences

- No extra process or install on desktop; one dependency carries the runtime.
- In-process runtime: a runtime crash takes down the app. Fallback: switch to `SpawnedStdio` if the spike shows instability.
- Usage counts against each learner's Copilot allowance.
- Provider trait keeps BYOK and local models possible.

## Alternatives considered

- **Call model APIs directly (OpenAI/Azure)** — needs keys per student, more code; SDK already supports BYOK.
- **Node.js SDK sidecar** — extra runtime and process.
- **Local models only** — heavier install, weaker quality for French maths/physics now.
