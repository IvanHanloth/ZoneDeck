---
title: 文档站维护
description: ZoneDeck 文档站的目录结构、多语言约定、旧版文档归档、搜索引擎设置、截图与部署流程。
---

# 文档站维护

本文档站基于 **VitePress** 构建，源码位于仓库的 `docs/` 目录，并通过 GitHub Actions 自动部署到 GitHub Pages。

## 目录结构

```
docs/
├── .vitepress/
│   ├── config.mts        站点配置（三语 locales：导航、侧边栏、主题）
│   ├── seo.ts            每页的 canonical、hreflang、社交卡片与结构化数据
│   ├── geo.ts            给 AI 搜索读的 llms.txt 与 Markdown 副本
│   └── theme/            自定义主题（组件文案随 useData().lang 切换）
├── public/               静态资源（图片 / 图标，按根路径引用；三语共用）
├── index.md              简体中文首页（内容在 theme/components/home/）
├── guide/                简体中文使用文档（面向用户）
├── dev/                  简体中文开发文档（面向开发者）
├── changelog/            更新日志（由 GitHub Releases 动态生成）
├── boss-key.md           更名说明页，供搜索旧名的用户找到新项目
├── v2/                   Boss-Key v2 使用文档归档（只有简体中文）
├── en/                   英文，结构与根目录一致
│   ├── index.md
│   ├── guide/
│   ├── dev/
│   └── changelog/
└── zh-tw/                繁体中文，结构与根目录一致
    ├── index.md
    ├── guide/
    ├── dev/
    └── changelog/
```

两类文档分别放在 `guide/` 与 `dev/` 两个主目录下，并在 `config.mts` 中配置了各自的**顶部导航入口**与**独立侧边栏**。

## 多语言

站点用 VitePress 的 [locales](https://vitepress.dev/zh/guide/i18n) 提供三种语言：

| 语言 | 路径前缀 | 目录 |
| --- | --- | --- |
| 简体中文 | `/`（root） | `docs/` |
| English | `/en/` | `docs/en/` |
| 繁體中文 | `/zh-tw/` | `docs/zh-tw/` |

- **简体中文是内容基准**，且留在根路径，因此既有外链与 SEO 不受影响。新增或修改文档时**先写简体中文**，再同步另外两种语言。
- 每种语言在 `config.mts` 的 `locales` 下有自己的 `nav`、`sidebar`、`editLink`、`footer`；侧边栏链接必须带各自的路径前缀（如 `/en/guide/binding`）。
- 文档内的**站内链接要指向同语言页面**，否则读者会被跳出当前语言。
- `.vitepress/theme/` 下的自定义组件（`StatusBar.vue`、`ReleaseMeta.vue`）通过 `useData().lang` 取当前语言切换文案，三语共用同一份组件。

::: warning 更新日志内容不翻译
`changelog/` 的版本页由 `[version].paths.ts` 从 GitHub Releases 动态生成，正文即 Release body（简体中文撰写），三种语言下都按原文显示；仅页面外壳（标题、"下载"、发布时间等）随语言切换。
:::

## 旧版文档

导航栏的版本下拉可以切到旧版文档。只按大版本归档，同一大版本内的差异直接写在正文里（如「4.0 起」）。

| 版本 | 地址 | 来源 |
| --- | --- | --- |
| v4 | `/guide/` | 当前分支的 `docs/` |
| v3 | `/v3/guide/` | 构建时从标签 `v3.2.0` 取出，不在仓库里留副本 |
| v2 | `/v2/` | `docs/v2/`，依据 v2.1.0.0 的 README 整理，不进站内搜索 |

v3 由 `scripts/docs-archive/build.mjs` 单独构建后放进主站产物的 `v3/` 子目录。`scripts/docs-archive/overlay/` 包在标签里的原配置与原主题外面，负责子路径、「旧版文档」提示、版本下拉，以及 `noindex`（避免旧版页面在搜索结果里盖过新版）。

发布新的大版本时，在 `build.mjs` 的 `ARCHIVES` 里加一条 `{ version, tag }`，再更新 `config.mts` 的 `versionNav` 与 `overlay/config.mts` 里的下拉。

::: info 本地需要标签
归档依赖 git 标签，缺少时先运行 `git fetch --tags`。`pnpm docs:dev` 不构建归档，点下拉里的 v3 会是 404，用 `pnpm docs:build` 加 `pnpm docs:preview` 查看。
:::

## 搜索引擎

- 每页在 frontmatter 写 `title` 与 `description`，后者会出现在搜索结果里。
- canonical、hreflang 由 `seo.ts` 按页面自动生成，不用手写。
- 项目原名 Boss-Key。旧名写在首页标题、`/boss-key` 与结构化数据的 `alternateName` 里，改动这几处时不要删掉。
- GitHub Pages 不支持服务端跳转。页面改名时在旧路径留一个跳转页，写法见 `docs/promote/Boss-Key.md`。

## AI 搜索

构建结束时，`geo.ts` 从文档源文件生成以下内容，不用手写，也不提交：

| 地址 | 内容 |
| --- | --- |
| `/llms.txt` | 站点索引：功能摘要，以及每页的标题、说明与链接 |
| `/llms-full.txt` | 使用文档全文 |
| `/guide/faq.md` 等 | 单页 Markdown，地址为页面路径加 `.md`，栏目首页为 `index.md` |

英文与繁体中文的前两个文件在 `/en/`、`/zh-tw/` 下。页面与顺序取自侧边栏，功能摘要取自[简介](/guide/)的第一个二级标题，新增页面加进侧边栏即会收录。

- 常见问题页的每个三级标题会成为结构化数据里的一问一答。标题写成用户会搜的问法，正文第一句直接给出答案。
- 增减主要功能时，同步更新 `seo.ts` 的 `FEATURES`。
- `pnpm docs:dev` 不生成这些文件，用 `pnpm docs:build` 查看。

## 本地预览

文档相关的脚本在根 `package.json` 中：

```bash
# 安装依赖
pnpm install

# 本地开发预览（热重载）
pnpm docs:dev

# 生产构建（主站 + 旧版归档）
pnpm docs:build

# 预览生产构建产物
pnpm docs:preview
```

::: tip 构建产物已忽略
`docs/.vitepress/dist` 与 `docs/.vitepress/cache` 已在 `.gitignore` 中忽略，不要提交。
:::

## 图片与截图

- 将图片放入 `docs/public/`，在 Markdown 中以**根路径**引用，例如 `![窗口绑定页](/static/v4/binding.png)`。
- 界面截图按语言分开：简中在 `static/v4/`，英文在 `static/v4/en/`，繁中在 `static/v4/zh-tw/`，文件名相同。
- 站点部署在自定义域名下，`base` 为 `/`。若改为 GitHub Pages 项目站点（`/ZoneDeck/`），VitePress 会自动为 `public` 资源补上前缀，Markdown 里始终无需手写 `base`。

## VitePress 特性

文档中广泛使用了 VitePress 的[容器提示框](https://vitepress.dev/zh/guide/markdown#custom-containers)，编写时请保持一致：

```md
::: tip 提示
用于补充建议、最佳实践。
:::

::: warning 注意
用于提醒潜在风险 / 易错点。
:::

::: danger 危险
用于强调破坏性操作。
:::

::: info 信息
中性的补充说明。
:::

::: details 展开查看
默认折叠的次要内容。
:::
```

## 部署工作流

文档通过 `.github/workflows/deploy-docs.yml` 自动部署到 GitHub Pages：

- **自动触发**：推送到 `main` 且改动涉及 `docs/**`、相关脚本、`package.json`、`pnpm-lock.yaml` 或工作流本身；Release 发布、编辑或删除时也会触发。
- **手动触发**：在 GitHub Actions 页面通过 `workflow_dispatch` 手动运行。

工作流执行 `pnpm install` → i18n 一致性检查 → 重新生成 `docs/public/releases.json` → `pnpm docs:build` → `pnpm docs:linkcheck` 检查站内链接与锚点 → 上传并部署到 Pages。

构建时会一并生成 `/sitemap.xml`，收录三种语言的页面（`promote/` 下的旧网址跳转页除外）；站点域名由 `config.mts` 的 `sitemap.hostname` 指定。`docs/public/robots.txt` 中也写有 sitemap 的完整地址，更换域名时两处需同步修改。

## 写作约定

- 使用**专业、客观**的描述。
- 面向用户处统一称 **ZoneDeck**（不使用小写 `zonedeck`）。
- 每新增一个功能，请同时在 [使用文档](/guide/) 补充对应说明，并在需要时更新 [配置文件字段](/dev/config-reference)。
- 使用文档称常驻进程为「后台服务」，与界面一致；开发文档可称「核心」。
- 改动文档时**三种语言一并更新**（见[多语言](#多语言)）；繁体中文请使用台湾用语，不要只做简繁字形转换。
