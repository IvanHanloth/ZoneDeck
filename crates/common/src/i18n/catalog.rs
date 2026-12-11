//! 用户可见文案目录：托盘菜单、系统通知、IPC 错误信息。日志不走此模块。
//!
//! 纯数据，不碰操作系统；当前语言与取词见上级模块。

use super::Lang;

/// 用户可见文案的键。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Msg {
    MenuSettings,
    MenuShowWindows,
    MenuHideWindows,
    MenuRestoreTool,
    MenuAutoHide,
    MenuAutostart,
    MenuAbout,
    MenuQuit,
    // 托盘气泡文案一律成对：`*Title` 是状态短语，`*Body` 是补充详情。
    // 正文不得为空，`szInfo` 为空时 Shell_NotifyIcon 不弹气泡。
    HiddenTitle,
    HiddenBody,
    ShownTitle,
    ShownBody,
    ConfigExeMissingTitle,
    ConfigExeMissingBody,
    RecoveryPersistFailedTitle,
    RecoveryPersistFailedBody,
    RecoveryMismatchTitle,
    RecoveryMismatchBody,
    AutostartOffTitle,
    AutostartOffBody,
    AutostartOnTitle,
    AutostartOnTaskAdmin,
    AutostartOnTaskUser,
    AutostartOnRegistry,
    AutostartFailTitle,
    AutostartFailBody,
    StartTitle,
    StartBody,
    QuitTitle,
    QuitBody,
    LegacyCoreRunningTitle,
    LegacyCoreRunningBody,
    HotkeyConflictTitle,
    HotkeyConflictBody,
    HotkeyDuplicateTitle,
    HotkeyDuplicateBody,
    // 热键功能名，与配置界面里的标题逐字一致，便于用户按名字找到对应开关。
    HotkeyNameHideShow,
    HotkeyNameCloseApp,
    HotkeyNameHideOnly,
    HotkeyNameShowOnly,
    HotkeyNameHideForeground,
    HotkeyNameDeckCycle,
    HotkeyNameDeckDirect,
    DeckSwitchedTitle,
    DeckSwitchedBody,
    // 切换工作区屏幕提示（OSD）上方的小字：第几个 / 共几个。
    DeckOsdPosition,
    DeckUnnamed,
    DeckDefault,
    // 程序集：切换键的功能名、未命名时的显示名、从 v3.2.0 迁移来的那一组未命名时的显示名、托盘菜单里的勾选项。
    HotkeyNameSetToggle,
    SetUnnamed,
    SetLegacy,
    MenuSetItem,
    HotkeyNameCaptureWindows,
    HotkeyNameCaptureDeck,
    CaptureDoneTitle,
    CaptureDoneBody,
    CaptureNoneTitle,
    CaptureNoneBody,
    ScopeMigratedTitle,
    // 迁移通知的正文按实际发生的波次选一条。
    ScopeMigratedBody,
    GestureMigratedBody,
    ScopeAndGestureMigratedBody,
    // 迁移明细：逐波的引子、逐项的写法与取值的写法。
    MigrationMovedFields,
    MigrationGestures,
    MigrationChannelsClosed,
    MigrationDeckField,
    MigrationDeckItems,
    MigrationValueOn,
    MigrationValueOff,
    MigrationValueUnset,
    // 迁移明细里点名的手势，与配置界面的标题一致。
    GestureNameMouse,
    GestureNameCorners,
    GestureNameFastOnly,
    GestureNameCornerRestore,
    ErrReloadConfig,
    ErrCoreExited,
    ErrNotifyCore,
    ErrCoreTimeout,
    ErrCoreExeMissing,
    ErrFreezePartial,
    ErrResumePartial,
    ErrUrlSchemeNotAllowed,
    ErrFeedbackEmpty,
    ErrFeedbackContactRequired,
    ErrKeyCaptureFailed,
}

impl Msg {
    /// 该文案在指定语言下的内容。
    pub const fn text(self, lang: Lang) -> &'static str {
        match lang {
            Lang::ZhCn => self.zh_cn(),
            Lang::En => self.en(),
            Lang::ZhTw => self.zh_tw(),
        }
    }

    const fn zh_cn(self) -> &'static str {
        match self {
            Msg::MenuSettings => "设置",
            Msg::MenuShowWindows => "显示窗口",
            Msg::MenuHideWindows => "隐藏窗口",
            Msg::MenuRestoreTool => "窗口恢复工具",
            Msg::MenuAutoHide => "自动隐藏（{name}）",
            Msg::MenuAutostart => "开机自启",
            Msg::MenuAbout => "关于",
            Msg::MenuQuit => "退出",
            Msg::HiddenTitle => "已隐藏窗口",
            Msg::HiddenBody => "按隐藏 / 显示热键即可恢复",
            Msg::ShownTitle => "已恢复显示窗口",
            Msg::ShownBody => "隐藏的窗口已重新出现在桌面上",
            Msg::ConfigExeMissingTitle => "未找到配置程序",
            Msg::ConfigExeMissingBody => "请确认配置程序与核心位于同一目录，或重新安装",
            Msg::RecoveryPersistFailedTitle => "无法写入崩溃恢复文件",
            Msg::RecoveryPersistFailedBody => "核心若异常退出，隐藏的窗口将无法自动找回",
            Msg::RecoveryMismatchTitle => "部分隐藏记录已失效",
            Msg::RecoveryMismatchBody => {
                "核心上次异常退出；{kept} 个窗口仍藏着并继续保持，另有 {lost} 条记录与当初对不上，已丢弃"
            }
            Msg::AutostartOffTitle => "开机自启已关闭",
            Msg::AutostartOffBody => "核心将不再随系统启动",
            Msg::AutostartOnTitle => "开机自启已开启",
            Msg::AutostartOnTaskAdmin => "已注册计划任务（管理员权限）",
            Msg::AutostartOnTaskUser => "已注册计划任务（普通权限）",
            Msg::AutostartOnRegistry => "已写入注册表启动项",
            Msg::AutostartFailTitle => "开机自启设置失败",
            Msg::AutostartFailBody => "计划任务与注册表方式均失败",
            Msg::StartTitle => "核心已启动",
            Msg::StartBody => "热键与鼠标触发已开始监听",
            Msg::QuitTitle => "核心已退出",
            Msg::QuitBody => "热键监控已停止，隐藏的窗口已恢复显示",
            Msg::LegacyCoreRunningTitle => "检测到旧版本正在运行",
            Msg::LegacyCoreRunningBody => {
                "旧版本核心（Boss Key）仍在运行。请先退出旧版本（托盘图标，或任务管理器中的 Boss Key.exe），再启动 ZoneDeck。"
            }
            Msg::HotkeyConflictTitle => "热键被其他程序占用",
            Msg::HotkeyConflictBody => {
                "「{name}」的热键 {hotkey} 已被其他程序注册，本次不生效。请退出占用它的程序或换一个组合，也可以在设置里为它开启「低级键盘钩子」绕开占用。"
            }
            Msg::HotkeyDuplicateTitle => "热键重复",
            Msg::HotkeyDuplicateBody => {
                "「{name}」的热键 {hotkey} 与 ZoneDeck 的「{other}」热键重复，本次不生效。请在设置里为它换一个组合。"
            }
            Msg::HotkeyNameHideShow => "隐藏 / 显示窗口",
            Msg::HotkeyNameCloseApp => "关闭核心",
            Msg::HotkeyNameHideOnly => "仅隐藏窗口",
            Msg::HotkeyNameShowOnly => "仅显示窗口",
            Msg::HotkeyNameHideForeground => "隐藏前台窗口",
            Msg::HotkeyNameDeckCycle => "循环切换工作区",
            Msg::HotkeyNameDeckDirect => "切换到工作区『{name}』",
            Msg::DeckSwitchedTitle => "已切换工作区",
            Msg::DeckSwitchedBody => "当前启用：{name}",
            Msg::DeckOsdPosition => "工作区 {index} / {count}",
            Msg::DeckUnnamed => "工作区 {index}",
            Msg::DeckDefault => "默认工作区",
            Msg::HotkeyNameSetToggle => "显示 / 隐藏程序集『{name}』",
            Msg::SetUnnamed => "程序集 {index}",
            Msg::SetLegacy => "原隐藏列表",
            Msg::MenuSetItem => "显示「{name}」",
            Msg::HotkeyNameCaptureWindows => "收录当前窗口",
            Msg::HotkeyNameCaptureDeck => "从当前窗口新建工作区",
            Msg::CaptureDoneTitle => "已收录当前窗口",
            Msg::CaptureDoneBody => "新增 {count} 条窗口绑定",
            Msg::CaptureNoneTitle => "没有可收录的窗口",
            Msg::CaptureNoneBody => "当前没有可见且带标题的窗口，或它们都已经绑定过了",
            Msg::ScopeMigratedTitle => "设置已迁移",
            Msg::ScopeMigratedBody => {
                "隐藏类热键与「隐藏时」选项改为全局设置，个别工作区原来的值已统一，详见日志。"
            }
            Msg::GestureMigratedBody => {
                "鼠标与四角的手势改为全局设置，个别工作区原来的设置已统一，详见日志。"
            }
            Msg::ScopeAndGestureMigratedBody => {
                "隐藏类热键、「隐藏时」选项与鼠标、四角的手势改为全局设置，个别工作区原来的值已统一，详见日志。"
            }
            Msg::MigrationMovedFields => {
                "隐藏类热键与「隐藏时」选项改为全局设置，以下工作区原来的值已统一：{items}"
            }
            Msg::MigrationGestures => {
                "鼠标与四角的手势改为全局设置，以下工作区原来的设置已统一：{items}"
            }
            Msg::MigrationChannelsClosed => {
                "以下工作区原来没开这类手势，已改为关掉对应的通道开关，行为不变：{items}"
            }
            Msg::MigrationDeckField => "「{deck}」{field}：{old} → {new}",
            Msg::MigrationDeckItems => "「{deck}」{items}",
            Msg::MigrationValueOn => "开",
            Msg::MigrationValueOff => "关",
            Msg::MigrationValueUnset => "未设置",
            Msg::GestureNameMouse => "鼠标按键隐藏",
            Msg::GestureNameCorners => "移动到屏幕四角隐藏",
            Msg::GestureNameFastOnly => "仅快速移动触发",
            Msg::GestureNameCornerRestore => "角落恢复",
            Msg::ErrReloadConfig => "重载配置失败：{err}",
            Msg::ErrCoreExited => "核心已退出",
            Msg::ErrNotifyCore => "无法通知核心",
            Msg::ErrCoreTimeout => "核心响应超时",
            Msg::ErrCoreExeMissing => {
                "未找到核心程序 {exe}。它很可能被杀毒软件拦截或隔离了：请尝试将 ZoneDeck 的程序目录加入杀毒软件的白名单 / 信任区，再从隔离区恢复该文件；若无法恢复，请重新下载完整程序包。"
            }
            Msg::ErrFreezePartial => "{failed}/{total} 个进程冻结失败",
            Msg::ErrResumePartial => "{failed}/{total} 个进程解冻失败",
            Msg::ErrUrlSchemeNotAllowed => "只允许打开 https/mailto/ms-settings 链接",
            Msg::ErrFeedbackEmpty => "请先填写反馈内容",
            Msg::ErrFeedbackContactRequired => "转换为 Issue 需要留下 GitHub 账号",
            Msg::ErrKeyCaptureFailed => "无法独占键盘，录制期间的按键可能触发其他程序",
        }
    }

    const fn en(self) -> &'static str {
        match self {
            Msg::MenuSettings => "Settings",
            Msg::MenuShowWindows => "Show Windows",
            Msg::MenuHideWindows => "Hide Windows",
            Msg::MenuRestoreTool => "Window Recovery Tool",
            Msg::MenuAutoHide => "Auto Hide ({name})",
            Msg::MenuAutostart => "Start with Windows",
            Msg::MenuAbout => "About",
            Msg::MenuQuit => "Exit",
            Msg::HiddenTitle => "Windows hidden",
            Msg::HiddenBody => "Press the hide / show hotkey to bring them back",
            Msg::ShownTitle => "Windows restored",
            Msg::ShownBody => "The hidden windows are back on your desktop",
            Msg::ConfigExeMissingTitle => "Settings app not found",
            Msg::ConfigExeMissingBody => {
                "Make sure the settings app sits next to the core, or reinstall"
            }
            Msg::RecoveryPersistFailedTitle => "Cannot write the crash-recovery file",
            Msg::RecoveryPersistFailedBody => {
                "If the core exits abnormally, hidden windows cannot be restored automatically"
            }
            Msg::RecoveryMismatchTitle => "Some hidden-window records went stale",
            Msg::RecoveryMismatchBody => {
                "The core exited abnormally last time; {kept} window(s) are still hidden and stay that way, while {lost} record(s) no longer match and were dropped"
            }
            Msg::AutostartOffTitle => "Startup disabled",
            Msg::AutostartOffBody => "The core will no longer start with Windows",
            Msg::AutostartOnTitle => "Startup enabled",
            Msg::AutostartOnTaskAdmin => "Scheduled task registered (administrator)",
            Msg::AutostartOnTaskUser => "Scheduled task registered (standard user)",
            Msg::AutostartOnRegistry => "Registry startup entry written",
            Msg::AutostartFailTitle => "Could not configure startup",
            Msg::AutostartFailBody => "Both the scheduled task and the registry method failed",
            Msg::StartTitle => "The core is running",
            Msg::StartBody => "Hotkey and mouse triggers are now being watched",
            Msg::QuitTitle => "The core has exited",
            Msg::QuitBody => "Hotkey monitoring stopped; hidden windows have been restored",
            Msg::LegacyCoreRunningTitle => "An old version is still running",
            Msg::LegacyCoreRunningBody => {
                "The previous Boss Key core is still running. Quit it first (via its tray icon, or Boss Key.exe in Task Manager), then start ZoneDeck."
            }
            Msg::HotkeyConflictTitle => "Hotkey taken by another program",
            Msg::HotkeyConflictBody => {
                "{hotkey} for \"{name}\" is already registered by another program and will not work. Quit that program or pick another combination, or turn on \"Low-level keyboard hook\" for it in the settings to bypass the clash."
            }
            Msg::HotkeyDuplicateTitle => "Duplicate hotkey",
            Msg::HotkeyDuplicateBody => {
                "{hotkey} for \"{name}\" is the same as ZoneDeck's \"{other}\" hotkey and will not work. Pick another combination for it in the settings."
            }
            Msg::HotkeyNameHideShow => "Hide / show windows",
            Msg::HotkeyNameCloseApp => "Close the core",
            Msg::HotkeyNameHideOnly => "Hide windows only",
            Msg::HotkeyNameShowOnly => "Show windows only",
            Msg::HotkeyNameHideForeground => "Hide foreground window",
            Msg::HotkeyNameDeckCycle => "Cycle workspaces",
            Msg::HotkeyNameDeckDirect => "Switch to workspace “{name}”",
            Msg::DeckSwitchedTitle => "Workspace switched",
            Msg::DeckSwitchedBody => "Active: {name}",
            Msg::DeckOsdPosition => "Workspace {index} of {count}",
            Msg::DeckUnnamed => "Workspace {index}",
            Msg::DeckDefault => "Default workspace",
            Msg::HotkeyNameSetToggle => "Show / hide app set “{name}”",
            Msg::SetUnnamed => "App set {index}",
            Msg::SetLegacy => "Previous hide list",
            Msg::MenuSetItem => "Show “{name}”",
            Msg::HotkeyNameCaptureWindows => "Add open windows",
            Msg::HotkeyNameCaptureDeck => "New workspace from open windows",
            Msg::CaptureDoneTitle => "Open windows added",
            Msg::CaptureDoneBody => "Added {count} window binding(s)",
            Msg::CaptureNoneTitle => "Nothing to add",
            Msg::CaptureNoneBody => {
                "There are no visible titled windows right now, or they are all bound already"
            }
            Msg::ScopeMigratedTitle => "Settings migrated",
            Msg::ScopeMigratedBody => {
                "The hide / show hotkeys and the “When hiding” options are now shared by all workspaces. Values that differed in some workspaces were unified; see the log for details."
            }
            Msg::GestureMigratedBody => {
                "The mouse and screen-corner gestures are now shared by all workspaces. Settings that differed in some workspaces were unified; see the log for details."
            }
            Msg::ScopeAndGestureMigratedBody => {
                "The hide / show hotkeys, the “When hiding” options and the mouse and screen-corner gestures are now shared by all workspaces. Values that differed in some workspaces were unified; see the log for details."
            }
            Msg::MigrationMovedFields => {
                "The hide / show hotkeys and the “When hiding” options are now shared by all workspaces. These workspace values were unified: {items}"
            }
            Msg::MigrationGestures => {
                "The mouse and screen-corner gestures are now shared by all workspaces. These workspace settings were unified: {items}"
            }
            Msg::MigrationChannelsClosed => {
                "These workspaces had no such gesture switched on, so the matching channel is now off for them and nothing changes: {items}"
            }
            Msg::MigrationDeckField => "“{deck}” {field}: {old} → {new}",
            Msg::MigrationDeckItems => "“{deck}”: {items}",
            Msg::MigrationValueOn => "on",
            Msg::MigrationValueOff => "off",
            Msg::MigrationValueUnset => "not set",
            Msg::GestureNameMouse => "Hide with mouse buttons",
            Msg::GestureNameCorners => "Hide by moving to a screen corner",
            Msg::GestureNameFastOnly => "Only trigger on fast movement",
            Msg::GestureNameCornerRestore => "Restore from a corner",
            Msg::ErrReloadConfig => "Failed to reload configuration: {err}",
            Msg::ErrCoreExited => "The core has exited",
            Msg::ErrNotifyCore => "Cannot reach the core",
            Msg::ErrCoreTimeout => "The core did not respond in time",
            Msg::ErrCoreExeMissing => {
                "Core program {exe} not found. It was most likely blocked or quarantined by antivirus software: add the ZoneDeck program folder to your antivirus allowlist, then restore the file from quarantine; if that is not possible, download the full package again."
            }
            Msg::ErrFreezePartial => "Failed to freeze {failed} of {total} processes",
            Msg::ErrResumePartial => "Failed to resume {failed} of {total} processes",
            Msg::ErrUrlSchemeNotAllowed => "Only https/mailto/ms-settings links may be opened",
            Msg::ErrFeedbackEmpty => "Please write your feedback first",
            Msg::ErrFeedbackContactRequired => {
                "Converting feedback into an issue requires a GitHub account"
            }
            Msg::ErrKeyCaptureFailed => {
                "Cannot capture the keyboard exclusively; keys pressed while recording may trigger other programs"
            }
        }
    }

    const fn zh_tw(self) -> &'static str {
        match self {
            Msg::MenuSettings => "設定",
            Msg::MenuShowWindows => "顯示視窗",
            Msg::MenuHideWindows => "隱藏視窗",
            Msg::MenuRestoreTool => "視窗復原工具",
            Msg::MenuAutoHide => "自動隱藏（{name}）",
            Msg::MenuAutostart => "開機自動啟動",
            Msg::MenuAbout => "關於",
            Msg::MenuQuit => "結束",
            Msg::HiddenTitle => "已隱藏視窗",
            Msg::HiddenBody => "按隱藏／顯示快速鍵即可復原",
            Msg::ShownTitle => "已復原顯示視窗",
            Msg::ShownBody => "隱藏的視窗已重新出現在桌面上",
            Msg::ConfigExeMissingTitle => "找不到設定程式",
            Msg::ConfigExeMissingBody => "請確認設定程式與核心位於同一資料夾，或重新安裝",
            Msg::RecoveryPersistFailedTitle => "無法寫入當機復原檔案",
            Msg::RecoveryPersistFailedBody => "核心若異常結束，隱藏的視窗將無法自動找回",
            Msg::RecoveryMismatchTitle => "部分隱藏紀錄已失效",
            Msg::RecoveryMismatchBody => {
                "核心上次異常結束；{kept} 個視窗仍藏著並繼續保持，另有 {lost} 筆紀錄與當初對不上，已捨棄"
            }
            Msg::AutostartOffTitle => "已關閉開機自動啟動",
            Msg::AutostartOffBody => "核心將不再隨系統啟動",
            Msg::AutostartOnTitle => "已開啟開機自動啟動",
            Msg::AutostartOnTaskAdmin => "已註冊排程工作（系統管理員權限）",
            Msg::AutostartOnTaskUser => "已註冊排程工作（一般權限）",
            Msg::AutostartOnRegistry => "已寫入登錄檔啟動項目",
            Msg::AutostartFailTitle => "開機自動啟動設定失敗",
            Msg::AutostartFailBody => "排程工作與登錄檔方式均失敗",
            Msg::StartTitle => "核心已啟動",
            Msg::StartBody => "快速鍵與滑鼠觸發已開始監聽",
            Msg::QuitTitle => "核心已結束",
            Msg::QuitBody => "熱鍵監控已停止，隱藏的視窗已復原顯示",
            Msg::LegacyCoreRunningTitle => "偵測到舊版本正在執行",
            Msg::LegacyCoreRunningBody => {
                "舊版本核心（Boss Key）仍在執行。請先結束舊版本（通知區域圖示，或工作管理員中的 Boss Key.exe），再啟動 ZoneDeck。"
            }
            Msg::HotkeyConflictTitle => "快速鍵被其他程式佔用",
            Msg::HotkeyConflictBody => {
                "「{name}」的快速鍵 {hotkey} 已被其他程式註冊，本次不生效。請結束佔用它的程式或改用其他組合，也可以在設定中為它開啟「低階鍵盤掛鉤」繞開佔用。"
            }
            Msg::HotkeyDuplicateTitle => "快速鍵重複",
            Msg::HotkeyDuplicateBody => {
                "「{name}」的快速鍵 {hotkey} 與 ZoneDeck 的「{other}」快速鍵重複，本次不生效。請在設定中為它改用其他組合。"
            }
            Msg::HotkeyNameHideShow => "隱藏 / 顯示視窗",
            Msg::HotkeyNameCloseApp => "關閉核心",
            Msg::HotkeyNameHideOnly => "僅隱藏視窗",
            Msg::HotkeyNameShowOnly => "僅顯示視窗",
            Msg::HotkeyNameHideForeground => "隱藏前景視窗",
            Msg::HotkeyNameDeckCycle => "循環切換工作區",
            Msg::HotkeyNameDeckDirect => "切換到工作區『{name}』",
            Msg::DeckSwitchedTitle => "已切換工作區",
            Msg::DeckSwitchedBody => "目前啟用：{name}",
            Msg::DeckOsdPosition => "工作區 {index} / {count}",
            Msg::DeckUnnamed => "工作區 {index}",
            Msg::DeckDefault => "預設工作區",
            Msg::HotkeyNameSetToggle => "顯示 / 隱藏程式集『{name}』",
            Msg::SetUnnamed => "程式集 {index}",
            Msg::SetLegacy => "原隱藏清單",
            Msg::MenuSetItem => "顯示「{name}」",
            Msg::HotkeyNameCaptureWindows => "收錄目前視窗",
            Msg::HotkeyNameCaptureDeck => "從目前視窗新增工作區",
            Msg::CaptureDoneTitle => "已收錄目前視窗",
            Msg::CaptureDoneBody => "新增 {count} 條視窗綁定",
            Msg::CaptureNoneTitle => "沒有可收錄的視窗",
            Msg::CaptureNoneBody => "目前沒有可見且帶標題的視窗，或它們都已經綁定過了",
            Msg::ScopeMigratedTitle => "設定已移轉",
            Msg::ScopeMigratedBody => {
                "隱藏類快速鍵與「隱藏時」選項改為所有工作區共用，個別工作區原本的值已統一，詳見記錄檔。"
            }
            Msg::GestureMigratedBody => {
                "滑鼠與四角的手勢改為所有工作區共用，個別工作區原本的設定已統一，詳見記錄檔。"
            }
            Msg::ScopeAndGestureMigratedBody => {
                "隱藏類快速鍵、「隱藏時」選項與滑鼠、四角的手勢改為所有工作區共用，個別工作區原本的值已統一，詳見記錄檔。"
            }
            Msg::MigrationMovedFields => {
                "隱藏類快速鍵與「隱藏時」選項改為所有工作區共用，以下工作區原本的值已統一：{items}"
            }
            Msg::MigrationGestures => {
                "滑鼠與四角的手勢改為所有工作區共用，以下工作區原本的設定已統一：{items}"
            }
            Msg::MigrationChannelsClosed => {
                "以下工作區原本沒開這類手勢，已改為關掉對應的通道開關，行為不變：{items}"
            }
            Msg::MigrationDeckField => "「{deck}」{field}：{old} → {new}",
            Msg::MigrationDeckItems => "「{deck}」{items}",
            Msg::MigrationValueOn => "開",
            Msg::MigrationValueOff => "關",
            Msg::MigrationValueUnset => "未設定",
            Msg::GestureNameMouse => "滑鼠按鍵隱藏",
            Msg::GestureNameCorners => "移動到螢幕四角隱藏",
            Msg::GestureNameFastOnly => "僅快速移動觸發",
            Msg::GestureNameCornerRestore => "角落復原",
            Msg::ErrReloadConfig => "重新載入設定失敗：{err}",
            Msg::ErrCoreExited => "核心已結束",
            Msg::ErrNotifyCore => "無法通知核心",
            Msg::ErrCoreTimeout => "核心回應逾時",
            Msg::ErrCoreExeMissing => {
                "找不到核心程式 {exe}。它很可能被防毒軟體攔截或隔離了：請將 ZoneDeck 的程式資料夾加入防毒軟體的信任區／白名單，再從隔離區還原該檔案；若無法還原，請重新下載完整程式包。"
            }
            Msg::ErrFreezePartial => "{failed}/{total} 個處理程序凍結失敗",
            Msg::ErrResumePartial => "{failed}/{total} 個處理程序解除凍結失敗",
            Msg::ErrUrlSchemeNotAllowed => "僅允許開啟 https/mailto/ms-settings 連結",
            Msg::ErrFeedbackEmpty => "請先填寫意見回饋內容",
            Msg::ErrFeedbackContactRequired => "轉換為 Issue 需要留下 GitHub 帳號",
            Msg::ErrKeyCaptureFailed => "無法獨佔鍵盤，錄製期間的按鍵可能觸發其他程式",
        }
    }
}
