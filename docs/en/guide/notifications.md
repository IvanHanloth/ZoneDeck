---
title: Alerts
---

# Alerts

ZoneDeck reflects the core's state through two kinds of hints: **system notifications** and **tray icon badges**. The **Tray & notifications** group on the settings window's **General** page lets you decide whether the tray icon is shown at all, what clicking it does, and how notifications and badges behave — so you stay informed without being interrupted. These settings apply to every workspace.

## Show the tray icon

The tray icon appears in the notification area by default. Turn this option off and it disappears entirely, for extra discretion.

- **On** by default.
- With the icon gone, its click actions, tooltip and status badges stop working and the corresponding settings are greyed out. **Notifications are unaffected** and keep coming through.
- [Also hide the tray icon](/en/guide/options#also-hide-the-tray-icon) (General › When hiding) only hides the icon while windows are hidden, and is unavailable while this switch is off.
- The switch takes effect immediately — no need to restart the core.

::: warning Work out how to get back in before you turn it off
With no icon there is no menu to click. You can still **run ZoneDeck again** (double-click the program or a shortcut) to open the settings window — when the core is already running, launching it again opens the settings instead. But restoring your windows is down to your **hide / show hotkey** or mouse gesture, so make sure you remember it first.
:::

## Tray icon click actions

**Single click**, **double click** and **right click** on the tray icon each get their own action:

| Action | Description |
| --- | --- |
| **Do nothing** | No action at all |
| **Hide / show current workspace** | Toggles hiding, same as pressing the hide / show hotkey once |
| **Open the tray menu** | Pops up the [tray menu](/en/guide/getting-started#the-tray-menu) |
| **Open the settings window** | Opens this settings window |

Defaults:

| Click | Default action |
| --- | --- |
| Single click | Hide / show current workspace |
| Double click | Open the settings window |
| Right click | Open the tray menu |

::: tip Binding the double click makes single clicks a beat slower
Windows cannot tell on the first click whether a second one is coming. So as soon as the double click has an action bound, a single click has to wait out the system double-click time (adjustable in the Windows mouse settings) before it runs. Set the double click back to "Do nothing" and single clicks respond immediately again.
:::

## Controllable events

| Event | Description | Default |
| --- | --- | :---: |
| **Core started** | Shown when the core begins running | On |
| **Core exited** | Shown when the core exits | On |
| **Startup setting changed** | Shows the new state when startup is toggled | On |
| **Windows hidden** | Shown each time windows are hidden | Off |
| **Windows shown** | Shown each time windows are restored | Off |
| **Workspace switched** | Shown when a hotkey or the tray menu switches the workspace, naming the one now active | Off |
| **Hidden-window records go stale** | Shown when, after an abnormal exit, some hidden-window records no longer match (the window was closed, its handle reused, or it was shown by something else) | On |

- When upgrading from an older version, "Workspace switched" inherits the "Windows shown" setting, so whether you get the notification does not change.
- Clicking **Activate** in the settings window to switch workspaces does not raise this notification.

::: info A one-time migration notice
When upgrading from a version before v3.3.1.0, the Hide / show current workspace, Hide current workspace only and Show current workspace only hotkeys and the two "When hiding" options become shared by all workspaces; upgrading from before v3.3.2.0 does the same for the mouse and corner gestures, leaving each workspace only the on/off switches. If some workspace had values that differ from the shared ones, the core shows a one-time "Settings migrated" notification on startup, and the log lists each change. It appears only once and is not controlled by the switches above.
:::

## Tray icon status

The tray icon can overlay **a colored dot badge in its bottom-right corner** that reflects the core's current state. Each of the four colors is bound to a state source; the defaults are:

| Color | Default binding |
| --- | --- |
| Red | Windows are hidden |
| Green | Auto hide is enabled |
| Yellow | Also-hide-active-window is enabled |
| Blue | Process freezing is enabled |

- Each color can be rebound to another state (besides the four above, **Running as administrator** and **Hotkey monitoring is paused** are also available), or set to "Do not show" to disable it.
- When several bound states are active at once, only one dot is shown, in **red > green > yellow > blue** priority order.

::: warning Discretion note
Badges — especially "Windows are hidden" — also reveal the core's state to onlookers. Disable the corresponding color if discretion matters more to you.
:::

## Tray icon tooltip

Hovering over the tray icon shows "ZoneDeck" by default. Turn this option off to show no text at all for extra discretion.

- **On** by default.

## Recommendations

- **Hide / show notifications are off by default**: hiding is there to protect your privacy, and a notification on every hide would only draw attention, so they are not shown. Turn them on if you want explicit feedback.
- **Start / exit / startup notifications are on by default**: these are infrequent events, and keeping them helps you confirm the core's state.

::: info Not the same as "Also hide the tray icon"
[Also hide the tray icon](/en/guide/options#also-hide-the-tray-icon) is tied to **hiding windows** and comes back when you restore; "Show the tray icon" on this page keeps the tray icon **hidden for good**.
:::
