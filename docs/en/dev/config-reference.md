---
title: Configuration fields
description: "Reference for every field in config.json: types, defaults and ranges, how workspaces, window groups and access passwords are stored, and the rules for migrating from v2 and v3.2.0."
---

# Configuration field reference

ZoneDeck stores its configuration in `config.json`: in the program folder for a portable copy, and in `%APPDATA%\ZoneDeck` for an installed one. See [Data folder](/en/dev/architecture#data-folder). When the location changes, the old configuration is moved there automatically. Older configurations can be read directly; for the migration rules, see [Compatibility and migration](#compatibility-and-migration). If the file does not exist on first run, defaults are used. The fields are defined in `crates/common/src/config/` and `crates/common/src/model.rs`.

::: tip You normally do not need to edit this by hand
The settings window reads and saves the configuration automatically, so there is usually no need to edit it manually. This page is for developers who need to understand what the fields mean.
:::

## Top level

| Field | Type | Description |
| --- | --- | --- |
| `version` | string | Configuration schema version. Updated only when the structure changes, and unrelated to the program version; currently `v3.3.2.0` |
| `app_version` | string | The **program** version that last ran. If it differs from the current program version, this is the first start after an update, and the core opens the settings window automatically. Empty by default |
| `hotkey` | object | Keyboard hotkeys, all of them global; see below |
| `setting` | object | Main settings; see below. 23 of the fields hold the current workspace's effective values |
| `notifications` | object | Notification switches; see below |
| `verhub` | object | Updates / announcements; see below |
| `decks` | object[] | Workspace list, with at least one entry; see [Workspaces](#workspaces) |
| `sets` | object[] | Window group list, `[]` by default. Same structure as `decks[]`; each group is shown / hidden on its own. For gestures, see [Window group gestures](#window-group-gestures) |
| `pinned_windows` | object[] | [Pinned windows](/en/guide/workspaces#pinned-windows), with the same fields as [window rules](#window-rules); `[]` by default. They show in every workspace and are not put away when switching workspaces; the hide hotkey and window groups can still hide them |
| `active_deck` | string | Id of the current workspace, `"default"` by default |
| `global_scope` | object | Global settings: the defaults for the 23 per-workspace fields |
| `window_rules` | object[] | Window rules (fine-grained); a mirror of the current workspace's rules, so editing it by hand has no effect |
| `process_rules` | object[] | Process rules (coarse-grained); same as above |
| `whitelist` | object[] | Whitelist: exempts programs from hiding / freezing / muting |
| `onboarding` | object | Pending getting-started guide; see below |
| `history` | number[] | Deprecated: cleared on load and no longer written |
| `frozen_pids` | number[] | Deprecated: same as above |
| `hide_binding` | object[] | Flat bindings from *v2*, used only for migration; cleared after migration and not written back |

## Workspaces

The configuration is stored in three layers, corresponding to "Global settings" in the settings window, the custom settings of each workspace, and the values actually in effect:

| Layer | Fields | Description |
| --- | --- | --- |
| Global settings | `global_scope` | The defaults for the 23 per-workspace fields |
| Custom settings | `decks[].overrides` | A workspace's overrides of Global settings; only customized items are written |
| Effective values | These 23 fields in the top-level `setting`; the top-level `window_rules` / `process_rules` | Global settings with the current workspace's custom settings applied; the rules come from the current workspace. This is the only layer the core reads at run time |

::: warning Editing the top-level effective values has no effect
Every time the configuration is loaded, these 23 top-level fields are recomputed from `global_scope` and the current workspace's `overrides`, and the top-level rules are replaced with the current workspace's rules. To edit by hand, change `global_scope`, `decks[].overrides`, or `decks[].window_rules` / `process_rules`.
:::

Hotkeys (`hotkey`) and the other fields of `setting` are global: they are read and written directly at the top level and apply to every workspace. For the user's view, see [Workspaces](/en/guide/workspaces) and [Window groups](/en/guide/window-groups); for how the core switches, see [Architecture](/en/dev/architecture#workspaces-and-configuration-layers).

### `decks[]`

Workspaces (`decks[]`) and window groups (`sets[]`) share one set of fields. Their ids are also in the same namespace and must not repeat.

| Field | Type | Default | Applies to | Description |
| --- | --- | --- | --- | --- |
| `id` | string | | Both | Stable identifier. If empty or duplicated, a new one is assigned on load: `deck-{n}` for workspaces, `set-{n}` for window groups |
| `name` | string | `""` | Both | Display name. When empty, the settings window and the core generate a default name in the current language ("Workspace {n}", "Window group {n}"). The default workspace (id `default`) and the window group migrated from v3.2.0 (id `set-legacy`) have names of their own |
| `hotkey` | string | `""` | Both | Direct hotkey: for a workspace, pressing it switches to that workspace; for a window group, pressing it hides or shows the group (the settings window calls it "Toggle hotkey"). All direct hotkeys are registered at the same time. An empty string means not set |
| `window_rules` | object[] | `[]` | Both | Window rules; for the fields, see [Window rules](#window-rules) |
| `process_rules` | object[] | `[]` | Both | Process rules; for the fields, see [Process rules](#process-rules) |
| `overrides` | object | `{}` | Both | Custom settings; see below |
| `order` | number | `0` | Both | List order, smallest first. On load, the two lists are each sorted and renumbered 0, 1, 2… |
| `adopt_new_windows` | bool | `true` | Workspaces | Whether newly opened windows are added to this workspace as [temporary windows](/en/guide/workspaces#temporary-windows). Always `false` for window groups |
| `follow_main_hide` | bool | `false` | Window groups | Whether the group [follows the hide hotkey](/en/guide/window-groups#following-the-hide-hotkey) and auto-hide. Always `false` for workspaces |
| `guard` | object | Omitted | Both | Access password; see [`decks[].guard`](#decks-guard). Not written when not set |

If `active_deck` points to a workspace that does not exist, it is changed to the first workspace on load. For older configurations without `decks`, see [Compatibility and migration](#compatibility-and-migration). Temporary windows are kept only in the core's memory and are not written to the configuration file.

### `decks[].overrides`

Stored sparsely: only customized items are written. A missing or `null` key follows Global settings, including later changes to them. The available keys are the 23 fields below, and they take the same values as the fields of the same name in `setting`. A new value that happens to equal Global settings still counts as a custom setting; to make an item follow Global settings again, delete its key.

### `decks[].guard`

The [access password](/en/guide/access-password). The file stores only a salted hash, never the password itself, and nothing is logged.

| Field | Type | Description |
| --- | --- | --- |
| `method` | string | `"text"` password ｜ `"keys"` key sequence. An unrecognized value is kept as is, and the workspace or window group stays locked |
| `salt` | string | 16-byte random salt, in hexadecimal |
| `hash` | string | 32-byte PBKDF2-HMAC-SHA256 result, in hexadecimal |
| `rounds` | number | Iteration count, written as `100000`; values above 5000000 are refused |
| `length` | number | Number of keys in the key sequence (3–32); `0` for the `text` method |
| `prefixes` | string[] | Hashes of the first 1, 2, 3… keys of the key sequence, used to check each key as it is pressed; not written when empty |

Changing or turning off a password in the settings window, or deleting a workspace or window group that has one, requires verifying the current password first: on save, the backend compares the new configuration with the one on disk and rejects the whole save if it contains an unverified change. Access passwords guard against other people opening windows through the interface, not against someone who can edit `config.json`. For what to do about a forgotten password, see [Forgotten password](/en/guide/access-password#forgotten-password).

### Per-workspace fields

There are 23 fields, all taken from `setting`, matching `deck_scope!` in `crates/common/src/config/deck.rs` and `apps/config/ui/src/lib/domain/deckScopeFields.json`:

| Page | Fields |
| --- | --- |
| Hiding | `mute_after_hide`, `send_before_hide`, `resume_media_after_show`, `minimize_before_hide`, `hide_current`, `hide_icon_after_hide`, `hide_config_after_hide`, `hide_app_tray_icons` |
| Power & Memory | `freeze_after_hide`, `enhanced_freeze`, `power_scope`, `efficiency_after_hide`, `efficiency_scope`, `trim_memory_after_freeze` |
| Mouse & idle | `mouse_enabled`, `mouse`, `corners_enabled`, `top_left_hide`, `top_right_hide`, `bottom_left_hide`, `bottom_right_hide`, `auto_hide_enabled`, `auto_hide_time` |

The bindings for mouse buttons (`mouse`) and corners (the four `*_hide` fields) vary by workspace. `mouse_enabled` and `corners_enabled` are switches for the whole channel; when one is off, its bindings count as not set. The multi-click interval (`multi_click_ms`), restoring with the same button (`allow_click_restore`), triggering only on fast movement (`corner_fast_only`) and restoring from a corner (`allow_move_restore`) are global and shared by all workspaces and window groups.

### Window group gestures

Window groups (`sets[]`) have the same structure as workspaces, including `overrides`, but `hide_current`, `hide_icon_after_hide` and `hide_config_after_hide` have no meaning for them and are dropped on load. Their gestures **do not follow Global settings**: on load, `mouse_enabled`, `mouse`, `corners_enabled`, the four `*_hide` fields, `auto_hide_enabled` and `auto_hide_time` are always written as explicit values for every window group, with missing ones filled in as "off" (`auto_hide_time` takes the value from `global_scope`). A new window group therefore has no gestures at all. The remaining fields follow Global settings just as in a workspace, and can also be customized.

- A window group's mouse buttons and corners toggle only that group, with the same effect as its direct hotkey: if it is showing, it is hidden; if it is hidden, it is shown only when restoring with the same button / from a corner is on.
- A window group's idle auto-hide hides only that group, after its own idle time. It hides only once per idle period, so a group brought back in the meantime is not hidden again right away.
- When the same gesture is bound to several targets (the current workspace and window groups, or several window groups), all of them are triggered, each toggling itself.
- When the same button is bound with different click counts on different targets and the modifiers also match (for example, a double click in one place and a triple click in another), the shorter one waits until the multi-click interval has passed without another click before it triggers; if another click arrives, it is dropped.

## `hotkey`

All keyboard hotkeys are global and do not change with the workspace; each workspace's direct hotkey is in [`decks[].hotkey`](#decks). Every hotkey consists of three fields: the combination itself, whether to use the low-level keyboard hook, and whether to keep the key press from being passed through.

| Combination | Low-level keyboard hook | Don't pass through | Default combination | Function (group on the Hotkeys page) |
| --- | --- | --- | --- | --- |
| `hide_hotkey` | `hide_hook` | `hide_intercept` | `"Ctrl+Q"` | Hide / show current workspace (Hide & show) |
| `hide_only_hotkey` | `hide_only_hook` | `hide_only_intercept` | `""` | [Hide current workspace only](/en/guide/hotkeys#keyboard-hotkeys) (Hide & show) |
| `show_only_hotkey` | `show_only_hook` | `show_only_intercept` | `""` | [Show current workspace only](/en/guide/hotkeys#keyboard-hotkeys) (Hide & show) |
| `hide_foreground_hotkey` | `hide_foreground_hook` | `hide_foreground_intercept` | `""` | [Hide foreground window](/en/guide/hotkeys#keyboard-hotkeys) (Hide & show) |
| `deck_cycle_hotkey` | `deck_cycle_hook` | `deck_cycle_intercept` | `""` | Cycle workspaces (Workspaces) |
| `capture_windows_hotkey` | `capture_windows_hook` | `capture_windows_intercept` | `""` | Add open windows (Workspaces) |
| `capture_deck_hotkey` | `capture_deck_hook` | `capture_deck_intercept` | `""` | New workspace from open windows (Workspaces) |
| `close_hotkey` | `close_hook` | `close_intercept` | `"Win+Esc"` | Stop background service (Application) |

- An empty combination means not set, and the core does not register it.
- All `*_hook` and `*_intercept` fields default to `false`. Only the keyboard hook can [keep keys from being passed through](/en/guide/hotkeys#low-level-keyboard-hook-and-pass-through), so when `*_intercept` is true, the `*_hook` in the same row is also set to true on load.
- While recording, the settings window checks whether the combination duplicates another ZoneDeck hotkey (including each workspace's direct hotkey), and a duplicate cannot be saved. If a duplicate is created by editing the configuration by hand, the core registers only one of them, logs a warning and shows a notification saying which one it duplicates.

Hotkey strings support [richer combinations](/en/guide/hotkeys#keyboard-hotkeys): several main keys joined with `+` (up to four, such as `"Q+W"`), or only modifier keys for a modifier-only hotkey (such as `"Ctrl+Shift"`). Only the keyboard hook can handle these two kinds, so the core uses the hook for them automatically even if the corresponding `*_hook` is off in the configuration. Symbol keys are stored by key position name (`OEM_1`, `OEM_PLUS` and so on) and do not change with the keyboard type.

## `setting`

The 23 fields marked ✓ can be customized per workspace: their top-level values are the current workspace's effective values, and editing them by hand has no effect; see [Workspaces](#workspaces). The other fields are global and are read and written directly at the top level.

| Field | Type | Default | Per workspace | Feature |
| --- | --- | --- | :---: | --- |
| `mute_after_hide` | bool | `true` | ✓ | [Mute after hiding](/en/guide/hiding) |
| `send_before_hide` | bool | `false` | ✓ | [Pause playback as well](/en/guide/hiding): tries to pause media that is playing when hiding |
| `resume_media_after_show` | bool | `false` | ✓ | [Resume playback on restore](/en/guide/hiding): depends on `send_before_hide`; whether to resume is decided at the moment of hiding |
| `minimize_before_hide` | bool | `false` | ✓ | [Minimize windows before hiding](/en/guide/hiding) |
| `hide_current` | bool | `false` (`true` when the key is missing from the file) | ✓ | [Also hide the foreground window](/en/guide/hiding); does not apply when switching workspaces |
| `hide_icon_after_hide` | bool | `false` | ✓ | [Also hide the tray icon](/en/guide/options#also-hide-the-tray-icon): uses the current workspace's effective value; window groups do not have this item |
| `hide_config_after_hide` | bool | `false` (`true` when the key is missing from the file) | ✓ | [Also hide the settings window](/en/guide/options#also-hide-the-settings-window): applies only if the settings window is visible at the moment of triggering; does not apply when switching workspaces; window groups do not have this item |
| `hide_app_tray_icons` | bool | `true` | ✓ | [Also hide the apps' tray icons](/en/guide/hiding#also-hide-the-apps-tray-icons): hides an app's icon when all of its windows are hidden; applies to window groups as well |
| `tray_enabled` | bool | `true` | | [Show the tray icon](/en/guide/notifications#show-the-tray-icon); when false, the icon is never shown, and balloons and badges do not work either |
| `tray_clicks` | object | See below | | [Tray icon click actions](/en/guide/notifications#tray-icon-click-actions) |
| `tray_badges` | object | See below | | [Tray icon status](/en/guide/notifications) |
| `tray_show_tooltip` | bool | `true` | | [Show the tray icon tooltip](/en/guide/notifications) |
| `freeze_after_hide` | bool | `false` | ✓ | [Master switch for process freezing](/en/guide/freeze) |
| `enhanced_freeze` | bool | `false` | ✓ | [Enhanced freezing](/en/guide/freeze#use-enhanced-freezing) |
| `power_scope` | string | `"self"` | ✓ | [Freezing & memory scope](/en/guide/freeze#scope): `self` (target process only) ｜ `tree` (and all its child processes) ｜ `image` (all instances with the same image name). Determines what freezing and memory reduction cover; unknown values are normalized to `self` |
| `efficiency_after_hide` | bool | `false` | ✓ | [Efficiency mode](/en/guide/freeze#efficiency-mode): lowers processes to EcoQoS + low priority after hiding; independent of freezing |
| `efficiency_scope` | string | `"self"` | ✓ | [Efficiency mode scope](/en/guide/freeze#scope); same values as `power_scope`. This scope and the freezing scope do not affect each other |
| `trim_memory_after_freeze` | bool | `false` | ✓ | [Reduce memory usage](/en/guide/freeze#reduce-memory-usage) (applies only to frozen processes) |
| `show_float_window` | bool | `false` | | Floating window (in development) |
| `mouse` | object | See below | ✓ | Bindings for [hiding with mouse buttons](/en/guide/hotkeys#hiding-with-mouse-buttons): which buttons, how many clicks, which modifiers |
| `mouse_enabled` | bool | `true` | ✓ | Whether this workspace uses mouse button triggers |
| `multi_click_ms` | number | `350` | | Multi-click interval (milliseconds, 150–1000), shared by all buttons |
| `allow_click_restore` | bool | `true` | | Restore with the same button: while hidden, pressing the same button again brings the windows back |
| `auto_hide_enabled` | bool | `false` | ✓ | [Idle auto-hide](/en/guide/hotkeys#auto-hide-when-idle) |
| `auto_hide_time` | number | `5` | ✓ | Idle time (minutes, 1–120) |
| `corners_enabled` | bool | `true` | ✓ | Whether this workspace uses screen corner triggers |
| `top_left_hide` / `top_right_hide` / `bottom_left_hide` / `bottom_right_hide` | bool | `false` | ✓ | Which corners are on for [hiding by moving to a screen corner](/en/guide/hotkeys#hiding-by-moving-to-a-screen-corner) |
| `corner_fast_only` | bool | `true` | | Only trigger on fast movement |
| `allow_move_restore` | bool | `false` | | Restore from a corner |
| `distinguish_modifier_sides` | bool | `false` | | [Tell left and right modifier keys apart](/en/guide/hotkeys#telling-left-and-right-modifiers-apart). When on, `LCtrl`, `RCtrl`, `LAlt`, `RAlt`, `LShift`, `RShift`, `LWin` and `RWin` in a combination match only that side; when off, they match either side |
| `log_retention_days` | number | `7` | | [Log retention](/en/guide/options#log-retention) in days (0 = off) |
| `log_level` | string | `"warn"` | | [Log level](/en/guide/options#log-level): `debug` ｜ `info` ｜ `warn` ｜ `error` |
| `autostart_admin` | bool | `false` | | [Start as administrator](/en/guide/options#start-with-windows) (scheduled task method only) |
| `always_admin` | bool | `false` | | [Always run as administrator](/en/guide/options#always-run-as-administrator) (the elevation task must be approved and registered first) |
| `language` | string | `"auto"` | | [Display language](/en/guide/options): `auto` ｜ `zh-CN` ｜ `en` ｜ `zh-TW` |

::: details Old flat mouse switches (deprecated)
`middle_button_hide` / `side_button1_hide` / `side_button2_hide` are used only for deserialization and migration; they are reset after migration and no longer written to the file. Use the `mouse` structure instead.
:::

::: details Old "freeze the whole process tree" switch (deprecated)
`freeze_whole_tree` is used only for deserialization and migration: on load, if the configuration has no `power_scope`, `true` migrates to `power_scope: "tree"` and `false` to `"self"`; the field is then reset and no longer written to the file. Files that already set `power_scope` explicitly are not affected.
:::

::: details Old "click the tray icon to toggle hiding" switch (deprecated)
`click_to_hide` is used only for deserialization and migration: on load, if the configuration has no `tray_clicks`, `true` migrates to `tray_clicks.left: "toggle"` and `false` to `"none"`; the field is then reset and no longer written to the file. If an old configuration does not have this key at all, it is treated as `true` (the old default was on). Files that already set `tray_clicks` explicitly are not affected.
:::

### `setting.tray_clicks`

[Tray icon click actions](/en/guide/notifications#tray-icon-click-actions): each of the three kinds of click is bound to one action: `none` (do nothing) ｜ `toggle` (hide / show current workspace) ｜ `menu` (open the tray menu) ｜ `settings` (open the settings window). Unknown values are normalized to `none`.

| Field | Default | Description |
| --- | --- | --- |
| `left` | `"toggle"` | Single left click |
| `double` | `"settings"` | Double left click. When this is not `none`, a single click runs only after the system's double-click time has passed |
| `right` | `"menu"` | Single right click |

### `setting.mouse`

Each button is a `MouseButton`: `{ enabled: bool, clicks: 1..=3, modifiers: string }`.

| Field | Default | Description |
| --- | --- | --- |
| `left` / `middle` / `right` / `side1` / `side2` | See below | The trigger condition for each of the five buttons |

The multi-click interval and restoring with the same button are at the top level of `setting` (`multi_click_ms`, `allow_click_restore`), not in `mouse`.

::: info Defaults for a fresh installation
A fresh installation turns on **a double click of the middle button** (`middle.enabled = true`, `clicks = 2`), with the other four buttons off. An old configuration without a `mouse` section is read as **all off**.
:::

### `setting.tray_badges`

[Tray icon status](/en/guide/notifications): dot badges in four colors, each bound to one state source. When several states are active at the same time, only one dot is shown, in the priority order **red > green > yellow > blue**.

| Field | Default | Default meaning |
| --- | --- | --- |
| `red` | `"hidden"` | Windows are hidden |
| `green` | `"auto_hide"` | Auto hide is enabled |
| `yellow` | `"hide_current"` | Foreground window hiding is enabled |
| `blue` | `"freeze"` | Process freezing is enabled |

Values for each item: `hidden` (windows are hidden) ｜ `auto_hide` (auto hide is enabled) ｜ `hide_current` (foreground window hiding is enabled) ｜ `freeze` (process freezing is enabled) ｜ `elevated` (running as administrator) ｜ `monitor_paused` (hotkey monitoring is paused) ｜ `""` (empty = do not show this color). Unknown values are normalized to empty on load.

## `notifications`

| Field | Default | Description |
| --- | --- | --- |
| `on_start` | `true` | Notify when the core starts |
| `on_quit` | `true` | Notify when the core exits |
| `on_autostart` | `true` | Notify when the startup setting changes |
| `on_hide` | `false` | Notify on every hide |
| `on_show` | `false` | Notify on every show |
| `on_deck_switch` | `false` | Notify when switching workspaces with a hotkey or the tray menu; if an old configuration lacks this key, the value of `on_show` is used |
| `deck_switch_osd` | `false` | When switching workspaces, briefly show the workspace name in the center of the screen with the mouse pointer. It is not a system notification: it does not take focus or appear in the notification center. Also off if an old configuration lacks this key |
| `on_recovery_mismatch` | `true` | Notify if any record does not match its original window when hidden-window records are taken over after an abnormal exit |

## `verhub`

| Field | Default | Description |
| --- | --- | --- |
| `include_preview` | `false` | Whether update checks include preview releases |
| `seen_announcement_id` | `""` | Id of the latest announcement already read |
| `analytics` | `null` | Consent for anonymous usage statistics: `null` means the user has not been asked yet, and a dialog asks for consent on first start; `true` means agreed, `false` declined |
| `analytics_consent_sent` | `false` | Whether "agreed to take part" has already been reported. It is reported only once per device; turning the switch off and on again does not repeat it |
| `privacy_version` | `0` | The version of the privacy statement the user has seen. If it is older than the one built into the program, opening the settings app shows a one-time notice that the statement has been updated |

## `onboarding`

The settings window uses this on start to decide whether to open the getting-started guide. After the guide is finished or skipped, it is written as `{"pending": "", "version": 1}`; the guide can be [reopened](/en/guide/options#reopen-the-getting-started-guide) from "General".

| Field | Default | Description |
| --- | --- | --- |
| `pending` | `"fresh"` | The guide still to be shown: `"fresh"` the full flow for a fresh installation, `"upgrade"` an upgrade from v3.2.0 whose old bindings were migrated to a window group, `""` no guide needed. Any other value is read as `""` |
| `version` | `0` | The version of the guide last finished or skipped; `0` means never |

A file that has `decks` but **no** `onboarding` key is treated as finished (`pending` is `""`). A file without `decks` (new, or from v3.2.0) is judged by the rules above.

## `window_rules`

Window rules are fine-grained: they pin down a single window by handle + title or, if `regex` is given, match by a regex on the title. Each workspace and window group has its own list; the top-level one is a mirror of the current workspace's.

| Field | Type | Default | Description |
| --- | --- | --- | --- |
| `title` | string | `"无标题窗口"` | Window title. The default is a fixed marker written to the file (Chinese for "untitled window") and does not change with the display language |
| `hwnd` | number | `0` | Window handle |
| `process` | string | `""` | Process name |
| `PID` | number | `0` | Process ID (**uppercase** key, for compatibility with old configurations) |
| `path` | string | `""` | Executable path |
| `regex` | string | Omitted | Title regex; when omitted, this is an exact rule |
| `include_untitled` | bool | `false` | Whether the regex covers untitled windows |
| `include_background` | bool | `false` | Whether the regex covers background windows |

## `process_rules`

Process rules are coarse-grained: they hide all windows of a program, identified by its executable. As with window rules, each workspace and window group has its own list, and the top-level one is a mirror of the current workspace's.

| Field | Default | Description |
| --- | --- | --- |
| `process` | `""` | Process name |
| `path` | `""` | Executable path |
| `regex` | Omitted | Regex (applied to the path or file name) |
| `by_name` | `false` | Match by file name only, ignoring the path |
| `include_untitled` | `true` | Whether to cover untitled windows (process rules cover them by default) |
| `include_background` | `false` | Whether to cover background windows |

## `whitelist`

Declares, per process, which modes skip it; see [Whitelist](/en/guide/whitelist). The whitelist applies to every workspace and window group. It matches in the same way as `process_rules`, except that it matches **by file name by default**; file names and paths are compared case-insensitively.

| Field | Default | Description |
| --- | --- | --- |
| `process` | `""` | Process name |
| `path` | `""` | Executable path |
| `regex` | Omitted | Regex (applied to the path or file name) |
| `by_name` | `true` | Match by file name only, ignoring the path |
| `ignore_hide` | `false` | Skip this program's windows when hiding |
| `ignore_freeze` | `false` | Do not freeze this program's processes after hiding |
| `ignore_mute` | `false` | Do not mute this program's processes after hiding |

::: tip Missing key vs. empty array
When the `whitelist` **key does not exist** (old or brand-new configurations), a default entry for `explorer.exe` is added (skipping hiding and freezing). `[]` means the user has emptied the list, and nothing is added again. After normalization the field is always an array, never `null`.
:::

ZoneDeck's core (`ZoneDeck.exe` / `core.exe`) is **always excluded from freezing**. This protection is hard-coded in `BUILTIN_FREEZE_GUARDS` in `crates/common/src/matching.rs`. It does not appear in the configuration file and cannot be bypassed by editing the configuration. The settings app is not covered: once hidden, it can be frozen like any other program.

## Compatibility and migration

### Read and write rules

- **Unknown fields are ignored**: fields added by newer versions do not make parsing fail in older ones.
- **Missing fields use defaults**: a field that is missing or `null` falls back to its default.
- **Out-of-range numbers are corrected**: `auto_hide_time` to 1–120, `multi_click_ms` to 150–1000, click counts to 1–3; the same applies in `global_scope` and `overrides`. Corrections are not logged.
- **A file that fails to parse is backed up first**: if the configuration as a whole fails to parse, the program starts with defaults, after renaming the original file to `config.json.bad` in the same folder; where it went is recorded in the log.
- **Files from a newer version**: a file whose `version` is higher than this program supports is still read, but is first copied to `config.json.<version>.bak`. Fields this program does not know are lost on the next save.
- **The current version is written**: saving always writes `version` as the current schema version. The file is first written as a temporary file and then renamed, so a failure partway through does not truncate the original.
- Migration is **idempotent**: loading repeatedly gives the same result.

### v2 → v3

| Old field | New field | Versions that used the old field |
| --- | --- | --- |
| `hide_binding` | `window_rules` | v2 |
| `middle_button_hide` / `side_button1_hide` / `side_button2_hide` | `mouse` | v2 |
| `click_to_hide` | `tray_clicks.left` | v3.1 and earlier |
| `freeze_whole_tree` | `power_scope` | v3.1 and earlier |

Serialized output uses an uppercase `PID`, the same as v2 files.

### v3.2.0 → v4

A configuration without `decks` is migrated in the following steps. For the user's view, see [Upgrading from v3](/en/guide/upgrade-v3).

1. The 23 per-workspace fields in the top-level `setting` become `global_scope`, so existing settings such as muting, freezing, mouse buttons and corners keep working.
2. A workspace with the id `default` is created and becomes the current workspace. It has no bindings and no custom settings, and its `adopt_new_windows` is `false`.
3. The top-level `window_rules` and `process_rules` move into a window group with the id `set-legacy`, with `follow_main_hide` set to `true` and all gestures off. The existing hide hotkey therefore still hides these windows. If there are no old bindings, this window group is not created.
4. `onboarding.pending` is set to `"upgrade"`, or to `"fresh"` if there are no old bindings.

If `notifications.on_deck_switch` is missing, it takes the value of `on_show`.

::: details Configurations from development builds before the 4.0 release
For a configuration that already has `decks` but whose `version` is lower than `v3.3.1.0`, the three groups of hotkeys (hide / show, hide only and show only) and `show_float_window` become global, taking their values from the workspace that was current at the time. The core then writes the configuration back and shows a one-time "Settings migrated" notification; values that differed in other workspaces are recorded in the log. If `global_scope` lacks the gesture fields, `hide_icon_after_hide` or `hide_config_after_hide`, they are filled in from the fields of the same name in the top-level `setting`. `multi_click_ms` and `allow_click_restore` move from `setting.mouse` to the top level of `setting`.
:::
