---
title: Installation & editions
description: How the installer and portable editions of ZoneDeck differ, how to install each one, where settings and logs are stored, and how to update or completely uninstall ZoneDeck.
---

# Installation & editions

Download ZoneDeck from the GitHub [Releases page](https://github.com/IvanHanloth/ZoneDeck/releases). Every version comes in two packages with the same features:

| | Installer (recommended) | Portable |
| --- | --- | --- |
| File name | `ZoneDeck-<version>-Setup.exe` | `ZoneDeck-v<version>-portable.zip` |
| How it works | Install with a wizard, uninstall through Windows settings | Extract and run |
| Where settings are stored | User folder | Program folder |
| Best for | Most people | Carrying it on a USB drive, or not installing anything |

## Using the installer

1. Run `ZoneDeck-<version>-Setup.exe`.
2. Choose who to install it for:
   - **Install for me only**: no administrator rights needed. Installs to `%LocalAppData%\Programs\ZoneDeck` by default.
   - **Install for all users**: needs administrator rights. Installs to `C:\Program Files\ZoneDeck` by default. Upgrading from 3.2.0 or earlier keeps the existing folder, which is in `C:\Program Files (x86)`.
3. Follow the wizard. If ZoneDeck is running, it is closed automatically before installation.
4. Leave the option to run ZoneDeck ticked on the last page. The first start opens the settings window and the [getting-started guide](/en/guide/getting-started#getting-started-guide).

## Using the portable edition

1. Extract `ZoneDeck-v<version>-portable.zip` and put the `ZoneDeck` folder inside it wherever you like.
2. Run **`ZoneDeck.exe`** in that folder. The first start opens the settings window and the getting-started guide.

The main files in the folder:

| File | Purpose |
| --- | --- |
| `ZoneDeck.exe` | The background service: listens for hotkeys, hides and shows windows |
| `config.exe` | The settings window: runs only when you change settings, and exits when you close it. If you take part in anonymous usage statistics, it also runs briefly in the background after you sign in to Windows to send them |
| `cleanup.ps1` | The cleanup script, see [Uninstalling](#uninstalling) |

::: warning Keep the two programs together
`ZoneDeck.exe` and `config.exe` must be in the same folder. Otherwise the settings window can't be opened, and the background service can't be started from it.
:::

## Where data is stored

Settings, logs and statistics are kept in one folder, called the **data folder** in this documentation:

| Edition | Data folder |
| --- | --- |
| Installer | `%APPDATA%\ZoneDeck` |
| Portable | The program folder. Copy the whole folder and you take all your settings with you |

To open the `logs` folder inside the data folder, click **View logs** in the status bar of the settings window, then **Open log folder**.

::: info If the portable folder isn't writable
If you put the portable edition in `C:\Program Files` or on a read-only drive, settings are stored in `%APPDATA%\ZoneDeck` instead, and the settings window explains why under "Where your settings are stored". Everything still works; the settings just no longer travel with the folder.
:::

The `installed.marker` file in the installation folder tells the program that it is the installer edition. Don't delete it.

The browser cache of the settings window is stored separately in `%LOCALAPPDATA%\cn.hanloth.zonedeck.config` for both editions.

## Updating

- **Installer**: run the new installer. Your settings are kept.
- **Portable**: exit the background service first, then overwrite the old files with the new ones.

Before upgrading from v3 or Boss-Key, read [Upgrading from v3](/en/guide/upgrade-v3). To find out about new versions, see [Updates & feedback](/en/guide/update).

## Uninstalling

### Uninstalling the installer edition

Uninstall ZoneDeck under **Apps** in Windows settings. The uninstaller closes ZoneDeck, stops it from starting with Windows, deletes logs and caches, and asks whether to keep the configuration file:

- **Yes**: keeps your settings (`config.json`) and power stats (`stats.json`) so you can use them again after reinstalling.
- **No**: deletes it along with `%APPDATA%\ZoneDeck`.

If you have turned on **Always run as administrator** or **Start as administrator**, a UAC prompt may appear once while uninstalling, to delete their scheduled tasks. Choose **Yes**. If you choose **No**, the tasks stay on your computer and you are told how to delete them by hand.

### Removing the portable edition

1. Click **Exit** in the tray menu.
2. Open PowerShell in the program folder and run the cleanup script. If you have turned on **Always run as administrator** or **Start as administrator** (under **Start with Windows**), turn them off in **General** first, otherwise their scheduled tasks may not be deleted:

   ```powershell
   powershell -ExecutionPolicy Bypass -File cleanup.ps1
   ```

3. Check what the script lists, then type `y` to confirm.
4. Delete the program folder. The portable edition's settings are inside it and are deleted too.

The script cleans up what is left outside the program folder: data in your user folder, the browser cache, scheduled tasks and registry entries left by starting with Windows and by the administrator approval, and the Start menu shortcut needed for notifications.
