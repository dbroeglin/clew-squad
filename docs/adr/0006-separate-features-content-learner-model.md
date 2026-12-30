# 0006. Separate features, content and learner model

- Status: Accepted
- Date: 2026-12-30
- Deciders: Dominique Broeglin, Kaveh
- Requirements: FR-LEARNER-02, FR-PLAN-04, NFR-PORT-04
- Issues: #2, #5

## Context

Features must not depend on actual course content, and the learner model must stay independent of content so packs can be replaced, updated or shared.

## Decision

- Three bounded areas with one-way dependencies: `content` (packs) and `learner` (learner state) are independent; `features` (tutor, planner, gamification) depend on both through their APIs.
- Features use only generic content metadata (skills, prerequisites, difficulty, estimated time, hint ladder, language), never subject names or specific IDs in code.
- The learner model stores stable IDs and activity, never content text.
- Shared stable-ID types live in a small `ids` crate that both `content` and `learner` depend on, so neither depends on the other.
- Enforced by crate boundaries (see [architecture](../architecture.md#3-repository-layout-proposal)) and a test that runs features against a second, non-PT sample pack.

## Consequences

- Replacing curriculum (e.g. other prépa tracks, certifications) needs no feature code change.
- Learner data survives pack updates; orphaned IDs must be handled.
- Some UX shortcuts (subject-specific widgets) require a metadata extension rather than code.

## Alternatives considered

- **Embedding progress in content files** — couples learner data to packs, breaks sharing.
