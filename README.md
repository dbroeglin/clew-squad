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
`pnpm dev` from `ui/` to preview the Vite scaffold. The Rust apps are stubs;
they do not start a desktop window or a web server yet.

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

## Continuous integration

[CI](.github/workflows/ci.yml) runs on every pull request on macOS, Windows and
Linux with Node.js 22.13. It runs `cargo fmt --all --check`,
`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`,
`cargo test`, the DTO `--check` above, and, in `ui/`, `pnpm check:i18n`,
`pnpm lint`, `pnpm exec tsc --noEmit`, `pnpm build` and `pnpm test`.
`rust-toolchain.toml` makes rustup install `rustfmt` and `clippy` with the
pinned toolchain.
