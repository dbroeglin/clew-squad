# 0008. Local-first learner model, GitHub sync later

- Status: Accepted
- Date: 2026-12-30
- Deciders: Dominique Broeglin, Kaveh
- Requirements: FR-LEARNER-01..06, NFR-LOCAL-01, NFR-PRIV-02
- Issues: #14, epic #23

## Context

Learner data is personal. We want local-first operation and minimal moving parts, with sync possible later.

## Decision

- The learner model (activity, progress, mastery, plan, consent, overlay) is stored locally only in v1, in the learner space ([architecture §6](../architecture.md#6-data-locations)).
- It references content only by stable IDs.
- Sync, when added, uses a private GitHub repository owned by the learner; the storage format must be git-friendly ([ADR-0012](0012-learner-data-storage-format.md)).
- The learner can export and delete all their data.

## Consequences

- No server-side personal data in v1; simpler privacy story.
- No cross-device continuity or teacher view until sync.
- Leaderboards are impossible until sync exists ([ADR-0010](0010-gamification-model.md)).

## Alternatives considered

- **Cloud backend from day one** — more moving parts and privacy burden.
