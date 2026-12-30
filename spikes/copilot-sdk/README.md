# Copilot SDK v2 spike

Standalone Rust probe for [#1](https://github.com/dbroeglin/clew-squad/issues/1) and
[ADR-0004](../../docs/adr/0004-copilot-sdk-ai-provider.md). It sends only a fixed,
synthetic exercise to Copilot. Do not supply real student data.

From this directory, using Rust 1.94 or later (the first build embeds the
runtime and takes several minutes):

```sh
env -u COPILOT_CLI_PATH -u COPILOT_GITHUB_TOKEN -u GH_TOKEN -u GITHUB_TOKEN cargo test --locked -- --test-threads=1
env -u COPILOT_CLI_PATH -u COPILOT_GITHUB_TOKEN -u GH_TOKEN -u GITHUB_TOKEN cargo run --locked
env -u COPILOT_CLI_PATH -u COPILOT_GITHUB_TOKEN -u GH_TOKEN -u GITHUB_TOKEN CLEW_SPIKE_TRANSPORT=stdio cargo run --locked
```

Every client uses `ClientMode::Empty` with a fresh, app-owned `base_directory`.
Empty mode disables the OS keychain, so the Copilot CLI login is **not** reused
(ADR-0004). The live run is authenticated only when a GitHub token is passed
explicitly in `CLEW_SPIKE_GITHUB_TOKEN`, standing in for the planned in-app
sign-in token. Never commit or log it. Without it, the run reports
`Authenticated: false` and stops before any inference.

Tests (no inference; both transports unless noted):

- `empty_mode_exposes_only_the_allowlist`: the runtime's model-facing tool
  inventory is exactly the one allowed host tool.
- `user_hooks_do_not_run`: a harmless `sessionStart` hook in
  `$COPILOT_HOME/hooks/` and `settings.json` does not run with Clew's session
  options. Control: the same hook in an explicit hook directory does run.
- `session_create_disables_hook_sources`: captures the `session.create` request
  over an in-memory transport and checks `hooks.enableHostHooks`,
  `hooks.enableRepositoryHooks` and `enableConfigDiscovery` are `false`.
- Four unit tests: a reply counts as complete only with nonempty streamed
  deltas, a final `assistant.message`, and a `session.idle` that was not aborted.

`CLEW_SPIKE_TRANSPORT` selects `in-process` (default) or `stdio`; there is no
automatic fallback. The marker tool is a declaration only; all tool permissions
are denied. Each session gets a new empty working directory.

The spike is not a distributable bundle. Any distribution must ship the
unmodified runtime with the [GitHub Copilot CLI License](https://github.com/github/copilot-cli/blob/main/LICENSE.md),
and retain the SDK's MIT notice. Review the
[SDK release notes](https://github.com/microsoft/copilot-sdk/releases) with each
pin update and rerun these checks.
