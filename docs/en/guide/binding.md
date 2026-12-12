---
title: Binding windows & processes
---

# Binding windows & processes

"Binding" determines **which windows are hidden** when you press the hotkey. Each workspace has its own bindings, and the hide hotkey hides the windows bound to the active workspace. By binding several targets you can hide every private window in one go, leaving nothing behind when you switch context.

Open a workspace from the **Workspaces** page in the settings window's navigation pane and go to its **Bindings** page (the header reads "Workspaces › {workspace name} › Bindings"). You are editing that workspace's bindings, whether or not it is active. The page has two columns:

- **Left (Open windows)**: windows that are open and not bound yet, grouped by program.
- **Right (Bound)**: the programs and windows you have bound, plus rules matched by name.

A window appears in only one column: binding it moves it to the right, and deleting the binding moves it back to the left.

![ZoneDeck window binding page](/static/screenshot-1.png)

## Hidden windows vs. hidden processes

ZoneDeck offers two levels of granularity:

| Type | Granularity | Description |
| --- | --- | --- |
| **Hidden windows** | Fine | Targets a **single window** (matched by window title plus handle, with smart re-acquisition) |
| **Hidden processes** | Coarse | Hides **every window** of a program (matched by executable) |

::: tip Which to choose

- To hide one particular chat window → use **hidden windows**.
- To hide every window of a program (a game, a messaging app) → use **hidden processes**; windows opened later are hidden too.
  :::

## Adding a binding

1. **Tick** what you want to hide under "Open windows" on the left:
    - Tick a **window** → binds that window only (hidden windows).
    - Tick a **program** → binds the whole program, including windows opened later (hidden processes).
2. Click **Add**, which appears at the bottom of the list. Everything you ticked moves to the right.

To add a single item, skip the ticking: point at its row and click the **+** at the end.

If a window you just opened is missing from the left-hand list, click the **refresh** button above the list.

You can also click **Capture** on the right and then click a window on screen to bind it (left-click to select, Esc or right-click to cancel).

## Switching to the whole program

When only some windows of a program are bound, point at the program's row on the right and click **Bind whole program**.

To change several at once, tick them on the right, then choose **Manage** › **Bind whole program** in the title bar. The matching options (same program in other folders, untitled windows, background windows) can be changed together here too; they apply only to whole programs and rules matched by name.

To build or top up the bindings from the windows that are open right now, see [Creating workspaces and adding windows](/en/guide/workspaces#creating-workspaces-and-adding-windows).

## Filtering and searching open windows

The open-windows list has filters to help you find a target among many:

- **Search box**: filter by title keyword.
- **Background processes**: whether to show windows that are currently invisible or in the background.
- **Untitled windows**: whether to show windows without a title.

## Removing a binding

Tick the bindings you no longer need on the right and click **Delete**. They return to the left-hand list and will no longer be hidden.

## Advanced: regular-expression matching

Besides exact targeting, ZoneDeck can match window titles and process paths in bulk with **regular expressions** — useful when a title changes over time, or when you want to match a whole class of programs.

Click the **Regex** button above the hidden-windows / hidden-processes list to create a regex rule, seeded from the current selection so it is easy to adapt.

::: warning
Regex matching is an advanced mode. Make sure you are comfortable with regex syntax; otherwise a rule may match nothing, or far too much.

If you are not familiar with regex, stick to the default exact matching.
:::

### Too-broad warning

When saving, ZoneDeck tries every pattern against **200 random strings**. Matching more than half of them (100) means the pattern catches almost anything — `.*` is the classic case, and it would hide every window on your desktop.

A warning appears and the input turns red:

- **Save anyway**: the pattern is what you intended. The warning stops and the red marker clears.
- **Got it**: dismisses the warning but keeps the red marker so you can come back and fix it.

Neither choice **affects saving**; the warning is only a heads-up.

### Window regex rules

The regex applies to the **window title**. Additional options:

- **Match untitled windows**: whether to include untitled windows (off by default; untitled windows are usually invisible).
- **Match background windows**: whether to include background / invisible windows (off by default).

For example, the title regex `^Notepad.*` matches every window whose title starts with "Notepad".

By default, the **Regex** button adds a *contains* rule:

```regex
.*keyword.*
```

This matches every window whose title contains "keyword". Adapt the expression for more complex matching.

### Process regex rules

By default the regex applies to the **full path of the executable**. Additional options:

- **File name**: match on the `xxx.exe` file name only, ignoring the folder it lives in.
- **Match untitled windows**: whether to include untitled windows (off by default; untitled windows are usually invisible).
- **Match background windows**: whether to include background / invisible windows (off by default).

For example, the process regex `.*\\WeChat\.exe$` matches the WeChat main program in any folder.

::: warning Writing regexes
Special characters such as the backslash `\` and the dot `.` must be escaped correctly. The Windows path separator is a backslash, normally written `\\` in a regex. If a rule has no effect, check the expression first.
:::
By default, the **Regex** button adds a *contains* rule on the path:

```regex
.*program\.exe.*
```

## See also

[Regular expressions – MDN](https://developer.mozilla.org/en-US/docs/Web/JavaScript/Guide/Regular_expressions)
