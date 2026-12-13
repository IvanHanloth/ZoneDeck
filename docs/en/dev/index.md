---
title: Development docs
description: The entry point for developers and contributors, covering the technology stack, design goals, suggested reading order, and where to find the configuration field and IPC protocol references.
---

# Development docs

This section is for **developers and contributors**. It explains how to run the project locally, how to contribute, and how the architecture and protocols work.

::: tip
If you only want to use ZoneDeck, read the [user guide](/en/guide/) instead.
:::

## Technology overview

| Part | Technology |
| --- | --- |
| Resident core | **Rust** (calling the Windows API directly) |
| Settings window backend | **Tauri 2** (Rust) |
| Settings window frontend | **Svelte 5 + Vite 7** |
| Inter-process communication | **Named pipe** (one JSON object per line) |
| Project layout | **Cargo workspace** + a pnpm frontend subproject |
| Packaging | PowerShell scripts + Inno Setup 7 |
| Docs site | VitePress |
| CI/CD | GitHub Actions |

## Design goals

- **Low footprint**: the core is a native program with no UI framework; the settings window opens on demand and exits when closed.
- **Hidden windows are never lost**: crash logs, crash recovery and a watchdog form three layers of defense; see [Stability](/en/dev/architecture#stability-three-layers-of-crash-self-healing).
- **User-mode interfaces only**: no kernel driver, and standard privileges by default.
- **The core never goes online**: checking for updates, announcements, feedback and anonymous statistics are all handled by the settings app.

## Suggested reading order

1. [Running locally](/en/dev/getting-started): environment setup and common commands. Get the project running first.
2. [Architecture](/en/dev/architecture): the overall design of two processes and a named pipe, and how workspaces, window groups and access passwords are implemented.
3. [Frontend & settings UI](/en/dev/frontend): the choices and structure of the Svelte / Tauri part.
4. [Contribution guide](/en/dev/contributing) and [Project management](/en/dev/project-management): required reading before you collaborate.
5. [Testing strategy](/en/dev/testing) and [Packaging & releasing](/en/dev/release): quality checks and delivery.

Reference material: [Configuration fields](/en/dev/config-reference), [IPC protocol](/en/dev/ipc-protocol), [Docs site](/en/dev/docs-site).

## Repository

<https://github.com/IvanHanloth/ZoneDeck>
