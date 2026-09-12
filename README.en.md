<p align="center">

![ZoneDeck logo banner](/docs/public/static/banner.svg)

</p>

<h1 align="center">ZoneDeck</h1>

<p align="center">

<img src="https://img.shields.io/github/v/release/IvanHanloth/ZoneDeck?style=flat-square" alt="Github Release Version">
<img src="https://img.shields.io/github/license/IvanHanloth/ZoneDeck?style=flat-square" alt="Github Repo License">
<img src="https://img.shields.io/github/actions/workflow/status/IvanHanloth/ZoneDeck/release.yml?style=flat-square" alt="GitHub Actions Workflow Status">
<img src="https://img.shields.io/badge/Platform-Windows_10\+-cornflowerblue?style=flat-square" alt="Supported Platform">

</p>

<div align="center">
    <h3>
        <a href="https://zonedeck.ivan-hanloth.cn/en/">Website</a>
        <span> • </span>
        <a href="https://zonedeck.ivan-hanloth.cn/en/guide/">Guide</a>
        <span> • </span>
        <a href="https://zonedeck.ivan-hanloth.cn/en/dev/">Development</a>
        <span> • </span>
        <a href="https://github.com/IvanHanloth/ZoneDeck/releases">Download</a>
    </h3>
</div>

<p align="center">
    <a href="/README.md">简体中文</a>
    <span> • </span>
    <strong>English</strong>
    <span> • </span>
    <a href="/README.zh-TW.md">繁體中文</a>
</p>

<div align="center">
    <strong>Switch between work and life, seamlessly — The Ultimate Workspace Manager</strong><br>

Switch between workspaces, hide multiple windows and processes, customise hotkeys, hide the foreground window, mute windows, pause video playback, freeze processes, and more.

Highly configurable to fit how you work, and very light: about 1 MB of memory while resident in the background.

</div><br>

## Screenshots

![ZoneDeck Bindings page](/docs/public/static/screenshot-1.png)

![ZoneDeck Hotkeys page](/docs/public/static/screenshot-2.png)

![ZoneDeck mouse button and corner settings](/docs/public/static/screenshot-3.png)

![ZoneDeck General page](/docs/public/static/screenshot-4.png)

## Getting started

Since v3.0.0 every release ships two kinds of package, both available from the [Releases page](https://github.com/IvanHanloth/ZoneDeck/releases):

- **installer** (recommended) — a fully packaged installer providing one-click install, update and uninstall, for managing ZoneDeck more efficiently and safely.
- **portable** — an archive containing the ZoneDeck core and settings programs; extract it and run.

Some releases provide a package for Windows 7; those marked `win7` run on Windows 7.

For the complete illustrated documentation, see the ZoneDeck [guide](https://zonedeck.ivan-hanloth.cn/en/guide/).

### Basics

The first time you open ZoneDeck after installing or updating, the settings window appears automatically, where you can bind windows and change hotkeys.

Day to day, right-click the tray icon to open the menu, and choose "Settings" to open the settings window. The menu also hides / shows windows, opens the Window Recovery Tool, toggles auto-hide and startup with Windows, and exits the core; with more than one workspace it lists them all, and clicking one switches to it.

Two hotkeys come preset: `Ctrl + Q` hides / shows the bound windows, `Win + Esc` closes the core. Changes are saved and take effect as you make them.

### Workspaces

A workspace is a set of one-key hiding targets: its own window bindings, an optional direct hotkey, and hiding, power and trigger behaviour it can customise. Put work, games and meetings into workspaces of their own; when you switch, ZoneDeck puts the previous set of windows away and brings the other set back. There is a single "Default workspace" to begin with.

Create one from the top right of the Workspaces page: a blank workspace, or a new workspace from open windows. To switch, click **Activate** on a workspace card, or use its direct hotkey, the "Cycle workspaces" hotkey, or the tray menu.

Every item under Hiding and Power & Memory, plus the channel switches and idle timeout under Mouse & idle, has a global value: **Global settings** holds the default for all workspaces, and changing an item inside a workspace makes it **Custom** there — it stops following the global value, and can be reset to global at any time. Keyboard hotkeys, the mouse and corner gestures, the whitelist and General are the same for every workspace.

For more, see [Workspaces](https://zonedeck.ivan-hanloth.cn/en/guide/workspaces).

### Binding windows

Binding several windows lets you hide them all at once, leaving nothing behind when you switch context.

The Bindings page lists the open windows on the left, and that workspace's hidden-window and hidden-process rules on the right. Select a window on the left and click "Add window" to bind the window itself, or "Add process" to bind the process it belongs to; "Pick" lets you point at a window on screen instead. Select a rule on the right and click "Remove" to delete it.

If a newly opened window is missing on the left, refresh the window list. Rules can also be written as regular expressions over the title, process name or path.

### Changing hotkeys

Every keyboard hotkey lives on the Hotkeys page, grouped into "Hide & show", "Workspaces" and "Application", and applies to every workspace.

Click the edit button next to a hotkey to open the recorder, press the combination you want, then click "Save"; "Clear" puts it back to "Not set". A combination already used by another ZoneDeck hotkey is flagged and cannot be saved; if another program holds it, turn on the low-level keyboard hook for that hotkey to work around it.

### Mouse & idle

The left, middle and right mouse buttons and side buttons 1 and 2 can all trigger hiding, optionally with a click count and modifier keys; moving the pointer quickly into a screen corner works too. Double-clicking the middle button is on by default.

The gestures themselves are set under Global settings › Mouse & idle and are the same for every workspace; each workspace only decides whether the mouse-button and corner channels are on, and how long it must stay idle before hiding automatically.

### Display language

The settings window and the core's tray menu and notifications are available in **Simplified Chinese, English and Traditional Chinese**. The language follows the system display language by default, and can be set explicitly under General › Language.

### More

For the full feature list and usage guide, see the ZoneDeck [guide](https://zonedeck.ivan-hanloth.cn/en/guide/).

## Where the data lives, and how to remove it

The **portable edition** keeps its settings, logs, recovery file and cache **inside the program folder**, so copying the folder takes your whole setup with it. If that folder is not writable (it sits somewhere like `C:\Program Files`, or on read-only media), the program stores them in `%APPDATA%\ZoneDeck` instead and says so in the settings window.

The **installer edition** always uses `%APPDATA%\ZoneDeck`: the installation folder may be `C:\Program Files`, which normal privileges cannot write to. The program tells the two apart by the `installed.marker` file the installer drops.

Either way, the browser component used by the settings window keeps its own data in `%LOCALAPPDATA%\cn.hanloth.zonedeck.config`, which deleting the program folder does not remove. The package ships a `cleanup.ps1`; open PowerShell in the program folder and run:

```powershell
powershell -ExecutionPolicy Bypass -File cleanup.ps1
```

It lists what it is about to delete and waits for your confirmation, then removes `%LOCALAPPDATA%\cn.hanloth.zonedeck.config`, any `%APPDATA%\ZoneDeck`, and what autostart leaves behind: the scheduled task `ZoneDeckAutostart` and the registry entry `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\ZoneDeck Application`. The program folder itself is left alone — delete it yourself once the script is done.

The installer edition does not need this: the uninstaller already does the same, and asks whether to keep your settings file.

## Development and contributing

For details on development and contributing, see the ZoneDeck [development docs](https://zonedeck.ivan-hanloth.cn/en/dev/).

## Credits

Thanks to HsFreezer for the approach to process freezing.

## Changelog

For the full changelog, see the ZoneDeck [changelog](https://zonedeck.ivan-hanloth.cn/en/changelog/).

<p align="center">
<img src="/docs/public/static/logo.svg" width="50px" alt="ZoneDeck logo">
</p>
