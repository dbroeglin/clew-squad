# Clew

Clew is a desktop-first tutor and revision planner for French Prépa PT.
See the [architecture overview](docs/architecture.md) for the application boundaries.

## Building locally

Install [rustup](https://rustup.rs/) and put its `cargo` and `rustc` shims before
any system Rust installation on your `PATH`. From the repository root, check
that `cargo --version` matches `rust-toolchain.toml` before building.

```sh
cargo --version
cargo build
cargo test
```

For the UI, install [Node.js](https://nodejs.org/) 22.13 or newer. pnpm comes
from Corepack, which reads the version pinned in `ui/package.json`
(`packageManager`). The Corepack bundled with Node 22.x cannot verify current
npm registry signatures and fails with `Cannot find matching keyid`, so install
Corepack 0.34.6 first, as CI does (Corepack 0.35 and later need Node 22.22.2
or newer):

```sh
npm install --global corepack@0.34.6
corepack enable pnpm
cd ui
pnpm --version   # 10.32.1, from packageManager
pnpm install
pnpm lint
pnpm build
pnpm test
```

`pnpm build` first runs `pnpm check:i18n`, which fails if a UI string is missing
in English or French ([i18n guidelines](docs/engineering/i18n.md)). Run
`pnpm dev:mock` from `ui/` to preview the UI in a regular browser without the server.

To open the same UI in the desktop app (NFR-PORT-01), install the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS,
then run `pnpm tauri dev` from `ui/`. Desktop dev binds Vite to `127.0.0.1:1420`
and loads CSS as local stylesheets. See [Desktop CSP and styling](docs/architecture.md#desktop-csp-and-styling)
for the policy, styling rules and console smoke check.

Run `VITE_CLEW_MOCK=true pnpm tauri dev` from `ui/` to preview the sample
exercise in the desktop app without a backend. The mock opt-in is ignored by
static and release builds.

For a Rust-only debug build without the dev server, first run `pnpm build` in
`ui/`, then run `cargo run -p clew-desktop --features custom-protocol` from the
repository root.

To open the UI in web mode (FR-WEB-01), run `pnpm build` in `ui/`, then
`cargo run -p clew-server` from the repository root and open the printed URL.
The server listens on `127.0.0.1` only (ADR-0015). The URL carries a per-launch
token that the browser exchanges for a session cookie, so open the URL printed
by the current run.

Both apps load the sample pack in `packs/sample-pt` and keep learner data in
the folders listed in [architecture §6](docs/architecture.md#6-data-locations).
Set `CLEW_DATA_DIR` (desktop) or pass `--data-dir` (server) to start from an
empty data folder. For the simulated interruption demo, set
`VITE_CLEW_SIMULATED_AI=true` when building the UI or starting desktop dev,
and launch the shell with `CLEW_FAKE_AI=network-loss`. Grant consent in
Cloud AI settings, then finish the authored hint ladder to see the simulated
AI action. The default UI build does not expose that action.

## Core API contracts

From the repository root, regenerate the TypeScript DTOs after changing the
Rust DTOs. Use `--check` to verify the checked-in output without rewriting it:

```sh
cargo run --locked -p clew-core --features typegen --example export_api_types
cargo run --locked -p clew-core --features typegen --example export_api_types -- --check
pnpm --dir ui test
```

The [adapter contract](docs/architecture.md#8-contract-tests-and-local-server-hardening)
describes stream behavior and how each adapter registers the shared suite.
`pnpm test` builds and starts a scripted `clew-server` (`cargo` must be on
`PATH`) and runs the suite against the HTTP adapter. It also builds the
`contract_desktop` example, which runs the suite in a hidden desktop window
against the Tauri adapter, so it needs the Tauri prerequisites (and a display,
such as `xvfb-run`, on Linux). Set `CLEW_CONTRACT_VISIBLE=1` and run
`cargo run -p clew-desktop --features contract-tests --example contract_desktop`
after `pnpm test` to watch the suite and a streamed hint in the window.

## Validate before you push

`scripts/check.sh` (or `scripts/check.ps1` on Windows) runs every check CI
runs: `cargo fmt`, `cargo clippy -D warnings`, `cargo test`, the DTO `--check`
above, and, in `ui/`, the i18n key check, ESLint, `tsc`, `pnpm test` and the Vite
build. It stops if `cargo` is not the rustup toolchain pinned in
`rust-toolchain.toml` (for example, Homebrew's `rust` formula shadowing rustup;
run `brew uninstall rust`).

```sh
scripts/check.sh          # everything (about 20 s warm; several minutes cold)
scripts/check.sh --fast   # only Rust and/or UI, based on files changed since origin/main
```

To run the fast check before every push, opt in to the repository hooks once:

```sh
git config core.hooksPath .githooks
```

## Continuous integration

- [CI](.github/workflows/ci.yml) runs `scripts/check.sh` on Linux for every
  pull request, and on macOS, Windows and Linux for pushes to `main`, nightly
  and on demand. It uses Node.js 22.13, the minimum in `ui/package.json`.
  Docs-only changes skip CI on pushes to `main`, not on pull requests. Its
  *Dependency audit* job runs `cargo deny check` ([`deny.toml`](deny.toml)) and
  `pnpm audit --audit-level high`.
- [PR requirements](.github/workflows/pr-requirements.yml) fails unless the PR
  description cites a requirement ID or says *Engineering enabler*
  ([requirements workflow](docs/engineering/requirements-workflow.md)).
- [Docs](.github/workflows/docs.yml) checks repository-relative Markdown links
  when Markdown changes.
- Dependabot proposes grouped weekly updates for Cargo, `ui/` and GitHub
  Actions.

GitHub requires the Linux build/test and PR requirements checks to
pass before merging to `main` ([Git workflow](docs/engineering/git-workflow.md#review-and-checks)).
