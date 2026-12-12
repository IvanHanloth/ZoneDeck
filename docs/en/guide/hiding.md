---
title: Hiding options
---

# Hiding options

**Hiding** decides what else happens when windows are hidden: muting, also hiding the active window, pausing playback and minimising. It lives in two places in the settings window:

- **Global settings › Hiding**: the defaults for every workspace.
- **Each workspace's own Hiding page**: can customize any of these items. A customized row shows a "Custom" badge and can be reset to global at any time; see [Workspaces](/en/guide/workspaces).

For how hiding is triggered see [Hotkeys, mouse & idle](/en/guide/hotkeys); for process freezing and memory trimming see [Process freezing](/en/guide/freeze); for whether the tray icon is shown at all and what clicking it does, see [Alerts](/en/guide/notifications#show-the-tray-icon).

::: tip Tray icon and settings window
"Also hide the tray icon" and "Also hide the settings window" are under **General › When hiding** and apply to every workspace; see [General settings](/en/guide/options#when-hiding).
:::

## Mute after hiding

**Mutes the audio of the target process** while hidden, and unmutes it automatically when restored. Useful when hiding a window that is playing video or music.

- **On** by default.
- Based on Windows Core Audio session muting: only the target process is muted; other system sounds are unaffected.
- Only mutes set by ZoneDeck are lifted: a program you had already muted yourself in the volume mixer stays muted after restoring.

## Also hide the active window

When on, pressing the hide hotkey also hides **the foreground window you are currently using**, in addition to the bound windows.

- **On** by default.
- Useful when the window you happen to be looking at was not bound in advance.
- Does not apply when switching workspaces: a switch only puts away the windows bound to that workspace, never the foreground window.

## Pause playback as well

Tries to pause any playing media as the windows are hidden.

- **Off** by default.
- Only the hidden program is affected: ZoneDeck goes through the system media controls to pause that program's own media session.
- Programs that never register a media session with the system fall back to sending the media pause key.
- It differs from "mute after hiding": muting only silences the audio, whereas the pause key actually stops playback.
- ZoneDeck's **process freezing** has the same pausing effect while also cutting resource usage — see [Process freezing](/en/guide/freeze).

### Resume playback on restore

Carries on playing the media this round paused when the windows come back. Requires "Pause playback as well".

- **Off** by default: playback stays paused after restoring.
- Only media this program paused, and that is still paused, is resumed — if you pressed play yourself or moved on to something else while hidden, nothing interrupts it.
- Only programs paused through the system media controls are resumed precisely; those that fell back to the pause key are not.

## Minimise windows before hiding

When on, each window is **minimised** before it is hidden, and restored to the size it had beforehand when you bring it back.

- **Off** by default.
- A window that was **maximised** before hiding comes back maximised — it is not shrunk to a normal size.
- A window that was **already minimised** stays minimised: ZoneDeck did not minimise it for you, so it does not restore it for you either.
- Some programs release resources when they receive the minimise message (pausing rendering, collapsing to the tray). Pair this with [process freezing](/en/guide/freeze) for a more pronounced effect.

## Also hide the apps' tray icons

When on, once **all of an app's windows are hidden**, its tray icon is hidden too, and comes back when the windows are restored.

- **Off** by default. Window groups can set it separately.
- If the app still has a window on the desktop, its icon stays; so does the icon of any app set to ignore hiding in the [whitelist](/en/guide/whitelist).
- Icons of all processes with the same name are covered; system icons such as volume and network are never hidden.
- Only icons showing at that moment are hidden. An icon the app hid on its own is not brought back on restore.
- Works on Windows 10 and Windows 11. A few apps' icons may not be recognised; their icons stay as they are, and the windows are hidden as usual.

ZoneDeck's own icon is controlled separately; see [Also hide the tray icon](/en/guide/options#also-hide-the-tray-icon).

::: tip Hiding and restoring are one paired switch
ZoneDeck's "restore" only reverses the changes **it made itself**: a window it never minimised is not resized, and a window it never hid (one the program hid on its own) is not popped back up. Side effects such as muting and freezing are still applied and undone as usual.
:::
