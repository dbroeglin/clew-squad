# 0004. Copilot SDK v2 on the Rust side behind a provider abstraction

- Status: Accepted (sign-in revised after spike #1; packaging items still unverified)
- Date: 2026-12-30 (revised 2026-12-30 after owner decisions, fact check and spike #1 sign-in decision)
- Deciders: Dominique Broeglin, Kaveh, Sucrose
- Requirements: FR-TUTOR-06, FR-TUTOR-08 (FR-TUTOR-07 Withdrawn, replaced by FR-TUTOR-08), NFR-LOCAL-02, NFR-PRIV-04..05, NFR-SEC-01
- Issues: spike #1, #9, #10, epic #24, BYOK epic #40

## Context

We use the Microsoft Copilot SDK v2 for AI, starting with GitHub Copilot inference only, with minimal moving parts and BYOK later. AI cannot run in the browser.

Verified from the [SDK README](https://github.com/microsoft/copilot-sdk), [Rust README](https://github.com/microsoft/copilot-sdk/tree/main/rust) and fact check (2026-12-30):

- Rust crate `copilot-sdk`, **2.0.x preview**; Rust ≥ 1.94.
- Default feature `bundled-in-process`: the native Copilot runtime is bundled and loaded **in process** (C ABI, JSON-RPC in memory). No separate runtime process, no Node.js. No crash isolation: a runtime panic or abort kills the app. Alternatives: `RuntimeConnection::SpawnedStdio`/`SpawnedTcp`, or an external `copilot-runtime --server`.
- Linux runtime builds need OpenSSL 3 (dev files at build time); static-CRT musl cannot `dlopen`, so no static musl builds.
- Auth: signed-in user (credentials from the `copilot` CLI login), OAuth GitHub App user tokens, `COPILOT_GITHUB_TOKEN`/`GH_TOKEN`/`GITHUB_TOKEN`, or BYOK. A Copilot subscription is required unless BYOK. In signed-in-user mode the runtime manages and may store credentials under its `base_directory`; the app does not control that storage.
- Spike #1 (pinned `2.0.17-preview.18`): `ClientMode::Empty` disables the OS keychain for both in-process and `SpawnedStdio` runtimes (`COPILOT_DISABLE_KEYTAR=1`, crate `src/lib.rs:1500-1501`, `3430-3433`) and requires an app-owned `base_directory` or session filesystem, so it never reads `~/.copilot` (`src/lib.rs:2277-2288`). A standard `copilot login`, which stores its token in the OS keychain, therefore cannot be reused in Empty mode.
- Redistribution: the SDK is MIT; the bundled runtime may be redistributed under the GitHub Copilot CLI License if unmodified and the licence file is shipped.
- Image attachments supported; client telemetry can be disabled.
- macOS: loading the bundled native library in a hardened-runtime, notarised app may conflict with library validation — **unverified**.
- [managed-copilot-sdk](https://github.com/patniko/managed-copilot-sdk) runs stock SDK agents behind a gateway with per-caller GitHub sign-in (Node-based); reference only.

## Decision

- All AI runs in Rust (`crates/ai`). The UI calls feature-level operations (`next_hint`, `ask_tutor`), never models or prompts.
- `ai::Provider` trait with `CopilotProvider` and `FakeProvider` (tests). BYOK with remote **and** local models is a planned Later epic and must fit the same trait.
- **Pin an exact `copilot-sdk` version** (`=2.0.x`), upgrade deliberately, and track breaking changes in the changelog of each upgrade PR.
- **Sign-in (revised 2026-12-30, Dominique, after spike #1):**
  - **M1:** no live AI. Tests and the walking skeleton use `FakeProvider`; learners see authored hints only.
  - **Pilot target:** in-app GitHub device-flow sign-in (FR-TUTOR-08, #9, epic #40). Clew stores the token in the OS keychain and passes it explicitly to the SDK; `ClientMode::Empty` stays. Dominique registers the GitHub OAuth app or GitHub App when this is built. Whether Copilot Free and Student accounts can run SDK inference with such a token is **UNVERIFIED** until a live test.
  - Rejected: reusing the Copilot CLI login (incompatible with Empty mode), `ClientMode::CodingAgent` (host-access tools), opt-in plaintext credential files, and reusing a `gh` login (over-broad token).
- **Lock the agent down:** use `ClientMode::Empty`; set `available_tools` to an allowlist of our own tools only; disable skills, memory and custom agents; disable user, plugin and repository hooks (`enable_host_hooks = false`, `enable_repository_hooks = false`); give the runtime an app-owned `base_directory` and each session an empty, app-owned working directory; disable client telemetry. Tests assert that no built-in tool is exposed to a tutor session, that the session request disables host and repository hooks, and that a user hook does not run.
- **Transport is configurable:** in-process by default; `SpawnedStdio` as a fallback selectable by configuration (for crash isolation or if macOS signing blocks in-process loading).
- Ship the runtime unmodified with its licence file. Linux builds link OpenSSL 3; no static musl.
- Spike #1 exit criterion: a **signed and notarised macOS build** plus Windows and Linux builds that run a tutor session (a live run needs the pilot sign-in token).

## Spike #1: packaging and plan findings

- The [standalone Rust spike](../../spikes/copilot-sdk/) pins
  `copilot-sdk = "=2.0.17-preview.18"` and commits its lockfile. Its crate
  manifests pin runtime `1.0.130-18` for both transports. Watch the
  [upstream release notes](https://github.com/microsoft/copilot-sdk/releases)
  and record breaking changes and rerun the spike in each upgrade PR.
- `base_directory` controls runtime state and is passed as `COPILOT_HOME`
  for the stdio child. According to the
  [CLI authentication docs](https://docs.github.com/en/copilot/how-tos/copilot-cli/set-up-copilot-cli/authenticate-copilot-cli),
  CLI OAuth defaults to OS keychain service `copilot-cli`; the optional
  plaintext fallback is `config.json` under the CLI state directory. Empty
  mode disables the keychain and uses an app-owned state directory (see
  Context), so neither store is reused. User hooks are read from
  `$COPILOT_HOME/hooks/*.json`. Per the SDK, Empty mode turns off repository
  hooks but not user or plugin hooks (`enable_host_hooks` defaults to `true`),
  so Clew sets `enable_host_hooks = false`; see the observed hook behaviour below.
  Managed-policy hooks (for example `/etc/github-copilot/policy.d/`) cannot be
  disabled by the app.
- Whether the runtime writes credential files under the app-owned
  `base_directory` when given an explicit token is **UNVERIFIED** (the SDK
  notes Empty mode "falls back to file-based credentials scoped to
  COPILOT_HOME", crate `src/lib.rs:3430-3431`). Check its contents after the
  first live token run.
- Verified on macOS x86_64 (both transports, no inference): the model-facing
  tool inventory is exactly the allowlisted app tool; allowlisting `bash` as
  well exposes it and fails the test; Empty mode refuses a session with no
  `available_tools`. Without an explicit token the runtime reports
  "not authenticated" before any inference. Streaming completion requires
  nonempty deltas, a final `assistant.message` and a non-aborted
  `session.idle` (unit-tested). **UNVERIFIED:** a live streamed hint, which
  needs a sign-in token.
- Hooks: with Clew's session options (Empty mode, config discovery off), a
  user `sessionStart` hook in `$COPILOT_HOME/hooks/` or `settings.json` did not
  run on either transport, even with `enable_host_hooks = true`; the same hook
  in an explicit hook directory did run. The flag's separate effect could not
  be observed, so a test checks it on the wire instead: the captured
  `session.create` request carries `hooks.enableHostHooks: false` (the test
  fails if the flag is flipped).
  Plugin hooks are **UNVERIFIED** (none installed). Enabling config discovery
  in Empty mode fails session creation (`extensions.sdkPath is required`).
- Linux runtime builds require system OpenSSL 3 development files; the
  in-process loader does not support static-CRT musl. This is upstream
  documentation, not a Linux build result.
- The spike does not redistribute binaries. For shipping, include the
  [GitHub Copilot CLI License](https://github.com/github/copilot-cli/blob/main/LICENSE.md)
  and retain notices with the unmodified runtime, as part of the independently
  licensed Clew app, not as a standalone runtime. Retain the MIT notice for
  the SDK. Bundle contents and the effect of macOS signing on the native
  runtime are **UNVERIFIED**.
- **UNVERIFIED:** signed and notarised macOS desktop build (deferred pending
  Apple Developer ID; hardened runtime and library validation not tested),
  and Windows and Linux builds that run a hint. These remain exit criteria.
- [GitHub's plan documentation](https://docs.github.com/en/copilot/get-started/plans)
  lists Auto model selection only for Copilot Free and Copilot Student
  (verified students), each with an AI credit allowance. SDK inference
  eligibility, actual model catalogues and limits for those plans are
  **UNVERIFIED**; the public plan table does not prove SDK access.

## Consequences

- No Copilot CLI install is needed. Live AI waits for in-app sign-in (FR-TUTOR-08); M1 runs on authored hints and `FakeProvider`.
- The Pilot adapter in `clew-ai` is built only with its `copilot` Cargo
  feature. No app entry point enables it in M1. Its caller supplies the
  token, private state directory and transport, and remains responsible for
  the consent gate (#13) and hint policy (#11).
- Both transports use the pinned bundle. The in-process adapter refuses
  `COPILOT_CLI_PATH`; the stdio adapter ignores it.
- Run `cargo test -p clew-ai --features copilot` to exercise the runtime
  tool allowlist on both transports without issuing an inference request.
- Preview SDK: expect breaking changes; the provider trait contains them.
- In-process crash risk mitigated by the configurable transport.
- Usage counts against each learner's Copilot allowance.

## Alternatives considered

- **Reuse the Copilot CLI login** — the original pilot choice; incompatible with `ClientMode::Empty` (spike #1).
- **`ClientMode::CodingAgent`** — keeps keychain access but exposes cross-session tools with host access; rejected.
- **Opt-in plaintext credential file or `gh` login reuse** — weaker token protection or over-broad scopes; rejected.
- **Own OAuth GitHub App now** — chosen as the pilot target, not built in M1.
- **Call model APIs directly** — needs per-student keys; SDK supports BYOK anyway.
- **Node.js SDK sidecar** — extra runtime and process.
- **Local models only** — heavier install, weaker quality now; planned as BYOK option later.
