# Testing gates and CI (#17)

**By:** Chevreuse (Engineering Enablement), decisions confirmed by Dominique Broeglin, 2026-12-30

- `scripts/check.sh` (mirror `scripts/check.ps1`) is the single gate. Agents run `--fast` before each commit and the full script before opening or updating a PR. CI runs the same script, so new test kinds (e2e, Tauri bundle/smoke) are added to the script, not only to CI.
- CI runs on Linux for pull requests; macOS, Windows and Linux run on pushes to `main`, nightly and on demand.
- The public repository's `Main PR gates` ruleset requires PRs and the Linux build/test and PR requirements checks on `main`, including docs-only PRs. No approval is required by GitHub; the owner retains bypass. The dependency audit is not required by GitHub because it already fails on `main`; the team still reviews non-required checks (`docs/engineering/git-workflow.md`).
- Every PR description must cite a requirement ID (`FR-*`, `NFR-*`, `POL-*`, `PILOT-*`) or say *Engineering enabler*; a failing check enforces it. Dependabot PRs are exempt.
- Dependency gates: `cargo deny` (`deny.toml`; new licenses need an explicit allowlist edit) and `pnpm audit --audit-level high`. Dependabot: weekly grouped updates for Cargo, `ui/` and Actions.
- CodeQL default setup is enabled on the public repository for Rust, JavaScript/TypeScript and GitHub Actions. It uses the default query suite and is not required for merge.
- Coverage is deferred. ESLint (from #49) runs in `scripts/check.sh`; Prettier is left to #30.
- `cargo` must be the rustup toolchain pinned in `rust-toolchain.toml`; the script stops otherwise rather than working around it.
- Optional pre-push hook: `git config core.hooksPath .githooks`.
