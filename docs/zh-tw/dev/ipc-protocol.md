---
title: IPC 協定
description: 設定介面與核心之間的具名管道協定：全部命令與回應、存取密碼的處理方式、監控停用的心跳，以及典型互動時序。
---

# IPC 協定

設定介面（`config.exe`）與常駐核心（`ZoneDeck.exe`）透過**具名管道**通訊。協定定義在 `crates/common/src/ipc.rs`，伺服器端在 `crates/agent/src/ipc.rs`，命令的執行在 `crates/agent/src/runtime/commands.rs`。

## 傳輸

- 管道名稱：`\\.\pipe\zonedeck`。
- 編碼：**一行一條 JSON**，以 `\n` 分隔。用戶端傳送一條 `Command`，伺服器端回一條 `Response`。
- 用戶端封裝為 `PipeClient`：預設帶重試（25 次、40 ms 間隔）；`.fast()` 為**快速失敗**模式（只嘗試一次），用於狀態輪詢等不希望阻塞的情境。
- 管道在兩次連線之間會短暫不存在，核心剛啟動時也還沒建好，連不上不等於核心沒在執行。設定介面查詢狀態時，連不上管道且單一執行個體 mutex（`CORE_MUTEX_NAME`）也沒有人持有，才判定核心未執行。
- 管道只允許目前使用者存取；核心以系統管理員身分執行時，一般權限的設定介面仍可連線。
- 命令由核心的訊息迴圈執行，超過 3 秒沒有結果時回 `Error`。

## Command（設定介面 → 核心）

序列化使用 `#[serde(tag = "cmd", rename_all = "snake_case")]`。

### 查詢

| 命令 | JSON | 作用 |
| --- | --- | --- |
| `GetStatus` | `{"cmd":"get_status"}` | 一次來回取回全部狀態，回 `Status` |
| `GetState` | `{"cmd":"get_state"}` | 只查隱藏狀態，回 `State` |
| `GetElevation` | `{"cmd":"get_elevation"}` | 只查是否為系統管理員，回 `Elevated` |
| `GetTemporaryWindows` | `{"cmd":"get_temporary_windows"}` | 取各工作區的[臨時視窗](/zh-tw/guide/workspaces#臨時視窗)，回 `TemporaryWindows` |

### 隱藏與切換

| 命令 | JSON | 作用 |
| --- | --- | --- |
| `Hide` | `{"cmd":"hide"}` | 隱藏目前工作區，以及跟隨隱藏快速鍵的視窗組 |
| `Show` | `{"cmd":"show"}` | 顯示 |
| `Toggle` | `{"cmd":"toggle"}` | 切換隱藏／顯示 |
| `SwitchDeck` | `{"cmd":"switch_deck","id":"deck-2"}` | 切換到指定工作區 |
| `CycleDeck` | `{"cmd":"cycle_deck"}` | 按清單順序切換到下一個工作區 |
| `ToggleSet` | `{"cmd":"toggle_set","id":"set-1"}` | 切換一個視窗組的隱藏／顯示，回 `HiddenSets` |
| `ReleaseWindows` | `{"cmd":"release_windows","hwnds":[..]}` | 視窗復原工具：恢復顯示指定控制代碼。在隱藏紀錄裡的視窗（含寄存在其他工作區與視窗組名下的）按整個處理程序釋放，連同解除凍結與取消靜音；紀錄外的控制代碼直接顯示 |
| `AdoptWindows` | `{"cmd":"adopt_windows","hwnds":[..]}` | 視窗復原工具：隱藏指定控制代碼並納入隱藏紀錄，從而受當機復原保護；不施加靜音、凍結、暫停播放與最小化 |

### 設定與控制

| 命令 | JSON | 作用 |
| --- | --- | --- |
| `ReloadConfig` | `{"cmd":"reload_config"}` | 重新讀取設定並熱重新載入：重新註冊快速鍵、裝卸掛鉤、重設計時器 |
| `SetAutostart` | `{"cmd":"set_autostart","enabled":true,"admin":false}` | 設定開機自動啟動。`admin` 為 `true` 時註冊最高權限的排程工作，僅在 `enabled` 為 `true` 時有意義 |
| `SetHotkeys` | `{"cmd":"set_hotkeys","enabled":false}` | 暫停／恢復快速鍵與滑鼠監控，見[監控停用與心跳](#監控停用與心跳) |
| `OpenSettings` | `{"cmd":"open_settings"}` | 開啟設定介面。核心已在執行時再次啟動 `ZoneDeck.exe`，新的處理程序發出這條命令後結束 |
| `ResetPowerStats` | `{"cmd":"reset_power_stats"}` | 把能效統計歸零。核心執行時必須走這裡，否則它記憶體裡的舊值會覆寫回檔案 |
| `Quit` | `{"cmd":"quit"}` | 結束核心。結束前復原全部隱藏的視窗 |
| `YieldToElevated` | `{"cmd":"yield_to_elevated"}` | 讓位給較晚啟動的系統管理員執行個體：沒有隱藏任何視窗且自己是一般權限時答應並結束，回 `Yielding` |

## Response（核心 → 設定介面）

序列化使用 `#[serde(tag = "type", rename_all = "snake_case")]`。

| 回應 | JSON | 說明 |
| --- | --- | --- |
| `Ok` | `{"type":"ok"}` | 命令成功、無額外資料 |
| `State` | `{"type":"state","hidden":true}` | 目前隱藏狀態 |
| `Elevated` | `{"type":"elevated","elevated":true}` | 是否為系統管理員 |
| `Status` | 見 [`Status` 的欄位](#status-的欄位) | 彙整狀態 |
| `AuthRequired` | `{"type":"auth_required"}` | 動作尚未執行，核心正在等使用者輸入存取密碼，見[存取密碼](#存取密碼) |
| `HiddenSets` | `{"type":"hidden_sets","ids":["set-1"]}` | 目前隱藏著的視窗組 |
| `Yielding` | `{"type":"yielding","accepted":true}` | 是否答應讓位 |
| `TemporaryWindows` | 見 [`TemporaryWindows` 的欄位](#temporarywindows-的欄位) | 各工作區的臨時視窗 |
| `Error` | `{"type":"error","message":".."}` | 錯誤訊息 |

::: info 錯誤訊息隨介面語言變化
`Error.message` 的文案取自核心的文案 catalog，隨 `setting.language` 變化。它是顯示給使用者的文字，**不要**當作穩定識別碼去做條件判斷。
:::

### `Status` 的欄位

```json
{
  "type": "status",
  "hidden": false,
  "elevated": false,
  "monitoring": true,
  "auto_hide_enabled": false,
  "active_deck": "default",
  "config_rev": 0,
  "hidden_sets": [],
  "auth_pending": false
}
```

| 欄位 | 型別 | 說明 |
| --- | --- | --- |
| `hidden` | bool | 主隱藏狀態：目前工作區或跟隨隱藏快速鍵的視窗組是否隱藏著 |
| `elevated` | bool | 核心是否以系統管理員身分執行 |
| `monitoring` | bool | 是否正在監聽快速鍵與滑鼠；被 `SetHotkeys` 停用時為 `false` |
| `auto_hide_enabled` | bool | 目前工作區的閒置自動隱藏是否開啟 |
| `active_deck` | string | 目前工作區的 id |
| `config_rev` | number | 核心自己寫入設定的次數，見下 |
| `hidden_sets` | string[] | 隱藏著的視窗組 id |
| `auth_pending` | bool | 是否正在等使用者輸入存取密碼 |

後五個欄位在缺少時取預設值，因此新版設定介面能讀舊版核心的回報。

### `config_rev` 與設定同步

核心在以下情況會自己寫 `config.json`，每寫一次 `config_rev` 加 1：切換工作區、在通知區域選單切換自動隱藏、收錄已開啟的視窗、從已開啟的視窗新增工作區、重新載入設定時把未經驗證的工作區切換改回原樣。核心每次啟動從 0 開始。

設定介面記下手上那份設定對應的值，並據此判斷：

1. 值變了，且沒有未儲存的變更：整份重新讀取設定。
2. 值變大，且有未儲存的變更：儲存前先比對，放棄這次寫入，重新讀取設定並提示使用者重做。
3. 值變小：核心重新啟動過，重新讀取磁碟上的設定對齊。

### `TemporaryWindows` 的欄位

```json
{
  "type": "temporary_windows",
  "groups": [
    {
      "deck_id": "default",
      "windows": [
        {"hwnd": 132456, "title": "..", "process": "notepad.exe", "path": "C:\\..", "visible": true}
      ]
    }
  ]
}
```

`groups` 只列出有臨時視窗的工作區，按設定中的順序排列。`visible` 為 `false` 表示該視窗正隨工作區隱藏。

## 存取密碼

工作區與視窗組可以設定[存取密碼](/zh-tw/guide/access-password)。要把設有密碼的視窗顯示出來時，核心不立即執行，而是傳回 `AuthRequired` 並向使用者要密碼；**驗證通過後由核心自己執行該動作**，用戶端不必重送命令。隱藏從不需要密碼。

| 命令 | 何時傳回 `AuthRequired` |
| --- | --- |
| `SwitchDeck`、`CycleDeck` | 目標工作區設有密碼 |
| `Show`、`Toggle` | 將要顯示的工作區或視窗組中有設密碼的 |
| `ToggleSet` | 顯示設有密碼的視窗組 |
| `ReleaseWindows` | 指定的視窗屬於設有密碼且隱藏著的工作區或視窗組 |
| `Quit` | 有設密碼的工作區或視窗組隱藏著 |
| `ReloadConfig` | 新設定把目前工作區換成了設有密碼的一個。其餘變更照常生效，切換暫緩，`active_deck` 寫回原值 |

同一時間只有一個待驗證的要求：

- 重複傳送同一條命令，原來的輸入框或監聽保持不變，再次傳回 `AuthRequired`。
- 隱藏、結束或另一個需要驗證的動作會取代它。
- 使用者取消、輸錯按鍵序列或逾時後，`auth_pending` 變回 `false`，動作不執行。

協定不傳輸密碼。密碼由核心的輸入框或鍵盤監聽直接接收，設定介面只透過 `auth_pending` 得知是否仍在等待。核心端的實作見[系統架構](/zh-tw/dev/architecture#存取密碼)。

## 監控停用與心跳

`SetHotkeys { enabled: false }` 用於設定介面在**錄製／偵錯快速鍵**時暫時停用核心監控，避免誤觸發。該停用**有狀態**，需持續心跳續期：

| 常數 | 值 | 含義 |
| --- | --- | --- |
| `SUSPEND_TIMEOUT_MS` | `15000` | 看門狗時長：超過這麼久沒收到心跳，核心自動恢復監控 |
| `SUSPEND_HEARTBEAT_MS` | `4000` | 設定介面重送心跳的建議間隔（須顯著小於逾時） |

::: info 為什麼要看門狗
若設定介面在停用監控期間當機／被強制結束，來不及傳送恢復命令，核心也會在逾時後**自動恢復監控**，不會讓使用者的快速鍵永久失效。
:::

## 典型互動時序

```
設定介面儲存設定 ──▶ reload_config ──▶ 核心熱重新載入 ──▶ ok
狀態輪詢（每 2s） ──▶ get_status(fast) ──▶ status{hidden,elevated,monitoring,config_rev,..}
進入按鍵選擇區 ──▶ set_hotkeys{false} + 定時心跳 ──▶ 核心暫停監控
離開／失去焦點 ──▶ set_hotkeys{true} ──▶ 核心恢復監控
```

切換到設有密碼的工作區：

```
設定介面                                核心                              使用者
   │ switch_deck{id}                     │                                 │
   ├────────────────────────────────────▶│ 目標設有密碼，不執行            │
   │◀──────────────────── auth_required ─┤ 跳出輸入框，或靜默監聽按鍵 ────▶│
   │                                     │                                 │
   │ get_status（每 600ms）              │                                 │
   ├────────────────────────────────────▶│                                 │
   │◀──────── status{auth_pending:true} ─┤                                 │
   │                                     │◀─────────────── 輸入正確的密碼 ─┤
   │                                     │ 收起原工作區，復原目標工作區    │
   │ get_status                          │                                 │
   ├────────────────────────────────────▶│                                 │
   │◀ status{auth_pending:false,         │                                 │
   │        active_deck:id,config_rev+1}─┤                                 │
```

結束核心時，設定介面每 250 ms 查詢一次狀態：管道連續 3 次連不上即視為已結束；`auth_pending` 連續 12 次為 `false` 而核心仍在執行，視為使用者取消。
