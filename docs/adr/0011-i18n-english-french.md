# 0011. Internationalisation: English and French from the start

- Status: Accepted
- Date: 2026-12-30
- Deciders: Dominique Broeglin, Kaveh, Chiori
- Requirements: FR-I18N-01..05
- Issues: #16, epic #26

## Context

Users are French students; the project is developed in English. Retrofitting i18n is costly.

## Decision

- English is the source locale; French ships fully translated from the first release.
- All UI strings are externalised in message catalogues (ICU message format); a check fails the build if a key is missing in either locale.
- UI language follows the OS locale with an in-app override.
- Content language is declared per pack. The AI tutor answers in the **effective reply language**: the learner's override if set, otherwise the pack language.
- Library: to be chosen at scaffolding (candidates: `react-i18next`, FormatJS `react-intl`).
- Rust-side user-facing messages (errors, validator output) use message keys from the same catalogues. The UI localises them; the standalone validator CLI ([ADR-0016](0016-v1-authoring-external-editor.md)) prints localised text in English and French (OS locale, with a `--lang` override), never raw keys.

## Consequences

- Every UI change includes both translations.
- Translations need review by a French speaker (team owner).

## Alternatives considered

- **English only first** — French users are the primary audience.
