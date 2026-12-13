---
title: Tray & notifications
description: Control the ZoneDeck tray icon, what clicking it does and its status dots, and choose when to get notifications or an on-screen hint, such as when hiding or switching workspaces.
---

# Tray & notifications

These settings are under **General › Tray & notifications** and apply to all workspaces and window groups.

## Show the tray icon

On by default. When off, the icon never appears, and its click actions, tooltip and status dots have no effect. Notifications and the on-screen hint are not affected. The change takes effect immediately.

::: warning Remember your hotkeys before turning it off
Without the icon you can't open the tray menu. **Running ZoneDeck again** still opens the settings window, but to restore windows you need a [hotkey or mouse gesture](/en/guide/hotkeys).
:::

To hide the icon only while windows are hidden, use [Also hide the tray icon](/en/guide/options#also-hide-the-tray-icon).

## Tray icon click actions

Expand **Show the tray icon** to choose an action for each kind of click:

| Click | Default action |
| --- | --- |
| **Single click** | Hide / show current workspace |
| **Double click** | Open the settings window |
| **Right click** | Open the tray menu |

The available actions are:

- **Do nothing**
- **Hide / show current workspace**: same as pressing the hide hotkey
- **Open the tray menu**: see [Tray menu](/en/guide/getting-started#tray-menu) for what is in it
- **Open the settings window**

::: tip Single clicks without the delay
When a double-click action is set, a single click runs only after Windows has made sure it isn't a double click, which causes a slight delay. Set **Double click** to **Do nothing** to remove it.
:::

## Tray icon tooltip

**Show the tray icon tooltip** is on by default and shows "ZoneDeck" when you hover over the icon. When off, no text is shown.

## Tray icon status

A colored dot in the bottom-right corner of the icon can show the state of the background service:

| Color | Default state |
| --- | --- |
| Red | Windows are hidden |
| Green | Auto hide is enabled |
| Yellow | Foreground window hiding is enabled |
| Blue | Process freezing is enabled |

Each color can be assigned a different state, including **Running as administrator** and **Hotkey monitoring is paused**, or **Do not show**. When several apply, only one is shown, in the order red > green > yellow > blue.

- The default states for green, yellow and blue reflect the settings of the current workspace and change when you switch.
- **Windows are hidden** means that the current workspace is hidden, including window groups hidden along with it. Window groups hidden on their own don't count.

::: warning Others can see the dot too
If you want to be discreet, set the colors in question to **Do not show**.
:::

## Notifications

Expand **Notifications** to turn individual system notifications on or off:

| Notification | Default | When it appears |
| --- | :---: | --- |
| **Notify on startup** | On | The background service starts |
| **Notify on exit** | On | The background service exits |
| **Notify on startup-setting changes** | On | You toggle **Start with Windows** in the tray menu |
| **Notify when hiding windows** | Off | The current workspace or the foreground window is hidden, including when switching workspaces puts windows away |
| **Notify when showing windows** | Off | The current workspace is restored |
| **Notify when switching workspaces** | Off | You switch workspaces with a hotkey or the tray menu, or switch to a workspace with an access password in the settings window |
| **Notify when hidden-window records go stale** | On | The background service starts after an abnormal exit and finds that some windows no longer match the [hidden-window records](/en/guide/recovery) |

- Showing or hiding a window group on its own doesn't trigger a notification.
- When you upgrade from v3, **Notify when switching workspaces** takes over the setting of **Notify when showing windows**.
- Messages that need your attention or confirm a result have no switch and always appear, for example when a hotkey is taken or duplicated, after adding open windows, or when the recovery file can't be written.

"The core" in notifications means the background service.

## On-screen hint

With **On-screen hint when switching workspaces** on, switching workspaces with a hotkey or the tray menu briefly shows the number and name of the workspace in the middle of the screen, fading out after about a second. It also appears when you switch to a workspace with an access password in the settings window. Available since 4.0, off by default.

- It appears on the monitor the pointer is on.
- It doesn't take focus, you can click through it, and it doesn't stay in the notification center.
- It is independent of **Notify when switching workspaces**, and the tray icon switch doesn't affect it either.
