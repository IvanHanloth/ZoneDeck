---
title: Hiding options
description: Choose what else ZoneDeck does when it hides windows, from muting and pausing playback to minimizing and hiding the tray icons of other programs, and learn which windows need administrator rights.
---

# Hiding options

The **Hiding** page decides what else happens when windows are hidden. All of it is undone when they are restored, except that paused playback doesn't continue by default. For that, turn on [Resume playback on restore](#pause-playback-as-well).

![ZoneDeck Hiding page with two sections: General and ZoneDeck itself](/static/v4/en/hiding.png)

It appears in two places:

- **Global settings › Hiding**: the defaults for workspaces and window groups.
- The **Hiding** page of each workspace and window group, where any setting can be customized. See [Global settings and custom settings](/en/guide/workspaces#global-settings-and-custom-settings).

| Section | Setting | Default | Available for window groups |
| --- | --- | :---: | :---: |
| General | [Mute after hiding](#mute-after-hiding) | On | Yes |
| General | [Also hide the foreground window](#also-hide-the-foreground-window) | Off | No |
| General | [Pause playback as well](#pause-playback-as-well) | Off | Yes |
| General | [Resume playback on restore](#pause-playback-as-well) | Off | Yes |
| General | [Minimize windows before hiding](#minimize-windows-before-hiding) | Off | Yes |
| General | [Also hide the apps' tray icons](#also-hide-the-apps-tray-icons) | On | Yes |
| ZoneDeck itself | [Also hide the tray icon, Also hide the settings window](#zonedeck-itself) | On | No |

A window group handles only the windows bound to it, so it doesn't have **Also hide the foreground window** or the **ZoneDeck itself** settings.

## General

### Mute after hiding

Mutes the program once it is hidden and unmutes it when restored. Only that program is affected; other sound stays as it is.

- Covers all playback devices in use. Programs playing through an external sound card or a device of their own are muted too.
- A program is not muted while it still has a window on the desktop. If a browser has two windows open and you hide only one, you keep hearing it.
- If a program is running in several instances, hiding all windows of one instance mutes the others too.
- A program you had already muted in the volume mixer stays muted after it is restored.

To keep a program from being muted, tick **Mute** under **Skip** in the [whitelist](/en/guide/whitelist).

### Also hide the foreground window

Hides the foreground window you are using in addition to the bound windows, for when you hadn't bound the window you are looking at. It comes back with the others. Off by default on a fresh installation; keeps its value when you upgrade from v3.

This setting doesn't cause the foreground window to be put away when you switch workspaces.

### Pause playback as well

Pauses music or video playing in the programs being hidden. Muting only makes them silent; pausing really stops them.

- Pausing goes through the Windows media controls and targets only the hidden programs, leaving other players alone.
- For programs that don't support the media controls, ZoneDeck uses the keyboard's Play/Pause media key instead, but only if the program is actually making sound and no other player would be affected. Some programs may not pause.

Expand the row to turn on **Resume playback on restore**. It resumes only what ZoneDeck paused and is still paused. Anything paused with the media key is not resumed automatically.

### Minimize windows before hiding

Minimizes windows before hiding them, which reduces background load for some game engines. Restoring returns them to how they were: maximized windows are maximized again, and minimized ones stay minimized.

### Also hide the apps' tray icons

ZoneDeck can hide **tray icons created by other programs**, not only its own. Once all windows of a program are hidden, its tray icon is hidden as well, and comes back when the windows are restored. This is on by default and works as soon as a window is bound; there is nothing to set up for each icon.

- The icon stays while the program still has a window on the desktop. Programs that [skip hiding](/en/guide/whitelist#the-three-switches) in the whitelist are not affected either.
- Icons of programs with the same name are handled together. System icons such as volume and network are never hidden.
- Only icons currently showing are hidden. Icons a program had hidden itself don't appear when you restore.
- Works on Windows 10 and Windows 11. The icons of some programs may not be recognized; the icon then stays where it is, and the windows are hidden as usual.

To keep an icon out of sight all the time, turn it off in the Windows taskbar settings. See [Hide other apps' tray icons](/en/guide/options#hide-other-apps-tray-icons).

## ZoneDeck itself

When windows are hidden, ZoneDeck can also hide its own [tray icon](/en/guide/options#also-hide-the-tray-icon) and [settings window](/en/guide/options#also-hide-the-settings-window), and bring them back when the windows are restored. These two settings are available for workspaces only, not for window groups.

## Windows that can't be hidden

**To hide the windows of a program running as administrator, the background service must run as administrator too.** This is a Windows restriction: programs with standard privileges can't operate the windows of administrator programs. Task Manager, Registry Editor, and some games and emulators that require administrator rights fall into this category.

The solution is to turn on [Always run as administrator](/en/guide/options#always-run-as-administrator) under **General › Startup & permissions**. If you need it only temporarily, click **Restart as administrator** in the same place.

When hiding fails, the log records which program it was and whether permissions were the cause. If a window still can't be hidden with administrator rights, the program most likely refuses to be hidden or is protected by the system.

## How restoring works

ZoneDeck undoes only the changes it made itself:

- Windows return to their position before hiding.
- Windows that you or another program brought up in the meantime are not moved or resized.
- Windows that weren't visible before hiding don't pop up on restore.
