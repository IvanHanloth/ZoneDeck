---
title: Window groups
description: Put windows that always appear together into a ZoneDeck window group, then hide and show them with a toggle hotkey, mouse gesture or the tray menu, whatever the workspace.
---

# Window groups

A **window group** is a set of windows you can switch on and off by itself, available since 4.0. Put windows that always appear together, such as your chat apps or music player, into one group: press the toggle hotkey to hide them all, and press it again to bring them all back. Window groups don't affect each other, so several can be hidden at once, and they don't follow workspace switches.

Not sure whether you need a window group or a workspace? Start with [Workspace or window group?](/en/guide/workspaces-and-groups)

![Window group list: one group per row, with a switch on the right to show or hide it](/static/v4/en/window-groups.png)

## Creating a window group

1. Click **Window groups** in the left navigation, then **New window group**.
2. Enter a name and a **Toggle hotkey**. Both are optional; without a name the group is called "Window group {n}".
3. Click **Create and bind windows** to open its Bindings page, and add programs or windows. Binding works the same way as for workspaces, see [Binding windows & programs](/en/guide/binding).

## Showing and hiding

| Method | Details |
| --- | --- |
| **Toggle hotkey** | Press to hide, press again to show. Record it on the group's **Overview** page |
| Window group list | The switch on the right of each row: on is "Showing", off is "Hidden" |
| Window group settings | The same switch, on the right of the header |
| Tray menu | Lists each group as "Show “name”". A check mark means it is showing; click to toggle |
| Mouse, screen corners and idle time | Set on the group's own Mouse & idle page. All off by default |

What gets hidden and shown:

- Hiding affects the windows of the group that are visible **at that moment**. Windows opened afterwards appear on the desktop as usual.
- If a window also belongs to another group that is still hidden, showing this group doesn't bring it up.
- If a window is bound to a workspace other than the current one, showing the group doesn't bring it up either. It appears once you switch to that workspace.
- When all hidden windows of a group have been closed, or shown again by their own programs, the group automatically switches back to the shown state.
- If the group has no windows to hide, the toggle hotkey does nothing.
- A group with an [access password](/en/guide/access-password) asks for verification when shown, but not when hidden.

## Following the hide hotkey

Turn on **Hide with the hide hotkey and auto-hide** on the group's **Overview** page, and the group is hidden together with the current workspace when you press the hide hotkey (`Ctrl + Q` by default), and comes back with it on the next press. The current workspace's mouse gestures, screen corners and idle auto-hide, and the **Hide current workspace only** and **Show current workspace only** hotkeys, include the group as well. This is off by default for new groups.

- It doesn't conflict with the toggle hotkey. You can use both.
- A group that was already hidden **before** you pressed the hide hotkey is not shown when you restore.
- If you operate the group with its toggle hotkey or switch while it is hidden, it is under your manual control from then on and no longer comes back with the rest.
- Switching workspaces doesn't show it. If you hide it with the hide hotkey and then switch workspaces, the next press of the hide hotkey shows it first.

When you upgrade from v3, your old hide list becomes a window group named "Previous hide list" with this setting already on, so your old hotkey keeps working. See [Upgrading from v3](/en/guide/upgrade-v3).

## Window group settings

Click a row in the list to open the group's settings. It has the same five pages as a workspace, with a few differences:

| Page | Differences from a workspace |
| --- | --- |
| **Overview** | The direct hotkey is replaced by the toggle hotkey, and **Add new windows to this workspace** by **Hide with the hide hotkey and auto-hide**. The list of custom settings is called **Window group settings** |
| **Bindings** | Same |
| **Mouse & idle** | Shows or hides only this group and **does not follow the global settings**. The multi-click interval and restore options come from Global settings |
| **Hiding** | Doesn't have **Also hide the foreground window**, **Also hide the tray icon** and **Also hide the settings window**. The rest follow the global settings by default |
| **Power & Memory** | Same, follows the global settings by default |

The same mouse gesture or corner can be used for the current workspace and several window groups at once, in which case they all toggle together. Idle auto-hide can have a different idle time for each group, and hides only that group. For setting up gestures see [Hotkeys, mouse & idle](/en/guide/hotkeys); for "Custom" and "Reset to global" see [Global settings and custom settings](/en/guide/workspaces#global-settings-and-custom-settings).

## Reordering and deleting

With two or more window groups, **Manage** appears in the top-right corner of the list. Use it to reorder groups by dragging or typing a number, or to delete them. You can also click **Delete** next to **Delete this window group** on the Overview page.

Deleting a group removes its bindings as well and can't be undone. The windows it was hiding return to the desktop, except those that also belong to another hidden group or to a workspace other than the current one, which stay hidden there. If the group has an access password, you have to enter it first.
