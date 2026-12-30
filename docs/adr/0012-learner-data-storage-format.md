# 0012. Learner data as git-friendly files

- Status: Accepted
- Date: 2026-12-30 (accepted with fixes 2026-12-30)
- Deciders: Dominique Broeglin, Kaveh
- Requirements: FR-LEARNER-01..06, FR-OVERLAY-04
- Issues: #14, decision #18 (closed)

## Context

Learner data is local now and synced via a private GitHub repository later ([ADR-0008](0008-local-first-learner-model.md)). Formats should merge well and stay human-readable.

## Decision

```text
learner/<profile>/
  profile.yaml                       # display name, locale, settings
  consent.yaml                       # consent records (inventory/consent version, when)
  devices/<device-id>/events/2026-12.jsonl   # append-only events written only by that device
  plan.yaml                          # current revision plan
  overlay/<item>.md                  # enrichments (Markdown + front matter)
  cache/                             # derived views, rebuildable, git-ignored
```

- Events are the source of truth; progress, mastery and streaks are derived.
- Each device writes **only its own** event files (`devices/<device-id>/…`), so git sync never edits the same file from two devices. Readers merge all devices' events ordered by timestamp, then ULID.
- Each event has a ULID, timestamp, device ID, type and item ID.
- Files edited on several devices (`profile.yaml`, `plan.yaml`, overlay) can still conflict on sync; the sync design (Later) must handle them (last-writer-wins with a conflict notice, or per-device plan files).

## Consequences

- Simple to inspect, export, delete and sync with git.
- Derived views must be recomputed or cached; fine at expected volumes.

## Alternatives considered

- **Single shared event file** — git conflicts on concurrent appends.
- **SQLite** — fast queries but binary merges; acceptable only as the rebuildable cache.
