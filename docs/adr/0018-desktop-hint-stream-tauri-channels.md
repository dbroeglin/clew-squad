# 0018. Stream desktop hints over per-call Tauri channels

- Status: Accepted
- Date: 2026-12-31
- Deciders: Dominique Broeglin, Chiori
- Requirements: NFR-PORT-03
- Issues: #31, PR #60

## Context

[ADR-0002](0002-rust-core-tauri-axum.md) maps the desktop shell to the core API with Tauri commands and events, and gives the Tauri adapter `invoke`/events for streaming. Implementing the hint stream (#31) showed that Tauri v2 app-wide events (`emit`/`listen`) fit it poorly:

- They are broadcast by name, so every listener in every webview receives them, and the stream must be filtered by a request ID.
- The UI needs `core:event` permissions to listen, which widens what the webview may do.
- Event delivery is not tied to the command that started the stream, so detecting a stream truncated before its terminal event is harder.

Tauri v2 [channels](https://v2.tauri.app/develop/calling-frontend/#channels) are created by the caller and passed to one command. They deliver ordered messages to that webview only, and need no event permissions.

## Decision

This supersedes ADR-0002's use of Tauri events for streaming. The rest of ADR-0002 stands.

- `next_hint(request, onEvent)` streams the `HintEvent`s of one hint on a Tauri channel created for that call. It sends exactly one terminal event (`end`, `error` or `cancelled`) and resolves with the number of events sent, so the adapter can detect a truncated stream and map it to `transportFailed`, keeping the chunks already received.
- `cancel_hint(stream)` cancels a running stream by its channel ID. The adapter calls it when the `AbortSignal` fires or the iterator is closed. Streams are keyed by the calling webview, so a page can cancel only its own streams, and a page load cancels that webview's streams.
- The desktop shell uses no app-wide events for the core API. Its capability grants only the app commands, with no `core:event` or plugin permissions.

## Consequences

- Hint events reach only the webview that asked for them; the UI has no event permissions.
- The Tauri and HTTP adapters keep the same `CoreApi` stream contract; streaming still needs two mechanisms (Tauri channels, SSE).
- The reply and channel messages are separate IPC messages, so the event count in the reply is part of the shell's contract with the adapter.
- A future push notification not tied to a request (for example a file watcher) would need its own decision.

## Alternatives considered

- **App-wide events with a request ID** (ADR-0002 as written) — broadcast to all webviews, needs event permissions, and is not tied to the command reply.
- **Polling a command for the next chunks** — more round trips and latency, and its own cancellation and cleanup logic.
