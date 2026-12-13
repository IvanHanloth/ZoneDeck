---
title: 設定檔欄位
---

# 設定檔欄位參考

ZoneDeck 的設定儲存在 `config.json` 中，可攜版存在程式資料夾，安裝版存在 `%APPDATA%\ZoneDeck`，詳見[資料目錄](/zh-tw/dev/architecture#資料目錄)。位置變動時舊設定會自動移轉過去。舊版設定可直接讀入，移轉規則見[相容與移轉](#相容與移轉)。首次執行若不存在則使用預設值。欄位定義見 `crates/common/src/config/` 與 `crates/common/src/model.rs`。

::: tip 一般不需手動修改
設定由設定介面自動讀寫並儲存，通常不需手動編輯。本頁面向需要理解欄位含義的開發者。
:::

## 頂層結構

| 欄位 | 型別 | 說明 |
| --- | --- | --- |
| `version` | string | 設定 schema 版本，結構變動時才動；目前為 `v3.3.2.0` |
| `app_version` | string | 上次執行過的**程式**版本；與目前程式版本不符即「更新後首次啟動」，核心據此自動開啟設定介面。預設留空 |
| `hotkey` | object | 鍵盤快速鍵，全部為全域設定，見下 |
| `setting` | object | 主要設定，見下；其中 22 個欄位是啟用工作區的生效值 |
| `notifications` | object | 通知開關，見下 |
| `verhub` | object | 更新／公告相關，見下 |
| `decks` | object[] | 工作區清單，至少有一個，見[工作區](#工作區) |
| `sets` | object[] | 視窗組清單，結構同 `decks[]`，各自獨立顯示／隱藏；手勢見[視窗組的手勢](#視窗組的手勢) |
| `active_deck` | string | 目前啟用的工作區 id |
| `global_scope` | object | 全域設定：可單獨設定的 22 個欄位的預設值 |
| `window_rules` | object[] | 視窗規則（細粒度）；啟用工作區規則的鏡像，手動修改無效 |
| `process_rules` | object[] | 處理程序規則（粗粒度）；同上 |
| `whitelist` | object[] | 白名單：逐處理程序宣告略過隱藏／凍結／靜音 |
| `onboarding` | object | 新手引導待辦，見下 |
| `history` | number[] | 已淘汰：讀入後清空，不再寫出 |
| `frozen_pids` | number[] | 已淘汰：同上 |
| `hide_binding` | object[] | *v2 版*扁平綁定，僅用於移轉，移轉後清空、不再寫回 |

## 工作區

設定分三層存放，分別對應介面上的「全域設定」、各工作區的「單獨設定」與實際生效的值：

| 層 | 欄位 | 說明 |
| --- | --- | --- |
| 全域設定 | `global_scope` | 可單獨設定的 22 個欄位的預設值 |
| 單獨設定 | `decks[].overrides` | 某個工作區對全域設定的覆寫，只寫出單獨設定的項目 |
| 生效值 | 頂層 `setting` 中的這 22 個欄位；頂層 `window_rules`／`process_rules` | 全域設定疊上啟用工作區的單獨設定，規則取自啟用工作區；核心執行時只讀這一層 |

::: warning 頂層的生效值手動修改無效
每次讀入設定都會依 `global_scope` 與啟用工作區的 `overrides` 重算頂層的這 22 個欄位，並以啟用工作區的規則覆寫頂層規則。要手動修改，請改 `global_scope`、`decks[].overrides` 或 `decks[].window_rules`／`process_rules`。
:::

快速鍵（`hotkey`）與 `setting` 的其餘欄位是全域的，直接讀寫頂層，對所有工作區生效。使用者角度的說明見[工作區](/zh-tw/guide/workspaces)，核心如何切換見[系統架構](/zh-tw/dev/architecture#工作區與設定分層)。

### `decks[]`

| 欄位 | 型別 | 預設 | 說明 |
| --- | --- | --- | --- |
| `id` | string | | 穩定識別碼，供 `active_deck` 引用；為空或重複時，讀入會補發 `deck-{n}` 形式的 id |
| `name` | string | `""` | 顯示名稱；為空時介面與核心依目前語言產生預設名稱 |
| `hotkey` | string | `""` | 直達快速鍵，按下即切換到該工作區；所有工作區的直達快速鍵同時註冊。空字串為未設定 |
| `window_rules` | object[] | `[]` | 該工作區的視窗規則，欄位見[視窗規則](#window-rules-視窗規則) |
| `process_rules` | object[] | `[]` | 該工作區的處理程序規則，欄位見[處理程序規則](#process-rules-處理程序規則) |
| `overrides` | object | `{}` | 單獨設定的項目，見下 |
| `order` | number | `0` | 清單順序，小的在前；讀入時依它排序並重新編為 0、1、2… |

`active_deck` 指向不存在的工作區時，讀入會改為第一個工作區；沒有 `decks` 的舊設定見[相容與移轉](#相容與移轉)。

### `decks[].overrides`

稀疏存放：只寫出單獨設定的項目，鍵不存在或為 `null` 即跟隨全域設定，全域設定改了它也跟著變。可用的鍵就是下面 22 個欄位，取值與 `setting` 中的同名欄位相同。新值恰好等於全域設定時仍記為單獨設定；要讓某項重新跟隨全域，刪掉這個鍵即可。

### 可單獨設定的欄位

共 22 個，全部取自 `setting`，與 `crates/common/src/config/deck.rs` 的 `deck_scope!` 及 `apps/config/ui/src/lib/domain/deckScopeFields.json` 一致：

| 介面頁面 | 欄位 |
| --- | --- |
| 隱藏設定 | `mute_after_hide`、`send_before_hide`、`resume_media_after_show`、`minimize_before_hide`、`hide_current`、`hide_icon_after_hide`、`hide_config_after_hide`、`hide_app_tray_icons` |
| 能效控制 | `freeze_after_hide`、`enhanced_freeze`、`power_scope`、`efficiency_after_hide`、`efficiency_scope`、`trim_memory_after_freeze` |
| 滑鼠與閒置 | `mouse_enabled`、`mouse`、`corners_enabled`、`top_left_hide`、`top_right_hide`、`bottom_left_hide`、`bottom_right_hide`、`auto_hide_enabled`、`auto_hide_time` |

滑鼠按鍵（`mouse`）與四角（四個 `*_hide`）的綁定隨工作區變化；`mouse_enabled`、`corners_enabled` 是整個通道的開關，關掉時綁定視同未設定。連按判定時間（`multi_click_ms`）、按鍵復原（`allow_click_restore`）、僅快速移動（`corner_fast_only`）與角落復原（`allow_move_restore`）是全域的，所有工作區與視窗組共用。

### 視窗組的手勢

視窗組（`sets[]`）與工作區結構相同，也有 `overrides`，但 `hide_current`、`hide_icon_after_hide`、`hide_config_after_hide` 對它沒有意義，讀入時捨棄；手勢**不跟隨全域設定**：讀入時每個視窗組的 `mouse_enabled`、`mouse`、`corners_enabled`、四個 `*_hide`、`auto_hide_enabled`、`auto_hide_time` 一律寫成明確的值，缺少的以「關」補上（`auto_hide_time` 取 `global_scope` 的值）。新建的視窗組因此沒有任何手勢。

- 視窗組的滑鼠按鍵與四角只切換它自己，效果同它的直達快速鍵：顯示著就隱藏；隱藏著時，按鍵復原／角落復原開著才顯示出來。
- 視窗組的閒置自動隱藏只隱藏它自己，依它自己的閒置時間；同一段閒置裡只隱藏一次，期間被叫出來的不會馬上又被隱藏。
- 同一個手勢綁定給多個目標（啟用工作區與視窗組，或幾個視窗組）時全部觸發，各自切換自己。
- 同一顆按鍵在不同目標上綁定了不同的連按次數、且輔助鍵也對得上時（如一處連按兩下、一處連按三下），較短的那個要等連按判定時間過去、確認沒有下一下才觸發；下一下來了它就作廢。

## `hotkey`

鍵盤快速鍵全部為全域設定，不隨工作區切換；各工作區的直達快速鍵在 [`decks[].hotkey`](#decks)。每個快速鍵由三個欄位組成：組合本身、是否改用低階鍵盤掛鉤、是否不傳遞。

| 組合 | 低階鍵盤掛鉤 | 不傳遞 | 預設組合 | 功能（「快速鍵」頁的分組） |
| --- | --- | --- | --- | --- |
| `hide_hotkey` | `hide_hook` | `hide_intercept` | `"Ctrl+Q"` | 隱藏／顯示視窗（隱藏與顯示） |
| `hide_only_hotkey` | `hide_only_hook` | `hide_only_intercept` | `""` | [僅隱藏目前工作區](/zh-tw/guide/hotkeys#單向快速鍵與隱藏前景視窗)（隱藏與顯示） |
| `show_only_hotkey` | `show_only_hook` | `show_only_intercept` | `""` | [僅顯示目前工作區](/zh-tw/guide/hotkeys#單向快速鍵與隱藏前景視窗)（隱藏與顯示） |
| `hide_foreground_hotkey` | `hide_foreground_hook` | `hide_foreground_intercept` | `""` | [隱藏前景視窗](/zh-tw/guide/hotkeys#單向快速鍵與隱藏前景視窗)（隱藏與顯示） |
| `deck_cycle_hotkey` | `deck_cycle_hook` | `deck_cycle_intercept` | `""` | 循環切換工作區（工作區） |
| `capture_windows_hotkey` | `capture_windows_hook` | `capture_windows_intercept` | `""` | 收錄目前視窗（工作區） |
| `capture_deck_hotkey` | `capture_deck_hook` | `capture_deck_intercept` | `""` | 從目前視窗新增工作區（工作區） |
| `close_hotkey` | `close_hook` | `close_intercept` | `"Win+Esc"` | 關閉核心（程式） |

- 組合為空字串表示未設定，核心不註冊它。
- `*_hook`、`*_intercept` 預設皆為 `false`。[不傳遞](/zh-tw/guide/hotkeys#低階鍵盤掛鉤與不傳遞)只有鍵盤掛鉤做得到，因此 `*_intercept` 為真時，讀入會把同一列的 `*_hook` 也設為真。
- 錄製時，設定介面會檢查組合是否與其他 ZoneDeck 快速鍵（含各工作區的直達快速鍵）重複，重複時無法儲存。手動修改設定造成重複時，核心只註冊其中一條，並記一筆警告記錄、顯示通知說明與哪一條重複。

快速鍵字串支援 [更豐富的組合](/zh-tw/guide/hotkeys#更豐富的組合)：多個主鍵以 `+` 相連（最多四個，如 `"Q+W"`），只有修飾鍵則是純修飾鍵快速鍵（如 `"Ctrl+Shift"`）。這兩類只有鍵盤掛鉤承載得了，設定裡對應的 `*_hook` 未開時核心也會自動走掛鉤。標點鍵存按鍵位置名（`OEM_1`、`OEM_PLUS` 等），不隨鍵盤類型變化。

## `setting`

標 ✓ 的 22 個欄位可依工作區單獨設定：頂層的這些值是啟用工作區的生效值，手動修改無效，見[工作區](#工作區)。其餘欄位是全域設定，直接讀寫頂層。

| 欄位 | 型別 | 預設 | 隨工作區 | 對應功能 |
| --- | --- | --- | :---: | --- |
| `mute_after_hide` | bool | `true` | ✓ | [隱藏後靜音](/zh-tw/guide/hiding#隱藏視窗後靜音) |
| `send_before_hide` | bool | `false` | ✓ | [同時暫停播放](/zh-tw/guide/hiding#同時暫停播放)：隱藏同時嘗試暫停正在播放的媒體 |
| `resume_media_after_show` | bool | `false` | ✓ | [復原時繼續播放](/zh-tw/guide/hiding#復原時繼續播放)：依附於 `send_before_hide`，是否續播在隱藏那一刻定下 |
| `minimize_before_hide` | bool | `false` | ✓ | [隱藏前先最小化視窗](/zh-tw/guide/hiding#隱藏前先最小化視窗) |
| `hide_current` | bool | `true` | ✓ | [同時隱藏目前使用中的視窗](/zh-tw/guide/hiding#同時隱藏目前使用中的視窗)；切換工作區時不生效 |
| `hide_icon_after_hide` | bool | `false` | ✓ | [一併隱藏通知區域圖示](/zh-tw/guide/options#一併隱藏通知區域圖示)：取啟用工作區的生效值；視窗組沒有這一項 |
| `hide_config_after_hide` | bool | `false`（檔案裡沒有這個鍵時為 `true`） | ✓ | [一併隱藏設定視窗](/zh-tw/guide/options#一併隱藏設定視窗)：只對觸發那一刻可見的設定視窗生效；切換工作區時不生效；視窗組沒有這一項 |
| `hide_app_tray_icons` | bool | `false` | ✓ | [一併隱藏程式的通知區域圖示](/zh-tw/guide/hiding#一併隱藏程式的通知區域圖示)：程式的視窗全部隱藏時藏起它的圖示；視窗組同樣適用 |
| `tray_enabled` | bool | `true` | | [顯示通知區域圖示](/zh-tw/guide/notifications#顯示通知區域圖示)；為假時圖示一直不顯示，氣泡與角標一併失效 |
| `tray_clicks` | object | 見下 | | [通知區域圖示點擊行為](/zh-tw/guide/notifications#通知區域圖示點擊行為) |
| `tray_badges` | object | 見下 | | [圖示狀態提示](/zh-tw/guide/notifications#圖示狀態提示) |
| `tray_show_tooltip` | bool | `true` | | [顯示圖示懸浮名稱](/zh-tw/guide/notifications#顯示圖示懸浮名稱) |
| `freeze_after_hide` | bool | `false` | ✓ | [處理程序凍結總開關](/zh-tw/guide/freeze#隱藏視窗時凍結處理程序) |
| `enhanced_freeze` | bool | `false` | ✓ | [增強凍結](/zh-tw/guide/freeze#使用增強凍結) |
| `power_scope` | string | `"self"` | ✓ | [凍結及記憶體控制範圍](/zh-tw/guide/freeze#作用範圍)：`self`（僅目標處理程序）｜`tree`（及所有子處理程序）｜`image`（同映像名稱的所有實例）；決定凍結與降低記憶體佔用的涵蓋面，未知取值歸一為 `self` |
| `efficiency_after_hide` | bool | `false` | ✓ | [效率模式](/zh-tw/guide/freeze#效率模式)：隱藏後把處理程序降為 EcoQoS + 低優先權，與凍結相互獨立 |
| `efficiency_scope` | string | `"self"` | ✓ | [效率模式範圍](/zh-tw/guide/freeze#作用範圍)，取值同 `power_scope`，與凍結的範圍互不影響 |
| `trim_memory_after_freeze` | bool | `false` | ✓ | [降低記憶體佔用](/zh-tw/guide/freeze#降低記憶體佔用)（僅對被凍結的處理程序生效） |
| `show_float_window` | bool | `false` | | 浮動視窗（開發中） |
| `mouse` | object | 見下 | ✓ | [滑鼠按鍵隱藏](/zh-tw/guide/hotkeys#滑鼠按鍵隱藏)的綁定：哪幾顆按鍵、連按幾次、輔助鍵 |
| `mouse_enabled` | bool | `true` | ✓ | 本工作區是否啟用滑鼠按鍵觸發 |
| `multi_click_ms` | number | `350` | | 連按判定時間（毫秒，150–1000），所有按鍵共用 |
| `allow_click_restore` | bool | `true` | | 按鍵復原：隱藏著時再按一次同樣的按鍵顯示出來 |
| `auto_hide_enabled` | bool | `false` | ✓ | [閒置自動隱藏](/zh-tw/guide/hotkeys#閒置自動隱藏) |
| `auto_hide_time` | number | `5` | ✓ | 閒置時間（分鐘，1–120） |
| `corners_enabled` | bool | `true` | ✓ | 本工作區是否啟用螢幕四角觸發 |
| `top_left_hide`／`top_right_hide`／`bottom_left_hide`／`bottom_right_hide` | bool | `false` | ✓ | [四角隱藏](/zh-tw/guide/hotkeys#移動到螢幕四角隱藏)開哪幾個角 |
| `corner_fast_only` | bool | `true` | | 僅快速移動觸發 |
| `allow_move_restore` | bool | `false` | | 角落復原 |
| `distinguish_modifier_sides` | bool | `false` | | [區分左右修飾鍵](/zh-tw/guide/hotkeys#區分左右修飾鍵)。開啟時組合裡的 `LCtrl`、`RCtrl`、`LAlt`、`RAlt`、`LShift`、`RShift`、`LWin`、`RWin` 只認那一側；關閉時按不分左右處理 |
| `log_retention_days` | number | `7` | | [記錄檔保留天數](/zh-tw/guide/options#記錄檔保留天數)（0 = 關閉） |
| `log_level` | string | `"warn"` | | [記錄輸出等級](/zh-tw/guide/options#記錄輸出等級)：`debug`｜`info`｜`warn`｜`error` |
| `autostart_admin` | bool | `false` | | [以系統管理員身分自動啟動](/zh-tw/guide/autostart)（僅排程工作方式生效） |
| `always_admin` | bool | `false` | | [一律以系統管理員身分執行](/zh-tw/guide/options#一律以系統管理員身分執行)（需先授權註冊提權工作） |
| `language` | string | `"auto"` | | [介面語言](/zh-tw/guide/options#介面語言)：`auto`｜`zh-CN`｜`en`｜`zh-TW` |

::: details 舊版扁平滑鼠開關（已淘汰）
`middle_button_hide`／`side_button1_hide`／`side_button2_hide` 僅用於還原序列化移轉，移轉後歸零、不再寫回檔案。請使用 `mouse` 結構。
:::

::: details 舊版「凍結完整處理程序」開關（已淘汰）
`freeze_whole_tree` 僅用於還原序列化移轉：讀取時若設定檔裡沒有 `power_scope`，`true` 移轉為 `power_scope: "tree"`、`false` 移轉為 `"self"`，隨後歸零、不再寫回檔案。已明確設定過 `power_scope` 的檔案不受它影響。
:::

::: details 舊版「按一下通知區域圖示切換隱藏」開關（已淘汰）
`click_to_hide` 僅用於還原序列化移轉：讀取時若設定檔裡沒有 `tray_clicks`，`true` 移轉為 `tray_clicks.left: "toggle"`、`false` 移轉為 `"none"`，隨後歸零、不再寫回檔案。舊設定檔完全沒有這個鍵時按 `true` 處理（舊版預設開啟）。已明確設定過 `tray_clicks` 的檔案不受它影響。
:::

### `setting.tray_clicks`

[通知區域圖示點擊行為](/zh-tw/guide/notifications#通知區域圖示點擊行為)：三種點擊各綁一個動作，取值為 `none`（不做任何事）｜`toggle`（隱藏／顯示視窗）｜`menu`（顯示通知區域選單）｜`settings`（開啟設定介面），未知取值歸一為 `none`。

| 欄位 | 預設 | 說明 |
| --- | --- | --- |
| `left` | `"toggle"` | 左鍵按一下 |
| `double` | `"settings"` | 左鍵按兩下。非 `none` 時按一下須等過系統連按判定時間才執行 |
| `right` | `"menu"` | 右鍵按一下 |

### `setting.mouse`

每顆按鍵為一個 `MouseButton`：`{ enabled: bool, clicks: 1..=3, modifiers: string }`。

| 欄位 | 預設 | 說明 |
| --- | --- | --- |
| `left`／`middle`／`right`／`side1`／`side2` | 見下 | 五顆按鍵各自的觸發條件 |

連按判定時間與按鍵復原在 `setting` 頂層（`multi_click_ms`、`allow_click_restore`），不在 `mouse` 裡；早先寫在 `mouse` 裡的值讀入時移到頂層。

::: info 全新安裝預設
全新安裝預設開啟**中鍵連按兩下**（`middle.enabled = true`，`clicks = 2`），其餘四顆關閉。設定檔缺 `mouse` 一節的舊設定讀進來則**全關**。
:::

### `setting.tray_badges`

[圖示狀態提示](/zh-tw/guide/notifications#圖示狀態提示)：四種顏色的圓點角標各自對應一個狀態來源，多個狀態同時活躍時依**紅 > 綠 > 黃 > 藍**的優先順序僅顯示一個圓點。

| 欄位 | 預設 | 預設含義 |
| --- | --- | --- |
| `red` | `"hidden"` | 存在隱藏中的視窗 |
| `green` | `"auto_hide"` | 已啟用自動隱藏 |
| `yellow` | `"hide_current"` | 已啟用同時隱藏目前視窗 |
| `blue` | `"freeze"` | 已啟用處理程序凍結 |

每項取值：`hidden`（存在隱藏中的視窗）｜`auto_hide`（已啟用自動隱藏）｜`hide_current`（已啟用同時隱藏目前視窗）｜`freeze`（已啟用處理程序凍結）｜`elevated`（以系統管理員身分執行）｜`monitor_paused`（快速鍵監控已暫停）｜`""`（留空 = 不顯示該顏色）；未知取值讀取時正規化為留空。

## `notifications`

| 欄位 | 預設 | 說明 |
| --- | --- | --- |
| `on_start` | `true` | 核心啟動通知 |
| `on_quit` | `true` | 核心結束通知 |
| `on_autostart` | `true` | 開機自動啟動狀態變更通知 |
| `on_hide` | `false` | 每次隱藏通知 |
| `on_show` | `false` | 每次顯示通知 |
| `on_deck_switch` | `false` | 以快速鍵或通知區域選單切換工作區時通知；舊設定缺這個鍵時取 `on_show` 的值 |
| `deck_switch_osd` | `false` | 切換工作區時在滑鼠所在螢幕中央短暫顯示工作區名稱；不是系統通知，不搶焦點、不進通知中心。舊設定缺這個鍵時同樣關閉 |
| `on_recovery_mismatch` | `true` | 上次異常結束後接手隱藏紀錄時，有紀錄與當初對不上就通知 |

## `verhub`

| 欄位 | 預設 | 說明 |
| --- | --- | --- |
| `include_preview` | `false` | 更新檢查是否納入預覽版 |
| `seen_announcement_id` | `""` | 已讀的最新公告 id |
| `analytics` | `null` | 匿名使用統計的授權：`null` 表示還沒問過使用者，首次啟動時會跳出視窗徵求同意；`true` 同意，`false` 拒絕 |
| `analytics_consent_sent` | `false` | 「同意參與」是否已回報過。同一台裝置只回報一次，反覆開關不再重複 |
| `privacy_version` | `0` | 使用者看過的隱私權聲明版本。比程式內建的舊時，開啟設定程式會提示一次聲明已更新 |

## `onboarding`

設定介面啟動時據此決定要不要開啟新手引導。走完或略過引導後寫成 `{"pending": "", "version": 1}`；可在「關於與意見回饋」裡重新開啟。

| 欄位 | 預設 | 說明 |
| --- | --- | --- |
| `pending` | `"fresh"` | 待走的引導：`"fresh"` 全新安裝的完整流程，`"upgrade"` 從 v3.2.0 升級（移轉出了舊綁定的視窗組），`""` 無需引導。其餘取值讀入時歸為 `""` |
| `version` | `0` | 最近一次走完或略過的引導版本，`0` 表示從未走過 |

檔案裡**沒有** `onboarding` 鍵時按已走完處理（`pending` 為 `""`），v3.2 之後的舊設定不會被打擾；沒有 `decks` 的檔案（全新或 v3.2.0）則按上面的規則重新判定。

## `window_rules`（視窗規則）

細粒度規則，按控制代碼＋標題鎖定單一視窗；`regex` 為 `Some` 時按標題正規表示式命中。每個工作區各有一份（`decks[].window_rules`），頂層這份是啟用工作區的鏡像。

| 欄位 | 說明 |
| --- | --- |
| `title` | 視窗標題 |
| `hwnd` | 視窗控制代碼 |
| `process` | 處理程序名稱 |
| `PID` | 處理程序 ID（**大寫** key，相容舊設定） |
| `path` | 執行檔路徑 |
| `regex` | 標題正規表示式（進階模式；省略表示精確規則） |
| `include_untitled` | 正規表示式是否納入無標題視窗 |
| `include_background` | 正規表示式是否納入背景視窗 |

## `process_rules`（處理程序規則）

粗粒度規則，按執行檔隱藏該程式的所有視窗。與視窗規則一樣，每個工作區各有一份，頂層這份是啟用工作區的鏡像。

| 欄位 | 預設 | 說明 |
| --- | --- | --- |
| `process` | | 處理程序名稱 |
| `path` | | 執行檔路徑 |
| `regex` | | 正規表示式（作用於路徑或檔名） |
| `by_name` | `false` | 只按檔名比對，忽略路徑 |
| `include_untitled` | `true` | 是否納入無標題視窗（處理程序規則預設納入） |
| `include_background` | `false` | 是否納入背景視窗 |

## `whitelist`（白名單）

按處理程序宣告在哪些模式下略過，見[白名單](/zh-tw/guide/whitelist)。白名單對所有工作區生效。比對方式與 `process_rules` 同構，但**預設按檔名**比對；檔名與路徑的比較都不區分大小寫。

| 欄位 | 預設 | 說明 |
| --- | --- | --- |
| `process` | | 處理程序名 |
| `path` | | 執行檔路徑 |
| `regex` | | 正規表示式（作用於路徑或檔名） |
| `by_name` | `true` | 只按檔名比對，忽略路徑 |
| `ignore_hide` | `false` | 隱藏時略過該程式的視窗 |
| `ignore_freeze` | `false` | 隱藏後不凍結該程式的處理程序 |
| `ignore_mute` | `false` | 隱藏後不靜音該程式的處理程序 |

::: tip 鍵不存在 vs 空陣列
`whitelist` **鍵不存在**（舊設定／全新設定）時會植入一條預設的 `explorer.exe`；寫成 `[]` 表示使用者清空了清單，不會再被植入。正規化後該欄位恆為陣列，不會是 `null`。
:::

ZoneDeck 自身的核心與設定程式（`ZoneDeck.exe` / `core.exe` / `config.exe` / `zonedeck-config.exe`）**恆被排除在凍結之外**。該保護寫死在 `crates/common/src/matching.rs` 的 `BUILTIN_FREEZE_GUARDS` 裡，不出現在設定檔中，手改設定也繞不過去。

## 相容與移轉

- **未知欄位被忽略**：未來新增欄位不會導致舊核心解析失敗。
- **缺少欄位用預設值**：任意欄位缺少（或為 `null`）都回落到預設值。
- **解析失敗先備份**：整份設定解析失敗時回落預設值啟動，原檔案先改名為同目錄 `config.json.bad` 備份，規則可從中手動找回；備份去向寫在記錄檔裡。
- **來自更高版本**：檔案的 `version` 高於本程式支援的版本時照常讀入，但先複製一份 `config.json.<版本>.bak` 留底；本程式不認識的欄位會在下次儲存時遺失。
- **寫出目前版本**：儲存時 `version` 一律寫為目前的 schema 版本。
- **舊綁定自動移轉**：`hide_binding` → `window_rules`；舊滑鼠開關 → `mouse` 連按觸發。移轉是**冪等**的。
- **舊設定移轉出預設工作區**：沒有 `decks` 的設定讀入時，頂層 `setting` 中可單獨設定的 22 個欄位成為 `global_scope`（舊的扁平滑鼠開關先併入 `mouse`，滑鼠按鍵與四角隨之成為全域設定），並新建 id 為 `default` 的預設工作區（不帶單獨設定）設為啟用。v3.2.0 的頂層規則收進 id 為 `set-legacy`、跟隨主隱藏的視窗組，它自己的手勢全關。
- **切換通知**：缺 `notifications.on_deck_switch` 時取 `on_show` 的值，升級前後切換工作區是否顯示通知不變。
- **`PID` 大寫**：序列化輸出使用大寫 `PID`，與舊 Python 版本相容。

### v3.3.1.0：隱藏類快速鍵改為全域

schema 早於 `v3.3.1.0` 的設定讀入時，以下 10 個欄位不再隨工作區變化，改為全域：

- `hotkey`：`hide_hotkey`、`hide_hook`、`hide_intercept`、`hide_only_hotkey`、`hide_only_hook`、`hide_only_intercept`、`show_only_hotkey`、`show_only_hook`、`show_only_intercept`；
- `setting`：`show_float_window`。

「隱藏時」兩項（`hide_icon_after_hide`、`hide_config_after_hide`）當時也一併改為全域，後來又回到工作區層級：這類舊設定裡工作區的單獨設定原樣生效，不在移轉之列。

1. 全域值取移轉前啟用工作區的生效值，也就是檔案頂層的值。`global_scope` 與各工作區 `overrides` 裡的這些鍵不再讀取，下次儲存時不再寫出。
2. 其他工作區原本的生效值（自身的單獨設定 → 全域設定 → 預設值）與新的全域值不同時，逐項寫進警告記錄。
3. 核心啟動時顯示一次「設定已移轉」通知（不受通知開關控制），並立即寫回設定，`version` 隨之變為 `v3.3.1.0`，下次啟動不再提示；冒煙測試模式不寫回。若設定程式先讀到這份檔案，只寫記錄檔。

### v3.3.2.0 開發版：手勢回到工作區層級

v3.3.2 的開發版曾把滑鼠按鍵與四角的綁定放在全域的 `setting` 裡，`global_scope` 與各工作區 `overrides` 裡沒有。現在它們重新可依工作區單獨設定，這類設定讀入時不報移轉，只做兩處修補：

1. 已有工作區、而 `global_scope` 缺 `mouse` 或某個角時，以頂層 `setting` 裡的同名值補上，原來的綁定照舊生效；
2. `setting` 頂層缺 `multi_click_ms`／`allow_click_restore` 時，從 `setting.mouse` 裡移上來。

「隱藏時」兩項同理：v3.3.1 起的開發版把它們放在 `setting` 裡，`global_scope` 缺這兩個鍵時以 `setting` 裡的值補上（`setting` 裡也沒有時依缺鍵的讀法，即通知區域圖示不隱藏、設定視窗一併隱藏）。

更早的設定（v3.3.0、v3.3.1）裡工作區單獨設定的手勢本就是工作區層級的，原樣生效。

::: warning 手動修改過的設定
- 讀入時數值會被限制在合法範圍：`auto_hide_time` 為 1–120，`multi_click_ms` 為 150–1000，連按次數為 1–3（`global_scope`、各工作區與視窗組的 `overrides` 裡同樣如此）。手動改成的超出範圍值會被靜默修正，不寫記錄檔。
- v3.3.1.0 之前，隱藏類快速鍵也隨工作區變化，手動修改頂層 `hotkey`／`setting` 裡隨工作區變化的欄位不會生效，讀入時會被啟用工作區的生效值覆寫。升級到 v3.3.1.0 後，頂層的隱藏類快速鍵（上面 9 個 `hotkey` 欄位）直接成為全域值。可單獨設定的 22 個欄位手動修改頂層仍然無效。
:::
