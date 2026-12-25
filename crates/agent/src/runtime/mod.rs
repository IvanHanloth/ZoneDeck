//! 代理窗口：热键、鼠标、IPC 与托盘的唯一收口。
//!
//! [`AgentState`] 是编排者，持有运行期状态并驱动消息循环。它的方法按职责分在
//! 各子模块里，各占一个 `impl` 块：
//!
//! | 模块          | 管什么                                 |
//! |---------------|----------------------------------------|
//! | [`hotkeys`]   | 热键的注册、撤销与占用记忆（自带状态） |
//! | [`decks`]     | 工作区的切换、寄存与取回               |
//! | [`adopt`]     | 新窗口临时归入启用的工作区             |
//! | [`sets`]      | 窗口组的显示 / 隐藏与跟随主隐藏        |
//! | [`gestures`]  | 鼠标按键、四角与空闲隐藏的派发         |
//! | [`hide_flow`] | 隐藏 / 恢复的编排                      |
//! | [`guard`]     | 访问密码：放出受保护的窗口前先验证     |
//! | [`capture`]   | 收录当前窗口                           |
//! | [`tray_ui`]   | 托盘图标、角标与通知                   |
//! | [`app_icons`] | 隐藏其他程序的托盘图标                 |
//! | [`persist`]   | 配置与恢复快照落盘                     |
//! | [`commands`]  | IPC 命令的执行                         |
//! | [`menu`]      | 托盘菜单的构建                         |
//! | [`click`]     | 托盘单击 / 双击的语义                  |
//! | [`log_fmt`]   | 日志文案的格式化                       |

mod adopt;
mod app_icons;
mod capture;
mod click;
mod commands;
mod decks;
mod gestures;
mod guard;
mod hide_flow;
mod hotkeys;
mod log_fmt;
mod menu;
mod persist;
mod sets;
mod tray_ui;
mod usage;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use decks::deck_index_from_menu_id;
use guard::GuardedAction;
use hotkeys::{
    HK_CAPTURE_DECK, HK_CAPTURE_WINDOWS, HK_CLOSE, HK_DECK_BASE, HK_DECK_CYCLE, HK_HIDE,
    HK_HIDE_FOREGROUND, HK_HIDE_ONLY, HK_SET_BASE, HK_SHOW_ONLY, HotkeyConflict, HotkeyRegistry,
};
use log_fmt::{log_hide, log_show};
use menu::{toggle_auto_hide, toggle_autostart};

pub use commands::forward_open_settings;
use commands::{find_config_exe, launch_settings};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW, DestroyWindow,
    DispatchMessageW, GWLP_USERDATA, GetMessageW, GetWindowLongPtrW, KillTimer, MSG, MSGFLT_ALLOW,
    PostMessageW, PostQuitMessage, RegisterClassW, SetTimer, SetWindowLongPtrW, TranslateMessage,
    WINDOW_EX_STYLE, WM_APP, WM_COMMAND, WM_DESTROY, WM_HOTKEY, WM_TIMER, WNDCLASSW, WS_OVERLAPPED,
};
use windows::core::{PCWSTR, w};
use zonedeck_common::ipc::{Command, Response};
use zonedeck_common::{ARG_ABOUT, ARG_RESTORE, Config, LoadNote};

use std::collections::{HashMap, HashSet};
use zonedeck_platform::effects::WinEffects;
use zonedeck_platform::effects_worker::{AsyncEffects, EffectsWorker};
use zonedeck_platform::ui::float_window::{FLOAT_MENU, FLOAT_TOGGLE, FloatWindow, WM_APP_FLOAT};
use zonedeck_platform::ui::guard_prompt::{self, WM_GUARD_PROMPT};
use zonedeck_platform::ui::osd::Osd;

use zonedeck_common::{log_error, log_warn};
use zonedeck_domain::hide::{DormantState, HideController};
use zonedeck_domain::recovery;
use zonedeck_domain::stats::{PowerStatsStore, STATS_FILE_NAME};
use zonedeck_domain::usage::{USAGE_FILE_NAME, UsageStore};
use zonedeck_platform::i18n::{self, Msg};
use zonedeck_platform::input::hooks::InputHooks;
use zonedeck_platform::input::keyboard::WM_KEY_TRIGGER;
use zonedeck_platform::input::listen::WM_GUARD_KEY;
use zonedeck_platform::input::mouse::{BUTTON_COUNT, WM_MOUSE_TRIGGER};
use zonedeck_platform::logging;
use zonedeck_platform::ui::toast::{ToastSender, ToastWorker};
use zonedeck_platform::ui::tray::TrayIcon;
use zonedeck_platform::ui::tray_badge::TrayIconSet;
use zonedeck_platform::win_event::{WM_APP_WINEVENT, WinEventHook};
use zonedeck_platform::window::WindowsWindowManager;

use crate::ipc;

/// IPC 线程投递命令用的窗口消息。
const WM_APP_IPC: u32 = WM_APP + 1;
/// 托盘图标的回调消息；`lparam` 携带鼠标消息，集成测试据此模拟点击。
pub const WM_APP_TRAY: u32 = WM_APP + 2;

const MENU_SETTINGS: usize = 1001;
const MENU_TOGGLE: usize = 1002;
const MENU_QUIT: usize = 1003;
const MENU_AUTOSTART: usize = 1004;
const MENU_RESTORE: usize = 1005;
const MENU_ABOUT: usize = 1006;
/// 托盘菜单「自动隐藏」；集成测试据此模拟菜单点击。
pub const MENU_AUTO_HIDE: usize = 1007;
/// 托盘菜单里工作区条目的 ID 起点：第 i 个工作区占 `MENU_DECK_BASE + i`。
/// 与上面几项留出足够间距，加菜单项时不必回头挪。
const MENU_DECK_BASE: usize = 1100;
/// 托盘菜单里窗口组条目的 ID 起点：第 i 个窗口组占 `MENU_SET_BASE + i`。
/// 工作区最多也排不到这里，两段不会重叠。
const MENU_SET_BASE: usize = 3000;

const AUTO_QUIT_TIMER_ID: usize = 10;
const AUTO_HIDE_TIMER_ID: usize = 11;
/// 监控停用看门狗：配置程序停用监控后须持续心跳，超时未收到就恢复监控。
const SUSPEND_GUARD_TIMER_ID: usize = 12;
/// 托盘图标挂载重试间隔。
const TRAY_RETRY_TIMER_ID: usize = 13;
/// 单击后等双击判定的定时器；到点即认定为单击。
const TRAY_CLICK_TIMER_ID: usize = 14;
/// 监听按键序列时，长时间没有按对第一个键就取消。
const GUARD_LISTEN_TIMER_ID: usize = 15;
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
    pub note: Option<LoadNote>,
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

    /// 更新后首次启动时，把当前版本记进配置，之后的启动不再当作刚更新而弹出配置界面。
    /// 没有配置、读取失败或带有待告知的说明时不动，留给 [`run`] 照常处理。
    pub fn record_version(&mut self, path: &Path) {
        if self.missing
            || self.read_error.is_some()
            || self.note.is_some()
            || self.config.app_version == zonedeck_common::APP_VERSION
        {
            return;
        }
        self.config.app_version = zonedeck_common::APP_VERSION.to_string();
        if let Err(e) = self.config.save(path) {
            log_warn!("写入程序版本到配置失败: {} — {e}", path.display());
        }
    }
}

pub struct AgentOptions {
    pub config_path: PathBuf,
    pub pipe_name: String,
    pub enable_tray: bool,
    pub auto_quit_ms: Option<u32>,
    /// 启动时发现作用域迁移就写回配置，下次启动不再提示；冒烟入口关掉它，不改写用户的配置。
    pub persist_migration: bool,
    /// 已加载好的配置；`None` 时由 [`run`] 自行加载。见 [`StartupConfig`]。
    pub preloaded: Option<StartupConfig>,
    /// 登录时自动启动的：更新后首次启动也不弹出配置界面。
    pub at_login: bool,
}

impl AgentOptions {
    pub fn standard(config_path: PathBuf) -> Self {
        Self {
            config_path,
            pipe_name: zonedeck_common::ipc::PIPE_NAME.to_string(),
            enable_tray: true,
            auto_quit_ms: None,
            persist_migration: true,
            preloaded: None,
            at_login: false,
        }
    }
}

struct AgentState {
    /// 代理窗口自己。
    hwnd: HWND,
    /// 冒烟与集成测试：到点自动退出，访问密码输入框也不抢焦点。
    smoke: bool,
    config: Config,
    config_path: PathBuf,
    recovery_path: PathBuf,
    controller: HideController<WindowsWindowManager, AsyncEffects>,
    /// 副作用专职线程；退出时须 shutdown 排干队列。
    effects_worker: Option<EffectsWorker>,
    /// 能效成绩单；与副作用线程共用，退出前须 flush。
    power_stats: Arc<PowerStatsStore>,
    /// 匿名用量账本；只写本地文件，由配置程序代为上报。退出前须 flush。
    usage: Arc<UsageStore>,
    /// 恢复文件写入失败是否已提醒过（每次运行只提醒一次）。
    persist_warned: bool,
    /// 已提醒过配置写不进去；写成功后清零。
    config_warned: bool,
    /// 窗口事件钩子（销毁 / 显示 / 改标题）。
    win_event_hook: Option<WinEventHook>,
    tray: Option<TrayIcon>,
    /// 托盘图标的角标变体缓存；未启用托盘时为 None。
    tray_icons: Option<TrayIconSet>,
    /// 被藏起来的其他程序的托盘图标。
    app_icons: app_icons::AppIcons,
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
    /// 手势绑定表、挂起的短连击与窗口组的空闲闩，见 [`gestures`]。
    gestures: gestures::Gestures,
    /// 上一轮在监控中算出的「要不要装鼠标钩子」；只在它变了时记一次日志。
    /// 监控停用时清空，恢复监控算一次变化。
    mouse_hook_wanted: Option<bool>,
    float_window: Option<FloatWindow>,
    /// 切换工作区的屏幕提示窗口；首次需要时才创建，之后复用。
    osd: Option<Osd>,
    /// 屏幕提示窗口创建失败是否已记过日志（每次运行只记一次）。
    osd_failed: bool,
    /// 「还没有绑定窗口」是否已提示过（每次运行只提示一次）。
    nothing_bound_hinted: bool,
    /// 是否正在监听热键与鼠标（见 `Command::SetHotkeys`）。
    monitoring: bool,
    /// 热键在系统里的注册与占用记忆。
    hotkeys: HotkeyRegistry,
    /// 各工作区休眠期间寄存的隐藏记录，键为工作区 id。
    /// 当前启用的那个不在这里——它的记录就在 `controller` 手上。
    deck_stash: HashMap<String, DormantState>,
    /// 隐藏着的窗口组寄存的记录，键为窗口组 id；在这里就是隐藏着。
    set_stash: HashMap<String, DormantState>,
    /// 窗口组藏着的窗口是从哪些工作区的隐藏记录里转来的，见 [`AgentState::note_taken`]。
    taken_from: HashMap<i64, Vec<String>>,
    /// 等着验证访问密码的动作，见 [`guard`]。
    guard: guard::GuardState,
    /// 新窗口的临时归属，见 [`adopt`]。
    adoption: adopt::Adoption,
    /// 因切换工作区才藏进抽屉的窗口；与隐藏热键藏起来、随工作区一起寄存的区分开。
    /// 常驻窗口只从抽屉里放出这一类。
    switch_hidden: HashSet<i64>,
    /// 主隐藏顺带藏起来的「跟随主隐藏」窗口组，主显示时一并放出；手动切换过的移出。
    main_followers: Vec<String>,
    /// 核心自行写配置的次数，经 `Response::Status` 回报给配置界面。
    config_rev: u64,
}

impl AgentState {
    /// 让热键与鼠标钩子对齐 `self.monitoring`。幂等：已是目标状态时什么都不做。
    fn sync_monitoring(&mut self, hwnd: HWND) {
        let fresh = self.hotkeys.sync(
            self.monitoring,
            hwnd,
            &self.config,
            self.input_hooks.as_ref(),
        );
        self.report_hotkey_conflicts(fresh);
        self.refresh_runtime(hwnd);
    }

    /// 为新出现的热键冲突各弹一条提醒：被其他程序占用的可改走键盘钩子，与自己重复的须换组合。
    fn report_hotkey_conflicts(&self, fresh: Vec<HotkeyConflict>) {
        self.usage.add("hotkey_conflicts", fresh.len() as u64);
        for conflict in fresh {
            let (name, hotkey) = (conflict.name.as_str(), conflict.raw.as_str());
            match &conflict.duplicate_of {
                Some(other) => self.notify_with(
                    Msg::HotkeyDuplicateTitle,
                    Msg::HotkeyDuplicateBody,
                    &[("name", name), ("other", other), ("hotkey", hotkey)],
                ),
                None => self.notify_with(
                    Msg::HotkeyConflictTitle,
                    Msg::HotkeyConflictBody,
                    &[("name", name), ("hotkey", hotkey)],
                ),
            }
        }
    }

    fn request_quit(&mut self, reason: &'static str, trigger: Trigger) {
        self.request(vec![GuardedAction::Quit { reason }], trigger);
    }

    fn refresh_runtime(&mut self, hwnd: HWND) {
        // 启用工作区与各窗口组的手势、空闲隐藏；关掉的通道当作没配。
        self.configure_gestures(hwnd);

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
        // 关掉屏幕提示就把窗口收掉；打开时等下一次切换再按需创建。
        if !self.config.notifications.deck_switch_osd {
            self.osd = None;
        }

        self.sync_tray_presence(hwnd);
        self.update_tray_icon();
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
    state.cancel_auth("核心退出");
    // 启用工作区、各工作区抽屉与各窗口组里藏着的窗口都还回来。
    let parked: Vec<String> = state.deck_stash.keys().cloned().collect();
    let mut outcomes = vec![state.controller.show()];
    outcomes.extend(state.release_all_sets());
    outcomes.extend(
        state
            .release_stashes(parked)
            .into_iter()
            .map(|(_, outcome)| outcome),
    );
    for outcome in outcomes {
        if outcome.shown > 0 || outcome.stale > 0 {
            log_show(Trigger::Quit, outcome);
        }
    }
    state.persist_recovery();
    state
        .hotkeys
        .sync(false, hwnd, &state.config, state.input_hooks.as_ref());
    // 先摘钩子，退出过程中不再有输入事件进来。
    state.input_hooks = None;
    state.app_icons.shutdown();
    // 确保退出前解冻 / 取消静音已生效。
    if let Some(worker) = state.effects_worker.take() {
        worker.shutdown(EFFECTS_SHUTDOWN_TIMEOUT);
    }
    // 队列已排干，末尾那批解冻的时长都结算完了，此时落盘才是完整的。
    state.power_stats.flush();
    state.usage.flush();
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
    if msg != 0 && msg == zonedeck_platform::ui::tray::taskbar_created_msg() {
        if let Some(tray) = &mut state.tray {
            tray.on_taskbar_created();
        }
        state.app_icons.on_taskbar_created();
        return LRESULT(0);
    }

    match msg {
        WM_HOTKEY | WM_KEY_TRIGGER => {
            match wparam.0 as i32 {
                HK_HIDE => {
                    state.apply_toggle(Trigger::Hotkey);
                }
                HK_CLOSE => state.request_quit("关闭热键", Trigger::Hotkey),
                HK_HIDE_ONLY => state.apply_hide(Trigger::Hotkey),
                HK_SHOW_ONLY => {
                    state.apply_show(Trigger::Hotkey);
                }
                HK_HIDE_FOREGROUND => state.apply_hide_foreground(Trigger::Hotkey),
                HK_DECK_CYCLE => {
                    state.cycle_deck(Trigger::Hotkey);
                }
                HK_CAPTURE_WINDOWS => state.apply_capture_windows(hwnd, Trigger::Hotkey),
                HK_CAPTURE_DECK => state.apply_capture_as_deck(Trigger::Hotkey),
                id if id >= HK_SET_BASE => {
                    let i = (id - HK_SET_BASE) as usize;
                    if let Some(set) = state.config.sets.get(i) {
                        let target = set.id.clone();
                        state.toggle_set(&target, Trigger::Hotkey);
                    }
                }
                id if id >= HK_DECK_BASE => {
                    // ID 里带着工作区的序号，据此反查是哪一个。
                    let i = (id - HK_DECK_BASE) as usize;
                    if let Some(deck) = state.config.decks.get(i) {
                        let target = deck.id.clone();
                        state.switch_deck(&target, Trigger::Hotkey);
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
                quit(state, hwnd, commands::QUIT_BY_IPC);
            }
            LRESULT(0)
        }
        WM_APP_TRAY => {
            click::on_tray_message(state, hwnd, lparam.0 as u32);
            LRESULT(0)
        }
        WM_APP_FLOAT => {
            match wparam.0 {
                // 双击悬浮窗触发。
                FLOAT_TOGGLE => {
                    state.apply_toggle(Trigger::FloatWindow);
                }
                FLOAT_MENU => state.with_modal_menu(|_| {
                    zonedeck_platform::ui::float_window::show_float_menu(
                        hwnd,
                        MENU_SETTINGS,
                        MENU_QUIT,
                    );
                }),
                _ => {}
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            match wparam.0 & 0xFFFF {
                MENU_SETTINGS => launch_settings(state, None),
                MENU_RESTORE => launch_settings(state, Some(ARG_RESTORE)),
                MENU_ABOUT => launch_settings(state, Some(ARG_ABOUT)),
                MENU_TOGGLE => {
                    state.apply_toggle(Trigger::TrayMenu);
                }
                MENU_AUTO_HIDE => toggle_auto_hide(state, hwnd),
                MENU_AUTOSTART => toggle_autostart(state),
                MENU_QUIT => state.request_quit("托盘菜单", Trigger::TrayMenu),
                id if id >= MENU_SET_BASE => {
                    if let Some(set) = state.config.sets.get(id - MENU_SET_BASE) {
                        let target = set.id.clone();
                        state.toggle_set(&target, Trigger::TrayMenu);
                    }
                }
                id => {
                    if let Some(i) = deck_index_from_menu_id(id, state.config.decks.len())
                        && let Some(deck) = state.config.decks.get(i)
                    {
                        let target = deck.id.clone();
                        state.switch_deck(&target, Trigger::TrayMenu);
                    }
                }
            }
            LRESULT(0)
        }
        WM_MOUSE_TRIGGER => {
            // 隐藏一律生效，恢复取决于各自的开关；触发谁由绑定表定。
            state.on_mouse_trigger(hwnd, wparam.0, lparam.0);
            LRESULT(0)
        }
        WM_GUARD_PROMPT => {
            state.on_guard_prompt(wparam.0, lparam.0);
            LRESULT(0)
        }
        WM_GUARD_KEY => {
            state.on_guard_key(wparam.0, lparam.0);
            LRESULT(0)
        }
        WM_TIMER => {
            match wparam.0 {
                // 定时器消息谁都能投递，非冒烟运行时不认，免得绕开退出前的密码。
                AUTO_QUIT_TIMER_ID if state.smoke => {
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
                TRAY_CLICK_TIMER_ID => click::on_click_timer(state, hwnd),
                AUTO_HIDE_TIMER_ID => state.on_idle_tick(),
                GUARD_LISTEN_TIMER_ID => state.on_listen_timeout(),
                // 挂起的短连击到点：连击窗口里没有下一下。
                id if (gestures::CLICK_DEFER_TIMER_BASE
                    ..gestures::CLICK_DEFER_TIMER_BASE + BUTTON_COUNT)
                    .contains(&id) =>
                {
                    state.on_deferred_click(hwnd, id - gestures::CLICK_DEFER_TIMER_BASE);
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

/// 记录 [`Config::load_reporting`] 的说明：解析失败记错误，其余记警告。
fn log_load_note(path: &Path, note: Option<&LoadNote>, when: &str) {
    match note {
        None => {}
        Some(LoadNote::Corrupt(reason)) => log_error!(
            "{when}时配置解析失败，已按默认配置生效，原有热键与规则不生效: {} — {reason}",
            path.display()
        ),
        Some(note @ (LoadNote::NewerSchema(_) | LoadNote::ScopeMigrated(_))) => {
            log_warn!("{when}配置: {} — {}", path.display(), note.message())
        }
    }
}

/// 发生作用域迁移时写回配置，下次启动不再重复提示；返回通知该用哪条正文。
fn persist_scope_migration(path: &Path, loaded: &StartupConfig) -> Option<Msg> {
    let Some(LoadNote::ScopeMigrated(_)) = &loaded.note else {
        return None;
    };
    if let Err(e) = loaded.config.save(path) {
        log_warn!(
            "写回迁移后的配置失败，下次启动会再次提示: {} — {e}",
            path.display()
        );
    }
    // 手势已回到工作区级，迁移只剩「隐藏类热键与选项改为全局」这一项。
    Some(Msg::ScopeMigratedBody)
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

/// 该拉起时要不要先不拉：登录时自动启动的不弹界面，此刻屏幕前未必是用户自己。
/// 连配置都没有的除外，那说明用户还没设置过。
fn keep_settings_closed(config_missing: bool, at_login: bool) -> bool {
    at_login && !config_missing
}

/// 核对开机自启项是否还指向本程序，失效或重复的就地修好。
fn repair_autostart(admin: bool) {
    use zonedeck_platform::autostart::{Autostart, Repair};
    let Ok(auto) = Autostart::standard() else {
        return;
    };
    match auto.repair(admin) {
        Repair::NotNeeded => {}
        Repair::Done => logging::info("开机自启项已失效、重复或格式过旧，已更新"),
        Repair::Failed(e) => {
            log_warn!("开机自启项指向的程序已不存在，重新注册失败，登录时不会自动启动: {e}");
        }
    }
    // 旧版本切换失败也报成功，会留下「开关开着、实际是普通权限」。提权要用户点头，这里只记下来。
    if admin && auto.runs_as_admin() == Some(false) {
        log_warn!(
            "已开启「以管理员身份自启」，但自启项是普通权限；请在配置界面的「通用设置」里重新授权"
        );
    }
}

pub fn run(mut options: AgentOptions) {
    let loaded = options
        .preloaded
        .take()
        .unwrap_or_else(|| StartupConfig::load(&options.config_path));
    // 先定好语言，迁移说明才按用户的语言记进日志。
    i18n::set_from_pref(&loaded.config.setting.language);
    log_startup_load(&options.config_path, &loaded);
    let config_missing = loaded.missing;
    let migrated_body = options
        .persist_migration
        .then(|| persist_scope_migration(&options.config_path, &loaded))
        .flatten();
    let mut config = loaded.config;

    // 品牌改名迁移：把旧名称的自启注册迁到新名称。冒烟测试不碰系统级注册。
    if options.auto_quit_ms.is_none() {
        use zonedeck_platform::autostart::LegacyMigration;
        match zonedeck_platform::autostart::migrate_legacy(config.setting.autostart_admin) {
            LegacyMigration::NotNeeded => {}
            LegacyMigration::Done => {
                log_warn!("发现旧品牌（Boss Key）的自启注册，已迁移到新名称");
            }
            LegacyMigration::Failed(e) => {
                log_warn!("旧品牌自启迁移失败，保留旧注册待下次启动重试: {e}");
            }
        }
        repair_autostart(config.setting.autostart_admin);
    }

    let open_settings = should_open_settings(
        config_missing,
        &config.app_version,
        zonedeck_common::APP_VERSION,
    );

    // 通知要等核心就绪才发得出去，先记着。
    let mut config_unwritable = false;
    // 冒烟测试不拉起配置程序。
    if options.auto_quit_ms.is_none() && open_settings {
        let quiet = keep_settings_closed(config_missing, options.at_login);
        let reason = if config_missing {
            "首次启动，拉起配置程序".to_string()
        } else {
            let was = if config.app_version.is_empty() {
                "未记录"
            } else {
                &config.app_version
            };
            format!(
                "更新后首次启动（{was} → {}），{}",
                zonedeck_common::APP_VERSION,
                if quiet {
                    "登录时自动启动，不拉起配置程序"
                } else {
                    "拉起配置程序"
                }
            )
        };
        logging::info(&reason);
        // 记录当前版本并落盘，避免下次启动重复弹出。
        config.app_version = zonedeck_common::APP_VERSION.to_string();
        if let Err(e) = config.save(&options.config_path) {
            config_unwritable = true;
            log_warn!(
                "写入程序版本到配置失败，下次启动会重复拉起配置程序: {} — {e}",
                options.config_path.display()
            );
        }
        if quiet {
            // 版本已记下，下次照常。
        } else if let Some(path) = find_config_exe() {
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
                zonedeck_platform::wide::win_err(&e)
            );
            return;
        }
    };

    if options.enable_tray {
        unsafe {
            // 管理员进程默认收不到中等完整性 explorer 的 TaskbarCreated 广播，须显式放行。
            let _ = ChangeWindowMessageFilterEx(
                hwnd,
                zonedeck_platform::ui::tray::taskbar_created_msg(),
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
    let usage = UsageStore::load(
        options.config_path.with_file_name(USAGE_FILE_NAME),
        usage::consented(&config),
    );
    usage.add("starts", 1);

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
        hwnd,
        smoke: options.auto_quit_ms.is_some(),
        config,
        config_path: options.config_path.clone(),
        recovery_path,
        controller: HideController::new(WindowsWindowManager, effects_worker.effects()),
        deck_stash: HashMap::new(),
        set_stash: HashMap::new(),
        taken_from: HashMap::new(),
        guard: guard::GuardState::default(),
        adoption: adopt::Adoption::default(),
        switch_hidden: HashSet::new(),
        main_followers: Vec::new(),
        effects_worker: Some(effects_worker),
        power_stats,
        usage,
        persist_warned: false,
        config_warned: false,
        win_event_hook: None,
        tray: None,
        tray_icons: None,
        app_icons: app_icons::AppIcons::default(),
        tray_allowed: options.enable_tray,
        tray_click_pending: false,
        tray_swallow_up: false,
        toast: toast_worker.sender(),
        toast_worker: Some(toast_worker),
        ipc_rx,
        input_hooks,
        gestures: gestures::Gestures::default(),
        mouse_hook_wanted: None,
        float_window: None,
        osd: None,
        osd_failed: false,
        nothing_bound_hinted: false,
        monitoring: true,
        hotkeys: HotkeyRegistry::default(),
        config_rev: 0,
    }));

    // 恢复文件存在即上次异常退出仍有窗口被隐藏。
    {
        let mut state = state.borrow_mut();
        if let Some(snapshot) = recovery::load(&state.recovery_path) {
            if snapshot.is_restorable(zonedeck_platform::clock::boot_time_ms()) {
                // 上次异常退出：核对无误的窗口在原来的工作区或窗口组里继续藏着，对不上的丢弃记录并通知。
                let outcome = state.adopt_recovery(snapshot);
                state.usage.add("crash_recoveries", 1);
                state
                    .usage
                    .add("recovery_lost_windows", outcome.mismatched as u64);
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
            log_warn!(
                "窗口事件钩子安装失败，隐藏记录仅在触发隐藏 / 恢复时维护，新窗口也不会临时归入工作区"
            );
        }
        // 启动时已在的窗口一律算见过，永不临时归入工作区。
        state.adoption.seed();
        state.sync_monitoring(hwnd);
        state.resume_app_icons();
    }

    let hwnd_value = hwnd.0 as isize;
    ipc::spawn(options.pipe_name.clone(), move |cmd| {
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
        let mut state = state.borrow_mut();
        if state.config.notifications.on_start {
            state.notify(Msg::StartTitle, Msg::StartBody);
        }
        if let Some(body) = migrated_body {
            state.notify(Msg::ScopeMigratedTitle, body);
        }
        if config_unwritable {
            state.warn_config_unwritable();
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
            if guard_prompt::translate(&msg) {
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        let _ = DestroyWindow(hwnd);
    }

    // 非 quit() 路径退出时兜底放出托盘图标，并排干两条队列。
    state.borrow_mut().app_icons.shutdown();
    if let Some(worker) = state.borrow_mut().effects_worker.take() {
        worker.shutdown(EFFECTS_SHUTDOWN_TIMEOUT);
    }
    state.borrow().power_stats.flush();
    state.borrow().usage.flush();
    if let Some(worker) = state.borrow_mut().toast_worker.take() {
        worker.shutdown(TOAST_SHUTDOWN_TIMEOUT);
    }

    drop(state);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_launches_stay_quiet_unless_there_is_no_config_yet() {
        assert!(keep_settings_closed(false, true));
        assert!(!keep_settings_closed(true, true), "还没设置过，照常引导");
        assert!(
            !keep_settings_closed(false, false),
            "用户自己启动的照常弹出"
        );
    }

    #[test]
    fn recording_the_version_keeps_the_next_instance_quiet() {
        let dir = std::env::temp_dir().join(format!("zonedeck-version-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");

        let mut first_run = StartupConfig::load(&path);
        first_run.record_version(&path);
        assert!(!path.exists(), "还没设置过的，照常走首次启动");

        let old = Config {
            app_version: "0.0.1".to_string(),
            ..Config::default()
        };
        old.save(&path).unwrap();
        StartupConfig::load(&path).record_version(&path);
        let next = StartupConfig::load(&path);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(!should_open_settings(
            next.missing,
            &next.config.app_version,
            zonedeck_common::APP_VERSION
        ));
    }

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
    fn a_scope_migration_is_saved_so_the_next_start_stays_quiet() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        std::fs::write(
            &path,
            r#"{
                "version": "v3.3.0.0",
                "hotkey": {"hide_hotkey": "F12"},
                "decks": [{"id": "a"}, {"id": "b", "overrides": {"hide_hotkey": "Ctrl+W"}}],
                "active_deck": "a",
                "global_scope": {"hide_hotkey": "F12"}
            }"#,
        )
        .unwrap();

        assert!(
            persist_scope_migration(&path, &StartupConfig::load(&path)).is_some(),
            "首次启动应提示迁移"
        );
        assert!(
            persist_scope_migration(&path, &StartupConfig::load(&path)).is_none(),
            "写回之后再启动不再提示"
        );
    }

    /// 手势回到工作区级之后，v3.3.1 的工作区手势覆盖原样保留，不再报迁移。
    #[test]
    fn deck_gesture_overrides_no_longer_count_as_a_migration() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gestures.json");
        std::fs::write(
            &path,
            r#"{
                "version": "v3.3.1.0",
                "decks": [
                    {"id": "a"},
                    {"id": "b", "overrides": {"mouse": {"right": {"enabled": true}}}}
                ],
                "active_deck": "a"
            }"#,
        )
        .unwrap();
        let loaded = StartupConfig::load(&path);
        assert!(persist_scope_migration(&path, &loaded).is_none());
        assert!(loaded.config.effective_scope("b").mouse.right.enabled);
    }
}
