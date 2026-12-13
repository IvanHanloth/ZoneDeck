---
title: Running locally
description: Set up a ZoneDeck development environment, with the required dependencies and versions, the commands to run the core and the settings window, and those for testing, linting and packaging.
---

# Running locally

This page covers setting up a development environment, running the core and the settings window, and the commands used day to day.

## Prerequisites

| Dependency | Version / notes | Where to get it |
| --- | --- | --- |
| **Rust** | stable, 1.88 or later (edition 2024, with let chains) | <https://rustup.rs> |
| **Node.js** | 20.19+ or 22.12+; 24 recommended (same as CI) | <https://nodejs.org> |
| **pnpm** | Version set by `packageManager` in `package.json` | `npm install -g pnpm` or `corepack enable` |
| **WebView2** | Runtime for the settings window (normally built into Win10/11) | Bundled with Windows / [Microsoft](https://developer.microsoft.com/microsoft-edge/webview2) |
| **Inno Setup 7** | *Optional*, needed to build the installer locally | Installed automatically by `package.ps1 -Installer` if missing |
| **pssuspend64.exe** | *Optional*, needed to test enhanced freezing | [Microsoft PSTools](https://download.sysinternals.com/files/PSTools.zip) |

::: tip The settings window does not need a dev server
The frontend is **embedded** into `zonedeck-config.exe` at compile time, so the final artifact runs statically. While working on the frontend, preview it in a browser with `pnpm run dev` (mock data, hot reload); then run `pnpm run build` and check the Tauri integration with `cargo run -p zonedeck-config`.
:::

## Cloning the project

```bash
git clone https://github.com/IvanHanloth/ZoneDeck.git
cd ZoneDeck
```

## Common commands

Run these from the **repository root**:

### Core (zonedeck-agent)

```bash
# Run the core (development)
cargo run -p zonedeck-agent

# Core smoke test: exits automatically after N milliseconds
cargo run -p zonedeck-agent -- smoke 3000
```

### Frontend (apps/config/ui)

```bash
# First time, or after dependencies change: install frontend dependencies
pnpm --dir apps/config/ui install

# Build the frontend (output goes to apps/config/dist for Tauri to embed)
pnpm --dir apps/config/ui run build

# Frontend unit tests (vitest)
pnpm --dir apps/config/ui test

# Browser preview (mock data, hot reload)
pnpm --dir apps/config/ui run dev
```

### Settings window (zonedeck-config, Tauri)

```bash
# Run the settings window (build the frontend first)
pnpm --dir apps/config/ui run build && cargo run -p zonedeck-config
```

### Checks and tests

```bash
# Run all Rust tests
cargo test --workspace

# Static analysis (warnings as errors)
cargo clippy --workspace --all-targets -- -D warnings

# Format / check formatting only
cargo fmt --all
cargo fmt --all -- --check
```

### Production builds and packaging

```bash
# One-shot production packaging (frontend + Rust + the portable folder dist/ZoneDeck)
powershell -File scripts/package.ps1

# Packaging plus installer (dist/installer; installs Inno Setup 7 automatically on first run)
powershell -File scripts/package.ps1 -Installer
```

Always make release builds through `scripts/package.ps1`: it builds the frontend first, then compiles and assembles the artifacts, so a stale frontend never gets embedded in the settings app. For details see [Packaging & releasing](/en/dev/release).

## Command cheat sheet

| Purpose | Command |
| --- | --- |
| Run the core | `cargo run -p zonedeck-agent` |
| Core smoke test | `cargo run -p zonedeck-agent -- smoke 3000` |
| Install frontend dependencies | `pnpm --dir apps/config/ui install` |
| Build the frontend | `pnpm --dir apps/config/ui run build` |
| Frontend tests | `pnpm --dir apps/config/ui test` |
| Frontend browser preview | `pnpm --dir apps/config/ui run dev` |
| Run the settings window | `pnpm --dir apps/config/ui run build && cargo run -p zonedeck-config` |
| All Rust tests | `cargo test --workspace` |
| Clippy | `cargo clippy --workspace --all-targets -- -D warnings` |
| Format check | `cargo fmt --all -- --check` |
| Production build and packaging | `powershell -File scripts/package.ps1` |
| Packaging + installer | `powershell -File scripts/package.ps1 -Installer` |

## Common development problems

::: warning Antivirus blocks a freshly compiled executable
If you see `os error 5` (access denied), antivirus software has usually locked the newly built exe. Add the project's `target` folder to your antivirus exclusions.
:::

::: tip Platform tests need to run single-threaded
Some `zonedeck-platform` tests initialize COM, and running them in parallel can crash. If you hit this, run them single-threaded with `cargo test -p zonedeck-platform -- --test-threads=1`. See [Testing strategy](/en/dev/testing).
:::
