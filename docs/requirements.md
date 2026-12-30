# Product requirements

Status: draft v1 (2026-12-30). Owner: Kaveh (Architect). Decisions are recorded in [`docs/adr/`](adr/README.md); the architecture is summarised in [`architecture.md`](architecture.md).

Requirement IDs are stable. Reference them from issues, ADRs and PRs (for example `FR-TUTOR-02`). Never reuse a retired ID; mark it *Withdrawn* instead.

Priority: **M1** = walking skeleton, **M2** = learning core, **v1** = first pilot release, **Later** = deferred.

## 1. Vision

A desktop-first tutor and revision planner for second-year Prépa PT students (mathematics, physics, engineering sciences). It guides students through written exercises with progressive hints that keep the student doing the thinking, and helps them plan learning and revision before exams. Students and teachers can bring their own material next to curated exercises.

The learning features (tutoring, planning, gamification) never depend on a particular subject, curriculum or exam. Course content is data, shipped in shareable Markdown course packs.

## 2. Personas

| Persona | Goals | Constraints |
|---|---|---|
| **PT student** (2nd year, after PTSI) | Work exercises without being handed the answer; know what to revise next; keep momentum before *concours*. | Heavy workload and stress; French-speaking; may use a personal laptop or a school computer; has, or can get, GitHub Copilot through GitHub Education. |
| **Teacher** | Provide curated exercises, solutions and hint ladders for their class; reuse and share packs. | Limited time; not necessarily comfortable with Git; needs a validator to catch format mistakes. |
| **Content author** (teacher, student or contributor) | Create or adapt a course pack once and share it. | Should be able to work in a plain text editor or the in-app editor. |

## 3. Functional requirements

### 3.1 Content packs and authoring (`FR-CONTENT`, `FR-AUTHOR`)

| ID | Requirement | Priority |
|---|---|---|
| FR-CONTENT-01 | Course content is stored as **course packs**: a directory of Markdown files with YAML front matter and a pack manifest ([ADR-0005](adr/0005-markdown-course-packs.md)). | M1 |
| FR-CONTENT-02 | Math is written in LaTeX and rendered with KaTeX (inline and display). | M1 |
| FR-CONTENT-03 | Every addressable item (pack, chapter, skill, exercise, part, hint, solution) has a **stable ID** that survives renames and moves ([ADR-0013](adr/0013-stable-content-ids.md)). | M1 |
| FR-CONTENT-04 | An exercise carries metadata used by features: skills, prerequisites (by ID), difficulty, estimated time, subject tags, and an ordered hint ladder. | M1 |
| FR-CONTENT-05 | The app loads one or more packs from local folders. | M1 |
| FR-CONTENT-06 | A **pack validator** checks manifest, front matter schema, ID uniqueness, dangling ID references and KaTeX parse errors; usable from the app and from the command line. | M2 |
| FR-CONTENT-07 | Packs can be shared as **GitHub repositories** (clone/pull updates) and as a **zip export/import** without any GitHub dependency. | M2 |
| FR-CONTENT-08 | Pack updates do not destroy learner data or enrichments; items removed upstream are reported, not silently dropped. | M2 |
| FR-CONTENT-09 | Packs may include images (figures, diagrams) referenced by relative path. | M2 |
| FR-AUTHOR-01 | Teachers have an **in-app authoring editor** for packs: create/edit chapters, exercises, solutions and hint ladders with live Markdown + KaTeX preview. | v1 |
| FR-AUTHOR-02 | The editor runs the validator continuously and shows errors inline. | v1 |
| FR-AUTHOR-03 | The editor assigns stable IDs automatically; authors never type them. | v1 |
| FR-AUTHOR-04 | The editor saves plain Markdown files that remain editable with any text editor. | v1 |

### 3.2 Student enrichment overlay (`FR-OVERLAY`)

| ID | Requirement | Priority |
|---|---|---|
| FR-OVERLAY-01 | Students can attach personal notes, extra hints and extra exercises to pack items. | M2 |
| FR-OVERLAY-02 | Enrichments live in the learner's space, reference pack items by stable ID, and never modify the original pack ([ADR-0007](adr/0007-student-enrichment-overlay.md)). | M2 |
| FR-OVERLAY-03 | When a pack is updated, enrichments stay attached; enrichments whose target disappeared are shown as orphaned for the student to re-attach or delete. | M2 |
| FR-OVERLAY-04 | Enrichments are Markdown with front matter, like pack content. | M2 |
| FR-OVERLAY-05 | A student can export enrichments to contribute them back (for example as a pull request to the pack repository). | Later |

### 3.3 Learner model and revision planning (`FR-LEARNER`, `FR-PLAN`)

| ID | Requirement | Priority |
|---|---|---|
| FR-LEARNER-01 | Record learner activity per item: attempts, hints used, self-assessment, completion, time spent. | M1 (progress), M2 (rest) |
| FR-LEARNER-02 | The learner model references content only by stable ID and never embeds content ([ADR-0006](adr/0006-separate-features-content-learner-model.md)). | M1 |
| FR-LEARNER-03 | Estimate mastery per skill from activity, independent of subject. | M2 |
| FR-LEARNER-04 | Learner data is stored locally only ([ADR-0008](adr/0008-local-first-learner-model.md)). | M1 |
| FR-LEARNER-05 | Optional sync of learner data to a private GitHub repository owned by the learner. | Later |
| FR-LEARNER-06 | The learner can export and delete all their data. | v1 |
| FR-PLAN-01 | Build a revision plan from a target date (for example *concours* date), available time per day, and skill mastery. | M2 |
| FR-PLAN-02 | Schedule reviews with spaced repetition on skills/exercises. | M2 |
| FR-PLAN-03 | Show today's plan; let the student reschedule or skip without penalty. | M2 |
| FR-PLAN-04 | Planning rules use content metadata (skills, prerequisites, difficulty, estimated time), never subject-specific code. | M2 |

### 3.4 Tutoring and progressive hints (`FR-TUTOR`)

| ID | Requirement | Priority |
|---|---|---|
| FR-TUTOR-01 | Show an exercise in the centre pane and the tutor interaction in the right pane. | M1 |
| FR-TUTOR-02 | The student asks for the **next hint**; hints are revealed progressively, from nudge to near-solution, never the full solution unless explicitly requested and confirmed. | M1 |
| FR-TUTOR-03 | When the pack provides a hint ladder, the tutor uses it; the AI rephrases or adapts it to the student's question. Without a ladder, the AI generates hints constrained by the same policy. | M1 (AI-generated for one exercise), M2 (ladder-aware) |
| FR-TUTOR-04 | The student can describe their progress or paste/write their working; the tutor responds to it. | M2 |
| FR-TUTOR-05 | The student can ask a free question about the current exercise in the tutor pane. | M2 |
| FR-TUTOR-06 | Every AI request goes through the Rust core; the UI never calls an AI service directly ([ADR-0004](adr/0004-copilot-sdk-ai-provider.md)). | M1 |
| FR-TUTOR-07 | The learner signs in with their own GitHub account and Copilot entitlement. | M1 |
| FR-TUTOR-08 | BYOK model providers can be configured instead of Copilot. | Later |
| FR-TUTOR-09 | Hint usage is recorded in the learner model (which level, when). | M1 |
| FR-TUTOR-10 | The tutor signals uncertainty and asks for clarification rather than guessing when the student's input is ambiguous. | M2 |
| FR-TUTOR-11 | Tutor answers render Markdown + KaTeX. | M1 |

### 3.5 Capture (`FR-CAPTURE`)

Handwritten work capture follows the private pilot agreements in [`.squad/team.md`](../.squad/team.md): compare student-triggered snapshots (baseline) with mounted-phone live capture in a small pilot **before** choosing a final mode. These requirements do not choose between them.

| ID | Requirement | Priority |
|---|---|---|
| FR-CAPTURE-01 | The student can provide handwritten working as an image for the tutor to read. | v1 |
| FR-CAPTURE-02 | Snapshot capture: the student explicitly triggers each capture. | v1 (pilot) |
| FR-CAPTURE-03 | Mounted-phone live capture is prototyped for the comparison pilot only. | v1 (pilot) |
| FR-CAPTURE-04 | No capture is uploaded continuously by default; each upload follows the consent rules in NFR-PRIV. | v1 |
| FR-CAPTURE-05 | The tutor shows what it read from the capture and lets the student correct it. | v1 |

### 3.6 Gamification (`FR-GAME`)

All rules are driven by content metadata (skills, difficulty, estimated time) and learner activity, never by hard-coded subjects ([ADR-0010](adr/0010-gamification-model.md)).

| ID | Requirement | Priority |
|---|---|---|
| FR-GAME-01 | **Mastery map**: visual map of skills and their mastery, following prerequisite links. | Later |
| FR-GAME-02 | **XP and levels** reward effort and good learning behaviour (attempting before asking, using hints progressively, retrying after mistakes, completing plan items), not answer-revealing. | Later |
| FR-GAME-03 | **Streaks and daily goals** tied to the revision plan, with forgiving rules (rest days, freeze) to avoid pressure. | Later |
| FR-GAME-04 | **Badges/achievements** for learning milestones. | Later |
| FR-GAME-05 | **Quests**: themed revision campaigns defined in packs or generated from the plan. | Later |
| FR-GAME-06 | **Leaderboards/social comparison**: opt-in, off by default, and only after sync exists; subject to RAI review. | Later |
| FR-GAME-07 | Every gamification element can be hidden by the learner. | Later |

### 3.7 Internationalisation (`FR-I18N`)

| ID | Requirement | Priority |
|---|---|---|
| FR-I18N-01 | All UI strings are externalised; no hard-coded user-facing text ([ADR-0011](adr/0011-i18n-english-french.md)). | M1 |
| FR-I18N-02 | English and French ship from the start and are complete for every release. | M1 |
| FR-I18N-03 | The UI language follows the OS locale with an in-app override. | M1 |
| FR-I18N-04 | Dates, numbers and plurals are locale-aware. | M2 |
| FR-I18N-05 | Packs declare their content language; AI tutor replies default to the pack language, with a learner override. | M2 |

### 3.8 Look and feel (`FR-UI`)

| ID | Requirement | Priority |
|---|---|---|
| FR-UI-01 | Use GitHub Primer (Primer React components, primitives and tokens) ([ADR-0003](adr/0003-react-primer-three-pane-ui.md)). | M1 |
| FR-UI-02 | Three-pane layout like the GitHub Copilot App: left sidebar (courses, study sessions), centre (content, exercises, hints), right (tutor/AI interaction). | M1 |
| FR-UI-03 | Pane layout is defined in one place so panes can later be resized, collapsed, swapped or made configurable. | M1 |
| FR-UI-04 | Light and dark themes as provided by Primer, following the OS by default. | M1 |
| FR-UI-05 | Reuse Copilot App patterns (navigation, conversation, keyboard shortcuts) where they help learning; diverge where learning needs differ (for example, no code-centric affordances). | M2 |

## 4. Non-functional requirements (`NFR`)

| ID | Requirement |
|---|---|
| NFR-LOCAL-01 | **Local-first.** Content, learner data and enrichments are stored on the learner's machine. Only AI inference requires the network in v1. |
| NFR-LOCAL-02 | Running locally must not require extra services (no database server, no container, no separate CLI install). |
| NFR-SIMPLE-01 | **Minimal moving parts.** Add a component (database, graph store, service) only when a requirement needs it; record the trigger in an ADR. |
| NFR-PORT-01 | **Desktop first** (macOS, Windows, Linux) via Tauri. |
| NFR-PORT-02 | The same UI runs as a **web app** served by a Rust HTTP server, using the same core logic ([ADR-0002](adr/0002-rust-core-tauri-axum.md)). |
| NFR-PORT-03 | The UI never depends on Tauri APIs directly; it uses the transport-agnostic API client. |
| NFR-PORT-04 | The learning core is reusable with replaceable curriculum and exam content. |
| NFR-PRIV-01 | Cloud AI is used only after **explicit, informed consent** that states what is sent, to whom, retention and deletion ([ADR-0014](adr/0014-cloud-ai-consent-gate.md)). |
| NFR-PRIV-02 | **No continuous upload** by default. Each AI request sends the minimum needed (current exercise, hint level, the student's message); never the whole learner model. |
| NFR-PRIV-03 | Before real student work is uploaded in the pilot, an on-demand privacy and security review covers data sent, access, retention and deletion. |
| NFR-PRIV-04 | Credentials (GitHub tokens, BYOK keys) are stored in the OS keychain on desktop, never in plain files or logs. |
| NFR-PRIV-05 | No product telemetry without opt-in. SDK client telemetry is disabled where the SDK allows it. |
| NFR-A11Y-01 | Meet Primer's accessibility guidance (WCAG 2.2 AA target): keyboard navigation, focus management, screen reader labels, contrast in both themes. |
| NFR-A11Y-02 | Math is accessible (KaTeX MathML output). |
| NFR-OFFLINE-01 | Without network, everything except AI works: browse packs, read exercises, reveal pack-authored hints, record progress, plan. |
| NFR-OFFLINE-02 | AI features degrade with a clear message and fall back to pack-authored hints when available. |
| NFR-PERF-01 | Cold start to usable UI under 3 s on a typical student laptop; pack of 500 exercises loads under 1 s. |
| NFR-WELL-01 | Gamification and planning avoid shame and pressure mechanics; RAI review before release. |

## 5. Out of scope / deferred

- Teacher dashboard of student progress (not v1).
- Leaderboards and social features until sync exists and RAI review passes.
- Learner-data sync (later, via private GitHub repository).
- Relate graph database until a feature needs graph queries ([ADR-0009](adr/0009-defer-relate-graph-db.md)).
- BYOK providers and local model inference.
- Hosted multi-tenant web service (see [ADR-0015](adr/0015-web-mode-self-hosted-single-user.md)).
- Choosing snapshot vs mounted-phone capture before the pilot comparison.
- Microsoft/GitHub certifications and other subject extensions.
- Mobile apps.
- Automated grading of full written solutions.

## 6. Issue tracking

Epics: walking skeleton #20, content packs & authoring #21, enrichment overlay #22, learner model & planning #23, tutoring & hints #24, gamification #25, i18n #26, Primer shell #27, web build & server #28, capture pilot #29. M1 issues: #1–#18. RAI review of gamification: #19.

## 7. Open questions

1. **Copilot SDK runtime in Tauri bundles**: packaging, code signing and notarisation of the bundled native runtime library on macOS/Windows; redistribution terms. Spike required (#1).
2. **Copilot SDK client mode**: the Rust examples use `ClientMode::CodingAgent`. Is there a chat-only mode, and how do we disable file/shell tools for a tutor session? Spike required (#1).
3. **Sign-in flow**: OAuth GitHub App (device flow) owned by the project vs relying on an existing `copilot` CLI login. Who owns the GitHub App registration?
4. **Web mode hosting**: self-hosted single-user (proposed) vs school-hosted multi-user. A multi-user host needs per-user auth and likely the managed-copilot-sdk gateway pattern.
5. **Hint policy source of truth**: how much the AI may deviate from an authored hint ladder.
6. **Learner data format**: proposed append-only event log + Markdown notes ([ADR-0012](adr/0012-learner-data-storage-format.md)); confirm vs SQLite (#18).
7. **Pack licensing** for shared packs (suggest a `license` field in the manifest).
8. **Minimum OS versions** and whether school-managed computers allow installing the app.
9. **Copilot entitlement for minors / under-18 students** through GitHub Education: eligibility to be confirmed per student.
