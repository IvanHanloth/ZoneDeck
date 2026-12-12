---
title: Hotkeys, mouse & idle
---

# Hotkeys, mouse & idle

ZoneDeck offers several ways to trigger hiding and restoring: keyboard hotkeys, mouse button clicks, fast movement into a screen corner, and auto-hide on idle. They live in two places in the settings window:

- **Hotkeys** (in the navigation pane): every keyboard hotkey, applying to all workspaces.
- **Mouse & idle**: mouse buttons, screen corners and auto-hide on idle. How the gestures work is set once in **Global settings › Mouse & idle**; each workspace only decides whether those two channels are on; see [Workspaces](/en/guide/workspaces).

![ZoneDeck Hotkeys page](/static/screenshot-2.png)

::: tip Listening pauses automatically while editing
While the pointer is over the Hotkeys page or the Mouse & idle settings, or while a hotkey is being recorded, the core **temporarily stops listening** to hotkeys and the mouse, so you do not trigger hiding while recording or adjusting settings. It resumes when you leave the area or the window loses focus. The status bar at the bottom right of the window shows whether it is listening.
:::

## Keyboard hotkeys

All keyboard hotkeys are on the **Hotkeys** page in the navigation pane, in three groups. They are all global, so switching workspaces does not change them:

| Group | Function | Default | What it does |
| --- | --- | --- | --- |
| Hide & show | **Hide / show current workspace** | `Ctrl + Q` | Restores when hidden, hides otherwise |
| Hide & show | **Hide current workspace only** | Not set | Hides, never restores |
| Hide & show | **Show current workspace only** | Not set | Restores, never hides |
| Hide & show | **Hide foreground window** | Not set | Hides just the currently active window |
| Workspaces | **Cycle workspaces** | Not set | Switches to the next workspace in turn |
| Workspaces | **Add open windows** | Not set | Adds the visible windows to the active workspace (skipping whitelisted and already bound ones) |
| Workspaces | **New workspace from open windows** | Not set | Creates a workspace from the open windows and switches to it |
| Application | **Close the core** | `Win + Esc` | Quits the core (restoring every window first) |

Each workspace also has a direct hotkey that switches straight to it; it is set in the workspace itself — see [Workspaces](/en/guide/workspaces).

Click the edit button (the pencil) beside a hotkey and press the combination you want in the dialog that opens: every key you hold shows up as you press it, the display settles on the captured combination once you let go, and **Save** applies it. ZoneDeck captures the keyboard exclusively while recording, so the keys do not reach other programs; press `Esc` or click **Cancel** to discard the change.

To unset a hotkey, click **Clear** in the dialog and then save. Once unset it reads "Not set", the core no longer registers it, and that function cannot be triggered from the keyboard. Each hotkey is independent and can be unset separately.

If the captured combination is already used by another ZoneDeck hotkey (direct hotkeys included), the dialog says "Already used by “{name}”" and will not save it.

### One-way hotkeys and hiding the foreground window

The last three hotkeys of the Hide & show group are not set by default; record them when you need them:

- **Hide current workspace only**: hides according to your rules, and never restores. Useful for splitting hide and restore across two keys so a stray press can't reveal what you just hid.
- **Show current workspace only**: restores hidden windows, and never hides.
- **Hide foreground window**: ignores your [window / process rules](/en/guide/binding) and hides just the currently active window. Press it repeatedly to hide one more window each time.

Hiding is **cumulative**: no matter how a window was hidden, it goes into the same list and comes back with everything else. So windows hidden by these three hotkeys can only be brought back by **Show current workspace only**, **Hide / show current workspace** (which restores in that state), or another restore method such as the tray menu or a mouse gesture.

::: tip
**Hide foreground window** targets the visible top-level window that currently has focus, floating widgets and other tool windows included. When focus sits on an owned window (a dialog or a drop-down panel) the press does nothing and says so in the log; the desktop and the taskbar belong to File Explorer, which the preset [whitelist](/en/guide/whitelist) entry keeps out of hiding.
:::

### The keyboard hook and keeping keys from other apps

Expand any hotkey and you'll find two independent switches, both off by default and unavailable while the hotkey is not set:

- **Low-level keyboard hook**: trigger this hotkey through a low-level keyboard hook (`WH_KEYBOARD_LL`) instead of registering it with the system. It is therefore immune to combinations another program has already taken, and it is what makes the richer combinations below possible.
- **Don't pass through**: neither the press nor the release of the triggering combination reaches the foreground app, so games or chat input boxes won't receive the keys. Only the hook can do this, so the switch above has to be on first.

The switches are independent per hotkey. Older versions had a single "don't pass through" switch that meant both things at once; upgrading turns it into both switches enabled, so behaviour is unchanged.

::: info About hotkey registration
By default ZoneDeck registers hotkeys through the system's `RegisterHotKey`. If a combination is already taken by another program, registration fails and the hotkey does not work for that run. The recorder flags a taken combination on the spot; for a hotkey that is already saved, the core raises a notification instead (once per combination, until the clash goes away). Either way the fix is the same: quit the program holding it, pick a different combination, or turn on the low-level keyboard hook for that hotkey to bypass the clash.

If a hand-edited configuration gives two ZoneDeck hotkeys the same combination, the core registers only one of them and shows a notification naming the hotkey it clashes with.

If installing the hook fails, combinations that `RegisterHotKey` can express fall back to normal registration: they still work, but the keys can no longer be withheld from other apps. Modifier-only and multi-key combinations have no fallback and do not take effect for that run; the log records it. A few programs that read Raw Input directly bypass keyboard hooks and may still observe the keys.
:::

### Richer combinations

`RegisterHotKey` only accepts "modifiers plus one main key". With the **low-level keyboard hook** on, you can also record:

- **Several main keys at once**: `Q + W`, for instance — up to four main keys, all of which must be held down to fire. With "don't pass through" on, every main key of the combination is swallowed while the modifiers match, even if the combination is never completed.
- **Modifiers only**: `Ctrl + Shift`, for instance. So that it doesn't get in the way of ordinary shortcuts like `Ctrl+Shift+S`, it fires only once **every modifier has been released and no other key was pressed in between**. The modifiers have long since reached the foreground app by then, so "don't pass through" does not apply to these combinations and is greyed out.

When you record either kind, saving turns on the **low-level keyboard hook** for that hotkey automatically — it is the only way to carry them.

The numeric keypad, the punctuation keys (semicolon, equals, comma, minus, period, slash, backquote, brackets, backslash, quote) and the volume and playback keys work in both modes, with no need for the hook. What a punctuation key types depends on the keyboard layout, so the config file stores the **key position** (`OEM_1`, `OEM_PLUS` and so on) while the interface shows the character it produces on your keyboard.

### Telling left and right modifiers apart

Turn on **Tell left and right modifier keys apart** under **General › Keys** and recording notes which side you pressed, shown as "Left Ctrl" or "Right Shift". Only that side triggers the combination, so "Left Ctrl + Q" and "Right Ctrl + Q" can go to two different workspaces. The modifiers of mouse buttons work the same way.

- Combinations recorded earlier, such as `Ctrl + Q`, still work with either side until you record them again. `Ctrl + Q` and "Left Ctrl + Q" would fire on the same key press, so they count as duplicates.
- Hotkeys that name a side run through the [low-level keyboard hook](#the-keyboard-hook-and-keeping-keys-from-other-apps), which is turned on when you save. If the hook cannot be installed, they are registered without the distinction.
- Turn the setting off and the recorded sides stop mattering: "Left Ctrl + Q" acts as `Ctrl + Q`. Turn it back on to restore them.

::: info Keyboards with AltGr
On some European layouts, Windows treats the right `Alt` (AltGr) as "Left Ctrl + Right Alt", and recording shows it that way.
:::

## Mouse & idle

Mouse buttons, screen corners and auto-hide on idle are on the Mouse & idle page.

**There is only one gesture definition, set in Global settings › Mouse & idle**: which mouse buttons, how many clicks, which corners — the same for every workspace, so a gesture never stops working after you switch. Each workspace only decides **whether** those two channels are on, which together with auto-hide makes three switches:

- **Hide with mouse buttons**: off means this workspace ignores mouse buttons — handy for a gaming workspace.
- **Hide by moving to a screen corner**: off means this workspace ignores the corners — handy while presenting, when the pointer often rests in a corner.
- **Enable auto-hide** (with its idle time).

Changing any of the three on a workspace's Mouse & idle page makes it one of that workspace's Custom items: the row shows a "Custom" badge and can be reset to global at any time. The same three items in **Global settings › Mouse & idle** are the defaults for every workspace.

### Hiding with mouse buttons

Besides the keyboard, mouse buttons can trigger hiding. Five buttons are supported: **left, middle, right, side 1 (forward), side 2 (back)**. Pick them in **Global settings › Mouse & idle** by expanding "Hide with mouse buttons".

**Hide on middle button double click** is enabled by default, together with "restore with the same button".

Each enabled button is configured independently:

- **Click count**: trigger on a single, double or triple click.
- **Modifier keys**: optionally require `Ctrl` / `Shift` / `Alt` / `Win` to be held — for example, "double-click the middle button while holding Ctrl". Leave empty to require no modifier. Click **Record**, hold the combination you want and let go to commit it; as with hotkey recording, ZoneDeck captures the keyboard exclusively meanwhile, so recording `Win` does not open the Start menu.

Two options apply to all five buttons:

- **Restore with the same button**: press the same button again to restore the hidden windows.
- **Multi-click interval**: clicks count as a multi-click only when the gap between them is within this interval (milliseconds). Default **350 ms**.

::: warning
When assigning the **left or right button**, always combine it with a multi-click or a modifier key; otherwise it interferes with normal clicking.
:::

### Hiding by moving to a screen corner

![ZoneDeck Mouse & idle page](/static/screenshot-3.png)

Once enabled, moving the pointer **into a corner of the screen** triggers hiding / restoring. Expand "Hide by moving to a screen corner" in **Global settings › Mouse & idle** to enable each of the four corners (top-left, top-right, bottom-left, bottom-right) separately.

Related options:

- **Only trigger on fast movement** (on by default): only a **fast** flick into the corner triggers it, so normal work does not set it off. When off, simply reaching the corner triggers it.
- **Restore from a corner**: allows moving the pointer to a corner to **restore** hidden windows (by default corners only hide).

::: info
Corner hiding relies on a low-level mouse hook (`WH_MOUSE_LL`), installed only when you enable mouse buttons or corners. When the active workspace has both channels off, the core does not install the hook either.
:::

### Auto-hide when idle

With **Enable auto-hide** on, ZoneDeck hides the bound windows automatically once the keyboard and mouse have been **idle** for the configured time.

- **Idle time**: the period without input (in minutes, 1–120) that triggers it. Default **5 minutes**.
- **Quick toggle from the tray menu**: right-click the tray icon and click **Auto Hide (workspace name)** to turn auto-hide on or off for the active workspace without opening the settings window. A check mark means it is on, and the change stays in sync with the settings window. The toggle only changes the active workspace: a value that differs from Global settings becomes its Custom item, and one that matches follows Global settings again. The tray icon can also show this state as a badge — see [Tray icon status](/en/guide/notifications#tray-icon-status).

## Summary

| Trigger | Best for |
| --- | --- |
| Keyboard hotkey | The most general and fastest option |
| Mouse clicks / side buttons | Handier when your hand is already on the mouse |
| Screen corners | Nothing to memorise — just flick |
| Auto-hide on idle | A fallback when you step away and forget to hide |

Once the triggers are set up, you may want to adjust what else happens when hiding (muting, pausing, freezing). See [Hiding options](/en/guide/hiding) and [Process freezing](/en/guide/freeze).
