---
title: Binding windows & programs
description: Choose the windows ZoneDeck manages. Bind single windows or whole programs, pick a window on screen, change matching options in bulk, and match names with regular expressions.
---

# Binding windows & programs

**Bindings** decide which windows a workspace or window group manages. Every workspace and every window group has its own bindings, and the same program can be bound in several places.

Open a workspace or window group and go to its **Bindings** page. It has two columns:

- **Open windows** on the left: windows that are open now and not yet bound here, grouped by program.
- **Bound** on the right: programs and windows already bound, with name-matching rules at the end.

Items move from left to right when you bind them, and back when you delete them. Changes are saved automatically.

![Bindings page: open windows on the left, bound programs and windows on the right](/static/v4/en/binding.png)

## Single window or whole program

| What you bind | Covers | Best for |
| --- | --- | --- |
| **Single window** | Only this one window | Managing just some of a program's windows |
| **Whole program** | All windows of the program, including ones opened later | Most cases, especially programs whose titles change often, such as chat apps and browsers |

When a single window is closed and reopened, ZoneDeck finds it again if both its program and its title are the same as before. If the title has changed, the window is not recognized; bind the whole program or match by name instead.

## Adding a binding

1. Tick items in the left column:
    - tick the **program** row to bind the whole program;
    - tick **windows** below it to bind only those.
2. Click **Add** at the bottom of the list.

To add just one item, point at its row and click the **＋** at the end.

You can also click **Capture** in the right column and then click a window on screen: left-click to pick it, `Esc` or right-click to cancel. This binds a single window.

::: tip Can't find a window on the left?
- Click **Refresh window list**, or use **Search** to look it up by title or program name.
- Tick **Background processes** or **Untitled windows** under **More options** to list windows that aren't normally shown.
- Windows that are already bound are in the right column. ZoneDeck's own settings window is never listed; whether it is hidden with the hide hotkey is decided by [Also hide the settings window](/en/guide/options#also-hide-the-settings-window).
:::

Some programs have anti-cheat protection that keeps ZoneDeck from identifying them. Their program row can't be ticked; tick their windows instead.

## Viewing and changing bindings

Each row in the right column shows its current state:

| Shown | Meaning |
| --- | --- |
| **Whole program** | All windows of this program are bound |
| **M of N windows** | The program has N windows open, and only M of them are bound |
| **Not running** | The binding is still valid and takes effect when the program opens |
| **Included** | A window bound individually whose program is also bound as a whole |
| **Reopened · still matched** | The window was reopened and has been found again by its title |
| **Not found / closed** | The window isn't open, or its title changed when it was reopened |
| The name of a workspace or window group at the end of the row | The item is bound there too. If that window group is hidden, the window won't show for now |

### Switching to the whole program

If only some of a program's windows are bound, point at that program's row in the right column and click **Bind whole program**. To change several at once, select them, then click **Manage** › **Bind whole program** in the column header.

### Matching options

A whole-program row has a **Matching options** button at the end. You rarely need to change these:

| Option | Default | Details |
| --- | --- | --- |
| **Also match the same program in other folders** | On | Looks at the file name only, so the program is still recognized after being installed elsewhere. When off, only this exact full path matches |
| **Match untitled windows** | Off | Untitled windows are usually internal to the program and not visible |
| **Match background windows** | Off | Background windows are not visible at the moment |

Select several items to change them together under **Manage** in the column header.

### Deleting bindings

Select the bindings you no longer need in the right column and click **Delete**.

## Matching by name

If a title keeps changing, or you want one rule for a whole class of windows, use a **regular expression** to match window titles or program names. If you aren't familiar with regular expressions, binding the whole program is usually enough.

1. Optional: tick a similar window in the left column first. The new rule starts out with its title or program name.
2. Click **Match by name** in the header of the right column and choose one:
    - **Match window title…** matches window titles.
    - **Match program name…** matches the full path of the program. Change **Path** to **File name** on the row to look only at `xxx.exe`.
3. Edit the regular expression in the new rule.

The match scope is set at the end of the rule's row. The default is **Visible windows only**; you can add untitled and background windows.

Common patterns:

| Goal | Regular expression |
| --- | --- |
| Title contains "Weekly report" | `.*Weekly report.*` |
| Title starts with "Inbox" | `^Inbox.*` |
| Title contains chrome, ignoring case | `(?i)chrome` |
| Discord.exe in any folder (by path) | `.*\\Discord\.exe$` |

Things to note:

- Write a backslash as `\\` and a dot as `\.`. A separator in a path therefore takes two backslashes.
- Matching is case-sensitive by default. Put `(?i)` at the start to ignore case.
- Lookaround (such as `(?=…)`) and backreferences (such as `\1`) are not supported. An invalid expression matches nothing.

Apart from the points above, you can refer to the [MDN guide to regular expressions](https://developer.mozilla.org/en-US/docs/Web/JavaScript/Guide/Regular_expressions) for the syntax.

### When a regex may be too broad

An expression like `.*` matches almost every window and would hide unrelated ones too. ZoneDeck tests each expression against 200 random samples. If more than half match, it shows "This regex may be too broad" and marks the field red:

- **Don't warn again**: you've checked the expression; removes the red marker.
- **Fix later**: closes the message and keeps the red marker so you can come back to it.

Your change is saved either way. No warning doesn't mean the expression is right, so press the hotkey once to check the result.
