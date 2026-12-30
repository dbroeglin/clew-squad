# 0007. Student enrichment as an overlay

- Status: Accepted
- Date: 2026-12-30
- Deciders: Dominique Broeglin, Kaveh
- Requirements: FR-OVERLAY-01..05
- Issues: epic #22

## Context

Students can enrich course content (notes, hints, extra exercises) while packs stay shareable and updatable.

## Decision

- Enrichments are Markdown files with front matter stored in the learner space (`overlay/`), each with a `target` stable ID (or a new ID for extra exercises, namespaced to the learner).
- The app merges pack content and overlay at read time; the original pack is never modified.
- On pack update, enrichments whose target no longer exists are listed as orphaned.
- Contributing back (pull request to the pack repository) is a later feature.

## Consequences

- Pack updates are safe; enrichments are private by default and sync with learner data later.
- Merge rules (ordering of extra hints vs authored ones) must be defined in the tutor feature.

## Alternatives considered

- **Forking/editing the pack** — loses upstream updates.
- **Storing enrichments in the learner event log** — awkward to edit and share as Markdown.
