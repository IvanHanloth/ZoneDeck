---
title: General settings
---

# General settings

The **General** page at the bottom of the settings window's navigation pane gathers startup privileges, the display language, keys, appearance, tray & notifications, When hiding, logs and tools; these settings apply to every workspace. For tray & notifications see [Alerts](/en/guide/notifications); for the rest of what happens when hiding see [Hiding options](/en/guide/hiding); for the window recovery tool see [Window recovery & crash self-healing](/en/guide/recovery).

![ZoneDeck general settings page](/static/screenshot-4.png)

## Startup & permissions

### Start with Windows

Toggles whether the core starts automatically when you sign in. For the mechanism, see [Start with Windows](/en/guide/autostart).

### Core privileges

Shows the core's current state (stopped / standard user / administrator) and offers buttons to **start or restart the core as administrator**.

The following features require the core to run as administrator:

- [Enhanced freezing](/en/guide/freeze#use-enhanced-freezing);
- [Highest-privilege scheduled-task startup](/en/guide/autostart).

### Always run as administrator

Approve once, and the core starts as administrator every time without another User Account Control (UAC) prompt. Programs that themselves run as administrator can only be hidden when the core runs as administrator too.

- Turning the switch on shows **one** UAC prompt, which registers a highest-privilege scheduled task. From then on, startup with Windows, manual starts and the **Restart as administrator** button all elevate through that task without a prompt.
- **Works for administrator accounts only.** Under a standard user account, a "highest privileges" task still runs with standard privileges.
- Moving the program invalidates the approval. An **Approve again** button appears next to the switch; click it and confirm once more.
- Turning the switch off deletes the scheduled task and may show one more UAC prompt.

::: warning Portable build: mind who can write to the program folder
Once approved, anyone who can replace the program files gets administrator rights without a prompt. The installed build lives in a system-protected folder and is not affected; keep the portable build somewhere other programs cannot write to.
:::

## Language

### Display language

Sets the language used by the settings window and by the core's tray menu and notifications.

Options: **Follow system / 简体中文 / English / 繁體中文**. Default **Follow system**.

- With "Follow system", the Windows display language decides: Chinese (Taiwan / Hong Kong / Macau) shows Traditional Chinese, other Chinese variants show Simplified Chinese, English shows English, and any other language falls back to Simplified Chinese.
- Changes take effect immediately in both the settings window and the core; no restart is needed.
- Runtime logs are unaffected by this setting and are always written in Simplified Chinese.

## Keys

### Tell left and right modifier keys apart

**Off** by default: the left and right `Ctrl`, `Alt`, `Shift` and `Win` are interchangeable. When on, they count as different keys, both for hotkeys and for the modifiers of mouse buttons. See [Telling left and right modifiers apart](/en/guide/hotkeys#telling-left-and-right-modifiers-apart).

## Appearance

### Theme

Sets the colors of the settings window. Options: **Follow system / Light / Dark**. Default **Follow system**.

- With "Follow system", the window switches along with the Windows light / dark mode.
- Changes take effect immediately. The preference is stored on this computer only and is not written to the config file.

## When hiding

Takes care of ZoneDeck itself when windows are hidden. Both options apply to every workspace.

### Also hide the tray icon

When on, hiding the windows **hides ZoneDeck's own tray icon as well** for extra discretion; triggering restore brings back both the windows and the icon.

- **Off** by default. Requires [Show the tray icon](/en/guide/notifications#show-the-tray-icon); otherwise it is greyed out.
- It only affects ZoneDeck's own tray icon. Icons of the apps whose windows are hidden are controlled by [Also hide the apps' tray icons](/en/guide/hiding#also-hide-the-apps-tray-icons).
- To keep the icon hidden **all the time**, turn off [Show the tray icon](/en/guide/notifications#show-the-tray-icon) instead; this option only applies while windows are hidden.

::: warning
Once the tray icon is hidden you cannot click it to restore or open the settings. Be sure to remember your **hide / show hotkey** or mouse gesture, and use that to restore.
:::

### Also hide the settings window

When hiding is triggered, the ZoneDeck settings window is **hidden along with everything else** if it happens to be open, and comes back with the rest on restore; if it is not open, it is left alone.

- **Off** by default on a new install; an existing configuration keeps its value after upgrading.
- [Open the settings window](/en/guide/notifications#tray-icon-click-actions) on the tray releases it first, so the settings window is always one click away while the icon is there.
- With [process freezing](/en/guide/freeze) enabled, the settings window is frozen once hidden.
- Switching workspaces never puts the settings window away.

### Hide other apps' tray icons

To hide an app's icon together with its windows, turn on [Also hide the apps' tray icons](/en/guide/hiding#also-hide-the-apps-tray-icons).

To keep an icon hidden **all the time**, use Windows itself: open the taskbar settings (the **Windows taskbar settings** link at the bottom of the When hiding group, or [taskbar settings](ms-settings:taskbar) here — the link works only on Windows, and the browser asks for confirmation first) and choose which icons appear in the taskbar corner. For detailed steps see Microsoft's guide [Customize the taskbar in Windows](https://support.microsoft.com/en-us/windows/experience/personalization/customize-the-taskbar-in-windows#system-tray).

## Logs

### Log retention

Core runtime logs are stored per day in the **`logs` folder inside the data folder**, and older logs are cleaned up automatically when the core starts.

Options: **Off / 3 days / 7 days / 14 days / 30 days**. Default **7 days**. Choosing "Off" disables logging entirely.

### Log level

Only entries at the selected level **or above** are recorded. Options: **Debug / Info / Warning / Error**. Default **Warning**.

| Level | What gets recorded |
| --- | --- |
| Debug | Everything, including every hide/restore and hotkey registration result |
| Info | Milestones beyond that routine activity, such as the first launch after an update |
| Warning (default) | Warnings and errors only: hotkey registration failures, rules that matched no window, an unclean shutdown detected on the previous run |
| Error | Errors only: the core failing to start, an unreadable config, crash reports |

At the default "Warning", everyday hide and restore activity is **not written to the log**, leaving only entries that deserve attention. Before reporting an issue you can lower it to "Debug", reproduce the problem once, then set it back. The option is unavailable while log retention is set to "Off".

Whatever the level, each run writes one session marker on startup and one on a clean exit, carrying the version and the data folder.

::: tip Check the logs first when troubleshooting
When something goes wrong, the logs in the `logs` folder are the primary source for diagnosing it. Attaching the relevant log to a report greatly speeds up investigation. See also [Window recovery & crash self-healing](/en/guide/recovery).
:::

## Tools

### Window recovery tool

For **recovering windows that were hidden by mistake and cannot be restored with a hotkey**. Click "Open" to list every window, then tick the ones to restore. See [Window recovery & crash self-healing](/en/guide/recovery#the-window-recovery-tool).
