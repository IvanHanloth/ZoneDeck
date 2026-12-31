---
title: IPC protocol
description: "The named pipe protocol between the settings window and the core: every command and response, how access passwords are handled, the heartbeat for paused monitoring, and typical sequences."
---

# IPC protocol

The settings window (`config.exe`) and the resident core (`ZoneDeck.exe`) communicate over a **named pipe**. The protocol is defined in `crates/common/src/ipc.rs`, the server is in `crates/agent/src/ipc.rs`, and commands are carried out in `crates/agent/src/runtime/commands.rs`.

## Transport

- Pipe name: `\\.\pipe\zonedeck`.
- Encoding: **one JSON object per line**, separated by `\n`. The client sends one `Command`, and the server replies with one `Response`.
- The client is wrapped as `PipeClient`. It retries by default (25 times, 40 ms apart); `.fast()` selects **fail-fast** mode (a single attempt), for cases that should not block, such as status polling.
- The pipe is briefly missing between two connections, and does not exist yet while the core is starting, so a failed connection does not mean the core is not running. When the settings window checks the status, it treats the core as not running only if it cannot connect to the pipe and nothing holds the single-instance mutex (`CORE_MUTEX_NAME`).
- Only the current user can access the pipe. When the core runs as administrator, a settings window with standard privileges can still connect.
- Commands are executed by the core's message loop. If there is no result within 3 seconds, the reply is `Error`.

## Command (settings window → core)

Serialized with `#[serde(tag = "cmd", rename_all = "snake_case")]`.

### Queries

| Command | JSON | Purpose |
| --- | --- | --- |
| `GetStatus` | `{"cmd":"get_status"}` | Fetch all state in one round trip; replies with `Status` |
| `GetState` | `{"cmd":"get_state"}` | Query the hidden state only; replies with `State` |
| `GetElevation` | `{"cmd":"get_elevation"}` | Query only whether the core runs as administrator; replies with `Elevated` |
| `GetTemporaryWindows` | `{"cmd":"get_temporary_windows"}` | Get each workspace's [temporary windows](/en/guide/workspaces#temporary-windows); replies with `TemporaryWindows` |

### Hiding and switching

| Command | JSON | Purpose |
| --- | --- | --- |
| `Hide` | `{"cmd":"hide"}` | Hide the current workspace, along with the window groups that follow the hide hotkey |
| `Show` | `{"cmd":"show"}` | Show |
| `Toggle` | `{"cmd":"toggle"}` | Toggle between hidden and shown |
| `SwitchDeck` | `{"cmd":"switch_deck","id":"deck-2"}` | Switch to the given workspace |
| `CycleDeck` | `{"cmd":"cycle_deck"}` | Switch to the next workspace in list order |
| `ToggleSet` | `{"cmd":"toggle_set","id":"set-1"}` | Hide or show one window group; replies with `HiddenSets` |
| `ReleaseWindows` | `{"cmd":"release_windows","hwnds":[..]}` | Window recovery tool: show the given handles again. Windows in the hidden-window records (including those stashed under other workspaces and window groups) are released per whole process, along with unfreezing and unmuting; handles not in the records are simply shown |
| `AdoptWindows` | `{"cmd":"adopt_windows","hwnds":[..]}` | Window recovery tool: hide the given handles and add them to the hidden-window records, so that crash recovery covers them; muting, freezing, pausing playback and minimizing are not applied |

### Settings and control

| Command | JSON | Purpose |
| --- | --- | --- |
| `ReloadConfig` | `{"cmd":"reload_config"}` | Read the configuration again and hot-reload: re-register hotkeys, install or remove hooks, reset timers |
| `SetAutostart` | `{"cmd":"set_autostart","enabled":true,"admin":false}` | Set whether to start with Windows. When `admin` is `true`, a scheduled task with highest privileges is registered; it is only meaningful when `enabled` is `true` |
| `SetHotkeys` | `{"cmd":"set_hotkeys","enabled":false}` | Pause / resume hotkey and mouse monitoring; see [Pausing monitoring and the heartbeat](#pausing-monitoring-and-the-heartbeat) |
| `OpenSettings` | `{"cmd":"open_settings"}` | Open the settings window. When `ZoneDeck.exe` is started while the core is already running, the new process sends this command and exits |
| `ResetPowerStats` | `{"cmd":"reset_power_stats"}` | Reset the power stats to zero. While the core is running this must go through it; otherwise the old values in its memory would be written back over the file |
| `Quit` | `{"cmd":"quit"}` | Quit the core. All hidden windows are restored first |
| `YieldToElevated` | `{"cmd":"yield_to_elevated"}` | Give way to an administrator instance that started late: accepts and exits if it runs with standard privileges and is not hiding anything; replies with `Yielding` |

## Response (core → settings window)

Serialized with `#[serde(tag = "type", rename_all = "snake_case")]`.

| Response | JSON | Description |
| --- | --- | --- |
| `Ok` | `{"type":"ok"}` | The command succeeded; no extra data |
| `State` | `{"type":"state","hidden":true}` | The current hidden state |
| `Elevated` | `{"type":"elevated","elevated":true}` | Whether the core runs as administrator |
| `Status` | See [`Status` fields](#status-fields) | Aggregated state |
| `AuthRequired` | `{"type":"auth_required"}` | The action has not run yet; the core is waiting for the user to enter an access password. See [Access password](#access-password) |
| `HiddenSets` | `{"type":"hidden_sets","ids":["set-1"]}` | The window groups that are currently hidden |
| `Yielding` | `{"type":"yielding","accepted":true}` | Whether the core agrees to give way |
| `TemporaryWindows` | See [`TemporaryWindows` fields](#temporarywindows-fields) | Each workspace's temporary windows |
| `Error` | `{"type":"error","message":".."}` | Error message |

::: info Error messages follow the display language
The text of `Error.message` comes from the core's message catalog and changes with `setting.language`. It is meant to be shown to the user; do **not** treat it as a stable identifier to branch on.
:::

### `Status` fields

```json
{
  "type": "status",
  "hidden": false,
  "elevated": false,
  "monitoring": true,
  "auto_hide_enabled": false,
  "active_deck": "default",
  "config_rev": 0,
  "hidden_sets": [],
  "auth_pending": false
}
```

| Field | Type | Description |
| --- | --- | --- |
| `hidden` | bool | The main hidden state: whether the current workspace, or a window group that follows the hide hotkey, is hidden |
| `elevated` | bool | Whether the core runs as administrator |
| `monitoring` | bool | Whether the core is listening for hotkey and mouse input; `false` while paused by `SetHotkeys` |
| `auto_hide_enabled` | bool | Whether idle auto-hide is on for the current workspace |
| `active_deck` | string | Id of the current workspace |
| `config_rev` | number | How many times the core has written the configuration itself; see below |
| `hidden_sets` | string[] | Ids of the hidden window groups |
| `auth_pending` | bool | Whether the core is waiting for the user to enter an access password |

The last five fields take default values when missing, so a newer settings window can read replies from an older core.

### `config_rev` and configuration sync

The core writes `config.json` itself in the following cases, and `config_rev` goes up by 1 with each write: switching workspaces, toggling auto-hide from the tray menu, adding open windows, creating a new workspace from open windows, and undoing an unverified workspace switch while reloading the configuration. It starts from 0 each time the core starts.

The settings window remembers the value that goes with its copy of the configuration and acts on it:

1. The value changed and there are no unsaved changes: reload the whole configuration.
2. The value went up and there are unsaved changes: compare before saving, give up this write, reload the configuration and ask the user to redo the change.
3. The value went down: the core has restarted, so reload the configuration from disk to get back in sync.

### `TemporaryWindows` fields

```json
{
  "type": "temporary_windows",
  "groups": [
    {
      "deck_id": "default",
      "windows": [
        {"hwnd": 132456, "title": "..", "process": "notepad.exe", "path": "C:\\..", "visible": true}
      ]
    }
  ]
}
```

`groups` lists only workspaces that have temporary windows, in configuration order. `visible` is `false` when the window is currently hidden with its workspace.

## Access password

Workspaces and window groups can have an [access password](/en/guide/access-password). When protected windows are about to be shown, the core does not act right away; it returns `AuthRequired` and asks the user for the password. **Once the password is accepted, the core carries out the action itself**, and the client does not need to send the command again. Hiding never needs a password.

| Command | When it returns `AuthRequired` |
| --- | --- |
| `SwitchDeck`, `CycleDeck` | The target workspace has a password |
| `Show`, `Toggle` | A workspace or window group about to be shown has a password |
| `ToggleSet` | Showing a window group that has a password |
| `ReleaseWindows` | A given window belongs to a hidden workspace or window group that has a password |
| `Quit` | A workspace or window group that has a password is hidden |
| `ReloadConfig` | The new configuration changes the current workspace to one that has a password. All other changes take effect as usual; the switch is put on hold and `active_deck` is written back to its previous value |

Only one request can be waiting for verification at a time:

- Sending the same command again leaves the existing prompt or listener as it is and returns `AuthRequired` again.
- Hiding, quitting or another action that needs verification replaces it.
- When the user cancels, enters a wrong key sequence or runs out of time, `auth_pending` goes back to `false` and the action does not run.

Passwords are never sent over the protocol. The core receives them directly through its prompt or keyboard listener; the settings window only learns from `auth_pending` whether the core is still waiting. For the implementation in the core, see [Architecture](/en/dev/architecture#access-password).

## Pausing monitoring and the heartbeat

The settings window uses `SetHotkeys { enabled: false }` to pause the core's monitoring temporarily while **recording / adjusting hotkeys**, to avoid accidental triggers. The pause is **stateful** and has to be renewed by a continuous heartbeat:

| Constant | Value | Meaning |
| --- | --- | --- |
| `SUSPEND_TIMEOUT_MS` | `15000` | Watchdog period: if no heartbeat arrives for this long, the core resumes monitoring automatically |
| `SUSPEND_HEARTBEAT_MS` | `4000` | Suggested interval at which the settings window resends the heartbeat (must be well below the timeout) |

::: info Why a watchdog
If the settings window crashes or is killed while monitoring is paused, it has no chance to send the resume command. The core then **resumes monitoring automatically** after the timeout, so the user's hotkeys are never left dead for good.
:::

## Typical sequences

```
Configuration saved ──▶ reload_config ──▶ core hot-reloads ──▶ ok
Status polling (every 2s) ──▶ get_status(fast) ──▶ status{hidden,elevated,monitoring,config_rev,..}
Entering the key selection area ──▶ set_hotkeys{false} + periodic heartbeat ──▶ core pauses monitoring
Leaving / losing focus ──▶ set_hotkeys{true} ──▶ core resumes monitoring
```

Switching to a workspace that has a password:

```
Settings window                       Core                                      User
   │ switch_deck{id}                     │                                         │
   ├────────────────────────────────────▶│ target has a password; does not act     │
   │◀──────────────────── auth_required ─┤ shows a prompt, or listens silently ───▶│
   │                                     │                                         │
   │ get_status (every 600ms)            │                                         │
   ├────────────────────────────────────▶│                                         │
   │◀───────── status{auth_pending:true} ┤                                         │
   │                                     │◀────────── enters the correct password ─┤
   │                                     │ puts the old workspace away,            │
   │                                     │ restores the target workspace           │
   │ get_status                          │                                         │
   ├────────────────────────────────────▶│                                         │
   │◀ status{auth_pending:false,         │                                         │
   │         active_deck:id,config_rev+1}┤                                         │
```

When quitting the core, the settings window queries the status every 250 ms. If the pipe cannot be reached 3 times in a row, the core is considered to have exited; if `auth_pending` is `false` 12 times in a row while the core is still running, the user is considered to have canceled.
