# Architecture overview

Status: draft v2.1 (2026-12-30, revised after owner decisions and review). Owner: Kaveh. Requirements: [`requirements.md`](requirements.md) (cross-cutting) and epic issues (`FR-*`). Decisions: [`adr/`](adr/README.md).

## 1. Principles

1. **Features ⟂ content ⟂ learner model.** Feature code (tutoring, planning, gamification) reads content through a typed content API and learner state through a learner API. Neither content nor learner data contains feature logic; the learner model holds IDs, not content ([ADR-0006](adr/0006-separate-features-content-learner-model.md)).
2. **One Rust core, two shells.** All domain logic and AI calls live in Rust crates. Desktop (Tauri) and web (axum) are thin shells over the same core API ([ADR-0002](adr/0002-rust-core-tauri-axum.md)).
3. **One UI, two transports.** The React UI talks to a single TypeScript `CoreApi` interface with a Tauri adapter and an HTTP adapter.
4. **Plain files first.** Markdown + YAML for content and enrichments; git-friendly files for learner data. No database server, no graph store until needed ([ADR-0009](adr/0009-defer-relate-graph-db.md)).
5. **AI only on the Rust side**, behind a provider trait, gated by consent ([ADR-0004](adr/0004-copilot-sdk-ai-provider.md), [ADR-0014](adr/0014-cloud-ai-consent-gate.md)).

## 2. Components

```mermaid
flowchart LR
  subgraph UI["ui/ (React + Primer React)"]
    Shell["Three-pane shell<br/>sidebar · content · tutor"]
    Client["CoreApi (TS interface)"]
    TA["Tauri adapter<br/>invoke() + channels"]
    HA["HTTP adapter<br/>fetch + SSE"]
    Shell --> Client
    Client --> TA
    Client --> HA
  end

  subgraph Desktop["apps/desktop (Tauri)"]
    Cmd["Tauri commands"]
  end
  subgraph Server["apps/server (axum)"]
    Routes["HTTP routes / SSE"]
  end

  TA --> Cmd
  HA --> Routes

  subgraph Core["crates/ (Rust)"]
    API["core: app service API<br/>(use cases, DTOs)"]
    Ids["ids: stable ID types"]
    Content["content: packs, parser,<br/>validator"]
    Learner["learner: events, progress,<br/>mastery, overlay store"]
    Features["features: tutor, planner,<br/>gamification"]
    AI["ai: Provider trait<br/>Copilot SDK impl"]
    API --> Features
    Features --> Content
    Features --> Learner
    Features --> AI
    Content --> Ids
    Learner --> Ids
  end

  Cmd --> API
  Routes --> API

  Packs[("Course packs<br/>Markdown dirs / git repos")]
  LData[("Learner space<br/>events, notes, overlay")]
  Copilot[["Copilot runtime<br/>(in-process, native)"]]
  Content --> Packs
  Learner --> LData
  AI --> Copilot
  Copilot -.-> Cloud(("GitHub Copilot<br/>models"))
```

### Desktop CSP and styling

The desktop webview uses [`csp` in packaged builds and `devCsp` in development](../apps/desktop/tauri.conf.json).

| Directive | Production and development |
|---|---|
| `default-src 'none'` | Denies resource types without an explicit allowlist. |
| `script-src 'self'` | Allows same-origin scripts; no general inline scripts or `eval`. |
| `style-src 'self'` | Allows same-origin stylesheets, not inline styles, injected `<style>` tags or remote stylesheets. |
| `img-src 'self'` | Allows same-origin images only. |
| `font-src 'self'` | Allows bundled fonts, including STIX Two Math; no remote fonts. |
| `base-uri 'none'` | Disallows changing the document base URL with a `<base>` element. |
| `form-action 'none'` | Disallows form submissions. |
| `connect-src ipc: http://ipc.localhost` | Allows Tauri IPC only (#31); `http://ipc.localhost` is its fallback on Windows and Android. Desktop dev adds `'self'` and `ws://127.0.0.1:1420` for same-origin requests and Vite's reload socket. |

Vite normally injects imported CSS as `<style>` tags, which `style-src 'self'`
blocks. The desktop dev-only adapter in [`vite.config.ts`](../ui/vite.config.ts)
keeps CSS module exports and loads the CSS as same-origin stylesheet links
instead. Static builds do not use the adapter: default and desktop-mode
builds of the same revision produce byte-identical assets. Desktop dev also
disables React Fast Refresh because its inline bootstrap script is blocked.
The browser-only `pnpm dev:mock` keeps Fast Refresh.

Use CSS modules or stylesheet imports. Do not add inline `style=` attributes,
CSS-in-JS, or runtime `<style>` injection: the desktop policies do not allow
them. The tutor pane uses a CSS-clipped polite live region instead of Primer's
inline-styled live region.

To check a UI change, run `VITE_CLEW_MOCK=true pnpm tauri dev` from `ui/`,
open the webview developer console, and check for CSP violations while using
the sample exercise.

## 3. Repository layout (proposal)

```text
crates/
  ids/         # stable ID types (PackId, ItemId, global refs, fragments); no other crate deps
  core/        # application service API: use cases + serde DTOs shared by both shells
  content/     # pack manifest, Markdown/front-matter parsing, validator (also a CLI bin)
  learner/     # event log, progress, mastery estimates, enrichment overlay store
  features/    # tutor (hint policy), planner (spaced repetition), gamification rules
  ai/          # Provider trait, CopilotProvider (copilot-sdk), FakeProvider for tests
apps/
  desktop/     # Tauri shell: commands -> core, keychain, OS integration
  server/      # axum shell: routes + SSE -> core, serves built ui/
ui/            # React + Primer React (Vite), CoreApi + adapters, i18n (en, fr)
packs/
  sample-pt/   # sample course pack used by M1 and tests
docs/        # requirements, architecture, ADRs, privacy/ai-data-inventory.md
```

Dependency rule: `ids` depends on no other workspace crate. `content` and `learner` depend on `ids` only: not on each other, nor on `features`, `ai` or `core` ([ADR-0006](adr/0006-separate-features-content-learner-model.md)). `features` depends on `ids`, `content`, `learner`, `ai`. `core` depends on all. Shells depend only on `core`. The graph has no cycles.

The DTOs in `core` are the API contract. TypeScript types are generated from them with `ts-rs` so both adapters stay in sync. Hint streaming uses Tauri channels (per-call IPC events) on desktop ([ADR-0018](adr/0018-desktop-hint-stream-tauri-channels.md)) and SSE on web.

## 4. Stable IDs

Proposed in [ADR-0013](adr/0013-stable-content-ids.md):

- Pack ID: reverse-DNS-like slug declared in the manifest, e.g. `fr.prepa.pt.maths`.
- Item ID: `id` in front matter, short slug unique within the pack, generated once and never changed (e.g. `ex-series-entieres-07`). Renaming a file or title does not change it.
- Global reference: `<pack-id>:<item-id>` (e.g. `fr.prepa.pt.maths:ex-series-entieres-07`).
- Sub-items (parts, hints) use fragments: `…:ex-series-entieres-07#q2`, `…#hint-3`.
- Skills are items too (`skill-…`) so prerequisites and mastery reference IDs, not names.

## 5. Course pack layout (sketch)

```text
my-pack/
  pack.yaml                 # id, title, language, format_version, version, license (SPDX, optional), authors, subjects
  skills/
    skills.yaml             # skill IDs, labels, prerequisite skill IDs
  chapters/
    01-series-entieres/
      index.md              # chapter (front matter: id, skills)
      ex-07.md              # exercise
      ex-07.solution.md     # hint ladder and solution (optional, hidden by default)
  assets/                   # M2 (FR-CONTENT-09), not in format v0
    fig-07.svg
```

This is a sketch; [Course pack format v0](content/pack-format.md) is authoritative.

Exercise sketch (front matter holds only the ID, relations and metadata; the title, parts, hints and solution are Markdown):

```markdown
---
id: ex-series-entieres-07
skills: [skill-rayon-convergence, skill-regle-dalembert]
prerequisites: [ex-series-entieres-03]
difficulty: 2
minutes: 20
---
# Rayon de convergence

## Question 1 <!-- id=q1 -->
…
```

The solution file holds the hint ladder (`### Indice 1 <!-- id=hint-1 level=L1 -->`) and the authored solution, and links back with `exercise: ex-series-entieres-07`. The body is GitHub Markdown with `$…$` / `$$…$$` math. See [Course pack format v0](content/pack-format.md) for the format.

## 6. Data locations

| Data | Desktop | Web (self-hosted) |
|---|---|---|
| Bundled sample pack (read-only) | app resource `packs/sample-pt/` | `--packs-dir` (default `packs/` in the checkout) |
| Installed packs | `<app data>/packs/<pack-id>/` (or a user-chosen folder) | server `--data-dir/packs/` |
| Device ID (machine-local, never synced) | `<app data>/device-id` | server `--data-dir/device-id` |
| Learner space (per-device events, plan, overlay) | `<app data>/learner/<profile>/` | server `--data-dir/learner/<profile>/` |
| App settings | `<app data>/settings.yaml` | server `--data-dir/settings.yaml` |
| Consent records | `<app data>/learner/<profile>/consent.yaml` ([ADR-0012](adr/0012-learner-data-storage-format.md), [ADR-0014](adr/0014-cloud-ai-consent-gate.md)) | server `--data-dir/learner/<profile>/consent.yaml` |
| Copilot credentials (pilot) | in-app sign-in token in the OS keychain, passed to the runtime explicitly; whether the runtime writes credential files under its app-owned `base_directory` is **UNVERIFIED** (#1) | same, for the OS user running the server |
| App-managed secrets (later: OAuth tokens, BYOK keys) | OS keychain | server-side secret store |
| Web session token | — | per-launch, in memory (ADR-0015) |
| Copilot SDK runtime state | SDK `base_directory` under `<app data>/copilot/` | same under data dir |

`<app data>` is Tauri's per-OS app data directory (e.g. `~/Library/Application Support/<bundle-id>/` on macOS). Learner space layout follows [ADR-0012](adr/0012-learner-data-storage-format.md) (per-device event files) so it can later be a private git repository. One OS user account per student; shared computers are not supported (NFR-DEVICE-01).

M1 composition (#71): both shells run `clew_core::local::LocalCore`, which composes the pack loader, the progress event log, the consent gate and the hint service.

- **Data folder:** `<app data>` can be overridden with the `CLEW_DATA_DIR` environment variable, for example for a clean first-run demo. `--data-dir` is optional and defaults to `io.github.dbroeglin.clew/server/` in the OS per-user data folder. The desktop and the server never share a device log.
- **Profile:** one process serves one learner profile, `default` (NFR-DEVICE-01, ADR-0015). Every browser tab of a server shares its consent and hint-ladder state.
- **Device ID:** a ULID created on first launch. It is kept outside the learner space so syncing the learner space (FR-LEARNER-05) never copies it to another device.
- **Packs:** packs are loaded at startup from each subfolder of the pack folders, bundled or `--packs-dir` first. A pack that fails to load, or repeats an earlier pack ID, is reported on stderr and skipped; `list_packs` returns `packLoadFailed` only if every pack found failed (NFR-ERR-01).
- **Hints and progress:** the authored ladder position is kept in memory, so a restart begins the ladder again at L1. The UI records `opened`, `hintShown` and `completed` events, and the core derives `completed` from the event log.
- **Simulated AI:** M1 constructs `FakeProvider` only. `CLEW_FAKE_AI` selects its scenario at startup: `complete` (default), `network-loss`, `partial`, `quota` or `slow`. AI requests go through the consent gate, which builds the inventory payload; withdrawing consent cancels a running request (ADR-0014).

## 7. AI integration

- `ai::Provider` trait: `hint(request) -> stream`, `chat(request) -> stream`, later `read_capture(image)`. Requests are feature-level (exercise, hint level, policy), not raw prompts from the UI. BYOK (remote and local models) will implement the same trait later.
- `CopilotProvider` will use `copilot-sdk` **2.0.x preview, pinned to an exact version** ([ADR-0004](adr/0004-copilot-sdk-ai-provider.md); [spike](../spikes/copilot-sdk/) pin: `2.0.17-preview.18`):
  - in-process runtime by default; transport configurable, `SpawnedStdio` fallback (crash isolation, macOS signing);
  - M1: no live AI (`FakeProvider`, authored hints only); pilot: in-app GitHub device sign-in, token in the OS keychain passed to the SDK (FR-TUTOR-08); the Copilot CLI login is not reused because Empty mode disables keychain access;
  - `ClientMode::Empty`, `available_tools` allowlist of our tools only, skills/memory/custom agents off, user/plugin/repository hooks off, app-owned `base_directory` and empty per-session working directory, client telemetry off; tests assert no built-in tools are exposed, hook sources are disabled in the session request, and a user hook does not run;
  - Linux builds need OpenSSL 3; no static musl.
- Hint flow ([ADR-0017](adr/0017-hint-and-solution-policy.md)): authored hints verbatim first (no AI call, offline), then labelled AI hints on request, capped at L4; only authored solutions are revealed.
- Every AI call passes the consent check and is built from the fields listed in the versioned [AI data inventory](privacy/ai-data-inventory.md); payload tests enforce it ([ADR-0014](adr/0014-cloud-ai-consent-gate.md)).
- Spike #1 packaging exit criteria remain **UNVERIFIED**: signed and notarised macOS desktop build (deferred pending Apple Developer ID), and Windows and Linux builds that run a hint. GitHub documents Auto-only selection for Copilot Free and Student; actual SDK access, model catalogues and limits are **UNVERIFIED**. Inference with an in-app sign-in token is **UNVERIFIED** until that sign-in exists. In-app sign-in is #9 and BYOK is tracked in epic #40.

### Exercise Markdown

The shared renderer parses GitHub Flavored Markdown, drops raw HTML (including
pack annotations), and renders only closed math delimiters with KaTeX. It uses
visible MathML rather than KaTeX's HTML layout so the same structure is available
to the browser and assistive technology (FR-CONTENT-02, FR-TUTOR-11, NFR-A11Y-02).
STIX Two Math is bundled locally under the [desktop CSP](#desktop-csp-and-styling).

## 8. Contract tests and local server hardening

- `CoreApi` is the M1 boundary for listing packs, reading exercises, requesting hints, recording progress and managing consent. Packs list the exercise IDs needed to open their Markdown. Progress writes refer to those same stable IDs (ADR-0013); the learner store owns timestamps and persistence. Consent status reports the current inventory version, and a grant must name the version shown to the learner (ADR-0014).
- A shared [TypeScript contract suite](../ui/tests/core-api-contract.ts), written against `CoreApi`, is used by the mock (#30), Tauri (#31) and HTTP (#15) adapters ([ADR-0002](adr/0002-rust-core-tauri-axum.md)).
- Startup selects the Tauri adapter inside the native webview and otherwise uses the same-origin HTTP adapter. Web authentication stays in the server-issued `HttpOnly` cookie; the UI does not read or store the token. Both adapters load packs and share the Cloud AI consent UI. The dev-only mock remains an explicit override.
- Run `pnpm dev:mock` from `ui/` to preview the sample pack in a plain browser without a backend. Mock progress and consent are in-memory and reset on reload; mock AI hints are scripted and never call a service. ESLint restricts `@tauri-apps/*` imports to `ui/src/api/tauri/`.
- The default UI offers authored hints only. Set `VITE_CLEW_SIMULATED_AI=true` when building or starting Vite to expose the **Simulated AI hint** action after the authored ladder ends. This flag is for the FakeProvider demo, not live AI. In mock mode, grant simulated consent in **Cloud AI settings** to stream a reply. The `tutor` query parameter selects `quota`, `network-loss`, `not-signed-in`, or `pack-load-failed`; leave consent off to exercise the no-consent path. A retry in the mock network-loss scenario completes while keeping the interrupted reply on screen.
- `apps/server` binds to loopback only (network access is deferred until multi-user web mode), checks `Host`/`Origin`, requires a per-launch session token, and refuses to start unless the Copilot client is in `ClientMode::Empty` ([ADR-0015](adr/0015-web-mode-self-hosted-single-user.md)).
- HTTP mapping (#15): unary operations are JSON under `/api` (`GET /packs`, `GET /exercises/{id}`, `POST /progress`, `GET`/`POST`/`DELETE /consent`); failures return an `ApiError` body. `POST /api/hints` answers with SSE: each frame is `event: hint` with one JSON `HintEvent`, and the server closes the stream after the terminal event. The adapter maps a stream that closes without a terminal frame, or any other transport failure, to `transportFailed`, keeping the chunks already received. Aborting closes the connection, and the server drops the core stream. Every route checks `Host` is exactly `127.0.0.1:<port>`, and checks that `Origin`, if present, matches it. `Origin` is required on `POST` and `DELETE`. Wrong values get 403. `GET /?token=…` sets an `HttpOnly`, `SameSite=Strict` per-port cookie and redirects to `/`. Every other route requires that cookie, or gets 401.
- Tauri mapping (#31): each `CoreApi` operation is an app command (`list_packs`, `get_exercise`, `record_progress`, `consent_status`, `give_consent`, `withdraw_consent`) that resolves with the DTO or rejects with an `ApiError`. `next_hint(request, onEvent)` streams on a [Tauri channel](https://v2.tauri.app/develop/calling-frontend/#channels) created for that call, so events reach only the calling webview and the UI needs no event permissions. The command sends exactly one terminal event and resolves with the number of events sent, because the reply and the channel messages are separate IPC messages. The adapter maps a reply that arrives without a terminal event, a failed command, or a malformed event to `transportFailed`, keeping the chunks already received. Aborting or closing the iterator calls `cancel_hint(stream)` with the channel ID, and the shell drops the core stream; a page load cancels that webview's streams. The app declares its commands in an ACL manifest (`apps/desktop/build.rs`), so Tauri rejects any command not granted in `apps/desktop/capabilities/`. The only grant is these commands, to the bundled UI in the `main` window, with no core or plugin permissions. The CSP's only `connect-src` is Tauri's IPC protocol.

### Hint stream contract

`nextHint(request, signal?)` takes explicit `authored` or `ai` intent. Authored requests never switch to AI; an exhausted ladder returns `noAuthoredHint`. AI requests before the authored ladder is exhausted return `invalidRequest`; AI requests without current consent return `consentRequired`. A `null` reply language uses the pack language; authored Markdown is always verbatim. M1 can exercise both modes with authored content and FakeProvider; this API does not send an AI payload.

- A stream yields non-empty Markdown deltas in order. All `chunk` events of one hint carry the same `level` and `provenance`. Concatenate deltas as-is, with no separator.
- Exactly one terminal event follows, then iteration finishes: `end` (success, at least one chunk), `error` (typed `ApiError`, including preflight failures that yield no chunks), or `cancelled`. No event follows a terminal event. Unary operations reject with the same `ApiError` shape.
- Keep any partial Markdown on error or cancellation; neither is a successful completion. A disconnect or EOF without a terminal event becomes `error` with `transportFailed`, not `end`.
- The optional `AbortSignal` cancels the underlying request. A pre-aborted signal yields only `cancelled` and does not start a request. Aborting before a terminal event stops further chunks and yields `cancelled`; abort after a terminal event is a no-op. Closing the iterator early also stops the producer without requiring another event. In Rust, the shell stops a request by dropping its stream.

### Registering the adapter suite

Each adapter calls `coreApiContract(createFixture)` and registers each returned named async function with its test runner and a per-case timeout. The suite does not assume Node, a browser or a Tauri runtime. Each fixture starts with a fresh pack and no consent or progress, seeds `contractData`, and cleans up its own resources. Give the fixture exercises titles; seed the two authored hints at L1 and L2, and the scripted AI hint at L1. The `normal` fixture emits the scripted AI chunks in order. In `providerError`, its producer fails with `networkUnavailable` after the first chunk; in `disconnected`, its transport ends after that chunk without a terminal frame. In `stalled`, its producer yields the first chunk then waits for cancellation, which the fixture observes through `waitForHintCancellation`. Count outgoing hint requests in `hintRequestsStarted` so the suite can detect a dispatch even if the adapter discards its reply. Only scripted providers belong in these tests.

## 9. Layout extensibility

The UI shell declares panes in one layout config (`left`, `center`, `right`, each a registered view). Views do not assume their position, so panes can later be resized, collapsed, swapped or made user-configurable ([ADR-0003](adr/0003-react-primer-three-pane-ui.md)).
