# 0014. Cloud AI consent gate and data minimisation

- Status: Accepted
- Date: 2026-12-30 (revised 2026-12-30: data inventory, adults)
- Deciders: Dominique Broeglin, Kaveh
- Requirements: NFR-PRIV-01..06, FR-CAPTURE-04, PILOT-01
- Issues: #13, #32, #37, #9, epic #29

## Context

Private pilot agreements ([`.squad/team.md`](../../.squad/team.md)): cloud AI requires explicit consent; before real student work is uploaded, run an on-demand privacy and security review; no continuous upload by default. Pilot students are adults.

## Decision

- The versioned [AI data inventory](../privacy/ai-data-inventory.md) lists, per feature, every field sent. It is the single source for the consent text. Any change bumps the consent version and re-prompts.
- The core refuses AI calls until the learner has consented to the current consent version. Consent is recorded locally (`consent.yaml`) and can be withdrawn; withdrawal blocks AI immediately.
- Payload tests assert each AI request contains only the inventory fields for its feature.
- The consent screen (French and English) states what is sent, to whom (GitHub Copilot and its model providers under the learner's own account), how credentials are handled (the in-app sign-in token is kept in the OS keychain and passed to the Copilot runtime; whether the runtime also writes credential files under its app-owned `base_directory` is UNVERIFIED and must be settled before this text is final, NFR-PRIV-04, #1), and retention/deletion terms.
- Consent is the adult learner's own (GDPR basis: consent); no guardian step.
- Uploads happen only on explicit learner action. Capture uploads are blocked behind a flag until the privacy review (PILOT-01) is recorded.

## Consequences

- An explicit onboarding step before the first AI hint (authored hints need no consent).
- Inventory changes have a visible cost (re-consent), which discourages data creep.

## Alternatives considered

- **Implicit consent via terms of use** — contradicts pilot agreements.
- **Consent text written separately from code** — drifts from actual payloads.
