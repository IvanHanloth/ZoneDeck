---
title: Configuration fields
---

# Configuration field reference

ZoneDeck stores its configuration in `config.json` — in the program folder for a portable copy, in `%APPDATA%\ZoneDeck` for an installed one; see [Data folder](/en/dev/architecture#data-folder). When the location changes, the old configuration is migrated across automatically. Older configurations load as they are; see [Compatibility and migration](#compatibility-and-migration) for the migration rules. If the file is missing on first run, defaults are used. The field definitions live in `crates/common/src/config/` and `crates/common/src/model.rs`.

::: tip You normally do not edit this by hand
The settings window reads and writes the configuration automatically. This page is for developers who need to understand the fields.
:::

## Top level

| Field | Type | Description |
| --- | --- | --- |
| `version` | string | Configuration schema version; only changes when the structure does. Currently `v3.3.2.0` |
| `app_version` | string | The program version last seen; when it differs from the current one this is the first run after an update, and the core opens the settings window automatically. Empty by default |
| `hotkey` | object | Keyboard hotkeys, all global; see below |
| `setting` | object | Main settings; see below. 22 of its fields hold the active workspace's effective values |
| `notifications` | object | Notification switches; see below |
| `verhub` | object | Updates / announcements; see below |
| `decks` | object[] | Workspace list, never empty; see [Workspaces](#workspaces) |
| `sets` | object[] | Window group list, same structure as `decks[]`; each group shows / hides on its own. For gestures see [Window group gestures](#window-group-gestures) |
| `active_deck` | string | Id of the active workspace |
| `global_scope` | object | Global settings: the defaults for the 22 per-workspace fields |
| `window_rules` | object[] | Window rules (fine-grained); a mirror of the active workspace's rules, so hand edits have no effect |
| `process_rules` | object[] | Process rules (coarse-grained); same as above |
| `whitelist` | object[] | Whitelist: per-process opt-out of hiding / freezing / muting |
| `onboarding` | object | Pending onboarding; see below |
| `history` | number[] | Deprecated: cleared on load and never written |
| `frozen_pids` | number[] | Deprecated: same as above |
| `hide_binding` | object[] | *v2* flat bindings, used only for migration; cleared afterwards and never written back |

## Workspaces

The configuration is stored in three layers, matching Global settings in the settings window, the Custom items of each workspace, and the values in effect:

| Layer | Fields | Description |
| --- | --- | --- |
| Global settings | `global_scope` | Defaults for the 22 per-workspace fields |
| Custom | `decks[].overrides` | One workspace's overrides of Global settings; only Custom items are written |
| Effective | These 22 fields in the top-level `setting`; the top-level `window_rules` / `process_rules` | Global settings with the active workspace's Custom items applied, plus its rules. The core only reads this layer at run time |

::: warning Editing the effective values has no effect
Every load recomputes these 22 top-level fields from `global_scope` and the active workspace's `overrides`, and replaces the top-level rules with the active workspace's. To edit by hand, change `global_scope`, `decks[].overrides` or `decks[].window_rules` / `process_rules` instead.
:::

Hotkeys (`hotkey`) and the rest of `setting` are global: they are read and written at the top level and apply to every workspace. For the user's view see [Workspaces](/en/guide/workspaces); for how the core switches, see [Architecture](/en/dev/architecture#workspaces-and-configuration-layers).

### `decks[]`

| Field | Type | Default | Description |
| --- | --- | --- | --- |
| `id` | string | | Stable identifier referenced by `active_deck`; an empty or duplicate id is replaced with one of the form `deck-{n}` on load |
| `name` | string | `""` | Display name; when empty, the settings window and the core generate a default name in the current language |
| `hotkey` | string | `""` | Direct hotkey: pressing it switches to this workspace. Every workspace's direct hotkey is registered at all times. Empty means not set |
| `window_rules` | object[] | `[]` | This workspace's window rules; fields as in [`window_rules`](#window-rules) |
| `process_rules` | object[] | `[]` | This workspace's process rules; fields as in [`process_rules`](#process-rules) |
| `overrides` | object | `{}` | Custom items; see below |
| `order` | number | `0` | List order, smallest first; sorted by it and renumbered to 0, 1, 2… on load |

If `active_deck` points to a workspace that does not exist, loading switches it to the first one. For old configurations without `decks`, see [Compatibility and migration](#compatibility-and-migration).

### `decks[].overrides`

Sparse: only Custom items are written. A missing key (or `null`) follows Global settings, and keeps following it when Global settings change. The allowed keys are the 22 fields below, with the same values as the matching `setting` fields. A value that happens to equal Global settings still counts as Custom; to make an item follow Global settings again, remove its key.

### Per-workspace fields

22 fields, all from `setting`, matching `deck_scope!` in `crates/common/src/config/deck.rs` and `apps/config/ui/src/lib/domain/deckScopeFields.json`:

| Page | Fields |
| --- | --- |
| Hiding | `mute_after_hide`, `send_before_hide`, `resume_media_after_show`, `minimize_before_hide`, `hide_current`, `hide_icon_after_hide`, `hide_config_after_hide`, `hide_app_tray_icons` |
| Power & Memory | `freeze_after_hide`, `enhanced_freeze`, `power_scope`, `efficiency_after_hide`, `efficiency_scope`, `trim_memory_after_freeze` |
| Mouse & idle | `mouse_enabled`, `mouse`, `corners_enabled`, `top_left_hide`, `top_right_hide`, `bottom_left_hide`, `bottom_right_hide`, `auto_hide_enabled`, `auto_hide_time` |

The mouse button bindings (`mouse`) and the corners (the four `*_hide` fields) vary by workspace; `mouse_enabled` and `corners_enabled` switch a whole channel, and a switched-off channel counts as unbound. The multi-click interval (`multi_click_ms`), restoring by pressing again (`allow_click_restore`), fast movement only (`corner_fast_only`) and restoring from a corner (`allow_move_restore`) are global and shared by every workspace and window group.

### Window group gestures

Window groups (`sets[]`) have the same structure as workspaces, `overrides` included, but `hide_current`, `hide_icon_after_hide` and `hide_config_after_hide` mean nothing to them and are dropped on load; their gestures **never follow Global settings**: on load, every window group gets explicit values for `mouse_enabled`, `mouse`, `corners_enabled`, the four `*_hide` fields, `auto_hide_enabled` and `auto_hide_time`, with missing ones filled in as off (`auto_hide_time` takes the value from `global_scope`). A new window group therefore has no gestures.

- A window group's mouse buttons and corners toggle only that group, like its direct hotkey: a shown group is hidden; a hidden one is shown only if restoring by pressing again / from a corner is on.
- A window group's idle auto-hide hides only that group, after its own idle time, and only once per idle stretch: if you bring it back during the same stretch it is not hidden again right away.
- When the same gesture is bound to several targets (the active workspace and window groups, or several window groups), all of them fire, each toggling itself.
- When the same button is bound with different click counts on different targets and the modifiers also fit (say a double click in one place and a triple click in another), the shorter one waits until the multi-click interval passes with no further click; another click in time cancels it.

## `hotkey`

All keyboard hotkeys are global and do not change with the workspace; each workspace's direct hotkey lives in [`decks[].hotkey`](#decks). Every hotkey has three fields: the combination, whether it goes through the low-level keyboard hook, and whether the key press is kept from other apps.

| Combination | Keyboard hook | Don't pass through | Default | Function (group on the Hotkeys page) |
| --- | --- | --- | --- | --- |
| `hide_hotkey` | `hide_hook` | `hide_intercept` | `"Ctrl+Q"` | Hide / show current workspace (Hide & show) |
| `hide_only_hotkey` | `hide_only_hook` | `hide_only_intercept` | `""` | [Hide current workspace only](/en/guide/hotkeys#one-way-hotkeys-and-hiding-the-foreground-window) (Hide & show) |
| `show_only_hotkey` | `show_only_hook` | `show_only_intercept` | `""` | [Show current workspace only](/en/guide/hotkeys#one-way-hotkeys-and-hiding-the-foreground-window) (Hide & show) |
| `hide_foreground_hotkey` | `hide_foreground_hook` | `hide_foreground_intercept` | `""` | [Hide foreground window](/en/guide/hotkeys#one-way-hotkeys-and-hiding-the-foreground-window) (Hide & show) |
| `deck_cycle_hotkey` | `deck_cycle_hook` | `deck_cycle_intercept` | `""` | Cycle workspaces (Workspaces) |
| `capture_windows_hotkey` | `capture_windows_hook` | `capture_windows_intercept` | `""` | Add open windows (Workspaces) |
| `capture_deck_hotkey` | `capture_deck_hook` | `capture_deck_intercept` | `""` | New workspace from open windows (Workspaces) |
| `close_hotkey` | `close_hook` | `close_intercept` | `"Win+Esc"` | Close the core (Application) |

- An empty combination means not set; the core does not register it.
- `*_hook` and `*_intercept` default to `false`. [Not passing the keys through](/en/guide/hotkeys#the-keyboard-hook-and-keeping-keys-from-other-apps) only works through the keyboard hook, so a true `*_intercept` also sets the `*_hook` in the same row on load.
- While recording, the settings window checks whether the combination is already used by another ZoneDeck hotkey (direct hotkeys included) and will not save a duplicate. If a hand edit creates a duplicate, the core registers only one of them, logs a warning and shows a notification naming the other hotkey.

Hotkey strings support [richer combinations](/en/guide/hotkeys#richer-combinations): several main keys joined with `+` (up to four, e.g. `"Q+W"`), or modifiers alone for a modifier-only hotkey (e.g. `"Ctrl+Shift"`). Only the keyboard hook can carry those two kinds, so the core routes them through it even when the matching `*_hook` is off. Punctuation keys are stored by key position (`OEM_1`, `OEM_PLUS` and so on) and do not shift with the keyboard layout.

## `setting`

The 22 fields marked ✓ can be customized per workspace: their top-level values are the active workspace's effective values, so hand edits have no effect; see [Workspaces](#workspaces). The other fields are global and are read and written at the top level.

| Field | Type | Default | Per workspace | Feature |
| --- | --- | --- | :---: | --- |
| `mute_after_hide` | bool | `true` | ✓ | [Mute after hiding](/en/guide/hiding#mute-after-hiding) |
| `send_before_hide` | bool | `false` | ✓ | [Pause playback as well](/en/guide/hiding#pause-playback-as-well): tries to pause playing media as the windows are hidden |
| `resume_media_after_show` | bool | `false` | ✓ | [Resume playback on restore](/en/guide/hiding#resume-playback-on-restore): depends on `send_before_hide`; the choice is fixed at hide time |
| `minimize_before_hide` | bool | `false` | ✓ | [Minimise windows before hiding](/en/guide/hiding#minimise-windows-before-hiding) |
| `hide_current` | bool | `true` | ✓ | [Also hide the active window](/en/guide/hiding#also-hide-the-active-window); does not apply when switching workspaces |
| `hide_icon_after_hide` | bool | `false` | ✓ | [Also hide the tray icon](/en/guide/options#also-hide-the-tray-icon): uses the active workspace's effective value; window groups do not have it |
| `hide_config_after_hide` | bool | `false` (`true` when the key is missing from the file) | ✓ | [Also hide the settings window](/en/guide/options#also-hide-the-settings-window): only applies to a settings window visible at that moment; does not apply when switching workspaces; window groups do not have it |
| `hide_app_tray_icons` | bool | `false` | ✓ | [Also hide the apps' tray icons](/en/guide/hiding#also-hide-the-apps-tray-icons): hides an app's icon once all its windows are hidden; applies to window groups too |
| `tray_enabled` | bool | `true` | | [Show the tray icon](/en/guide/notifications#show-the-tray-icon); when false the icon never appears and balloons / badges go with it |
| `tray_clicks` | object | See below | | [Tray icon click actions](/en/guide/notifications#tray-icon-click-actions) |
| `tray_badges` | object | See below | | [Tray icon status](/en/guide/notifications#tray-icon-status) |
| `tray_show_tooltip` | bool | `true` | | [Tray icon tooltip](/en/guide/notifications#tray-icon-tooltip) |
| `freeze_after_hide` | bool | `false` | ✓ | [Freezing master switch](/en/guide/freeze#freeze-processes-when-hiding) |
| `enhanced_freeze` | bool | `false` | ✓ | [Enhanced freezing](/en/guide/freeze#use-enhanced-freezing) |
| `power_scope` | string | `"self"` | ✓ | [Freezing & memory scope](/en/guide/freeze#scope): `self` (target process only) ｜ `tree` (and all its children) ｜ `image` (all instances of the same image name); governs freezing and memory trimming, unknown values normalise to `self` |
| `efficiency_after_hide` | bool | `false` | ✓ | [Efficiency mode](/en/guide/freeze#efficiency-mode): drop hidden processes to EcoQoS + low priority; independent of freezing |
| `efficiency_scope` | string | `"self"` | ✓ | [Efficiency mode scope](/en/guide/freeze#scope), same values as `power_scope`, independent of the freezing scope |
| `trim_memory_after_freeze` | bool | `false` | ✓ | [Reduce memory usage](/en/guide/freeze#reduce-memory-usage) (frozen processes only) |
| `show_float_window` | bool | `false` | | Floating window (in development) |
| `mouse` | object | See below | ✓ | The bindings for [hiding with mouse buttons](/en/guide/hotkeys#hiding-with-mouse-buttons): which buttons, how many clicks, which modifiers |
| `mouse_enabled` | bool | `true` | ✓ | Whether this workspace uses mouse buttons |
| `multi_click_ms` | number | `350` | | Multi-click interval (milliseconds, 150–1000), shared by all buttons |
| `allow_click_restore` | bool | `true` | | Restore by pressing the same button again while hidden |
| `auto_hide_enabled` | bool | `false` | ✓ | [Auto-hide when idle](/en/guide/hotkeys#auto-hide-when-idle) |
| `auto_hide_time` | number | `5` | ✓ | Idle time (minutes, 1–120) |
| `corners_enabled` | bool | `true` | ✓ | Whether this workspace uses screen corners |
| `top_left_hide` / `top_right_hide` / `bottom_left_hide` / `bottom_right_hide` | bool | `false` | ✓ | Which corners [corner hiding](/en/guide/hotkeys#hiding-by-moving-to-a-screen-corner) uses |
| `corner_fast_only` | bool | `true` | | Only trigger on fast movement |
| `allow_move_restore` | bool | `false` | | Restore from a corner |
| `distinguish_modifier_sides` | bool | `false` | | [Tell left and right modifiers apart](/en/guide/hotkeys#telling-left-and-right-modifiers-apart). When on, `LCtrl`, `RCtrl`, `LAlt`, `RAlt`, `LShift`, `RShift`, `LWin` and `RWin` in a combination match only that side; when off, the side is ignored |
| `log_retention_days` | number | `7` | | [Log retention](/en/guide/options#log-retention) (0 = off) |
| `log_level` | string | `"warn"` | | [Log level](/en/guide/options#log-level): `debug` \| `info` \| `warn` \| `error` |
| `autostart_admin` | bool | `false` | | [Start as administrator](/en/guide/autostart) (scheduled-task method only) |
| `always_admin` | bool | `false` | | [Always run as administrator](/en/guide/options#always-run-as-administrator) (requires the approved elevation task) |
| `language` | string | `"auto"` | | [Display language](/en/guide/options#display-language): `auto` \| `zh-CN` \| `en` \| `zh-TW` |

::: details Legacy flat mouse switches (deprecated)
`middle_button_hide` / `side_button1_hide` / `side_button2_hide` exist only for deserialisation and migration; they are cleared afterwards and never written back. Use the `mouse` structure instead.
:::

::: details Legacy "freeze the whole process tree" switch (deprecated)
`freeze_whole_tree` exists only for deserialisation and migration: if a config has no `power_scope`, `true` migrates to `power_scope: "tree"` and `false` to `"self"`, after which the old key is cleared and never written back. Configs that already set `power_scope` explicitly are unaffected.
:::

::: details Legacy "toggle hiding by clicking the tray icon" switch (deprecated)
`click_to_hide` exists only for deserialisation and migration: if a config has no `tray_clicks`, `true` migrates to `tray_clicks.left: "toggle"` and `false` to `"none"`, after which the old key is cleared and never written back. Configs that lack the key entirely are treated as `true` (the old default was on). Configs that already set `tray_clicks` explicitly are unaffected.
:::

### `setting.tray_clicks`

[Tray icon click actions](/en/guide/notifications#tray-icon-click-actions): each of the three clicks gets one action, out of `none` (do nothing) ｜ `toggle` (hide / show windows) ｜ `menu` (open the tray menu) ｜ `settings` (open the settings window). Unknown values normalise to `none`.

| Field | Default | Description |
| --- | --- | --- |
| `left` | `"toggle"` | Single click |
| `double` | `"settings"` | Double click. When it is not `none`, a single click waits out the system double-click time before running |
| `right` | `"menu"` | Right click |

### `setting.mouse`

Each button is a `MouseButton`: `{ enabled: bool, clicks: 1..=3, modifiers: string }`.

| Field | Default | Description |
| --- | --- | --- |
| `left` / `middle` / `right` / `side1` / `side2` | See below | The trigger condition for each of the five buttons |

The multi-click interval and restoring by pressing again live at the top level of `setting` (`multi_click_ms`, `allow_click_restore`), not in `mouse`; values written inside `mouse` by earlier versions are moved up on load.

::: info Defaults for a fresh installation
A fresh installation enables **a middle-button double click** (`middle.enabled = true`, `clicks = 2`) and leaves the other four off. An old configuration without a `mouse` section reads as **all off**.
:::

### `setting.tray_badges`

[Tray icon status](/en/guide/notifications#tray-icon-status): each of the four colored dot badges is bound to a state source; when several bound states are active at once, only one dot is shown, in **red > green > yellow > blue** priority order.

| Field | Default | Default meaning |
| --- | --- | --- |
| `red` | `"hidden"` | Windows are hidden |
| `green` | `"auto_hide"` | Auto hide is enabled |
| `yellow` | `"hide_current"` | Also-hide-active-window is enabled |
| `blue` | `"freeze"` | Process freezing is enabled |

Each field accepts `hidden` (windows are hidden) \| `auto_hide` (auto hide is enabled) \| `hide_current` (also-hide-active-window is enabled) \| `freeze` (process freezing is enabled) \| `elevated` (running as administrator) \| `monitor_paused` (hotkey monitoring is paused) \| `""` (empty = do not show that color); unknown values are normalised to empty on read.

## `notifications`

| Field | Default | Description |
| --- | --- | --- |
| `on_start` | `true` | Core started |
| `on_quit` | `true` | Core exited |
| `on_autostart` | `true` | Startup setting changed |
| `on_hide` | `false` | Every hide |
| `on_show` | `false` | Every show |
| `on_deck_switch` | `false` | Workspace switched by a hotkey or the tray menu; when an older configuration lacks the key, it takes the value of `on_show` |
| `deck_switch_osd` | `false` | Briefly shows the workspace name in the centre of the screen under the pointer when switching workspaces; not a system notification, never takes focus or reaches the notification centre. Off when an older configuration lacks the key |
| `on_recovery_mismatch` | `true` | Notify when, after an abnormal exit, some hidden-window records no longer match what was recorded |

## `verhub`

| Field | Default | Description |
| --- | --- | --- |
| `include_preview` | `false` | Whether update checks include preview releases |
| `seen_announcement_id` | `""` | The id of the newest announcement already read |
| `analytics` | `null` | Consent for anonymous usage statistics: `null` means the user has not been asked yet and the first run prompts for it; `true` granted, `false` declined |
| `analytics_consent_sent` | `false` | Whether the "took part" event has already been sent. One per device; toggling the switch again does not resend it |
| `privacy_version` | `0` | The version of the privacy statement the user has seen. When it is older than the one built into the app, the settings window shows a one-time notice |

## `onboarding`

The settings window reads this on start to decide whether to open the onboarding guide. Finishing or skipping the guide writes `{"pending": "", "version": 1}`; it can be reopened from "About & Feedback".

| Field | Default | Description |
| --- | --- | --- |
| `pending` | `"fresh"` | Which guide is pending: `"fresh"` the full flow for a new install, `"upgrade"` after upgrading from v3.2.0 (old bindings were migrated into a window group), `""` none. Any other value reads as `""` |
| `version` | `0` | The guide version last finished or skipped; `0` means never |

A file **without** an `onboarding` key counts as done (`pending` is `""`), so configurations from after v3.2 are not nagged; a file without `decks` (new, or from v3.2.0) is judged by the rule above instead.

## `window_rules`

Fine-grained rules targeting a single window by handle plus title. When `regex` is `Some`, matching is by title regex. Each workspace has its own list (`decks[].window_rules`); the top-level one mirrors the active workspace's.

| Field | Description |
| --- | --- |
| `title` | Window title |
| `hwnd` | Window handle |
| `process` | Process name |
| `PID` | Process ID (**uppercase** key, for compatibility with old configurations) |
| `path` | Executable path |
| `regex` | Title regex (advanced mode; omitted means an exact rule) |
| `include_untitled` | Whether the regex includes untitled windows |
| `include_background` | Whether the regex includes background windows |

## `process_rules`

Coarse-grained rules that hide every window of a program, matched by executable. Like window rules, each workspace has its own list and the top-level one mirrors the active workspace's.

| Field | Default | Description |
| --- | --- | --- |
| `process` | | Process name |
| `path` | | Executable path |
| `regex` | | Regex (applied to the path or the file name) |
| `by_name` | `false` | Match on the file name only, ignoring the path |
| `include_untitled` | `true` | Whether to include untitled windows (process rules include them by default) |
| `include_background` | `false` | Whether to include background windows |

## `whitelist`

Declares, per process, which modes to skip; see [Whitelist](/en/guide/whitelist). The whitelist applies to every workspace. Matching mirrors `process_rules`, except it defaults to **file-name** matching, and both file names and paths compare case-insensitively.

| Field | Default | Description |
| --- | --- | --- |
| `process` | | Process name |
| `path` | | Executable path |
| `regex` | | Regex (applied to the path or the file name) |
| `by_name` | `true` | Match on the file name only, ignoring the path |
| `ignore_hide` | `false` | Never hide this program's windows |
| `ignore_freeze` | `false` | Never freeze this program's processes after hiding |
| `ignore_mute` | `false` | Never mute this program's processes after hiding |

::: tip Missing key vs empty array
When the `whitelist` **key is absent** (old or brand-new configs), a default `explorer.exe` entry is seeded. Writing `[]` means the user emptied the list and nothing is seeded again. After normalization the field is always an array, never `null`.
:::

ZoneDeck's own core and settings app (`ZoneDeck.exe` / `core.exe` / `config.exe` / `zonedeck-config.exe`) are **always excluded from freezing**. That guard lives in `BUILTIN_FREEZE_GUARDS` in `crates/common/src/matching.rs`, never appears in the config file, and cannot be bypassed by editing it.

## Compatibility and migration

- **Unknown fields are ignored**: fields added later do not break parsing in an older core.
- **Missing fields use defaults**: any missing field (or `null`) falls back to its default.
- **Corrupt files are backed up first**: if the whole file fails to parse, it is renamed to `config.json.bad` in the same directory before defaults take over, so rules can be recovered manually; the backup location is recorded in the log.
- **Newer schema**: a file whose `version` is newer than this program supports still loads, but a copy is saved as `config.json.<version>.bak` first; fields this program does not know are lost on the next save.
- **The current version is written**: saving always writes the current schema version to `version`.
- **Old bindings migrate automatically**: `hide_binding` → `window_rules`; the old mouse switches → `mouse` click triggers. Migration is **idempotent**.
- **Configurations without workspaces**: when `decks` is missing, the 22 per-workspace fields of the top-level `setting` become `global_scope` (the old flat mouse switches are folded into `mouse` first, so mouse buttons and corners become Global settings), and a default workspace with id `default` (no Custom items) is created and made active. The v3.2.0 top-level rules move into a window group with id `set-legacy` that follows the main hide; its own gestures are all off.
- **Switch notification**: a missing `notifications.on_deck_switch` takes the value of `on_show`, so the upgrade does not change whether switching workspaces raises a notification.
- **Uppercase `PID`**: serialisation emits an uppercase `PID`, compatible with the old Python versions.

### v3.3.1.0: hide / show hotkeys become global

When a configuration's schema is older than `v3.3.1.0`, these 10 fields stop varying by workspace and become global:

- `hotkey`: `hide_hotkey`, `hide_hook`, `hide_intercept`, `hide_only_hotkey`, `hide_only_hook`, `hide_only_intercept`, `show_only_hotkey`, `show_only_hook`, `show_only_intercept`;
- `setting`: `show_float_window`.

The two "When hiding" options (`hide_icon_after_hide`, `hide_config_after_hide`) became global at the same time and later went back to being per-workspace: in such older configurations the values workspaces customized take effect as they are and are not migrated.

1. The global value is the active workspace's effective value before the migration, which is the top-level value in the file. These keys in `global_scope` and in each workspace's `overrides` are no longer read and are not written again.
2. Wherever another workspace's previous effective value (its own Custom item → Global settings → default) differs from the new global value, the difference is written to the log as a warning.
3. On startup the core shows a one-time "Settings migrated" notification (not controlled by the notification switches) and writes the configuration back right away, which sets `version` to `v3.3.1.0`, so the next start is quiet. Smoke-test mode does not write back. If the settings app reads such a file first, it only writes the log entry.

### v3.3.2.0 development builds: gestures are per-workspace again

Development builds of v3.3.2 kept the mouse button and corner bindings in the global `setting`, with none in `global_scope` or the workspaces' `overrides`. They can be customized per workspace again; such a configuration loads without a migration notice, with two fixes:

1. When there are workspaces and `global_scope` lacks `mouse` or a corner, the value of the same name in the top-level `setting` fills it in, so the old bindings keep working;
2. When the top level of `setting` lacks `multi_click_ms` / `allow_click_restore`, they are moved up from `setting.mouse`.

The same goes for the two "When hiding" options: development builds from v3.3.1 on kept them in `setting`. When `global_scope` lacks them, the values in `setting` fill them in (if `setting` lacks them too, they are read as a missing key would be: the tray icon stays, the settings window is hidden too).

In older configurations (v3.3.0, v3.3.1) the gestures a workspace customized were already per-workspace and take effect as they are.

::: warning Hand-edited configurations
- Numbers are clamped into range on load: `auto_hide_time` to 1–120, `multi_click_ms` to 150–1000, click counts to 1–3 (the same holds inside `global_scope` and the `overrides` of workspaces and window groups). Out-of-range values edited by hand are corrected silently, without a log entry.
- Before v3.3.1.0 the hide / show hotkeys also varied by workspace, and editing any per-workspace field in the top-level `hotkey` / `setting` had no effect: it was overwritten with the active workspace's effective value on load. From v3.3.1.0 on, the top-level hide / show hotkeys (the 9 `hotkey` fields above) become the global values directly, so a value edited by hand back then takes effect now, and the active workspace's behaviour changes with it. Editing the 22 per-workspace fields at the top level still has no effect.
:::
