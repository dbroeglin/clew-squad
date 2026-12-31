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
- **Failing checks:** Do not merge a PR while any check is failing or pending. The *Main PR gates* ruleset requires `Checks (ubuntu-24.04)` and `Requirement IDs cited`; reviewers and agents apply the rule to the other checks. `Checks (ubuntu-24.04)` reports on every PR; a PR that changes only Markdown, `docs/`, `.squad/`, `.github/agents/` or `.github/skills/` passes it in seconds without building. Fix the failure, or record in the PR why a check is unrelated and get the reviewer's agreement first.

These are team practices; this document does not configure or enforce GitHub settings.

## Releases and hotfixes

Use an annotated `vX.Y.Z` tag on the exact validated release commit. Fix forward through `main` when it can ship. If the released pilot needs a patch and `main` cannot ship, branch from the shipped tag (`hotfix/<slug>`), review and validate the fix, tag a new patch release, and bring the fix back to `main`. Use a temporary `release/X.Y` branch only if pilot stabilization or maintenance must continue separately from `main`.

