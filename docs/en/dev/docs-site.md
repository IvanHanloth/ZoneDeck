---
title: Docs site
description: How to maintain the ZoneDeck docs site, covering its folder structure, three languages, archived versions, search engine metadata, local preview, screenshots, deployment workflow and writing conventions.
---

# Docs site

This documentation site is built with **VitePress**. The source lives in the repository's `docs/` folder and is deployed to GitHub Pages automatically by GitHub Actions.

## Folder structure

```
docs/
├── .vitepress/
│   ├── config.mts        Site configuration (three locales: navigation, sidebar, theme)
│   ├── seo.ts            Canonical URL, hreflang, social cards and structured data for every page
│   ├── geo.ts            llms.txt and Markdown copies for AI search
│   └── theme/            Custom theme (component strings follow useData().lang)
├── public/               Static assets (images / icons, referenced from the root path; shared by all three languages)
├── index.md              Simplified Chinese home page (content lives in theme/components/home/)
├── guide/                Simplified Chinese user guide (for users)
├── dev/                  Simplified Chinese development docs (for developers)
├── changelog/            Changelog (generated dynamically from GitHub Releases)
├── boss-key.md           Page about the rename, so people searching for the old name find the new project
├── v2/                   Archived Boss-Key v2 user guide (Simplified Chinese only)
├── en/                   English, same structure as the root
│   ├── index.md
│   ├── guide/
│   ├── dev/
│   └── changelog/
└── zh-tw/                Traditional Chinese, same structure as the root
    ├── index.md
    ├── guide/
    ├── dev/
    └── changelog/
```

The two kinds of documentation live in the two main folders `guide/` and `dev/`, each with its own **top navigation entry** and **separate sidebar** configured in `config.mts`.

## Localization

The site uses VitePress [locales](https://vitepress.dev/guide/i18n) to provide three languages:

| Language | Path prefix | Folder |
| --- | --- | --- |
| 简体中文 | `/` (root) | `docs/` |
| English | `/en/` | `docs/en/` |
| 繁體中文 | `/zh-tw/` | `docs/zh-tw/` |

- **Simplified Chinese is the source of truth** and stays at the root path, so existing inbound links and SEO are unaffected. When adding or changing documentation, **write the Simplified Chinese first**, then mirror it in the other two languages.
- Each language has its own `nav`, `sidebar`, `editLink` and `footer` under `locales` in `config.mts`; sidebar links must carry the matching path prefix (for example `/en/guide/binding`).
- **Internal links must point to pages in the same language**, or readers are thrown out of their current language.
- The custom components under `.vitepress/theme/` (`StatusBar.vue`, `ReleaseMeta.vue`) read the current language from `useData().lang` to switch their strings; one component serves all three languages.

::: warning Changelog content is not translated
The version pages under `changelog/` are generated dynamically from GitHub Releases by `[version].paths.ts`. Their body is the release body (written in Simplified Chinese), shown as is in all three languages; only the page shell (title, "Downloads", publication date and so on) follows the language.
:::

## Docs for older versions

The version drop-down in the navigation bar leads to the docs for older versions. Only major versions are archived; differences within a major version are stated in the text (for example "since 4.0").

| Version | Address | Source |
| --- | --- | --- |
| v4 | `/guide/` | `docs/` on the current branch |
| v3 | `/v3/guide/` | Taken from the tag `v3.2.0` at build time; no copy is kept in the repository |
| v2 | `/v2/` | `docs/v2/`, compiled from the v2.1.0.0 README; excluded from the site search |

v3 is built separately by `scripts/docs-archive/build.mjs` and then placed in the `v3/` subfolder of the main site's output. `scripts/docs-archive/overlay/` wraps the original configuration and theme from the tag, and takes care of the subpath, the notice that these are docs for an older version, the version drop-down and `noindex` (so that old pages do not outrank the new ones in search results).

When releasing a new major version, add a `{ version, tag }` entry to `ARCHIVES` in `build.mjs`, then update `versionNav` in `config.mts` and the drop-down in `overlay/config.mts`.

::: info The tag is needed locally
Archiving relies on git tags; if they are missing, run `git fetch --tags` first. `pnpm docs:dev` does not build the archive, so choosing v3 in the drop-down gives a 404; use `pnpm docs:build` and then `pnpm docs:preview` to see it.
:::

## Search engines

- Every page sets `title` and `description` in its frontmatter; the latter appears in search results.
- The canonical URL and hreflang are generated for each page by `seo.ts`; there is no need to write them by hand.
- The project was originally called Boss-Key. The old name appears in the home page title, on `/boss-key` and in `alternateName` in the structured data; do not remove it when changing any of these.
- GitHub Pages does not support server-side redirects. When renaming a page, leave a redirect page at the old path; see `docs/promote/Boss-Key.md` for how to write one.

## AI search

At the end of the build, `geo.ts` generates the following from the doc sources. Nothing here is written by hand or committed:

| Address | Content |
| --- | --- |
| `/llms.txt` | Site index: a feature summary, plus the title, description and link of every page |
| `/llms-full.txt` | The full user guide |
| `/guide/faq.md` and so on | A single page as Markdown: the page path plus `.md`, or `index.md` for a section's home page |

The first two files also exist under `/en/` and `/zh-tw/`. Pages and their order come from the sidebar, and the summary comes from the first second-level heading of the [Introduction](/en/guide/), so a new page is included once it is in the sidebar.

- Each third-level heading on the FAQ page becomes a question and answer in the structured data. Phrase the heading the way users would search for it, and answer it in the first sentence.
- When a major feature is added or removed, update `FEATURES` in `seo.ts`.
- `pnpm docs:dev` does not generate these files; use `pnpm docs:build` to see them.

## Local preview

The documentation scripts are in the root `package.json`:

```bash
# Install dependencies
pnpm install

# Local development preview (hot reload)
pnpm docs:dev

# Production build (main site + archived versions)
pnpm docs:build

# Preview the production build
pnpm docs:preview
```

::: tip Build output is ignored
`docs/.vitepress/dist` and `docs/.vitepress/cache` are ignored in `.gitignore`; do not commit them.
:::

## Images and screenshots

- Put images in `docs/public/` and reference them from the **root path** in Markdown, for example `![The Bindings page](/static/v4/binding.png)`.
- UI screenshots are kept separately for each language: Simplified Chinese in `static/v4/`, English in `static/v4/en/` and Traditional Chinese in `static/v4/zh-tw/`, with the same file names.
- The site is deployed on a custom domain, so `base` is `/`. If it moved to a GitHub Pages project site (`/ZoneDeck/`), VitePress would add the prefix to `public` assets automatically, so Markdown never needs to write `base` by hand.

## VitePress features

The documentation uses VitePress [custom containers](https://vitepress.dev/guide/markdown#custom-containers) extensively; please stay consistent when writing:

```md
::: tip Tip
For extra advice and best practices.
:::

::: warning Warning
For potential risks and common mistakes.
:::

::: danger Danger
For destructive operations.
:::

::: info Info
Neutral additional information.
:::

::: details Expand
Secondary content, collapsed by default.
:::
```

## Deployment workflow

The documentation is deployed to GitHub Pages automatically by `.github/workflows/deploy-docs.yml`:

- **Automatic**: when a push to `main` touches `docs/**`, the related scripts, `package.json`, `pnpm-lock.yaml` or the workflow itself, and when a Release is published, edited or deleted.
- **Manual**: through `workflow_dispatch` on the GitHub Actions page.

The workflow runs `pnpm install` → i18n consistency check → regenerate `docs/public/releases.json` → `pnpm docs:build` → `pnpm docs:linkcheck` to check internal links and anchors → upload and deploy to Pages.

The build also generates `/sitemap.xml`, covering the pages in all three languages (except the redirect pages for old URLs under `promote/`). The site domain comes from `sitemap.hostname` in `config.mts`, and `docs/public/robots.txt` also contains the full sitemap address; update both if the domain changes.

## Writing conventions

- Use **professional, objective** descriptions.
- Always call the product **ZoneDeck** in user-facing text (never lowercase `zonedeck`).
- When adding a feature, also document it in the [user guide](/en/guide/) and, where needed, update [Configuration fields](/en/dev/config-reference).
- The user guide calls the resident process the "background service", as the UI does; the development docs may call it "the core".
- **Update all three languages together** when changing documentation (see [Localization](#localization)). Use Taiwanese terminology in Traditional Chinese; do not simply convert Simplified characters to Traditional ones.
