---
title: 系統架構
---

# 系統架構

ZoneDeck v3 採用 **核心＋設定分離** 的**雙處理程序架構**，兩者透過**具名管道**通訊。本章介紹整體設計與工程結構。

## 雙處理程序總覽

```
┌────────────────────────────────────────────────────────────────┐
│ 使用者互動工作階段（Session 1+）                                 │
│                                                                  │
│  ┌──────────────────────────┐        ┌────────────────────────┐ │
│  │ ZoneDeck.exe（常駐）      │        │ config.exe             │ │
│  │ 純 Rust 原生，~350KB      │◀─IPC──▶│ Tauri（Rust + WebView）│ │
│  │ 隱藏的訊息視窗 + wndproc  │ 具名   │ 依需求開啟，關閉即結束 │ │
│  │                          │ 管道   │                        │ │
│  │ • RegisterHotKey 系統快速鍵        │ • 視窗綁定／快速鍵錄製 │ │
│  │ • WH_MOUSE_LL 滑鼠/四角   │        │ • 選項／關於／檢查更新 │ │
│  │ • GetLastInputInfo 閒置   │        │ • 提升權限／視窗復原   │ │
│  │ • 列舉/隱藏/顯示視窗       │        └────────────┬───────────┘ │
│  │ • Core Audio 靜音         │                     │ 讀寫         │
│  │ • NtSuspend 處理程序凍結   │        ┌────────────▼───────────┐ │
│  │ • 通知區域圖示／通知       │        │ config.json（資料目錄）    │
│  │ • 開機自動啟動（排程/登錄檔）        │ 核心收到 reload 後熱重新載入 │
│  └──────────────────────────┘        └────────────────────────┘ │
│         ▲ 隨登入自動啟動                                         │
└─────────┼────────────────────────────────────────────────────────┘
          │ 排程工作(登入觸發,最高權限) / 登錄檔 Run 回落
```

## 關鍵設計決策

### 核心必須執行在使用者互動工作階段

核心**不能**做成 Session 0 的 Windows 服務，否則無法列舉／隱藏使用者視窗、無法安裝掛鉤。因此核心以隨登入自動啟動的一般程式形式執行在使用者工作階段中。

### 處理程序間通訊（IPC）

- 使用具名管道 `\\.\pipe\zonedeck`，**一行一條 JSON**（`Command`／`Response`）。
- 設定儲存後，設定介面傳送 `reload_config`，核心**熱重新載入**並重新註冊快速鍵／掛鉤／計時器，**不需重新啟動核心**。
- 協定細節見 [IPC 協定](/zh-tw/dev/ipc-protocol)。

### 全部使用者模式監聽，不使用核心驅動程式

| 能力 | 使用的 API | 說明 |
| --- | --- | --- |
| 系統快速鍵 | `RegisterHotKey` | 最規範、完善的觸發方式 |
| 快速鍵走掛鉤 | `WH_KEYBOARD_LL` | 僅在有快速鍵開啟「低階鍵盤掛鉤」、或用了純修飾鍵／多主鍵組合時才安裝 |
| 滑鼠／四角 | `WH_MOUSE_LL` | 僅在啟用滑鼠／四角時才安裝 |
| 閒置偵測 | `GetLastInputInfo` | 不需常駐監聽鍵盤 |

不相依於任何核心驅動程式，降低誤判與安全風險。

### 權限模型

核心預設 `asInvoker`，**不強制 UAC**。僅以下兩項需要系統管理員，透過設定介面的「以系統管理員身分重新啟動核心」**依需求提升權限**：

- 增強凍結（`pssuspend64.exe`）；
- 排程工作最高權限自動啟動。

## 工程結構（Cargo workspace）

分五層，相依單向向下：**上層可以用下層，下層不認識上層**。

```
zonedeck-common ← zonedeck-domain ← zonedeck-platform ← zonedeck-picker

zonedeck-agent   → common, domain, platform            常駐核心（core.exe）
apps/config      → common, domain, platform, picker    設定程式（zonedeck-config.exe）
```

設定程式**不連結 agent**——常駐核心的訊息迴圈、掛鉤與狀態機不會被編進設定程式。
反過來 agent 也不連結 picker：視窗選取是設定介面上的操作，常駐核心用不著。

```
ZoneDeck/
├── Cargo.toml                      workspace（含 release profile 調校）
├── crates/
│   ├── common/                     資料與協定（無平台相依，可跨平台編譯）
│   │   └── src/
│   │       model.rs      WindowInfo / WindowRule / ProcessRule（serde 相容舊 config.json）
│   │       config/       設定的記憶體表示與讀寫，按主題分塊：
│   │                     hotkey（快速鍵組合與滑鼠觸發）/ tray（通知區域圖示外觀與點擊）
│   │                     setting（一般設定）/ deck（可單獨設定的欄位與覆寫）
│   │                     store（不可分割寫入、schema 遷移、毀損隔離）
│   │       matching.rs   視窗 / 處理程序規則與白名單比對
│   │       paths.rs      資料目錄定位（安裝版走 %APPDATA%，可攜版就地，見下）
│   │       ipc.rs        Command/Response 協定 + PipeClient 用戶端
│   │       i18n/         語言標籤與解析 + 文案目錄（catalog.rs）
│   │       logging.rs    分級檔案記錄（按日切割 + 等級過濾 + 去識別化 + panic 掛鉤）
│   │
│   ├── domain/                     純邏輯與連接埠（無平台相依，可脫離視窗工作階段測試）
│   │   └── src/
│   │       ports/        邏輯層向外界要求的能力，實作由平台層提供：
│   │                     WindowManager（列舉/隱藏/顯示）、Effects（靜音/凍結/暫停媒體）
│   │       hide/         隱藏選擇邏輯 + HideController（plan/commit 兩段式編排，
│   │                     含失效控制代碼修剪與還原前的視窗/處理程序身分驗證）；用例在 hide/tests.rs
│   │       recovery.rs   當機還原快照（意圖先行寫入 + 不可分割寫入，帶開機時刻與處理程序建立時刻）
│   │       stats.rs      能源效率統計的累計與節流寫入
│   │       hotkey.rs     快速鍵組合的解析、格式化與虛擬按鍵碼互轉
│   │       idle.rs       自動隱藏的判定規則（讀閒置時間見平台層）
│   │       gesture.rs    滑鼠按鍵與四角的綁定表：連按該觸發誰、要不要等更長的連按
│   │
│   ├── platform/                   Win32 轉接層：domain 連接埠的實作 + 系統設施
│   │   └── src/
│   │       window.rs     WindowManager 的 Win32 實作（列舉/隱藏/顯示/擺位）
│   │       effects.rs    Effects 的 Win32 實作（WinEffects）
│   │       effects_worker.rs  副作用專職執行緒（FIFO 佇列；訊息迴圈只做 SW_HIDE）
│   │       process/      freeze（NtSuspend + pssuspend64 增強凍結）/ efficiency（EcoQoS）
│   │                     / elevation（系統管理員偵測 + UAC 提升權限重啟）
│   │       media/        audio（Core Audio 工作階段靜音）/ session（SMTC 精確暫停）/ keys（媒體鍵）
│   │       input/        hooks（掛鉤專職執行緒）/ keyboard / mouse / modifiers / capture（按鍵錄製）/ release（隱藏前補發按鍵放開）/ breaks（解鎖、喚醒等中斷通知）
│   │       ui/           tray / tray_badge / app_icons / toast / float_window / monitor / icon
│   │       hotkey.rs     RegisterHotKey 註冊與佔用偵測（組合怎麼解析見 domain）
│   │       autostart.rs  開機自動啟動（排程工作 XML 含失敗自動重啟 + 登錄檔回退）
│   │       win_event.rs  SetWinEventHook 視窗事件追蹤（終結/顯示/改標題）
│   │       clock.rs / locale.rs / idle.rs   系統時間、UI 語言、閒置時間
│   │       logging.rs / i18n.rs             把系統時鐘與系統語言接到 common 上
│   │       single_instance.rs  具名 mutex 單一執行個體
│   │
│   ├── picker/                     覆蓋層視窗選取器
│   │   └── src/{lib,snapshot}.rs   設定程式的「綁定視窗」（Bind）與
│   │                               「檢查視窗」（Inspect）共用同一份實作
│   │
│   └── agent/                      常駐核心（bin：core.exe）
│       └── src/
│           main.rs       單一執行個體、記錄初始化、提升權限交接
│           ipc.rs        具名管道伺服端（建立失敗退避重試，不結束）
│           runtime/      代理視窗：AgentState 編排 + 訊息迴圈，方法按職責分塊：
│                         hotkeys（註冊與佔用記憶）/ decks（工作區切換與寄存）
│                         hide_flow（隱藏還原編排）/ capture（收錄視窗）
│                         tray_ui（圖示標記與通知）/ persist（寫入磁碟）
│                         commands（IPC 命令）/ menu / click / log_fmt
└── apps/config/                    設定介面（Tauri 2 + Svelte 5）
    ├── src-tauri/  Rust 後端 + tauri.conf.json + capabilities
    │   └── src/
    │       lib.rs        只做組裝：註冊命令、初始化記錄、啟動 Tauri
    │       paths.rs      本程式的目錄與檔案位置
    │       core_proc.rs  與核心處理程序的往來（拉起/重啟/結束/問狀態）
    │       commands/     介面能呼叫的命令，按主題分組：
    │                     config / windows / power / hotkeys / system / verhub / analytics
    │       verhub.rs     Verhub 用戶端（版本/公告/意見回饋/記錄/專案連結，基於 verhub-sdk）
    │       analytics.rs  匿名使用統計（事件名與屬性都有白名單，未授權前一位元組不採不寫）
    ├── ui/         前端原始碼（Vite + Svelte 5）
    │   └── src/
    │       components/  pages（路由頁）/ sections（跨頁重用的設定區塊）
    │                    widgets（清單、選取器、卡片）/ modals / shell（外殼）
    │                    fluent（設計系統控制項）
    │       lib/         ipc（Tauri 橋接 + 僅開發建置的 mock）
    │                    stores（應用程式狀態，按主題分：app/core/windows/save/
    │                            updates/telemetry/session/toast/decks…）
    │                    domain（純邏輯 + vitest 用例）/ ui（佈景主題、導覽、文字處理）
    │                    services（verhub、analytics）
    │       locales/     三語文案 catalog，以 zh-CN.js 為基準
    └── dist/       前端建置產物（gitignore；由 ui/ 經 vite build 產生）
```

::: tip 為什麼分成 common / domain / platform
`common` 與 `domain` 都不相依 Windows API：前者是資料與協定，後者是決策邏輯。
需要外界配合的地方走 `domain::ports` 裡的 trait，由 `platform` 提供 Win32 實作。

這樣帶來兩件事：隱藏、還原、工作區寄存這些邏輯能用假實作完整測試，不需要真實視窗工作階段；
設定程式也不必為了幾個工具函式把整個常駐核心連結進去。
:::

## 資料目錄

設定 `config.json`、記錄檔 `logs/`、復原檔 `recovery.json`、通知區域圖示紀錄 `tray_icons.json`、統計 `stats.json`、快取 `verhub_cache.json` 共處一個**資料目錄**，由 `crates/common/src/paths.rs` 定位。安裝版與可攜版分開對待：

| 情形 | 資料目錄 | `DataDirKind` |
| --- | --- | --- |
| 安裝版 | `%APPDATA%\ZoneDeck` | `Installed` |
| 可攜版，程式資料夾可寫入 | 程式資料夾 | `Portable` |
| 可攜版，程式資料夾寫不進去 | `%APPDATA%\ZoneDeck` | `PortableFallback` |

可攜版把資料留在程式資料夾，複製走整個資料夾就帶走了全部設定；安裝版則不能這麼做——安裝程式可以裝進 `Program Files`，那裡一般權限處理程序不可寫入，設定程式每次儲存都會得到 `os error 5`。

### 怎麼分辨是哪一種

看程式資料夾裡有沒有安裝痕跡（`paths::is_installed`）：

1. 安裝程式放的標記檔案 `installed.marker`（`[Files]` 裡裝，解除安裝時隨之移除）；
2. 解除安裝程式 `unins*.exe` —— 兜底，標記檔案被誤刪時仍認得出是安裝版，不至於把資料寫回 `Program Files`。序號隨重複安裝遞增，故按前綴比對。

::: warning 判據必須是檔案，不能是處理程序權限
核心可能以系統管理員身分執行、設定程式不會：核心在 `Program Files` 下寫得進去，設定程式寫不進去。若兩邊各按自己能否寫入來選資料夾，就會各讀一份設定，使用者改了設定卻不生效。看檔案則兩邊必然一致。也因此，安裝版根本不做可寫性探測——結果一樣是使用者資料夾。
:::

### 回退與移轉

可攜版探測到程式資料夾不可寫入時退回使用者資料夾，`kind` 記為 `PortableFallback`。核心把它寫進記錄檔，設定程式透過 `data_location` 命令讀到後彈出提示，說明這是權限問題以及怎麼改（見 `DataNoticeModal.svelte`）。程式功能不受影響。

用到使用者資料夾時，程式資料夾裡的 `config.json` 會搬過來：先複製，再盡力刪掉原檔案。目標已有設定就不動它——那是目前在用的一份，舊檔案不得覆蓋，也不去刪。刪不掉（沒有寫入權限、檔案被占用）就留在原處，反正不會再被讀到。

品牌改名（Boss Key → ZoneDeck）留下的舊資料同樣自動遷移：每次定位資料目錄時，`%APPDATA%\BossKey` 若還在而 `%APPDATA%\ZoneDeck` 尚不存在，就整體重新命名過去；舊資料夾被占用、重新命名失敗時退回只複製 `config.json` 與 `recovery.json`，殘餘交給解除安裝程式或 `cleanup.ps1`。舊記錄檔前綴 `BossKey-` 仍被保留天數清理與工作階段回溯識別（同日期時新前綴排前）。舊名稱註冊的開機自啟（`BossKeyAutostart` 排程工作、`Boss Key Application` 登錄值）由核心啟動時遷移：先按原權限偏好在新名稱下註冊成功，再清理舊殘留；安裝版升級時安裝程式須先刪掉舊看門狗工作才能替換檔案，刪除前會寫一個遷移標記（`HKCU\Software\ZoneDeck\MigrateAutostart`）供核心首啟接力。核心啟動前還會探測舊互斥體 `BossKey_SingleInstance_Mutex`：舊版核心仍在執行時彈窗提示並結束，避免雙實例以及從執行中的舊核心腳下搬走資料目錄。

::: tip 設定介面的瀏覽器資料另有一處
Tauri 按 `tauri.conf.json` 裡的 identifier 把 WebView2 使用者資料放在 `%LOCALAPPDATA%\cn.hanloth.zonedeck.config`，不在資料目錄裡，也不由 `paths.rs` 管。安裝程式的解除安裝程式與可攜版隨附的 `scripts/cleanup.ps1` 都會清理它。
:::

每次啟動的實際資料目錄與判定結果會寫進記錄檔的 `[START]` 標記，排查讀寫失敗先看它（路徑中的使用者目錄已去識別化為 `%USERPROFILE%`）。

## 工作區與設定分層

每個工作區是一組視窗／處理程序規則、一個直達快速鍵，以及它對全域設定的單獨設定。可單獨設定的欄位（`DeckScope`，共 15 個，清單見[設定檔欄位](/zh-tw/dev/config-reference#可單獨設定的欄位)）分三層存放：

| 層 | 位置 | 說明 |
| --- | --- | --- |
| 全域設定 | `global_scope` | 各工作區的預設值 |
| 單獨設定 | `decks[].overrides` | 稀疏存放，只記單獨設定的項目；沒記的項目跟隨全域，全域改了它也跟著變 |
| 生效副本 | 頂層 `setting` 中的這 15 個欄位，以及頂層 `window_rules`／`process_rules` | 全域設定疊上啟用工作區的單獨設定（`DeckOverrides::resolve`），規則取自啟用工作區 |

核心執行時只讀生效副本。`Config::normalize` 每次讀入都會重算它，所以手動修改頂層的這些欄位無效。快速鍵與其餘設定不在 `DeckScope` 裡，直接讀寫頂層，對所有工作區生效。設定介面的工作區頁把「全域 + 覆寫」攤開給控制項綁定，只把改動過的項目記回 `overrides`（`pages/DeckScope.svelte`、`lib/domain/scope.js`）。

### 切換工作區

通知區域選單、直達快速鍵與「循環切換工作區」都走 `switch_deck`（`crates/agent/src/runtime/decks.rs`）。啟用工作區的隱藏紀錄由 `HideController` 持有，其餘工作區的寄存在 `deck_stash` 裡，切換就是一次交接：

1. **收起啟用中的工作區**：它綁定的視窗還沒隱藏時，依它自己的設定隱藏一次（`Trigger::DeckSwitch`）。這次只取規則命中的視窗（`TargetMode::RulesOnly`）：不捎帶前景視窗，規則命中的設定視窗也會被剔除。隨後把整份隱藏紀錄寄存到它名下。
2. **換設定**：把目標工作區的規則與生效值裝到頂層，並與讀入時一樣正規化。
3. **復原目標工作區**：取出它上次寄存的隱藏紀錄，復原那些視窗。
4. **收尾**：寫入設定與 `recovery.json`，依新設定重新註冊快速鍵與掛鉤，對齊通知區域圖示；`notifications.deck_switch()` 為真時顯示切換通知。

在設定介面上按「啟用」時，介面儲存新的 `active_deck` 並傳送 `reload_config`；核心重新載入時發現啟用工作區變了，依同樣的順序交接（先收起原本的，再復原目標），只是不顯示通知。已刪除的工作區還寄存著的視窗，會在重新載入時由 `release_orphan_decks` 放回。

核心自己寫入設定時（切換工作區、在通知區域選單切換自動隱藏、收錄目前視窗、從目前視窗新增工作區），`Status.config_rev` 加 1，設定介面據此重新讀取設定，免得手上的舊副本覆寫核心寫入的內容，見 [IPC 協定](/zh-tw/dev/ipc-protocol)。

## 核心內部：Agent 訊息迴圈

`crates/agent/src/runtime/` 是核心的中樞：它建立一個**隱藏的訊息視窗**並執行 Windows 訊息迴圈，彙整以下事件來源：

- 快速鍵（`WM_HOTKEY`）；
- 滑鼠掛鉤（中鍵／側鍵／四角）；
- 具名管道伺服端（來自設定介面的命令）；
- 計時器（閒置偵測、狀態維護等）；
- 視窗事件（`SetWinEventHook`：頂層視窗銷毀／顯示／改標題）；
- 通知區域圖示互動。

訊息迴圈狀態由 `RefCell` 承載：通知區域／懸浮窗選單的強制回應迴圈（`TrackPopupMenu`）會重入 `wndproc`，重入期間的事件借用失敗即被安全丟棄，避免出現兩個可變參考的別名。IPC 執行緒建立具名管道失敗時按退避（1s → 5s → 30s）重試，不會結束。

### 低階輸入掛鉤不與訊息迴圈同執行緒

`WH_MOUSE_LL`／`WH_KEYBOARD_LL` 的回呼由**安裝執行緒的訊息幫浦**派送，且系統的輸入執行緒要等掛鉤鏈返回才繼續投遞事件。若與 agent 同執行緒，列舉視窗、寫入復原檔案、處理全系統視窗事件這類操作會直接拖慢全域滑鼠與鍵盤輸入，單次超過 `LowLevelHooksTimeout`（預設 300ms）時系統還會丟棄該事件。

故 `input_hooks.rs` 單獨啟動一條只跑訊息幫浦的執行緒承載這兩個掛鉤，執行緒優先權提到 above normal，回呼裡只做純記憶體判定與 `PostMessageW`（滑鼠移動這條最熱的路徑上不加鎖，取樣存在不可分割變數裡）。agent 執行緒透過一個僅訊息視窗向它同步下達裝卸請求，並依返回值決定是否回退（鍵盤掛鉤裝不上時，走掛鉤的快速鍵退化為 `RegisterHotKey`，`RegisterHotKey` 表達不了的組合則本次不生效）。

解鎖、睡眠喚醒、從安全桌面（UAC、Ctrl+Alt+Del）返回時，這條執行緒會重裝已裝的掛鉤，並依系統此刻的狀態重設修飾鍵與按住的鍵：期間的放開事件收不到，掛鉤也可能已被系統移除，而系統不會告知。通知由 `input/breaks.rs` 直接訂閱在掛鉤執行緒上，與按鍵回呼依序執行。

滑鼠掛鉤只數連按、判斷角落：每顆按鍵在連按判定時間內數到第幾下、游標進了哪個角，經 `WM_MOUSE_TRIGGER` 回報給 agent。觸發誰由 agent 查綁定表（`zonedeck_domain::gesture::GestureTable`，啟用工作區與每個視窗組各一套）決定：同一個手勢綁定給多個目標時全部觸發；同一顆按鍵還綁定著更長的連按時，短的先等一個連按判定時間，下一下來了就作廢。掛鉤只在有任何按鍵或角落綁定時才安裝。

agent 執行緒本身**不**提優先權：它做的是列舉／凍結／寫入磁碟這類重活，抬高只會從前景程式手裡搶 CPU。

視窗事件驅動隱藏紀錄的即時維護：被隱藏的視窗自行銷毀或被外部復原顯示時，紀錄即刻移除並寫入磁碟；標題變化同步進隱藏紀錄與精確視窗規則（僅記憶體，隨下次正常寫入時落盤），使「標題 + 處理程序路徑」的追溯與找回始終基於最新資訊。復原時若控制代碼已失效，還會按「處理程序路徑 + 標題」在目前不可見視窗中嘗試重新找回。

當觸發隱藏／顯示時，交由 `HideController` 編排，流程為「意圖先行」兩段式：`plan_hide` 算出執行計畫（剪掉失效紀錄、補齊 PID）→ 把計畫後的快照寫入 `recovery.json`（先寫入再動手，隱藏中途當機不丟紀錄）→ `commit_hide` 同步隱藏視窗（`SW_HIDE`），並把靜音／凍結／暫停媒體交給副作用專職執行緒（`effects_worker.rs`）按 FIFO 非同步執行——訊息迴圈不被慢操作（音訊列舉、pssuspend 等待）阻塞，快速鍵與介面保持回應。

佇列內的先後有講究：暫停媒體→靜音→靜置→凍結。凍結讓處理程序徹底停止回應訊息，隱藏若還沒在螢幕上畫完就凍結，被凍結的視窗會留下殘影；暫停命令同樣要有時間被目標程式處理掉。故凍結前統一靜置一次（`FREEZE_SETTLE_DELAY`，整批只等一次，沒有要凍結的處理程序就不等）。靜音不排在這道等待之後——它走音訊工作階段，與目標處理程序是否在跑無關。

暫停媒體分兩條路徑：先經 SMTC（`media.rs`）逐個工作階段下達明確的暫停命令，只動被隱藏處理程序自己的、且確實在播放的工作階段；比對不上的目標（沒註冊 SMTC 工作階段，或 AUMID 與映像路徑對不上）才回退全域媒體鍵，且仍要先確認這些目標在出聲——那個鍵是播放／暫停**切換**鍵，目標沒在播時發過去反而會把它切成播放。SMTC 的等待是無限阻塞的，故整個呼叫丟進暫時執行緒限時等待，逾時按「一個都沒暫停」處理，免得連累佇列後面排隊的解凍。

復原（顯示）時逐條校驗紀錄的有效性：控制代碼須仍存在且仍屬於當初的處理程序（`IsWindow` + PID 比對），凍結／效率模式紀錄須符合處理程序建立時刻——控制代碼與 PID 都會被系統回收重複使用，校驗不過的紀錄跳過並如實計入日誌。

靜音是例外，**不做存活校驗**：它波及的是同映像的全部工作階段，目標處理程序即使已經結束，同 exe 的其他工作階段仍得解除，故依紀錄裡的映像路徑找回。誤傷由 `audio.rs` 的逐工作階段記帳擋著——只有本程式真正從「非靜音」改成「靜音」的工作階段才會被解除，使用者自己在音量混音程式裡設的靜音原樣留著。效率模式同理記下原貌：處理程序原本就被明確設過 EcoQoS 的，撤銷時那份留著不動。復原時不發任何暫停／播放命令，本程式不替使用者決定要不要重新播放。

::: info 可測試性設計
`Effects` 被抽象為 trait，測試時可注入 mock，從而在不真正靜音／凍結系統的情況下驗證隱藏編排邏輯。同理 `WindowManager` 也是 trait。
:::

## 穩定性設計（當機自癒三層防線）

1. **當機記錄**：關鍵事件與 panic 寫入[資料目錄](#資料目錄)下的 `logs/ZoneDeck-YYYY-MM-DD.log`（按日切割，依 `log_retention_days` 保留，0 表示不記錄；依 `log_level` 過濾，預設只記 WARN 及以上，詳見[記錄分級與去識別化](#記錄分級與去識別化)）。
2. **當機復原**：隱藏動作執行前先把「將要隱藏／凍結／靜音什麼」寫入 `recovery.json`（tmp + rename 原子替換），每份紀錄連同它歸哪個工作區或視窗組一起寫入。異常結束後重新啟動走 `adopt_recovery` → `adopt_from`：逐筆核對控制代碼、PID、映像名稱與可見性，對得上的**繼續保持隱藏**（上一輪是核心被終止，使用者的隱藏意圖沒變），對不上的只捨棄紀錄並依 `notifications.on_recovery_mismatch` 通知使用者；某份紀錄裡一個視窗都沒接手成功時才解除凍結／取消靜音／撤銷它名下處理程序的效率模式。核對過的紀錄放回原來的工作區抽屜或視窗組，設了存取密碼的照樣要密碼才能放出；所屬的工作區或視窗組已被刪除的，以及舊格式檔案裡不分歸屬的紀錄，歸啟用工作區。快照帶開機時刻與處理程序建立時刻，跨重新開機的過期快照直接丟棄。
3. **監控程式**：排程工作 `RestartOnFailure`（當機後 1 分鐘內重新啟動，最多 3 次）。release 建置 `panic = "abort"`，panic 掛鉤寫完記錄後以非零碼結束，正好觸發排程工作重新啟動。

使用者視角的說明見 [視窗復原與當機自癒](/zh-tw/guide/recovery)。

### 隱藏其他程式的通知區域圖示

系統沒有列舉通知區域圖示的介面，`ui/app_icons/` 用兩種方式定位，結果合併後去除重複：

| 系統 | 定位方式 |
| --- | --- |
| Win11 22H2 起 | 登錄機碼 `HKCU\Control Panel\NotifyIconSettings` 記著各程式用過的圖示識別碼，搭配該程式此刻的視窗，用 `Shell_NotifyIconGetRect` 確認圖示存在 |
| Win10 與早期 Win11 | 通知區域仍是標準工具列控制項，用 `TB_GETBUTTON` 逐個讀出按鈕，附加資料裡有圖示的視窗與編號 |

隱藏用 `Shell_NotifyIconW(NIM_MODIFY)` 設 `NIS_HIDDEN`，圖示沒有被刪除，原程式仍可照常更新它。

核心不追蹤圖示是誰藏的：每次隱藏紀錄或設定變動，都從啟用工作區、各工作區抽屜與各視窗組的紀錄重新算出該藏的程式名單，交給專職執行緒對齊。工作列重建後重新對齊一遍。藏了哪些圖示先寫入 `tray_icons.json` 再動手，異常結束後下次啟動接手；紀錄帶開機時刻，重新開機後作廢。

## 記錄分級與去識別化

`crates/common/src/logging.rs` 提供 `debug`／`info`／`warn`／`error` 四級與兩條工作階段標記，寫入前統一去識別化。使用者在設定介面選擇的 `log_level` 是**記錄門檻**：低於它的記錄直接丟棄，預設 `warn` 即只留警告與錯誤。等級在 `reload_config` 時即時生效，無須重新啟動核心。

新增記錄時按下表歸類：

| 級別 | 收什麼 | 例子 |
| --- | --- | --- |
| `error` | 功能已不可用或資料有遺失風險，使用者需要知道 | 代理視窗建立失敗、設定解析失敗回退預設、復原檔寫入失敗 |
| `warn` | 降級但仍能用，或出現了使用者會察覺的異常 | 熱鍵註冊失敗、掛鉤安裝失敗、規則未比對到視窗、偵測到上次異常結束 |
| `info` | 每次執行至多一兩條的里程碑 | 更新後首次啟動並拉起設定程式 |
| `debug` | 逐次動作的流水與自癒過程，僅排查時才需要 | 每次隱藏／還原的明細、熱鍵註冊成功、通知區域圖示補掛 |

兩條**工作階段標記**不受等級過濾，每次執行各一條：`[START]` 記錄版本、設定 schema、生效等級與資料目錄，`[EXIT]` 記錄正常結束及其來由（關閉熱鍵／通知區域選單／設定程式下發／冒煙計時）。記錄檔末尾沒有 `[EXIT]` 即上次是當機或被強制結束；只有 `[START]` 能讓一段上傳上來的記錄說清楚它出自哪個版本。

隱藏與還原的記錄會帶上**觸發來源**（`Trigger`：熱鍵、滑鼠按鍵、四角、閒置、通知區域、懸浮視窗、設定程式）。使用者回報「視窗莫名其妙被隱藏」時，第一步就是分清是誰觸發的。

### 回報只取本次執行

`logging::latest_session` 從最近一個 `[START]` 起截到目前，跨零點時向前回溯一個記錄檔；設定程式的 `current_session_log` 命令即取這一段。不按固定末尾若干行取，是因為那樣既會混進上幾次執行的內容，又會漏掉本次執行開頭的版本與資料目錄。超出回報預算（[`verhub::LOG_EXCERPT_MAX`]）時保留首行與末尾，中間註明省略了多少行——首行是版本資訊，末尾是出錯現場，兩頭都不能丟。

::: warning 記錄檔可能被使用者上傳
設定介面的意見回饋功能會把記錄送往 Verhub，因此記錄裡**不得出現視窗標題**（可能是檔名、聊天對象、網頁標題），視窗一律以「處理程序名稱 + 控制代碼 + PID」指代，視窗規則以「序號 + 處理程序名稱」指代。使用者目錄由 `logging.rs` 統一替換為 `%USERPROFILE%`，無須各呼叫點自行處理。
:::

### error 資訊

- **對象**：出問題的路徑、PID、熱鍵、管道名稱等，路徑直接 `display()`（去識別化由記錄層負責）。
- **原因**：系統 API 用 `util::win_err`（訊息 + 十六進位錯誤碼），IO 與子處理程序錯誤直接帶 `{e}`。
- **後果**：哪個功能因此不可用、資料是否可能遺失，而不是只說「失敗」。
- **位置**：用 `log_error!`／`log_warn!` 巨集，自動附上 `檔案:行號`。

例：`重新加载配置失败，本次改动未生效，核心仍在用上一次加载的配置: <路徑> — <原因> (runtime/commands.rs:123)`。

## 介面語言

核心與設定程式共用 `crates/common` 的 `Lang`（`zh-CN`／`en`／`zh-TW`）與語言偏好解析，文案則各自維護：

| 位置 | 文案載體 | 說明 |
| --- | --- | --- |
| `crates/common/src/i18n/catalog.rs` | `Msg` 列舉 + 三語 `match` | 通知區域選單、通知、IPC 錯誤；`tf()` 負責 `{名字}` 佔位符替換 |
| `apps/config/ui/src/locales/*.js` | 扁平鍵值表 | 設定介面全部文案；`t(key, params)` 查表並替換佔位符 |

- 生效語言由 `setting.language` 決定：`auto` 時按系統顯示語言推斷（核心用 `GetUserDefaultLocaleName`，前端用 `navigator.language`），推斷不出回落到簡體中文。
- 設定介面儲存設定後會傳送 `reload_config`，核心據此同步語言，因此切換語言不需重新啟動任一處理程序。
- **記錄檔不參與 i18n**，一律使用簡體中文，以便跨語言排查問題。
- `NO_TITLE`（`"无标题窗口"`）是跨處理程序、寫進 `config.json` 的哨兵值，**不隨語言變化**，僅在顯示時翻譯。

## 前端架構

設定介面前端使用 Svelte 5 + Vite，採用無邊框自繪視窗、淺色深色佈景主題、設定自動儲存等設計。詳見 [前端與設定介面](/zh-tw/dev/frontend)。
