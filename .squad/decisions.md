# Squad Decisions

## Active Decisions

- 2026-12-31, Dominique: every PR gets a GitHub Copilot code review before merge (`gh pr edit <N> --add-reviewer @copilot`; re-request after significant pushes). It adds to the second review and does not replace it. Every comment is fixed or answered in its thread, then the thread is resolved, and the outcome is recorded in the PR. Merge (merge commit) only with green CI and no unresolved threads; GitHub now enforces thread resolution through the 'Main PR gates' ruleset. Process: docs/engineering/git-workflow.md 'Review and checks'.

## Governance

- All meaningful changes require team consensus
- Document architectural decisions here
- Keep history focused on work, decisions focused on direction
