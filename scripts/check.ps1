# Runs the same checks as CI. Usage: scripts/check.ps1 [-Fast]
#   -Fast  only run the Rust and/or UI checks for paths changed since the
#          merge base with origin/main (including uncommitted changes).
# Mirror of scripts/check.sh; keep them in sync.
param([switch]$Fast)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

function Invoke-Step([string]$Name, [scriptblock]$Command) {
  Write-Host "`n==> $Name"
  & $Command
  if ($LASTEXITCODE -ne 0) { Write-Error "check: '$Name' failed (exit $LASTEXITCODE)"; exit 1 }
}

$runRust = $true
$runUi = $true
if ($Fast) {
  $base = git merge-base HEAD origin/main 2>$null
  if (-not $base) {
    Write-Host 'check: no merge base with origin/main; running all checks'
  } else {
    $changed = @(git diff --name-only $base) + @(git ls-files --others --exclude-standard) | Sort-Object -Unique
    $runRust = $false
    $runUi = $false
    foreach ($path in $changed) {
      switch -Wildcard ($path) {
        'ui/src/api/dto.generated.ts' { $runRust = $true; $runUi = $true; break }
        'ui/*' { $runUi = $true; break }
        { $_ -in 'Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', 'deny.toml' } { $runRust = $true; break }
        'crates/*' { $runRust = $true; break }
        'apps/*' { $runRust = $true; break }
        'scripts/check.*' { $runRust = $true; $runUi = $true; break }
        '.github/workflows/ci.yml' { $runRust = $true; $runUi = $true; break }
      }
    }
    if (-not $runRust -and -not $runUi) {
      Write-Host "check: no Rust or UI changes since $(git rev-parse --short $base); nothing to run"
      exit 0
    }
  }
}

# The desktop crate embeds ui/dist at compile time, and its contract example
# (built by --all-features) embeds ui/dist-contract, which the UI tests build.
# Rust checks need both first.
if ($runRust -and -not ((Test-Path ui/dist) -and (Test-Path ui/dist-contract))) { $runUi = $true }

if ($runRust) {
  # A cargo outside rustup silently ignores rust-toolchain.toml.
  $expected = (Select-String -Path rust-toolchain.toml -Pattern '^channel *= *"(.*)"').Matches[0].Groups[1].Value
  $actual = try { cargo --version } catch { 'cargo not found' }
  if ($actual -notlike "cargo $expected *") {
    $where = (Get-Command cargo -ErrorAction SilentlyContinue).Source
    Write-Error @"
check: cargo is not the toolchain pinned in rust-toolchain.toml.
  expected: cargo $expected
  found:    $actual ($where)
Install rustup and put its shims first on PATH, and remove any other Rust
installation. See README.md "Building locally".
"@
    exit 1
  }
}

if ($runUi) {
  if (-not (Get-Command node -ErrorAction SilentlyContinue)) {
    Write-Error 'check: node not found; install Node.js 22.13+ (see README.md)'
    exit 1
  }
  $pnpm = @(if (Get-Command pnpm -ErrorAction SilentlyContinue) { 'pnpm' } else { 'corepack', 'pnpm' })
  $pnpmExe = $pnpm[0]
  $pnpmArgs = @($pnpm | Select-Object -Skip 1)

  Push-Location ui
  try {
    Invoke-Step 'pnpm install' { & $pnpmExe @pnpmArgs install --frozen-lockfile --prefer-offline }
    Invoke-Step 'i18n keys' { & $pnpmExe @pnpmArgs check:i18n }
    Invoke-Step 'lint' { & $pnpmExe @pnpmArgs lint }
    Invoke-Step 'typecheck' { & $pnpmExe @pnpmArgs typecheck }
    # The Tauri adapter's contract test builds the desktop shell, which embeds
    # ui/dist, and runs cargo alongside the HTTP adapter's test. Build the UI
    # and install the pinned toolchain first so rustup does not download it
    # twice at once.
    Invoke-Step 'ui build' { & $pnpmExe @pnpmArgs exec vite build --logLevel warn }
    if (Get-Command rustup -ErrorAction SilentlyContinue) {
      Invoke-Step 'rust toolchain' { rustup toolchain install }
    }
    Invoke-Step 'ui tests' { & $pnpmExe @pnpmArgs test }
  } finally {
    Pop-Location
  }
}

if ($runRust) {
  Invoke-Step 'cargo fmt' { cargo fmt --all --check }
  Invoke-Step 'cargo clippy' { cargo clippy --workspace --all-targets --all-features --locked -- -D warnings }
  Invoke-Step 'cargo test' { cargo test --workspace --all-features --locked }
  Invoke-Step 'DTO drift' { cargo run --quiet --locked -p clew-core --features typegen --example export_api_types -- --check }
}

# Add e2e and desktop bundle/smoke tests here once they exist; CI runs this
# script, so they then run on every PR.

Write-Host "`ncheck: all checks passed"
