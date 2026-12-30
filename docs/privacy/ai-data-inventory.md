# AI data inventory

- Inventory version: **3** (consent version 3)
- Date: 2026-12-30
- Owner: Kaveh (pilot readiness). Reviewers: Rai, Sucrose.
- Requirements: NFR-PRIV-01, NFR-PRIV-02, NFR-PRIV-06 · Decision: [ADR-0014](../adr/0014-cloud-ai-consent-gate.md)

This file is the **single source** for what the app sends to cloud AI. The consent text is generated from it, and payload tests in `crates/features` assert that every AI request contains only the fields listed for its feature. **Any change here bumps the inventory version and the consent version**, which re-prompts learners.

## Recipient

All requests go through the GitHub Copilot runtime under the learner's own GitHub account and Copilot subscription, to GitHub Copilot and the model providers it uses. Retention and deletion follow GitHub Copilot's terms for the learner's plan. A link and a summary of those terms must be recorded here **before the first consent-gated AI request** (NFR-PRIV-01), because the consent text is generated from this file; tracked in #13 and #32. The app itself keeps no server-side copy.

## Fields per feature

| Field | Description | AI hint (Pilot) | Free question (M2) | Working feedback (M2) | Capture read (Pilot) |
|---|---|---|---|---|---|
| `exercise` | Exercise statement (Markdown) and its stable ID | ✅ | ✅ | ✅ | ✅ |
| `pack_language` | Content language of the pack | ✅ | ✅ | ✅ | ✅ |
| `reply_language` | Effective reply language: the learner's override if set, otherwise the pack language ([ADR-0011](../adr/0011-i18n-english-french.md)) | ✅ | ✅ | ✅ | ✅ |
| `hint_level` | Requested level (L1–L4) | ✅ | — | — | — |
| `hint_history` | Hints already shown for this exercise in this session (text + provenance) | ✅ | ✅ | ✅ | — |
| `authored_ladder` | Authored hints of the exercise, sent **for guarding** (so the AI stays consistent and does not exceed L4) | ✅ | ✅ | ✅ | — |
| `authored_solution` | Authored solution, sent **for guarding only** (so the AI can avoid revealing it); never shown by the AI | ✅ | ✅ | ✅ | — |
| `learner_message` | What the learner typed in the tutor pane | optional | ✅ | ✅ | — |
| `learner_working` | Learner's typed or pasted working | — | — | ✅ | — |
| `capture_image` | Explicitly captured image of handwritten work | — | — | — | ✅ (after PILOT-01 review) |
| `capture_correction` | Learner's correction of the AI reading of a capture, sent for a follow-up read (FR-CAPTURE-05) | — | — | — | ✅ (after PILOT-01 review) |

Never sent: learner model (progress, mastery, plan, events), other exercises, enrichments of other items, profile, consent records, file paths, OS user name.

Identity: the GitHub account is known to GitHub through the learner's in-app GitHub sign-in (FR-TUTOR-08); the app adds no other identifier. The sign-in token is kept in the OS keychain and passed to the Copilot runtime (NFR-PRIV-04).

## Changelog

| Version | Change |
|---|---|
| 1 | Initial inventory. |
| 2 | Added `reply_language` (all features) and `capture_correction` (Capture read); retention and deletion terms required before the first consent-gated request. |
| 3 | AI hint moved from M1 to Pilot (M1 has no live AI, #1); identity now comes from in-app GitHub sign-in instead of the Copilot CLI login. Fields unchanged. |
