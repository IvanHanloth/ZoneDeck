---
title: Frontend & settings UI
---

# Frontend & settings UI

The settings window (`config.exe`) is built from **Tauri 2 (Rust backend) + Svelte 5 (frontend)**. This chapter covers the technology choice, the structure and the key designs.

## Why Svelte

The settings window is a **small, form-heavy application**. After comparing the options we chose **Svelte 5 + Vite**:

- **Two-way binding is the core need**: Svelte's `bind:` supports it natively (React has no two-way binding and needs hand-written controlled components; Vue's `v-model` works but has a larger runtime).
- **Compile-time reactivity, no virtual DOM**: the build output is only about 80 KB (roughly 28 KB gzipped), which fits this project's "very small" goal.
- **First-class support in Tauri**.

## Frontend layout

```
apps/config/ui/
├── src/
│   ├── App.svelte          Top level: navigation and page header, page switching, auto-save, startup orchestration
│   ├── main.js             Entry point (applies the theme before mounting, to avoid a flash)
│   ├── components/
│   │   ├── pages/          Pages, one per navigation item (see the table below)
│   │   ├── sections/       Settings blocks shared by Global settings and the workspace pages (Hotkeys / Hide / Power),
│   │   │                   plus Tray under General
│   │   ├── widgets/        Lists, pickers, the hotkey recorder, Custom badges and so on
│   │   ├── modals/         Dialogs (update, announcements, statistics consent, window recovery tool, managing workspaces…)
│   │   ├── shell/          App chrome: TitleBar, NavView, DeckBar (header of the workspace pages), StatusBar, Toast
│   │   └── fluent/         Design-system controls (SettingsCard, SettingsExpander, SegmentedControl, Flyout…)
│   ├── lib/
│   │   ├── domain/         Pure logic with vitest cases: scope / scopeView (effective values and Custom items), search,
│   │   │                   hotkey, decks, coreSync, autosave, grouping, recorder, regexcheck, powerstats
│   │   ├── stores/         App state ($state) by topic: app, core, decks, editing, override, save,
│   │   │                   windows, i18n, toast, updates, telemetry, session, keylabels
│   │   ├── ui/             The nav list, theme, Markdown rendering, keyboard handling for dialogs and lists, input clamping…
│   │   ├── ipc/            Tauri bridge; mock.js supplies data only for the browser preview
│   │   └── services/       verhub (updates / announcements / feedback / opening links), analytics (anonymous statistics)
│   └── locales/            Three-language catalogs (zh-CN.js / en.js / zh-TW.js)
├── vite.config.js
└── svelte.config.js
```

## Two navigation levels

The UI has two levels. The page lists live in `lib/ui/nav.js`, and the page ids of the two levels never overlap:

| Level | Page | Component | Contents |
| --- | --- | --- | --- |
| Root | Workspaces | `pages/Home.svelte` | Workspace card carousel: activate / open, create (blank / from open windows), manage |
| Root | Hotkeys | `pages/GlobalHotkeys.svelte` | Every keyboard hotkey, in three groups — Hide & show / Workspaces / Application — all global |
| Root | Global settings | `pages/GlobalScope.svelte` | A segmented control switches between Mouse & idle / Hiding / Power & Memory; edits `global_scope` |
| Root | Whitelist | `pages/Whitelist.svelte` | Which steps a program skips when hiding |
| Root | Power stats | `pages/Stats.svelte` | Running totals for freezing and efficiency mode |
| Root (footer) | About & Feedback | `pages/About.svelte` | Version, updates, announcements, feedback (convertible into a GitHub issue) |
| Root (footer) | General | `pages/Options.svelte` | Startup & permissions, language, tray & notifications, When hiding, logs, privacy, tools |
| Workspace | Overview | `pages/DeckHome.svelte` | Preview and in-place rename, direct hotkey, replace bindings with open windows, Custom settings, delete |
| Workspace | Bindings | `pages/Binding.svelte` | Window list + window/process rules |
| Workspace | Mouse & idle / Hiding / Power & Memory | `pages/DeckScope.svelte` | One-to-one with the three segments of Global settings |

The three segments of Global settings share their ids (`hotkeys` / `hide` / `power`) and the same block components (`sections/*`) with the three workspace pages: the Global settings page passes in `global_scope`, the workspace pages pass in the effective values spread out by `DeckScope.svelte`. Page ids drive search and navigation; renaming a page only changes its display string.

Inside the workspace level, the page header becomes the breadcrumb "Workspaces › {workspace name} ▾ › {page}" (`shell/DeckBar.svelte`): clicking "Workspaces" returns to the root level; clicking the workspace name switches to configuring another workspace on the same page; when the workspace being configured is not active, the breadcrumb is followed by "Not active" and an **Activate** button.

## The Workspaces page and the Overview

- **Workspaces page** (`pages/Home.svelte`): a card carousel focused on one workspace at a time. The bar underneath shows the active state, the direct hotkey, window / process counts and the number of Custom items. Button emphasis follows the active state: for a workspace that is not active the main button is **Activate** and the secondary one **Open**; for the active one the main button is **Open**. At the top right sit **+ New workspace ▾** (Blank workspace / From open windows) and **Manage** (`modals/DeckManager.svelte`: reordering and deleting).
- **Overview** (`pages/DeckHome.svelte`): preview and in-place rename, the direct hotkey (an embedded `HotkeyRecorder` whose `owner` is `deck:<id>`, so it takes part in duplicate checks), replacing bindings with open windows, Custom settings (reset one row or all to global, with undo), and deleting the workspace. The active state is shown only in the `DeckBar` header.
- Both pages draw the binding preview with `widgets/DeckPreview.svelte`; with nothing bound it shows **Choose windows to hide**, which goes straight to that workspace's Bindings page.
- The pure logic lives in `lib/domain/decks.js`: `nextDeckName` (the "Workspace {n}" name used when the name is left empty, skipping names already taken), `replaceSummary` (how many window / process rules a replace will remove) and `capturable` (windows that can be added: visible, titled, not ZoneDeck's own). Stateful operations are in `lib/stores/decks.svelte.js` (`addDeck`, `switchDeck`, `setDeckWindows`, `removeDeck`…); `switchDeck` writes the target workspace's rules and effective values to the top level and saves at once, and the core hands the windows over while handling `reload_config`.
- On the first run only the statistics consent dialog appears, not an announcement (`loadAnnouncements({ popNew: !analyticsUnanswered() })` in `App.svelte`).

## Custom badges

Each row on the three workspace pages maps to one or more per-workspace fields. The mapping is `rowFields` in `lib/domain/scopeView.js`, and tests reconcile it with `lib/domain/deckScopeFields.json` (the Rust `deck_scope!` is reconciled the same way).

- **Workspace level**: a row with a Custom value shows a "Custom" badge; while the row is hovered or focused, a "Reset to global" button appears beside it, with the global value as its title. Resetting shows a notice with "Undo", available for 6 seconds. A collapsed expander sums up its rows as "Custom inside: N".
- **Global settings**: the same spot shows "Custom in workspaces: N"; opening it lists each workspace's value, each with its own "Reset to global".
- **Accidental edits leave nothing behind**: within a single visit to a workspace page, if a row is set back to the value it had on entry and it followed Global settings on entry, its Custom value is dropped again (`settleChanges` in `lib/domain/scope.js`).

The badges are drawn by `widgets/OverrideBadge.svelte` (workspace level) and `widgets/OverriddenBy.svelte` (Global settings). Their state is injected by the hosting page through `provideOverrides` in `lib/stores/override.svelte.js`, and `SettingsCard` / `SettingsExpander` / `SettingsGroup` declare the fields behind a row with `field` or `fields`.

## Settings search

The title-bar search derives its entries from the string catalog (`lib/domain/search.js`) rather than a hand-written registry. A per-workspace setting lands on the matching segment of Global settings when searched from the root level, and on the matching page of the workspace being configured when searched from the workspace level. Each result names its destination with a level prefix (Global settings or the workspace name); choosing it switches level, scrolls to the item and highlights it.

## A frameless, self-drawn window

Tauri sets `decorations: false`, and the frontend draws the title bar:

- `data-tauri-drag-region` provides dragging and double-click maximise;
- Self-drawn minimise / maximise / close buttons;
- Eight-direction `startResizeDragging` resize zones at the edges (disabled automatically when maximised);
- Light / dark / follow-system themes (persisted in `localStorage`, with a `prefers-color-scheme` listener).

## Automatic saving

`App.svelte` uses `$effect` to deep-track any change to the configuration object (including `window_rules` / `process_rules`) and writes it to disk through `scheduleSave` (`lib/stores/save.svelte.js`, internally debounced) once you pause. Saving is not triggered during loading; auto-save is only "armed" after `loadAll` completes. The scheduling logic lives in `lib/domain/autosave.js`: consecutive changes coalesce into a single write, writes never run concurrently, and a change made while a write is in flight is written right after it completes.

A close request (title-bar button, Alt+F4) first flushes any unsaved changes before the window closes; if the write fails, the window stays open and an error dialog appears, and a second close attempt is not blocked.

After saving, the frontend tells the core to `reload_config` over IPC, and the core hot-reloads the configuration.

## Display language

Strings live in `src/locales/`, one flat key–value table per language; `lib/stores/i18n.svelte.js` handles lookup and language resolution.

```js
import { t } from "../../lib/stores/i18n.svelte.js";

t("common.close");                    // → Close
t("restore.frozen", { n: 3 });        // → Froze 3 processes
```

- `t()` reads the current language from `$state`, so calling it in a template re-renders automatically when the language changes — no manual subscription needed.
- **`zh-CN.js` is the source of truth**: add a string there first, then mirror it in `en.js` and `zh-TW.js`. `lib/stores/i18n.test.js` asserts that all three catalogs have identical key sets and placeholders, so a missing translation fails the tests.
- A missing key falls back to Simplified Chinese, and then to the key itself, which makes gaps obvious during development.
- The current language comes from `setting.language`; with `auto` it is inferred from `navigator.language`. `App.svelte` tracks that field with `$effect`, so a change swaps the strings immediately and also writes `<html lang>` (which affects font fallback and line breaking).
- The pure-logic modules in `lib/` (for example `domain/grouping.js`, `domain/search.js`, `ui/pointer.js`, `ui/theme.js`) also fetch strings through `t()`; since the default language is Simplified Chinese, their unit tests do not need to switch languages.

::: warning NO_TITLE is not a translatable string
`NO_TITLE` in `lib/domain/grouping.js` (`"无标题窗口"`) matches the core's `zonedeck_common::NO_TITLE`. It is a cross-process sentinel written into `config.json` and **must not be translated**; only the display swaps it for the current language via `t("common.noTitleWindow")`.
:::

## Markdown in announcements and release notes

The body text of announcements (both the list and the startup dialog) and of release notes is rendered as Markdown by `lib/ui/markdown.js` (a pure function, with `markdown.test.js`) and `components/widgets/Markdown.svelte` (styling + link interception). No third-party dependency is involved.

The supported subset covers the common GitHub-flavoured constructs: headings, bold / italic / strikethrough, inline code and fenced code blocks, ordered / unordered / task lists (nesting by indentation), blockquotes, horizontal rules, links and bare URLs. Soft line breaks inside a paragraph become `<br>`, as they do in GitHub comments. Tables, footnotes, inline HTML and syntax highlighting are **not** supported.

::: warning The body comes from a remote server and must be escaped first
Content returned by Verhub is untrusted. `renderMarkdown()` escapes `& < > "` across the whole input before assembling any tags, so every tag in the output is produced by the renderer itself and HTML in the source is only ever displayed literally; link targets are restricted to `http(s)` and `mailto`, and anything else (`javascript:`, `data:`, …) is kept as plain text. Do not work around either rule when changing this module.
:::

Two further trade-offs follow from the runtime environment:

- **Images degrade to links.** Tauri's CSP allows only `self` and `data:` for `img-src`, so remote images cannot load and `![]()` is always rendered as a link.
- **Links do not navigate the webview.** `Markdown.svelte` intercepts the click and hands the URL to `open_external` for the system browser — once the webview really navigates away, there is no way back to the settings window.

## Status polling without blocking the UI

- Status retrieval is merged into a **single `GetStatus`** pipe command and uses **fail-fast connections** (no retries).
- Tauri commands are made asynchronous with `spawn_blocking` to avoid blocking.
- The frontend polls the status every 2 seconds (paused while the page is hidden).
- When the core reports a `config_rev`, active workspace or auto-hide state that does not match the configuration the UI holds, and there are no unsaved changes, the whole configuration is reloaded (`needsReload` in `lib/domain/coreSync.js`). With unsaved changes, the save first compares `config_rev`; if it has moved on, the write is abandoned, the configuration is reloaded and the user is asked to redo the change.

## The frontend needs no dev server

In the final artefact the frontend is **embedded at build time** into `zonedeck-config.exe` and runs statically, with **no local server**.

- Working on the frontend UI: `pnpm run dev` previews it in a browser (`lib/ipc/mock.js` supplies mock data; hot reload).
- Verifying the Tauri integration: `pnpm run build`, then `cargo run -p zonedeck-config`.

## Examples of core interaction

- The core's tray "Window Recovery Tool" / "About" entries launch the settings window with an argument: on a cold start it is read from the launch arguments; when already running, the single-instance plugin delivers an event.
- On first start, if the core is not running, the settings window calls `startCore` automatically.
