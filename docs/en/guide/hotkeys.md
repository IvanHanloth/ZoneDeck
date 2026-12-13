---
title: Hotkeys, mouse & idle
description: Set up ZoneDeck keyboard hotkeys, mouse buttons, screen corners and idle auto-hide. Find out what to do when a hotkey is taken and which gestures can differ per workspace or group.
---

# Hotkeys, mouse & idle

Besides keyboard hotkeys, you can hide windows with a mouse button, by flicking the pointer into a screen corner, or automatically after being away for a while. They are set in different places:

| Trigger | Where to set it |
| --- | --- |
| Hotkeys that work everywhere | Left navigation › **Hotkeys** |
| The hotkey that switches to a workspace, or shows / hides a window group | The **Overview** page of that workspace or window group |
| Mouse buttons, screen corners, idle auto-hide | **Global settings › Mouse & idle**, and the **Mouse & idle** page of each workspace and window group |

## Keyboard hotkeys

![ZoneDeck Hotkeys page with three sections: Hide & show, Workspaces and Application](/static/v4/en/hotkeys.png)

The **Hotkeys** page has three sections. Switching workspaces doesn't change them:

| Section | Action | Default | Details |
| --- | --- | --- | --- |
| Hide & show | **Hide / show current workspace** | `Ctrl + Q` | Hides when showing, restores when hidden |
| Hide & show | **Hide current workspace only** | Not set | Only hides, never restores |
| Hide & show | **Show current workspace only** | Not set | Only restores, never hides |
| Hide & show | **Hide foreground window** | Not set | Ignores the bindings and hides just the window you are using |
| Workspaces | **Cycle workspaces** | Not set | Switches to the next workspace in list order |
| Workspaces | **Add open windows** | Not set | Adds visible windows to the current workspace, skipping whitelisted and already bound ones |
| Workspaces | **New workspace from open windows** | Not set | Creates a workspace from the visible windows and switches to it |
| Application | **Stop background service** | `Win + Esc` | Exits ZoneDeck, restoring hidden windows first |

- The first three also include window groups that have [Hide with the hide hotkey and auto-hide](/en/guide/window-groups#following-the-hide-hotkey) turned on.
- **Hide foreground window** can be pressed repeatedly to hide one more window each time. Windows hidden this way are recorded with the other hidden windows and come back together with them.
- If the workspace or window group to be restored has an [access password](/en/guide/access-password), you verify it before anything is shown.

### Direct hotkeys and toggle hotkeys

Each workspace can have a **Direct hotkey** that switches to it. Each window group can have a **Toggle hotkey** that hides it on one press and shows it on the next. Both are optional and can be set on creation or on the respective **Overview** page. See [Switching workspaces](/en/guide/workspaces#switching-workspaces) and [Window groups](/en/guide/window-groups).

### Hotkey list

If you have too many hotkeys to remember, click **Hotkey list** in the top-right corner of the **Hotkeys** page. It lists every hotkey you have set and what it does, including the direct hotkeys of workspaces and the toggle hotkeys of window groups. Hotkeys that aren't set are left out.

### Recording a hotkey

1. Click the pencil button to the right of a hotkey (**Change shortcut**).
2. Press the combination you want. It is recorded when you release the keys. If you aren't happy with it, just press another.
3. Click **Save**.

Click **Clear** and save to put the hotkey back to "Not set". Press `Esc` or click **Cancel** to discard the change.

While recording, ZoneDeck has exclusive use of the keyboard and key presses don't reach other programs. You may see these messages:

| Message | What to do |
| --- | --- |
| Already used by “name” | Same as another ZoneDeck hotkey, so it can't be saved. Choose a different combination |
| Another program has taken this combination | Choose a different combination, or save it and turn on the [low-level keyboard hook](#low-level-keyboard-hook-and-pass-through) for it |
| The low-level keyboard hook will be turned on for this hotkey automatically | Nothing to worry about. This kind of combination can only be triggered through the hook |
| That key cannot be used in a shortcut | Use another key |
| The keyboard could not be captured exclusively | Usually caused by anti-keylogger protection in security software. Adding ZoneDeck to its trusted list fixes it |

::: tip Hotkeys pause while recording
While you record a hotkey, or while the pointer is over the mouse button picker, ZoneDeck stops responding to hotkeys and gestures to avoid triggering by accident. The [status bar](/en/guide/getting-started#status-bar) shows "Hotkeys paused" during this time, and everything resumes automatically afterwards.
:::

### Low-level keyboard hook and pass-through

Expand any row on the **Hotkeys** page to see two switches, both off by default:

- **Low-level keyboard hook**: ZoneDeck listens to the keyboard itself instead of registering the hotkey with Windows. Turn it on to get around a combination being taken by another program.
- **Don't pass through**: the key press that triggers the hotkey isn't passed to the foreground program, so games and text fields don't receive it by mistake. Requires the low-level keyboard hook.

Direct hotkeys and toggle hotkeys don't have these two switches. The hook is used automatically when a combination needs it, and key presses are still passed to the foreground program.

The low-level keyboard hook also allows combinations that can't be registered with Windows. When you record one of them, saving turns the switch on automatically:

- **Several main keys**, such as `Q + W`: up to four, triggered only when all are held down. With **Don't pass through** also on, pressing one of the main keys alone is blocked too. Add a modifier key, otherwise you can't type those letters.
- **Modifier keys only**, such as `Ctrl + Shift`: triggered when all of them are released and no other key was pressed in between, so shortcuts like `Ctrl + Shift + S` are not affected. **Don't pass through** has no effect on these.

::: details When a hotkey doesn't work
- **Taken by another program**: when a saved hotkey can't be registered, ZoneDeck shows a notification naming it. Each conflict is reported only once.
- **The keyboard hook can't be installed**: ordinary combinations fall back to registration with Windows and still work, but **Don't pass through** has no effect. Combinations of several main keys or of modifier keys only are unavailable for this run. The log records it.
- **Don't pass through doesn't stop some programs**: a few programs read raw input directly, bypassing keyboard hooks, and still see the key press.
:::

### Telling left and right modifiers apart

By default, the left and right `Ctrl`, `Alt`, `Shift` and `Win` keys are treated the same. Turn on **Tell left and right modifier keys apart** under **General › Keys**, and recording notes which side you pressed, shown as "Left Ctrl" or "Right Shift". Only that side then triggers the hotkey. The same applies to modifier keys for mouse buttons.

- Combinations recorded before you turned it on still work with either side until you record them again. `Ctrl + Q` and "Left Ctrl + Q" would both match the same key press, so they count as duplicates.
- Hotkeys that tell left from right need the low-level keyboard hook, which is turned on automatically when you save.
- When you turn it off, "Left Ctrl + Q" is the same as `Ctrl + Q`. Turning it on again restores the distinction.

::: info Keyboards with AltGr
On some European keyboards, Windows treats the right `Alt` key (AltGr) as "Left Ctrl + Right Alt", and recording shows it that way.
:::

## Mouse & idle

![ZoneDeck Mouse & idle page, where you choose mouse buttons and screen corners](/static/v4/en/mouse-idle.png)

Since 4.0, every workspace and window group can have its own gestures:

| | Can be set separately | Set in Global settings only |
| --- | --- | --- |
| **Mouse buttons** | Which buttons, click count, modifier keys | **Restore with the same button**, **Multi-click interval** |
| **Screen corners** | Which corners | **Only trigger on fast movement**, **Restore from a corner** |
| **Idle auto-hide** | Whether it is on, idle time | None |

- **Workspaces** follow the global settings by default; changing something makes it a custom setting of that workspace. See [Global settings and custom settings](/en/guide/workspaces#global-settings-and-custom-settings). The five mouse buttons count as one setting: change one, and all five become custom.
- **Window groups** never follow the global settings for gestures. All are off by default; turn them on as needed on the group's own **Mouse & idle** page. Gestures set there show or hide only that window group.

A workspace gesture does the same as **Hide / show current workspace**, and only those of the current workspace are active. Window group gestures are always active. If the same gesture is set for the current workspace and for several window groups, they are all triggered together and each toggles its own windows.

### Hiding with mouse buttons

Five buttons are supported: **Left button**, **Middle button (wheel)**, **Right button**, **Side button 1 (back)** and **Side button 2 (forward)**. On a fresh installation, **double-clicking the middle button** hides, and double-clicking it again restores.

Click a button in the picture or in the list on the right to turn it on, then set:

- **Click count**: single, double or triple click.
- **Modifier keys**: click **Record**, hold down the `Ctrl` / `Shift` / `Alt` / `Win` keys you want, and release them. From then on, exactly those keys must be held while clicking. "None" means no restriction.

Global settings has two more options that apply to all workspaces and window groups:

- **Restore with the same button** (on by default): click the same button again to restore the windows. When off, mouse buttons only hide.
- **Multi-click interval** (350 ms by default, 150–1000): clicks count as a multi-click only if the gap between them is no longer than this.

::: warning Use multi-clicks or modifier keys with the left and right buttons
ZoneDeck doesn't block clicks, so mouse buttons keep doing what they normally do. If the left or right button is set to a single click, every click triggers hiding.
:::

If the same button is set for both single and double clicks, a single click triggers only after the multi-click interval has passed without another click, so it is slightly slower.

### Hiding by moving to a screen corner

Move the pointer to a corner of the screen to hide. The main switch is on by default, but no corner is selected; click one or more of the four corners in the picture to enable them. With several monitors, the four corners of every monitor work.

Global settings has two more options that apply to all workspaces and window groups:

- **Only trigger on fast movement** (on by default): only flicking the pointer into the corner triggers it; moving there slowly doesn't.
- **Restore from a corner** (off by default): move to the corner again to restore the windows. When off, restore them with a hotkey, the tray menu or another method.

### Auto-hide when idle

With **Enable auto-hide** on, windows are hidden after neither keyboard nor mouse has been used for the **Idle time**, which is handy when you step away from your desk. It is off by default. The idle time is 5 minutes by default and can be 1–120 minutes.

- Only the keyboard and mouse count. Watching a video or listening in a meeting without touching them is idle time too.
- A workspace hides the same windows as with the hide hotkey. A window group hides only itself.
- When you return, restore with a hotkey, the mouse or the tray menu. Moving the mouse or pressing a key doesn't restore anything by itself.

To quickly turn auto-hide on or off for the current workspace, right-click the tray icon and click **Auto Hide (workspace name)**. A check mark means it is on. Changing it this way makes it a custom setting of that workspace.

## See also

- Muting, pausing playback and more when hiding: [Hiding options](/en/guide/hiding)
- Stopping hidden programs or saving power: [Process freezing & power saving](/en/guide/freeze)
