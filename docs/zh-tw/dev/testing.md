---
title: 測試策略
description: ZoneDeck 的測試分層與執行方式：各 crate 的單元測試與整合測試、前端 vitest 案例，以及撰寫測試的約定。
---

# 測試策略

ZoneDeck 涵蓋了從純邏輯單元測試到系統層級整合測試的多層測試。CI 在 PR 與推送時執行全部測試，只改動 `docs/` 的提交除外。

## 執行測試

```bash
# 全部 Rust 測試
cargo test --workspace

# 前端單元測試
pnpm --dir apps/config/ui test
```

::: warning 平台層並行測試可能因 COM 當機
`zonedeck-platform` 的部分測試涉及 COM（如靜音鏈路）初始化，多執行緒並行執行可能當機。遇到此類問題時改用單執行緒：

```bash
cargo test -p zonedeck-platform -- --test-threads=1
```
:::

## Rust 測試涵蓋範圍

### `zonedeck-common`

模型／設定／比對／協定的**純邏輯單元測試**，以及設定檔讀寫的整合測試（`crates/common/tests/`）。例如：

- 設定解析與預設值、舊設定移轉（扁平綁定 → 視窗規則、舊滑鼠開關 → 連按觸發，v3.2.0 的綁定 → 視窗組）；
- 可單獨設定的欄位清單與前端的 `deckScopeFields.json` 對帳；
- `PID` 大寫欄位相容、正規表示式規則來回序列化；
- 連按次數／連按時間的範圍限制；
- 協定 `Command`／`Response` 的 round-trip 與 snake_case 標籤；
- 語言標籤解析與偏好正規化（`zh-Hant` → `zh-TW`、無翻譯的語言退回 `auto` 等）；
- 資料目錄定位與移轉（可攜版就地／安裝版走使用者資料夾／不可寫入時回退並報明原因／標記檔案與解除安裝程式的辨識／舊設定搬過去、原檔案刪不掉、目標已有設定不覆蓋）；
- 設定寫入的原子性（寫入失敗不截斷原檔案、不留暫存檔，錯誤訊息帶路徑）。

### `zonedeck-domain`

隱藏與復原的編排、當機復原快照、手勢綁定表、快速鍵解析、能效統計與用量計數。視窗與副作用都用 mock 注入（`WindowManager`、`Effects`），不需要真實視窗工作階段。

### `zonedeck-platform`

Win32 配接器的測試，多為建立真實資源來回驗證：

| 領域 | 測試內容 |
| --- | --- |
| 視窗列舉／隱藏／顯示 | 建立真實視窗來回 |
| 快速鍵攔截 | 鍵盤掛鉤判定的純邏輯：修飾鍵完全吻合、長按只觸發一次、按下被吞則放開也吞 |
| 單一執行個體互斥 | 具名 mutex |
| 處理程序凍結／效率模式 | 真實子處理程序暫停與恢復、效率模式來回 |
| 靜音 | Core Audio COM 鏈路；工作階段比對與記帳判定 |
| 媒體暫停 | SMTC 的 AUMID 與映像路徑比對 |
| 開機自動啟動 | 登錄檔機碼邏輯 + 真實 `schtasks` 接受工作 XML |
| 圖示編碼 | CRC32／Adler-32／base64 已知向量 + PNG 結構解析 + 真實 explorer.exe 提取 |
| 通知 | 通知區域圖示不顯示時仍能跳出通知 |

::: info 受限環境說明
`schtasks` 相關的開機自動啟動整合測試在受限／無權限的 CI 或沙箱環境中可能失敗，這屬於環境限制而非功能迴歸。本機具備權限時應能通過。
:::

### `zonedeck-picker`

視窗擷取與視窗檢查器：目標視窗的篩選、資訊面板的擺放位置，以及視窗太小時各行的取捨順序。

### `zonedeck-agent`

整合測試在 `crates/agent/tests/`，用 `PipeClient` 驅動真實的核心，公共設施在 `tests/support/`：

| 檔案 | 測試內容 |
| --- | --- |
| `agent_ipc` | 命令收發與狀態查詢 |
| `agent_recovery` | 當機復原：接管、核對與捨棄隱藏紀錄 |
| `agent_deck_switch`、`agent_deck_drawers`、`agent_deck_dormant_show` | 工作區切換與隱藏紀錄的寄存 |
| `agent_sets`、`agent_set_events` | 視窗組的隱藏、顯示與視窗歸屬 |
| `agent_temporary_windows` | 臨時視窗的歸入與切換 |
| `agent_guard` | 存取密碼：各入口的驗證、取消、取代與防繞過 |
| `agent_gestures`、`agent_mouse_hook_log` | 滑鼠、四角與閒置觸發 |
| `agent_hotkey_duplicates` | 重複快速鍵的處理 |
| `agent_window_tracking` | 視窗銷毀、外部復原與標題變化 |
| `agent_tray_clicks`、`agent_tray_sync`、`agent_tray_toggle`、`agent_app_icons` | 通知區域圖示 |
| `agent_power_stats` | 能效統計的寫入磁碟與歸零 |
| `agent_scope_migration` | 設定移轉後的寫回 |
| `agent_tool_alignment` | 視窗復原工具隱藏、釋放視窗時，核心紀錄與復原檔案同步更新 |

## 前端測試（vitest）

前端把純邏輯抽到 `apps/config/ui/src/lib/`，測試檔案與被測模組同資料夾、同名，後綴為 `.test.js`：

| 資料夾 | 涵蓋內容 |
| --- | --- |
| `lib/domain/` | 快速鍵解析與錄製、綁定與分組、工作區與視窗組、單獨設定、臨時視窗、存取密碼、新手引導流程、自動儲存、設定搜尋、能效換算 |
| `lib/stores/` | 語言解析，以及三份 catalog 的鍵集與佔位符對齊（`i18n.test.js`）等 |
| `lib/ui/` | 佈景主題、視窗材質、Markdown 算繪與逸出、對話方塊與清單的鍵盤處理、輸入修正 |
| `lib/services/` | 更新與公告等伺服器端資料的處理 |

UI 元件（`components/`）保持薄邏輯，主要複雜度都下沉到可測試的 `lib/`。

## 撰寫測試的約定

- **純邏輯優先單元測試**：任何可抽成純函式的邏輯都應放入 `common` 或前端 `lib/` 並做單元測試。
- **系統行為整合測試**：涉及視窗／COM／管道等，建立真實資源來回驗證，必要時用 mock（`Effects`／`WindowManager` trait）隔離副作用。
- 提交前請確保本機測試通過，具體見 [貢獻指南](/zh-tw/dev/contributing#提交前檢查清單)。
