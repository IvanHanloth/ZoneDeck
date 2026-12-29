---
title: 文件站維護
description: ZoneDeck 文件站的資料夾結構、多語言約定、舊版文件封存、搜尋引擎設定、螢幕截圖與部署流程。
---

# 文件站維護

本文件站基於 **VitePress** 建置，原始碼位於儲存庫的 `docs/` 資料夾，並透過 GitHub Actions 自動部署到 GitHub Pages。

## 資料夾結構

```
docs/
├── .vitepress/
│   ├── config.mts        站台設定（三語 locales：導覽、側邊欄、佈景主題）
│   ├── seo.ts            每頁的 canonical、hreflang、社群卡片與結構化資料
│   ├── geo.ts            給 AI 搜尋讀的 llms.txt 與 Markdown 副本
│   └── theme/            自訂佈景主題（元件文案隨 useData().lang 切換）
├── public/               靜態資源（圖片／圖示，按根路徑引用；三語共用）
├── index.md              簡體中文首頁（內容在 theme/components/home/）
├── guide/                簡體中文使用說明（面向使用者）
├── dev/                  簡體中文開發文件（面向開發者）
├── changelog/            更新日誌（由 GitHub Releases 動態產生）
├── boss-key.md           更名說明頁，供搜尋舊名的使用者找到新專案
├── v2/                   Boss-Key v2 使用說明封存（只有簡體中文）
├── en/                   英文，結構與根目錄一致
│   ├── index.md
│   ├── guide/
│   ├── dev/
│   └── changelog/
└── zh-tw/                繁體中文，結構與根目錄一致
    ├── index.md
    ├── guide/
    ├── dev/
    └── changelog/
```

兩類文件分別放在 `guide/` 與 `dev/` 兩個主資料夾下，並在 `config.mts` 中設定了各自的**頂部導覽入口**與**獨立側邊欄**。

## 多語言

站台用 VitePress 的 [locales](https://vitepress.dev/zh/guide/i18n) 提供三種語言：

| 語言 | 路徑前綴 | 資料夾 |
| --- | --- | --- |
| 简体中文 | `/`（root） | `docs/` |
| English | `/en/` | `docs/en/` |
| 繁體中文 | `/zh-tw/` | `docs/zh-tw/` |

- **簡體中文是內容基準**，且留在根路徑，因此既有外部連結與 SEO 不受影響。新增或修改文件時**先寫簡體中文**，再同步另外兩種語言。
- 每種語言在 `config.mts` 的 `locales` 下有自己的 `nav`、`sidebar`、`editLink`、`footer`；側邊欄連結必須帶各自的路徑前綴（如 `/en/guide/binding`）。
- 文件內的**站內連結要指向同語言頁面**，否則讀者會被跳出目前語言。
- `.vitepress/theme/` 下的自訂元件（`StatusBar.vue`、`ReleaseMeta.vue`）透過 `useData().lang` 取目前語言切換文案，三語共用同一份元件。

::: warning 更新日誌內容不翻譯
`changelog/` 的版本頁由 `[version].paths.ts` 從 GitHub Releases 動態產生，內文即 Release body（以簡體中文撰寫），三種語言下都按原文顯示；僅頁面外殼（標題、「下載」、發布時間等）隨語言切換。
:::

## 舊版文件

導覽列的版本下拉選單可以切到舊版文件。只按大版本封存，同一大版本內的差異直接寫在內文裡（如「4.0 起」）。

| 版本 | 位址 | 來源 |
| --- | --- | --- |
| v4 | `/guide/` | 目前分支的 `docs/` |
| v3 | `/v3/guide/` | 建置時從標籤 `v3.2.0` 取出，不在儲存庫裡留副本 |
| v2 | `/v2/` | `docs/v2/`，依據 v2.1.0.0 的 README 整理，不進站內搜尋 |

v3 由 `scripts/docs-archive/build.mjs` 單獨建置後放進主站產物的 `v3/` 子資料夾。`scripts/docs-archive/overlay/` 包在標籤裡的原設定與原佈景主題外面，負責子路徑、「舊版文件」提示、版本下拉選單，以及 `noindex`（避免舊版頁面在搜尋結果裡蓋過新版）。

發布新的大版本時，在 `build.mjs` 的 `ARCHIVES` 裡加一條 `{ version, tag }`，再更新 `config.mts` 的 `versionNav` 與 `overlay/config.mts` 裡的下拉選單。

::: info 本機需要標籤
封存依賴 git 標籤，缺少時先執行 `git fetch --tags`。`pnpm docs:dev` 不建置封存，點下拉選單裡的 v3 會是 404，用 `pnpm docs:build` 加 `pnpm docs:preview` 檢視。
:::

## 搜尋引擎

- 每頁在 frontmatter 寫 `title` 與 `description`，後者會出現在搜尋結果裡。
- canonical、hreflang 由 `seo.ts` 按頁面自動產生，不用手寫。
- 專案原名 Boss-Key。舊名寫在首頁標題、`/boss-key` 與結構化資料的 `alternateName` 裡，改動這幾處時不要刪掉。
- GitHub Pages 不支援伺服器端重新導向。頁面改名時在舊路徑留一個跳轉頁，寫法見 `docs/promote/Boss-Key.md`。

## AI 搜尋

建置結束時，`geo.ts` 從文件原始檔產生以下內容，不用手寫，也不提交：

| 網址 | 內容 |
| --- | --- |
| `/llms.txt` | 網站索引：功能摘要，以及每頁的標題、說明與連結 |
| `/llms-full.txt` | 使用說明全文 |
| `/guide/faq.md` 等 | 單頁 Markdown，網址為頁面路徑加 `.md`，欄目首頁為 `index.md` |

英文與繁體中文的前兩個檔案在 `/en/`、`/zh-tw/` 下。頁面與順序取自側邊欄，功能摘要取自[簡介](/zh-tw/guide/)的第一個二級標題，新增頁面加進側邊欄即會收錄。

- 常見問題頁的每個三級標題會成為結構化資料裡的一問一答。標題寫成使用者會搜尋的問法，內文第一句直接給出答案。
- 增減主要功能時，同步更新 `seo.ts` 的 `FEATURES`。
- `pnpm docs:dev` 不產生這些檔案，用 `pnpm docs:build` 查看。

## 本機預覽

文件相關的指令碼在根 `package.json` 中：

```bash
# 安裝相依套件
pnpm install

# 本機開發預覽（熱重新載入）
pnpm docs:dev

# 生產建置（主站 + 舊版封存）
pnpm docs:build

# 預覽生產建置產物
pnpm docs:preview
```

::: tip 建置產物已忽略
`docs/.vitepress/dist` 與 `docs/.vitepress/cache` 已在 `.gitignore` 中忽略，不要提交。
:::

## 圖片與螢幕截圖

- 將圖片放入 `docs/public/`，在 Markdown 中以**根路徑**引用，例如 `![視窗綁定頁](/static/v4/binding.png)`。
- 介面螢幕截圖按語言分開：簡中在 `static/v4/`，英文在 `static/v4/en/`，繁中在 `static/v4/zh-tw/`，檔名相同。
- 站台部署在自訂網域下，`base` 為 `/`。若改為 GitHub Pages 專案站台（`/ZoneDeck/`），VitePress 會自動為 `public` 資源補上前綴，Markdown 裡始終不需手寫 `base`。

## VitePress 特性

文件中廣泛使用了 VitePress 的[容器提示框](https://vitepress.dev/zh/guide/markdown#custom-containers)，撰寫時請保持一致：

```md
::: tip 提示
用於補充建議、最佳做法。
:::

::: warning 注意
用於提醒潛在風險／易錯點。
:::

::: danger 危險
用於強調破壞性操作。
:::

::: info 資訊
中性的補充說明。
:::

::: details 展開檢視
預設摺疊的次要內容。
:::
```

## 部署工作流程

文件透過 `.github/workflows/deploy-docs.yml` 自動部署到 GitHub Pages：

- **自動觸發**：推送到 `main` 且改動涉及 `docs/**`、相關指令碼、`package.json`、`pnpm-lock.yaml` 或工作流程本身；Release 發布、編輯或刪除時也會觸發。
- **手動觸發**：在 GitHub Actions 頁面透過 `workflow_dispatch` 手動執行。

工作流程執行 `pnpm install` → i18n 一致性檢查 → 重新產生 `docs/public/releases.json` → `pnpm docs:build` → `pnpm docs:linkcheck` 檢查站內連結與錨點 → 上傳並部署到 Pages。

建置時會一併產生 `/sitemap.xml`，收錄三種語言的頁面（`promote/` 下的舊網址跳轉頁除外）；站台網域由 `config.mts` 的 `sitemap.hostname` 指定。`docs/public/robots.txt` 中也寫有 sitemap 的完整網址，更換網域時兩處需同步修改。

## 撰寫約定

- 使用**專業、客觀**的描述。
- 面向使用者處統一稱 **ZoneDeck**（不使用小寫 `zonedeck`）。
- 每新增一個功能，請同時在 [使用說明](/zh-tw/guide/) 補充對應說明，並在需要時更新 [設定檔欄位](/zh-tw/dev/config-reference)。
- 使用說明稱常駐處理程序為「背景服務」，與介面一致；開發文件可稱「核心」。
- 改動文件時**三種語言一併更新**（見[多語言](#多語言)）；繁體中文請使用台灣用語，不要只做簡繁字形轉換。
