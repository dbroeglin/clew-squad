# Work Routing

How to decide who handles what.

## Routing Table

| Work Type | Route To | Examples |
|-----------|----------|----------|
| Learning architecture and pilot readiness | Kaveh | Reusable learning core, replaceable content boundaries, web portability, readiness and privacy review gates |
| Desktop learner experience | Chiori | Writing workspace, tutor interaction, revision planner UI |
| Writing and camera capture | Xilonen | Rust/Tauri input, direct writing, photos, cameras, snapshot versus mounted-phone capture comparison |
| PT tutoring and curriculum | Lisa | French math, physics and engineering content, progressive hints, study and revision plans |
| Handwriting interpretation and AI evaluation | Sucrose | Uncertainty and clarification, realistic PT pilot evaluation |
| Engineering process and toolchain | Chevreuse | GitHub Issues and Projects, PR and review practices, builds, CI/CD, test strategy and quality gates, ADR process and engineering docs, evaluating user-referenced skills and methods |
| Requirements quality and clarification | Nahida | Writing and challenging requirements, acceptance criteria, clarification questions for Dominique, requirement-to-issue traceability, readiness review of epics and issues |

## Issue Routing

| Label | Action | Who |
|-------|--------|-----|
| `squad` | Triage: analyze issue, assign `squad:{member}` label | Kaveh |
| `squad:{name}` | Pick up issue and complete the work | Named member |

### How Issue Assignment Works

1. When a GitHub issue gets the `squad` label, **Kaveh** triages it — analyzing content, assigning the right `squad:{member}` label, and commenting with triage notes.
2. When a `squad:{member}` label is applied, that member picks up the issue in their next session.
3. Members can reassign by removing their label and adding another member's label.
4. The `squad` label is the "inbox" — untriaged issues waiting for Kaveh's review.

## Rules

1. **Eager by default** — spawn all agents who could usefully start work, including anticipatory downstream work.
2. **Scribe always runs** after substantial work, always as `mode: "background"`. Never blocks.
3. **Quick facts → coordinator answers directly.** Don't spawn an agent for "what port does the server run on?"
4. **When two agents could handle it**, pick the one whose domain is the primary concern.
5. **"Team, ..." → fan-out.** Spawn all relevant agents in parallel as `mode: "background"`.
6. **Anticipate downstream work.** Contributors own feature tests. Chevreuse owns test strategy and quality gates; Sucrose owns AI-specific and pilot evaluation. Kaveh owns technical decisions; Chevreuse owns the process for recording them.
7. **Issue-labeled work** — when a `squad:{member}` label is applied to an issue, route to that member. Kaveh handles all `squad` (base label) triage.
