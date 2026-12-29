---
title: FAQ
description: Answers to common ZoneDeck questions, including its relation to Boss-Key, hotkeys that don't respond, windows that won't hide or come back, forgotten passwords and antivirus alerts.
---

# FAQ

## About ZoneDeck

### What is ZoneDeck?

ZoneDeck is a desktop workspace manager for Windows, formerly called Boss-Key. One hotkey hides and mutes the windows you have chosen, along with other programs' tray icons, and another press brings them back. You can also sort windows into workspaces and switch between them with one key.

### Is ZoneDeck free?

Yes. Starting with 4.0, ZoneDeck is open source under the GPL-3.0 license, and every feature is free. Download it from [GitHub Releases](https://github.com/IvanHanloth/ZoneDeck/releases); see [Installation & editions](/en/guide/installation).

### How are Boss-Key and ZoneDeck related?

They are the same program. Boss-Key was renamed to ZoneDeck in v3.1. The author and repository are the same, and all its features are still there. See [Boss-Key is now ZoneDeck](/en/boss-key).

### Will I lose my settings when I upgrade?

No. When you upgrade from v3, bindings, hotkeys and options are all kept. Your old bindings become the window group "Previous hide list" and work as before. If you upgrade from Boss-Key v2 or v3.0, you have to copy the configuration file yourself; see [Upgrading from v3](/en/guide/upgrade-v3).

### Which systems are supported?

Windows 10 and Windows 11. There has been no Windows 7 package since v3, and macOS and Linux aren't supported.

### Does it go online or collect my information?

Opening the settings window checks online for updates and announcements. Anonymous usage statistics are turned on only if you agree, and don't include window titles, program names or what you type.

If the program runs into an error, a log is sent only if you click **Report to the developer**. Logs contain no window titles but may contain program names. You can expand and review the log before sending it. See the [privacy statement](/en/privacy).

## Hiding and restoring

### Can it hide other programs' tray icons?

Yes. ZoneDeck can hide tray icons created by other programs. Once all windows of a program are hidden, its icon disappears from the taskbar corner too, and comes back when the windows are restored. This is on by default and works on Windows 10 and Windows 11, though the icons of some programs may not be recognized. See [Also hide the apps' tray icons](/en/guide/hiding#also-hide-the-apps-tray-icons).

To keep an icon from ever showing, see [Hide other apps' tray icons](/en/guide/options#hide-other-apps-tray-icons).

### Nothing happens when I press the hotkey

Check these in order:

1. **Is the background service running?** Look at the [status bar](/en/guide/getting-started#status-bar) at the bottom of the settings window.
2. **Are there windows to hide?** The hide hotkey acts on the current workspace and on window groups that [follow the hide hotkey](/en/guide/window-groups#following-the-hide-hotkey). Make sure your windows are bound there.
3. **Is another program using the hotkey?** If so, you get the notification "Hotkey taken by another program". Choose a different combination, or turn on the [low-level keyboard hook](/en/guide/hotkeys#low-level-keyboard-hook-and-pass-through) for it.
4. **Is listening paused?** If the status bar shows "Hotkeys paused", move the pointer out of the mouse button picker or finish recording the hotkey.

### Programs running as administrator won't hide

Windows doesn't let programs with standard privileges operate windows with administrator privileges, so ZoneDeck has to run as administrator too:

- For now: click **Restart as administrator** in the status bar.
- For good: turn on [Always run as administrator](/en/guide/options#always-run-as-administrator) under **General › Startup & permissions**.

If a window still won't hide, the program may refuse to be hidden. This is common with games that have anti-cheat protection.

### A program is no longer hidden after I reopen it

Most likely only the window that was open at the time is bound. Bind the whole program instead, which includes windows opened later. See [Adding a binding](/en/guide/binding#adding-a-binding).

### A window I just opened disappeared when I switched workspaces

By default, a workspace temporarily takes in windows you open while using it. They are put away when you switch to another workspace and appear again when you switch back. To keep a window showing all the time, or to turn this behavior off, see [Pinned windows](/en/guide/workspaces#pinned-windows) and [Temporary windows](/en/guide/workspaces#temporary-windows).

### I can't get a window back

Click **Show Windows** in the tray menu first. If the window still doesn't appear, use the [window recovery tool](/en/guide/recovery#window-recovery-tool).

### I forgot my access password

It can't be recovered. For what you can do, see [Access password › Forgotten password](/en/guide/access-password#forgotten-password).

### Will restoring pop up programs I closed to the tray?

No. ZoneDeck restores only the windows it has hidden itself. Windows that a program has put into the tray are not affected.

### The enhanced freezing switch is grayed out

Three conditions must be met: **Freeze processes when hiding** is on, the background service runs as administrator, and `pssuspend64.exe` is in the program folder. The settings window tells you which one is missing. See [Use enhanced freezing](/en/guide/freeze#use-enhanced-freezing).

## Running the program

### The settings window doesn't open

The settings window depends on Microsoft Edge WebView2, which some stripped-down Windows builds don't include. Install it from the [Microsoft website](https://developer.microsoft.com/en-us/microsoft-edge/webview2) and try again. The background service doesn't depend on it, so hotkeys you have already set up keep working.

### I can't see the tray icon. How do I open the settings window?

First click the `^` on the right of the taskbar to see if the icon is in there. If you have turned off **Show the tray icon**, run ZoneDeck again to open the settings window.

### My antivirus software reports or blocks it

ZoneDeck has to listen for hotkeys and hide other programs' windows, which can be mistaken for malicious behavior. Make sure your copy is from the [official Releases page](https://github.com/IvanHanloth/ZoneDeck/releases), then add the program folder to your antivirus software's trusted list. If you are told that `ZoneDeck.exe` can't be found, it has most likely been quarantined; restore it from there.

::: details Check that a file is an official build
Officially released files come with a build provenance attestation. Install the [GitHub CLI](https://cli.github.com/) and run:

```powershell
gh attestation verify <file> -R IvanHanloth/ZoneDeck
```
:::

### I see "Could not save the configuration"

ZoneDeck can't write to `config.json` in the data folder. Common causes:

- **Security software is blocking it**: add the program folder and the [data folder](/en/guide/installation#where-data-is-stored) to its trusted list. "Controlled folder access" in Windows Security can block it as well, in which case you need to allow ZoneDeck.
- **The file is read-only**: right-click `config.json` › Properties and untick "Read-only".

Then change any setting again to save.

## Didn't find your answer?

Tell us in the program or on GitHub, see [Reporting problems](/en/guide/update#reporting-problems).
