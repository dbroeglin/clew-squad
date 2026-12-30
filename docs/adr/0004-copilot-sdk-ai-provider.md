# 0004. Copilot SDK v2 on the Rust side behind a provider abstraction

- Status: Accepted (packaging details pending spike #1)
- Date: 2026-12-30 (revised 2026-12-30 after owner decisions and fact check)
- Deciders: Dominique Broeglin, Kaveh, Sucrose
- Requirements: FR-TUTOR-06..08, NFR-LOCAL-02, NFR-PRIV-04..05, NFR-SEC-01
- Issues: spike #1, #9, #10, epic #24, BYOK epic #40

## Context

We use the Microsoft Copilot SDK v2 for AI, starting with GitHub Copilot inference only, with minimal moving parts and BYOK later. AI cannot run in the browser.

Verified from the [SDK README](https://github.com/microsoft/copilot-sdk), [Rust README](https://github.com/microsoft/copilot-sdk/tree/main/rust) and fact check (2026-12-30):

- Rust crate `copilot-sdk`, **2.0.x preview**; Rust ≥ 1.94.
- Default feature `bundled-in-process`: the native Copilot runtime is bundled and loaded **in process** (C ABI, JSON-RPC in memory). No separate runtime process, no Node.js. No crash isolation: a runtime panic or abort kills the app. Alternatives: `RuntimeConnection::SpawnedStdio`/`SpawnedTcp`, or an external `copilot-runtime --server`.
- Linux runtime builds need OpenSSL 3 (dev files at build time); static-CRT musl cannot `dlopen`, so no static musl builds.
- Auth: signed-in user (credentials from the `copilot` CLI login), OAuth GitHub App user tokens, `COPILOT_GITHUB_TOKEN`/`GH_TOKEN`/`GITHUB_TOKEN`, or BYOK. A Copilot subscription is required unless BYOK. In signed-in-user mode the runtime manages and may store credentials under its `base_directory`; the app does not control that storage.
- Redistribution: the SDK is MIT; the bundled runtime may be redistributed under the GitHub Copilot CLI License if unmodified and the licence file is shipped.
- Image attachments supported; client telemetry can be disabled.
- macOS: loading the bundled native library in a hardened-runtime, notarised app may conflict with library validation — **unverified**.
- [managed-copilot-sdk](https://github.com/patniko/managed-copilot-sdk) runs stock SDK agents behind a gateway with per-caller GitHub sign-in (Node-based); reference only.

## Decision

- All AI runs in Rust (`crates/ai`). The UI calls feature-level operations (`next_hint`, `ask_tutor`), never models or prompts.
- `ai::Provider` trait with `CopilotProvider` and `FakeProvider` (tests). BYOK with remote **and** local models is a planned Later epic and must fit the same trait.
- **Pin an exact `copilot-sdk` version** (`=2.0.x`), upgrade deliberately, and track breaking changes in the changelog of each upgrade PR.
- **Sign-in (pilot): reuse the existing Copilot CLI login** (signed-in-user mode). The learner must have the Copilot CLI installed and logged in once; the app detects and explains a missing login or entitlement. In-app OAuth and BYOK come later.
- **Lock the agent down:** use `ClientMode::Empty`; set `available_tools` to an allowlist of our own tools only; disable skills, memory and custom agents; give each session an empty, app-owned working directory; disable client telemetry. A test asserts no built-in tool is exposed to a tutor session.
- **Transport is configurable:** in-process by default; `SpawnedStdio` as a fallback selectable by configuration (for crash isolation or if macOS signing blocks in-process loading).
- Ship the runtime unmodified with its licence file. Linux builds link OpenSSL 3; no static musl.
- Spike #1 exit criterion: a **signed and notarised macOS build** plus Windows and Linux builds that run a tutor session.

## Consequences

- No extra install besides the Copilot CLI login for the pilot (stated in NFR-LOCAL-02 and onboarding).
- Preview SDK: expect breaking changes; the provider trait contains them.
- In-process crash risk mitigated by the configurable transport.
- Usage counts against each learner's Copilot allowance.

## Alternatives considered

- **Own OAuth GitHub App now** — more setup; deferred.
- **Call model APIs directly** — needs per-student keys; SDK supports BYOK anyway.
- **Node.js SDK sidecar** — extra runtime and process.
- **Local models only** — heavier install, weaker quality now; planned as BYOK option later.
