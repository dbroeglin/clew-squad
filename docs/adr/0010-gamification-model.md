# 0010. Content-independent gamification model

- Status: Accepted (revised 2026-12-30: pilot subset)
- Date: 2026-12-30
- Deciders: Dominique Broeglin, Kaveh
- Requirements: FR-GAME-01..07, NFR-WELL-01
- Issues: RAI review #19, pilot epic #25, later epic #39

## Context

Gamification should sustain motivation in high-pressure exam preparation without rewarding shortcuts or increasing stress.

## Decision

- **Pilot:** mastery map and forgiving, wellbeing-aware streaks/daily goals only, each hideable.
- **After the pilot (Later):** XP and levels, badges, quests.
- **Later, gated:** leaderboards/social comparison — opt-in, off by default, only after sync exists and RAI review passes.
- Rules consume learner events and generic content metadata (skills, difficulty, estimated time) only; no subject-specific rules. Rule definitions are data (YAML) where practical, so packs can define quests later.
- Streaks: rest days and freezes, goals scaled to the revision plan, no loss or guilt messaging, no notifications by default.
- XP (when added) rewards effort and good hint use; revealing a solution earns nothing (FR-TUTOR-12).
- RAI review (#19) covers gamification **and** planning wellbeing before the pilot.

## Consequences

- Gamification is a pure function over events, easy to test and recompute.
- Small pilot surface lets us measure effect before adding more mechanics.

## Alternatives considered

- **Full set in the pilot** — more risk, harder to evaluate.
- **Points for correct answers** — encourages answer-seeking.
- **Leaderboards on by default** — harmful social pressure; needs shared data we don't have.
