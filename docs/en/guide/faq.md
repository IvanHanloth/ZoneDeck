---
title: FAQ
---

# Frequently asked questions

## Why won't the settings program run on my PC?

The v3 settings program (`config.exe`) is built with Tauri and depends on the system's **WebView2** runtime.

Some stripped-down or older Windows builds (Windows 7 and earlier) may not include WebView2, so the settings window cannot open. To fix it:

1. Install Microsoft Edge WebView2 manually: <https://developer.microsoft.com/microsoft-edge/webview2>
2. Or download the package marked **`win7`** (provided with some releases).

::: info
A settings window that will not open **does not affect the core's hiding features** — the core is a fully native program and does not depend on WebView2. You can still hide windows with your configured hotkeys.
:::

## Will restoring pop up programs I "closed" to the tray?

No. Hiding only records windows that were **visible at the time**, and restoring only reverses ZoneDeck's own hiding; windows an app hid by itself (Steam's close button, for example, merely hides its window) are untouched and will not be shown on restore.

## Antivirus flags or blocks ZoneDeck — what now?

ZoneDeck registers system-wide hotkeys, watches the keyboard and mouse, and hides windows — behaviour that antivirus software sometimes misreads. v3 uses a native single-file Rust implementation, which considerably reduces false positives. If it is still blocked:

- Add ZoneDeck's **program folder** to your antivirus allowlist;
- Download from the [official Releases page](https://github.com/IvanHanloth/ZoneDeck/releases) rather than third-party sources.

::: tip Verifying build provenance
Official artefacts carry build provenance (a Sigstore attestation). Advanced users can run `gh attestation verify <file> -R IvanHanloth/ZoneDeck` to confirm an artefact really was built by the official repository.
:::

## I pressed the hide hotkey and nothing happened

Check in order:

1. **Is the core running?** Look at the tray icon or the status bar at the bottom of the settings window.
2. **Does the active workspace have bound windows?** Each workspace has its own bindings. If the active one has nothing bound and "Also hide the active window" is off, there may be no target to hide. See [Binding windows & processes](/en/guide/binding).
3. **Is the hotkey taken?** Try a different combination, or turn on the [low-level keyboard hook](/en/guide/hotkeys#the-keyboard-hook-and-keeping-keys-from-other-apps) for it — the hook it switches to is not affected by hotkey-occupancy conflicts. See [Hotkey settings](/en/guide/hotkeys#keyboard-hotkeys).
4. **Is the pointer over the Hotkeys page or the Mouse & idle settings?** The core stops listening while it is there, and resumes when you move away.

## A window was hidden and won't come back

Use the [window recovery tool](/en/guide/recovery#the-window-recovery-tool) (General → Tools) to tick and restore it. If you enabled "Also hide the tray icon", use your **restore hotkey**.

## Can ZoneDeck hide other programs' tray icons?

Yes. With [Also hide the apps' tray icons](/en/guide/hiding#also-hide-the-apps-tray-icons) on, an app's tray icon is hidden once all of its windows are hidden, and comes back on restore.

To keep an icon hidden all the time, regardless of hiding windows, use Windows itself — see [Hide other apps' tray icons](/en/guide/options#hide-other-apps-tray-icons).

## The enhanced freezing switch is greyed out

Enhanced freezing needs all three conditions; missing any one greys it out:

1. "Freeze processes when hiding" is on;
2. The core is **running as administrator**;
3. `pssuspend64.exe` is present in the program folder.

The settings window states which one is missing. See [Process freezing](/en/guide/freeze#use-enhanced-freezing).

## "Could not save the configuration" (access denied / os error 5)

Update to v3.1.0 or later first. Older versions always kept the settings next to the program, and "Install for all users" puts the program in `C:\Program Files`, which normal privileges cannot write to — so every change failed to save. In newer versions the installer edition always stores the settings in `%APPDATA%\ZoneDeck` and migrates the existing `config.json` there — nothing to do by hand. A portable copy still keeps them in the program folder, and switches to `%APPDATA%\ZoneDeck` with an explanatory notice if that folder is not writable.

If it still fails after updating, it is usually one of these:

- **Antivirus interference**: add the ZoneDeck program folder and `%APPDATA%\ZoneDeck` to your antivirus allowlist. Windows Security's "Controlled folder access" blocks writes the same way.
- **The configuration file is read-only**: right-click `config.json` → Properties and clear "Read-only".

The error message names the path it failed on, which tells you which folder is at fault.

## Will updating lose my configuration?

No. Older `config.json` files load as they are, so your bindings, hotkeys and options are preserved, and the flat bindings from v2 are migrated to the new rule format automatically. The first upgrade to a version with workspaces puts your existing bindings into the "Default workspace" and turns your existing settings into Global settings. When upgrading from a version before v3.3.1.0, the three hide / show hotkeys become shared by all workspaces; if some workspace had different values, the core shows a one-time "Settings migrated" notification and the log lists the details.

## Which systems does ZoneDeck support?

Windows 10 and later work out of the box. On Windows 7 you must ensure WebView2 is available to open the settings window; some releases provide a Windows 7 package that works directly. macOS and Linux are not supported.

## Still stuck?

- Check the relevant chapter of this documentation;
- Open an [issue](https://github.com/IvanHanloth/ZoneDeck/issues) on GitHub;
- Send feedback from the [About & Feedback](/en/guide/update#feedback-and-reporting) page in the settings window.
