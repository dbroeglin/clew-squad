# Architecture Decision Records

We record significant technical decisions as lightweight, MADR-style ADRs. Kaveh (Architect) authors decision content; Chevreuse (Engineering Enablement) owns this process.

## Convention

- One decision per file: `docs/adr/NNNN-kebab-title.md`, numbered sequentially, never renumbered.
- Copy [`template.md`](template.md). Keep it short: context, decision, consequences, alternatives.
- **Status** is one of:
  - **Proposed** — introduced by the team, awaiting the owner's confirmation.
  - **Accepted** — confirmed; implement against it.
  - **Superseded by ADR-NNNN** — replaced; keep the file, add the link.
- Do not rewrite an Accepted ADR's decision. Supersede it with a new ADR. Fixing typos and adding links is fine.
- Reference requirement IDs (cross-cutting IDs in [`../requirements.md`](../requirements.md), `FR-*` in their epic issue) and related issues. When an ADR changes, update the requirements it affects ([requirements workflow](../engineering/requirements-workflow.md)).
- Open a GitHub issue labelled `adr` for decisions that need discussion; link the issue from the ADR.

## Index

| ADR | Title | Status |
|---|---|---|
| [0001](0001-record-architecture-decisions.md) | Record architecture decisions | Accepted |
| [0002](0002-rust-core-tauri-axum.md) | Rust core with Tauri desktop and axum web shells, transport-agnostic UI API | Accepted |
| [0003](0003-react-primer-three-pane-ui.md) | React + Primer React UI with Copilot-App-style three-pane layout | Accepted |
| [0004](0004-copilot-sdk-ai-provider.md) | Copilot SDK v2 on the Rust side behind a provider abstraction | Accepted |
| [0005](0005-markdown-course-packs.md) | Content as Markdown course packs | Accepted |
| [0006](0006-separate-features-content-learner-model.md) | Separate features, content and learner model | Accepted |
| [0007](0007-student-enrichment-overlay.md) | Student enrichment as an overlay | Accepted |
| [0008](0008-local-first-learner-model.md) | Local-first learner model, GitHub sync later | Accepted |
| [0009](0009-defer-relate-graph-db.md) | Defer Relate graph database until needed | Accepted |
| [0010](0010-gamification-model.md) | Content-independent gamification model | Accepted |
| [0011](0011-i18n-english-french.md) | Internationalisation: English and French from the start | Accepted |
| [0012](0012-learner-data-storage-format.md) | Learner data as git-friendly files | Accepted |
| [0013](0013-stable-content-ids.md) | Stable content ID scheme | Accepted |
| [0014](0014-cloud-ai-consent-gate.md) | Cloud AI consent gate and data minimisation | Accepted |
| [0015](0015-web-mode-self-hosted-single-user.md) | Web mode is self-hosted and single-user first | Accepted |
| [0016](0016-v1-authoring-external-editor.md) | v1 authoring: validator CLI, live preview and external editor | Accepted |
| [0017](0017-hint-and-solution-policy.md) | Hint ladder and solution reveal policy | Accepted |
| [0018](0018-desktop-hint-stream-tauri-channels.md) | Stream desktop hints over per-call Tauri channels | Accepted |
