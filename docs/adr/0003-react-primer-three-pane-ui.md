# 0003. React + Primer React UI with Copilot-App-style three-pane layout

- Status: Accepted
- Date: 2026-12-30
- Deciders: Dominique Broeglin, Kaveh, Chiori
- Requirements: FR-UI-01..05, NFR-A11Y-01
- Issues: #7, #8, #12, epic #27

## Context

The look and feel should follow GitHub Primer and resemble the GitHub Copilot App where it makes sense, to minimise surprises, while being optimised for learning.

## Decision

- React + `@primer/react`, Primer primitives and design tokens; light/dark themes from Primer, following the OS by default.
- Three panes: **left** sidebar (courses; study sessions from M2), **centre** (course content, exercises, hints), **right** (tutor/AI interaction).
- Panes are defined in one layout configuration; views are registered and position-independent, so the layout can later become resizable, collapsible or configurable.
- Build tooling: Vite (Proposed detail, confirm at scaffolding).

## Consequences

- Consistent, accessible components out of the box; familiar to Copilot App users.
- Math rendering (KaTeX) and Markdown need custom components styled with Primer tokens.
- Primer is optimised for developer tools; learning-specific widgets (hint ladder, mastery map) are ours to design.

## Alternatives considered

- **Svelte/Vue/Solid** — no first-party Primer implementation.
- **Primer CSS only** — loses accessible React components.
