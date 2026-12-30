# Requirements workflow

Requirements are good enough to start work, then refined from implementation and the pilot. This is not spec-driven development: keep each requirement in one place and keep references to it current.

## Where requirements live

| Kind | Lives in | Example |
|---|---|---|
| Cross-cutting, long-lived rules: vision, personas, NFRs, privacy, hint and solution policy, pilot gates and measures, out of scope, glossary | [`docs/requirements.md`](../requirements.md) | NFR-PRIV-02, POL-HINT-02, PILOT-04 |
| Feature requirements: user story, acceptance criteria, priority, ADR links | The **Requirements** section of the area's epic issue (index in [`requirements.md` § 3](../requirements.md#3-feature-requirements-live-in-epics)) | FR-TUTOR-12 in #24 |
| Why a decision was made | An ADR in [`docs/adr/`](../adr/README.md), citing the requirement IDs it serves | ADR-0017 |
| What is sent to cloud AI | [`docs/privacy/ai-data-inventory.md`](../privacy/ai-data-inventory.md) | `capture_image` |
| A unit of work | A work issue that cites requirement IDs and its epic | #33 |

Each requirement is defined once. Elsewhere, cite its ID; do not copy its text.

## IDs

- IDs are permanent: never reuse or renumber them.
- To retire a requirement, mark it **Withdrawn** (with date and reason or replacing ID); do not delete it.
- New IDs take the next free number in their prefix. Feature areas use `FR-<AREA>-NN`; cross-cutting rules use `NFR-*`, `POL-*` and `PILOT-*`.
- A feature requirement moves between epics only with the ID unchanged; update the index in `requirements.md` § 3.

## Changing requirements

- **Cross-cutting rule:** open a PR that edits `requirements.md`. If it changes a decision, add or supersede an ADR in the same PR.
- **Feature requirement:** edit the epic body, then add an epic comment stating the ID, what changed and why. Update work issues that cite it if their scope changes.
- **ADR change:** update the requirements it affects (file or epic) in the same change.
- **AI payload change:** update the AI data inventory in the same PR; this bumps the inventory and consent versions (NFR-PRIV-06).
- **Behaviour change in a PR:** cite the IDs it implements or changes in the PR description, and update the epic or `requirements.md` in the same change. The [PR template](../../.github/pull_request_template.md) has the checklist.

## Work issues

- Cite the requirement IDs (`FR-*`, `NFR-*`, `POL-*`, `PILOT-*`) and the epic. Engineering enablers say *Engineering enabler* instead.
- Acceptance criteria in a work issue may narrow a requirement for that slice; they must not contradict it. If they need to, change the requirement first.

## Review and traceability

Nahida (Product & Requirements Analyst):

- reviews new or changed epics and requirement edits before they are marked ready;
- runs a traceability check at each milestone and before the pilot:
  - every `FR-*` and `NFR-*` has a work issue or epic task, or is marked deferred;
  - every open work issue cites a requirement ID or is marked *Engineering enabler*;
  - every cited ID exists and is not Withdrawn;
- reports gaps as issue comments or new issues for the owner to triage.
