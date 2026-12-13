---
title: 前端與設定介面
description: 設定介面的前端工程結構：資料夾與元件清單、兩層導覽、視窗組重複使用工作區頁、新手引導、存取密碼、自動儲存與多語言。
---

# 前端與設定介面

設定介面（`config.exe`）由 **Tauri 2（Rust 後端）+ Svelte 5（前端）** 構成。本章介紹其技術選型、結構與關鍵設計。

## 為什麼選擇 Svelte

設定介面是一個**表單密集型的小應用程式**，採用 **Svelte 5 + Vite**：

- **雙向綁定是核心訴求**：Svelte 的 `bind:` 原生支援雙向綁定（React 無雙向綁定，需手寫受控元件；Vue 的 `v-model` 可用但執行階段更大）。
- **編譯期反應式、無虛擬 DOM**：執行階段小，適合內嵌進執行檔。
- **Tauri 官方一等支援**。

## 前端工程結構

```
apps/config/ui/
├── src/
│   ├── App.svelte          頂層：導覽與頁首、頁面切換、自動儲存、啟動編排
│   ├── main.js             進入點（掛載前先套用一次佈景主題，避免閃爍）
│   ├── components/
│   │   ├── pages/          頁面，與導覽項目對應（見下表）
│   │   ├── sections/       跨頁共用的設定區塊：Hotkeys / Hide / Power，以及通用設定裡的 Tray
│   │   ├── widgets/        清單、選取器、錄製器、單獨設定標記等
│   │   ├── modals/         各對話方塊
│   │   ├── onboarding/     新手引導：Onboarding、StepFrame 與 steps/
│   │   ├── shell/          外殼：TitleBar、NavView、DeckBar（工作區層頁首）、StatusBar、Toast、ResizeHandles
│   │   └── fluent/         設計系統控制項
│   ├── lib/
│   │   ├── domain/         純邏輯，配 vitest 案例
│   │   ├── stores/         應用程式狀態（$state），按主題分檔案
│   │   ├── ui/             導覽清單、佈景主題、視窗材質、Markdown 算繪、對話方塊與清單的鍵盤處理、輸入修正
│   │   ├── ipc/            Tauri 橋接；mock.js 只在瀏覽器預覽時提供資料
│   │   └── services/       verhub（更新／公告／意見回饋）、analytics（匿名統計）、links（隱私權聲明等連結）
│   └── locales/            三語文案 catalog（zh-CN.js / en.js / zh-TW.js）
├── vite.config.js
└── svelte.config.js
```

### 元件

| 資料夾 | 元件 |
| --- | --- |
| `widgets/` 綁定 | `BoundList`（已綁定的內容）、`WindowList`（開啟的視窗）、`ProgramOptions`（整個程式的比對細節）、`AlsoBoundIn`（還綁定在哪些組）、`SelectionTools`、`DeckPreview`、`SetGlyph` |
| `widgets/` 輸入 | `HotkeyRecorder`、`ModifierRecorder`、`KeySequence`（按鍵序列）、`MousePicker`、`CornerPicker`、`ScopeSelect`、`SearchBox` |
| `widgets/` 單獨設定 | `OverrideBadge`、`OverrideRevert`、`OverriddenBy` |
| `widgets/` 其他 | `GuardCard`（存取密碼）、`GuardMark`（鎖標記）、`WhitelistList`、`PowerStatsCard`、`Markdown` |
| `modals/` 工作區 | `DeckManager`（管理）、`PinnedWindows`（常駐視窗）、`GuardSetup`、`GuardVerify`、`BroadRegex`、`RestoreWindows` |
| `modals/` 更新與意見回饋 | `Update`、`Changelog`、`Announcement`、`AnnouncementList`、`Feedback`、`ErrorReport` |
| `modals/` 聲明 | `AnalyticsConsent`、`PrivacyNotice`、`DataNotice`（可攜版資料位置）、`License` |
| `fluent/` | `SettingsGroup`、`SettingsCard`、`SettingsExpander`、`ToggleSwitch`、`CheckBox`、`ComboBox`、`TextBox`、`SegmentedControl`、`Flyout`、`ListboxFlyout`、`ContentDialog`、`InfoBar` |

### `lib/` 模組

| 資料夾 | 模組 |
| --- | --- |
| `domain/` 工作區 | `decks`、`bindings`、`grouping`、`temporary`、`guard`、`scope`、`scopeView`、`gestures` |
| `domain/` 輸入 | `hotkey`、`capture`（獨佔鍵盤）、`recorder`（錄製狀態機）、`regexcheck` |
| `domain/` 其他 | `autosave`、`coreSync`、`search`、`powerstats`、`onboarding` 及各步驟的 `onboarding*` |
| `stores/` | `app`、`core`、`decks`、`editing`、`override`、`save`、`guard`、`temporary`、`windows`、`onboarding`、`i18n`、`keylabels`、`toast`、`updates`、`telemetry`、`session`、`backdrop` |

## 兩層導覽

介面分兩層，頁籤清單在 `lib/ui/nav.js`，兩層的頁面 id 互不重疊：

| 層 | 頁面 | 元件 | 內容 |
| --- | --- | --- | --- |
| 根層 | 工作區 | `pages/Home.svelte` | 工作區卡片輪播：切換、設定、新增、管理，以及常駐視窗 |
| 根層 | 視窗組 | `pages/Sets.svelte` | 視窗組清單，逐一顯示／隱藏，新增與管理 |
| 根層 | 快速鍵 | `pages/GlobalHotkeys.svelte` | 全部鍵盤快速鍵，都是全域的 |
| 根層 | 全域設定 | `pages/GlobalScope.svelte` | 以分段控制項切換「滑鼠與閒置／隱藏設定／能效控制」，編輯 `global_scope` |
| 根層 | 白名單 | `pages/Whitelist.svelte` | 程式在隱藏時需要略過的功能 |
| 根層 | 能效統計 | `pages/Stats.svelte` | 凍結與效率模式的累計成效 |
| 根層（頁尾） | 關於與意見回饋 | `pages/About.svelte` | 版本、更新、公告、意見回饋（可轉為 GitHub Issue） |
| 根層（頁尾） | 通用設定 | `pages/Options.svelte` | 啟動與權限、語言、按鍵、外觀、通知區域與系統通知、記錄檔、隱私、新手引導、工具 |
| 工作區層 | 概覽 | `pages/DeckHome.svelte` | 預覽與就地重新命名、直達快速鍵、臨時視窗、存取密碼、單獨設定的項目、刪除 |
| 工作區層 | 視窗綁定 | `pages/Binding.svelte` | 開啟的視窗與已綁定的內容，按程式組織 |
| 工作區層 | 滑鼠與閒置／隱藏設定／能效控制 | `pages/DeckScope.svelte` | 與「全域設定」的三個分段一一對應 |

「全域設定」的三個分段與工作區層的三頁共用 id（`hotkeys` / `hide` / `power`）和同一套區塊元件（`sections/*`）：全域設定頁傳入 `global_scope`，工作區頁傳入由 `DeckScope.svelte` 攤開的生效值。頁面 id 是搜尋與跳轉的依據，改名只改顯示文案。

進入工作區層後，頁首換成麵包屑「工作區 › {名稱} ▾ › {頁名}」（`shell/DeckBar.svelte`）：點「工作區」回到根層；點名稱可以換成設定另一個，停在同一頁。麵包屑後顯示狀態：目前工作區顯示「目前工作區」，其他工作區顯示「切換到此工作區」按鈕，視窗組顯示它的隱藏／顯示開關。

## 工作區頁與概覽

- **「工作區」頁**（`pages/Home.svelte`）：卡片輪播，每次聚焦一個工作區。「切換到此工作區」切換過去，「設定」進入工作區層。右上角是「新增工作區」（「空白工作區」／「從已開啟的視窗新增」）與「管理」（`modals/DeckManager.svelte`：排序與刪除）。
- **概覽**（`pages/DeckHome.svelte`）：預覽與就地重新命名、直達快速鍵（內嵌 `HotkeyRecorder`，`owner` 為 `deck:<id>`，參與查重）、以已開啟的視窗取代綁定、臨時視窗、存取密碼、單獨設定的項目（逐列或全部改回全域，可復原）、刪除。
- 兩頁共用 `widgets/DeckPreview.svelte` 繪製綁定預覽。
- 純邏輯在 `lib/domain/decks.js`：`nextDeckName`（名稱留空時產生預設名稱，略過已被佔用的）、`replaceSummary`（取代前統計將移除的規則數）、`capturable`（可收錄的視窗：可見、有標題、不含 ZoneDeck 自己）、`successorOf`（刪除目前工作區後切到哪一個）。有狀態的操作在 `lib/stores/decks.svelte.js`。
- 切換工作區時，把目標的規則與生效值寫到頂層並立即儲存，核心在處理 `reload_config` 時交接視窗；目標設有存取密碼時改發 `switch_deck`，由核心驗證後執行。
- **臨時視窗**：清單由核心經 `get_temporary_windows` 提供，介面可把其中的視窗綁定到此工作區，或設為常駐視窗（在所有工作區顯示）。

### 視窗組重複使用工作區頁

視窗組沒有單獨的一套頁面。`lib/stores/editing.svelte.js` 記錄正在設定的是哪一個，`editingKind()` 傳回它是工作區還是視窗組，工作區層的五頁據此增減內容：

| 位置 | 視窗組的差別 |
| --- | --- |
| 概覽 | 顯示「跟隨隱藏快速鍵與自動隱藏」，沒有臨時視窗與「新開的視窗歸入此工作區」 |
| 滑鼠與閒置 | 不跟隨全域設定，每項都是自己的值，不計入「單獨設定」 |
| 隱藏設定 | 沒有隱藏前景視窗、ZoneDeck 通知區域圖示與設定視窗三項 |
| 頁首 | 麵包屑從「視窗組」開始，右側是隱藏／顯示開關 |

「視窗組」頁的開關傳送 `toggle_set`，先更新介面再等核心回報；核心要求輸入密碼時還原開關並提示。

## 新手引導

`components/onboarding/Onboarding.svelte` 在啟動時按 `config.onboarding.pending` 決定是否開啟，開啟期間取代主介面。步驟清單在 `lib/domain/onboarding.js`：

| `pending` | 步驟 |
| --- | --- |
| `fresh` 全新安裝 | `Welcome` → `Bind` → `Try` → `Workspaces` → `Sets` → `Power` → `Done` |
| `upgrade` 從 v3.2.0 升級 | `Upgrade` → `Workspaces` → `Sets` → `Power` → `Done` |

- 每一步都直接修改真實設定，經自動儲存寫入磁碟；中途離開不會遺失已做的設定。
- 走完或跳過後寫入 `{"pending": "", "version": 1}`。在「通用設定」中可[重新開啟](/zh-tw/guide/options#重新開啟新手引導)。
- 匿名統計授權、隱私權聲明更新提示與新公告都等引導結束後再顯示。

## 存取密碼

| 位置 | 作用 |
| --- | --- |
| `widgets/GuardCard.svelte` | 概覽上的「存取密碼」卡片：設定、變更、關閉 |
| `modals/GuardSetup.svelte` | 選擇密碼或按鍵序列，輸入兩遍確認 |
| `modals/GuardVerify.svelte` | 變更、關閉密碼或刪除受保護的工作區與視窗組前，驗證原密碼 |
| `lib/stores/guard.svelte.js` | 驗證流程，以及等待核心驗證時的狀態 |

雜湊由 Tauri 後端的 `guard_create` 產生，`guard_verify` 驗證；輸入的內容不進入 store、記錄檔與統計。儲存時後端把新設定與磁碟上的比對，未經驗證就改動了密碼的，以 `guard_locked` 拒絕整次儲存，介面隨即從磁碟重新讀取設定。

切換工作區、顯示視窗組等動作的密碼由核心詢問，介面只提示並輪詢 `auth_pending`，見 [IPC 協定](/zh-tw/dev/ipc-protocol#存取密碼)。

## 單獨設定的標記

工作區層三頁的每一列對應一個或幾個可單獨設定的欄位，對應關係在 `lib/domain/scopeView.js` 的 `rowFields`，它與 `lib/domain/deckScopeFields.json` 由測試對帳（Rust 端的 `deck_scope!` 同樣對帳）。

- **工作區層**：某列單獨設定後顯示「單獨設定」標記（視窗組的滑鼠與閒置除外）；滑鼠停留或焦點落在這一列時，右側控制項前出現「改回全域」圖示按鈕，title 為全域值。改回後跳出帶「復原」的提示，6 秒內可復原。展開器收合時，頭部彙總「含 N 項單獨設定」。
- **全域設定**：列右側的控制項欄裡顯示「N 個工作區單獨設定」，點開後列出各工作區的值，可逐一改回全域。
- **改過即記錄**：改過的項目一律記為單獨設定，即使改成了與全域相同的值；只有「改回全域」才撤掉（`lib/domain/scope.js` 的 `syncScope`）。

標記由 `widgets/OverrideBadge.svelte`（工作區層）與 `widgets/OverriddenBy.svelte`（全域設定）繪製；狀態由所在頁面經 `lib/stores/override.svelte.js` 的 `provideOverrides` 注入，`SettingsCard`／`SettingsExpander`／`SettingsGroup` 以 `field` 或 `fields` 宣告本列對應的欄位。

## 設定搜尋

標題列的搜尋依文案 catalog 推導可搜尋的條目（`lib/domain/search.js`），不手寫登記。可單獨設定的設定項在根層落到「全域設定」的同名分段，在工作區層落到正在設定的工作區或視窗組的對應頁；連按判定等手勢機制只能在「全域設定」中設定，兩層都落到那裡。結果列寫出落點的層級前綴（「全域設定」或名稱），選取後換層、捲動到該項並醒目提示。

## 無邊框自繪視窗

Tauri 設定 `decorations: false`，標題列由前端自繪：

- `data-tauri-drag-region` 實現拖曳、連按兩下最大化；
- 自繪最小化／最大化／關閉按鈕；
- 八向邊緣 `startResizeDragging` 縮放熱區（`shell/ResizeHandles.svelte`，最大化時自動停用）；
- 視窗材質：Windows 11 上預設使用雲母效果，可在「通用設定」中關閉；不支援或關閉時使用不透明底色（`lib/ui/backdrop.js`，偏好存 `localStorage`）；
- 淺色／深色／跟隨系統三態佈景主題（`localStorage` 保存 + `prefers-color-scheme` 監聽）。

## 設定自動儲存

`App.svelte` 中用 `$effect` 深度追蹤設定物件（含 `window_rules`／`process_rules`）的任何變化，停頓後經 `scheduleSave`（`lib/stores/save.svelte.js`，內部 debounce）自動寫入磁碟。載入階段不觸發儲存，`loadAll` 完成後才啟用自動儲存。排程邏輯在 `lib/domain/autosave.js`：連續變更合併為一次寫入，寫入互不並行，寫入途中的新變更在上一筆完成後補寫。

關窗請求（標題列按鈕、Alt+F4）會先把未寫入磁碟的變更寫完再關閉；寫入失敗時視窗保持開啟並跳出錯誤框，再次關閉不再阻攔。

寫入磁碟由後端的 `save_config` 命令完成：正規化設定 → 檢查存取密碼 → 寫入磁碟 → 通知核心 `reload_config`。

## 介面語言

文案集中在 `src/locales/`，每個語言一個扁平鍵值表；`lib/stores/i18n.svelte.js` 負責查表與語言解析。

```js
import { t } from "../../lib/stores/i18n.svelte.js";

t("common.close");                    // → 關閉
t("restore.frozen", { n: 3 });        // → 已凍結 3 個處理程序
```

- `t()` 讀取 `$state` 裡的目前語言，因此在範本中呼叫它即可在切換語言時自動重新算繪，不需手動訂閱。
- **`zh-CN.js` 是文案基準**：新增文案先寫它，再同步 `en.js` 與 `zh-TW.js`。`lib/stores/i18n.test.js` 會驗證三份 catalog 的鍵集與佔位符完全一致，漏譯即測試失敗。
- 缺少的鍵退回簡體中文，仍缺少則傳回鍵本身，便於開發期發現漏譯。
- 目前語言取自 `setting.language`；`auto` 時按 `navigator.language` 推斷。`App.svelte` 用 `$effect` 追蹤該欄位，變更即時換文案，並同步寫 `<html lang>`（影響後備字型與斷行）。
- `lib/` 裡的純邏輯模組（如 `domain/grouping.js`、`domain/search.js`、`ui/pointer.js`、`ui/theme.js`）也經由 `t()` 取文案；因預設語言為簡體中文，它們的單元測試不需切換語言。

::: warning NO_TITLE 不是文案
`lib/domain/grouping.js` 的 `NO_TITLE`（`"无标题窗口"`）與核心 `zonedeck_common::NO_TITLE` 一致，是寫進 `config.json` 的跨處理程序哨兵值，**不可翻譯**；僅在顯示時用 `t("common.noTitleWindow")` 換成目前語言。
:::

## 公告與更新日誌的 Markdown 算繪

公告（清單與啟動對話方塊）與更新日誌的內文按 Markdown 算繪，由 `lib/ui/markdown.js`（純函式，配 `markdown.test.js`）與 `components/widgets/Markdown.svelte`（樣式 + 連結攔截）承擔，不引入第三方相依套件。

支援 GitHub 風格的常用子集：標題、粗體／斜體／刪除線、行內程式碼與圍籬程式碼區塊、有序／無序／工作清單（含縮排巢狀）、引用、分隔線、連結與裸連結。段落內的軟換行算繪成 `<br>`，與 GitHub 留言一致。**不支援**表格、註腳、行內 HTML 與語法醒目提示。

::: warning 內文來自遠端，算繪前必須逸出
Verhub 傳回的內容不可信。`renderMarkdown()` 先整體逸出 `& < > "` 再組標籤，輸出裡出現的標籤全部由算繪器自己產生，原始文字中的 HTML 只會作為字面值顯示；連結目標僅放行 `http(s)` 與 `mailto`，其餘（`javascript:`、`data:` 等）按純文字保留。改動該模組時勿繞過這兩條。
:::

另有兩處與執行環境相關的取捨：

- **圖片退化成連結**：Tauri 的 CSP 中 `img-src` 只允許 `self` 與 `data:`，遠端圖片載入不了，因此 `![]()` 一律算繪為連結。
- **連結不走 webview 導覽**：`Markdown.svelte` 攔截點擊並轉交 `open_external`，由系統瀏覽器開啟——webview 一旦導覽離開就回不到設定介面。

## 狀態輪詢不卡介面

- 狀態取得合併為**單一 `GetStatus`** 管道命令，並使用**連線快速失敗**（不重試）。
- Tauri 命令用 `spawn_blocking` 非同步化，避免阻塞。
- 前端每 2 秒輪詢一次狀態（頁面不可見時暫停）。
- 核心回報的 `config_rev`、目前工作區或自動隱藏與介面手上的設定對不上，且沒有未儲存的變更時，整份重新讀取設定（`lib/domain/coreSync.js` 的 `needsReload`）。有未儲存的變更時，儲存前先比對 `config_rev`，已變化就放棄這次寫入，重新讀取設定並提示使用者重做。

## 前端不依賴 dev server

最終產物中，前端在**編譯期被內嵌**進 `zonedeck-config.exe`，靜態執行，**不需要任何本機伺服器**。

- 開發前端 UI：`pnpm run dev` 在瀏覽器裡預覽（`lib/ipc/mock.js` 提供 mock 資料，熱重新載入）。
- 驗證 Tauri 整合：`pnpm run build` 後 `cargo run -p zonedeck-config`。

## 與核心的連動範例

- 核心通知區域選單的「視窗復原工具」與「關於」會帶參數啟動設定介面：冷啟動從啟動參數讀取，已執行時由單一執行個體外掛程式傳來事件。
- 啟動時若核心未執行，設定介面會自動啟動核心。
