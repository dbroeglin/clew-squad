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

For the UI, install [Node.js](https://nodejs.org/) 22.12 or newer and the
[pnpm](https://pnpm.io/installation) version pinned in `ui/package.json`.

```sh
cd ui
pnpm install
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
repository root. The web server is still a stub.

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
