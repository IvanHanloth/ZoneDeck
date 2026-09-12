---
title: 前端與設定介面
---

# 前端與設定介面

設定介面（`config.exe`）由 **Tauri 2（Rust 後端）+ Svelte 5（前端）** 構成。本章介紹其技術選型、結構與關鍵設計。

## 為什麼選擇 Svelte

設定介面是一個**表單密集型的小應用程式**，經過選型比較後採用 **Svelte 5 + Vite**：

- **雙向綁定是核心訴求**：Svelte 的 `bind:` 原生支援雙向綁定（React 無雙向綁定，需手寫受控元件；Vue 的 `v-model` 可用但執行階段更大）。
- **編譯期反應式、無虛擬 DOM**：建置產物僅約 80 KB（gzip 約 28 KB），契合本專案「體積極小」的目標。
- **Tauri 官方一等支援**。

## 前端工程結構

```
apps/config/ui/
├── src/
│   ├── App.svelte          頂層：導覽與頁首、頁面切換、自動儲存、啟動編排
│   ├── main.js             進入點（掛載前先套用一次佈景主題，避免閃爍）
│   ├── components/
│   │   ├── pages/          頁面，與導覽項目一一對應（見下表）
│   │   ├── sections/       全域設定與工作區頁共用的設定區塊（Hotkeys / Hide / Power），以及通用設定裡的 Tray
│   │   ├── widgets/        清單、選取器、快速鍵錄製器、單獨設定標記等
│   │   ├── modals/         各對話方塊（更新、公告、統計授權、視窗復原工具、管理工作區…）
│   │   ├── shell/          外殼：TitleBar、NavView、DeckBar（工作區層頁首）、StatusBar、Toast
│   │   └── fluent/         設計系統控制項（SettingsCard、SettingsExpander、SegmentedControl、Flyout…）
│   ├── lib/
│   │   ├── domain/         純邏輯，配 vitest：scope / scopeView（生效值與單獨設定）、search、hotkey、
│   │   │                   decks、coreSync、autosave、grouping、recorder、regexcheck、powerstats
│   │   ├── stores/         應用程式狀態（$state），按主題分：app、core、decks、editing、override、save、
│   │   │                   windows、i18n、toast、updates、telemetry、session、keylabels
│   │   ├── ui/             導覽清單、佈景主題、Markdown 算繪、對話方塊與清單的鍵盤處理、輸入修正等
│   │   ├── ipc/            Tauri 橋接；mock.js 只在瀏覽器預覽時提供資料
│   │   └── services/       verhub（更新／公告／意見回饋／開啟外部連結）、analytics（匿名統計）
│   └── locales/            三語文案 catalog（zh-CN.js / en.js / zh-TW.js）
├── vite.config.js
└── svelte.config.js
```

## 兩層導覽

介面分兩層，頁籤清單在 `lib/ui/nav.js`，兩層的頁面 id 互不重疊：

| 層 | 頁面 | 元件 | 內容 |
| --- | --- | --- | --- |
| 根層 | 工作區 | `pages/Home.svelte` | 工作區卡片輪播：啟用／開啟、新增（空白／從目前視窗）、管理 |
| 根層 | 快速鍵 | `pages/GlobalHotkeys.svelte` | 全部鍵盤快速鍵，分「隱藏與顯示／工作區／程式」三組，都是全域的 |
| 根層 | 全域設定 | `pages/GlobalScope.svelte` | 以分段控制項切換「滑鼠與閒置／隱藏設定／能效控制」，編輯 `global_scope` |
| 根層 | 白名單 | `pages/Whitelist.svelte` | 程式在隱藏時需要略過的功能 |
| 根層 | 能效統計 | `pages/Stats.svelte` | 凍結與效率模式的累計成效 |
| 根層（頁尾） | 關於與意見回饋 | `pages/About.svelte` | 版本、更新、公告、意見回饋（可轉為 GitHub Issue） |
| 根層（頁尾） | 通用設定 | `pages/Options.svelte` | 啟動與權限、語言、通知區域與系統通知、隱藏時、記錄檔、隱私、工具 |
| 工作區層 | 概覽 | `pages/DeckHome.svelte` | 預覽與就地重新命名、直達快速鍵、以目前視窗取代綁定、單獨設定的項目、刪除 |
| 工作區層 | 視窗綁定 | `pages/Binding.svelte` | 視窗清單 + 視窗／處理程序規則 |
| 工作區層 | 滑鼠與閒置／隱藏設定／能效控制 | `pages/DeckScope.svelte` | 與「全域設定」的三個分段一一對應 |

「全域設定」的三個分段與工作區層的三頁共用 id（`hotkeys` / `hide` / `power`）和同一套區塊元件（`sections/*`）：全域設定頁傳入 `global_scope`，工作區頁傳入由 `DeckScope.svelte` 攤開的生效值。頁面 id 是搜尋與跳轉的依據，改名只改顯示文案。

進入工作區層後，頁首換成麵包屑「工作區 › {工作區名稱} ▾ › {頁名}」（`shell/DeckBar.svelte`）：按「工作區」回到根層；按工作區名稱可以換成設定另一個工作區，停在同一頁；正在設定的工作區未啟用時，麵包屑後顯示「啟用」按鈕。

## 工作區頁與概覽

- **「工作區」頁**（`pages/Home.svelte`）：卡片輪播，每次聚焦一個工作區。底列顯示啟用狀態、直達快速鍵、視窗／處理程序數與單獨設定的項目數；按鈕層級隨啟用狀態變化，未啟用時主按鈕是「啟用」、次按鈕是「開啟」，已啟用時主按鈕是「開啟」。右上角是「+ 新增工作區 ▾」（空白工作區／從目前視窗新增）與「管理」（`modals/DeckManager.svelte`：排序與刪除）。
- **概覽**（`pages/DeckHome.svelte`）：預覽與就地重新命名、直達快速鍵（內嵌 `HotkeyRecorder`，`owner` 為 `deck:<id>`，參與查重）、以目前視窗取代綁定、單獨設定的項目（逐列或全部改回全域，可復原）、刪除工作區。啟用狀態只在頁首 `DeckBar` 顯示。
- 兩頁共用 `widgets/DeckPreview.svelte` 繪製綁定預覽；沒有綁定時顯示「選擇要一鍵隱藏的視窗」，直接進入該工作區的「視窗綁定」頁。
- 純邏輯在 `lib/domain/decks.js`：`nextDeckName`（名稱留空時產生「工作區 {n}」，略過已被佔用的名稱）、`replaceSummary`（取代前統計將移除的視窗／處理程序規則數）、`capturable`（可收錄的視窗：可見、有標題、不含 ZoneDeck 自己）。有狀態的操作在 `lib/stores/decks.svelte.js`（`addDeck`、`switchDeck`、`setDeckWindows`、`removeDeck` 等）；`switchDeck` 把目標工作區的規則與生效值寫到頂層並立即儲存，核心隨後在處理 `reload_config` 時交接視窗。
- 首次啟動只顯示匿名統計授權，不顯示公告（`App.svelte` 中的 `loadAnnouncements({ popNew: !analyticsUnanswered() })`）。

## 單獨設定的標記

工作區層三頁的每一列對應一個或幾個可單獨設定的欄位，對應關係在 `lib/domain/scopeView.js` 的 `rowFields`，它與 `lib/domain/deckScopeFields.json` 由測試對帳（Rust 端的 `deck_scope!` 同樣對帳）。

- **工作區層**：某列單獨設定後顯示「單獨設定」標記；滑鼠停留或焦點落在這一列時，標記旁出現「改回全域」，title 為全域值。改回後顯示帶「復原」的提示，6 秒內可復原。展開器收合時，頭部彙總「含 N 項單獨設定」。
- **全域設定**：同一位置顯示「N 個工作區單獨設定」，按開後列出各工作區的值，可逐一改回全域。
- **誤觸不留單獨設定**：同一次進入工作區頁時，某列被改回進入時的值，而它進入時本來跟隨全域，這項單獨設定會被撤掉（`lib/domain/scope.js` 的 `settleChanges`）。

標記由 `widgets/OverrideBadge.svelte`（工作區層）與 `widgets/OverriddenBy.svelte`（全域設定）繪製；狀態由所在頁面經 `lib/stores/override.svelte.js` 的 `provideOverrides` 注入，`SettingsCard`／`SettingsExpander`／`SettingsGroup` 以 `field` 或 `fields` 宣告本列對應的欄位。

## 設定搜尋

標題列的搜尋依文案 catalog 推導可搜尋的條目（`lib/domain/search.js`），不手寫登記。可單獨設定的設定項在根層落到「全域設定」的同名分段，在工作區層落到正在設定的工作區的對應頁；結果列寫出落點的層級前綴（「全域設定」或工作區名稱），選取後換層、捲動到該項並醒目提示。

## 無邊框自繪視窗

Tauri 設定 `decorations: false`，標題列由前端自繪：

- `data-tauri-drag-region` 實現拖曳、連按兩下最大化；
- 自繪最小化／最大化／關閉按鈕；
- 八向邊緣 `startResizeDragging` 縮放熱區（最大化時自動停用）；
- 淺色／深色／跟隨系統三態佈景主題（`localStorage` 保存 + `prefers-color-scheme` 監聽）。

## 設定自動儲存

`App.svelte` 中用 `$effect` 深度追蹤設定物件（含 `window_rules`／`process_rules`）的任何變化，停頓後經 `scheduleSave`（`lib/stores/save.svelte.js`，內部 debounce）自動寫入磁碟。載入階段不觸發儲存，`loadAll` 完成後才「啟用」自動儲存。排程邏輯在 `lib/domain/autosave.js`：連續變更合併為一次寫入，寫入互不並行，寫入途中的新變更在上一筆完成後補寫。

關窗請求（標題列按鈕、Alt+F4）會先把未寫入磁碟的變更寫完再關閉；寫入失敗時視窗保持開啟並彈出錯誤框，再次關閉不再阻攔。

儲存後前端透過 IPC 通知核心 `reload_config`，核心熱重新載入設定。

## 介面語言

文案集中在 `src/locales/`，每個語言一個扁平鍵值表；`lib/stores/i18n.svelte.js` 負責查表與語言解析。

```js
import { t } from "../../lib/stores/i18n.svelte.js";

t("common.close");                    // → 關閉
t("restore.frozen", { n: 3 });        // → 已凍結 3 個處理程序
```

- `t()` 讀取 `$state` 裡的目前語言，因此在範本中呼叫它即可在切換語言時自動重新算繪，不需手動訂閱。
- **`zh-CN.js` 是文案基準**：新增文案先寫它，再同步 `en.js` 與 `zh-TW.js`。`lib/stores/i18n.test.js` 會驗證三份 catalog 的鍵集與佔位符完全一致，漏譯即測試失敗。
- 缺少的鍵回落到簡體中文，仍缺少則傳回鍵本身，便於開發期發現漏譯。
- 目前語言取自 `setting.language`；`auto` 時按 `navigator.language` 推斷。`App.svelte` 用 `$effect` 追蹤該欄位，變更即時換文案，並同步寫 `<html lang>`（影響字型回落與斷行）。
- `lib/` 裡的純邏輯模組（如 `domain/grouping.js`、`domain/search.js`、`ui/pointer.js`、`ui/theme.js`）也經由 `t()` 取文案；因預設語言為簡體中文，它們的單元測試不需切換語言。

::: warning NO_TITLE 不是文案
`lib/domain/grouping.js` 的 `NO_TITLE`（`"无标题窗口"`）與核心 `zonedeck_common::NO_TITLE` 一致，是寫進 `config.json` 的跨處理程序哨兵值，**不可翻譯**；僅在顯示時用 `t("common.noTitleWindow")` 換成目前語言。
:::

## 公告與更新記錄的 Markdown 算繪

公告（清單與啟動對話方塊）與更新記錄的內文按 Markdown 算繪，由 `lib/ui/markdown.js`（純函式，配 `markdown.test.js`）與 `components/widgets/Markdown.svelte`（樣式 + 連結攔截）承擔，不引入第三方相依套件。

支援 GitHub 風格的常用子集：標題、粗體／斜體／刪除線、行內程式碼與圍籬程式碼區塊、有序／無序／工作清單（含縮排巢狀）、引用、分隔線、連結與裸連結。段落內的軟換行算繪成 `<br>`，與 GitHub 留言一致。**不支援**表格、註腳、行內 HTML 與語法醒目提示。

::: warning 內文來自遠端，算繪前必須逸出
Verhub 回傳的內容不可信。`renderMarkdown()` 先整體逸出 `& < > "` 再組標籤，輸出裡出現的標籤全部由算繪器自己產生，原始文字中的 HTML 只會作為字面值顯示；連結目標僅放行 `http(s)` 與 `mailto`，其餘（`javascript:`、`data:` 等）按純文字保留。改動該模組時勿繞過這兩條。
:::

另有兩處與執行環境相關的取捨：

- **圖片退化成連結**：Tauri 的 CSP 中 `img-src` 只允許 `self` 與 `data:`，遠端圖片載入不了，因此 `![]()` 一律算繪為連結。
- **連結不走 webview 導覽**：`Markdown.svelte` 攔截點擊並轉交 `open_external`，由系統瀏覽器開啟——webview 真的導覽走了就回不到設定介面。

## 狀態輪詢不卡介面

- 狀態取得合併為**單一 `GetStatus`** 管道命令，並使用**連線快速失敗**（不重試）。
- Tauri 命令用 `spawn_blocking` 非同步化，避免阻塞。
- 前端每 2 秒輪詢一次狀態（頁面不可見時暫停）。
- 核心回報的 `config_rev`、啟用工作區或自動隱藏與介面手上的設定對不上，且沒有未儲存的變更時，整份重新讀取設定（`lib/domain/coreSync.js` 的 `needsReload`）。有未儲存的變更時，儲存前先比對 `config_rev`，已變化就放棄這次寫入，重新讀取設定並提示使用者重做。

## 前端不相依於 dev server

最終產物中，前端在**編譯期被內嵌**進 `zonedeck-config.exe`，靜態執行，**不需要任何本機伺服器**。

- 開發前端 UI：`pnpm run dev` 在瀏覽器裡預覽（`lib/ipc/mock.js` 提供 mock 資料，熱重新載入）。
- 驗證 Tauri 整合：`pnpm run build` 後 `cargo run -p zonedeck-config`。

## 與核心的連動範例

- 核心通知區域的「視窗復原工具」／「關於」會帶參數開啟設定介面：冷啟動從啟動參數讀取，已執行時由單一執行個體外掛程式傳來事件。
- 首次啟動若核心未執行，設定介面會自動 `startCore` 啟動核心。
