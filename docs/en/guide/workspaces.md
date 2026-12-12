---
title: Workspaces
---

# Workspaces

A **workspace** is a set of one-key hiding targets: its own window bindings, an optional direct hotkey, and hiding, power and trigger behaviour it can customize. Put work, games, meetings and so on into workspaces of their own; when you switch, ZoneDeck puts the previous set of windows away and brings the other set back.

At first there is a single "Default workspace"; after an upgrade from an older version, your existing bindings are in it.

## The Workspaces page

**Workspaces**, the first item in the settings window's navigation pane, shows one workspace card at a time; use the arrows or ← → to move between them:

- The card previews the windows and processes it binds. With nothing bound yet, click **Choose windows to hide** to go to its Bindings page.
- The bar underneath shows whether it is **Active**, its direct hotkey, the number of windows and processes, and how many items are Custom (only when there are any).
- **+ New workspace ▾** at the top right offers "Blank workspace" and "From open windows"; **Manage** reorders workspaces (drag, or type a position) and deletes them (at least one must remain).

### Activate and Open

- **Activate** makes this the active workspace, and the core switches to it right away (see [What happens when you switch](#what-happens-when-you-switch)). Only one workspace is active at a time.
- **Open** goes into this workspace's pages to look at or change it, without activating it.

For a workspace that is not active, the main button in the bar is **Activate**; for the active one it is **Open**.

## Inside a workspace

Once a workspace is open, the page header becomes "Workspaces › {workspace name} ▾ › {page}": click "Workspaces" to go back to the list, or the workspace name to configure another one. When the workspace you are configuring is not active, the header is followed by an **Activate** button.

| Page | Contents |
| --- | --- |
| **Overview** | Preview and rename (click the name to edit it), direct hotkey, replace bindings with open windows, Custom settings, delete the workspace |
| **Bindings** | Which windows and processes this workspace hides — see [Binding windows & processes](/en/guide/binding) |
| **Mouse & idle** | Whether this workspace uses mouse buttons and screen corners, plus auto-hide on idle; the gestures themselves live in Global settings — see [Hotkeys, mouse & idle](/en/guide/hotkeys#mouse-idle) |
| **Hiding** | Muting, pausing playback, minimising and so on — see [Hiding options](/en/guide/hiding) |
| **Power & Memory** | Freezing, efficiency mode and memory usage — see [Process freezing](/en/guide/freeze) |

You never need to activate a workspace before changing it.

## Global settings and Custom items

Every item on the Mouse & idle, Hiding and Power & Memory pages has a global value:

- **Global settings** in the navigation pane holds the defaults for every workspace, in the same three segments.
- Change an item on one workspace's page and it becomes a **Custom** item of that workspace: the row shows a "Custom" badge and no longer follows Global settings. Items you have not changed keep following Global settings, including later changes to them.
- Hover over a row with the badge and **Reset to global** appears (its tooltip shows the global value). After resetting, **Undo** on the notice works for 6 seconds.
- **Custom settings** on the Overview lists every Custom item of the workspace; reset them one by one, or all at once with **Reset all to global**.
- In Global settings, a row that some workspaces customize shows "Custom in workspaces: N"; open it to see each workspace's value and reset them one at a time.

Once you change an item it stays Custom, even if its value now matches the global one. Only **Reset to global** makes it follow the global value again.

### What follows the workspace

| Each workspace has its own | Shared by all workspaces |
| --- | --- |
| Bindings and the direct hotkey | Every keyboard hotkey on the Hotkeys page |
| Mouse & idle: the mouse-button and corner switches, auto-hide on idle | The mouse and corner gestures: which buttons, which corners |
| Hiding: muting, pausing playback, also hiding the active window, minimising | The whitelist |
| Power & Memory: freezing, efficiency mode, scope, reducing memory usage | General: startup, language, tray & notifications, When hiding, logs… |

## Switching workspaces

- Click **Activate** in the bar of the Workspaces page, or in a workspace's page header.
- The tray menu: with two or more workspaces, the menu lists them all, with a check mark on the active one; click another to switch.
- **Direct hotkeys**: each workspace can have one that switches straight to it. Record it on the Overview, or while creating the workspace; a combination already used by another ZoneDeck hotkey is flagged and cannot be saved.
- **Cycle workspaces**: set on the Hotkeys page, it switches to the next workspace in the order of the list (reorder it under **Manage**).

Switching by hotkey or from the tray menu can show a notification naming the workspace you switched to; turn it on under General › Tray & notifications — see [Alerts](/en/guide/notifications#controllable-events).

### What happens when you switch

1. If the windows bound to the active workspace are still showing, they are hidden using that workspace's own settings, with muting, freezing and so on applied as usual. Only bound windows are put away: an unbound foreground window and the ZoneDeck settings window stay where they are.
2. The windows the target workspace put away the last time you switched from it are restored.
3. Mouse & idle, Hiding and Power & Memory take on the target workspace's values, and "Auto Hide (workspace name)" in the tray menu follows it; hotkeys, the mouse and corner gestures, the whitelist and General stay the same.

From then on, the hide hotkey hides the windows bound to the new workspace.

## Creating workspaces and adding windows

| Action | Where | Result |
| --- | --- | --- |
| **Blank workspace** | Workspaces page › New workspace ▾ | Enter a name and a direct hotkey (both optional), then create and open it |
| **From open windows** | Workspaces page › New workspace ▾; or the "New workspace from open windows" hotkey | Creates a workspace from the visible, titled windows. From the Workspaces page it is just added to the list; the hotkey also switches to it |
| **Add open windows** | The "Add open windows" hotkey | Adds the visible windows to the active workspace, skipping whitelisted and already bound ones |
| **Replace bindings with open windows** | Overview › Replace | Replaces every binding of this workspace with the visible windows, removing its process rules too. If it already has rules, a confirmation first says how many window and process rules will be removed |

- A workspace left without a name is called "Workspace {n}".
- These actions record the windows themselves, not where they sit on screen or how big they are.
- A new workspace starts from Global settings, with nothing Custom.
- Deleting a workspace (on its Overview or under **Manage**) removes its binding rules too and cannot be undone; windows it still has put away are brought back.
