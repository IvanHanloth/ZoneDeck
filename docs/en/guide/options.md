---
title: General settings
description: All of ZoneDeck's general settings explained, including starting with Windows, administrator rights, display language, theme and Mica, logs, privacy and the window inspector.
---

# General settings

**General** is at the bottom of the left navigation in the settings window. Its settings apply to all workspaces and window groups. The **Tray & notifications** section is covered in [Tray & notifications](/en/guide/notifications).

![ZoneDeck General page](/static/v4/en/options.png)

## Startup & permissions

### Start with Windows

Starts the background service automatically when you sign in to Windows. You can turn it on or off here or in the [tray menu](/en/guide/getting-started#tray-menu).

ZoneDeck prefers to register a **scheduled task** and falls back to a **registry** startup entry if that isn't possible. Once it is on, the method in use is shown next to the switch:

| | Scheduled task | Registry |
| --- | --- | --- |
| Start as administrator | Supported | Not supported |
| Restart automatically after an abnormal exit | Supported, see [crash protection](/en/guide/recovery#automatic-restart-after-a-crash) | Not supported |

Expand the row to find **Start as administrator**, which is off by default. Turning it on shows one User Account Control (UAC) prompt; after that, the background service starts as administrator when you sign in, without further prompts. It works only for administrator accounts. If you decline the prompt, your existing startup entry keeps working. Turning it off may show another prompt.

In older versions this switch could fail silently, leaving it on while startup actually used standard privileges. The settings window tells you when that is the case; click **Approve again** to fix it.

Starting automatically at sign-in never opens the settings window, not even on the first start after an update.

::: warning Moving or deleting a portable copy
The startup entry records where the program is, and stops working once the program has moved. After moving it, run ZoneDeck once by hand and the entry is updated to the new location. Before deleting it, turn off **Start with Windows**.
:::

### Background service privileges

Shows the current privileges of the background service: **Standard user** or **Administrator**. Click **Restart as administrator** to raise them temporarily, for the current run only.

Administrator rights are needed to:

- hide programs running as administrator. Windows doesn't let programs with standard privileges operate their windows.
- use [enhanced freezing](/en/guide/freeze#use-enhanced-freezing).

### Always run as administrator

Available since 4.0, off by default. You approve it once, and from then on the background service runs as administrator however it is started, without further UAC prompts. We recommend turning it on if some programs often can't be hidden.

- Turning it on shows one UAC prompt, after which the background service restarts as administrator.
- It works only for administrator accounts. With a standard account, the background service still runs with standard privileges.
- The approval becomes invalid if the program is moved. Click **Approve again** next to the switch.
- Turning it off may show another UAC prompt.

With this on, the background service also runs as administrator when it starts with Windows.

::: warning Mind who can write to the program folder
Once approved, anyone who can replace the program files can gain administrator rights without a prompt. With "Install for all users", the program is in `Program Files`, which Windows protects. The program folders of the portable edition and of "Install for me only" can be written to by programs with standard privileges, so make sure there is no software of unknown origin on your computer.
:::

## Language

### Display language

Choose **Follow system**, **简体中文** (Simplified Chinese), **English** or **繁體中文** (Traditional Chinese). The default is to follow the system. The settings window, tray menu and notifications all change immediately. If the system language is neither Chinese nor English, Simplified Chinese is used.

Logs are always written in Simplified Chinese.

## Keys

### Tell left and right modifier keys apart

Off by default. When on, the left and right `Ctrl`, `Alt`, `Shift` and `Win` count as different keys. See [Telling left and right modifiers apart](/en/guide/hotkeys#telling-left-and-right-modifiers-apart).

## Appearance

### Theme

Choose **Follow system**, **Light** or **Dark**. The default is to follow the system.

### Mica effect

Lets the colors of your desktop wallpaper show through the background of the settings window. On by default. Windows 11 only; the setting isn't available on Windows 10.

The theme and the Mica effect are stored on this computer only and don't move with a copy of `config.json`.

## Logs

Logs are kept per day in the `logs` folder of the [data folder](/en/guide/installation#where-data-is-stored). Logs contain no window titles, and your user folder is replaced with `%USERPROFILE%`.

### Viewing logs

Click **View logs** in the status bar, or **Open** next to **View logs** under **General** > **Logs**, to read the logs inside the settings window. Entries run from oldest to newest, and the viewer opens at the latest one.

- **Date**: shows the latest day by default. Choose another day or **All dates**.
- **Type**: click **Error**, **Warning**, **Info**, **Debug** or **Start & exit** to see only those entries. You can select several; with none selected, everything is shown.
- **Search**: finds text or times. When you enter several words separated by spaces, all of them must appear.
- **Refresh**: loads entries written since you opened the viewer.
- **Copy results**: copies every entry that matches the filters, ready to attach to a problem report.
- **Open log folder**: opens the folder with the log files in File Explorer.

If there are a lot of logs, only the newest 4 MB is loaded. Open the log folder for the full files.

### Log retention

Choose **Don't log**, **3 days**, **7 days**, **14 days** or **30 days**. The default is 7 days. Older logs are removed when the background service starts.

### Log level

Records only entries of the selected level or more severe. The default is **Warning**.

| Level | What is recorded |
| --- | --- |
| Debug | Every detail, including each time windows are hidden or restored |
| Info | Important events, such as the first start after an update |
| Warning | Hotkeys that couldn't be registered, windows that couldn't be hidden, an abnormal previous exit and so on |
| Error | Failure to start, a damaged configuration file, crashes and so on |

Before reporting a problem, set the level to **Debug**, reproduce the problem once and attach the log. Then set it back to **Warning**.

## Privacy

- **Anonymous usage statistics**: whether you take part in anonymous statistics. You can change it at any time, see [Anonymous usage statistics](/en/guide/update#anonymous-usage-statistics).
- **Privacy statement**: opens the [privacy statement](/en/privacy) on the website.

## Getting started

### Reopen the getting-started guide

Goes through the [getting-started guide](/en/guide/getting-started#getting-started-guide) again from the beginning. What you do in the guide changes your existing configuration directly; for example, windows you tick are added to the current workspace. Existing bindings and settings aren't cleared, and you can skip the guide at any point.

## Tools

### Window recovery tool

Brings back windows that can't be restored with a hotkey. See [Window recovery tool](/en/guide/recovery#window-recovery-tool).

### Window inspector

Shows the handle, class name, process and other properties of any window, for writing matching rules or reporting problems.

1. Click **Open**. The settings window is minimized for the time being.
2. Move the pointer over the window you want. Its properties are shown next to it.
3. Left-click to lock, and press `C` to copy all the information. Click again to unlock.
4. Press `Esc` to exit and return to the settings window.

The copied text contains the window title and program path, so check it before sending it to anyone.

## ZoneDeck itself

The first two settings below decide what happens to ZoneDeck itself when windows are hidden. They are in the **ZoneDeck itself** section of **Global settings › Hiding**, and can also be [customized](/en/guide/workspaces#global-settings-and-custom-settings) for a workspace. Window groups don't have them: hiding a window group on its own doesn't touch ZoneDeck's icon or window.

### Also hide the tray icon

On by default on a fresh installation; keeps its value when you upgrade from v3. When on, ZoneDeck's tray icon disappears along with the windows and returns when they are restored. Requires [Show the tray icon](/en/guide/notifications#show-the-tray-icon).

::: warning Remember the hotkey that restores your windows
Once the icon is gone, you can't click it to restore your windows. If you forget the hotkey, run ZoneDeck again to open the settings window and look it up on the Hotkeys page.
:::

To keep the icon from ever appearing, turn off [Show the tray icon](/en/guide/notifications#show-the-tray-icon). To hide the icons of the programs being hidden, see [Also hide the apps' tray icons](/en/guide/hiding#also-hide-the-apps-tray-icons).

### Also hide the settings window

If the ZoneDeck settings window is open when windows are hidden, hides it too and shows it again when they are restored. On by default on a fresh installation, where the setup guide also lets you change it; keeps its value when you upgrade from v3.

- While it is hidden, run ZoneDeck again to bring it back. If the tray icon is still there, **Settings** in the tray menu works too.
- It isn't hidden when you switch workspaces.

### Hide other apps' tray icons

When ZoneDeck hides a program's windows, it hides the program's tray icon too, and brings it back when you restore. See [Also hide the apps' tray icons](/en/guide/hiding#also-hide-the-apps-tray-icons).

To keep a program's icon off the taskbar **all the time**, use the settings built into Windows:

1. Open the Windows taskbar settings. **Windows taskbar settings** at the bottom of the **ZoneDeck itself** section takes you there, or use [this link](ms-settings:taskbar) (works on Windows only).
2. On Windows 11, expand "Other system tray icons". On Windows 10, click "Select which icons appear on the taskbar".
3. Turn off the programs you don't want to see.

Their icons move into the `^` on the right of the taskbar. For detailed steps, see [Customize the taskbar in Windows](https://support.microsoft.com/en-us/windows/experience/personalization/customize-the-taskbar-in-windows#system-tray) from Microsoft.
