# 0013. Stable content ID scheme

- Status: Accepted
- Date: 2026-12-30 (accepted with fixes 2026-12-30)
- Deciders: Dominique Broeglin, Kaveh
- Requirements: FR-CONTENT-03, FR-CONTENT-06, FR-AUTHOR-03, FR-LEARNER-02, FR-OVERLAY-02
- Issues: #4, #5, #34, decision #18 (closed)

## Context

Learner data, enrichments and prerequisites reference content by stable ID.

## Decision

- **Pack ID**: lowercase dotted slug in `pack.yaml`, globally unique by convention (e.g. `fr.prepa.pt.maths`).
- **Item ID**: `id` in front matter, `[a-z0-9-]+`, unique within the pack, assigned once by tooling, never derived from file path or title.
- **Global reference**: `<pack-id>:<item-id>`; inside a pack, the bare item ID is enough.
- **Fragments** for sub-items: `#q2` (exercise part), `#hint-3`.
- **Learner-created items** use the pack ID `learner.<profile>`.
- **Duplicate IDs are a hard validator error**; a pack with duplicates does not load. Copying a file by hand is the usual cause, so the CLI (and later the editor) provides `new` and `duplicate` commands that always assign a fresh ID.
- Renames and moves keep the ID; deletions are announced in the pack changelog. Optional `aliases` support merging items.

## Consequences

- Human-readable IDs in files and logs.
- Authors must not change IDs by hand; the validator warns on ID changes when it can compare with the previous version.

## Alternatives considered

- **UUIDs** — unique but unreadable in Markdown.
- **File paths** — break on rename.
- **Duplicates as warnings** — silently corrupts learner references.
