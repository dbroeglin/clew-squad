# 0015. Web mode is self-hosted and single-user first

- Status: Proposed
- Date: 2026-12-30
- Deciders: Kaveh (awaiting Dominique Broeglin)
- Requirements: NFR-PORT-02, NFR-PRIV-01..04
- Issues: confirmation #18, #15

## Context

The web build must start in M1 and share the core. Hosting it for many users raises authentication, per-user Copilot tokens, isolation and data-protection questions that the desktop app avoids.

## Decision (proposed)

- `apps/server` targets a **single learner per server instance** first: run locally (`localhost`) or on a machine the learner controls; data in `--data-dir`.
- Authentication: GitHub OAuth (device flow or web flow) on first use; token stored server-side in a secret store or encrypted file, never in the browser beyond a session cookie.
- Multi-user hosting (e.g. by a school) is a later decision; evaluate the [managed-copilot-sdk](https://github.com/patniko/managed-copilot-sdk) gateway pattern (per-caller GitHub sign-in and entitlement) then.

## Consequences

- Same data model and privacy posture as desktop; minimal new surface.
- Not yet a shared hosted service for a class.

## Alternatives considered

- **Multi-tenant hosted service now** — larger privacy review, more moving parts, not needed for the pilot.
