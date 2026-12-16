---
title: Quick start
description: Finish your first setup with the getting-started guide, and learn about the two levels of the ZoneDeck settings window, its status bar, the tray menu and the default hotkeys.
---

# Quick start

The first time it starts, ZoneDeck opens the settings window and takes you through the getting-started guide. Once you finish it, the basic setup is done.

## Getting-started guide

![ZoneDeck getting-started guide](/static/v4/en/onboarding.png)

1. **Welcome page**: click **Get started**. You can change the display language in the top-left corner.
2. **Pick the windows to manage**: tick a program's name to include the whole program, including windows opened later, or expand it and tick only some of its windows. You can also click **Capture** and then click a window on screen.
3. **Press Ctrl+Q to try it**: press the hotkey to hide the windows you just picked, and press it again to bring them back. If nothing happens, you can change the hotkey right there.
4. **Workspaces**: rename the current workspace or create another one, and try switching.
5. **Window groups**: create a window group, or click **Not now**.
6. **Saving power**: choose whether programs should slow down, pause or give back memory while their windows are hidden.
7. **All set**: lists the hotkeys you have set and lets you turn on **Start with Windows**.

You can click **Skip guide** at any point and [reopen the guide](/en/guide/options#reopen-the-getting-started-guide) later from **General**. At the end you are asked whether to take part in anonymous usage statistics. Choosing **No thanks** doesn't affect any feature. See [Anonymous usage statistics](/en/guide/update#anonymous-usage-statistics).

If you upgrade from v3, you see a different, shorter guide. See [Upgrading from v3](/en/guide/upgrade-v3).

## Everyday use

- Press `Ctrl + Q` to hide and press it again to restore. By default, the foreground window you are using is hidden along with the bound windows; you can turn this off in the [hiding options](/en/guide/hiding).
- You can close the settings window at any time. ZoneDeck keeps running in the background.
- To open the settings window again, double-click the tray icon or run ZoneDeck again.

## Default hotkeys

| Action | Default |
| --- | --- |
| **Hide / show current workspace** | `Ctrl + Q` |
| **Stop background service** | `Win + Esc` |
| Hide / show (mouse) | Double-click the middle mouse button |

All other hotkeys are not set by default. To change them, see [Hotkeys, mouse & idle](/en/guide/hotkeys).

## The settings window

The navigation on the left of the settings window has two levels. Changes are saved automatically and take effect immediately. Use **Find a setting** in the title bar to go straight to a setting by name.

### First level: lists and shared settings

This is where you start when the settings window opens.

| Page | Contents |
| --- | --- |
| **Workspaces** | Switch, create and manage [workspaces](/en/guide/workspaces) |
| **Window groups** | Show, hide, create and manage [window groups](/en/guide/window-groups) |
| **Hotkeys** | All [keyboard hotkeys](/en/guide/hotkeys#keyboard-hotkeys) |
| **Global settings** | The [global values](/en/guide/workspaces#global-settings-and-custom-settings) for Mouse & idle, Hiding, and Power & Memory |
| **Whitelist** | Programs to [skip](/en/guide/whitelist) when hiding |
| **Power stats** | The [accumulated results](/en/guide/freeze#power-stats) of freezing and efficiency mode |
| **About & Feedback** | Version information, [update checks, announcements and feedback](/en/guide/update) |
| **General** | Starting with Windows, permissions, language, tray and notifications, logs and more. See [General settings](/en/guide/options) |

### Second level: one workspace or window group

Click **Configure** on the Workspaces page, or a row on the Window groups page, to get here. Changes affect only the workspace or window group you are configuring. Click the back arrow in the header to return to the list, or the name to change to another one.

| Page | Contents |
| --- | --- |
| **Overview** | Name, direct hotkey, access password, custom settings, and deleting |
| **Bindings** | The windows and programs it contains. See [Binding windows & programs](/en/guide/binding) |
| **Mouse & idle** | Mouse buttons, screen corners and idle auto-hide. See [Hotkeys, mouse & idle](/en/guide/hotkeys) |
| **Hiding** | Muting, pausing playback and other extra actions. See [Hiding options](/en/guide/hiding) |
| **Power & Memory** | Freezing, efficiency mode and memory usage. See [Process freezing & power saving](/en/guide/freeze) |

## Status bar

The status bar at the bottom of the settings window shows the state of the background service. The background service does the work of hiding windows and listening for hotkeys, so none of that works while it isn't running. If it isn't running when you open the settings window, it is started automatically.

**Background service stopped**:

<StatusBar variant="offline" />

- <Play class="lucide-inline" style="color:#0e7490" /> **Start background service**: starts it with standard privileges.
- <Shield class="lucide-inline" style="color:#3b82f6" /> **Start as administrator**.

**Background service running**:

<StatusBar variant="user" />

- <Shield class="lucide-inline" style="color:#3b82f6" /> **Restart as administrator**: for when you need this, see [Programs running as administrator won't hide](/en/guide/faq#programs-running-as-administrator-won-t-hide).
- <RotateCw class="lucide-inline" style="color:#d97706" /> **Restart background service**.
- <Power class="lucide-inline" style="color:#e5484d" /> **Stop background service**: restores all hidden windows first.

When it runs as administrator, the dot in front of the status text becomes a shield:

<StatusBar variant="admin" />

On the right of the status bar:

- <ScrollText class="lucide-inline" /> **View logs**: opens the [log viewer](/en/guide/options#viewing-logs).
- **Hotkeys active / Hotkeys paused**: while you record a hotkey, or while the pointer is over the mouse button picker, listening is paused to avoid triggering by accident. It resumes automatically afterwards.
- <Check class="lucide-inline" style="color:#0e7490" /> **Saved / Saving…**: whether your settings have been saved.

## Tray menu

Right-click the tray icon to open the menu. If you can't see the icon, click the `^` on the right of the taskbar.

| Menu item | What it does |
| --- | --- |
| **Settings** | Opens the settings window |
| **Hide Windows** / **Show Windows** | Same as the hide hotkey |
| **Window Recovery Tool** | Opens the [window recovery tool](/en/guide/recovery#window-recovery-tool) |
| **Auto Hide (workspace name)** | Turns [idle auto-hide](/en/guide/hotkeys#auto-hide-when-idle) on or off for the current workspace |
| **Start with Windows** | Turns [starting with Windows](/en/guide/options#start-with-windows) on or off |
| **About** | Opens the About & Feedback page |
| Workspace names | Click one to switch to it. The current workspace has a check mark. Not shown if there is only one workspace |
| **Show “window group name”** | Shows or hides the window group. A check mark means it is showing. Not shown if there are no window groups |
| **Exit** | Restores all hidden windows and exits the background service |

By default, a single click on the icon hides / shows the current workspace, and a double click opens the settings window. You can change these actions, see [Tray icon click actions](/en/guide/notifications#tray-icon-click-actions).

## Next steps

- Not sure whether to use a workspace or a window group: [Workspace or window group?](/en/guide/workspaces-and-groups)
- Bind many windows at once by title or program name: [Matching by name](/en/guide/binding#matching-by-name)
- Have hidden programs use fewer resources: [Process freezing & power saving](/en/guide/freeze)
