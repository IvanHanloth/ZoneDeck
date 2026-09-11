---
title: Quick start
---

# Quick start

This chapter covers the basics: how the settings window is organised, the status bar, the tray menu and the default hotkeys.

## First run

The **first time** you open ZoneDeck after installing or updating, the **settings window** appears automatically so you can bind windows and change hotkeys right away. On the very first run it asks first whether you want to share anonymous usage statistics; declining does not affect any feature, and you can change it any time under General › Privacy.

## The settings window

The navigation pane on the left has two levels.

**Root level**: where the settings window opens.

| Page | Contents | Documentation |
| --- | --- | --- |
| **Workspaces** | The workspace list: activate, open, create and manage workspaces | [Workspaces](/en/guide/workspaces) |
| **Hotkeys** | Every keyboard hotkey, applying to all workspaces | [Hotkeys, mouse & idle](/en/guide/hotkeys#keyboard-hotkeys) |
| **Global settings** | The defaults for Mouse & idle, Hiding and Power & Memory | [Global settings and Custom items](/en/guide/workspaces#global-settings-and-custom-items) |
| **Whitelist** | Which steps a program skips when hiding | [Whitelist](/en/guide/whitelist) |
| **Power stats** | Running totals for freezing and efficiency mode | [Efficiency report](/en/guide/freeze#efficiency-report) |
| **About & Feedback** | Version information, update checks, announcements, feedback | [Updates & feedback](/en/guide/update) |
| **General** | Start with Windows, privileges, language, tray & notifications, When hiding, logs, tools | [General settings](/en/guide/options), [Alerts](/en/guide/notifications) |

**Workspace level**: click **Open** on the Workspaces page; the page header reads "Workspaces › {workspace name} › {page}".

| Page | Contents | Documentation |
| --- | --- | --- |
| **Overview** | Preview and rename, direct hotkey, replace bindings with open windows, Custom settings, delete the workspace | [Inside a workspace](/en/guide/workspaces#inside-a-workspace) |
| **Bindings** | Which windows / processes this workspace hides | [Binding windows & processes](/en/guide/binding) |
| **Mouse & idle** | Mouse buttons, corner gestures, auto-hide on idle | [Hotkeys, mouse & idle](/en/guide/hotkeys#mouse-idle) |
| **Hiding** | Muting, pausing playback, minimising — the extra behaviours applied when hiding | [Hiding options](/en/guide/hiding) |
| **Power & Memory** | Process freezing, efficiency mode and memory usage | [Process freezing](/en/guide/freeze) |

::: tip Settings save themselves
Every change is **written to disk automatically and takes effect immediately** once you stop interacting. The core **hot-reloads** on configuration changes; no manual restart is needed.
:::

## The status bar

The status bar at the bottom of the settings window shows the current core status and offers a few shortcuts:

![Status bar](/static/status-bar.png)

### Left: core status and actions

The left side shows whether the core is running and offers matching shortcuts.

**① Core stopped** — the core is not running and cannot hide windows. Start buttons are offered:

<StatusBar variant="offline" />

- <Play class="lucide-inline" style="color:#0e7490" /> **Start core**: start the core as a standard user.
- <Shield class="lucide-inline" style="color:#3b82f6" /> **Start as administrator**: start the core with administrator rights (required by features such as enhanced freezing).

**② Core running** — the core is running; the status text and indicator are cyan:

<StatusBar variant="user" />

- <Shield class="lucide-inline" style="color:#3b82f6" /> **Restart as administrator**: restart the core with elevated privileges.
- <RotateCw class="lucide-inline" style="color:#d97706" /> **Restart core**: restart the core process.
- <Power class="lucide-inline" style="color:#e5484d" /> **Stop core**: end the core process.

::: tip Telling the privilege level apart

- <span class="status-dot" style="color:#0e7490"></span> **Dot indicator**: the core is running as a standard user.
- <Shield class="lucide-inline" style="color:#0e7490" /> **Shield indicator**: the core is running as administrator.
:::


### Right: tools and save status

- <ScrollText class="lucide-inline" /> **Open log folder**: open the `logs` folder containing the runtime logs, for troubleshooting.
- <span style="opacity:.7">◐</span> **Switch theme**: cycle the interface theme between **follow system → light → dark**.
- <span class="status-dot" style="color:#0e7490"></span> **Hotkey status**: shows whether the core is currently listening for hotkeys and mouse input. <span class="status-dot" style="color:#0e7490"></span> **Hotkeys active** means normal listening; while the pointer is over the Hotkeys page or the Mouse & idle settings, or while a hotkey is being recorded, it temporarily shows <span class="status-dot" style="color:#e5484d"></span> **Hotkeys paused** to avoid accidental triggers.
- <Check class="lucide-inline" style="color:#0e7490" /> **Save status**: shows **Saved** / **Saving…**. Changes save automatically; there is no save button.

## The tray menu

Day to day, **right-click the tray icon** to open the menu. It offers:

![ZoneDeck core tray menu](/static/screenshot-5.png)

- **Settings**: open the settings window.
- **Hide Windows / Show Windows**: quickly hide or show the windows bound to the active workspace.
- **Window Recovery Tool**: open the settings window on the window recovery tool — see [Window recovery & crash self-healing](/en/guide/recovery).
- **Auto Hide (workspace name)**: turn [auto-hide on idle](/en/guide/hotkeys#auto-hide-when-idle) on or off for the active workspace; a check mark means it is on.
- **Start with Windows**: toggle starting automatically when you sign in.
- **About**: open the About & Feedback page of the settings window.
- **Workspaces**: with two or more workspaces, the menu lists them all, with a check mark on the active one; click another to switch — see [Switching workspaces](/en/guide/workspaces#switching-workspaces).
- **Exit**: end the core process.

::: info Clicking the tray icon
By default a **left click** on the icon hides / shows the windows. You can change what single click, double click and right click each do — see [Tray icon click actions](/en/guide/notifications#tray-icon-click-actions).
:::

## Default hotkeys

ZoneDeck ships with two keyboard hotkeys, both customisable on the **Hotkeys** page in the navigation pane — see [Hotkeys, mouse & idle](/en/guide/hotkeys):

| Function | Default hotkey | Description |
| --- | --- | --- |
| **Hide / show windows** | `Ctrl + Q` | Press once to hide the bound windows, again to restore them |
| **Close the core** | `Win + Esc` | Immediately ends the ZoneDeck core process |

A fresh installation also enables **hide on middle mouse button double click** by default; you can adjust or disable it in the settings.

## Basic workflow

1. Open the settings window: the **Workspaces** page in the navigation pane holds a "Default workspace". Click **Open** to go into it, then switch to **Bindings**; while nothing is bound you can also click "Choose windows to hide" on its card.
2. Tick the windows to hide on the left, and click "Add window" to bind them on the right.
3. (Optional) Adjust the hide hotkey on the **Hotkeys** page, and mouse buttons, corners and auto-hide under **Global settings › Mouse & idle**.
4. Close the settings window; the core stands by in the background.
5. When you need to hide, press the hide hotkey or perform the mouse gesture — the bound windows vanish and are muted instantly. Trigger again to restore them.

When you want to switch between several sets of windows, create more workspaces — see [Workspaces](/en/guide/workspaces). To pick hiding targets precisely, read [Binding windows & processes](/en/guide/binding).
