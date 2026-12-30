# 0012. Learner data as git-friendly files

- Status: Proposed
- Date: 2026-12-30
- Deciders: Kaveh (awaiting Dominique Broeglin)
- Requirements: FR-LEARNER-01..06, FR-OVERLAY-04
- Issues: confirmation #18, #14

## Context

Learner data is local now and synced via a private GitHub repository later ([ADR-0008](0008-local-first-learner-model.md)). Formats should merge well and stay human-readable.

## Decision (proposed)

Learner space layout:

```text
learner/<profile>/
  profile.yaml             # display name, locale, settings
  consent.yaml             # consent records (what, when, version)
  events/2026-12.jsonl     # append-only activity events, one JSON object per line, monthly files
  plan.yaml                # current revision plan
  overlay/<item>.md        # enrichments (Markdown + front matter)
```

- Events are the source of truth; progress, mastery and XP are derived and may be cached in a rebuildable `cache/` directory (git-ignored).
- Each event has a ULID, timestamp, type and item ID, so merges from several devices are conflict-free unions.

## Consequences

- Trivial to sync with git, inspect, export and delete.
- Derived views must be recomputed or cached; fine at expected volumes.

## Alternatives considered

- **SQLite** — fast queries, but binary file merges badly with git sync; could still be used as the rebuildable cache.
- **Single JSON file** — merge conflicts.
