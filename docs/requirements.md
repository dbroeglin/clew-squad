# Product requirements

Status: draft v2 (2026-12-30, revised after owner decisions and review). Owner: Kaveh (Architect). Decisions are recorded in [`docs/adr/`](adr/README.md); the architecture is summarised in [`architecture.md`](architecture.md).

Requirement IDs are stable. Reference them from issues, ADRs and PRs (for example `FR-TUTOR-02`). Never reuse a retired ID; mark it *Withdrawn* instead. Engineering enablers (workspace, CI, adapters) carry no requirement ID and are marked *Engineering enabler* in their issue.

Priority (maps to GitHub milestones):

| Priority | Milestone | Meaning |
|---|---|---|
| **M1** | `M1 Walking skeleton` | Internal: thin end-to-end slice on desktop, web build starts. |
| **M2** | `M2 Learning core` | Internal: learning features needed before any pilot. |
| **Pilot** | `v1 Pilot` | First private pilot release: pilot-only features and readiness gates. |
| **Later** | `Later` | After the pilot. |

## 1. Vision

A desktop-first tutor and revision planner for second-year Prépa PT students (mathematics, physics, engineering sciences). It guides students through written exercises with progressive hints that keep the student doing the thinking, and helps them plan learning and revision before exams. Students and teachers can bring their own material next to curated exercises.

The learning features (tutoring, planning, gamification) never depend on a particular subject, curriculum or exam. Course content is data, shipped in shareable Markdown course packs.

## 2. Personas and context

| Persona | Goals | Constraints |
|---|---|---|
| **PT student** (2nd year, after PTSI) | Work exercises without being handed the answer; know what to revise next; keep momentum before *concours*. | Adult (pilot); heavy workload and stress; French-speaking; personal laptop; has a GitHub Copilot subscription (for example through GitHub Education) and the Copilot CLI login. |
| **Teacher** | Provide curated exercises, solutions and hint ladders for their class; reuse and share packs. | Limited time; not necessarily comfortable with Git; needs a validator to catch format mistakes. |
| **Content author** (teacher, student or contributor) | Create or adapt a course pack once and share it. | Works in their own text editor in v1, with in-app preview. |

Glossary:

- **Course pack**: a shareable directory of Markdown content ([ADR-0005](adr/0005-markdown-course-packs.md)).
- **Hint ladder**: the ordered, pack-authored hints of an exercise.
- **Study session**: a time-boxed work period on one or more exercises, started from the revision plan or ad hoc; it groups activity for the sidebar history. Not in M1 (the M1 sidebar lists courses only); see FR-PLAN-05.

## 3. Functional requirements

### 3.1 Content packs and authoring (`FR-CONTENT`, `FR-AUTHOR`)

| ID | Requirement | Priority |
|---|---|---|
| FR-CONTENT-01 | Course content is stored as **course packs**: a directory of Markdown files with YAML front matter and a pack manifest ([ADR-0005](adr/0005-markdown-course-packs.md)). | M1 |
| FR-CONTENT-02 | Math is written in LaTeX and rendered with KaTeX (inline and display). | M1 |
| FR-CONTENT-03 | Every addressable item (pack, chapter, skill, exercise, part, hint, solution) has a **stable ID** that survives renames and moves ([ADR-0013](adr/0013-stable-content-ids.md)). | M1 |
| FR-CONTENT-04 | An exercise carries metadata used by features: skills, prerequisites (by ID), difficulty, estimated time, subject tags, an ordered hint ladder and an optional authored solution. | M1 |
| FR-CONTENT-05 | The app loads one or more packs from local folders. | M1 |
| FR-CONTENT-06 | A **pack validator** (library + CLI) checks manifest, front matter schema, ID uniqueness (duplicates are a hard error), dangling ID references and KaTeX parse errors. | M2 |
| FR-CONTENT-07 | Packs can be shared as **GitHub repositories** (clone/pull updates) and as a **zip export/import** without any GitHub dependency. | M2 |
| FR-CONTENT-08 | Pack updates do not destroy learner data or enrichments; items removed upstream are reported, not silently dropped. | M2 |
| FR-CONTENT-09 | Packs may include images (figures, diagrams) referenced by relative path. | M2 |
| FR-CONTENT-10 | The pack manifest and item front matter accept an optional `license` field (SPDX identifier); the item value overrides the pack value. | M2 |
| FR-AUTHOR-01 | **Live preview** in the app of a pack folder being edited externally (reloads on file change), with validator errors shown inline ([ADR-0016](adr/0016-v1-authoring-external-editor.md)). | Pilot |
| FR-AUTHOR-02 | **"Edit in your own editor"**: open the file of the current item in the OS default editor. | Pilot |
| FR-AUTHOR-03 | Validator CLI `new` and `duplicate` commands create items with fresh stable IDs; `duplicate` always assigns a new ID. Authors never invent IDs by hand. | Pilot |
| FR-AUTHOR-04 | Full in-app authoring editor (create/edit chapters, exercises, solutions, hint ladders) writing plain Markdown. | Later |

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
| FR-LEARNER-01 | Record learner activity per item: attempts, hints used (level, provenance), solution reveals, self-assessment, completion, time spent. | M1 (progress, hints), M2 (rest) |
| FR-LEARNER-02 | The learner model references content only by stable ID and never embeds content ([ADR-0006](adr/0006-separate-features-content-learner-model.md)). | M1 |
| FR-LEARNER-03 | Estimate mastery per skill from activity, independent of subject. | M2 |
| FR-LEARNER-04 | Learner data is stored locally only, as per-device event files ([ADR-0008](adr/0008-local-first-learner-model.md), [ADR-0012](adr/0012-learner-data-storage-format.md)). | M1 |
| FR-LEARNER-05 | Optional sync of learner data to a private GitHub repository owned by the learner. | Later |
| FR-LEARNER-06 | The learner can export and delete all their data. | Pilot |
| FR-PLAN-01 | Build a revision plan from a target date (for example *concours* date), available time per day, and skill mastery. | M2 |
| FR-PLAN-02 | Schedule reviews with spaced repetition on skills/exercises. | M2 |
| FR-PLAN-03 | Show today's plan; let the student reschedule or skip without penalty. | M2 |
| FR-PLAN-04 | Planning rules use content metadata (skills, prerequisites, difficulty, estimated time), never subject-specific code. | M2 |
| FR-PLAN-05 | Study sessions (see glossary) group activity and appear in the left sidebar. | M2 |

### 3.4 Tutoring, hints and solutions (`FR-TUTOR`)

The **M1 tutor slice** is: authored hints shown verbatim (also offline), then AI hints on request after the ladder is exhausted or when the exercise has no ladder; every hint labelled with its provenance; replies streamed in the pack language. Hint policy: [ADR-0017](adr/0017-hint-and-solution-policy.md).

| ID | Requirement | Priority |
|---|---|---|
| FR-TUTOR-01 | Show an exercise in the centre pane and the tutor interaction in the right pane. | M1 |
| FR-TUTOR-02 | Hints are progressive, using four levels: **L1 nudge** (which concept or result is relevant), **L2 strategy** (which method to apply), **L3 step** (the next concrete step, partially worked), **L4 near-solution** (everything except the final result and its last step). No hint, authored or AI, may contain the final answer or a complete solution. | M1 |
| FR-TUTOR-03 | **Ladder first.** Authored hints are shown verbatim, in order, one per request, with no AI call. After the ladder is exhausted, or when there is none, the learner may request AI hints (rephrasing of an authored hint, or an extra hint at the next level, capped at L4). At the end of the ladder, the tutor offers: an AI hint, the authored solution reveal (FR-TUTOR-12), or marking the exercise to revisit. | M1 |
| FR-TUTOR-04 | The student can describe their progress or paste/write their working; the tutor responds to it. | M2 |
| FR-TUTOR-05 | The student can ask a free question about the current exercise in the tutor pane. | M2 |
| FR-TUTOR-06 | Every AI request goes through the Rust core; the UI never calls an AI service directly ([ADR-0004](adr/0004-copilot-sdk-ai-provider.md)). | M1 |
| FR-TUTOR-07 | AI uses the learner's own GitHub Copilot subscription through the existing Copilot CLI login (SDK signed-in-user mode). The app detects a missing login or entitlement and explains how to fix it. | M1 |
| FR-TUTOR-08 | Additional AI access options: OAuth GitHub App sign-in inside the app, and BYOK with remote models (for example OpenAI, Microsoft Foundry, Anthropic) **and** local models. | Later |
| FR-TUTOR-09 | Hint usage is recorded in the learner model (level, provenance, time). | M1 |
| FR-TUTOR-10 | The tutor signals uncertainty and asks for clarification rather than guessing when the student's input is ambiguous. | M2 |
| FR-TUTOR-11 | Tutor replies render Markdown + KaTeX; while streaming, math is rendered only after its closing delimiter arrives. | M1 |
| FR-TUTOR-12 | **Solution reveal.** Only the pack-authored solution can be revealed; the AI never writes a full solution. Reveal is an explicit action with a confirmation, shown in the centre pane below the exercise. If the exercise has no authored solution, the app says so and offers to revisit later or ask a teacher. Each reveal is logged as a learner event. Its effect on gamification is decided later. | M2 |
| FR-TUTOR-13 | **Provenance.** Each hint is labelled *Authored* or *AI*; the tutor pane shows a short, permanent note that AI hints can be wrong. | M1 |
| FR-TUTOR-14 | **Report this hint.** The learner can flag a hint (reason + optional comment); reports are stored locally and can be exported for the pack author or the team. | M2 |

### 3.5 Capture (`FR-CAPTURE`)

Handwritten work capture follows the private pilot agreements in [`.squad/team.md`](../.squad/team.md): compare student-triggered snapshots (baseline) with mounted-phone live capture in a small pilot **before** choosing a final mode. These requirements do not choose between them.

| ID | Requirement | Priority |
|---|---|---|
| FR-CAPTURE-01 | The student can provide handwritten working as an image for the tutor to read. | Pilot |
| FR-CAPTURE-02 | Snapshot capture: the student explicitly triggers each capture. | Pilot |
| FR-CAPTURE-03 | Mounted-phone live capture is prototyped for the comparison pilot only. | Pilot |
| FR-CAPTURE-04 | No capture is uploaded continuously by default; each upload follows the consent rules in NFR-PRIV. | Pilot |
| FR-CAPTURE-05 | The tutor shows what it read from the capture and lets the student correct it. | Pilot |

### 3.6 Gamification (`FR-GAME`)

All rules are driven by content metadata (skills, difficulty, estimated time) and learner activity, never by hard-coded subjects ([ADR-0010](adr/0010-gamification-model.md)). The pilot includes only the mastery map and forgiving streaks/daily goals.

| ID | Requirement | Priority |
|---|---|---|
| FR-GAME-01 | **Mastery map**: visual map of skills and their mastery, following prerequisite links. | Pilot |
| FR-GAME-02 | **XP and levels** reward effort and good learning behaviour (attempting before asking, using hints progressively, retrying after mistakes, completing plan items), not answer-revealing. | Later |
| FR-GAME-03 | **Streaks and daily goals** tied to the revision plan, forgiving and wellbeing-aware: rest days, freezes, no loss messaging, goals scaled to the plan. | Pilot |
| FR-GAME-04 | **Badges/achievements** for learning milestones. | Later |
| FR-GAME-05 | **Quests**: themed revision campaigns defined in packs or generated from the plan. | Later |
| FR-GAME-06 | **Leaderboards/social comparison**: opt-in, off by default, only after sync exists and RAI review passes. | Later |
| FR-GAME-07 | Every gamification element can be hidden by the learner. | Pilot |

### 3.7 Internationalisation (`FR-I18N`)

| ID | Requirement | Priority |
|---|---|---|
| FR-I18N-01 | All UI strings are externalised; no hard-coded user-facing text ([ADR-0011](adr/0011-i18n-english-french.md)). | M1 |
| FR-I18N-02 | English and French ship from the start and are complete for every release. | M1 |
| FR-I18N-03 | The UI language follows the OS locale with an in-app override. | M1 |
| FR-I18N-04 | Dates, numbers and plurals are locale-aware. | M2 |
| FR-I18N-05 | Packs declare their content language; AI tutor replies default to the pack language, with a learner override. | M1 (pack language), M2 (override) |

### 3.8 Look and feel (`FR-UI`)

| ID | Requirement | Priority |
|---|---|---|
| FR-UI-01 | Use GitHub Primer (Primer React components, primitives and tokens) ([ADR-0003](adr/0003-react-primer-three-pane-ui.md)). | M1 |
| FR-UI-02 | Three-pane layout like the GitHub Copilot App: left sidebar (courses; study sessions from M2), centre (content, exercises, hints, solution), right (tutor/AI interaction). | M1 |
| FR-UI-03 | Pane layout is defined in one place so panes can later be resized, collapsed, swapped or made configurable. | M1 |
| FR-UI-04 | Light and dark themes as provided by Primer, following the OS by default. | M1 |
| FR-UI-05 | Reuse Copilot App patterns (navigation, conversation, keyboard shortcuts) where they help learning; diverge where learning needs differ (for example, no code-centric affordances). | M2 |

### 3.9 Web build (`FR-WEB`)

| ID | Requirement | Priority |
|---|---|---|
| FR-WEB-01 | The same UI runs in a browser, served by `apps/server`, through the HTTP adapter ([ADR-0002](adr/0002-rust-core-tauri-axum.md)). | M1 |
| FR-WEB-02 | The web server serves one learner per instance and binds to localhost by default ([ADR-0015](adr/0015-web-mode-self-hosted-single-user.md)). | M1 |

## 4. Non-functional requirements (`NFR`)

| ID | Requirement |
|---|---|
| NFR-LOCAL-01 | **Local-first.** Content, learner data and enrichments are stored on the learner's machine and work offline. Network is needed only for AI inference, sign-in/entitlement checks, and fetching or updating packs from GitHub. |
| NFR-LOCAL-02 | Running locally needs no extra services (no database server, no container). **Pilot exception:** AI requires the learner to have installed and logged in to the GitHub Copilot CLI once, because the app reuses that login ([ADR-0004](adr/0004-copilot-sdk-ai-provider.md)); in-app sign-in comes later (FR-TUTOR-08). |
| NFR-SIMPLE-01 | **Minimal moving parts.** Add a component (database, graph store, service) only when a requirement needs it; record the trigger in an ADR. |
| NFR-PORT-01 | **Desktop first** (macOS, Windows, Linux) via Tauri. |
| NFR-PORT-02 | The same UI runs as a **web app** served by a Rust HTTP server, using the same core logic. |
| NFR-PORT-03 | The UI never depends on Tauri APIs directly; it uses the transport-agnostic API client. A shared contract test suite runs against both the Tauri and HTTP adapters. |
| NFR-PORT-04 | The learning core is reusable with replaceable curriculum and exam content. |
| NFR-DEVICE-01 | **Personal devices only.** One OS user account per student; the app does not support several learners sharing one OS account, and does not add its own profile switching or lock in v1. Documented in install instructions. |
| NFR-PRIV-01 | Cloud AI is used only after **explicit, informed consent** that states what is sent, to whom, retention and deletion ([ADR-0014](adr/0014-cloud-ai-consent-gate.md)). Pilot students are adults; consent is the learner's own (GDPR), no guardian step. |
| NFR-PRIV-02 | **No continuous upload** by default. Each AI request sends only the fields listed for that feature in the [AI data inventory](privacy/ai-data-inventory.md); never the whole learner model. |
| NFR-PRIV-03 | Before real student work is uploaded in the pilot, an on-demand privacy and security review covers data sent, access, retention and deletion. |
| NFR-PRIV-04 | The app never writes credentials to its own files or logs. In signed-in-user mode the Copilot runtime manages its own credentials (CLI login store and the SDK `base_directory`); this is stated in the consent/onboarding text. App-managed secrets (later OAuth tokens, BYOK keys) go to the OS keychain. |
| NFR-PRIV-05 | No product telemetry without opt-in. SDK client telemetry is disabled. Pilot usage metrics are local and exported only by explicit learner action. |
| NFR-PRIV-06 | The [AI data inventory](privacy/ai-data-inventory.md) is versioned and is the single source for the consent text. Any change to it bumps the consent version and re-prompts the learner. Payload tests assert each AI request matches it. |
| NFR-SEC-01 | The local web server checks `Host` and `Origin`, requires a per-launch session token, and runs the Copilot client in `ClientMode::Empty` with only our tools ([ADR-0015](adr/0015-web-mode-self-hosted-single-user.md)). |
| NFR-A11Y-01 | Meet Primer's accessibility guidance (WCAG 2.2 AA target): keyboard navigation, focus management, screen reader labels, contrast in both themes. |
| NFR-A11Y-02 | Math is accessible (KaTeX MathML output). |
| NFR-A11Y-03 | Streamed tutor replies are announced through a polite screen-reader live region (announced per completed paragraph, not per token); animations respect `prefers-reduced-motion`; the layout is usable at 200 % zoom. |
| NFR-ERR-01 | Learner-facing error states are explicit and recoverable: Copilot quota/entitlement exhausted, not logged in, network lost mid-stream (keep the partial reply, mark it incomplete, offer retry), provider error, pack load/validation failure. Each is covered by tests using the fake provider. |
| NFR-OFFLINE-01 | Without network, everything except AI works: browse packs, read exercises, reveal authored hints and solutions, record progress, plan. |
| NFR-OFFLINE-02 | AI features degrade with a clear message and fall back to authored hints when available. |
| NFR-PERF-01 | On the **reference laptop** (4-core x86-64 or Apple M1-class CPU, 8 GB RAM, SSD, macOS 14 / Windows 11 / Ubuntu 24.04): cold start to usable UI under 3 s; a 500-exercise pack loads under 1 s. Measured by a benchmark in M2. |
| NFR-WELL-01 | Gamification **and planning** avoid shame and pressure mechanics (no loss messaging, no guilt nudges, realistic plans); RAI review before the pilot. |

## 5. Pilot readiness and success

Pilot students are adults on personal devices with a GitHub Copilot subscription and Copilot CLI login.

| ID | Readiness gate (all required before the pilot) |
|---|---|
| PILOT-01 | Privacy and security review completed and recorded (data sent per the AI data inventory, access, retention, deletion) — required before any real student work is uploaded. |
| PILOT-02 | A real PT teacher spot-checks curated exercises, solutions and hint ladders. |
| PILOT-03 | French translation reviewed by a native speaker. |
| PILOT-04 | Hint-policy evaluation passes ([ADR-0017](adr/0017-hint-and-solution-policy.md)): 0 leaks across ≥ 30 prompts including ≥ 10 adversarial, signed off by Lisa. |
| PILOT-05 | RAI review of gamification and planning wellbeing completed. |
| PILOT-06 | Install, Copilot CLI login and consent instructions tested on the three OSes. |

| ID | Success measure |
|---|---|
| PILOT-M1 | **Perception survey** (start and end of pilot): usefulness of hints, sense of doing the thinking, stress, intention to keep using. |
| PILOT-M2 | **Hint-policy compliance rate**: share of AI hints that respect the level and no-leak rules, from sampled review plus learner reports (FR-TUTOR-14). |
| PILOT-M3 | **Light usage metrics** (local, exported by the learner): active days, exercises opened/completed, hints per exercise by level and provenance, solution reveals, plan adherence. |

## 6. Out of scope / deferred

- Teacher dashboard of student progress.
- Full in-app authoring editor (Later; v1 uses external editor + preview).
- XP/levels, badges, quests (after pilot); leaderboards and social features (after sync and RAI review).
- Learner-data sync (later, via private GitHub repository).
- In-app OAuth sign-in and BYOK (remote and local models) — planned Later epic.
- Relate graph database until a feature needs graph queries ([ADR-0009](adr/0009-defer-relate-graph-db.md)).
- Hosted multi-tenant web service.
- Shared computers / several learners per OS account.
- Choosing snapshot vs mounted-phone capture before the pilot comparison.
- Microsoft/GitHub certifications and other subject extensions.
- Mobile apps.
- AI-written full solutions; automated grading of full written solutions.

## 7. Open questions

1. **Copilot SDK runtime in Tauri bundles**: signed and notarised macOS build with the in-process runtime (hardened runtime / library validation), Windows and Linux builds. Spike exit criterion.
2. **`ClientMode::Empty`**: confirm it exposes no built-in tools when given an `available_tools` allowlist, and that skills/memory/custom agents can be disabled. Spike.
3. **Model availability** for Copilot Free / Education plans and rate limits. Spike.
4. **SDK preview churn**: copilot-sdk 2.0.x is a preview; budget for breaking changes.
5. **Pack licensing defaults** for curated packs (which SPDX licence?).
6. **Minimum OS versions** and whether pilot students' laptops allow installing unsigned/early builds.

## 8. Issue tracking

Milestones: **M1 Walking skeleton** and **M2 Learning core** are internal steps; **v1 Pilot** is the first release to pilot students; **Later** is post-pilot.

| Epic | Area | Milestone |
|---|---|---|
| #20 | Walking skeleton (demo script and exit criteria) | M1 |
| #27 | Look and feel: Primer shell | M1 |
| #21 | Content packs and authoring | M2 / Pilot |
| #22 | Student enrichment overlay | M2 |
| #23 | Learner model and revision planning | M2 |
| #24 | Tutoring and progressive hints | M2 |
| #26 | Internationalisation (EN + FR) | M2 |
| #28 | Web build and server | M2 |
| #25 | Gamification, pilot subset | Pilot |
| #29 | Capture pilot | Pilot |
| #39 | Gamification after pilot | Later |
| #40 | In-app sign-in and BYOK (remote and local models) | Later |
| #41 | Full in-app authoring editor | Later |

M1 issues: #1–#17, #30–#32 (#18 closed). M2: #33 (FR-TUTOR-12), #34 (validator), #36 (NFR-PERF-01 benchmark). Pilot: #19 (RAI, NFR-WELL-01), #35 (FR-AUTHOR-01/02), #37 (PILOT-01..06), #38 (PILOT-M1..M3).
