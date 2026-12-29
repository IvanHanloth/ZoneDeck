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
    <strong>Switch between work and life, seamlessly — The Ultimate Workspace Manager</strong>
</div><br>

ZoneDeck (formerly Boss-Key) is a free and open-source desktop workspace manager for Windows. Press a hotkey to hide and mute the windows you have chosen, and press it again to bring them back. You can also keep the windows for different situations apart and switch between them with one key.

## Features

- **Hide with one key**: hide any number of windows or whole programs at once, and restore them just as they were.
- **Workspaces**: keep the windows for work, games and meetings in sets of their own. Switching puts one set away and shows the next.
- **Window groups**: sets of windows that are shown or hidden on their own, unaffected by workspace switches.
- **Several triggers**: keyboard hotkeys, mouse buttons, screen corners and idle auto-hide.
- **Hide other programs' tray icons**: once a program's windows are hidden, the tray icon it created disappears too, and comes back when you restore.
- **Extra actions**: mute and pause playback when hiding.
- **Save resources**: freeze programs, lower their power use or release memory while they are hidden.
- **Access password**: protect workspaces and window groups with a password that must be verified before they are shown.

The interface is available in Simplified Chinese, English and Traditional Chinese.

## Screenshots

![ZoneDeck Workspaces page](/docs/public/static/v4/en/workspaces.png)

![ZoneDeck Window groups page](/docs/public/static/v4/en/window-groups.png)

![ZoneDeck Bindings page](/docs/public/static/v4/en/binding.png)

![ZoneDeck Hotkeys page](/docs/public/static/v4/en/hotkeys.png)

## Download

Download ZoneDeck from the [Releases page](https://github.com/IvanHanloth/ZoneDeck/releases). Windows 10 and Windows 11 are supported:

- **Installer (recommended)**: `ZoneDeck-<version>-Setup.exe`. Follow the wizard.
- **Portable**: `ZoneDeck-v<version>-portable.zip`. Extract it and run `ZoneDeck.exe`.

If you are using v3 or Boss-Key, read [Upgrading from v3](https://zonedeck.ivan-hanloth.cn/en/guide/upgrade-v3) first.

## Quick start

1. The first start opens the getting-started guide. Tick the windows you want to manage.
2. Press `Ctrl + Q` to hide them and press it again to restore. Double-clicking the middle mouse button works too.
3. Double-click the tray icon to open the settings window, or right-click it for the menu. Press `Win + Esc` to exit.

For more, see the [guide](https://zonedeck.ivan-hanloth.cn/en/guide/):

- [Quick start](https://zonedeck.ivan-hanloth.cn/en/guide/getting-started)
- [Workspace or window group?](https://zonedeck.ivan-hanloth.cn/en/guide/workspaces-and-groups)
- [Hotkeys, mouse & idle](https://zonedeck.ivan-hanloth.cn/en/guide/hotkeys)
- [FAQ](https://zonedeck.ivan-hanloth.cn/en/guide/faq)

## Where data is stored, and cleaning up

The portable edition keeps its settings and logs in the program folder, so copying the whole folder takes all your settings with it. If the folder isn't writable, they are stored in `%APPDATA%\ZoneDeck` instead. The installer edition always uses `%APPDATA%\ZoneDeck`.

Before deleting the portable edition, exit ZoneDeck, then open PowerShell in the program folder to clean up what is left in your user folder, startup entries and elsewhere:

```powershell
powershell -ExecutionPolicy Bypass -File cleanup.ps1
```

The script lists what it is about to delete and runs only after you confirm. Then delete the program folder yourself. The installer edition doesn't need the script; just uninstall it.

## Contributing

For build instructions and the contribution guide, see the [development docs](https://zonedeck.ivan-hanloth.cn/en/dev/). Please report problems and suggestions as an [issue](https://github.com/IvanHanloth/ZoneDeck/issues). For the changes in each version, see the [changelog](https://zonedeck.ivan-hanloth.cn/en/changelog/).

## Credits

Thanks to HsFreezer for the approach to process freezing.

## License

Released under the [GPL-3.0 license](/LICENSE). Versions up to and including v4.0.0-beta.2 were released under the MIT license; see [NOTICE.txt](/NOTICE.txt).

<p align="center">
<img src="/docs/public/static/logo.svg" width="50px" alt="ZoneDeck logo">
</p>
