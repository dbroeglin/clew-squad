# 0001. Record architecture decisions

- Status: Accepted
- Date: 2026-12-30
- Deciders: Dominique Broeglin, Kaveh, Chevreuse

## Context

The product has many cross-cutting decisions (stack, content format, AI, privacy) taken early by a small human + AI team. Decisions must be findable and traceable from issues and PRs.

## Decision

Use lightweight MADR-style ADRs in `docs/adr/`, following [`README.md`](README.md): numbered files, statuses Proposed/Accepted/Superseded, short sections. Kaveh authors content; Chevreuse owns the process and issue/label conventions (`adr` label).

## Consequences

- Every significant decision has a stable link for issues and code review.
- Accepted ADRs are not edited in substance; changes go through a superseding ADR.
- Small overhead per decision.

## Alternatives considered

- **Decisions only in `.squad/decisions.md`** — team-internal log, not a product-facing record.
- **Wiki** — not versioned with code.
