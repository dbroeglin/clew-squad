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
    TA["Tauri adapter<br/>invoke()"]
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

The DTOs in `core` are the API contract. TypeScript types are generated from them with `ts-rs` so both adapters stay in sync. Hint streaming uses Tauri events on desktop and SSE on web.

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
      index.md              # chapter front matter (id, title, skills)
      ex-07.md              # exercise
      ex-07.solution.md     # solution (optional, hidden by default)
  assets/
    fig-07.svg
```

Exercise front matter sketch:

```yaml
---
id: ex-series-entieres-07
title: Rayon de convergence
skills: [skill-rayon-convergence, skill-regle-dalembert]
prerequisites: [ex-series-entieres-03]
difficulty: 2          # 1..5
estimated_minutes: 20
license: CC-BY-SA-4.0   # optional, overrides pack license
hints:
  - id: hint-1
    text: "Quelle règle permet de comparer |a_{n+1}/a_n| ?"
  - id: hint-2
    text: "Calcule la limite de $\\left|\\frac{a_{n+1}}{a_n}\\right|$."
---
```

The body is Markdown with `$…$` / `$$…$$` math. The format will be specified in `docs/pack-format.md` (M1 issue).

## 6. Data locations

| Data | Desktop | Web (self-hosted) |
|---|---|---|
| Installed packs | `<app data>/packs/<pack-id>/` (or a user-chosen folder) | server `--data-dir/packs/` |
| Learner space (per-device events, plan, overlay) | `<app data>/learner/<profile>/` | server `--data-dir/learner/<profile>/` |
| App settings | `<app data>/settings.yaml` | server `--data-dir/settings.yaml` |
| Consent records | `<app data>/learner/<profile>/consent.yaml` ([ADR-0012](adr/0012-learner-data-storage-format.md), [ADR-0014](adr/0014-cloud-ai-consent-gate.md)) | server `--data-dir/learner/<profile>/consent.yaml` |
| Copilot credentials (pilot) | managed by the Copilot runtime from the Copilot CLI login (CLI store and SDK `base_directory`); the app never writes them | same, for the OS user running the server |
| App-managed secrets (later: OAuth tokens, BYOK keys) | OS keychain | server-side secret store |
| Web session token | — | per-launch, in memory (ADR-0015) |
| Copilot SDK runtime state | SDK `base_directory` under `<app data>/copilot/` | same under data dir |

`<app data>` is Tauri's per-OS app data directory (e.g. `~/Library/Application Support/<bundle-id>/` on macOS). Learner space layout follows [ADR-0012](adr/0012-learner-data-storage-format.md) (per-device event files) so it can later be a private git repository. One OS user account per student; shared computers are not supported (NFR-DEVICE-01).

## 7. AI integration

- `ai::Provider` trait: `hint(request) -> stream`, `chat(request) -> stream`, later `read_capture(image)`. Requests are feature-level (exercise, hint level, policy), not raw prompts from the UI. BYOK (remote and local models) will implement the same trait later.
- `CopilotProvider` uses `copilot-sdk` **2.0.x preview, pinned to an exact version** ([ADR-0004](adr/0004-copilot-sdk-ai-provider.md)):
  - in-process runtime by default; transport configurable, `SpawnedStdio` fallback (crash isolation, macOS signing);
  - signed-in-user mode reusing the learner's Copilot CLI login (pilot);
  - `ClientMode::Empty`, `available_tools` allowlist of our tools only, skills/memory/custom agents off, empty per-session working directory, client telemetry off; a test asserts no built-in tools are exposed;
  - Linux builds need OpenSSL 3; no static musl.
- Hint flow ([ADR-0017](adr/0017-hint-and-solution-policy.md)): authored hints verbatim first (no AI call, offline), then labelled AI hints on request, capped at L4; only authored solutions are revealed.
- Every AI call passes the consent check and is built from the fields listed in the versioned [AI data inventory](privacy/ai-data-inventory.md); payload tests enforce it ([ADR-0014](adr/0014-cloud-ai-consent-gate.md)).
- Open items tracked in spike #1 (BYOK and in-app sign-in: epic #40): `ClientMode::Empty` behaviour, signed/notarised macOS build, model availability.

## 8. Contract tests and local server hardening

- `CoreApi` is the M1 boundary for listing packs, reading exercises, requesting hints, recording progress and managing consent. Packs list the exercise IDs needed to open their Markdown. Progress writes refer to those same stable IDs (ADR-0013); the learner store owns timestamps and persistence. Consent status reports the current inventory version, and a grant must name the version shown to the learner (ADR-0014).
- A shared [TypeScript contract suite](../ui/tests/core-api-contract.ts), written against `CoreApi`, is used by the mock (#30), Tauri (#31) and HTTP (#15) adapters ([ADR-0002](adr/0002-rust-core-tauri-axum.md)).
- `apps/server` binds to loopback only (network access is deferred until multi-user web mode), checks `Host`/`Origin`, requires a per-launch session token, and refuses to start unless the Copilot client is in `ClientMode::Empty` ([ADR-0015](adr/0015-web-mode-self-hosted-single-user.md)).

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
