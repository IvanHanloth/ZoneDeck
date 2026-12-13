---
title: Whitelist
description: Use the ZoneDeck whitelist to make programs skip hiding, freezing or muting. Covers adding entries, how programs are matched, and the default protection for File Explorer and ZoneDeck.
---

# Whitelist

The **Whitelist** makes chosen programs skip certain steps when windows are hidden. It applies to all workspaces and window groups and takes priority over [bindings](/en/guide/binding): a whitelisted program is skipped even if it is bound, so there is no need to delete the binding.

![ZoneDeck Whitelist page: open windows on the left, whitelist entries on the right](/static/v4/en/whitelist.png)

Open **Whitelist** from the left navigation. **Open windows** on the left lists programs that aren't on the whitelist yet, and **Whitelist** on the right shows the existing entries.

## Adding entries

1. Tick programs in the left column and click **Add** at the bottom of the list. To add just one, point at its row and click the **＋** at the end.
2. At the end of the program's row in the right column, turn on the columns you need under **Skip**: **Hide**, **Freeze** or **Mute**.

::: warning New entries have nothing ticked
An entry without any of the three ticked has no effect.
:::

The whitelist works per program. You can't exempt a single window. To remove an entry, select it in the right column and click the delete button above the list.

## The three switches

| Skip | Effect |
| --- | --- |
| **Hide** | This program's windows are not hidden and always stay on the desktop. They are also skipped when you add open windows, create a workspace from them or replace bindings with them |
| **Freeze** | This program's processes are not [frozen](/en/guide/freeze), and [efficiency mode](/en/guide/freeze#efficiency-mode) isn't applied to them either |
| **Mute** | This program is not muted |

The three are independent. A program with only **Hide** ticked is not frozen or muted while its window is open on the desktop. But if its binding includes background windows and it has minimized itself to the tray, it may still be frozen or muted. To avoid that, tick the other two columns as well.

## How programs are matched

Each entry can identify a program in one of two ways, ignoring case:

- **File name** (default): looks only at `xxx.exe`, whatever folder it is in.
- **Path**: matches only the program at that location. Programs with the same name in other folders are not affected.

To match several programs at once, click **Regex** to add a regular expression entry, which can also apply to the file name or the path. If the expression is too broad, ZoneDeck shows "This regex may be too broad" so you can check it.

::: tip Helper processes need their own entry
When the [scope](/en/guide/freeze#scope) includes child processes, ZoneDeck checks each process against the whitelist. If a program's child process is a different exe, add that one too.
:::

## Default entry for File Explorer

A fresh installation comes with an entry for `explorer.exe` with **Hide** and **Freeze** ticked.

File Explorer is the desktop and taskbar itself: hiding it makes your desktop icons disappear, and freezing it makes the taskbar hang. It is an ordinary entry that you can change or delete, but we recommend keeping it.

## Built-in entry

At the top of the list is a locked entry, **ZoneDeck background service**, which always skips freezing and can't be changed or deleted. If the background service were frozen, hotkeys would stop working and hidden windows couldn't be restored.

## See also

- [Binding windows & programs](/en/guide/binding)
- [Hiding options](/en/guide/hiding)
- [Process freezing & power saving](/en/guide/freeze)
