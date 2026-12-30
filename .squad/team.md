# Squad Team

> A desktop-first tutor and revision planner for French Prépa PT.

## Coordinator

| Name | Role | Notes |
|------|------|-------|
| Squad | Coordinator | Routes work, enforces handoffs and reviewer gates. |

## Members

| Name | Role | Charter | Status |
|------|------|---------|--------|
| Kaveh | Architect | `.squad/agents/kaveh/charter.md` | ✅ Active |
| Chiori | Desktop UX Engineer | `.squad/agents/chiori/charter.md` | ✅ Active |
| Xilonen | Capture Engineer | `.squad/agents/xilonen/charter.md` | ✅ Active |
| Lisa | Tutoring & Curriculum Engineer | `.squad/agents/lisa/charter.md` | ✅ Active |
| Sucrose | AI & Evaluation Engineer | `.squad/agents/sucrose/charter.md` | ✅ Active |
| Chevreuse | Engineering Enablement / SDLC Engineer | `.squad/agents/chevreuse/charter.md` | ✅ Active |
| Nahida | Product & Requirements Analyst | `.squad/agents/nahida/charter.md` | ✅ Active |
| Scribe | Decision Merger | `.squad/agents/scribe/charter.md` | 📋 Silent |
| Ralph | Work Monitor | `.squad/agents/ralph/charter.md` | 🔄 Monitor |
| Rai | RAI Reviewer | `.squad/agents/rai/charter.md` | 🛡️ RAI |
| Fact Checker | Devil's Advocate & Verification Agent | `.squad/agents/fact-checker/charter.md` | 🔍 Verifier |

## Coding Agent

<!-- copilot-auto-assign: false -->

| Name | Role | Charter | Status |
|------|------|---------|--------|
| @copilot | Coding Agent | — | 🤖 Coding Agent |

### Capabilities

**🟢 Good fit — auto-route when enabled:**
- Bug fixes with clear reproduction steps
- Test coverage (adding missing tests, fixing flaky tests)
- Lint/format fixes and code style cleanup
- Dependency updates and version bumps
- Small isolated features with clear specs
- Boilerplate/scaffolding generation
- Documentation fixes and README updates

**🟡 Needs review — route to @copilot but flag for squad member PR review:**
- Medium features with clear specs and acceptance criteria
- Refactoring with existing test coverage
- API endpoint additions following established patterns
- Migration scripts with well-defined schemas

**🔴 Not suitable — route to squad member instead:**
- Architecture decisions and system design
- Multi-system integration requiring coordination
- Ambiguous requirements needing clarification
- Security-critical changes (auth, encryption, access control)
- Performance-critical paths requiring benchmarking
- Changes requiring cross-team discussion

## Project Context

- **Project:** clew-squad
- **Owner:** Dominique Broeglin
- **Created:** 2026-12-26
- **Team confirmed:** 2026-12-30T13:43:47.217+01:00
- **Learners:** Second-year French Prépa PT students after PTSI, studying mathematics, physics, and engineering sciences and preparing for exams.
- **Product:** Guide students through written exercises with progressive hints; help them plan learning and revision. Accept student- and teacher-supplied materials alongside curated PT exercises.
- **Stack:** Rust/Tauri and TypeScript, desktop first. Keep the TypeScript UI portable to the web and the learning core reusable with replaceable curriculum and exam content. Microsoft/GitHub certifications and subject-specific capabilities are later extensions, not pilot scope.

### Private Pilot Agreements

- Compare student-triggered snapshots as the baseline with mounted-phone live capture in a small private pilot. Do not select either as the final mode before comparing them.
- Cloud AI requires explicit consent. Before uploading real student work, request an on-demand privacy and security review covering what is sent, who can access it, retention, and deletion. No continuous upload by default.
- Recommend a real PT teacher spot-check the curated exercises, solutions, and hints before the pilot.
