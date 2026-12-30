# Testing gates and CI (#17)

**By:** Chevreuse (Engineering Enablement), decisions confirmed by Dominique Broeglin, 2026-12-30

- `scripts/check.sh` (mirror `scripts/check.ps1`) is the single gate. Agents run `--fast` before each commit and the full script before opening or updating a PR. CI runs the same script, so new test kinds (e2e, Tauri bundle/smoke) are added to the script, not only to CI.
- CI runs on Linux for pull requests; macOS, Windows and Linux run on pushes to `main`, nightly and on demand.
- No required checks (private repo on the Free plan). Team rule: do not merge a PR with failing or pending checks (`docs/engineering/git-workflow.md`).
- Every PR description must cite a requirement ID (`FR-*`, `NFR-*`, `POL-*`, `PILOT-*`) or say *Engineering enabler*; a failing check enforces it. Dependabot PRs are exempt.
- Dependency gates: `cargo deny` (`deny.toml`; new licenses need an explicit allowlist edit) and `pnpm audit --audit-level high`. Dependabot: weekly grouped updates for Cargo, `ui/` and Actions.
- CodeQL is not added: code scanning needs GitHub Code Security on a private repo. Revisit if the repo becomes public or the plan changes.
- Coverage is deferred. UI lint (ESLint + Prettier) is left to #30: ESLint 10 needs Node 22.13+, above the current 22.12 minimum.
- `cargo` must be the rustup toolchain pinned in `rust-toolchain.toml`; the script stops otherwise rather than working around it.
- Optional pre-push hook: `git config core.hooksPath .githooks`.
