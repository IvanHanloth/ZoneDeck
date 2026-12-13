---
title: Testing strategy
description: How ZoneDeck's tests are layered and run, including the unit and integration tests of each crate, the frontend vitest cases, and the conventions for writing tests.
---

# Testing strategy

ZoneDeck is covered by several layers of tests, from pure-logic unit tests to system-level integration tests. CI runs all of them on PRs and pushes, except for commits that only change `docs/`.

## Running the tests

```bash
# All Rust tests
cargo test --workspace

# Frontend unit tests
pnpm --dir apps/config/ui test
```

::: warning Parallel platform tests can crash on COM
Some `zonedeck-platform` tests initialize COM (the muting path, for example) and can crash when run in parallel. When that happens, run them single-threaded:

```bash
cargo test -p zonedeck-platform -- --test-threads=1
```
:::

## Rust test coverage

### `zonedeck-common`

**Pure-logic unit tests** for models, configuration, matching and the protocol, plus integration tests for reading and writing the configuration file (`crates/common/tests/`). For example:

- Configuration parsing and defaults, and migration of old configurations (flat bindings → window rules, old mouse switches → multi-click triggers, v3.2.0 bindings → a window group);
- Reconciling the list of per-workspace fields with the frontend's `deckScopeFields.json`;
- Compatibility of the uppercase `PID` field, and round-trip serialization of regex rules;
- Clamping of the click count and the multi-click interval;
- Round-tripping of the protocol's `Command` / `Response`, and their snake_case tags;
- Language tag parsing and preference normalization (`zh-Hant` → `zh-TW`, untranslated languages falling back to `auto`, and so on);
- Data folder resolution and migration (the portable edition staying in place / the installed edition using the user folder / falling back and reporting why when a folder is not writable / recognizing the marker file and the uninstaller / moving an old configuration across, an original that cannot be deleted, not overwriting a configuration already at the destination);
- Atomicity of configuration writes (a failed write neither truncates the original file nor leaves a temporary one behind, and the error message includes the path).

### `zonedeck-domain`

Orchestration of hiding and restoring, crash recovery snapshots, the gesture binding table, hotkey parsing, power stats and usage counts. Windows and side effects are injected as mocks (`WindowManager`, `Effects`), so no real window session is needed.

### `zonedeck-platform`

Tests of the Win32 adapters, most of which create real resources and verify a round trip:

| Area | What is tested |
| --- | --- |
| Window enumeration / hiding / showing | Round trip against a real window |
| Hotkey interception | Pure decision logic of the keyboard hook: modifiers must match exactly, holding a key fires only once, and swallowing a press also swallows its release |
| Single-instance mutex | Named mutex |
| Process freezing / efficiency mode | Suspending and resuming a real child process, and an efficiency mode round trip |
| Muting | The Core Audio COM path; session matching and bookkeeping decisions |
| Media pausing | Matching an SMTC AUMID against an image path |
| Start with Windows | Registry-key logic + a real `schtasks` accepting the task XML |
| Icon encoding | CRC32 / Adler-32 / base64 known vectors + PNG structure parsing + extraction from a real explorer.exe |
| Notifications | Notifications still appear when the tray icon is not shown |

::: info About restricted environments
The start-with-Windows integration tests that use `schtasks` may fail in restricted or unprivileged CI and sandbox environments. That is an environment limitation, not a functional regression; they should pass locally with the necessary privileges.
:::

### `zonedeck-picker`

The window picker and the window inspector: which windows can be targeted, where the info panel is placed, and which lines are dropped first when the window is too small.

### `zonedeck-agent`

The integration tests in `crates/agent/tests/` drive a real core through `PipeClient`; shared helpers live in `tests/support/`:

| File | What is tested |
| --- | --- |
| `agent_ipc` | Sending and receiving commands, and status queries |
| `agent_recovery` | Crash recovery: taking over, reconciling and discarding hidden-window records |
| `agent_deck_switch`, `agent_deck_drawers`, `agent_deck_dormant_show` | Workspace switching, and stashing hidden-window records |
| `agent_sets`, `agent_set_events` | Hiding and showing window groups, and which group a window belongs to |
| `agent_temporary_windows` | Adopting temporary windows and switching them with the workspace |
| `agent_guard` | Access passwords: verification at every entry point, canceling, superseding and preventing bypasses |
| `agent_gestures`, `agent_mouse_hook_log` | Mouse, screen corner and idle triggers |
| `agent_hotkey_duplicates` | Handling of duplicate hotkeys |
| `agent_window_tracking` | Window destruction, external restoration and title changes |
| `agent_tray_clicks`, `agent_tray_sync`, `agent_tray_toggle`, `agent_app_icons` | Tray icons |
| `agent_power_stats` | Writing power stats to disk and resetting them |
| `agent_scope_migration` | Writing the configuration back after a migration |
| `agent_tool_alignment` | Keeping the core's records and the recovery file in step when the window recovery tool hides or releases windows |

## Frontend tests (vitest)

The frontend keeps its pure logic in `apps/config/ui/src/lib/`. Each test file sits next to the module it tests and shares its name, with the suffix `.test.js`:

| Folder | What is covered |
| --- | --- |
| `lib/domain/` | Hotkey parsing and recording, bindings and grouping, workspaces and window groups, Custom settings, temporary windows, access passwords, the onboarding flow, auto-save, settings search, and power stats conversion |
| `lib/stores/` | Language resolution, key-set and placeholder alignment across the three catalogs (`i18n.test.js`), and more |
| `lib/ui/` | Theme, window material, Markdown rendering and escaping, keyboard handling for dialogs and lists, and input correction |
| `lib/services/` | Processing of server data such as updates and announcements |

The UI components (`components/`) stay thin; most of the complexity is pushed down into the testable `lib/`.

## Conventions for writing tests

- **Prefer unit tests for pure logic**: anything that can be extracted into a pure function belongs in `common` or the frontend `lib/`, with unit tests.
- **Integration tests for system behavior**: for windows, COM, pipes and so on, create real resources and verify a round trip, isolating side effects with mocks (the `Effects` / `WindowManager` traits) where needed.
- Make sure the tests pass locally before you commit; see the [Contribution guide](/en/dev/contributing#pre-submission-checklist).
