---
title: Frontend & settings UI
description: How the settings window's frontend is organized, covering its folders and components, two navigation levels, window groups reusing the workspace pages, onboarding, access passwords, auto-save and localization.
---

# Frontend & settings UI

The settings window (`config.exe`) is built from **Tauri 2 (Rust backend) + Svelte 5 (frontend)**. This page covers the technology choice, the structure and the key designs.

## Why Svelte

The settings window is a **small, form-heavy application** built with **Svelte 5 + Vite**:

- **Two-way binding is the core need**: Svelte's `bind:` supports it natively (React has no two-way binding and needs hand-written controlled components; Vue's `v-model` would work but comes with a larger runtime).
- **Compile-time reactivity, no virtual DOM**: the runtime is small, which suits embedding into an executable.
- **First-class official support in Tauri**.

## Frontend layout

```
apps/config/ui/
├── src/
│   ├── App.svelte          Top level: navigation and page header, page switching, auto-save, startup orchestration
│   ├── main.js             Entry point (applies the theme once before mounting, to avoid a flash)
│   ├── components/
│   │   ├── pages/          Pages, one per navigation item (see the table below)
│   │   ├── sections/       Settings blocks reused across pages: Hotkeys / Hide / Power, plus Tray in General
│   │   ├── widgets/        Lists, pickers, recorders, Custom badges and so on
│   │   ├── modals/         Dialogs
│   │   ├── onboarding/     Onboarding: Onboarding, StepFrame and steps/
│   │   ├── shell/          App chrome: TitleBar, NavView, DeckBar (header of the workspace level), StatusBar, Toast, ResizeHandles
│   │   └── fluent/         Design-system controls
│   ├── lib/
│   │   ├── domain/         Pure logic, with vitest cases
│   │   ├── stores/         App state ($state), one file per topic
│   │   ├── ui/             The navigation list, theme, window material, Markdown rendering, keyboard handling for dialogs and lists, input correction
│   │   ├── ipc/            Tauri bridge; mock.js supplies data only for the browser preview
│   │   └── services/       verhub (updates / announcements / feedback), analytics (anonymous statistics), links (privacy statement and other links)
│   └── locales/            Three-language string catalogs (zh-CN.js / en.js / zh-TW.js)
├── vite.config.js
└── svelte.config.js
```

### Components

| Folder | Components |
| --- | --- |
| `widgets/`, bindings | `BoundList` (what is already bound), `WindowList` (open windows), `ProgramOptions` (matching details for a whole program), `AlsoBoundIn` (which other groups it is bound in), `SelectionTools`, `DeckPreview`, `SetGlyph` |
| `widgets/`, input | `HotkeyRecorder`, `ModifierRecorder`, `KeySequence` (key sequence), `MousePicker`, `CornerPicker`, `ScopeSelect`, `SearchBox` |
| `widgets/`, Custom settings | `OverrideBadge`, `OverrideRevert`, `OverriddenBy` |
| `widgets/`, other | `GuardCard` (access password), `GuardMark` (lock mark), `WhitelistList`, `PowerStatsCard`, `Markdown` |
| `modals/`, workspaces | `DeckManager` (manage), `PinnedWindows` (pinned windows), `GuardSetup`, `GuardVerify`, `BroadRegex`, `RestoreWindows` |
| `modals/`, updates and feedback | `Update`, `Changelog`, `Announcement`, `AnnouncementList`, `Feedback`, `ErrorReport` |
| `modals/`, notices | `AnalyticsConsent`, `PrivacyNotice`, `DataNotice` (where the portable edition keeps its data), `License` |
| `fluent/` | `SettingsGroup`, `SettingsCard`, `SettingsExpander`, `ToggleSwitch`, `CheckBox`, `ComboBox`, `TextBox`, `SegmentedControl`, `Flyout`, `ListboxFlyout`, `ContentDialog`, `InfoBar` |

### `lib/` modules

| Folder | Modules |
| --- | --- |
| `domain/`, workspaces | `decks`, `bindings`, `grouping`, `temporary`, `guard`, `scope`, `scopeView`, `gestures` |
| `domain/`, input | `hotkey`, `capture` (exclusive use of the keyboard), `recorder` (the recording state machine), `regexcheck` |
| `domain/`, other | `autosave`, `coreSync`, `search`, `powerstats`, `onboarding` and the per-step `onboarding*` modules |
| `stores/` | `app`, `core`, `decks`, `editing`, `override`, `save`, `guard`, `temporary`, `windows`, `onboarding`, `i18n`, `keylabels`, `toast`, `updates`, `telemetry`, `session`, `backdrop` |

## Two navigation levels

The UI has two levels. The page lists live in `lib/ui/nav.js`, and the page ids of the two levels never overlap:

| Level | Page | Component | Contents |
| --- | --- | --- | --- |
| Root | Workspaces | `pages/Home.svelte` | Workspace card carousel: switch, configure, create and manage, plus pinned windows |
| Root | Window groups | `pages/Sets.svelte` | The list of window groups: show / hide each one, create and manage |
| Root | Hotkeys | `pages/GlobalHotkeys.svelte` | Every keyboard hotkey; all of them are global |
| Root | Global settings | `pages/GlobalScope.svelte` | A segmented control switches between "Mouse & idle / Hiding / Power & Memory"; edits `global_scope` |
| Root | Whitelist | `pages/Whitelist.svelte` | Which features to skip for a program when hiding |
| Root | Power stats | `pages/Stats.svelte` | Cumulative results of freezing and efficiency mode |
| Root (footer) | About & Feedback | `pages/About.svelte` | Version, updates, announcements and feedback (which can be turned into a GitHub issue) |
| Root (footer) | General | `pages/Options.svelte` | Startup & permissions, language, keys, appearance, tray & notifications, logs, privacy, getting started, tools |
| Workspace | Overview | `pages/DeckHome.svelte` | Preview and in-place rename, direct hotkey, temporary windows, access password, Custom settings, delete |
| Workspace | Bindings | `pages/Binding.svelte` | Open windows and what is already bound, organized by program |
| Workspace | Mouse & idle / Hiding / Power & Memory | `pages/DeckScope.svelte` | One-to-one with the three segments of "Global settings" |

The three segments of "Global settings" and the three pages of the workspace level share their ids (`hotkeys` / `hide` / `power`) and the same block components (`sections/*`): the Global settings page passes in `global_scope`, and the workspace pages pass in the merged effective values from `DeckScope.svelte`. Search and navigation rely on page ids, so renaming a page only changes its display text.

Inside the workspace level, the page header becomes the breadcrumb "Workspaces › {name} ▾ › {page}" (`shell/DeckBar.svelte`): clicking "Workspaces" returns to the root level; clicking the name lets you configure another one while staying on the same page. The state follows the breadcrumb: the current workspace shows "Current", any other workspace shows a "Switch to this workspace" button, and a window group shows its hide / show switch.

## The Workspaces page and the Overview

- **The "Workspaces" page** (`pages/Home.svelte`): a card carousel that focuses on one workspace at a time. "Switch to this workspace" switches to it, and "Configure" enters the workspace level. At the top right are "New workspace" ("Blank workspace" / "From open windows") and "Manage" (`modals/DeckManager.svelte`: reordering and deleting).
- **Overview** (`pages/DeckHome.svelte`): preview and in-place rename, the direct hotkey (an embedded `HotkeyRecorder` whose `owner` is `deck:<id>`, so it takes part in duplicate checks), replacing bindings with open windows, temporary windows, the access password, Custom settings (reset to global row by row or all at once, with undo), and delete.
- Both pages draw the binding preview with `widgets/DeckPreview.svelte`.
- The pure logic lives in `lib/domain/decks.js`: `nextDeckName` (generates a default name when the name is left empty, skipping names already taken), `replaceSummary` (counts the rules that will be removed before a replace), `capturable` (which windows can be added: visible, titled, and not ZoneDeck's own) and `successorOf` (which workspace to switch to after the current one is deleted). Stateful operations are in `lib/stores/decks.svelte.js`.
- Switching workspaces writes the target's rules and effective values to the top level and saves at once, and the core hands the windows over while handling `reload_config`. If the target has an access password, `switch_deck` is sent instead, and the core carries it out after verification.
- **Temporary windows**: the core supplies the list through `get_temporary_windows`. From the UI, a window in it can be bound to this workspace or made a pinned window (shown in all workspaces).

### Window groups reuse the workspace pages

Window groups have no pages of their own. `lib/stores/editing.svelte.js` records which one is being configured, and `editingKind()` returns whether it is a workspace or a window group. The five pages of the workspace level add or drop content accordingly:

| Place | What differs for a window group |
| --- | --- |
| Overview | Shows "Hide with the hide hotkey and auto-hide"; has no temporary windows and no "Add new windows to this workspace" |
| Mouse & idle | Does not follow Global settings; every item holds its own value and does not count as "Custom" |
| Hiding | Lacks three items: hiding the foreground window, ZoneDeck's tray icon and the settings window |
| Page header | The breadcrumb starts at "Window groups", with the hide / show switch on the right |

The switch on the "Window groups" page sends `toggle_set`, updating the UI first and then waiting for the core to report back; if the core asks for a password, the switch is put back and a message is shown.

## Onboarding

On startup, `components/onboarding/Onboarding.svelte` decides whether to open based on `config.onboarding.pending`; while open, it replaces the main UI. The list of steps is in `lib/domain/onboarding.js`:

| `pending` | Steps |
| --- | --- |
| `fresh`, a new installation | `Welcome` → `Bind` → `Try` → `Workspaces` → `Sets` → `Power` → `Done` |
| `upgrade`, upgrading from v3.2.0 | `Upgrade` → `Workspaces` → `Sets` → `Power` → `Done` |

- Every step edits the real configuration directly and reaches the disk through auto-save, so leaving halfway loses nothing already set.
- Finishing or skipping writes `{"pending": "", "version": 1}`. It can be [reopened](/en/guide/options#reopen-the-getting-started-guide) from "General".
- The anonymous statistics consent, the notice of privacy statement changes and new announcements all wait until onboarding has ended.

## Access password

| Location | Role |
| --- | --- |
| `widgets/GuardCard.svelte` | The "Access password" card on the Overview: set, change and turn off |
| `modals/GuardSetup.svelte` | Choose a password or a key sequence, and enter it twice to confirm |
| `modals/GuardVerify.svelte` | Verifies the existing password before it is changed or turned off, or before a protected workspace or window group is deleted |
| `lib/stores/guard.svelte.js` | The verification flow, and the state while waiting for the core to verify |

The hash is generated by `guard_create` in the Tauri backend and verified by `guard_verify`; what the user types never enters the stores, the logs or the statistics. When saving, the backend compares the new configuration with the one on disk. If a password was changed without verification, the whole save is rejected with `guard_locked`, and the UI immediately reloads the configuration from disk.

For actions such as switching workspaces or showing a window group, the core asks for the password, while the UI only shows a message and polls `auth_pending`; see [IPC protocol](/en/dev/ipc-protocol#access-password).

## Custom badges

Each row on the three pages of the workspace level maps to one or more per-workspace fields. The mapping is `rowFields` in `lib/domain/scopeView.js`, and tests reconcile it with `lib/domain/deckScopeFields.json` (as they do `deck_scope!` on the Rust side).

- **Workspace level**: once a row is customized, it shows a "Custom" badge (except on a window group's Mouse & idle page). While the row is hovered or focused, a "Reset to global" icon button appears before the controls on the right, with the global value as its title. Resetting shows a notice with "Undo", available for 6 seconds. When an expander is collapsed, its header sums up with "Custom settings inside: N".
- **Global settings**: the control column on the right of the row shows "Workspace overrides: N"; opening it lists each workspace's value, and each can be reset to global individually.
- **Any edit is recorded**: an item that has been edited always counts as Custom, even if it is changed back to the same value as the global one; only "Reset to global" removes it (`syncScope` in `lib/domain/scope.js`).

The badges are drawn by `widgets/OverrideBadge.svelte` (workspace level) and `widgets/OverriddenBy.svelte` (Global settings). Their state is injected by the hosting page through `provideOverrides` in `lib/stores/override.svelte.js`, and `SettingsCard` / `SettingsExpander` / `SettingsGroup` declare the fields behind a row with `field` or `fields`.

## Settings search

The title-bar search derives its entries from the string catalog (`lib/domain/search.js`) rather than from a hand-written registry. A setting that can be customized per workspace leads to the matching segment of "Global settings" when searched from the root level, and to the matching page of the workspace or window group being configured when searched from the workspace level. Gesture mechanics such as multi-click detection can only be set in "Global settings", so both levels lead there. Each result shows its destination's level as a prefix ("Global settings" or the name); choosing it switches level, scrolls to the item and highlights it.

## Borderless custom-drawn window

Tauri is configured with `decorations: false`, and the frontend draws the title bar:

- `data-tauri-drag-region` provides dragging and double-click to maximize;
- Custom-drawn minimize / maximize / close buttons;
- `startResizeDragging` resize zones along the edges in eight directions (`shell/ResizeHandles.svelte`, turned off automatically when maximized);
- Window material: Windows 11 uses the Mica effect by default, which can be turned off in "General"; when unsupported or turned off, an opaque background is used (`lib/ui/backdrop.js`, with the preference kept in `localStorage`);
- Light / dark / follow-system themes (persisted in `localStorage`, with a `prefers-color-scheme` listener).

## Automatic saving

`App.svelte` uses `$effect` to deep-track any change to the configuration object (including `window_rules` / `process_rules`) and, after a pause, writes it to disk automatically through `scheduleSave` (`lib/stores/save.svelte.js`, debounced internally). Saving is not triggered while loading; auto-save is enabled only after `loadAll` completes. The scheduling logic is in `lib/domain/autosave.js`: consecutive changes are merged into one write, writes never run concurrently, and a change made during a write is written after that write completes.

A close request (title-bar button, Alt+F4) writes any unsaved changes first and then closes. If the write fails, the window stays open and an error dialog appears; closing again is no longer blocked.

Writing is done by the backend's `save_config` command: normalize the configuration → check access passwords → write to disk → tell the core to `reload_config`.

## Display language

Strings live in `src/locales/`, one flat key–value table per language; `lib/stores/i18n.svelte.js` handles lookup and language resolution.

```js
import { t } from "../../lib/stores/i18n.svelte.js";

t("common.close");                    // → Close
t("restore.frozen", { n: 3 });        // → Processes frozen: 3
```

- `t()` reads the current language from `$state`, so calling it in a template is enough to re-render when the language changes, with no manual subscription.
- **`zh-CN.js` is the source of truth for strings**: write a new string there first, then mirror it in `en.js` and `zh-TW.js`. `lib/stores/i18n.test.js` checks that the three catalogs have exactly the same key sets and placeholders, so a missing translation fails the tests.
- A missing key falls back to Simplified Chinese, and if it is missing there too, the key itself is returned, which makes gaps easy to spot during development.
- The current language comes from `setting.language`; with `auto` it is inferred from `navigator.language`. `App.svelte` tracks that field with `$effect`, so a change swaps the strings immediately and also writes `<html lang>` (which affects font fallback and line breaking).
- The pure-logic modules in `lib/` (such as `domain/grouping.js`, `domain/search.js`, `ui/pointer.js` and `ui/theme.js`) also fetch strings through `t()`; since the default language is Simplified Chinese, their unit tests do not need to switch languages.

::: warning NO_TITLE is not a translatable string
`NO_TITLE` in `lib/domain/grouping.js` (`"无标题窗口"`) matches the core's `zonedeck_common::NO_TITLE`. It is a cross-process sentinel value written into `config.json` and **must not be translated**; only the display swaps it for the current language with `t("common.noTitleWindow")`.
:::

## Markdown in announcements and the changelog

The body text of announcements (the list and the startup dialog) and of the changelog is rendered as Markdown by `lib/ui/markdown.js` (a pure function, with `markdown.test.js`) and `components/widgets/Markdown.svelte` (styling + link interception), without any third-party dependency.

A common subset of GitHub-flavored Markdown is supported: headings, bold / italic / strikethrough, inline code and fenced code blocks, ordered / unordered / task lists (including nesting by indentation), blockquotes, horizontal rules, links and bare URLs. Soft line breaks inside a paragraph become `<br>`, as they do in GitHub comments. Tables, footnotes, inline HTML and syntax highlighting are **not supported**.

::: warning The body comes from a remote server and must be escaped before rendering
Content returned by Verhub is untrusted. `renderMarkdown()` escapes `& < > "` across the whole input before assembling any tags, so every tag in the output is produced by the renderer itself and HTML in the source is only ever displayed literally. Link targets are restricted to `http(s)` and `mailto`; anything else (`javascript:`, `data:` and so on) is kept as plain text. Do not bypass either rule when changing this module.
:::

Two further trade-offs come from the runtime environment:

- **Images degrade to links**: in Tauri's CSP, `img-src` allows only `self` and `data:`, so remote images cannot load and `![]()` is always rendered as a link.
- **Links do not navigate the webview**: `Markdown.svelte` intercepts the click and hands it to `open_external`, which opens the link in the system browser. Once the webview navigates away, there is no way back to the settings window.

## Status polling without blocking the UI

- Status retrieval is merged into a **single `GetStatus`** pipe command and uses **fail-fast connections** (no retries).
- Tauri commands are made asynchronous with `spawn_blocking` to avoid blocking.
- The frontend polls the status every 2 seconds (paused while the page is not visible).
- When the `config_rev`, current workspace or auto-hide state reported by the core does not match the configuration the UI holds, and there are no unsaved changes, the whole configuration is reloaded (`needsReload` in `lib/domain/coreSync.js`). If there are unsaved changes, `config_rev` is compared before saving; if it has changed, the write is abandoned, the configuration is reloaded and the user is asked to redo the change.

## The frontend needs no dev server

In the final artifact the frontend is **embedded at compile time** into `zonedeck-config.exe` and runs statically, with **no local server needed**.

- Working on the frontend UI: `pnpm run dev` previews it in a browser (`lib/ipc/mock.js` supplies mock data, with hot reload).
- Verifying the Tauri integration: `pnpm run build`, then `cargo run -p zonedeck-config`.

## Examples of interaction with the core

- "Window Recovery Tool" and "About" in the core's tray menu launch the settings window with an argument: on a cold start it is read from the launch arguments; when the window is already running, the single-instance plugin delivers an event.
- If the core is not running when the settings window starts, the settings window starts it automatically.
