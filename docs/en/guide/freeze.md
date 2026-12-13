---
title: Process freezing & power saving
description: Freeze processes, apply efficiency mode or reduce memory usage while windows are hidden. How they differ, what they cover, how to set up enhanced freezing, and how savings are estimated.
---

# Process freezing & power saving

Programs keep running in the background after their windows are hidden. **Power & Memory** can stop them, slow them down or have them give up memory, and puts everything back when the windows are shown again. All of it is off by default.

![ZoneDeck Power & Memory page with efficiency mode, scope, process freezing and memory usage](/static/v4/en/power.png)

| | Process freezing | Efficiency mode |
| --- | --- | --- |
| The program | Is completely paused and uses no CPU | Keeps running, but slower |
| Background tasks such as downloads and incoming messages | Paused too | Continue as usual |
| Best for | Programs that can stop completely, such as single-player games and videos | Programs that can't, such as chat and downloads |

They are independent: turn on either one, or both.

They are set in two places. **Global settings › Power & Memory** holds the defaults for workspaces and window groups, and the **Power & Memory** page of each workspace and window group can be customized. See [Global settings and custom settings](/en/guide/workspaces#global-settings-and-custom-settings).

::: info When they don't apply
If the process a hidden window belongs to still has other windows on the desktop, it is neither frozen nor put into efficiency mode. Only that one process is checked: when the [scope](#scope) is **Target process and all its children** or **All instances of the same program**, the other processes in the scope are included even if they still have windows open.

Programs with **Freeze** ticked under **Skip** in the [whitelist](/en/guide/whitelist) skip both.
:::

## Efficiency mode

With **Enable efficiency mode when hiding** on, hidden programs run on efficiency cores at lower clock speeds, using less power and producing less heat. It is the same as "Efficiency mode" in Task Manager.

- It has its full effect on Windows 11. On Windows 10 only execution speed is limited, so the effect is weaker.
- Programs that were already in efficiency mode, or had a different priority set, are returned to that state when restored.

## Freeze processes when hiding

When on, the processes of hidden windows are suspended, and resumed automatically when the windows are shown. Regular freezing needs no additional files.

::: warning Freezing pauses everything a program does
Downloads, incoming messages and online play all stop, and network connections may time out. Hiding and restoring also become slightly slower.
:::

To keep a particular program from being frozen, add it to the [whitelist](/en/guide/whitelist) and tick **Freeze** under **Skip**. There is no need to turn off the main switch.

## Use enhanced freezing

If regular freezing isn't thorough enough for some programs, ZoneDeck can freeze them with Microsoft's `pssuspend64.exe` instead. All of these are required:

- **Freeze processes when hiding** is on;
- the background service [runs as administrator](/en/guide/options#always-run-as-administrator);
- `pssuspend64.exe` is in the program folder.

To set it up:

1. Expand **Freeze processes when hiding** and click **Download PSTools** to get `PSTools.zip`. You can also download it from the [official Microsoft page](https://learn.microsoft.com/en-us/sysinternals/downloads/pstools).
2. Extract it and find `pssuspend64.exe`.
3. Click **Open program folder** and copy the file into it.
4. Click **Check again**. Once it says "In place", turn on **Use enhanced freezing**.

If enhanced freezing fails for a process, ZoneDeck falls back to regular freezing.

## Scope

The **Scope** decides which processes freezing and efficiency mode cover. Each has its own setting, independent of the other:

- **Freezing & memory scope**: used for freezing and for [reducing memory usage](#reduce-memory-usage).
- **Efficiency mode scope**: used for efficiency mode only.

| Value | Covers | Best for |
| --- | --- | --- |
| **Target process only** (default) | The process the hidden window belongs to | Most programs |
| **Target process and all its children** | The above, plus all processes it started | Programs with several child processes, such as browsers and Electron apps |
| **All instances of the same program** | All processes with the same name (such as every `chrome.exe`) | Programs running in several instances |

A wider scope is more thorough, but more likely to affect other background tasks. **All instances of the same program** looks only at the file name, not the installation folder, and doesn't include child processes with a different name.

::: danger Don't freeze File Explorer
`explorer.exe` is the desktop and taskbar. Freezing it makes the Windows interface hang, and with **Target process and all its children** it also affects every program started from the desktop. The whitelist [comes with an entry to prevent this](/en/guide/whitelist#default-entry-for-file-explorer); please keep it. The ZoneDeck background service itself is [never frozen](/en/guide/whitelist#built-in-entry).
:::

## Reduce memory usage

Freezing alone doesn't reduce memory usage. With **Reduce memory usage (Beta)** on, ZoneDeck moves a process's data out of physical memory after freezing it, and the memory figure in Task Manager drops accordingly.

- Requires **Freeze processes when hiding**, and applies only to frozen processes.
- The data has to be read back when you restore, which may take longer. The larger the program and the slower the disk, the more noticeable it is.
- Windows reclaims memory by itself when it runs low, so there is little to gain on a computer with plenty of memory.

## Administrator rights

Apart from enhanced freezing, none of these features need administrator rights for ordinary programs. If the target program itself runs as administrator, the background service must [run as administrator](/en/guide/options#always-run-as-administrator) too.

## Power stats

**Power stats** in the left navigation adds up the results of all workspaces and window groups.

![ZoneDeck Power stats page showing CO₂ avoided, processes frozen, energy saved and more](/static/v4/en/stats.png)

| Figure | Source |
| --- | --- |
| **Processes frozen**, **Efficiency mode applied** | Counted. Each time the same process is frozen counts separately |
| **Time spent frozen** | Measured. The sum over all processes, added when they are resumed |
| **Memory released** | Measured. The sum of the differences before and after moving data out of memory. Requires **Reduce memory usage** |
| **Energy saved** | Estimated. Time spent frozen and in efficiency mode, multiplied by the power figures below |
| **CO₂ avoided** | Estimated. Converted from the energy saved |

::: details Factors used for the estimates
| Factor | Value | Notes |
| --- | --- | --- |
| Power saved per frozen process | 0.9 W | About 0.5 W of CPU power, plus power supply losses and the related reduction in graphics, memory and disk activity |
| Power saved per process in efficiency mode | 0.35 W | About 40% of freezing |
| Grid emission factor | 0.55 kg CO₂/kWh | Based on China's 2023 national average of 0.5306 |
| CO₂ absorbed by one tree in a year | 20 kg CO₂ | The lower end of the commonly used 20–25 range |
:::

Click **Reset** to clear the figures. They can't be restored afterwards.

## After an abnormal exit

ZoneDeck keeps a record of the processes it has frozen. If the background service exits abnormally, it takes over these records the next time it starts, and the frozen programs can still be restored as usual. See [Window recovery & crash protection](/en/guide/recovery).

## Credits

The approach to process freezing was inspired by **HsFreezer**. Thank you.
