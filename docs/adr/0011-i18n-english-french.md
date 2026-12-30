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
- Library: FormatJS `react-intl`, chosen at scaffolding (#16). It formats ICU messages natively, delegates dates, numbers and plurals to the browser `Intl` APIs, and types message IDs from the English catalogue. Contributor guidelines: [`docs/engineering/i18n.md`](../engineering/i18n.md).
- Rust-side user-facing messages (errors, validator output) use message keys from the same catalogues. The UI localises them; the standalone validator CLI ([ADR-0016](0016-v1-authoring-external-editor.md)) prints localised text in English and French (OS locale, with a `--lang` override), never raw keys.

## Consequences

- Every UI change includes both translations.
- Translations need review by a French speaker (team owner).

## Alternatives considered

- **English only first** — French users are the primary audience.
- **`react-i18next`** — needs the `i18next-icu` plugin for ICU messages and extra setup for key typing.
- **Lingui** — compact runtime, but adds a compile step and macros to the Vite build.
