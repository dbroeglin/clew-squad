# Clew

Clew is a desktop-first tutor and revision planner for French Prépa PT.
See the [architecture overview](docs/architecture.md) for the application boundaries.

## Building locally

Install [rustup](https://rustup.rs/) and make sure its tools are on your `PATH`.
From the repository root, rustup selects the Rust version in `rust-toolchain.toml`.

```sh
cargo build
cargo test
```

For the UI, install [Node.js](https://nodejs.org/) 22.12 or newer and the
[pnpm](https://pnpm.io/installation) version pinned in `ui/package.json`.

```sh
cd ui
pnpm install
pnpm build
```

Run `pnpm dev` from `ui/` to preview the Vite scaffold. The Rust apps are stubs;
they do not start a desktop window or a web server yet.
