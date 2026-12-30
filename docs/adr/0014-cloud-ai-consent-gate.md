# 0014. Cloud AI consent gate and data minimisation

- Status: Accepted
- Date: 2026-12-30
- Deciders: Dominique Broeglin, Kaveh
- Requirements: NFR-PRIV-01..05, FR-CAPTURE-04
- Issues: #13, epic #29

## Context

Private pilot agreements ([`.squad/team.md`](../../.squad/team.md)): cloud AI requires explicit consent; before real student work is uploaded, run an on-demand privacy and security review (what is sent, who can access it, retention, deletion); no continuous upload by default.

## Decision

- The core refuses AI calls until the learner has given consent for the current consent-text version. Consent is recorded locally (`consent.yaml`) and can be withdrawn.
- The consent screen states, in plain French and English, what is sent (exercise text, hint level, the learner's message, and later explicitly captured images), to whom (GitHub Copilot and its model providers under the learner's own account), and links to retention/deletion terms.
- Requests carry only what the feature needs; never the learner model, other exercises or identity beyond the authenticated account.
- Uploads happen only on explicit learner action; no background or continuous upload.
- Capture uploads (images of real student work) are blocked behind a feature flag until the privacy review is completed and recorded.

## Consequences

- An explicit onboarding step before the first hint.
- The consent text must be reviewed when data flows change (version bump re-prompts).
- Pilot readiness checklist must include the review result.

## Alternatives considered

- **Implicit consent via terms of use** — contradicts pilot agreements.
