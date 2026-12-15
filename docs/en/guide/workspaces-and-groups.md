---
title: Workspace or window group?
description: ZoneDeck workspaces and window groups compared. Learn which one suits which situation, how to combine them, and what happens to each kind of window when you switch or hide.
---

# Workspace or window group?

ZoneDeck has two ways of managing windows, side by side since 4.0:

- **Workspaces** swap everything at once. There is only ever one **current workspace**. When you switch to another, the windows of the old one are put away and those of the new one are shown.
- **Window groups** are switched individually. Each group is shown or hidden on its own, without affecting the others and regardless of which workspace you are in.

## Which one to use

| What you want to do | Use |
| --- | --- |
| Use one set of windows at work and another after hours, and swap them as a whole | Workspaces, one per situation |
| Bring up or put away your chat apps at any time, whatever you are doing | A window group |
| Hide everything you don't want seen with one key, and bring it back with another press | Either. If this is all you need, binding the windows to the default workspace is enough |
| Control several sets of windows separately, possibly showing more than one at a time | Window groups, one per set |
| Keep a window in view whichever workspace you switch to | A [pinned window](/en/guide/workspaces#pinned-windows) |

How they differ:

| | Workspace | Window group |
| --- | --- | --- |
| Number | At least one | Can be none |
| In effect at the same time | Only the one current workspace | Each group is shown or hidden on its own |
| Its own hotkey | **Direct hotkey**: switches to it | **Toggle hotkey**: press to hide, press again to show |
| Hide hotkey (`Ctrl + Q` by default) | Acts on the current workspace | Hides the group too, but only with **Hide with the hide hotkey and auto-hide** turned on |
| Newly opened windows | Can be added to the current workspace automatically | Never added automatically |
| Hiding by mouse, screen corner and idle time | Follows the global settings, and can be customized | Set separately for each group, never follows the global settings, all off by default |
| Access password | Verified when you switch to it | Verified when you show it |

## Using both together

You can use both at once, and the same window can be bound to a workspace and belong to a window group. For example:

- The "Work" workspace has your documents, editor and Slack. The "Play" workspace has games and videos.
- The "Chat" window group also contains Slack, with `Alt + W` as its toggle hotkey.

In "Work", pressing `Alt + W` makes only Slack disappear. Switch to "Play" and your work windows are put away. Pressing `Alt + W` now won't bring Slack up: it belongs to "Work" and appears only when you switch back. If you want to call up Slack from any workspace, put it in the window group only and don't bind it to a workspace.

This rule decides whether a window is shown:

> It belongs to the current workspace, or to no workspace at all; **and** it is not in any hidden window group.

The rule describes the result of switching workspaces and toggling window groups. The hide hotkey then hides a further set of windows on top of that.

## What happens to each kind of window

| The window is | When you switch workspaces | When you press the hide hotkey | When you hide or show a window group |
| --- | --- | --- | --- |
| Bound to the current workspace | Put away, shown again when you switch back | Hidden | Not affected |
| Bound to the workspace you switch to | Shown; left as it is if already open | Hidden only after you have switched there | Not affected |
| Bound to both workspaces | Stays on the desktop without flickering | Hidden | Not affected |
| A [temporary window](/en/guide/workspaces#temporary-windows) of the current workspace | Put away, shown again when you switch back | Not hidden | Not affected |
| A [pinned window](/en/guide/workspaces#pinned-windows) | Not put away | Follows its bindings; not hidden if it has none | Follows its bindings |
| Bound to a window group | Not affected | Hidden too if the group has **Hide with the hide hotkey and auto-hide** turned on | Hidden or shown with the group |
| Bound to a workspace and also in a hidden window group | Not shown until the group is shown | Stays hidden | When the group is shown, it appears if it is bound to the current workspace; otherwise once you switch to its workspace |
| Unassigned | Not affected | Not hidden | Not affected |

A few additions:

- With **Also hide the foreground window** turned on in the [hiding options](/en/guide/hiding#also-hide-the-foreground-window), the hide hotkey also hides the foreground window you are using, whichever kind it is. It is off by default.
- **Unassigned windows** are windows that were already open before ZoneDeck started and aren't bound, and windows opened in a workspace where **Add new windows to this workspace** is off.
- None of these actions touch the windows of programs set to skip hiding in the [whitelist](/en/guide/whitelist).
- Bindings take effect only at the moment you switch or hide. A program bound to another workspace shows up normally when you open it in the current one. It is put away only after you switch to its own workspace and then leave it.

Where to go next: [Workspaces](/en/guide/workspaces), [Window groups](/en/guide/window-groups), [Binding windows & programs](/en/guide/binding).
