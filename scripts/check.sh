#!/usr/bin/env bash
# Runs the same checks as CI. Usage: scripts/check.sh [--fast]
#   --fast  only run the Rust and/or UI checks for paths changed since the
#           merge base with origin/main (including uncommitted changes).
# Keep in sync with scripts/check.ps1.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

fast=false
for arg in "$@"; do
  case "$arg" in
    --fast) fast=true ;;
    -h|--help) sed -n '2,5p' "$0"; exit 0 ;;
    *) echo "unknown argument: $arg" >&2; exit 2 ;;
  esac
done

run_rust=true
run_ui=true
if $fast; then
  base="$(git merge-base HEAD origin/main 2>/dev/null || true)"
  if [ -z "$base" ]; then
    echo "check: no merge base with origin/main; running all checks"
  else
    changed="$( { git diff --name-only "$base"; git ls-files --others --exclude-standard; } | sort -u)"
    run_rust=false
    run_ui=false
    while IFS= read -r path; do
      case "$path" in
        "") ;;
        Cargo.toml|Cargo.lock|rust-toolchain.toml|deny.toml|crates/*|apps/*) run_rust=true ;;
        ui/src/api/dto.generated.ts) run_rust=true; run_ui=true ;;
        ui/*) run_ui=true ;;
        scripts/check.*|.github/workflows/ci.yml) run_rust=true; run_ui=true ;;
      esac
    done <<< "$changed"
    if ! $run_rust && ! $run_ui; then
      echo "check: no Rust or UI changes since $(git rev-parse --short "$base"); nothing to run"
      exit 0
    fi
  fi
fi

# The desktop crate embeds ui/dist at compile time, and its contract example
# (built by --all-features) embeds ui/dist-contract, which the UI tests build.
# Rust checks need both first.
if $run_rust && { [ ! -d ui/dist ] || [ ! -d ui/dist-contract ]; }; then run_ui=true; fi

step() { printf '\n==> %s\n' "$*"; }

if $run_rust; then
  # Homebrew's rust formula puts its own cargo before rustup's shims on PATH
  # and silently ignores rust-toolchain.toml.
  expected="$(sed -n 's/^channel *= *"\(.*\)"/\1/p' rust-toolchain.toml)"
  actual="$(cargo --version 2>/dev/null || echo "cargo not found")"
  case "$actual" in
    "cargo $expected "*) ;;
    *)
      cat >&2 <<EOF
check: cargo is not the toolchain pinned in rust-toolchain.toml.
  expected: cargo $expected
  found:    $actual ($(command -v cargo || echo "not on PATH"))
Install rustup and put its shims first on PATH. If Homebrew's rust formula is
installed, remove it with 'brew uninstall rust'. See README.md "Building locally".
EOF
      exit 1
      ;;
  esac
fi

if $run_ui; then
  if ! command -v node >/dev/null 2>&1 && [ -s "${NVM_DIR:-$HOME/.nvm}/nvm.sh" ]; then
    # Agent shells often lack nvm's PATH setup.
    # shellcheck disable=SC1091
    . "${NVM_DIR:-$HOME/.nvm}/nvm.sh" >/dev/null
  fi
  command -v node >/dev/null 2>&1 || { echo "check: node not found; install Node.js 22.13+ (see README.md)" >&2; exit 1; }
  if command -v pnpm >/dev/null 2>&1; then pnpm=(pnpm); else pnpm=(corepack pnpm); fi

  cd ui
  step "pnpm install";     "${pnpm[@]}" install --frozen-lockfile --prefer-offline
  step "i18n keys";        "${pnpm[@]}" check:i18n
  step "lint";             "${pnpm[@]}" lint
  step "typecheck";        "${pnpm[@]}" typecheck
  # The Tauri adapter's contract test builds the desktop shell, which embeds
  # ui/dist, and runs cargo alongside the HTTP adapter's test. Build the UI and
  # install the pinned toolchain first so rustup does not download it twice at
  # once. The test opens a window: use a virtual display on headless Linux.
  step "ui build";         "${pnpm[@]}" exec vite build --logLevel warn
  if command -v rustup >/dev/null 2>&1; then
    step "rust toolchain"; (cd "$root" && rustup toolchain install)
  fi
  display=()
  if [ "$(uname -s)" = Linux ] && [ -z "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ] && command -v xvfb-run >/dev/null 2>&1; then
    display=(xvfb-run -a)
  fi
  step "ui tests";         ${display[@]+"${display[@]}"} "${pnpm[@]}" test
  cd "$root"
fi

if $run_rust; then
  step "cargo fmt";    cargo fmt --all --check
  step "cargo clippy"; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
  step "cargo test";   cargo test --workspace --all-features --locked
  step "DTO drift";    cargo run --quiet --locked -p clew-core --features typegen --example export_api_types -- --check
fi

# Add e2e and desktop bundle/smoke tests here once they exist; CI runs this
# script, so they then run on every PR.

printf '\ncheck: all checks passed\n'
