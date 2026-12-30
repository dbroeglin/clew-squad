# 0016. v1 authoring: validator CLI, live preview and external editor

- Status: Accepted
- Date: 2026-12-30
- Deciders: Dominique Broeglin, Kaveh
- Requirements: FR-AUTHOR-01..04, FR-CONTENT-06
- Issues: #34, #35, epic #21, full editor epic #41

## Context

A full in-app authoring editor was planned for v1. It is large and delays the pilot. Packs are plain Markdown ([ADR-0005](0005-markdown-course-packs.md)), so teachers can use any editor.

## Decision

- v1 (pilot) authoring = **validator CLI** (`validate`, `new`, `duplicate`) + **in-app live preview** of a pack folder (reload on change, inline validation errors) + **"edit in your own editor"** (open the item's file in the OS default editor).
- The full in-app editor moves to Later and must write the same files.

## Consequences

- Much smaller v1 scope; authors keep their tools.
- Teachers unfamiliar with Markdown need a short authoring guide and templates.

## Alternatives considered

- **Full editor in v1** — delays the pilot.
- **CLI only, no preview** — slow feedback on math rendering.
