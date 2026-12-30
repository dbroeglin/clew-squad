# 0005. Content as Markdown course packs

- Status: Accepted
- Date: 2026-12-30
- Deciders: Dominique Broeglin, Kaveh, Lisa
- Requirements: FR-CONTENT-01..10, FR-AUTHOR-01..04
- Issues: #4, #5, #34, epic #21

## Context

Content should be Markdown where possible, created once by a teacher or student and shared, and independent of app features.

## Decision

- A **course pack** is a directory with a `pack.yaml` manifest, Markdown files with YAML front matter, a skills file and assets ([layout sketch](../architecture.md#5-course-pack-layout-sketch)).
- Math in LaTeX, rendered with KaTeX.
- Every item has a stable ID ([ADR-0013](0013-stable-content-ids.md)). Relations (prerequisites, skills) are ID lists in front matter.
- Sharing: a pack is a GitHub repository (clone, pull updates) or a zip export/import with no GitHub dependency.
- A validator (library + CLI) enforces the schema. v1 authoring uses an external editor with in-app preview ([ADR-0016](0016-v1-authoring-external-editor.md)); a later in-app editor writes the same files.
- The manifest and item front matter accept an optional `license` field (SPDX identifier; item overrides pack).
- The precise format is specified in `docs/pack-format.md` and versioned (`format_version` in the manifest).

## Consequences

- Packs are diffable, reviewable and editable with any editor.
- Feature-relevant metadata must be standardised (skills, difficulty, time, hints).
- Parsing and validation cost at load; acceptable for expected sizes (hundreds of exercises).

## Alternatives considered

- **Database-backed content** — not shareable as files, against Markdown preference.
- **Jupyter/HTML** — poor fit for written exercises and authoring by teachers.
