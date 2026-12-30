# 0010. Content-independent gamification model

- Status: Accepted
- Date: 2026-12-30
- Deciders: Dominique Broeglin, Kaveh
- Requirements: FR-GAME-01..07, NFR-WELL-01
- Issues: RAI review #19, epic #25

## Context

Gamification is in scope to sustain motivation in a high-pressure exam preparation context. It must not reward shortcuts (revealing answers) or increase stress.

## Decision

- Elements: mastery map, XP and levels, streaks and daily goals tied to the revision plan, badges, quests, and leaderboards.
- Rules consume learner events and generic content metadata (skills, difficulty, estimated time) only; no subject-specific rules. Rule definitions are data (YAML) where practical, so packs can define quests.
- XP rewards effort and good hint use: attempting before asking, progressive hint use, retrying, completing plan items. Revealing a solution earns nothing.
- Streaks are forgiving (rest days, freezes). Every element can be hidden.
- **Leaderboards/social comparison are opt-in, off by default, and deferred until sync exists.** They require RAI review (motivation, wellbeing, privacy) before implementation.

## Consequences

- Gamification is a pure function over events, easy to test and recompute.
- Some engagement mechanics are excluded by design.

## Alternatives considered

- **Points for correct answers** — encourages answer-seeking and hint avoidance.
- **Leaderboards on by default** — harmful social pressure; needs shared data we don't have.
