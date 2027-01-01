# Git workflow

## Branches and worktrees

`main` is the only permanent branch. Keep it releasable. Start each task from current `main` and integrate back into `main` after review.

- Use `squad/<issue-number>-<kebab-case-slug>` for issue work and `work/<kebab-case-slug>` when there is no issue.
- Give each concurrent task its own branch and Git worktree. Keep the primary checkout on `main` and do not reuse another contributor’s worktree. After integration, remove your clean worktree and delete its branch.

## Commits and integration

Commit coherent, tested milestones that are useful to review or revert independently. Stage only related changes, including their tests and docs. Use an imperative `type(scope): summary` subject, such as `feat(tutor): add progressive hints`, and add context or an issue reference when useful. Preserve applicable attribution and session trailers, including `Co-authored-by: Copilot <223556219+Copilot@users.noreply.github.com>` and `Copilot-Session: <session-id>` for Copilot commits.

Fold incidental fixups into the relevant milestone only while the branch is private and unshared. Once pushed or otherwise shared, add a focused follow-up commit instead of rebasing, amending, or force-pushing the branch.

When GitHub is in use, open a PR against `main` and use a **merge commit** after review. Keep meaningful milestone commits intact. Squash only as an explicit exception agreed with the reviewer and documented in the PR; retain applicable trailers.

## Review and checks

- **Local only:** A second reviewer reviews the branch diff and commit range. Record the reviewed tip, validation commands and results, and any gaps in the review handoff. Integrate with a local merge commit (`--no-ff`) after approval. Revalidate changes made during integration.
- **After GitHub setup:** Keep the second review and record validation in the PR. Run `scripts/check.sh` before opening or updating a PR; CI runs the same script (see the [README](../../README.md#continuous-integration)). Validate desktop packaging and run a smoke test before a pilot release.
- **Copilot code review:** Every PR also gets a GitHub Copilot code review before merge. It adds to the second review; it does not replace it.
  1. Run `scripts/check.sh` locally, then open the PR.
  2. Request the review with `gh pr edit <N> --add-reviewer @copilot`. Re-request it after significant pushes.
  3. Wait for the review. Handle every Copilot comment: fix it, or reply in the thread explaining why not. Then resolve the thread. Read threads with the `reviewThreads` field and resolve them with the `resolveReviewThread` mutation through `gh api graphql`. Record the outcome in the PR.
  4. Merge (merge commit) only when CI passes and no review thread is unresolved.
- **Required checks:** The `Main PR gates` GitHub ruleset requires a PR to merge into `main` and requires `Checks (ubuntu-24.04)`, `Requirement IDs cited`, and `Dependency audit` from GitHub Actions. They report on every PR, including docs-only changes. Dependabot is exempt from the PR body requirement, not the check itself. GitHub does not require an approving review; the repository owner retains administrator bypass.
- **Other checks:** Do not merge while another check is failing or pending. Fix the failure, or record why the check is unrelated in the PR and get the reviewer's agreement first.
- **Code scanning:** CodeQL advanced setup ([`codeql.yml`](../../.github/workflows/codeql.yml)) scans Rust, JavaScript/TypeScript and GitHub Actions with the default query suite, on pull requests, pushes to `main` and a weekly schedule. Pull requests that change only Markdown files skip it. It is not a required merge check.

## Releases and hotfixes

Use an annotated `vX.Y.Z` tag on the exact validated release commit. Fix forward through `main` when it can ship. If the released pilot needs a patch and `main` cannot ship, branch from the shipped tag (`hotfix/<slug>`), review and validate the fix, tag a new patch release, and bring the fix back to `main`. Use a temporary `release/X.Y` branch only if pilot stabilization or maintenance must continue separately from `main`.
