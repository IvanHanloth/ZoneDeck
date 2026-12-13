---
title: Architecture
---

# Architecture

ZoneDeck v3 uses a **two-process architecture** that separates the **core from the settings program**, connected by a **named pipe**. This chapter covers the overall design and the project layout.

## Two-process overview

```
┌────────────────────────────────────────────────────────────────┐
│ Interactive user session (Session 1+)                            │
│                                                                  │
│  ┌──────────────────────────┐        ┌────────────────────────┐ │
│  │ ZoneDeck.exe (resident)   │        │ config.exe             │ │
│  │ Pure native Rust, ~350KB  │◀─IPC──▶│ Tauri (Rust + WebView) │ │
│  │ Hidden message window     │ named  │ Opened on demand,      │ │
│  │ + wndproc                 │ pipe   │ exits when closed      │ │
│  │ • RegisterHotKey hotkeys  │        │ • Binding / recording  │ │
│  │ • WH_MOUSE_LL mouse       │        │ • Options / about      │ │
│  │ • GetLastInputInfo idle   │        │ • Elevation / recovery │ │
│  │ • Enumerate/hide/show     │        └────────────┬───────────┘ │
│  │ • Core Audio muting       │                     │ read/write   │
│  │ • NtSuspend freezing      │        ┌────────────▼───────────┐ │
│  │ • Tray icon / balloons    │        │ config.json (data folder) │
│  │ • Startup (task/registry) │        │ hot-reloaded on reload │ │
│  └──────────────────────────┘        └────────────────────────┘ │
│         ▲ starts at logon                                        │
└─────────┼────────────────────────────────────────────────────────┘
          │ Scheduled task (logon trigger, highest privileges) / registry Run fallback
```

## Key design decisions

### The core must run in the interactive user session

The core **cannot** be a Session 0 Windows service, or it could not enumerate and hide user windows or install hooks. It therefore runs as an ordinary program in the user session, started at logon.

### Inter-process communication (IPC)

- Uses the named pipe `\\.\pipe\zonedeck`, with **one JSON object per line** (`Command` / `Response`).
- After the settings are saved, the settings window sends `reload_config`; the core **hot-reloads** and re-registers hotkeys, hooks and timers, **without restarting**.
- For protocol details see [IPC protocol](/en/dev/ipc-protocol).

### All monitoring is user-mode; no kernel driver

| Capability | API used | Notes |
| --- | --- | --- |
| System-wide hotkeys | `RegisterHotKey` | The most standard and complete trigger mechanism |
| Hooked hotkeys | `WH_KEYBOARD_LL` | Installed only when a hotkey enables the low-level keyboard hook, or uses a modifier-only / multi-key combination |
| Mouse / corners | `WH_MOUSE_LL` | Installed only when mouse or corner triggers are enabled |
| Idle detection | `GetLastInputInfo` | No need to monitor the keyboard continuously |

No kernel driver is involved, which reduces false positives and security risk.

### Privilege model

The core defaults to `asInvoker` and **does not force UAC**. Only these two need administrator, obtained on demand through "Restart core as administrator" in the settings window:

- Enhanced freezing (`pssuspend64.exe`);
- Highest-privilege scheduled-task startup.

## Project layout (Cargo workspace)

Five layers, with dependencies pointing one way only: **upper layers may use lower ones, never the reverse.**

```
zonedeck-common ← zonedeck-domain ← zonedeck-platform ← zonedeck-picker

zonedeck-agent   → common, domain, platform            tray runtime (core.exe)
apps/config      → common, domain, platform, picker    settings app (zonedeck-config.exe)
```

The settings app does **not** link agent — the tray runtime's message loop, hooks and state
machine never end up inside it. Nor does agent link picker: window picking is something you
do in the settings UI, and the resident core has no use for it.

```
ZoneDeck/
├── Cargo.toml                      workspace (incl. tuned release profile)
├── crates/
│   ├── common/                     Data and protocol (no platform deps, builds anywhere)
│   │   └── src/
│   │       model.rs      WindowInfo / WindowRule / ProcessRule (serde-compatible with old config.json)
│   │       config/       In-memory config and its file I/O, split by topic:
│   │                     hotkey (hotkey combinations and mouse triggers) / tray (tray look and clicks)
│   │                     setting (general settings) / deck (per-workspace fields and overrides)
│   │                     store (atomic writes, schema migration, corruption quarantine)
│   │       matching.rs   Window / process rule and whitelist matching
│   │       paths.rs      Data-folder resolution (%APPDATA% when installed, in place when portable)
│   │       ipc.rs        Command/Response protocol + PipeClient
│   │       i18n/         Language tags and resolution + message catalog (catalog.rs)
│   │       logging.rs    Levelled file log (daily rotation, level filter, redaction, panic hook)
│   │
│   ├── domain/                     Pure logic and ports (no platform deps; testable without a window session)
│   │   └── src/
│   │       ports/        What the logic asks of the outside world; implemented by the platform layer:
│   │                     WindowManager (enumerate/hide/show), Effects (mute/freeze/pause media)
│   │       hide/         Target selection + HideController (two-phase plan/commit, with dead-handle
│   │                     pruning and window/process identity checks before restoring);
│   │                     its cases live in hide/tests.rs
│   │       recovery.rs   Crash-recovery snapshot (intent persisted first, atomic write, stamped with
│   │                     boot time and process creation time)
│   │       stats.rs      Power-efficiency tallies and throttled persistence
│   │       hotkey.rs     Parsing, formatting and virtual-key mapping for hotkey combinations
│   │       idle.rs       The auto-hide rule (reading actual idle time lives in the platform layer)
│   │       gesture.rs    Mouse button and corner binding table: what a streak fires, whether to wait for a longer one
│   │
│   ├── platform/                   Win32 adapters: implementations of the domain ports + system facilities
│   │   └── src/
│   │       window.rs     Win32 WindowManager (enumerate/hide/show/placement)
│   │       effects.rs    Win32 Effects (WinEffects)
│   │       effects_worker.rs  Dedicated side-effect thread (FIFO queue; the message loop only does SW_HIDE)
│   │       process/      freeze (NtSuspend + pssuspend64 enhanced freeze) / efficiency (EcoQoS)
│   │                     / elevation (admin detection + UAC relaunch)
│   │       media/        audio (Core Audio session mute) / session (precise SMTC pause) / keys (media keys)
│   │       input/        hooks (dedicated hook thread) / keyboard / mouse / modifiers / capture / release (key-ups posted before hiding) / breaks (unlock, resume and similar notices)
│   │       ui/           tray / tray_badge / app_icons / toast / float_window / monitor / icon
│   │       hotkey.rs     RegisterHotKey registration and occupancy probing (parsing lives in domain)
│   │       autostart.rs  Startup entry (scheduled-task XML with auto-restart + registry fallback)
│   │       win_event.rs  SetWinEventHook window tracking (destroy/show/title change)
│   │       clock.rs / locale.rs / idle.rs   System time, UI language, idle time
│   │       logging.rs / i18n.rs             Wire the system clock and language into common
│   │       single_instance.rs  Named-mutex single instance
│   │
│   ├── picker/                     Overlay window picker
│   │   └── src/{lib,snapshot}.rs   One implementation shared by the settings app's
│   │                               "Bind window" (Bind) and "Inspect window" (Inspect)
│   │
│   └── agent/                      Resident core (bin: core.exe)
│       └── src/
│           main.rs       Single instance, logging init, elevation handover
│           ipc.rs        Named-pipe server (backs off and retries on failure, never exits)
│           runtime/      The agent window: AgentState orchestration + message loop, with its
│                         methods grouped by concern:
│                         hotkeys (registration and conflict memory) / decks (workspace switching)
│                         hide_flow (hide/restore orchestration) / capture (adding open windows)
│                         tray_ui (icon, badge, notifications) / persist (writing to disk)
│                         commands (IPC commands) / menu / click / log_fmt
└── apps/config/                    Settings app (Tauri 2 + Svelte 5)
    ├── src-tauri/  Rust backend + tauri.conf.json + capabilities
    │   └── src/
    │       lib.rs        Wiring only: register commands, init logging, start Tauri
    │       paths.rs      This app's own folders and files
    │       core_proc.rs  Dealings with the core process (start/restart/quit/status)
    │       commands/     Commands the UI can call, grouped by topic:
    │                     config / windows / power / hotkeys / system / verhub / analytics
    │       verhub.rs     Verhub client (versions/announcements/feedback/logs/links, via verhub-sdk)
    │       analytics.rs  Anonymous usage stats (event names and properties are allow-listed;
    │                     nothing is collected or written before consent)
    ├── ui/         Frontend source (Vite + Svelte 5)
    │   └── src/
    │       components/  pages (routed pages) / sections (settings blocks reused across pages)
    │                    widgets (lists, pickers, cards) / modals / shell (app chrome)
    │                    fluent (design-system controls)
    │       lib/         ipc (Tauri bridge + a dev-build-only mock)
    │                    stores (app state by topic: app/core/windows/save/
    │                            updates/telemetry/session/toast/decks…)
    │                    domain (pure logic + vitest cases) / ui (theme, nav, text handling)
    │                    services (verhub, analytics)
    │       locales/     Three-language catalogs, with zh-CN.js as the baseline
    └── dist/       Frontend build output (gitignored; produced from ui/ by vite build)
```

::: tip Why common / domain / platform are separate
Neither `common` nor `domain` touches the Windows API: the first is data and protocol, the
second is decision logic. Anything needing the outside world goes through a trait in
`domain::ports`, implemented by `platform`.

Two things follow. Hiding, restoring and workspace stashing can be tested end to end against
fake implementations, with no real window session. And the settings app no longer has to link
the entire tray runtime just to reach a handful of helpers.
:::

## Data folder

The configuration (`config.json`), logs (`logs/`), the recovery snapshot (`recovery.json`), the hidden tray icon record (`tray_icons.json`), the power stats (`stats.json`) and the cache (`verhub_cache.json`) all live in a single **data folder**, resolved by `crates/common/src/paths.rs`. Installed and portable copies are treated differently:

| Case | Data folder | `DataDirKind` |
| --- | --- | --- |
| Installed copy | `%APPDATA%\ZoneDeck` | `Installed` |
| Portable copy, program folder writable | The program folder | `Portable` |
| Portable copy, program folder not writable | `%APPDATA%\ZoneDeck` | `PortableFallback` |

A portable copy keeps its data in the program folder, so copying that folder takes the whole setup along. An installed copy cannot do the same: the installer may land in `Program Files`, which normal privileges cannot write to, so every save from the settings program would fail with `os error 5`.

### Telling the two apart

By looking for traces of an installation in the program folder (`paths::is_installed`):

1. `installed.marker`, dropped by the installer (shipped via `[Files]`, removed on uninstall);
2. the uninstaller `unins*.exe` — a fallback, so that a deleted marker does not send the data back into `Program Files`. The number increases with repeated installs, hence the prefix match.

::: warning The test must be a file, never a privilege check
The core may run as administrator while the settings program does not: the core can write inside `Program Files`, the settings program cannot. If each side picked a folder based on what it could write to, the two would read different configs and the user's changes would appear to have no effect. Looking at files makes both sides agree by construction — which is also why an installed copy never probes for writability at all; the answer is the user folder either way.
:::

### Fallback and migration

When a portable copy finds the program folder unwritable it falls back to the user folder and records `PortableFallback`. The core writes that to the log; the settings program reads it through the `data_location` command and shows a notice explaining that this is a permissions problem and how to change it (see `DataNoticeModal.svelte`). Nothing else is affected.

Whenever the user folder is used, a `config.json` in the program folder is moved across: copied first, then the original is deleted on a best-effort basis. An existing config at the destination is left untouched — that is the one currently in use — and the old file is left alone as well. If the original cannot be deleted (no write permission, or the file is in use) it simply stays; it is never read again.

Data left behind by the brand rename (Boss Key → ZoneDeck) migrates automatically as well: whenever the data folder is located, an existing `%APPDATA%\BossKey` is renamed wholesale to `%APPDATA%\ZoneDeck` if the latter does not exist yet; if the rename is blocked because the old folder is in use, only `config.json` and `recovery.json` are copied, and the leftovers are handled by the uninstaller or `cleanup.ps1`. The old log prefix `BossKey-` is still recognised by retention cleanup and session lookback (on the same date the new prefix sorts first). Autostart entries registered under the old names (the `BossKeyAutostart` scheduled task and the `Boss Key Application` registry value) are migrated at core startup: the new name is registered first, with the original privilege preference, and only then are the old entries cleaned up. During an installer upgrade the installer has to delete the old watchdog task before it can replace files, so it writes a migration marker (`HKCU\Software\ZoneDeck\MigrateAutostart`) beforehand for the core to pick up on first launch. Before starting, the core also probes the old mutex `BossKey_SingleInstance_Mutex`: if the old core is still running it shows a warning and exits, avoiding two cores running at once and avoiding moving the data folder out from under the running old core.

::: tip The settings window's browser data lives elsewhere
Following the identifier in `tauri.conf.json`, Tauri puts the WebView2 user data in `%LOCALAPPDATA%\cn.hanloth.zonedeck.config`. It is not part of the data folder and is not managed by `paths.rs`. Both the installer's uninstaller and the `scripts/cleanup.ps1` shipped with the portable edition remove it.
:::

The data folder actually in use, and how it was chosen, are written to the log's `[START]` marker on every start; check that first when diagnosing read/write failures (the user folder in the path is redacted to `%USERPROFILE%`).

## Workspaces and configuration layers

Each workspace is a set of window / process rules, a direct hotkey, and its Custom items over Global settings. The fields a workspace can customize (`DeckScope`, 15 of them; see [Configuration fields](/en/dev/config-reference#per-workspace-fields)) are stored in three layers:

| Layer | Location | Description |
| --- | --- | --- |
| Global settings | `global_scope` | The defaults for every workspace |
| Custom | `decks[].overrides` | Sparse: only Custom items are stored; anything else follows Global settings, including later changes to them |
| Effective copy | These 15 fields in the top-level `setting`, plus the top-level `window_rules` / `process_rules` | Global settings with the active workspace's Custom items applied (`DeckOverrides::resolve`), plus the active workspace's rules |

At run time the core reads only the effective copy. `Config::normalize` recomputes it on every load, which is why editing these top-level fields by hand has no effect. Hotkeys and the remaining settings are not part of `DeckScope`: they are read and written at the top level and apply to every workspace. The settings window's workspace pages spread "global + overrides" out for the controls to bind to, and write back only the items that changed (`pages/DeckScope.svelte`, `lib/domain/scope.js`).

### Switching workspaces

The tray menu, direct hotkeys and "Cycle workspaces" all go through `switch_deck` (`crates/agent/src/runtime/decks.rs`). The active workspace's hidden-window records are held by `HideController`; every other workspace's are stashed in `deck_stash`. A switch is a handover:

1. **Put the active workspace away**: if its bound windows are not hidden yet, hide them once using its own settings (`Trigger::DeckSwitch`). This pass takes only windows matched by rules (`TargetMode::RulesOnly`): the foreground window is not included, and a settings window matched by a rule is dropped. The whole hidden-window record is then stashed under that workspace.
2. **Swap the configuration**: load the target workspace's rules and effective values into the top level, normalised the same way as on load.
3. **Bring the target back**: take the records it stashed last time and restore those windows.
4. **Finish**: persist the configuration and `recovery.json`, re-register hotkeys and hooks for the new configuration, and bring the tray icon in line; show the switch notification when `notifications.deck_switch()` is true.

When **Activate** is clicked in the settings window, the UI saves the new `active_deck` and sends `reload_config`; while reloading, the core sees that the active workspace changed and performs the same handover (put the old one away, then restore the target), just without the notification. Windows still stashed under a workspace that has since been deleted are released by `release_orphan_decks` during the reload.

Whenever the core writes the configuration itself (switching workspaces, toggling auto-hide from the tray menu, Add open windows, New workspace from open windows), `Status.config_rev` goes up by one and the settings window reloads its copy, so an older copy never overwrites what the core wrote; see [IPC protocol](/en/dev/ipc-protocol).

## Inside the core: the agent message loop

`crates/agent/src/runtime/` is the hub: it creates a **hidden message window**, runs the Windows message loop, and aggregates these event sources:

- Hotkeys (`WM_HOTKEY`);
- The mouse hook (middle / side buttons, corners);
- The named-pipe server (commands from the settings window);
- Timers (idle detection, state maintenance, and so on);
- Window events (`SetWinEventHook`: top-level window destroy / show / title change);
- Tray icon interaction.

Message-loop state lives in a `RefCell`: the modal loops of the tray / floating-window menus (`TrackPopupMenu`) re-enter `wndproc`, and events arriving during re-entry fail the borrow and are safely dropped, so no aliased mutable references can exist. The IPC thread retries pipe creation with backoff (1s → 5s → 30s) instead of exiting.

### Low-level input hooks do not share the message loop's thread

`WH_MOUSE_LL` / `WH_KEYBOARD_LL` callbacks are dispatched by the **installing thread's message pump**, and the system's input thread waits for the hook chain to return before delivering the event onward. Sharing a thread with the agent means enumerating windows, writing the recovery file, or handling system-wide window events would directly slow down global mouse and keyboard input; a single callback exceeding `LowLevelHooksTimeout` (300ms by default) also makes the system drop that event.

`input_hooks.rs` therefore runs a dedicated thread that does nothing but pump messages for these two hooks, at above-normal priority. The callbacks only perform in-memory checks and `PostMessageW` (the hottest path, mouse movement, takes no lock — samples live in atomics). The agent thread issues install/uninstall requests synchronously through a message-only window and uses the return value to decide whether to fall back (when the keyboard hook cannot be installed, hooked hotkeys degrade to `RegisterHotKey`, and combinations `RegisterHotKey` cannot express do not take effect for that run).

After an unlock, a resume from sleep, or a return from the secure desktop (UAC, Ctrl+Alt+Del), this thread reinstalls whichever hooks are in place and resets modifiers and held keys to the current system state: key-ups are missed in the meantime, and Windows may have removed the hooks without notice. `input/breaks.rs` subscribes to these notifications on the hook thread itself, so they are serialized with the key callbacks.

The mouse hook only counts clicks and detects corners: which click of a streak (within the multi-click interval) a button has reached, or which corner the cursor entered, is posted to the agent as `WM_MOUSE_TRIGGER`. The agent decides what fires by looking up the binding table (`zonedeck_domain::gesture::GestureTable`, one set of bindings for the active workspace and one per window group): a gesture bound to several targets fires them all, and when the same button also has a longer streak bound, the shorter one waits one multi-click interval and is dropped if another click arrives. The hook is installed only while any button or corner is bound.

The agent thread's own priority is **not** raised: it does the heavy work — enumeration, freezing, persistence — and raising it would only steal CPU from foreground programs.

Window events keep the hidden records maintained in real time: when a hidden window is destroyed or shown externally, its record is removed and persisted immediately; title changes are synced into hidden records and exact window rules (in memory only, written out with the next regular persist), so reacquisition and refinding by "title + process path" always work on fresh data. On restore, records with dead handles are additionally refound among currently invisible windows by "process path + title".

When hiding or showing is triggered, `HideController` orchestrates it with a two-phase, intent-first flow: `plan_hide` computes the execution plan (pruning stale records and backfilling PIDs) → the planned snapshot is written to `recovery.json` (persist first, act second — a crash mid-hide loses no records) → `commit_hide` hides the windows synchronously (`SW_HIDE`) and hands muting / freezing / pausing media to the dedicated side-effect thread (`effects_worker.rs`), executed asynchronously in FIFO order — the message loop is never blocked by slow operations (audio enumeration, waiting on pssuspend), so hotkeys and the UI stay responsive.

The order within the queue matters: pause media → mute → settle → freeze. Freezing stops a process from responding to messages at all, so freezing before the hide has finished painting leaves a ghost of the window on screen; the pause command likewise needs time to be handled by the target program. Hence a single settle before the batch of freezes (`FREEZE_SETTLE_DELAY`, once per batch, skipped when there is nothing to freeze). Muting is deliberately not placed behind that wait — it goes through the audio session and does not care whether the target process is running.

Pausing media takes two routes. First, SMTC (`media.rs`) issues an explicit pause to individual sessions, touching only those that belong to a hidden process and are actually playing. Targets it cannot match (no registered SMTC session, or an AUMID that does not line up with the image path) fall back to the global media key — and only once those targets are confirmed to be making sound, because that key is a play/pause **toggle**: sent while nothing is playing, it starts playback instead. Waiting on SMTC blocks indefinitely, so the whole call is handed to a temporary thread with a deadline; on timeout it is treated as "nothing was paused", which keeps it from holding up the resumes queued behind it.

When restoring (showing), every record is validated first: the handle must still exist and still belong to the original process (`IsWindow` + PID comparison), and frozen / efficiency-mode records must match the process creation time — both handles and PIDs are recycled by the system, and records that fail validation are skipped and reported truthfully in the log.

Muting is the exception: it is **not** gated on the process still being alive. Muting reaches every session of the same image, so sessions belonging to other processes of that executable still need unmuting even after the target itself has exited — they are found again through the image path stored in the record. Mistakes are held off by the per-session bookkeeping in `audio.rs`: only sessions this program actually flipped from unmuted to muted are ever unmuted, so a mute the user set in the volume mixer stays put. Efficiency mode records its prior state the same way: a process that already had EcoQoS explicitly set keeps it when the mode is lifted. Nothing is paused or resumed on restore — deciding whether playback should continue is left to the user.

::: info Designed for testability
`Effects` is a trait, so tests can inject a mock and verify the hiding orchestration without actually muting or freezing the system. `WindowManager` is a trait for the same reason.
:::

## Stability (three layers of crash self-healing)

1. **Crash logs**: key events and panics are written to `logs/ZoneDeck-YYYY-MM-DD.log` in the [data folder](#data-folder) (rotated daily, retained per `log_retention_days`; 0 disables logging; filtered by `log_level`, which defaults to WARN and above — see [Log levels and redaction](#log-levels-and-redaction)).
2. **Crash recovery**: before any hide action executes, what is *about to be* hidden / frozen / muted is written to `recovery.json` (tmp + rename atomic replace), each record together with the workspace or window group it belongs to. After an abnormal exit the next start goes through `adopt_recovery` → `adopt_from`: every record is checked against the live handle, PID, image name and visibility; matching windows **stay hidden** (the core was killed, the user's intent did not change), records that no longer match are merely dropped and reported per `notifications.on_recovery_mismatch`; a record's processes are only resumed / unmuted / un-throttled when not a single one of its windows could be taken over. Verified records go back to their original workspace drawer or window group, so those with an access password still need it before anything is shown; records whose workspace or window group has been deleted, and records in old-format files that carry no owner, go to the active workspace. Snapshots carry the boot time and process creation times, so stale snapshots from a previous boot are discarded instead of acting on unrelated windows / processes.
3. **Watchdog**: the scheduled task's `RestartOnFailure` (restart within a minute of a crash, up to 3 times). Release builds use `panic = "abort"`, and the panic hook exits with a non-zero code once the log is written — exactly what triggers the scheduled-task restart.

For the user-facing explanation see [Window recovery & crash self-healing](/en/guide/recovery).

### Hiding other apps' tray icons

Windows offers no way to enumerate tray icons, so `ui/app_icons/` locates them in two ways and merges the results:

| System | How icons are located |
| --- | --- |
| Win11 22H2 and later | The registry key `HKCU\Control Panel\NotifyIconSettings` lists the icon identifiers each app has used; they are paired with the app's current windows and checked with `Shell_NotifyIconGetRect` |
| Win10 and early Win11 | The tray is still a standard toolbar control; its buttons are read one by one with `TB_GETBUTTON`, and their attached data holds the icon's window and ID |

Hiding sets `NIS_HIDDEN` through `Shell_NotifyIconW(NIM_MODIFY)`. The icon is not deleted, and the app can keep updating it.

The core does not track who hid an icon: whenever the hidden records or the configuration change, it recomputes the list of apps from the active workspace, every workspace drawer and every window group, and a dedicated thread brings the tray in line. The same happens after the taskbar is recreated. Hidden icons are written to `tray_icons.json` before anything is hidden, so the next start can take over after an abnormal exit; the record carries the boot time and is discarded after a reboot.

## Log levels and redaction

`crates/common/src/logging.rs` provides four levels — `debug` / `info` / `warn` / `error` — plus two session markers, and redacts every entry before it is written. The `log_level` the user picks in the settings program is the **recording threshold**: anything below it is dropped, and the default `warn` keeps only warnings and errors. The level is applied on `reload_config`, so it takes effect without restarting the core.

Classify new log entries as follows:

| Level | What belongs here | Examples |
| --- | --- | --- |
| `error` | A feature is unavailable or data may be lost, and the user needs to know | Agent window creation failed, config parsing fell back to defaults, the recovery file could not be written |
| `warn` | Degraded but still usable, or an anomaly the user will notice | Hotkey registration failed, a hook could not be installed, a rule matched no window, an unclean shutdown was detected |
| `info` | Milestones that occur at most once or twice per run | First launch after an update, which also opens the settings program |
| `debug` | Per-action activity and self-healing steps, needed only while troubleshooting | Details of each hide/restore, successful hotkey registration, tray icon re-attachment |

The two **session markers** bypass the level filter, one of each per run: `[START]` records the version, config schema, effective level and data folder; `[EXIT]` records a clean exit and what caused it (close hotkey, tray menu, a quit command from the settings program, the smoke-test timer). A log that ends without `[EXIT]` means the previous run crashed or was killed, and `[START]` is the only thing that tells you which build an uploaded log excerpt came from.

Hide and restore entries name their **trigger** (`Trigger`: hotkey, mouse button, screen corner, idle timer, tray, floating window, settings program). When a user reports that "windows disappeared out of nowhere", telling these apart is the first step.

### Uploads cover the current run only

`logging::latest_session` takes everything from the most recent `[START]` up to now, looking back one more log file when the run spans midnight; the settings program's `current_session_log` command returns exactly that. A fixed number of trailing lines is not used because it both mixes in earlier runs and drops the version and data folder recorded at the start of this one. When the excerpt exceeds the upload budget ([`verhub::LOG_EXCERPT_MAX`]), the first line and the tail are kept and the number of omitted lines is stated — the first line carries the version, the tail carries the failure, and neither can be lost.

::: warning Logs may be uploaded by users
The feedback feature in the settings program sends log lines to Verhub, so logs must **never contain window titles** (which may be file names, contacts, or page titles). Windows are referred to by process name, handle and PID; window rules by index and process name. The user folder is replaced with `%USERPROFILE%` centrally in `logging.rs`, so call sites do not need to handle it.
:::

### What an error entry carries

- **Subject**: the path, PID, hotkey or pipe name involved; paths go in via `display()` (redaction is the logging layer's job).
- **Cause**: `util::win_err` for Windows APIs (message plus hex code), `{e}` for IO and child-process errors.
- **Consequence**: which feature is now unavailable, or whether data may be lost — not merely that something "failed".
- **Location**: use the `log_error!` / `log_warn!` macros, which append `file:line` automatically.

For example: `重新加载配置失败，本次改动未生效，核心仍在用上一次加载的配置: <path> — <cause> (runtime/commands.rs:123)`.

## Display language

The core and the settings program share `Lang` (`zh-CN` / `en` / `zh-TW`) and preference resolution from `crates/common`, but maintain their strings separately:

| Location | String storage | Notes |
| --- | --- | --- |
| `crates/common/src/i18n/catalog.rs` | A `Msg` enum + a `match` per language | Tray menu, balloons, IPC errors; `tf()` substitutes `{name}` placeholders |
| `apps/config/ui/src/locales/*.js` | Flat key–value tables | Every string in the settings window; `t(key, params)` looks up and substitutes |

- The effective language comes from `setting.language`: with `auto` it is inferred from the system display language (the core uses `GetUserDefaultLocaleName`, the frontend uses `navigator.language`), falling back to Simplified Chinese when it cannot be inferred.
- The settings window sends `reload_config` after saving, so the core picks up the language too — switching language restarts neither process.
- **Logs are excluded from i18n** and are always Simplified Chinese, so problems can be diagnosed across languages.
- `NO_TITLE` (`"无标题窗口"`) is a cross-process sentinel written into `config.json`; it **does not change with the language** and is only translated for display.

## Frontend architecture

The settings frontend uses Svelte 5 + Vite, with a frameless self-drawn window, light/dark themes and automatic saving. See [Frontend & settings UI](/en/dev/frontend).
