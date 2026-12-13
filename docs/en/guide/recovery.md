---
title: Window recovery & crash protection
description: Bring back windows that a hotkey can't restore with the ZoneDeck window recovery tool, and learn how ZoneDeck takes over windows still hidden after an abnormal exit.
---

# Window recovery & crash protection

Hiding only makes a window invisible. The program keeps running and nothing in it is lost. If a window doesn't come back, try these in order:

1. Press the hide hotkey again, or click **Show Windows** in the tray menu.
2. Check whether it belongs to another workspace or is in a hidden window group. Switch to that workspace, or show that window group.
3. Use the window recovery tool described below.
4. Click **Exit** in the tray menu. A normal exit restores every window ZoneDeck has hidden.

## Window recovery tool

Click **Window Recovery Tool** in the tray menu, or go to **General › Tools › Window recovery tool**.

1. Select the windows to bring back. Hidden windows are listed too, and you can use the search box to find them.
2. Click **Show windows**.

This also resumes frozen programs and unmutes them. If a window belongs to a workspace or window group with an [access password](/en/guide/access-password), you have to verify it first.

::: warning Only restore windows you recognize
The list also includes background windows that programs have hidden themselves. Forcing them to show may give you blank windows.
:::

The tool can also act on the selected windows directly:

| Button | What it does |
| --- | --- |
| **Hide windows** | Only hides them, without muting or freezing |
| **Freeze processes** | Pauses the programs they belong to. Scope and method come from the current workspace's [Power & Memory](/en/guide/freeze) settings |
| **Resume processes** | Lets frozen programs continue |

## Crash protection

### Taking over hidden windows

Every time the background service hides windows, it records which ones in a recovery file (`recovery.json`), and deletes the file on a normal exit. If it is interrupted, it checks the records one by one the next time it starts:

- **Windows that match** stay hidden and still belong to their original workspace or window group. Press the hide hotkey to restore those of the current workspace, switch to another workspace to show its windows, or show the window group they are in. If an [access password](/en/guide/access-password) is set, it is still required.
- **Records that don't match**, because the window has been closed or is already showing, are dropped, and you get the notification "Some hidden-window records went stale".
- **If nothing matches in a workspace or window group**, the programs that were frozen or muted with it are resumed and unmuted, and everything is back to normal.

Old records are no longer valid after you restart the computer and are simply dropped.

### Automatic restart after a crash

If the method of [Start with Windows](/en/guide/options#start-with-windows) is "Scheduled task" and the background service it started exits abnormally, Windows tries to restart it every minute, up to 3 times. A background service you started by hand doesn't have this protection; just run ZoneDeck again.

If you use **Always run as administrator**, also turn on **Start as administrator** to keep this protection working.

## Data files

These files are in the [data folder](/en/guide/installation#where-data-is-stored):

| File | Contents |
| --- | --- |
| `config.json` | All settings and bindings. This is the one to back up |
| `config.json.bad` | The original configuration file, kept when it is damaged and can't be read. ZoneDeck then goes back to its initial settings |
| `recovery.json` | Records of hidden windows. Don't delete it while windows are hidden |
| `tray_icons.json` | Records of other programs' tray icons that have been hidden |
| `stats.json` | [Power stats](/en/guide/freeze#power-stats) |
| `logs\ZoneDeck-year-month-day.log` | Logs. For how long they are kept, see [Log retention](/en/guide/options#log-retention) |
