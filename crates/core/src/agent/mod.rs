//! 核心的代理窗口：热键、鼠标、IPC 与托盘的唯一收口。
//!
//! 本模块持有运行时状态 [`AgentState`] 与消息循环；IPC 命令的执行、托盘菜单、
//! 日志文案格式化各自分在下面的子模块里。

mod commands;
mod log_fmt;
mod menu;
mod tray_click;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use log_fmt::{hotkey_failure_message, is_hotkey_taken, log_hide, log_show};
use menu::{toggle_auto_hide, toggle_autostart};

pub use commands::forward_open_settings;
use commands::{find_config_exe, launch_settings};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, RegisterHotKey, UnregisterHotKey,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW, DestroyWindow,
    DispatchMessageW, EVENT_OBJECT_DESTROY, EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_SHOW,
    GWLP_USERDATA, GetMessageW, GetWindowLongPtrW, KillTimer, MSG, MSGFLT_ALLOW, PostMessageW,
    PostQuitMessage, RegisterClassW, SetTimer, SetWindowLongPtrW, TranslateMessage,
    WINDOW_EX_STYLE, WM_APP, WM_COMMAND, WM_DESTROY, WM_HOTKEY, WM_TIMER, WNDCLASSW, WS_OVERLAPPED,
};
use windows::core::{PCWSTR, w};
use zonedeck_common::ipc::{Command, Response};
use zonedeck_common::matching::{capturable_windows, window_rule_covers};
use zonedeck_common::{
    APP_NAME, ARG_ABOUT, ARG_RESTORE, Config, Deck, DeckOverrides, IgnoreMode, Setting, WindowInfo,
    WindowRule,
};

use crate::effects::WinEffects;
use crate::effects_worker::{AsyncEffects, EffectsWorker};
use crate::float_window::{FLOAT_MENU, FLOAT_TOGGLE, FloatWindow, WM_APP_FLOAT};
use std::collections::HashMap;

use crate::hide::{
    DormantState, ExternalShow, HideController, HidePlan, ShowOutcome, Target, dormant_pids,
    expand_descendants, expand_same_image, filter_freeze_whitelist, foreground_target,
    resolve_targets,
};
use crate::hotkey::{MOD_NOREPEAT, ParsedHotkey, is_disabled, parse_hotkey};
use crate::i18n::{self, Msg};
use crate::input_hooks::InputHooks;
use crate::keyboard_hook::{self, WM_KEY_TRIGGER};
use crate::mouse_hook::{self, TRIGGER_CORNER, WM_MOUSE_TRIGGER};
use crate::platform::win32::WindowsWindowManager;
use crate::stats::{PowerStatsStore, STATS_FILE_NAME};
use crate::toast::{ToastSender, ToastWorker};
use crate::tray::TrayIcon;
use crate::tray_badge::TrayIconSet;
use crate::win_event::{WM_APP_WINEVENT, WinEventHook};
use crate::{idle, ipc_server, log_error, log_warn, logging, recovery};

const HK_HIDE: i32 = 1;
const HK_CLOSE: i32 = 2;
const HK_HIDE_ONLY: i32 = 3;
const HK_SHOW_ONLY: i32 = 4;
const HK_HIDE_FOREGROUND: i32 = 5;
/// 循环切换到下一个工作区。
const HK_DECK_CYCLE: i32 = 6;
/// 一键把当前窗口收进当前工作区。
const HK_CAPTURE_WINDOWS: i32 = 7;
/// 按当前窗口布局新建工作区。
const HK_CAPTURE_DECK: i32 = 8;
/// 工作区直达热键的 ID 起点：第 i 个工作区占 `HK_DECK_BASE + i`。
/// 与上面几个固定 ID 拉开距离，便于从 ID 反推是哪个工作区。
const HK_DECK_BASE: i32 = 100;

const WM_APP_IPC: u32 = WM_APP + 1;
/// 托盘图标的回调消息；`lparam` 携带鼠标消息，集成测试据此模拟点击。
pub const WM_APP_TRAY: u32 = WM_APP + 2;

const MENU_SETTINGS: usize = 1001;
const MENU_TOGGLE: usize = 1002;
const MENU_QUIT: usize = 1003;
const MENU_AUTOSTART: usize = 1004;
const MENU_RESTORE: usize = 1005;
const MENU_ABOUT: usize = 1006;
const MENU_AUTO_HIDE: usize = 1007;
/// 托盘菜单里工作区条目的 ID 起点：第 i 个工作区占 `MENU_DECK_BASE + i`。
/// 与上面几项留出足够间距，加菜单项时不必回头挪。
const MENU_DECK_BASE: usize = 1100;

const AUTO_QUIT_TIMER_ID: usize = 10;
const AUTO_HIDE_TIMER_ID: usize = 11;
/// 监控停用看门狗：配置程序停用监控后须持续心跳，超时未收到就恢复监控。
const SUSPEND_GUARD_TIMER_ID: usize = 12;
/// 托盘图标挂载重试间隔。
const TRAY_RETRY_TIMER_ID: usize = 13;
/// 单击后等双击判定的定时器；到点即认定为单击。
const TRAY_CLICK_TIMER_ID: usize = 14;
const AUTO_HIDE_INTERVAL_MS: u32 = 5000;
const TRAY_RETRY_INTERVAL_MS: u32 = 2000;
const IPC_REPLY_TIMEOUT: Duration = Duration::from_secs(3);
/// 退出时等待副作用线程排干队列（解冻 / 取消静音）的上限。
const EFFECTS_SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(10);
/// 退出时等待通知线程弹完最后一条的上限；首次运行还要算上注册 AUMID 的时间。
const TOAST_SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);

/// 一次隐藏 / 恢复的触发来源，仅用于日志。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Trigger {
    Hotkey,
    MouseButton,
    Corner,
    Idle,
    TrayClick,
    TrayMenu,
    FloatWindow,
    /// 配置程序经 IPC 下发。
    Ipc,
    /// 核心退出前的收尾恢复。
    Quit,
    /// 切换工作区时对上一个工作区的收尾隐藏。
    DeckSwitch,
}

impl std::fmt::Display for Trigger {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            Trigger::Hotkey => "热键",
            Trigger::MouseButton => "鼠标按键",
            Trigger::Corner => "移动到屏幕四角",
            Trigger::Idle => "空闲自动隐藏",
            Trigger::TrayClick => "单击托盘图标",
            Trigger::TrayMenu => "托盘菜单",
            Trigger::FloatWindow => "悬浮窗",
            Trigger::Ipc => "配置程序",
            Trigger::Quit => "核心退出前",
            Trigger::DeckSwitch => "切换工作区",
        };
        f.write_str(name)
    }
}

/// 调用方预先加载好的启动配置；加载说明待日志就绪后由 [`run`] 记录。
pub struct StartupConfig {
    pub config: Config,
    /// [`Config::load_reporting`] 的说明；日志就绪后才记录。
    pub note: Option<zonedeck_common::LoadNote>,
    /// 读取失败（不是解析失败）的原因；此时 `config` 是默认值。
    pub read_error: Option<String>,
    /// 配置文件本来就不存在（首次启动）。
    pub missing: bool,
}

impl StartupConfig {
    pub fn load(path: &Path) -> Self {
        // load_reporting 在文件缺失时也返回默认值，故须先按文件是否存在判断。
        let missing = !path.exists();
        match Config::load_reporting(path) {
            Ok((config, note)) => Self {
                config,
                note,
                read_error: None,
                missing,
            },
            Err(e) => Self {
                config: Config::default(),
                note: None,
                read_error: Some(e.to_string()),
                missing,
            },
        }
    }
}

pub struct AgentOptions {
    pub config_path: PathBuf,
    pub pipe_name: String,
    pub enable_tray: bool,
    pub auto_quit_ms: Option<u32>,
    /// 已加载好的配置；`None` 时由 [`run`] 自行加载。见 [`StartupConfig`]。
    pub preloaded: Option<StartupConfig>,
}

impl AgentOptions {
    pub fn standard(config_path: PathBuf) -> Self {
        Self {
            config_path,
            pipe_name: zonedeck_common::ipc::PIPE_NAME.to_string(),
            enable_tray: true,
            auto_quit_ms: None,
            preloaded: None,
        }
    }
}

struct AgentState {
    config: Config,
    config_path: PathBuf,
    recovery_path: PathBuf,
    controller: HideController<WindowsWindowManager, AsyncEffects>,
    /// 副作用专职线程；退出时须 shutdown 排干队列。
    effects_worker: Option<EffectsWorker>,
    /// 能效成绩单；与副作用线程共用，退出前须 flush。
    power_stats: Arc<PowerStatsStore>,
    /// 恢复文件写入失败是否已提醒过（每次运行只提醒一次）。
    persist_warned: bool,
    /// 窗口事件钩子（销毁 / 显示 / 改标题）。
    win_event_hook: Option<WinEventHook>,
    tray: Option<TrayIcon>,
    /// 托盘图标的角标变体缓存；未启用托盘时为 None。
    tray_icons: Option<TrayIconSet>,
    /// 本次运行是否允许有托盘图标（冒烟测试关掉它，优先于配置）。
    tray_allowed: bool,
    /// 已按下过一次左键，正在等双击判定窗口。
    tray_click_pending: bool,
    /// 双击已处理，忽略随后配对的那次抬起。
    tray_swallow_up: bool,
    /// 通知发送端（Toast，不依赖托盘图标）。
    toast: ToastSender,
    /// 通知专职线程；退出时须 shutdown，否则末尾的通知来不及弹。
    toast_worker: Option<ToastWorker>,
    ipc_rx: Receiver<(Command, Sender<Response>)>,
    /// 承载两个低级输入钩子的专职线程；起不来时为 None。
    input_hooks: Option<InputHooks>,
    float_window: Option<FloatWindow>,
    /// 是否正在监听热键与鼠标（见 `Command::SetHotkeys`）。
    monitoring: bool,
    /// 热键当前是否已注册（避免重复 RegisterHotKey）。
    hotkeys_armed: bool,
    /// 本轮真正 RegisterHotKey 成功的 ID。工作区直达键的 ID 随工作区数量增减，
    /// 照着固定清单注销会漏掉，漏掉的会一直占着组合并派发到错位的工作区。
    registered_hotkeys: Vec<i32>,
    /// 已提醒过的热键占用。
    hotkey_conflicts: ConflictMemo,
    /// 各工作区休眠期间寄存的隐藏记录，键为工作区 id。
    /// 当前启用的那个不在这里——它的记录就在 `controller` 手上。
    deck_stash: HashMap<String, DormantState>,
}

/// 一条被别的程序占用的热键：热键 ID、功能名与配置里的原始组合。
type Conflict = (i32, Msg, String);

/// 已提醒过的热键占用。配置界面会频繁停用 / 恢复监控，每次重注册都提醒会变成骚扰，
/// 故只提醒新出现的那些；冲突消失后再出现会重新提醒。
#[derive(Default)]
struct ConflictMemo(Vec<(i32, String)>);

impl ConflictMemo {
    /// 用本次的占用刷新记忆，返回其中值得提醒的（功能名，组合）。
    fn refresh(&mut self, current: &[Conflict]) -> Vec<(Msg, String)> {
        let fresh = current
            .iter()
            .filter(|(id, _, raw)| !self.0.iter().any(|(s, r)| s == id && r == raw))
            .map(|(_, name, raw)| (*name, raw.clone()))
            .collect();
        self.0 = current
            .iter()
            .map(|(id, _, raw)| (*id, raw.clone()))
            .collect();
        fresh
    }
}

/// 一条待装进键盘钩子的热键。
struct HookedHotkey {
    id: i32,
    /// 日志里的中文名。
    label: &'static str,
    /// 配置里的原始组合字符串，只用于日志。
    raw: String,
    hotkey: ParsedHotkey,
    /// 「不传递」开关。
    swallow: bool,
}

impl AgentState {
    /// 工作区相关的热键：逐个工作区的直达键 + 一个循环切换键。
    /// 形状与固定热键表一致，直接接在它后面一起注册。
    ///
    /// 直达键不单独提供「键盘钩子 / 不传递」开关：多主键组合（例如 Ctrl+1+Q）
    /// `RegisterHotKey` 表达不了，`requires_hook()` 会把它们自动送进钩子。
    fn deck_hotkey_specs(&self) -> Vec<(i32, &'static str, Msg, &String, bool, bool)> {
        let mut specs: Vec<(i32, &'static str, Msg, &String, bool, bool)> = self
            .config
            .decks
            .iter()
            .enumerate()
            .map(|(i, deck)| {
                (
                    HK_DECK_BASE + i as i32,
                    "工作区直达",
                    Msg::HotkeyNameDeckDirect,
                    &deck.hotkey,
                    false,
                    false,
                )
            })
            .collect();
        specs.push((
            HK_CAPTURE_WINDOWS,
            "一键收录当前窗口",
            Msg::HotkeyNameCaptureWindows,
            &self.config.hotkey.capture_windows_hotkey,
            self.config.hotkey.capture_windows_hook,
            self.config.hotkey.capture_windows_intercept,
        ));
        specs.push((
            HK_CAPTURE_DECK,
            "按当前布局新建工作区",
            Msg::HotkeyNameCaptureDeck,
            &self.config.hotkey.capture_deck_hotkey,
            self.config.hotkey.capture_deck_hook,
            self.config.hotkey.capture_deck_intercept,
        ));
        specs.push((
            HK_DECK_CYCLE,
            "工作区循环切换",
            Msg::HotkeyNameDeckCycle,
            &self.config.hotkey.deck_cycle_hotkey,
            self.config.hotkey.deck_cycle_hook,
            self.config.hotkey.deck_cycle_intercept,
        ));
        specs
    }

    fn register_hotkeys(&mut self, hwnd: HWND) {
        let mut registered: Vec<i32> = Vec::new();
        let mut hooked: Vec<HookedHotkey> = Vec::new();
        let mut conflicts: Vec<Conflict> = Vec::new();
        for (id, label, name, raw, want_hook, swallow) in [
            (
                HK_HIDE,
                "隐藏",
                Msg::HotkeyNameHideShow,
                &self.config.hotkey.hide_hotkey,
                self.config.hotkey.hide_hook,
                self.config.hotkey.hide_intercept,
            ),
            (
                HK_CLOSE,
                "关闭",
                Msg::HotkeyNameCloseApp,
                &self.config.hotkey.close_hotkey,
                self.config.hotkey.close_hook,
                self.config.hotkey.close_intercept,
            ),
            (
                HK_HIDE_ONLY,
                "仅隐藏",
                Msg::HotkeyNameHideOnly,
                &self.config.hotkey.hide_only_hotkey,
                self.config.hotkey.hide_only_hook,
                self.config.hotkey.hide_only_intercept,
            ),
            (
                HK_SHOW_ONLY,
                "仅显示",
                Msg::HotkeyNameShowOnly,
                &self.config.hotkey.show_only_hotkey,
                self.config.hotkey.show_only_hook,
                self.config.hotkey.show_only_intercept,
            ),
            (
                HK_HIDE_FOREGROUND,
                "隐藏前台窗口",
                Msg::HotkeyNameHideForeground,
                &self.config.hotkey.hide_foreground_hotkey,
                self.config.hotkey.hide_foreground_hook,
                self.config.hotkey.hide_foreground_intercept,
            ),
        ]
        .into_iter()
        .chain(self.deck_hotkey_specs())
        {
            if is_disabled(raw) {
                logging::debug(&format!("{label}热键已置空，不注册"));
                continue;
            }
            match parse_hotkey(raw) {
                // 纯修饰键与多主键组合 RegisterHotKey 表达不了，只能走钩子。
                Ok(hk) if want_hook || hk.requires_hook() => hooked.push(HookedHotkey {
                    id,
                    label,
                    raw: raw.clone(),
                    hotkey: hk,
                    swallow,
                }),
                Ok(hk) => {
                    let Some(vk) = hk.single() else { continue };
                    unsafe {
                        match register(hwnd, id, hk.modifiers, vk) {
                            Ok(()) => {
                                registered.push(id);
                                logging::debug(&format!("{label}热键已注册: {raw}"));
                            }
                            Err(e) => {
                                log_warn!("{}", hotkey_failure_message(label, raw, &e));
                                if is_hotkey_taken(&e) {
                                    conflicts.push((id, name, raw.clone()));
                                }
                            }
                        }
                    }
                }
                Err(e) => log_warn!("{label}热键解析失败，该热键不生效: {raw} — {e}"),
            }
        }
        self.registered_hotkeys = registered;
        self.report_hotkey_conflicts(conflicts);
        self.arm_hook_hotkeys(hwnd, hooked);
    }

    /// 为新出现的热键占用各弹一条提醒：改走键盘钩子能绕开占用，用户未必知道。
    fn report_hotkey_conflicts(&mut self, conflicts: Vec<Conflict>) {
        for (name, raw) in self.hotkey_conflicts.refresh(&conflicts) {
            self.notify_with(
                Msg::HotkeyConflictTitle,
                Msg::HotkeyConflictBody,
                &[("name", i18n::t(name)), ("hotkey", &raw)],
            );
        }
    }

    /// 把走钩子的热键装载进键盘钩子；安装失败时能回退的回退 `RegisterHotKey`。
    fn arm_hook_hotkeys(&mut self, hwnd: HWND, hooked: Vec<HookedHotkey>) {
        if hooked.is_empty() {
            keyboard_hook::set_hotkeys(&[]);
            self.set_keyboard_hook(false);
            return;
        }
        let specs: Vec<(i32, ParsedHotkey, bool)> = hooked
            .iter()
            .map(|h| (h.id, h.hotkey.clone(), h.swallow))
            .collect();
        keyboard_hook::set_hotkeys(&specs);
        if self.set_keyboard_hook(true) {
            for h in &hooked {
                let pass = if h.swallow {
                    "不传递"
                } else {
                    "照常传递"
                };
                logging::debug(&format!(
                    "{}热键已由键盘钩子承载（{pass}）: {}",
                    h.label, h.raw
                ));
            }
            return;
        }
        keyboard_hook::set_hotkeys(&[]);
        log_warn!("键盘钩子安装失败，「不传递」不生效");
        for h in &hooked {
            let Some(vk) = h.hotkey.single() else {
                log_warn!(
                    "{}热键的组合只有键盘钩子承载得了，钩子装不上，该热键本次不生效: {}",
                    h.label,
                    h.raw
                );
                continue;
            };
            unsafe {
                match register(hwnd, h.id, h.hotkey.modifiers, vk) {
                    Ok(()) => {
                        self.registered_hotkeys.push(h.id);
                        logging::debug(&format!("{}热键已回退为普通注册: {}", h.label, h.raw))
                    }
                    Err(e) => log_warn!("{}", hotkey_failure_message(h.label, &h.raw, &e)),
                }
            }
        }
    }

    /// 请求钩子线程把键盘钩子对齐 `on`，返回对齐后是否已装上。
    fn set_keyboard_hook(&self, on: bool) -> bool {
        self.input_hooks
            .as_ref()
            .is_some_and(|hooks| hooks.set_keyboard(on))
    }

    fn unregister_hotkeys(&mut self, hwnd: HWND) {
        unsafe {
            for id in self.registered_hotkeys.drain(..) {
                let _ = UnregisterHotKey(Some(hwnd), id);
            }
        }
        keyboard_hook::set_hotkeys(&[]);
        self.set_keyboard_hook(false);
    }

    /// 让热键与鼠标钩子对齐 `self.monitoring`。幂等：已是目标状态时什么都不做。
    fn sync_monitoring(&mut self, hwnd: HWND) {
        if self.monitoring && !self.hotkeys_armed {
            self.register_hotkeys(hwnd);
            self.hotkeys_armed = true;
        } else if !self.monitoring && self.hotkeys_armed {
            self.unregister_hotkeys(hwnd);
            self.hotkeys_armed = false;
        }
        self.refresh_runtime(hwnd);
    }

    fn refresh_runtime(&mut self, hwnd: HWND) {
        // 监控停用期间不装鼠标钩子。
        let want_mouse = self.monitoring && mouse_hook::wants_hook(&self.config.setting);
        if want_mouse {
            mouse_hook::set_flags(&self.config.setting);
        }
        let mouse_armed = self
            .input_hooks
            .as_ref()
            .is_some_and(|hooks| hooks.set_mouse(want_mouse));
        if want_mouse && !mouse_armed {
            log_warn!("鼠标钩子安装失败，鼠标按键绑定与四角触发不生效");
        }

        unsafe {
            let _ = KillTimer(Some(hwnd), AUTO_HIDE_TIMER_ID);
            if self.config.setting.auto_hide_enabled {
                SetTimer(Some(hwnd), AUTO_HIDE_TIMER_ID, AUTO_HIDE_INTERVAL_MS, None);
            }
        }

        if self.config.setting.show_float_window {
            if self.float_window.is_none() {
                self.float_window = FloatWindow::create(hwnd);
                if self.float_window.is_none() {
                    log_warn!("悬浮窗创建失败，本次运行不显示悬浮窗，其余功能不受影响");
                }
            }
        } else {
            self.float_window = None;
        }

        self.sync_tray_presence(hwnd);
        self.update_tray_icon();
    }

    /// 让托盘图标的有无对齐配置。冒烟测试的硬关闭优先于配置里的开关。
    fn sync_tray_presence(&mut self, hwnd: HWND) {
        let want = self.tray_allowed && self.config.setting.tray_enabled;
        if want == self.tray.is_some() {
            return;
        }
        if !want {
            // Drop 里会摘掉图标；顺手停掉重试与未决的点击。
            self.tray = None;
            tray_click::reset(self, hwnd);
            unsafe {
                let _ = KillTimer(Some(hwnd), TRAY_RETRY_TIMER_ID);
            }
            logging::debug("按配置撤下托盘图标");
            return;
        }
        let tray = TrayIcon::new(hwnd, WM_APP_TRAY, APP_NAME);
        if !tray.is_visible() {
            // 首挂失败时定时重试，TaskbarCreated 广播为主要恢复路径。
            unsafe {
                SetTimer(
                    Some(hwnd),
                    TRAY_RETRY_TIMER_ID,
                    TRAY_RETRY_INTERVAL_MS,
                    None,
                );
            }
        }
        self.tray = Some(tray);
        self.tray_icons.get_or_insert_with(TrayIconSet::new);
    }

    fn sync_tray(&mut self) {
        let hidden = self.controller.is_hidden();
        if self.config.setting.hide_icon_after_hide
            && let Some(tray) = &mut self.tray
        {
            if hidden {
                tray.hide();
            } else {
                tray.show();
            }
        }
        self.update_tray_icon();
    }

    /// 让托盘图标的状态角标与悬浮提示对齐当前配置与运行状态。
    fn update_tray_icon(&mut self) {
        let (Some(tray), Some(icons)) = (&mut self.tray, &mut self.tray_icons) else {
            return;
        };
        let status = crate::tray_badge::TrayStatus {
            hidden: self.controller.is_hidden(),
            auto_hide: self.config.setting.auto_hide_enabled,
            hide_current: self.config.setting.hide_current,
            freeze: self.config.setting.freeze_after_hide,
            elevated: crate::elevation::is_elevated(),
            monitor_paused: !self.monitoring,
        };
        let badge = crate::tray_badge::active_badge(&self.config.setting.tray_badges, &status);
        tray.set_icon(icons.icon(badge));
        tray.set_tip(if self.config.setting.tray_show_tooltip {
            APP_NAME
        } else {
            ""
        });
    }

    /// 把指定快照落盘；失败不阻断本次隐藏，每次运行提醒用户一次。
    fn persist_snapshot(&mut self, snapshot: &recovery::Snapshot) {
        if let Err(e) = recovery::save(&self.recovery_path, snapshot) {
            log_error!(
                "写入崩溃恢复文件失败，核心若异常退出将无法自动找回窗口: {} — {e}",
                self.recovery_path.display()
            );
            if !self.persist_warned {
                self.persist_warned = true;
                self.notify(
                    Msg::RecoveryPersistFailedTitle,
                    Msg::RecoveryPersistFailedBody,
                );
            }
        }
    }

    /// 按控制器当前状态落盘。
    fn persist_recovery(&mut self) {
        let snapshot = self.controller.snapshot();
        self.persist_snapshot(&snapshot);
    }

    /// 意图先行：先落盘计划后的快照，再隐藏窗口。
    /// `dormant` 为 [`dormant_pids`] 的结果，静音直接用它，
    /// 冻结与效率模式各用它按自己的作用范围展开后的结果。
    fn hide_with_plan(
        &mut self,
        targets: &[crate::hide::Target],
        freeze_set: &[u32],
        efficiency_set: &[u32],
        dormant: &[u32],
    ) -> HidePlan {
        let setting = self.config.setting.clone();
        let whitelist = self.config.whitelist().to_vec();
        let plan = self.hide_with_plan_using(
            &setting,
            targets,
            freeze_set,
            efficiency_set,
            dormant,
            &whitelist,
        );
        if self.config.notifications.on_hide && !plan.fresh.is_empty() {
            self.notify(Msg::HiddenTitle, Msg::HiddenBody);
        }
        plan
    }

    /// [`Self::hide_with_plan`] 的按指定设置版本，供恢复工具的手动隐藏使用。
    fn hide_with_plan_using(
        &mut self,
        setting: &Setting,
        targets: &[crate::hide::Target],
        freeze_set: &[u32],
        efficiency_set: &[u32],
        mute_set: &[u32],
        whitelist: &[zonedeck_common::WhitelistRule],
    ) -> HidePlan {
        let plan = self.controller.plan_hide(
            setting,
            targets,
            freeze_set,
            efficiency_set,
            mute_set,
            whitelist,
        );
        let planned = self.controller.planned_snapshot(&plan);
        self.persist_snapshot(&planned);
        self.controller.commit_hide(plan.clone());
        self.sync_tray();
        plan
    }

    /// 按作用范围展开候选 PID，再过白名单，得到要施加能效控制的集合。
    /// 顺序不可颠倒：ZoneDeck 自己往往是展开后才出现在集合里的。
    ///
    /// `scope` 由调用方给出，冻结与效率模式各有各的范围设置。白名单共用
    /// [`IgnoreMode::Freeze`]：两者都是「别动这个进程的性能」。
    /// `snapshot` 由调用方取一次传进来。
    fn scoped_pids(
        &self,
        roots: Vec<u32>,
        scope: &str,
        snapshot: &crate::freeze::ProcessSnapshot,
    ) -> Vec<u32> {
        let names = &snapshot.names;
        let pids = match scope {
            zonedeck_common::POWER_SCOPE_TREE => expand_descendants(&roots, &snapshot.edges),
            zonedeck_common::POWER_SCOPE_IMAGE => expand_same_image(&roots, names),
            _ => roots,
        };

        let whitelist = self.config.whitelist();
        // 完整路径要逐 PID OpenProcess，没有按路径的条目就不查。
        let paths = if zonedeck_common::whitelist_needs_paths(whitelist, IgnoreMode::Freeze) {
            pids.iter()
                .map(|&pid| (pid, crate::platform::win32::process_path(pid)))
                .collect()
        } else {
            std::collections::HashMap::new()
        };

        let mut pids = filter_freeze_whitelist(pids, names, &paths, whitelist);
        // 无论映像名叫什么，都不能把自己冻死。
        let self_pid = std::process::id();
        pids.retain(|pid| *pid != self_pid);
        pids
    }

    /// 冻结与效率模式各自的目标集合；两者范围设置独立，共用一次进程快照。
    fn power_targets(&self, dormant: &[u32]) -> (Vec<u32>, Vec<u32>) {
        let setting = &self.config.setting;
        if !setting.freeze_after_hide && !setting.efficiency_after_hide {
            return (Vec::new(), Vec::new());
        }
        let snapshot = crate::freeze::process_snapshot();
        let freeze = if setting.freeze_after_hide {
            self.scoped_pids(dormant.to_vec(), &setting.power_scope, &snapshot)
        } else {
            Vec::new()
        };
        let efficiency = if setting.efficiency_after_hide {
            self.scoped_pids(dormant.to_vec(), &setting.efficiency_scope, &snapshot)
        } else {
            Vec::new()
        };
        (freeze, efficiency)
    }

    /// 按规则隐藏：枚举 → 解析规则 → 展开能效目标 → 执行并记日志。
    fn apply_hide(&mut self, trigger: Trigger) {
        let windows = self.controller.enumerate();
        let foreground = self.controller.foreground();
        let (targets, outcomes) = resolve_targets(&mut self.config, &windows, foreground);
        let plan = self.hide_targets(&targets, &windows);
        log_hide(trigger, &self.config, &outcomes, &plan);
    }

    /// 只隐藏当前前台窗口，可连续触发逐个隐藏。
    fn apply_hide_foreground(&mut self, trigger: Trigger) {
        let windows = self.controller.enumerate();
        let foreground = self.controller.foreground();
        let Some(target) = foreground_target(&windows, foreground) else {
            logging::debug(&format!(
                "{trigger}触发隐藏前台窗口：当前没有可隐藏的前台窗口"
            ));
            return;
        };

        let plan = self.hide_targets(&[target], &windows);
        if let Some(t) = plan.fresh.first() {
            logging::debug(&format!("{trigger}触发隐藏前台窗口: {}", t.describe()));
        }
    }

    /// 隐藏一组已选定的目标：展开冻结 / 效率模式的作用范围，再交给控制器执行。
    fn hide_targets(&mut self, targets: &[Target], windows: &[WindowInfo]) -> HidePlan {
        let dormant = dormant_pids(targets, windows);
        let (freeze_set, efficiency_set) = self.power_targets(&dormant);
        self.hide_with_plan(targets, &freeze_set, &efficiency_set, &dormant)
    }

    /// 处理窗口事件：销毁的窗口移出隐藏记录；被外部重新显示的窗口先尝试
    /// 升级压制（自我显示型悬浮窗），压不住才移出记录；标题变化同步进
    /// 隐藏记录与规则（仅内存）。
    fn on_win_event(&mut self, event: u32, hwnd: i64) {
        match event {
            EVENT_OBJECT_DESTROY => {
                if self.controller.forget_window(hwnd) {
                    self.persist_recovery();
                    self.sync_tray();
                }
            }
            EVENT_OBJECT_SHOW => match self.controller.on_external_show(hwnd) {
                ExternalShow::Released => {
                    self.persist_recovery();
                    self.sync_tray();
                }
                ExternalShow::Rehidden => {
                    logging::debug(&format!(
                        "窗口(hwnd={hwnd})被程序自我显示，已压成最小化继续隐藏"
                    ));
                    self.persist_recovery();
                }
                ExternalShow::KeptMinimized | ExternalShow::NotTracked => {}
            },
            EVENT_OBJECT_NAMECHANGE => {
                let tracked_rule = self
                    .config
                    .window_rules
                    .iter()
                    .any(|r| r.regex.is_none() && r.hwnd == hwnd);
                if !tracked_rule && !self.controller.tracks_window(hwnd) {
                    return;
                }
                let title = self.controller.window_title(hwnd);
                self.controller.update_title(hwnd, &title);
                crate::hide::sync_rule_titles(&mut self.config.window_rules, hwnd, &title);
            }
            _ => {}
        }
    }

    fn apply_show(&mut self, trigger: Trigger) {
        let outcome = self.controller.show();
        log_show(trigger, outcome);
        self.persist_recovery();
        self.sync_tray();
        if self.config.notifications.on_show {
            self.notify(Msg::ShownTitle, Msg::ShownBody);
        }
    }

    /// 弹一条通知（走 Toast，不需要托盘图标）；标题与正文须成对传入。
    fn notify(&self, title: Msg, body: Msg) {
        self.toast.show(i18n::t(title), i18n::t(body));
    }

    /// 同 notify，但正文里的 `{名字}` 占位符按 `params` 替换。
    fn notify_with(&self, title: Msg, body: Msg, params: &[(&str, &str)]) {
        self.toast.show(i18n::t(title), &i18n::tf(body, params));
    }

    /// 切换到指定工作区：藏起当前工作区 → 换配置 → 恢复目标工作区上次藏起的窗口。
    ///
    /// 当前工作区的隐藏记录整体挪进抽屉（窗口保持隐藏，一个都不弹出来），
    /// 目标工作区的记录从抽屉里取出后逐条恢复。切换后配置立即落盘，
    /// 配置界面据此显示新的启用工作区。
    fn switch_deck(&mut self, hwnd: HWND, id: &str, trigger: Trigger) -> bool {
        if id == self.config.active_deck {
            logging::debug(&format!("{trigger}：目标工作区已是当前工作区，不动作"));
            return false;
        }
        if !self.config.decks.iter().any(|d| d.id == id) {
            log_warn!("{trigger}：找不到工作区 {id}，忽略这次切换");
            return false;
        }

        let from = self.stash_current_deck();
        self.load_deck_into_config(id);
        let restored = self.restore_deck(id);

        let name = self.deck_display_name(id);
        match &restored {
            Some(outcome) => logging::info(&format!(
                "{trigger}：{from} → {id}（{name}），恢复 {} 个窗口",
                outcome.shown
            )),
            None => logging::info(&format!(
                "{trigger}：{from} → {id}（{name}），该工作区没有待恢复的窗口"
            )),
        }

        self.persist_config();
        self.persist_recovery();
        // 目标工作区的热键与鼠标设置各不相同，得整套重装：
        // 先摘掉旧组合，sync_monitoring 才会按新配置重新注册。
        if self.hotkeys_armed {
            self.unregister_hotkeys(hwnd);
            self.hotkeys_armed = false;
        }
        self.sync_monitoring(hwnd);
        if self.config.notifications.on_show {
            self.notify_with(
                Msg::DeckSwitchedTitle,
                Msg::DeckSwitchedBody,
                &[("name", &name)],
            );
        }
        true
    }

    /// 收起当前工作区：还露在外面就先藏起来，再把隐藏记录整体挪进它的抽屉。
    /// 返回被收起的工作区 id。窗口一个都不会被弹出来。
    fn stash_current_deck(&mut self) -> String {
        if !self.controller.is_hidden() {
            self.apply_hide(Trigger::DeckSwitch);
        }
        let from = std::mem::take(&mut self.config.active_deck);
        let dormant = self.controller.detach();
        if !dormant.is_empty() {
            self.deck_stash.insert(from.clone(), dormant);
        }
        from
    }

    /// 从抽屉里取出某个工作区上次藏起来的东西并全部恢复；没有记录时返回 `None`。
    fn restore_deck(&mut self, id: &str) -> Option<ShowOutcome> {
        let state = self.deck_stash.remove(id)?;
        Some(self.controller.attach(state))
    }

    /// 放掉已被删除的工作区扣着的窗口。
    ///
    /// 工作区在配置界面里被删掉时，它藏起来的窗口还记在抽屉里。不管的话这些窗口
    /// 会一直藏着且再也没人认领——只能靠窗口恢复工具捞回来。删掉一个工作区
    /// 理应把它扣着的东西一并放掉，所以这里逐个恢复。
    fn release_orphan_decks(&mut self) {
        let orphans: Vec<String> = self
            .deck_stash
            .keys()
            .filter(|id| !self.config.decks.iter().any(|d| &&d.id == id))
            .cloned()
            .collect();
        if orphans.is_empty() {
            return;
        }
        // 当前工作区的记录正在控制器手上，先挪开，免得被 attach 顶掉。
        let current = self.controller.detach();
        for id in orphans {
            let Some(state) = self.deck_stash.remove(&id) else {
                continue;
            };
            let outcome = self.controller.attach(state);
            logging::info(&format!(
                "工作区 {id} 已被删除，放回它扣着的 {} 个窗口",
                outcome.shown
            ));
        }
        self.controller.reattach(current);
    }

    /// 把某个工作区的规则与作用域设置装载到生效配置上。
    /// 顶层恒为启用工作区的权威副本，与 `Config::normalize` 的约定一致。
    fn load_deck_into_config(&mut self, id: &str) {
        let Some(deck) = self.config.decks.iter().find(|d| d.id == id) else {
            return;
        };
        let window_rules = deck.window_rules.clone();
        let process_rules = deck.process_rules.clone();
        // 生效配置 = 全局配置叠上这个工作区自己的覆盖项。
        let scope = deck.overrides.resolve(&self.config.global_scope);
        self.config.window_rules = window_rules;
        self.config.process_rules = process_rules;
        scope.apply(&mut self.config.hotkey, &mut self.config.setting);
        self.config.active_deck = id.to_string();
    }

    /// 工作区的显示名；没起名的用它的编号，通知里总得有个说法。
    fn deck_display_name(&self, id: &str) -> String {
        let Some((i, deck)) = self
            .config
            .decks
            .iter()
            .enumerate()
            .find(|(_, d)| d.id == id)
        else {
            return id.to_string();
        };
        if deck.name.is_empty() {
            i18n::tf(Msg::DeckUnnamed, &[("index", &(i + 1).to_string())])
        } else {
            deck.name.clone()
        }
    }

    /// 把此刻开着的窗口一键收进当前工作区的绑定列表。
    ///
    /// 只收可见且有标题的窗口，跳过白名单与 ZoneDeck 自己；已绑过的不重复添加。
    /// 返回新增了几条。
    fn capture_windows_into_active(&mut self, trigger: Trigger) -> usize {
        let windows = self.controller.enumerate();
        let picked = capturable_windows(&windows, self.config.whitelist());
        let before = self.config.window_rules.len();
        for w in &picked {
            if self
                .config
                .window_rules
                .iter()
                .any(|r| window_rule_covers(r, w))
            {
                continue;
            }
            self.config.window_rules.push(WindowRule::from_window(w));
        }
        let added = self.config.window_rules.len() - before;
        logging::info(&format!(
            "{trigger}：一键收录当前窗口，候选 {} 个，新增 {added} 条绑定",
            picked.len()
        ));
        added
    }

    /// 一键把当前窗口收进当前工作区，并落盘。
    fn apply_capture_windows(&mut self, hwnd: HWND, trigger: Trigger) {
        let added = self.capture_windows_into_active(trigger);
        if added == 0 {
            self.notify(Msg::CaptureNoneTitle, Msg::CaptureNoneBody);
            return;
        }
        self.sync_active_deck();
        self.persist_config();
        self.refresh_runtime(hwnd);
        self.notify_with(
            Msg::CaptureDoneTitle,
            Msg::CaptureDoneBody,
            &[("count", &added.to_string())],
        );
    }

    /// 按当前窗口布局新建一个工作区，并切换过去。
    ///
    /// 新工作区从当前生效的设置起步，只换一套绑定；切过去时当前工作区照常收起。
    fn apply_capture_as_deck(&mut self, hwnd: HWND, trigger: Trigger) {
        let windows = self.controller.enumerate();
        let picked = capturable_windows(&windows, self.config.whitelist());
        if picked.is_empty() {
            self.notify(Msg::CaptureNoneTitle, Msg::CaptureNoneBody);
            return;
        }

        let id = format!("deck-{}", self.config.decks.len() + 1);
        let id = unique_deck_id(&self.config.decks, id);
        let deck = Deck {
            id: id.clone(),
            name: String::new(),
            hotkey: String::new(),
            window_rules: picked.iter().map(WindowRule::from_window).collect(),
            process_rules: Vec::new(),
            // 一项都不覆盖：新工作区一律从全局配置起步。
            overrides: DeckOverrides::default(),
            order: self.config.decks.len() as i32,
        };
        let count = deck.window_rules.len();
        self.config.decks.push(deck);
        logging::info(&format!(
            "{trigger}：按当前布局新建工作区 {id}，收录 {count} 个窗口"
        ));
        self.switch_deck(hwnd, &id, trigger);
    }

    /// 把顶层规则与作用域回灌当前工作区条目，保持「顶层即启用工作区」的约定。
    fn sync_active_deck(&mut self) {
        let window_rules = self.config.window_rules.clone();
        let process_rules = self.config.process_rules.clone();
        let active_id = self.config.active_deck.clone();
        if let Some(deck) = self.config.decks.iter_mut().find(|d| d.id == active_id) {
            deck.window_rules = window_rules;
            deck.process_rules = process_rules;
        }
        // 设置类改动记成覆盖项；顶层本身是算出来的，不能当权威。
        self.config.capture_active_overrides();
    }

    /// 循环切到下一个工作区；只有一个工作区时不动作。
    /// 托盘菜单要显示的工作区清单，顺序与 `config.decks` 一致。
    fn deck_menu_entries(&self) -> Vec<crate::agent::menu::DeckEntry> {
        self.config
            .decks
            .iter()
            .map(|d| crate::agent::menu::DeckEntry {
                name: self.deck_display_name(&d.id),
                active: d.id == self.config.active_deck,
            })
            .collect()
    }

    fn cycle_deck(&mut self, hwnd: HWND, trigger: Trigger) {
        let decks = &self.config.decks;
        if decks.len() < 2 {
            logging::debug(&format!("{trigger}：只有一个工作区，无处可切"));
            return;
        }
        let current = decks
            .iter()
            .position(|d| d.id == self.config.active_deck)
            .unwrap_or(0);
        let next = decks[(current + 1) % decks.len()].id.clone();
        self.switch_deck(hwnd, &next, trigger);
    }

    /// 把当前配置写回文件；失败只记日志，不打断切换。
    fn persist_config(&self) {
        if let Err(e) = self.config.save(&self.config_path) {
            log_warn!("工作区切换后写配置失败，重启核心会回到旧的启用工作区: {e}");
        }
    }

    fn apply_toggle(&mut self, trigger: Trigger) {
        if self.controller.is_hidden() {
            self.apply_show(trigger);
        } else {
            self.apply_hide(trigger);
        }
    }
}

/// 注册一个系统热键。`MOD_NOREPEAT` 让长按只触发一次。
unsafe fn register(hwnd: HWND, id: i32, modifiers: u32, vk: u16) -> windows::core::Result<()> {
    unsafe {
        RegisterHotKey(
            Some(hwnd),
            id,
            HOT_KEY_MODIFIERS(modifiers | MOD_NOREPEAT),
            vk as u32,
        )
    }
}

/// 代理窗口 `GWLP_USERDATA` 里存放的状态单元。菜单模态循环会重入 `wndproc`，
/// 用 `RefCell` 让重入时借用失败、事件被安全丢弃。
fn state_cell<'a>(hwnd: HWND) -> Option<&'a RefCell<AgentState>> {
    unsafe {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<AgentState>;
        ptr.as_ref()
    }
}
/// 退出核心。`reason` 写进会话结束标记。
fn quit(state: &mut AgentState, hwnd: HWND, reason: &str) {
    let outcome = state.controller.show();
    if outcome.shown > 0 || outcome.stale > 0 {
        log_show(Trigger::Quit, outcome);
    }
    state.persist_recovery();
    state.unregister_hotkeys(hwnd);
    // 先摘钩子，退出过程中不再有输入事件进来。
    state.input_hooks = None;
    // 确保退出前解冻 / 取消静音已生效。
    if let Some(worker) = state.effects_worker.take() {
        worker.shutdown(EFFECTS_SHUTDOWN_TIMEOUT);
    }
    // 队列已排干，末尾那批解冻的时长都结算完了，此时落盘才是完整的。
    state.power_stats.flush();
    logging::session_exit(&format!("核心正常退出（{reason}）"));
    if state.config.notifications.on_quit {
        state.notify(Msg::QuitTitle, Msg::QuitBody);
    }
    if let Some(tray) = &mut state.tray {
        tray.hide();
    }
    // 通知是异步弹的，这里排干队列，否则进程先退出、最后一条就没了。
    if let Some(worker) = state.toast_worker.take() {
        worker.shutdown(TOAST_SHUTDOWN_TIMEOUT);
    }
    unsafe {
        PostQuitMessage(0);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let Some(cell) = state_cell(hwnd) else {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    };
    // 借用失败即模态菜单重入，丢弃本次事件。
    let Ok(mut state) = cell.try_borrow_mut() else {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    };
    let state = &mut *state;
    if msg != 0 && msg == crate::tray::taskbar_created_msg() {
        if let Some(tray) = &mut state.tray {
            tray.on_taskbar_created();
        }
        return LRESULT(0);
    }

    match msg {
        WM_HOTKEY | WM_KEY_TRIGGER => {
            match wparam.0 as i32 {
                HK_HIDE => state.apply_toggle(Trigger::Hotkey),
                HK_CLOSE => quit(state, hwnd, "关闭热键"),
                HK_HIDE_ONLY => state.apply_hide(Trigger::Hotkey),
                HK_SHOW_ONLY => state.apply_show(Trigger::Hotkey),
                HK_HIDE_FOREGROUND => state.apply_hide_foreground(Trigger::Hotkey),
                HK_DECK_CYCLE => state.cycle_deck(hwnd, Trigger::Hotkey),
                HK_CAPTURE_WINDOWS => state.apply_capture_windows(hwnd, Trigger::Hotkey),
                HK_CAPTURE_DECK => state.apply_capture_as_deck(hwnd, Trigger::Hotkey),
                id if id >= HK_DECK_BASE => {
                    // ID 里带着工作区的序号，据此反查是哪一个。
                    let i = (id - HK_DECK_BASE) as usize;
                    if let Some(deck) = state.config.decks.get(i) {
                        let target = deck.id.clone();
                        state.switch_deck(hwnd, &target, Trigger::Hotkey);
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_APP_WINEVENT => {
            state.on_win_event(wparam.0 as u32, lparam.0 as i64);
            LRESULT(0)
        }
        WM_APP_IPC => {
            let mut should_quit = false;
            while let Ok((cmd, reply_tx)) = state.ipc_rx.try_recv() {
                let (response, quit_flag) = state.execute(hwnd, cmd);
                let _ = reply_tx.send(response);
                should_quit |= quit_flag;
            }
            if should_quit {
                quit(state, hwnd, "配置程序发来退出命令");
            }
            LRESULT(0)
        }
        WM_APP_TRAY => {
            tray_click::on_tray_message(state, hwnd, lparam.0 as u32);
            LRESULT(0)
        }
        WM_APP_FLOAT => {
            match wparam.0 {
                // 双击悬浮窗触发。
                FLOAT_TOGGLE => state.apply_toggle(Trigger::FloatWindow),
                FLOAT_MENU => {
                    crate::float_window::show_float_menu(hwnd, MENU_SETTINGS, MENU_QUIT);
                    unsafe {
                        let _ = PostMessageW(Some(hwnd), WM_APP_IPC, WPARAM(0), LPARAM(0));
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            match wparam.0 & 0xFFFF {
                MENU_SETTINGS => launch_settings(state, None),
                MENU_RESTORE => launch_settings(state, Some(ARG_RESTORE)),
                MENU_ABOUT => launch_settings(state, Some(ARG_ABOUT)),
                MENU_TOGGLE => state.apply_toggle(Trigger::TrayMenu),
                MENU_AUTO_HIDE => toggle_auto_hide(state, hwnd),
                MENU_AUTOSTART => toggle_autostart(state),
                MENU_QUIT => quit(state, hwnd, "托盘菜单"),
                id => {
                    if let Some(i) = deck_index_from_menu_id(id, state.config.decks.len())
                        && let Some(deck) = state.config.decks.get(i)
                    {
                        let target = deck.id.clone();
                        state.switch_deck(hwnd, &target, Trigger::TrayMenu);
                    }
                }
            }
            LRESULT(0)
        }
        WM_MOUSE_TRIGGER => {
            // 隐藏一律生效，恢复取决于各自的开关。
            let allow_restore = if wparam.0 == TRIGGER_CORNER {
                state.config.setting.allow_move_restore
            } else {
                state.config.setting.mouse.allow_click_restore
            };
            let trigger = if wparam.0 == TRIGGER_CORNER {
                Trigger::Corner
            } else {
                Trigger::MouseButton
            };
            if state.controller.is_hidden() {
                if allow_restore {
                    state.apply_show(trigger);
                }
            } else {
                state.apply_hide(trigger);
            }
            LRESULT(0)
        }
        WM_TIMER => {
            match wparam.0 {
                AUTO_QUIT_TIMER_ID => {
                    unsafe {
                        let _ = KillTimer(Some(hwnd), AUTO_QUIT_TIMER_ID);
                    }
                    quit(state, hwnd, "冒烟测试计时到点");
                }
                SUSPEND_GUARD_TIMER_ID => {
                    unsafe {
                        let _ = KillTimer(Some(hwnd), SUSPEND_GUARD_TIMER_ID);
                    }
                    if !state.monitoring {
                        logging::warn("配置程序长时间未续期监控停用，已自动恢复热键与鼠标监控");
                        state.monitoring = true;
                        state.sync_monitoring(hwnd);
                    }
                }
                // 托盘首挂失败后重试，挂载成功或超限后停表。
                TRAY_RETRY_TIMER_ID => {
                    let pending = state
                        .tray
                        .as_mut()
                        .map(TrayIcon::retry_pending)
                        .unwrap_or(false);
                    if !pending {
                        unsafe {
                            let _ = KillTimer(Some(hwnd), TRAY_RETRY_TIMER_ID);
                        }
                    }
                }
                // 双击判定窗口到点，此前那次抬起确实是单击。
                TRAY_CLICK_TIMER_ID => tray_click::on_click_timer(state, hwnd),
                AUTO_HIDE_TIMER_ID if state.config.setting.auto_hide_enabled => {
                    let idle_ms = idle::idle_millis().unwrap_or(0);
                    if idle::should_auto_hide(
                        idle_ms,
                        state.config.setting.auto_hide_time,
                        state.controller.tracks_any(),
                    ) {
                        state.apply_hide(Trigger::Idle);
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe {
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn create_agent_window() -> windows::core::Result<HWND> {
    unsafe {
        let hinstance = GetModuleHandleW(PCWSTR::null())?;
        let class_name = w!("ZoneDeckAgentWindow");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassW(&wc);

        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!("ZoneDeck"),
            WS_OVERLAPPED,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            0,
            0,
            None,
            None,
            Some(hinstance.into()),
            None,
        )
    }
}

/// 记录 [`Config::load_reporting`] 的说明。解析失败是错误（本次运行的规则全部不生效），
/// schema 偏高只是警告（配置照常生效，只是新版设置项会在下次保存时丢失）。
fn log_load_note(path: &Path, note: Option<&zonedeck_common::LoadNote>, when: &str) {
    match note {
        None => {}
        Some(zonedeck_common::LoadNote::Corrupt(reason)) => log_error!(
            "{when}时配置解析失败，已按默认配置生效，原有热键与规则不生效: {} — {reason}",
            path.display()
        ),
        Some(zonedeck_common::LoadNote::NewerSchema(reason)) => {
            log_warn!("{when}配置: {} — {reason}", path.display())
        }
    }
}

/// 把启动加载的说明写进日志。须在日志系统就绪之后调用。
fn log_startup_load(path: &Path, loaded: &StartupConfig) {
    if let Some(e) = &loaded.read_error {
        log_error!(
            "配置文件读取失败，已按默认配置启动，原有热键与规则本次不生效: {} — {e}",
            path.display()
        );
    }
    log_load_note(path, loaded.note.as_ref(), "启动");
}

/// 启动时是否该拉起配置程序：首次启动，或程序版本与上次运行的不一致。
/// `recorded` 为空一律当作版本已变。
fn should_open_settings(config_missing: bool, recorded: &str, current: &str) -> bool {
    config_missing || recorded != current
}

pub fn run(mut options: AgentOptions) {
    let loaded = options
        .preloaded
        .take()
        .unwrap_or_else(|| StartupConfig::load(&options.config_path));
    log_startup_load(&options.config_path, &loaded);
    let config_missing = loaded.missing;
    let mut config = loaded.config;
    i18n::set_from_pref(&config.setting.language);

    // 品牌改名迁移：把旧名称的自启注册迁到新名称。冒烟测试不碰系统级注册。
    if options.auto_quit_ms.is_none() {
        use crate::autostart::LegacyMigration;
        match crate::autostart::migrate_legacy(config.setting.autostart_admin) {
            LegacyMigration::NotNeeded => {}
            LegacyMigration::Done => {
                log_warn!("发现旧品牌（Boss Key）的自启注册，已迁移到新名称");
            }
            LegacyMigration::Failed(e) => {
                log_warn!("旧品牌自启迁移失败，保留旧注册待下次启动重试: {e}");
            }
        }
    }

    let open_settings = should_open_settings(
        config_missing,
        &config.app_version,
        zonedeck_common::APP_VERSION,
    );

    // 冒烟测试不拉起配置程序。
    if options.auto_quit_ms.is_none() && open_settings {
        let reason = if config_missing {
            "首次启动，拉起配置程序".to_string()
        } else {
            let was = if config.app_version.is_empty() {
                "未记录"
            } else {
                &config.app_version
            };
            format!(
                "更新后首次启动（{was} → {}），拉起配置程序",
                zonedeck_common::APP_VERSION
            )
        };
        logging::info(&reason);
        // 记录当前版本并落盘，避免下次启动重复弹出。
        config.app_version = zonedeck_common::APP_VERSION.to_string();
        if let Err(e) = config.save(&options.config_path) {
            log_warn!(
                "写入程序版本到配置失败，下次启动会重复拉起配置程序: {} — {e}",
                options.config_path.display()
            );
        }
        if let Some(path) = find_config_exe() {
            if let Err(e) = std::process::Command::new(&path).spawn() {
                log_warn!(
                    "启动时拉起配置程序失败（可能被安全软件拦截）: {} — {e}",
                    path.display()
                );
            }
        } else {
            log_warn!(
                "核心所在目录下找不到配置程序（config.exe / zonedeck-config.exe），启动时无法拉起设置界面"
            );
        }
    }

    // 代理窗口是热键与 IPC 的唯一收口，创建失败即核心无法工作。
    let hwnd = match create_agent_window() {
        Ok(hwnd) => hwnd,
        Err(e) => {
            log_error!(
                "创建代理窗口失败，核心无法启动: {}",
                crate::util::win_err(&e)
            );
            return;
        }
    };

    if options.enable_tray {
        unsafe {
            // 管理员进程默认收不到中等完整性 explorer 的 TaskbarCreated 广播，须显式放行。
            let _ = ChangeWindowMessageFilterEx(
                hwnd,
                crate::tray::taskbar_created_msg(),
                MSGFLT_ALLOW,
                None,
            );
        }
    }

    let (ipc_tx, ipc_rx) = channel::<(Command, Sender<Response>)>();

    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));

    let recovery_path = options
        .config_path
        .with_file_name(recovery::RECOVERY_FILE_NAME);

    let power_stats = PowerStatsStore::load(options.config_path.with_file_name(STATS_FILE_NAME));
    let effects_worker = EffectsWorker::spawn(WinEffects::new(exe_dir, power_stats.clone()));

    // 低级输入钩子挂在专职线程上，代理线程的重活不得拖慢全局输入。
    let input_hooks = InputHooks::spawn(hwnd);
    if input_hooks.is_none() {
        log_error!(
            "输入钩子线程未能就绪（失败原因见前一条记录），本次运行鼠标按键触发、四角触发与「不传递」热键均不可用"
        );
    }

    // 托盘图标随后由 sync_monitoring → refresh_runtime 按配置挂上。
    // 冒烟测试不弹通知：那会往用户的开始菜单写快捷方式（Toast 注册所需）。
    let toast_worker = if options.auto_quit_ms.is_some() {
        ToastWorker::silent()
    } else {
        ToastWorker::spawn()
    };
    let state = Box::new(RefCell::new(AgentState {
        config,
        config_path: options.config_path.clone(),
        recovery_path,
        controller: HideController::new(WindowsWindowManager, effects_worker.effects()),
        deck_stash: HashMap::new(),
        effects_worker: Some(effects_worker),
        power_stats,
        persist_warned: false,
        win_event_hook: None,
        tray: None,
        tray_icons: None,
        tray_allowed: options.enable_tray,
        tray_click_pending: false,
        tray_swallow_up: false,
        toast: toast_worker.sender(),
        toast_worker: Some(toast_worker),
        ipc_rx,
        input_hooks,
        float_window: None,
        monitoring: true,
        hotkeys_armed: false,
        registered_hotkeys: Vec::new(),
        hotkey_conflicts: ConflictMemo::default(),
    }));

    // 恢复文件存在即上次异常退出仍有窗口被隐藏。
    {
        let mut state = state.borrow_mut();
        if let Some(snapshot) = recovery::load(&state.recovery_path) {
            if snapshot.is_restorable(recovery::current_boot_time_ms()) {
                // 上一轮是被外部干掉的，用户的隐藏意图没变：核对无误的窗口继续藏着，
                // 不弹出来。对不上的只丢记录，并让用户知道。
                let outcome = state.controller.adopt_from(snapshot);
                if outcome.mismatched > 0 {
                    let released = if outcome.released > 0 {
                        format!("；另解除 {} 项进程副作用", outcome.released)
                    } else {
                        String::new()
                    };
                    logging::warn(&format!(
                        "上次异常退出后接管隐藏记录：{} 个窗口仍藏着，继续保持；{} 条记录与当初对不上（窗口已关闭、句柄被复用或已被显示出来），已丢弃{released}",
                        outcome.kept, outcome.mismatched
                    ));
                    if state.config.notifications.on_recovery_mismatch {
                        state.notify_with(
                            Msg::RecoveryMismatchTitle,
                            Msg::RecoveryMismatchBody,
                            &[
                                ("kept", &outcome.kept.to_string()),
                                ("lost", &outcome.mismatched.to_string()),
                            ],
                        );
                    }
                } else {
                    logging::info(&format!(
                        "上次异常退出后接管隐藏记录：{} 个窗口核对无误，继续保持隐藏",
                        outcome.kept
                    ));
                }
                // 记录已经变了，重新落盘；接管后没剩下什么时 save 内部会清掉文件。
                state.persist_recovery();
            } else {
                // 跨重启或旧版格式的快照中句柄与 PID 已失效，丢弃不恢复。
                logging::debug("恢复文件来自上一次开机或旧版本，其中的窗口句柄已失效，跳过恢复");
                recovery::clear(&state.recovery_path);
            }
        }
    }

    unsafe {
        SetWindowLongPtrW(
            hwnd,
            GWLP_USERDATA,
            &*state as *const RefCell<AgentState> as isize,
        );
    }

    {
        let mut state = state.borrow_mut();
        state.win_event_hook = WinEventHook::install(hwnd);
        if state.win_event_hook.is_none() {
            log_warn!("窗口事件钩子安装失败，隐藏记录仅在触发隐藏 / 恢复时维护");
        }
        state.sync_monitoring(hwnd);
    }

    let hwnd_value = hwnd.0 as isize;
    ipc_server::spawn(options.pipe_name.clone(), move |cmd| {
        let (reply_tx, reply_rx) = channel::<Response>();
        if ipc_tx.send((cmd, reply_tx)).is_err() {
            return Response::Error {
                message: i18n::t(Msg::ErrCoreExited).to_string(),
            };
        }
        unsafe {
            let hwnd = HWND(hwnd_value as *mut std::ffi::c_void);
            if PostMessageW(Some(hwnd), WM_APP_IPC, WPARAM(0), LPARAM(0)).is_err() {
                return Response::Error {
                    message: i18n::t(Msg::ErrNotifyCore).to_string(),
                };
            }
        }
        reply_rx
            .recv_timeout(IPC_REPLY_TIMEOUT)
            .unwrap_or(Response::Error {
                message: i18n::t(Msg::ErrCoreTimeout).to_string(),
            })
    });

    {
        let state = state.borrow();
        if state.config.notifications.on_start {
            state.notify(Msg::StartTitle, Msg::StartBody);
        }
    }

    if let Some(ms) = options.auto_quit_ms {
        unsafe {
            SetTimer(Some(hwnd), AUTO_QUIT_TIMER_ID, ms, None);
        }
    }

    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        loop {
            let ret = GetMessageW(&mut msg, None, 0, 0);
            if ret.0 <= 0 {
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        let _ = DestroyWindow(hwnd);
    }

    // 非 quit() 路径退出时兜底排干两条队列。
    if let Some(worker) = state.borrow_mut().effects_worker.take() {
        worker.shutdown(EFFECTS_SHUTDOWN_TIMEOUT);
    }
    state.borrow().power_stats.flush();
    if let Some(worker) = state.borrow_mut().toast_worker.take() {
        worker.shutdown(TOAST_SHUTDOWN_TIMEOUT);
    }

    drop(state);
}

#[cfg(test)]
mod tests {
    use super::{
        MENU_DECK_BASE, MENU_QUIT, MENU_SETTINGS, deck_index_from_menu_id, unique_deck_id,
    };
    use zonedeck_common::Deck;

    #[test]
    fn tray_menu_ids_map_back_to_their_deck() {
        assert_eq!(deck_index_from_menu_id(MENU_DECK_BASE, 3), Some(0));
        assert_eq!(deck_index_from_menu_id(MENU_DECK_BASE + 2, 3), Some(2));
    }

    /// 菜单刚弹完工作区就被删了，回传的 ID 会越界，不能拿去索引。
    #[test]
    fn a_stale_tray_menu_id_is_rejected() {
        assert_eq!(deck_index_from_menu_id(MENU_DECK_BASE + 3, 3), None);
        assert_eq!(deck_index_from_menu_id(MENU_DECK_BASE, 0), None);
    }

    /// 固定菜单项的 ID 落在工作区区段之外，不能被误认成工作区。
    #[test]
    fn fixed_menu_items_are_not_mistaken_for_decks() {
        assert_eq!(deck_index_from_menu_id(MENU_SETTINGS, 8), None);
        assert_eq!(deck_index_from_menu_id(MENU_QUIT, 8), None);
    }

    #[test]
    fn a_new_deck_id_never_collides_with_an_existing_one() {
        let decks: Vec<Deck> = ["deck-2", "deck-3"]
            .iter()
            .map(|id| Deck {
                id: id.to_string(),
                ..Deck::default()
            })
            .collect();
        let id = unique_deck_id(&decks, "deck-2".to_string());
        assert!(!decks.iter().any(|d| d.id == id), "撞名时须换一个: {id}");
    }

    use super::*;

    #[test]
    fn settings_open_on_first_run_and_after_every_version_change() {
        assert!(
            should_open_settings(true, "", "3.1.0"),
            "首次启动（无配置文件）须拉起配置程序"
        );
        assert!(
            should_open_settings(false, "3.0.0", "3.1.0"),
            "程序版本变了须拉起配置程序"
        );
        assert!(
            should_open_settings(false, "", "3.1.0"),
            "更早的版本没记过程序版本，视为版本已变"
        );
        assert!(
            !should_open_settings(false, "3.1.0", "3.1.0"),
            "版本没变就别每次启动都弹窗"
        );
        assert!(
            should_open_settings(false, "3.1.0", "3.1.0-rc.2"),
            "回退到预发布版也是版本变动"
        );
    }

    #[test]
    fn only_newly_occupied_hotkeys_are_worth_a_toast() {
        let hide = (HK_HIDE, Msg::HotkeyNameHideShow, "Ctrl+Q".to_string());
        let close = (HK_CLOSE, Msg::HotkeyNameCloseApp, "Win+Esc".to_string());
        let mut memo = ConflictMemo::default();

        assert_eq!(
            memo.refresh(std::slice::from_ref(&hide)),
            vec![(Msg::HotkeyNameHideShow, "Ctrl+Q".to_string())]
        );
        assert!(
            memo.refresh(std::slice::from_ref(&hide)).is_empty(),
            "重注册同一条被占用的热键不该再提醒一次"
        );
        assert_eq!(
            memo.refresh(&[hide.clone(), close]),
            vec![(Msg::HotkeyNameCloseApp, "Win+Esc".to_string())],
            "只提醒新增的那条"
        );

        assert!(memo.refresh(&[]).is_empty(), "占用消失时无话可说");
        assert_eq!(
            memo.refresh(&[hide]),
            vec![(Msg::HotkeyNameHideShow, "Ctrl+Q".to_string())],
            "冲突消失后再出现，值得重新提醒"
        );
    }

    #[test]
    fn hotkey_occupied_is_named_explicitly() {
        let e = windows::core::Error::from_hresult(
            windows::Win32::Foundation::ERROR_HOTKEY_ALREADY_REGISTERED.to_hresult(),
        );
        assert_eq!(
            hotkey_failure_message("隐藏", "Ctrl+Q", &e),
            "隐藏热键注册失败，已被其他程序占用，该热键不生效: Ctrl+Q"
        );
    }

    /// 用重复注册制造真实的占用冲突，验证 RegisterHotKey 确实报出 1409。
    #[test]
    fn duplicate_registration_really_yields_the_occupied_message() {
        unsafe {
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("Static"),
                w!("ZoneDeckHotkeyTestWindow"),
                WS_OVERLAPPED,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                0,
                0,
                None,
                None,
                None,
                None,
            )
            .expect("创建测试窗口失败");

            // F24 + 三修饰键，避免与真实热键冲突。
            let modifiers =
                crate::hotkey::MOD_CONTROL | crate::hotkey::MOD_ALT | crate::hotkey::MOD_SHIFT;
            register(hwnd, HK_HIDE, modifiers, 0x87).expect("首次注册应成功");
            let e = register(hwnd, HK_CLOSE, modifiers, 0x87).expect_err("重复注册同一组合应失败");

            assert!(
                hotkey_failure_message("隐藏", "Ctrl+Alt+Shift+F24", &e)
                    .contains("已被其他程序占用"),
                "真实的占用冲突应被识别为占用，而非退化成裸错误码: {}",
                crate::util::win_err(&e)
            );

            let _ = UnregisterHotKey(Some(hwnd), HK_HIDE);
            let _ = DestroyWindow(hwnd);
        }
    }

    #[test]
    fn other_hotkey_failures_report_the_error_code_instead_of_guessing() {
        // 非 1409 的失败应带出真实错误码。
        let e = windows::core::Error::from_hresult(windows::core::HRESULT(0x8007_0005u32 as i32));
        let text = hotkey_failure_message("关闭", "Win+Esc", &e);
        assert!(!text.contains("已被其他程序占用"), "不应猜测原因: {text}");
        assert!(text.contains("Win+Esc"), "应带出热键: {text}");
        assert!(text.contains("0x80070005"), "应带出系统错误码: {text}");
    }
}

/// 托盘菜单项 ID 反查工作区下标。
///
/// 菜单项 ID 由 Windows 原样回传，越界的（菜单刚显示完工作区就被删了）
/// 必须挡掉，不能拿去索引。
fn deck_index_from_menu_id(id: usize, deck_count: usize) -> Option<usize> {
    let index = id.checked_sub(MENU_DECK_BASE)?;
    (index < deck_count).then_some(index)
}

/// 挑一个没被占用的工作区 id；同名时追加序号。
fn unique_deck_id(decks: &[Deck], mut candidate: String) -> String {
    let mut n = decks.len() + 1;
    while decks.iter().any(|d| d.id == candidate) {
        n += 1;
        candidate = format!("deck-{n}");
    }
    candidate
}
