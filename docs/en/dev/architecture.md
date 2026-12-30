---
title: Architecture
description: ZoneDeck's two-process architecture, its crates and modules, and how workspace switching, window groups, temporary windows, access passwords, input hooks and crash recovery are implemented.
---

# Architecture

ZoneDeck uses a **two-process architecture** that **separates the core from the settings app**. The two communicate over a **named pipe**. This chapter covers the overall design and the project layout.

::: info Terminology
In the development docs, "the core" is the resident process `ZoneDeck.exe`, built from the `zonedeck-agent` crate. The settings window and the user guide call it the "background service".
:::

## Two-process overview

```
┌─────────────────────────────────────────────────────────────────────────────┐
│ Interactive user session (Session 1+)                                       │
│                                                                             │
│  ┌──────────────────────────────┐        ┌───────────────────────────────┐  │
│  │ ZoneDeck.exe (resident)      │        │ config.exe                    │  │
│  │ Pure native Rust, about 2 MB │◀─IPC──▶│ Tauri (Rust + WebView)        │  │
│  │ Hidden message window        │ named  │ Opens on demand,              │  │
│  │ + wndproc                    │ pipe   │ exits when closed             │  │
│  │                              │        │                               │  │
│  │ • Hotkeys, mouse, corners,   │        │ • Workspaces / window groups /│  │
│  │   idle time                  │        │   settings                    │  │
│  │ • Hiding / restoring windows │        │ • Hotkey recording /          │  │
│  │ • Workspaces, window groups  │        │   window picking              │  │
│  │ • Muting, pausing playback   │        │ • Updates, announcements,     │  │
│  │ • Freezing, efficiency mode  │        │   feedback                    │  │
│  │ • Access password entry      │        │ • Anonymous statistics upload │  │
│  │   and verification           │        └───────────────┬───────────────┘  │
│  │ • Tray icon / notifications  │                        │ read / write     │
│  │                              │        ┌───────────────▼───────────────┐  │
│  │ • Never goes online          │◀─r/w──▶│ config.json (data folder)     │  │
│  └──────────────────────────────┘        └───────────────────────────────┘  │
│         ▲ starts at sign-in                                                 │
└─────────┼───────────────────────────────────────────────────────────────────┘
          │ Scheduled task (sign-in trigger) / registry Run fallback
```

`cargo` builds the core as `core.exe`, which is renamed to `ZoneDeck.exe` during packaging; the settings app is renamed from `zonedeck-config.exe` to `config.exe`.

## Key design decisions

### The core must run in the interactive user session

The core **cannot** be a Session 0 Windows service: it would be unable to enumerate or hide user windows, or to install hooks. It therefore runs in the user session as an ordinary program that starts at sign-in.

### Inter-process communication (IPC)

- The named pipe is `\\.\pipe\zonedeck`, carrying **one JSON object per line** (`Command` / `Response`).
- After the configuration is saved, the settings window sends `reload_config`. The core **hot-reloads** and re-registers its hotkeys, hooks and timers, **without restarting**.
- Only one instance of the core may run. When `ZoneDeck.exe` is started again, the new process sends `open_settings` to the running core and exits; the core then opens the settings window.
- For the details, see [IPC protocol](/en/dev/ipc-protocol).

### All monitoring is user-mode; no kernel driver

| Capability | API used | Notes |
| --- | --- | --- |
| System hotkeys | `RegisterHotKey` | The most standard and complete trigger mechanism |
| Hooked hotkeys | `WH_KEYBOARD_LL` | Installed only when a hotkey turns on "Low-level keyboard hook", when a modifier-only or multi-key combination is used, or while listening for an access password's key sequence |
| Mouse / corners | `WH_MOUSE_LL` | Installed only when any mouse button or corner is bound |
| Idle detection | `GetLastInputInfo` | No need to monitor the keyboard all the time |

No kernel driver is involved, which reduces antivirus false positives and security risk.

### Privilege model

The core's manifest is `asInvoker`, so it **runs with standard privileges by default**. These features need administrator rights:

- Enhanced freezing (`pssuspend64.exe`);
- Hiding windows of programs that run as administrator;
- Registering a startup task with highest privileges.

There are two ways to elevate: restart the core as administrator from the settings window, which takes a UAC confirmation every time, or turn on [Always run as administrator](/en/guide/options#always-run-as-administrator), which takes only one.

#### Always run as administrator

1. When it is turned on, the settings app runs `ZoneDeck.exe admin-task register` through UAC. This registers a scheduled task, `ZoneDeckElevated`, that has no trigger and runs with highest privileges, and records the program path in `ElevatedTaskExe` under `HKCU\Software\ZoneDeck`. Turning it off runs `admin-task unregister`.
2. If a core started with standard privileges finds that `setting.always_admin` is true and the task is usable, it triggers the task and exits once the administrator instance reports in. If that does not happen within 8 seconds (for example, because security software blocked it), it keeps running with standard privileges; an administrator instance that arrives later asks it to exit, unless it is hiding windows, and then takes over. The administrator instance waits up to 25 seconds for the previous instance to release the single-instance mutex.
3. When the settings window starts or restarts the core, it goes through the task if the task is usable. If it is not, or if the administrator instance does not report in after being triggered, it falls back to UAC.

If the program is moved or the task is deleted, the approval is no longer valid: the core keeps running with standard privileges and logs a warning, and the settings page shows "Approve again".

### Only the settings app goes online

The core makes no network requests at all. All networking code lives in `apps/config`: update checks, announcements, feedback and log submission, and anonymous statistics. The core only writes usage counts to a local file, and only after the user has agreed to anonymous statistics; the settings app uploads them. See [Recording and uploading anonymous usage](#recording-and-uploading-anonymous-usage).

## Project layout (Cargo workspace)

There are five layers, and dependencies point one way only, downward: **upper layers may use lower ones; lower layers know nothing about upper ones**.

```
zonedeck-common ← zonedeck-domain ← zonedeck-platform ← zonedeck-picker

zonedeck-agent   → common, domain, platform            tray runtime (core.exe)
apps/config      → common, domain, platform, picker    settings app (zonedeck-config.exe)
```

The settings app **does not link agent**, so the tray runtime's message loop, hooks and state machine never end up in it.
Nor does agent link picker: picking a window on screen is something you do in the settings window, and the resident core has no use for it.

```
ZoneDeck/
├── Cargo.toml                      workspace (incl. tuned release profile)
├── crates/
│   ├── common/                     Data and protocol (no platform dependencies; builds on any platform)
│   │   └── src/
│   │       model.rs      WindowInfo / WindowRule / ProcessRule / WhitelistRule
│   │       config/       In-memory configuration and its file I/O, split by topic:
│   │                     hotkey (hotkey combinations and mouse triggers) / tray (tray look and clicks)
│   │                     setting (general settings) / deck (workspaces, window groups, customizable fields)
│   │                     guard (access password storage) / onboarding (pending getting-started guide)
│   │                     store (atomic writes, schema migration, quarantine of corrupt files)
│   │       matching.rs   Window / process rule and whitelist matching
│   │       paths.rs      Data folder resolution (%APPDATA% when installed, in place when portable; see below)
│   │       ipc.rs        Command / Response protocol + PipeClient
│   │       i18n/         Language tags and resolution + message catalog (catalog.rs)
│   │       logging.rs    Leveled file log (daily rotation, level filter, redaction, panic hook)
│   │
│   ├── domain/                     Pure logic and ports (no platform dependencies; testable without a window session)
│   │   └── src/
│   │       ports/        What the logic needs from the outside world, implemented by the platform layer:
│   │                     WindowManager (enumerate / hide / show), Effects (mute / freeze / pause playback)
│   │       hide/         Target selection + HideController (two-phase plan / commit orchestration, with
│   │                     dead-handle pruning and window / process identity checks before restoring);
│   │                     test cases in hide/tests.rs
│   │       recovery.rs   Crash recovery snapshot (written before acting, atomically; stamped with the
│   │                     boot time and process creation times)
│   │       stats.rs      Power stats accumulation and throttled writes
│   │       usage.rs      Daily anonymous usage counts and writing them to disk
│   │       hotkey.rs     Parsing and formatting hotkey combinations, and virtual-key conversion
│   │       idle.rs       The auto-hide rule (reading the idle time is up to the platform layer)
│   │       gesture.rs    Binding table for mouse buttons and corners: what a multi-click fires, and
│   │                     whether to wait for a longer one
│   │
│   ├── platform/                   Win32 adapters: implementations of the domain ports + system facilities
│   │   └── src/
│   │       window.rs     Win32 implementation of WindowManager (enumerate / hide / show / placement)
│   │       effects.rs    Win32 implementation of Effects (WinEffects)
│   │       effects_worker.rs  Dedicated side-effect thread (FIFO queue; the message loop only does SW_HIDE)
│   │       process/      freeze (NtSuspend + enhanced freezing via pssuspend64) / efficiency (EcoQoS)
│   │                     / elevation (administrator detection + relaunch through UAC)
│   │       media/        audio (Core Audio session muting) / session (precise SMTC pause) / keys (media keys)
│   │       input/        hooks (dedicated hook thread) / keyboard / mouse / modifiers / capture (key recording)
│   │                     listen (listening for a key sequence) / release (key-ups posted before hiding)
│   │                     breaks (notices of interruptions such as unlocking and waking up)
│   │       ui/           tray / tray_badge / app_icons (other apps' tray icons) / toast (notifications)
│   │                     osd (on-screen hint when switching) / guard_prompt (access password prompt)
│   │                     float_window / monitor / icon
│   │       hotkey.rs     RegisterHotKey registration and conflict probing (parsing lives in domain)
│   │       autostart.rs  Startup and elevation tasks (task XML with restart on failure + registry fallback)
│   │       win_event.rs  SetWinEventHook window tracking (destroy / show / title change)
│   │       secret.rs     Salted access password hashes (CNG PBKDF2) and random numbers
│   │       com.rs / shell.rs / wide.rs      COM apartments, opening external targets, wide strings and error codes
│   │       clock.rs / locale.rs / idle.rs   System time, UI language, idle time
│   │       logging.rs / i18n.rs             Wire the system clock and system language into common
│   │       single_instance.rs  Single instance through a named mutex
│   │
│   ├── picker/                     Overlay window picker
│   │   └── src/{lib,snapshot}.rs   One implementation shared by the settings app's
│   │                               "Capture" (Bind) and "Window inspector" (Inspect)
│   │
│   └── agent/                      Resident core (bin: core.exe)
│       └── src/
│           main.rs       Single instance, logging setup, elevation handover
│           ipc.rs        Named pipe server (backs off and retries if creation fails; never exits)
│           runtime/      Agent window: AgentState orchestration + message loop, methods split by concern:
│                         hotkeys (registration and conflict memory) / gestures (mouse, corners and idle)
│                         decks (workspace switching and stashing) / sets (window groups) / adopt (temporary windows)
│                         guard (access password) / hide_flow (hide and restore orchestration)
│                         capture (adding open windows) / app_icons (other apps' tray icons)
│                         tray_ui (icon badge and notifications) / menu / click / persist (writing to disk)
│                         commands (IPC commands) / usage (usage counts) / log_fmt
└── apps/config/                    Settings app (Tauri 2 + Svelte 5)
    ├── src-tauri/  Rust backend + tauri.conf.json + capabilities
    │   └── src/
    │       lib.rs        Wiring only: registers commands, sets up logging, starts Tauri
    │       paths.rs      This app's own folders and file locations
    │       core_proc.rs  Dealing with the core process (start / restart / quit / query status)
    │       commands/     Commands the UI can call, grouped by topic:
    │                     config / guard / windows / power / hotkeys / system / verhub / analytics
    │       verhub.rs     Verhub client (versions / announcements / feedback / logs / project links, via verhub-sdk)
    │       analytics.rs  Anonymous usage statistics (event names and properties are allow-listed;
    │                     nothing is collected or written before consent)
    │       surveys.rs    Quick surveys (hands surveys the SDK deems due to the UI, and returns the answers)
    │       report.rs     Uploads the usage recorded by the core (when the settings window starts, or
    │                     without a window when run with the report argument)
    ├── ui/         Frontend source (Vite + Svelte 5); structure in "Frontend & settings UI"
    └── dist/       Frontend build output (gitignored; generated from ui/ by vite build)
```

::: tip Why common / domain / platform are separate
Neither `common` nor `domain` depends on the Windows API: the former is data and protocol, the latter decision logic.
Anything that needs the outside world goes through a trait in `domain::ports`, with the Win32 implementation provided by `platform`.

This has two benefits. Hiding, restoring and workspace stashing can be fully tested against fake implementations, without a real window session.
And the settings app does not have to link the whole tray runtime just for a few helper functions.
:::

## Data folder

All data lives together in one **data folder**, resolved by `crates/common/src/paths.rs`:

| File | Contents | Written by |
| --- | --- | --- |
| `config.json` | Configuration; see [Configuration fields](/en/dev/config-reference) | Both |
| `logs/` | Logs | Both |
| `recovery.json` | Crash recovery snapshot | Core |
| `tray_icons.json` | Other apps' tray icons that are currently hidden | Core |
| `stats.json` | Power stats | Core |
| `usage.json` | Anonymous usage counts; exists only after the user agrees to anonymous statistics | Core |
| `usage_sent.json` | Progress of usage uploads | Settings app |
| `verhub_cache.json` | Cached project links | Settings app |
| `verhub_analytics.json` | Identifier and send queue for anonymous statistics, plus the survey list, display history and undelivered answers | Settings app |

Installed and portable copies are treated differently:

| Case | Data folder | `DataDirKind` |
| --- | --- | --- |
| Installed copy | `%APPDATA%\ZoneDeck` | `Installed` |
| Portable copy, program folder writable | The program folder | `Portable` |
| Portable copy, program folder not writable | `%APPDATA%\ZoneDeck` | `PortableFallback` |

A portable copy keeps its data in the program folder, so copying that folder takes all the settings along. An installed copy cannot do this: the installer may place it in `Program Files`, which a process with standard privileges cannot write to, and every save from the settings app would fail with `os error 5`.

### Telling the two apart

The check looks for traces of an installation in the program folder (`paths::is_installed`):

1. The marker file `installed.marker` placed by the installer (listed under `[Files]`, and removed on uninstall);
2. The uninstaller `unins*.exe`. This is a fallback: if the marker is deleted by mistake, the copy is still recognized as installed and data is not written back to `Program Files`. The number goes up with repeated installations, hence the prefix match.

::: warning The test must be a file, never process privileges
The core may run as administrator while the settings app does not: the core can write inside `Program Files`, the settings app cannot. If each side chose a folder by whether it could write there, each would read its own configuration, and changes made by the user would have no effect. Checking for files guarantees that both sides agree. It is also why an installed copy never probes for writability: the answer would be the user folder either way.
:::

### Fallback and migration

When a portable copy finds that the program folder is not writable, it falls back to the user folder and records `kind` as `PortableFallback`. The core writes this to the log. The settings app reads it through the `data_location` command and shows a notice explaining that this is a permissions problem and how to fix it (see `modals/DataNotice.svelte`). Nothing else is affected.

Whenever the user folder is used, a `config.json` in the program folder is moved there: it is copied first, then the original is deleted if possible. If the destination already has a configuration, it is left alone, because it is the one in use: the old file must not overwrite it, and is not deleted either. If the original cannot be deleted (no write permission, or the file is in use), it stays where it is and is never read again.

Data left over from the rename (Boss Key → ZoneDeck) is migrated automatically as well. Each time the data folder is resolved, if `%APPDATA%\BossKey` still exists and `%APPDATA%\ZoneDeck` does not, the whole folder is renamed. If the rename fails because the old folder is in use, only `config.json` and `recovery.json` are copied, and the rest is left to the uninstaller or `cleanup.ps1`. The old log prefix `BossKey-` is still recognized by retention cleanup and when looking back for a session (for the same date, the new prefix sorts first).

Startup entries registered under the old names (the `BossKeyAutostart` scheduled task and the `Boss Key Application` registry value) are migrated when the core starts: it first registers under the new name with the original privilege preference, and only then removes the old entries. When an installed copy is upgraded, the installer has to delete the old watchdog task before it can replace files; before deleting it, the installer writes a migration marker (`HKCU\Software\ZoneDeck\MigrateAutostart`) for the core to pick up on its first start. Before starting, the core also probes the old mutex `BossKey_SingleInstance_Mutex`: if the old core is still running, it shows a message and exits, so that two instances never run together and the data folder is never moved out from under a running old core.

::: tip The settings window's browser data lives elsewhere
Tauri places the WebView2 user data in `%LOCALAPPDATA%\cn.hanloth.zonedeck.config`, based on the identifier in `tauri.conf.json`. It is not in the data folder and is not managed by `paths.rs`. Both the uninstaller and the `scripts/cleanup.ps1` shipped with the portable edition remove it.
:::

On every start, the data folder in use and how it was chosen are written to the `[START]` marker in the log. Check it first when investigating read or write failures (the user folder in the path is redacted to `%USERPROFILE%`).

## Workspaces and configuration layers

Each workspace is a set of window / process rules, a direct hotkey, and its custom settings on top of Global settings. Window groups share the same structure and are stored separately in `sets`. The fields that can be customized (`DeckScope`, 23 in total; listed in [Configuration fields](/en/dev/config-reference#per-workspace-fields)) are stored in three layers:

| Layer | Location | Description |
| --- | --- | --- |
| Global settings | `global_scope` | The defaults for every workspace |
| Custom settings | `decks[].overrides` | Sparse: only customized items are stored. Anything else follows Global settings, including later changes to them |
| Effective copy | These 23 fields in the top-level `setting`, plus the top-level `window_rules` / `process_rules` | Global settings with the current workspace's custom settings applied (`DeckOverrides::resolve`); the rules come from the current workspace |

At run time the core reads only the effective copy. `Config::normalize` recomputes it on every load, so editing these top-level fields by hand has no effect. Hotkeys and the remaining settings are not part of `DeckScope`; they are read and written directly at the top level and apply to every workspace. The workspace pages in the settings window merge "global + overrides" into one object for the controls to bind to, and write only the changed items back to `overrides` (`pages/DeckScope.svelte`, `lib/domain/scope.js`).

### Switching workspaces

The tray menu, direct hotkeys, the "Cycle workspaces" hotkey and the IPC commands all go through `switch_deck` (`crates/agent/src/runtime/decks.rs`). If the target workspace has an [access password](#access-password), it is verified before anything else happens.

The current workspace's hidden-window records are held by `HideController`; those of the other workspaces are stashed in `deck_stash`. A switch is a handover:

1. **Put the current workspace away**: if its windows are not hidden yet, hide them once using its own settings (`Trigger::DeckSwitch`). This takes only windows matched by rules (`TargetMode::RulesOnly`) and the [temporary windows](#temporary-and-pinned-windows) that belong to it: the foreground window is not included, and the settings window is not hidden. Windows also bound to the target workspace, and pinned windows, stay on the desktop. The complete hidden-window record is then stashed under this workspace.
2. **Swap the configuration**: load the target workspace's rules and effective values into the top level and normalize them, just as on load.
3. **Restore the target workspace**: take the hidden-window record stashed for it last time and restore those windows. Windows that also belong to a hidden window group stay hidden.
4. **Finish up**: write the configuration and `recovery.json` to disk, re-register hotkeys and hooks, and bring the tray icon in line; show the on-screen hint or a notification according to `notifications.deck_switch_osd` and `on_deck_switch`.

When "Switch to this workspace" is clicked in the settings window, the window saves the new `active_deck` and sends `reload_config`. On reload, the core sees that the current workspace has changed and performs the handover in the same order, only without the hint or notification. If the target has an access password, the settings window sends `switch_deck` instead. Windows still stashed under a deleted workspace or window group are released on reload by `release_orphan_decks` and `release_orphan_sets`.

When the core writes the configuration itself, `Status.config_rev` goes up by 1 and the settings window reloads the configuration, so that its older copy does not overwrite what the core wrote. See [`config_rev` and configuration sync](/en/dev/ipc-protocol#config-rev-and-configuration-sync).

### Window groups

Window groups (`crates/agent/src/runtime/sets.rs`) are hidden and shown independently of workspaces. Each group's hidden-window record is kept in `set_stash`; a group with a record is hidden.

A window can belong to a workspace and several window groups at the same time. One rule decides whether it shows:

> A window shows if it belongs to the current workspace or to no workspace, and is not in any hidden window group.

- Hiding a window group also claims windows already hidden elsewhere. Where they were claimed from is recorded in `taken_from`, which access passwords rely on so that they cannot be bypassed.
- When a window group is shown, windows that belong only to other workspaces do not appear on the desktop; they are handed back to that workspace's hidden-window record.
- Window groups with `follow_main_hide` set to true are hidden and shown together with the hide hotkey and auto-hide; `main_followers` provides the list.
- Showing a window group does not bring its windows to the foreground.

Mouse buttons, screen corners and idle auto-hide work for each window group separately; see [Window group gestures](/en/dev/config-reference#window-group-gestures).

### Temporary and pinned windows

Temporary windows (`crates/agent/src/runtime/adopt.rs`) are windows opened after the core started that no rule claims. They are added to the workspace that is current at the time, and affect only workspace switching: they are put away when you switch away and restored when you switch back. The hide hotkey does not hide them on that account.

A new top-level window is added only if all of these hold:

1. The current workspace has `adopt_new_windows` set to true.
2. It is an ordinary program window: it has a title (the core waits up to 5 seconds for one) and no owner, and is not a tool window, a system shell window or an invisible suspended window.
3. It is not one of ZoneDeck's own windows, is not matched by a rule of any workspace or window group, is not a pinned window, and is not set to skip hiding in the whitelist.

This membership is kept in memory only and ends when the window closes or the core exits. Windows that were already open before the core started are not added to any workspace.

Pinned windows are stored in `pinned_windows`. They show in every workspace, are not put away when switching, and never become temporary windows. The hide hotkey and window groups can still hide them.

### Access password

The implementation is in `crates/agent/src/runtime/guard.rs`. Every action that would bring windows back is expressed as a `GuardedAction` (switch workspace, show window group, show, release windows, quit) and passed to `AgentState::request`:

1. `groups_to_unlock` works out which password-protected workspaces and window groups the action would expose. If there are none, the action runs right away.
2. Otherwise the action is put on hold and the user is asked for each password in turn; over IPC, `AuthRequired` is returned. If one entry unlocks several of them, it is asked for only once.
3. Once everything has been verified, the decision is made again against the state at that moment, and then the action runs.

The two methods take input in different ways:

| Method | Input | Description |
| --- | --- | --- |
| Password | `ui/guard_prompt.rs` | Shows a topmost prompt on the screen with the mouse pointer. It says only whether a workspace or a window group is involved, not its name |
| Key sequence | `input/listen.rs` | Shows no window at all; the keyboard hook listens silently. The keys entered do not reach the foreground app; modifier keys, combinations with Ctrl / Alt / Win, ZoneDeck's hotkeys and NumLock still pass through |

A key sequence has a 5-second limit until the first correct key; a wrong key or Esc cancels it. Hiding, quitting or starting another action cancels the pending request. Hiding never needs a password. When cycling, workspaces that are already waiting for verification or cannot be asked for are skipped.

The configuration file stores only hashes (`platform/src/secret.rs`; for the fields, see [`decks[].guard`](/en/dev/config-reference#decks-guard)). Changing or turning off a password, or deleting a protected workspace or window group, is verified by the settings app's backend, which keeps the record of what has been verified only in process memory. Keys pressed and passwords are never logged and are not included in the statistics.

## Inside the core: the agent message loop

`crates/agent/src/runtime/` is the hub of the core. `AgentState` creates a **hidden message window**, runs the Windows message loop and brings together these event sources:

- Hotkeys (`WM_HOTKEY`);
- The mouse hook (buttons / corners);
- The named pipe server (commands from the settings window);
- Timers (idle detection, state maintenance and so on);
- Window events (`SetWinEventHook`: top-level windows being destroyed, shown or retitled);
- The access password prompt and key listener;
- Tray icon interaction.

The message loop's state is held in a `RefCell`. The modal loop of the tray / floating window menus (`TrackPopupMenu`) re-enters `wndproc`; events that arrive meanwhile fail to borrow the state and are safely dropped, so there are never two aliased mutable references. If the IPC thread fails to create the named pipe, it retries with backoff (1s → 5s → 30s) instead of exiting.

### Low-level input hooks do not share the message loop's thread

`WH_MOUSE_LL` / `WH_KEYBOARD_LL` callbacks are dispatched by the **message pump of the installing thread**, and the system's input thread does not deliver further events until the hook chain returns. On the agent's thread, work such as enumerating windows, writing the recovery file or handling window events from the whole system would directly slow down mouse and keyboard input everywhere, and if a single callback exceeds `LowLevelHooksTimeout` (300 ms by default) the system drops that event.

`input/hooks.rs` therefore runs both hooks on a separate thread that does nothing but pump messages, at above-normal priority. The callbacks only perform in-memory checks and `PostMessageW` (the hottest path, mouse movement, takes no lock; samples are kept in atomics). The agent thread sends it install and remove requests synchronously through a message-only window, and uses the return value to decide whether to fall back (if the keyboard hook cannot be installed, hooked hotkeys use `RegisterHotKey` instead, and combinations that `RegisterHotKey` cannot express do not work for that run).

The keyboard hook has two users: hooked hotkeys, and listening for an access password's key sequence. It is removed only when neither needs it.

#### Reinstalling hooks after unlocking or waking up

After an unlock, a wake-up from sleep, or a return from the secure desktop (UAC, Ctrl+Alt+Del), this thread reinstalls whichever hooks are in place and resets modifiers and held keys to the system's current state: key-ups in the meantime were not received, and the system may have removed the hooks without saying so. `input/breaks.rs` subscribes to these notices directly on the hook thread, so they are serialized with the key callbacks.

#### Mouse triggers

The mouse hook only counts clicks and detects corners: how many clicks of a button have accumulated within the multi-click interval, or which corner the pointer has entered, is reported to the agent through `WM_MOUSE_TRIGGER`. The agent looks up the binding table (`zonedeck_domain::gesture::GestureTable`, one set for the current workspace and one for each window group) to decide what to trigger. If a gesture is bound to several targets, all of them are triggered. If a longer multi-click is also bound to the same button, the shorter one is held back for one multi-click interval and dropped if another click arrives.

The agent thread's own priority is **not** raised: it does heavy work such as enumeration, freezing and disk writes, and raising it would only take CPU time from foreground programs.

Window events keep the hidden-window records up to date. When a hidden window is destroyed or shown by something else, its record is removed immediately and the change is written to disk. Title changes are synced to hidden-window records and exact window rules (in memory only, written out with the next regular save), so that tracing and finding windows by "title + process path" always works from the latest information. When restoring, if a handle is no longer valid, the core also tries to find the window again among the currently invisible windows by "process path + title".

When hiding or showing is triggered, `HideController` orchestrates it in two phases, intent first: `plan_hide` computes the plan (dropping stale records and filling in PIDs) → the planned snapshot is written to `recovery.json` (written before acting, so a crash in the middle of hiding loses no records) → `commit_hide` hides the windows synchronously (`SW_HIDE`) and hands muting / freezing / pausing media to the dedicated side-effect thread (`effects_worker.rs`), which runs them asynchronously in FIFO order. The message loop is never blocked by slow operations (enumerating audio sessions, waiting for pssuspend), so hotkeys and the UI stay responsive.

#### Key-ups posted before hiding

A hotkey fires on key down, so the modifiers are usually still held when windows are hidden. Once the foreground window is hidden, the real key-ups go to the next window, and programs such as remote desktop clients would leave Ctrl / Alt held down on the other computer. When the windows `commit_hide` is about to hide include the foreground window, it first calls `WindowManager::release_held_keys` (`input/release.rs`) to post `WM_KEYUP` to it for the held keys, then waits 20 ms before hiding.

`SendInput` is not used here because it changes the key state of the whole system. Programs that read only Raw Input or use a keyboard hook do not receive the posted key-ups, and a core with standard privileges cannot post to windows running as administrator.

#### Order of side effects

The side-effect queue has a fixed order: pause media → mute → efficiency mode → settle → freeze. Freezing stops a process from responding to messages altogether, so a window frozen before its hiding has been drawn would leave a ghost on screen; the target program also needs time to handle the pause command. The queue therefore settles once before freezing (`FREEZE_SETTLE_DELAY`, once for the whole batch, skipped if there is nothing to freeze). Muting does not wait behind this delay: it goes through audio sessions and does not depend on whether the target process is running.

Media is paused in two ways. First, SMTC (`media/session.rs`) sends an explicit pause command to each session, touching only sessions that belong to the processes being hidden and are actually playing. Only targets that cannot be matched (no SMTC session registered, or an AUMID that does not correspond to the image path) fall back to the global media key, and only after confirming that those targets are producing sound: that key is a play / pause **toggle**, and sending it while the target is not playing would start playback instead. Waiting on SMTC blocks indefinitely, so the whole call runs on a temporary thread with a time limit (1.5 seconds). On timeout it is treated as "nothing was paused", so that it does not hold up the unfreezing queued behind it.

When restoring (showing), each record is checked first: the handle must still exist and still belong to the original process (`IsWindow` + PID comparison), and freeze / efficiency mode records must match the process creation time. The system recycles both handles and PIDs, so records that fail the check are skipped and reported as such in the log.

Muting is the exception: there is **no check that the process is still alive**. Muting applies to every session of the same image on all playback devices, so even if the target process has exited, the other sessions of the same exe still have to be unmuted; they are found through the image path in the record. Per-session bookkeeping in `media/audio.rs` guards against mistakes: only sessions this program actually changed from unmuted to muted are unmuted, and mutes the user set in the volume mixer stay as they are. Efficiency mode records the original state in the same way: a process that already had EcoQoS set explicitly keeps it when efficiency mode is lifted.

No playback command is sent on restore by default. With `resume_media_after_show` on, only sessions that this program paused and that are still paused are resumed; whether to resume is decided at the moment of hiding.

::: info Designed for testability
`Effects` is abstracted as a trait, so tests can inject a mock and verify the hiding logic without actually muting or freezing anything. `WindowManager` is a trait for the same reason.
:::

## Stability (three layers of crash self-healing)

1. **Crash logs**: key events and panics are written to `logs/ZoneDeck-YYYY-MM-DD.log` in the [data folder](#data-folder) (one file per day, kept for `log_retention_days`, where 0 turns logging off; filtered by `log_level`, which keeps only WARN and above by default; see [Log levels and redaction](#log-levels-and-redaction)).
2. **Crash recovery**: before hiding anything, "what is about to be hidden / frozen / muted" is written to `recovery.json` (atomic replacement by tmp + rename), each record together with the workspace or window group it belongs to. A restart after an abnormal exit goes through `adopt_recovery` → `adopt_from`, which checks the handle, PID, image name and visibility of each record. Windows that match **stay hidden** (it was the core that was killed; the user's intent to hide has not changed). For those that do not match, only the record is dropped, and the user is notified according to `notifications.on_recovery_mismatch`. Processes are unfrozen, unmuted and taken out of efficiency mode only if not a single window in their record could be taken over. The snapshot carries the boot time and process creation times, so an outdated snapshot from before a reboot is discarded.
3. **Watchdog**: the scheduled task's `RestartOnFailure` (restarts within 1 minute of a crash, up to 3 times). Release builds use `panic = "abort"`: after writing the log, the panic hook exits with a nonzero code, which is exactly what triggers the scheduled task's restart.

`recovery.json` merges all hidden-window records of the current workspace, the other workspaces and the window groups. On the next start after an abnormal exit, verified records go back to their original workspace or window group, so those with an access password still need it before anything is shown. Records whose workspace or window group has been deleted, and records in old-format files that carry no owner, go to the current workspace. A normal exit (`quit`) restores all of these windows; if any are protected by an access password, it is verified before quitting.

For the user's view, see [Window recovery & crash protection](/en/guide/recovery).

### Hiding other apps' tray icons

Windows has no interface for enumerating tray icons, so `ui/app_icons/` locates them in two ways, then merges and deduplicates the results:

| System | How icons are located |
| --- | --- |
| Win11 22H2 and later | The registry key `HKCU\Control Panel\NotifyIconSettings` records the icon identifiers each app has used; these are paired with the app's current windows, and `Shell_NotifyIconGetRect` confirms that the icon exists |
| Win10 and early Win11 | The tray is still a standard toolbar control; `TB_GETBUTTON` reads the buttons one by one, and their attached data contains the icon's window and ID |

Hiding sets `NIS_HIDDEN` through `Shell_NotifyIconW(NIM_MODIFY)`. The icon is not deleted, and its app can keep updating it as usual.

The core does not track who hid an icon. Whenever the hidden-window records or the configuration change, it works out afresh which apps' icons should be hidden from the records of the current workspace, the other workspaces' stashes and the window groups, and hands the list to a dedicated thread to apply. It is applied again after the taskbar is recreated. Which icons are hidden is written to `tray_icons.json` before anything is done, so that the next start can take over after an abnormal exit; the record carries the boot time and is void after a reboot.

## Recording and uploading anonymous usage

The core never goes online, so recording and uploading usage is split between the two processes:

1. **Recording**: when `verhub.analytics` is `true`, the core accumulates counts per day (UTC) and writes them to `usage.json`, keeping at most 60 days (`domain/src/usage.rs`, `runtime/usage.rs`). The names of all counters are hard-coded, for example the number of hides, the trigger, the number of workspace switches, and access password results. Window titles, program names, workspace names and keys pressed are not included.
2. **Uploading**: for each day that has ended, the settings app sends one `usage_daily` event with the date, version and counts, and records its progress in `usage_sent.json` (`src-tauri/src/report.rs`). This happens at two points: when the settings window starts, and at sign-in, when the registry Run entry `ZoneDeck Usage Report` starts the app with the `report` argument and no window. The Run entry is added after the user agrees, and removed when consent is withdrawn.
3. **Withdrawing**: turning off anonymous usage statistics stops the counting and deletes `usage.json`.

Events from the settings window itself are sent by `analytics.rs`; event names and properties must be registered in the `EVENTS` allow-list. For what is collected, see the [Privacy Statement](/en/privacy).

### Quick surveys

Questions, audience and timing are all set in the Verhub admin console, so a new survey needs no release. `verhub-sdk` decides when one is due; the app only draws it:

1. Once the configuration is loaded, the UI calls `verhub_listen_surveys` to register the callback, and calls it again when the language changes.
2. When a survey is due, `surveys.rs` keeps the survey instance and sends the questions to the UI in a `survey` event. A survey with a required question of a type this version does not know is not shown; only a warning is logged.
3. The UI queues it in `stores/surveys.svelte.js` and shows it in `modals/Survey.svelte` once onboarding, the consent dialogs and any other dialog are closed, then returns the result through `verhub_submit_survey` or `verhub_dismiss_survey`.

Without consent to anonymous statistics nothing is requested or shown, and withdrawing consent deletes the local survey records. For surveys triggered by an event, the event name must be in `EVENTS`; `usage_daily` is only reported when the UI starts, so it is not a suitable trigger.

## Log levels and redaction

`crates/common/src/logging.rs` provides four levels, `debug` / `info` / `warn` / `error`, plus two session markers, and redacts every entry before writing it. The `log_level` chosen by the user in the settings window is the **recording threshold**: entries below it are dropped, and the default `warn` keeps only warnings and errors. The level takes effect as soon as `reload_config` is handled, without restarting the core.

Classify new log entries as follows:

| Level | What belongs here | Examples |
| --- | --- | --- |
| `error` | A feature is unavailable or data may be lost, and the user needs to know | The agent window could not be created, the configuration failed to parse and defaults were used, the recovery file could not be written |
| `warn` | Degraded but still usable, or a problem the user would notice | A hotkey could not be registered, a hook could not be installed, a rule matched no window, an abnormal exit was detected |
| `info` | Infrequent state changes | First start after an update, which opens the settings app; switching workspaces; hiding / showing window groups |
| `debug` | A trace of individual actions and self-healing, needed only for troubleshooting | Details of each hide / restore, a hotkey registered successfully, the tray icon added back |

The two **session markers** are not subject to the level filter and appear once each per run: `[START]` records the version, configuration schema, effective level and data folder, and `[EXIT]` records a normal exit and its cause (quit hotkey / tray menu / request from the settings app / smoke test timer). A log that does not end with `[EXIT]` means the last run crashed or was killed; only `[START]` can tell which version an uploaded piece of log came from.

Hide and restore entries carry their **trigger** (`Trigger`: hotkey, mouse button, corner, idle, tray, floating window, settings app, workspace switch, exit and so on). When a user reports that "a window was hidden for no reason", the first step is to find out what triggered it.

### Uploads cover the current run only

`logging::latest_session` takes everything from the most recent `[START]` up to now, looking back one log file if the run spans midnight; the settings app's `current_session_log` command returns exactly this. It does not simply take a fixed number of trailing lines, because that would mix in earlier runs and also miss the version and data folder recorded at the beginning of the current one. If the result exceeds the upload budget (`verhub::LOG_EXCERPT_MAX`), the first line and the tail are kept, with a note in between saying how many lines were omitted: the first line holds the version, the tail shows what went wrong, and neither can be left out.

### Reading logs in the settings window

The log viewer uses the `log_dates` and `read_log` commands: `logging::read_entries` reads the files by date and splits them into entries, and a line that does not start with a timestamp is joined to the entry before it. At most 4 MB is read at a time (`LOG_VIEW_MAX`), keeping the newest part. Filtering and searching live in `lib/domain/logview.js` in the frontend. If you change the line format, change `format_entry` and `parse_entry` together.

::: warning Logs may be uploaded by users
The feedback feature in the settings window sends logs to Verhub, so **window titles must never appear** in the logs (they may be file names, chat contacts or web page titles). Always refer to a window by "process name + handle + PID", and to a window rule by "index + process name". `logging.rs` replaces the user folder with `%USERPROFILE%` centrally, so individual call sites do not need to.
:::

### What an error entry contains

- **Subject**: the path, PID, hotkey, pipe name and so on that had the problem. Pass paths with plain `display()` (redaction is up to the logging layer).
- **Cause**: `wide::win_err` for system APIs (message + hexadecimal error code); `{e}` directly for IO and child process errors.
- **Consequence**: which feature is unavailable as a result and whether data may be lost, rather than just "failed".
- **Location**: use the `log_error!` / `log_warn!` macros, which append `file:line` automatically.

For example (logs are always in Simplified Chinese; this one says that reloading the configuration failed, the change did not take effect and the core is still using the last configuration it loaded): `重新加载配置失败，本次改动未生效，核心仍在用上一次加载的配置: <path> — <cause> (runtime/commands.rs:123)`.

## Display language

The core and the settings app share `Lang` (`zh-CN` / `en` / `zh-TW`) and the resolution of the language preference from `crates/common`, but each maintains its own strings:

| Location | Form | Description |
| --- | --- | --- |
| `crates/common/src/i18n/catalog.rs` | A `Msg` enum + a `match` for each of the three languages | Tray menu, notifications, access password prompt, IPC errors; `tf()` replaces `{name}` placeholders |
| `apps/config/ui/src/locales/*.js` | Flat key-value tables | All strings in the settings window; `t(key, params)` looks them up and replaces placeholders |

- The effective language is determined by `setting.language`: `auto` infers it from the system display language (the core uses `GetUserDefaultLocaleName`, the frontend `navigator.language`), falling back to Simplified Chinese if it cannot be inferred.
- After saving the configuration, the settings window sends `reload_config` and the core updates its language accordingly, so changing the language restarts neither process.
- **Logs are not part of i18n** and are always in Simplified Chinese, so that problems can be investigated regardless of the user's language.
- `NO_TITLE` (`"无标题窗口"`) is a sentinel value shared between the processes and written to `config.json`. It **does not change with the language** and is translated only for display.

## Frontend architecture

The settings window's frontend uses Svelte 5 + Vite, with a borderless custom-drawn window, light and dark themes, and automatic saving. See [Frontend & settings UI](/en/dev/frontend).
