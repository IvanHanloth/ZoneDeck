---
title: Workspaces
description: Swap whole sets of desktop windows with ZoneDeck workspaces. Create and switch workspaces, handle temporary and pinned windows, and customize settings per workspace.
---

# Workspaces

A **workspace** is a set of windows. Put work, play, meetings and so on into workspaces of their own; when you switch, ZoneDeck puts the previous set away and shows the other one. There is only ever one **current workspace**, and the windows bound to it are the ones the hide hotkey (`Ctrl + Q` by default) hides.

A fresh installation comes with a "Default workspace". If you only need to hide windows with one key and don't switch between situations, it is all you need. If you want to bring up or put away a few programs on their own at any time, see [Workspace or window group?](/en/guide/workspaces-and-groups)

![Workspace list: the card of the current workspace is in focus, with its hotkey, number of bindings and action buttons below](/static/v4/en/workspaces.png)

## The workspace list

**Workspaces** in the left navigation focuses on one workspace card at a time. Browse with the arrow buttons or the ← → keys.

The card previews the windows and programs bound to the workspace. If nothing is bound yet, click **Choose windows to hide** to go to the Bindings page. The bottom of the card shows, in order:

- whether it is the **Current** workspace;
- its direct hotkey and the number of bindings;
- "{n} bound in hidden window groups", "Temporary windows: {n}" and "Custom settings: {n}", each only when there are any. You can click the first two.

Two buttons do two separate things:

- **Configure** opens the workspace's settings without switching to it. You never need to switch to a workspace to change it.
- **Switch to this workspace** makes it the current workspace.

**Manage** in the top-right corner lets you reorder workspaces by dragging or typing a number, and delete them. The tray menu and the cycle hotkey use the same order.

## Switching workspaces

| Method | Details |
| --- | --- |
| Settings window | Click **Switch to this workspace** on a card in the workspace list, or in the header of a workspace's settings |
| Tray menu | With two or more workspaces, the menu lists them all, with a check mark on the current one. Click another to switch |
| **Direct hotkey** | One per workspace. Record it on the workspace's **Overview** page, or set it when creating the workspace. Not set by default |
| **Cycle workspaces** | Set on the Hotkeys page. Switches to the next workspace in list order. Not set by default |

When you switch:

1. The windows bound to the current workspace are put away, along with its temporary windows. Muting, freezing and so on are applied according to its settings.
2. The windows of the target workspace are shown, including any you had hidden with the hide hotkey.
3. Windows bound to both workspaces stay on the desktop.
4. Mouse & idle, Hiding, and Power & Memory change to the target workspace's settings.

Windows that aren't bound, the ZoneDeck settings window and window groups are not affected. Being in the foreground doesn't get a window put away. For a full comparison, see [What happens to each kind of window](/en/guide/workspaces-and-groups#what-happens-to-each-kind-of-window).

If the target workspace has an [access password](/en/guide/access-password), you verify it before the switch. To see a hint when you switch, see [On-screen hint](/en/guide/notifications#on-screen-hint).

::: tip The first switch
ZoneDeck puts windows away only when you leave a workspace. After you create a workspace and bind windows to it, those windows are still on the desktop. They are put away once you switch to it and then switch away again.
:::

## Creating a workspace

Click **New workspace** in the workspace list:

- **Blank workspace**: enter a name and a direct hotkey, both optional, then click **Create** to go straight to its settings.
- **From open windows**: binds the windows that are currently visible and have a title to a new workspace.

Neither one switches to the new workspace. If you leave the name empty, it is called "Workspace {n}". All settings of a new workspace follow the global settings.

### Binding the windows you have open

| Action | Where | Result |
| --- | --- | --- |
| **Add open windows** | Hotkeys page, not set by default | Adds visible windows to the current workspace, skipping whitelisted and already bound ones |
| **New workspace from open windows** | Hotkeys page, not set by default | Creates a workspace from the visible windows and switches to it right away |
| **Replace bindings with open windows** | The workspace's **Overview** page, click **Replace** | Removes all existing bindings of the workspace and binds the currently visible windows instead. Asks for confirmation first if there were any bindings |

All of these bind single windows, and none of them records window positions or sizes. Programs whose whitelist entry skips **Hide** are left out. To include windows opened later as well, [switch them to the whole program](/en/guide/binding#switching-to-the-whole-program).

## Workspace settings

Click **Configure** to open them. The header reads "Workspaces › name › page": click the back arrow to return to the list, or the name to configure another workspace instead.

| Page | Contents |
| --- | --- |
| **Overview** | Name, access password, direct hotkey, **Add new windows to this workspace**, replacing bindings, deleting, and the lists of temporary windows and custom settings |
| **Bindings** | The windows and programs this workspace manages. See [Binding windows & programs](/en/guide/binding) |
| **Mouse & idle** | Hiding by mouse button, screen corner and idle time. See [Hotkeys, mouse & idle](/en/guide/hotkeys) |
| **Hiding** | Muting, pausing playback, minimizing and so on when hiding. See [Hiding options](/en/guide/hiding) |
| **Power & Memory** | Freezing, efficiency mode and memory usage. See [Process freezing & power saving](/en/guide/freeze) |

## Temporary windows

With **Add new windows to this workspace** turned on, windows you open in this workspace that aren't bound become its **temporary windows**: they are put away when you leave the workspace and appear again when you come back.

- It is on by default for the default workspace of a fresh installation and for every workspace you create. For the default workspace you get when upgrading from v3 it is off, so that windows don't start disappearing on your first switch after the upgrade.
- The hide hotkey, mouse gestures and idle auto-hide go by bindings only and **do not** hide temporary windows. The exception is the foreground window you are using, which is hidden along with the others by default. You can turn this off in the [hiding options](/en/guide/hiding#also-hide-the-foreground-window).
- A window stops being temporary when it closes. Exiting or restarting the background service also clears the list.
- Windows that are never added: those open before ZoneDeck started, those already bound to any workspace or window group, pinned windows, programs set to skip hiding in the whitelist, and dependent windows such as dialogs.

Temporary windows are listed on the workspace's **Overview** page, where you can decide on each one:

- **Bind to this workspace**: makes it a regular binding, so the hide hotkey covers it too.
- **Show in all workspaces**: makes it a pinned window.

## Pinned windows

Pinned windows show in every workspace and are not put away when you switch. Pinning affects switching only: if the window is also bound to the current workspace or to a window group, the hide hotkey and the window group still act on it.

- **To add one**, click **Show in all workspaces** under **Temporary windows** on the Overview page.
- **To view or remove them**, click **Pinned windows** in the top-right corner of the workspace list, select them and delete.

Pinning applies to a single window. After a program is reopened, its window still counts as pinned only if both its title and its program are the same as before.

## Global settings and custom settings

**Global settings** in the left navigation holds the defaults for all workspaces, in three sections: Mouse & idle, Hiding, and Power & Memory. Each workspace has the same three pages:

- Settings you haven't changed follow the global settings, and change along with them.
- Once you change a setting inside a workspace, it becomes a **custom setting**. A "Custom" tag appears next to its title and the global settings no longer affect it, even if you set it to the same value as the global one.
- To follow the global setting again, click **Reset to global** on that row. The confirmation stays for 6 seconds, during which you can click **Undo**.
- **Workspace settings** on the Overview page lists all custom settings of the workspace. Reset them one by one, or click **Reset all to global**.
- In Global settings, a setting that some workspaces customize shows "Workspace overrides: {n}". Click it to see each workspace's value and reset them individually.

**Auto Hide** in the tray menu changes the current workspace, and is recorded as a custom setting of it.

### What can be customized

| Can differ per workspace | Shared by all workspaces |
| --- | --- |
| Bindings, direct hotkey, access password | All hotkeys on the Hotkeys page |
| Mouse & idle: which mouse buttons, which corners, idle auto-hide and its idle time | Multi-click interval, restoring with the same button, triggering on fast movement only, restoring from a corner |
| Everything under Hiding | Whitelist, pinned windows |
| Everything under Power & Memory | General |

## Deleting a workspace

Click **Delete** next to **Delete this workspace** on the Overview page, or the trash icon under **Manage**.

- Its bindings are deleted with it, and this can't be undone. Any windows it had put away return to the desktop.
- At least one workspace must remain.
- If you delete the current workspace, ZoneDeck switches to another workspace without an access password. If all the others have one, switch to one of them first, then delete.
- To delete a workspace with an access password, you have to enter the password first.
