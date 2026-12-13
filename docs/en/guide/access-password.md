---
title: Access password
description: Protect a ZoneDeck workspace or window group with an access password. Covers both verification methods, what needs verifying, forgotten passwords, and what it can't prevent.
---

# Access password

Once a workspace or window group has an access password, you have to verify it before switching to that workspace or showing that group. Hiding never needs a password. Available since 4.0.

It keeps people nearby from casually bringing up hidden windows on your computer. It is **not encryption**. Before relying on it, read [what it does and does not protect against](#what-it-does-and-does-not-protect-against).

## Setting a password

1. Open the workspace or window group you want to protect, find **Access password** on the **Overview** page, and click **Set password**.
2. Choose a method:
    - **Password**: a window opens when verification is needed, and you type the password. It is case-sensitive.
    - **Key sequence**: no window opens; you just press a series of keys in order. See [Key sequence](#key-sequence).
3. Enter it twice (or record the sequence twice) and click **Set**.

Every workspace and window group has its own independent password, and those with one carry a lock mark in the list. To change or remove a password, click **Change** or **Turn off** in the same place and verify the current one first.

::: warning
A forgotten password can't be recovered, so keep it in mind.
:::

::: tip Setting a password doesn't hide anything
Setting a password doesn't change whether the windows are showing right now. It takes effect once you hide the window group or switch to another workspace. After verification the windows stay visible until you hide them or switch away again; ZoneDeck doesn't lock them again by itself. Combine it with [idle auto-hide](/en/guide/hotkeys#auto-hide-when-idle) to put them away when you leave.
:::

## What needs verification

The rules are the same whether you use a hotkey, a mouse gesture, the tray or the settings window:

| Action | Verification |
| --- | --- |
| Switch to a workspace with a password | Every time, even if it has no windows put away |
| Show a window group with a password | Required |
| Restore windows with the hide hotkey | Required if the current workspace has a password, or if a window group to be shown along with it has one |
| Show protected windows with the window recovery tool | Required |
| Exit or restart the background service | Required while protected windows are hidden, because exiting brings back all windows |
| Change or turn off the password, or delete a protected workspace or window group | Required |
| Hide windows, or switch away from a workspace with a password | Not required |
| View or change bindings and other settings in the settings window | Not required |

If one action involves several passwords, they are verified one after another, and the windows are shown together only **after all of them have passed**. The same password has to be entered only once.

While a workspace with a password has hidden windows, those windows are not shown by other means, even if they are also bound to another workspace or window group, or are pinned windows. The password also stays in force after the background service exits abnormally and starts again.

## Verifying with a password

The window that opens only says "Protected workspace" or "Protected window group", not the name. Type the password, then press `Enter` or click **Unlock**.

- If it is wrong you see "Incorrect password. Try again." and can retry. **There is no limit on attempts and no growing delay**, so don't use a password that is too simple.
- Press `Esc` or click **Cancel** to give up. The windows stay hidden and the workspace doesn't change.
- Verification is also canceled if you hide windows, or start another switch or show action, in the meantime.

If **Cycle workspaces** lands on a workspace with a password, press the hotkey again to skip it.

## Key sequence

A key sequence shows no window or hint of any kind, so nobody can tell that ZoneDeck is waiting. Trigger the action, then press the keys in order. Once all of them are right, the windows are shown.

After you trigger the action:

- If you don't start within 5 seconds, it is canceled. There is no time limit after the first correct key.
- Any wrong key cancels it immediately. Trigger the action again and start over.
- Pressing `Esc` or opening the tray menu also cancels it.

While ZoneDeck is listening, ordinary keys are not passed to the foreground program. Combinations with `Ctrl`, `Alt` or `Win` and ZoneDeck's own hotkeys work as usual and don't count as input.

Limits when setting a sequence:

- 3 to 32 keys.
- `Esc` and `Num Lock` can't be used. Modifier keys on their own don't count, and keys can't be combined with `Ctrl`, `Alt` or `Win`.
- A single key already used as a ZoneDeck hotkey (such as `F12`) can't be used.
- Numpad digits depend on `Num Lock`, which has to be in the same state as when you recorded the sequence.

::: info
Key sequences rely on a low-level keyboard hook. If security software blocks the hook, verification isn't possible: ZoneDeck notifies you with "Cannot verify the access password" and the windows stay hidden. In that case add ZoneDeck to your security software's trusted list, or use the password method instead.
:::

## Forgotten password

A forgotten password can't be recovered. ZoneDeck has no way to reset it, and the developer can't help either: the configuration stores only a salted hash, not the password itself.

- The protected windows stay put away, and changing or turning off the password, or deleting the workspace or window group, also requires the original password.
- Other workspaces and window groups keep working as usual.
- An access password never touches files or data inside your programs. Forgetting it won't damage or lose any of them.

Try it out on one workspace or window group first, and use it for windows you work with only once you are sure you remember it.

## What it does and does not protect against

**It does protect against** someone who briefly uses your computer bringing up protected windows by pressing a hotkey, clicking the tray menu or opening the settings window.

**It does not protect against**:

- **People who know computers and can use your Windows account.** The password applies only to showing windows through ZoneDeck and doesn't restrict anything else on the system.
- **People looking at your settings.** The settings window isn't protected by the password. The names of workspaces and window groups, and the bound programs and window titles, are visible.
- **Programs that show their own windows again.** This doesn't go through ZoneDeck, so no verification is asked for.
- **Reading files directly.** Files and chat history in protected programs are not encrypted.

Lock Windows (`Win + L`) when you leave your desk. For files that must stay confidential, use your system account password and disk encryption.
