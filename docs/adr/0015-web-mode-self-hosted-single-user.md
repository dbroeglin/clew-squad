# 0015. Web mode is self-hosted and single-user first

- Status: Accepted
- Date: 2026-12-30 (accepted with fixes 2026-12-30)
- Deciders: Dominique Broeglin, Kaveh
- Requirements: FR-WEB-01, FR-WEB-02, NFR-PORT-02, NFR-SEC-01
- Issues: #15, epic #28, decision #18 (closed)

## Context

The web build must start in M1 and share the core. Multi-user hosting raises authentication, per-user Copilot tokens, isolation and data-protection questions. A localhost server is still reachable by other local processes and by malicious web pages (DNS rebinding, CSRF).

## Decision

- `apps/server` serves **one learner per instance**, bound to `127.0.0.1` by default; data in `--data-dir`.
- AI uses the same Copilot CLI login as desktop ([ADR-0004](0004-copilot-sdk-ai-provider.md)) of the OS user running the server.
- **Localhost hardening:**
  - Reject requests whose `Host` is not the bound loopback host/port; reject cross-origin `Origin` on all state-changing and streaming routes.
  - A random per-launch session token is printed in the launch URL, exchanged for an `HttpOnly`, `SameSite=Strict` cookie; every API route requires it.
  - The Copilot client **must** run in `ClientMode::Empty` with our tool allowlist only; the server refuses to start otherwise.
- Binding to a non-loopback address requires an explicit flag and a warning; multi-user hosting (e.g. by a school) is a later decision, evaluating the managed-copilot-sdk gateway pattern.

## Consequences

- Same data model and privacy posture as desktop, with a small, defended surface.
- Not a shared hosted service for a class yet.

## Alternatives considered

- **Unauthenticated localhost** — exposed to DNS rebinding and other local processes.
- **Multi-tenant hosted service now** — larger privacy review, not needed for the pilot.
