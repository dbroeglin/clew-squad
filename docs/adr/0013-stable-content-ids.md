# 0013. Stable content ID scheme

- Status: Proposed
- Date: 2026-12-30
- Deciders: Kaveh (awaiting Dominique Broeglin)
- Requirements: FR-CONTENT-03, FR-AUTHOR-03, FR-LEARNER-02, FR-OVERLAY-02
- Issues: confirmation #18, #4

## Context

Learner data, enrichments and prerequisites reference content by stable ID (accepted). The ID format is not yet fixed.

## Decision (proposed)

- **Pack ID**: lowercase dotted slug in `pack.yaml`, globally unique by convention (e.g. `fr.prepa.pt.maths`).
- **Item ID**: `id` in front matter, `[a-z0-9-]+`, unique within the pack, assigned once (by the editor or the validator's `--fix`), never derived from file path or title.
- **Global reference**: `<pack-id>:<item-id>`. Inside a pack, the bare item ID is enough.
- **Fragments** for sub-items: `#q2` (exercise part), `#hint-3`.
- **Learner-created items** use the pack ID `learner.<profile>`.
- Renames and moves keep the ID; deletions are announced in the pack changelog. Optional `aliases` in front matter support merging items.

## Consequences

- Human-readable IDs in files and logs; uniqueness checked by the validator.
- Authors editing by hand must not change IDs; the validator warns on ID changes when it can compare with the previous version.

## Alternatives considered

- **UUIDs** — globally unique but unreadable in Markdown and logs.
- **File paths** — break on rename.
