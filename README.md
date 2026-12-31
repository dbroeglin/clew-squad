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
`pnpm dev` from `ui/` to preview the UI in a regular browser.

To open the same UI in the desktop app (NFR-PORT-01), install the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS,
then run `pnpm tauri dev` from `ui/`. Desktop dev binds Vite to `127.0.0.1:1420`
and uses full-page reloads in place of React Fast Refresh, whose inline script
would be blocked by the desktop content security policy.

For a Rust-only debug build without the dev server, first run `pnpm build` in
`ui/`, then run `cargo run -p clew-desktop --features custom-protocol` from the
repository root.

To open the UI in web mode (FR-WEB-01), run `pnpm build` in `ui/`, then
`cargo run -p clew-server` from the repository root and open the printed URL.
The server listens on `127.0.0.1` only (ADR-0015). The URL carries a per-launch
token that the browser exchanges for a session cookie, so open the URL printed
by the current run. Until the M1 core service lands, API calls return an
`internal` error.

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

## Continuous integration

[CI](.github/workflows/ci.yml) runs on every pull request on macOS, Windows and
Linux with Node.js 22.13. It runs `cargo fmt --all --check`,
`cargo clippy --workspace --all-targets --features clew-core/typegen --locked -- -D warnings`,
`cargo test`, the DTO `--check` above, and, in `ui/`, `pnpm check:i18n`,
`pnpm lint`, `pnpm exec tsc --noEmit`, `pnpm build` and `pnpm test`.
`rust-toolchain.toml` makes rustup install `rustfmt` and `clippy` with the
pinned toolchain.
