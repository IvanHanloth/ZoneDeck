---
title: Upgrading from v3
description: Upgrade to ZoneDeck 4.0 from v3 or Boss-Key. Old bindings become the window group "Previous hide list" and hotkeys stay the same. Includes steps for Boss-Key v2 and v3.0.
---

# Upgrading from v3

After upgrading from v3 to 4.0, **everything works as before**: `Ctrl + Q` (or the hotkey you changed it to) still hides and restores the windows you had bound, and your bindings, hotkeys and settings are all kept. If you don't want the new features, you don't need to change anything.

## How to upgrade

1. Restore all hidden windows.
2. If you want a way back, back up `config.json` from the data folder. See [Where data is stored](/en/guide/installation#where-data-is-stored).
3. Update the program:
   - **Installer**: run the new installer. It installs to the same location.
   - **Portable**: exit ZoneDeck and overwrite the files in the old folder with the new ones.
4. Start ZoneDeck. The settings window opens automatically.

::: warning These steps are for v3.1 and v3.2
Boss-Key v2 and v3.0 are separate from today's ZoneDeck and aren't replaced by it. Follow [Upgrading from Boss-Key v2 or v3.0](#upgrading-from-boss-key-v2-or-v3-0) instead.
:::

## Your old bindings are now a window group

Version 4.0 adds workspaces and window groups. When you upgrade, your old binding rules are placed in a window group called **Previous hide list**:

- It has **Hide with the hide hotkey and auto-hide** turned on, so the hide hotkey, mouse buttons, screen corners and idle auto-hide all act on it as before.
- It isn't affected by workspace switches. If you create workspaces later and switch between them, these windows don't come and go with them.
- The **Default workspace** is empty and doesn't add newly opened windows automatically.

To change which windows are hidden, go to **Window groups › Previous hide list › Bindings**. You can rename the group or give it a toggle hotkey of its own, see [Window groups](/en/guide/window-groups).

If you would rather have these windows switch with a workspace, bind them again in a workspace and then delete the window group. For the difference between the two, see [Workspace or window group?](/en/guide/workspaces-and-groups)

## The upgrade guide

When you first open the settings window you see "Welcome back", with a list of the old bindings that were turned into a window group and an introduction to workspaces, window groups and the power settings. Click **See what's new** to continue, or **Skip guide** to go straight to the settings window. Neither affects your existing bindings.

If no windows were bound in the old version, you see the full [getting-started guide](/en/guide/getting-started#getting-started-guide) instead.

## Where your old settings are

| What you want to do | Where it is in 4.0 |
| --- | --- |
| Change which windows are hidden | **Window groups › Previous hide list › Bindings** |
| Change keyboard hotkeys | **Hotkeys** |
| Mouse buttons, screen corners, idle auto-hide | **Global settings › Mouse & idle** |
| Muting, pausing playback, hiding the tray icon and settings window | **Global settings › Hiding** |
| Freezing, efficiency mode, memory usage | **Global settings › Power & Memory** |
| Power statistics | **Power stats** |
| Tray and notifications | **General › Tray & notifications** |

Your old hiding and power settings become the **Global settings**. They apply to **Previous hide list** and to all workspaces, unless you customize one of them. See [Global settings and custom settings](/en/guide/workspaces#global-settings-and-custom-settings).

## Defaults that differ from a fresh installation

Upgrading doesn't change the values you had, so a few settings differ from a fresh installation:

| Setting | Upgraded from v3 | Fresh installation |
| --- | --- | --- |
| **Also hide the settings window** | Keeps its value; on by default in v3 | Off |
| **Add new windows to this workspace** for the default workspace | Off | On |
| **Notify when switching workspaces** | Same as your old **Notify when showing windows** | Off |
| Mouse buttons | Keep their values | Double-clicking the middle button hides |

Workspaces you create after upgrading behave as in a fresh installation: **Add new windows to this workspace** is on by default, so newly opened windows are put away with the workspace when you switch. See [Temporary windows](/en/guide/workspaces#temporary-windows).

## Upgrading from Boss-Key v2 or v3.0

These versions keep their settings in their own program folder. Installing ZoneDeck doesn't read them automatically, so you have to bring them over yourself.

1. Exit Boss-Key from its tray menu. This brings back every window it has hidden. Don't skip this step: the ZoneDeck installer force-closes Boss-Key if it is still running, and the windows it was hiding don't come back by themselves.
2. Open the Boss-Key program folder and copy `config.json` somewhere else. If you used enhanced freezing, copy `pssuspend64.exe` too. The installer edition is in `C:\Program Files (x86)\Boss-Key` (v2) or `C:\Program Files (x86)\Boss Key` (v3.0) by default. If you can't find it, right-click the Boss-Key shortcut and choose "Open file location".
3. Uninstall Boss-Key under **Apps** in Windows settings. For a portable copy, just delete the old folder.
4. Install ZoneDeck and **untick** the option to run it on the last page. If you use the portable edition, extract it but don't start it yet.
5. Put `config.json` into ZoneDeck's data folder:
   - Installer: `%APPDATA%\ZoneDeck`. Create the folder if it doesn't exist.
   - Portable: the folder that contains `ZoneDeck.exe`.
6. Put `pssuspend64.exe` into the folder that contains `ZoneDeck.exe`.
7. Start ZoneDeck.

Here too, your old bindings become the window group **Previous hide list**, and hotkeys and most options are kept. The file path matching option of v2 is not carried over: all old bindings are treated as single windows. To hide a whole program, including windows opened later, [switch to the whole program](/en/guide/binding#switching-to-the-whole-program) on the group's Bindings page.

If Boss-Key was set to start with Windows, ZoneDeck turns on its own startup and removes the old entry.

It's fine if you have already started ZoneDeck: exit it and close the settings window, replace the `config.json` in the data folder with your old one, and start it again.

::: info If you see "An old version is still running"
ZoneDeck doesn't start while Boss-Key v3 is running. Exit the old version from its tray menu, or end `Boss Key.exe` in Task Manager, then start ZoneDeck.
:::

## Going back to an older version

Version 3 doesn't understand workspaces and window groups, and using a 4.0 configuration file with it loses your bindings. Before going back to v3, exit ZoneDeck from the tray menu so that all hidden windows come back, then put back the `config.json` you backed up before upgrading.
