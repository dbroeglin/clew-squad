# 0002. Rust core with Tauri desktop and axum web shells, transport-agnostic UI API

- Status: Accepted
- Date: 2026-12-30
- Deciders: Dominique Broeglin, Kaveh
- Requirements: NFR-PORT-01..04, FR-WEB-01, NFR-LOCAL-02, NFR-SIMPLE-01
- Issues: #2, #3, #30, #31, #15, epic #28
- Streaming over Tauri events superseded by [ADR-0018](0018-desktop-hint-stream-tauri-channels.md)

## Context

The app is desktop first but must also run as a web app, using Rust and TypeScript. The Copilot SDK cannot run in a browser. We want one implementation of domain logic.

## Decision

- Domain logic (content, learner model, features, AI orchestration) lives in Rust crates under `crates/`, exposed through one application service API (`crates/core`) with serde DTOs.
- Desktop: `apps/desktop`, a Tauri shell that maps Tauri commands/events to the core API.
- Web: `apps/server`, a thin axum server that maps HTTP routes/SSE to the same core API and serves the built UI.
- UI: a single TypeScript `CoreApi` interface with a Tauri adapter (`invoke`/events) and an HTTP adapter (`fetch`/SSE). UI code never imports Tauri APIs outside the adapter.
- **TypeScript DTO generation (#3):** `ts-rs` derives the types from the serde DTOs in `clew-core`. A Cargo example writes a checked-in, transport-neutral module and can check it without rewriting. The `typegen` feature keeps the tool out of normal application builds. Specta's generated Tauri wrappers would not carry over to HTTP/SSE; its v2 prerelease and separate exporters add maintenance for a benefit confined to one shell.
- A **shared contract test suite** (TypeScript, written once against `CoreApi`) runs against the mock, Tauri and HTTP adapters, so the shells cannot drift. See the [stream and fixture contract](../architecture.md#8-contract-tests-and-local-server-hardening).

## Consequences

- Same behaviour on desktop and web; shells stay small and testable.
- Two adapters to maintain (kept honest by the shared contract tests); streaming needs two mechanisms (Tauri events, SSE).
- Desktop-only capabilities (keychain, camera, file dialogs) need web equivalents or graceful absence, declared as capabilities in the API.

## Alternatives considered

- **Tauri only, web later** — risks Tauri coupling in UI code.
- **Node/TS backend** — would split logic across languages; Rust is required.
- **WASM core in browser** — cannot host the Copilot runtime; complicates file access.
