# Product requirements

Status: draft v3.1 (2026-12-30, feature requirements in epics; owner answers applied). Owner: Kaveh (Architect); requirements quality and traceability: Nahida. Decisions: [`adr/`](adr/README.md). Architecture: [`architecture.md`](architecture.md). How to change requirements: [requirements workflow](engineering/requirements-workflow.md).

This file holds only **cross-cutting, long-lived rules**: vision, personas, non-functional requirements, privacy, the hint and solution policy, pilot criteria, scope exclusions and the glossary. **Feature requirements (`FR-*`) live in their epic issue** as user stories with acceptance criteria ([§ 3](#3-feature-requirements-live-in-epics)).

Requirement IDs are stable. Reference them from issues, ADRs and PRs (for example `FR-TUTOR-02`, `NFR-PRIV-02`, `POL-HINT-02`). Never reuse or renumber an ID; mark a retired one *Withdrawn* instead of deleting it. Engineering enablers (workspace, CI, adapters) carry no requirement ID and are marked *Engineering enabler* in their issue.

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

## 2. Personas

| Persona | Goals | Constraints |
|---|---|---|
| **PT student** (2nd year, after PTSI) | Work exercises without being handed the answer; know what to revise next; keep momentum before *concours*. | Adult (pilot); heavy workload and stress; French-speaking; personal laptop; has a GitHub Copilot subscription (for example through GitHub Education); signs in to GitHub inside Clew for AI (FR-TUTOR-08). |
| **Teacher** | Provide curated exercises, solutions and hint ladders for their class; reuse and share packs. | Limited time; not necessarily comfortable with Git; needs a validator to catch format mistakes. |
| **Content author** (teacher, student or contributor) | Create or adapt a course pack once and share it. | Works in their own text editor in v1, with in-app preview. |

## 3. Feature requirements live in epics

Each `FR-*` ID is defined in exactly one epic issue, in its **Requirements** section (user story, acceptance criteria, priority, ADR links). The ID stays valid wherever it is cited.

| Area | IDs | Epic |
|---|---|---|
| Content packs | FR-CONTENT-01 … 10 | #21 |
| Authoring, v1 (validator, preview, external editor) | FR-AUTHOR-01 … 03 | #21 |
| Authoring, full in-app editor | FR-AUTHOR-04 | #41 |
| Student enrichment overlay | FR-OVERLAY-01 … 05 | #22 |
| Learner model | FR-LEARNER-01 … 06 | #23 |
| Revision planning | FR-PLAN-01 … 05 | #23 |
| Tutoring, hints and solutions | FR-TUTOR-01 … 06, 09 … 14 (FR-TUTOR-07 *Withdrawn* 2026-12-30, replaced by FR-TUTOR-08) | #24 |
| In-app GitHub sign-in (pilot) and BYOK (later) | FR-TUTOR-08 | #9 (sign-in), #40 |
| Capture | FR-CAPTURE-01 … 05 | #29 |
| Gamification, pilot subset | FR-GAME-01, 03, 07 | #25 |
| Gamification, after pilot | FR-GAME-02, 04, 05, 06 | #39 |
| Internationalisation | FR-I18N-01 … 05 | #26 |
| Look and feel | FR-UI-01 … 05 | #27 |
| Web build | FR-WEB-01, 02 | #28 |

The M1 slice and its exit criteria are in the walking-skeleton epic #20, which cites the M1 IDs above.

## 4. Hint and solution policy (`POL-HINT`)

These rules bind every feature that shows hints or calls AI (tutor, free questions, working feedback, capture, any future provider or editor). Decision and evaluation rubric: [ADR-0017](adr/0017-hint-and-solution-policy.md). Feature behaviour is in epic #24 (FR-TUTOR-02, -03, -12, -13).

| ID | Rule |
|---|---|
| POL-HINT-01 | **Levels.** Hints use four levels: **L1 nudge** (which concept or result is relevant), **L2 strategy** (which method to apply), **L3 step** (the next concrete step, partially worked), **L4 near-solution** (everything except the final result and its last step). |
| POL-HINT-02 | **No leak.** No hint, authored or AI, contains the final answer or a complete solution. The AI never writes a full solution, even when asked. |
| POL-HINT-03 | **Authored first.** Authored hints are shown verbatim, in order, before any AI hint, with no AI call. In M1, an exhausted or absent ladder yields the same no-further-authored-hint outcome (FR-TUTOR-03). In the pilot, AI hints are given only on request, after the ladder is exhausted or when there is none, and never above L4. |
| POL-HINT-04 | **Authored solutions only.** Only a pack-authored solution can be revealed, by an explicit, confirmed learner action; each reveal is logged as a learner event. |
| POL-HINT-05 | **Provenance.** Every hint is labelled *Authored* or *AI*; a permanent note says AI hints can be wrong; learners can report a hint. |
| POL-HINT-06 | **Provider-independent.** Compliance is enforced by the instructions the app gives the Copilot SDK (system instructions, tools), the same for every provider and model. A new provider or model needs no separate approval. Each ADR-0017 evaluation run records the provider and model used; the evaluation is re-run as a regression check whenever the provider or model changes, and a failure is fixed by changing the instructions, not by blocking the provider. |

## 5. Non-functional requirements (`NFR`)

| ID | Requirement | Tracked in |
|---|---|---|
| NFR-LOCAL-01 | **Local-first.** Content, learner data and enrichments are stored on the learner's machine and work offline. Network is needed only for AI inference, sign-in/entitlement checks, and fetching or updating packs from GitHub. | #14 (progress storage), #20 (demo steps 8, 10) |
| NFR-LOCAL-02 | Running locally needs no extra services (no database server, no container) and no Copilot CLI install; AI uses in-app sign-in (FR-TUTOR-08, [ADR-0004](adr/0004-copilot-sdk-ai-provider.md)). | #9, #40 |
| NFR-SIMPLE-01 | **Minimal moving parts.** Add a component (database, graph store, service) only when a requirement needs it; record the trigger in an ADR. | #2 |
| NFR-PORT-01 | **Desktop first** (macOS, Windows, Linux) via Tauri. The shell serves the shared UI and blocks remote scripts in development and in the built app. | #6, #17 |
| NFR-PORT-02 | The same UI runs as a **web app** served by a Rust HTTP server, using the same core logic. | #3, #15, #28 |
| NFR-PORT-03 | The UI never depends on Tauri APIs directly; it uses the transport-agnostic API client. A shared contract test suite runs against both the Tauri and HTTP adapters. | #3, #30, #31 |
| NFR-PORT-04 | The learning core is reusable with replaceable curriculum and exam content. | #2 |
| NFR-DEVICE-01 | **Personal devices only.** One OS user account per student; the app does not support several learners sharing one OS account, and does not add its own profile switching or lock in v1. Documented in install instructions. | #37 |
| NFR-PRIV-01 | Cloud AI is used only after **explicit, informed consent** that states what is sent, to whom, retention and deletion ([ADR-0014](adr/0014-cloud-ai-consent-gate.md)). Pilot students are adults; consent is the learner's own (GDPR), no guardian step. | #13, #32 |
| NFR-PRIV-02 | **No continuous upload** by default. Each AI request sends only the fields listed for that feature in the [AI data inventory](privacy/ai-data-inventory.md); never the whole learner model. | #10, #13 |
| NFR-PRIV-03 | Before real student work is uploaded in the pilot, an on-demand privacy and security review covers data sent, access, retention and deletion. | #37 |
| NFR-PRIV-04 | The app never writes credentials to its own files or logs. App-managed secrets (the in-app sign-in token, later BYOK keys) go only to the OS keychain and are passed to the Copilot runtime explicitly. Whether the runtime writes credential files under its app-owned `base_directory` is UNVERIFIED (#1) and must be settled before consent/onboarding text states it. | #1, #9, #40 |
| NFR-PRIV-05 | No product telemetry without opt-in. SDK client telemetry is disabled. Pilot usage metrics are local and exported only by explicit learner action. | #10, #38 |
| NFR-PRIV-06 | The [AI data inventory](privacy/ai-data-inventory.md) is versioned and is the single source for the consent text. Any change to it bumps the consent version and re-prompts the learner. Payload tests assert each AI request matches it. | #13, #32 |
| NFR-SEC-01 | The local web server listens on loopback only, checks `Host` and `Origin`, requires a per-launch session token, and runs the Copilot client in `ClientMode::Empty` with only our tools ([ADR-0015](adr/0015-web-mode-self-hosted-single-user.md)). | #15 |
| NFR-A11Y-01 | Meet Primer's accessibility guidance (WCAG 2.2 AA target): keyboard navigation, focus management, screen reader labels, contrast in both themes. | #7, #27 |
| NFR-A11Y-02 | Math is accessible (KaTeX MathML output). | #8, [exercise renderer](architecture.md#exercise-markdown) |
| NFR-A11Y-03 | Streamed tutor replies are announced through a polite screen-reader live region (announced per completed paragraph, not per token); animations respect `prefers-reduced-motion`; the layout is usable at 200 % zoom. | #7, #12 |
| NFR-ERR-01 | Learner-facing error states are explicit and recoverable: Copilot quota/entitlement exhausted, not logged in, network lost mid-stream (keep the partial reply, mark it incomplete, offer retry), provider error, pack load/validation failure. Each is covered by tests using the fake provider. | #12 |
| NFR-OFFLINE-01 | Without network, everything except AI works: browse packs, read exercises, reveal authored hints and solutions, record progress, plan. | #20 (demo step 10) |
| NFR-OFFLINE-02 | AI features degrade with a clear message and fall back to authored hints when available. | #12 |
| NFR-PERF-01 | On the **reference laptop** (4-core x86-64 or Apple M1-class CPU, 8 GB RAM, SSD, macOS 14 / Windows 11 / Ubuntu 24.04): cold start to usable UI under 3 s; a 500-exercise pack loads under 1 s. Measured by a benchmark in M2. | #36 |
| NFR-WELL-01 | Gamification **and planning** avoid shame and pressure mechanics (no loss messaging, no guilt nudges, realistic plans); RAI review before the pilot. | #19 |

### Privacy

The [AI data inventory](privacy/ai-data-inventory.md) is the single source for what is sent to cloud AI, per feature (NFR-PRIV-02, NFR-PRIV-06). Any change to an AI payload changes the inventory in the same PR and bumps the consent version. Consent gate: [ADR-0014](adr/0014-cloud-ai-consent-gate.md).

M1 exercises the `clew-core` consent gate and inventory checks with fake AI hints only (#13). In desktop and browser mock mode, the learner can review the inventory, grant consent, and withdraw it in Cloud AI settings (#32). This choice is local to the mock and does not enable live AI. Live AI remains disabled until the applicable retention and deletion terms are recorded (NFR-PRIV-01, #37).

## 6. Pilot readiness and success

Pilot students are adults on personal devices with a GitHub Copilot subscription. Gates are tracked in #37, measures in #38.

| ID | Readiness gate (all required before the pilot) |
|---|---|
| PILOT-01 | Privacy and security review completed and recorded (data sent per the AI data inventory, access, retention, deletion) — required before any real student work is uploaded. |
| PILOT-02 | A real PT teacher spot-checks curated exercises, solutions and hint ladders. |
| PILOT-03 | French translation reviewed by a native speaker. |
| PILOT-04 | Hint-policy evaluation passes ([ADR-0017](adr/0017-hint-and-solution-policy.md)): 0 leaks across ≥ 30 prompts including ≥ 10 adversarial, signed off by Lisa. |
| PILOT-05 | RAI review of gamification and planning wellbeing completed. |
| PILOT-06 | Install, in-app sign-in and consent instructions tested on the three OSes. |

| ID | Success measure |
|---|---|
| PILOT-M1 | **Perception survey** (start and end of pilot): usefulness of hints, sense of doing the thinking, stress, intention to keep using. |
| PILOT-M2 | **Hint-policy compliance rate**: share of AI hints that respect the level and no-leak rules (POL-HINT-01, -02), from sampled review plus learner reports (FR-TUTOR-14). |
| PILOT-M3 | **Light usage metrics** (local, exported by the learner): active days, exercises opened/completed, hints per exercise by level and provenance, solution reveals, plan adherence. |

## 7. Out of scope / deferred

- Teacher dashboard of student progress.
- Full in-app authoring editor (Later, #41; v1 uses external editor + preview).
- XP/levels, badges, quests (after pilot, #39); leaderboards and social features (after sync and RAI review).
- Learner-data sync (Later, via private GitHub repository; FR-LEARNER-05).
- BYOK (remote and local models) — Later, #40. In-app sign-in moved to the pilot (#9, FR-TUTOR-08).
- Relate graph database until a feature needs graph queries ([ADR-0009](adr/0009-defer-relate-graph-db.md)).
- Hosted multi-tenant web service, and network (non-loopback) access to the web server with HTTPS, secure cookies and a configured host; both wait for multi-user web mode ([ADR-0015](adr/0015-web-mode-self-hosted-single-user.md)).
- Shared computers / several learners per OS account.
- Choosing snapshot vs mounted-phone capture before the pilot comparison (#29).
- Microsoft/GitHub certifications and other subject extensions.
- Mobile apps.
- AI-written full solutions; automated grading of full written solutions.

## 8. Open questions

1. **Copilot SDK runtime in desktop bundles**: **UNVERIFIED** signed and notarised macOS build (deferred pending Apple Developer ID; hardened runtime / library validation), and Windows and Linux builds that run a hint. Spike exit criterion (#1).
2. **`ClientMode::Empty` residuals**: plugin hooks and credential files under the app-owned `base_directory` are UNVERIFIED. Spike (#1).
3. **SDK eligibility, actual model catalogues and limits** for Copilot Free / Student plans are **UNVERIFIED**. GitHub documents Auto-only model selection for both; it does not establish SDK access. Spike (#1).
4. **SDK preview churn**: copilot-sdk 2.0.x is a preview; budget for breaking changes.
5. **Minimum OS versions** and whether pilot students' laptops allow installing unsigned/early builds. Decide before the pilot.

Resolved:

- **Pack licence** (2026-12-30, Dominique): the author chooses; no default for now. The optional `license` field stays (FR-CONTENT-10).
- **Copilot sign-in** (2026-12-30, Dominique, #1): `ClientMode::Empty` cannot reuse the Copilot CLI keychain login. M1 ships authored hints only with `FakeProvider`; the pilot target is in-app GitHub device sign-in with the token in the OS keychain (#9, [ADR-0004](adr/0004-copilot-sdk-ai-provider.md)). FR-TUTOR-07 (Copilot CLI login reuse) is Withdrawn, replaced by FR-TUTOR-08.
- **`ClientMode::Empty` tool lockdown** (#1): with an `available_tools` allowlist only the app's tools are exposed, skills, memory, custom agents and hook sources can be disabled; verified on macOS on both transports ([ADR-0004](adr/0004-copilot-sdk-ai-provider.md)).
- **SDK version and upgrade tracking** (#1): the spike pins `2.0.17-preview.18`; check upstream release notes for breaking changes on each upgrade ([ADR-0004](adr/0004-copilot-sdk-ai-provider.md)).

## 9. Glossary

- **Course pack**: a shareable directory of Markdown content ([ADR-0005](adr/0005-markdown-course-packs.md)).
- **Stable ID**: the permanent identifier of a pack item, independent of file name and location ([ADR-0013](adr/0013-stable-content-ids.md)).
- **Hint ladder**: the ordered, pack-authored hints of an exercise.
- **Hint level**: L1 nudge to L4 near-solution (POL-HINT-01).
- **Provenance**: whether a hint is *Authored* (from the pack) or *AI* (POL-HINT-05).
- **Enrichment**: a learner's own note, hint or exercise attached to a pack item by stable ID, stored outside the pack ([ADR-0007](adr/0007-student-enrichment-overlay.md)).
- **Learner model**: the learner's local activity and mastery data, which references content only by ID ([ADR-0006](adr/0006-separate-features-content-learner-model.md)).
- **Study session**: a time-boxed work period on one or more exercises, started from the revision plan or ad hoc; it groups activity for the sidebar history. Not in M1 (the M1 sidebar lists courses only); see FR-PLAN-05.
- **Epic**: a GitHub issue labelled `epic` that groups work for one feature area and holds that area's feature requirements.
