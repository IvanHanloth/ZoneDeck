//! 通用设置：隐藏行为、能效控制、日志、语言、通知与 VerHub。
//!
//! 其中随工作区切换的那些字段另见 [`super::deck`]。

use serde::{Deserialize, Serialize};

use crate::i18n::LANG_AUTO;

use super::default_true;
use super::hotkey::{DEFAULT_MULTI_CLICK_MS, MAX_MULTI_CLICK_MS, MIN_MULTI_CLICK_MS, MouseSetting};
use super::tray::{TRAY_ACTION_NONE, TRAY_ACTION_TOGGLE, TrayBadges, TrayClicks};

/// 日志输出等级的取值。低于所选等级的日志不写入文件。
pub const LOG_LEVEL_DEBUG: &str = "debug";
pub const LOG_LEVEL_INFO: &str = "info";
pub const LOG_LEVEL_WARN: &str = "warn";
pub const LOG_LEVEL_ERROR: &str = "error";
/// 由低到高的全部合法等级。
pub const LOG_LEVELS: [&str; 4] = [
    LOG_LEVEL_DEBUG,
    LOG_LEVEL_INFO,
    LOG_LEVEL_WARN,
    LOG_LEVEL_ERROR,
];
/// 默认输出等级：只记录警告及以上。
pub const DEFAULT_LOG_LEVEL: &str = LOG_LEVEL_WARN;

/// 能效控制的作用范围：冻结与清空工作集共用。仅命中窗口所属的进程本身。
pub const POWER_SCOPE_SELF: &str = "self";
/// 目标进程及其全部后代进程（不同名的子 exe、渲染进程等）。
pub const POWER_SCOPE_TREE: &str = "tree";
/// 与目标进程同一映像名的所有进程，不看亲缘关系。
pub const POWER_SCOPE_IMAGE: &str = "image";
/// 全部合法取值。
pub const POWER_SCOPES: [&str; 3] = [POWER_SCOPE_SELF, POWER_SCOPE_TREE, POWER_SCOPE_IMAGE];

/// 归一作用范围：忽略大小写与首尾空白，无法识别时回落 [`POWER_SCOPE_SELF`]。
pub fn normalize_power_scope(value: &str) -> String {
    let v = value.trim().to_ascii_lowercase();
    if POWER_SCOPES.contains(&v.as_str()) {
        v
    } else {
        POWER_SCOPE_SELF.to_string()
    }
}

/// 旧配置迁移出的默认工作区 id。
pub const DEFAULT_DECK_ID: &str = "default";
pub const DEFAULT_AUTO_HIDE_TIME: u32 = 5;
/// 空闲自动隐藏时长（分钟）的取值范围，与界面一致。
pub const MIN_AUTO_HIDE_TIME: u32 = 1;
pub const MAX_AUTO_HIDE_TIME: u32 = 120;
/// 日志默认保留天数（`0` 表示关闭日志）。
pub const DEFAULT_LOG_RETENTION_DAYS: u32 = 7;

fn default_auto_hide_time() -> u32 {
    DEFAULT_AUTO_HIDE_TIME
}
fn default_multi_click_ms() -> u32 {
    DEFAULT_MULTI_CLICK_MS
}
fn default_log_retention_days() -> u32 {
    DEFAULT_LOG_RETENTION_DAYS
}
fn default_log_level() -> String {
    DEFAULT_LOG_LEVEL.to_string()
}

/// 归一日志等级：忽略大小写与首尾空白，兼容 `warning`；无法识别时回落默认值。
pub fn normalize_log_level(value: &str) -> String {
    let v = value.trim().to_ascii_lowercase();
    let v = if v == "warning" {
        LOG_LEVEL_WARN.to_string()
    } else {
        v
    };
    if LOG_LEVELS.contains(&v.as_str()) {
        v
    } else {
        DEFAULT_LOG_LEVEL.to_string()
    }
}
fn default_language() -> String {
    LANG_AUTO.to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Setting {
    #[serde(default = "default_true")]
    pub mute_after_hide: bool,
    /// 隐藏时尝试暂停目标正在播放的媒体。
    #[serde(default)]
    pub send_before_hide: bool,
    /// 恢复显示时把隐藏时暂停的媒体重新播放。依附于 `send_before_hide`。
    /// 是否恢复在隐藏那一刻就定下，中途改设置不影响这一轮。
    #[serde(default)]
    pub resume_media_after_show: bool,
    /// 隐藏前先把窗口最小化，恢复时还原成隐藏前的形态；本就最小化的保持最小化。
    #[serde(default)]
    pub minimize_before_hide: bool,
    /// 除已绑定的窗口外，把触发时的前台窗口一并隐藏。全新安装默认关闭；文件里
    /// 没有这个键（v3 配置）时按 v3 的默认开启读入。
    #[serde(default = "default_true")]
    pub hide_current: bool,
    /// 仅用于反序列化迁移，迁移后清零、不再写回文件。见 [`TrayClicks::left`]。
    #[serde(default = "default_true", skip_serializing)]
    pub click_to_hide: bool,
    /// 隐藏期间撤下 ZoneDeck 自己的托盘图标。全新安装默认开启；文件里没有这个键时
    /// 按旧版的默认关闭读入，免得升级后图标忽然不见。
    #[serde(default)]
    pub hide_icon_after_hide: bool,
    /// 隐藏时把 ZoneDeck 配置窗口一并藏起，恢复时随其余窗口一起显示。
    /// 只对触发那一刻可见的配置窗口生效。
    #[serde(default = "default_true")]
    pub hide_config_after_hide: bool,
    /// 隐藏窗口时把所属程序的托盘图标一并藏起；程序还有窗口露在桌面上时不藏。
    /// 与只管 ZoneDeck 自身图标的 `hide_icon_after_hide` 无关，窗口组同样适用。
    #[serde(default = "default_true")]
    pub hide_app_tray_icons: bool,
    /// 是否显示托盘图标。关闭后图标上的点击、悬浮名称与状态角标一并失效；通知走
    /// Toast，不受影响。
    #[serde(default = "default_true")]
    pub tray_enabled: bool,
    /// 托盘图标的单击 / 双击 / 右键行为，见 [`TrayClicks`]。
    #[serde(default = "TrayClicks::unset")]
    pub tray_clicks: TrayClicks,
    /// 托盘图标状态角标的颜色绑定，见 [`TrayBadges`]。
    #[serde(default)]
    pub tray_badges: TrayBadges,
    /// 是否显示托盘图标的悬浮名称（ZoneDeck）；关闭后悬停不显示任何文字。
    #[serde(default = "default_true")]
    pub tray_show_tooltip: bool,
    #[serde(default)]
    pub freeze_after_hide: bool,
    #[serde(default)]
    pub enhanced_freeze: bool,
    /// 冻结与清空工作集的作用范围（[`POWER_SCOPE_SELF`] 等），决定它们覆盖到哪些
    /// 进程。效率模式另有 [`Setting::efficiency_scope`]。
    /// 缺省为空串，由 [`Setting::normalize`] 填上。
    #[serde(default)]
    pub power_scope: String,
    /// 隐藏窗口时把进程降到效率模式（EcoQoS + 低优先级）。进程继续运行，
    /// 只是改用能效核心、低频。与冻结相互独立，可单开也可并用。
    #[serde(default)]
    pub efficiency_after_hide: bool,
    /// 效率模式的作用范围，取值同 [`Setting::power_scope`]。
    #[serde(default)]
    pub efficiency_scope: String,
    /// 仅用于反序列化迁移，迁移后清零、不再写回文件。
    #[serde(default, skip_serializing)]
    pub freeze_whole_tree: bool,
    /// 冻结后清空进程工作集，压低内存占用。仅对被冻结的进程生效。
    #[serde(default)]
    pub trim_memory_after_freeze: bool,
    #[serde(default)]
    pub show_float_window: bool,
    /// 鼠标按键绑定；缺这一节时全关。属于工作区级（见 [`super::DeckScope`]），
    /// 这里是启用工作区的生效值；窗口组各有自己的一套。
    #[serde(default = "MouseSetting::all_off")]
    pub mouse: MouseSetting,
    /// 本工作区是否启用鼠标按键触发。
    #[serde(default = "default_true")]
    pub mouse_enabled: bool,
    /// 连击判定窗口（毫秒），[`MIN_MULTI_CLICK_MS`]..=[`MAX_MULTI_CLICK_MS`]。全局：
    /// 所有工作区与窗口组的鼠标按键共用。
    #[serde(default = "default_multi_click_ms")]
    pub multi_click_ms: u32,
    /// 是否允许再按一次同样的键恢复窗口（按键恢复）。全局。
    #[serde(default = "default_true")]
    pub allow_click_restore: bool,
    /// 仅用于反序列化迁移，迁移后清零、不再写回文件。
    #[serde(default, skip_serializing)]
    pub middle_button_hide: bool,
    #[serde(default, skip_serializing)]
    pub side_button1_hide: bool,
    #[serde(default, skip_serializing)]
    pub side_button2_hide: bool,
    #[serde(default)]
    pub auto_hide_enabled: bool,
    #[serde(default = "default_auto_hide_time")]
    pub auto_hide_time: u32,
    /// 本工作区是否启用屏幕四角触发。哪几个角同样属于工作区级。
    #[serde(default = "default_true")]
    pub corners_enabled: bool,
    #[serde(default)]
    pub top_left_hide: bool,
    #[serde(default)]
    pub top_right_hide: bool,
    #[serde(default)]
    pub bottom_left_hide: bool,
    #[serde(default)]
    pub bottom_right_hide: bool,
    /// 移到角落时恢复已隐藏的窗口（角落恢复）。全局。
    #[serde(default)]
    pub allow_move_restore: bool,
    /// 仅快速甩到角落才触发；默认开。全局。
    #[serde(default = "default_true")]
    pub corner_fast_only: bool,
    /// 区分左右修饰键：热键与鼠标绑定里写明左右的（`LCtrl` 等）只认那一侧，没写明的两侧都行；
    /// 关闭时一律不分左右。默认关。全局。
    #[serde(default)]
    pub distinguish_modifier_sides: bool,
    /// 日志保留天数；`0` 表示关闭日志。
    #[serde(default = "default_log_retention_days")]
    pub log_retention_days: u32,
    /// 日志输出等级：`debug`／`info`／`warn`／`error`，低于它的日志不写入文件。
    #[serde(default = "default_log_level")]
    pub log_level: String,
    /// 开机自启是否以管理员身份启动，仅影响计划任务方式。
    #[serde(default)]
    pub autostart_admin: bool,
    /// 始终以管理员身份运行：核心以普通权限启动时，经免确认的提权任务把自己换成
    /// 管理员实例。任务须先授权注册（一次 UAC）；没注册或已过期时照常以普通权限运行。
    #[serde(default)]
    pub always_admin: bool,
    /// 界面语言：`auto`／`zh-CN`／`en`／`zh-TW`，核心与配置程序共用。
    #[serde(default = "default_language")]
    pub language: String,
}

impl Default for Setting {
    fn default() -> Self {
        Self {
            mute_after_hide: true,
            send_before_hide: false,
            resume_media_after_show: false,
            minimize_before_hide: false,
            hide_current: false,
            click_to_hide: false,
            hide_icon_after_hide: true,
            hide_config_after_hide: true,
            hide_app_tray_icons: true,
            tray_enabled: true,
            tray_clicks: TrayClicks::default(),
            tray_badges: TrayBadges::default(),
            tray_show_tooltip: true,
            freeze_after_hide: false,
            enhanced_freeze: false,
            power_scope: POWER_SCOPE_SELF.to_string(),
            efficiency_after_hide: false,
            efficiency_scope: POWER_SCOPE_SELF.to_string(),
            freeze_whole_tree: false,
            trim_memory_after_freeze: false,
            show_float_window: false,
            mouse: MouseSetting::default(),
            mouse_enabled: true,
            multi_click_ms: DEFAULT_MULTI_CLICK_MS,
            allow_click_restore: true,
            middle_button_hide: false,
            side_button1_hide: false,
            side_button2_hide: false,
            auto_hide_enabled: false,
            auto_hide_time: DEFAULT_AUTO_HIDE_TIME,
            corners_enabled: true,
            top_left_hide: false,
            top_right_hide: false,
            bottom_left_hide: false,
            bottom_right_hide: false,
            allow_move_restore: false,
            corner_fast_only: true,
            distinguish_modifier_sides: false,
            log_retention_days: DEFAULT_LOG_RETENTION_DAYS,
            log_level: default_log_level(),
            autostart_admin: false,
            always_admin: false,
            language: default_language(),
        }
    }
}

impl Setting {
    /// 迁移旧版扁平鼠标开关、「冻结完整进程」与「单击托盘图标切换隐藏」，
    /// 并把连击次数、连击窗口、空闲时长夹到合法范围。幂等。
    pub fn normalize(&mut self) {
        if !self.mouse.any_enabled() {
            self.mouse.middle.enabled = self.middle_button_hide;
            self.mouse.side1.enabled = self.side_button1_hide;
            self.mouse.side2.enabled = self.side_button2_hide;
        }
        self.middle_button_hide = false;
        self.side_button1_hide = false;
        self.side_button2_hide = false;
        // 空串表示配置文件里没有这个键，此时才看旧开关。
        if self.power_scope.is_empty() {
            self.power_scope = if self.freeze_whole_tree {
                POWER_SCOPE_TREE
            } else {
                POWER_SCOPE_SELF
            }
            .to_string();
        }
        self.freeze_whole_tree = false;
        self.power_scope = normalize_power_scope(&self.power_scope);
        self.efficiency_scope = normalize_power_scope(&self.efficiency_scope);
        // 同上：左键动作为空即文件里没有 tray_clicks，此时才看旧开关。
        if self.tray_clicks.left.is_empty() {
            self.tray_clicks.left = if self.click_to_hide {
                TRAY_ACTION_TOGGLE
            } else {
                TRAY_ACTION_NONE
            }
            .to_string();
        }
        self.click_to_hide = false;
        self.tray_clicks.normalize();
        self.tray_badges.normalize();
        self.mouse.normalize();
        self.multi_click_ms = self
            .multi_click_ms
            .clamp(MIN_MULTI_CLICK_MS, MAX_MULTI_CLICK_MS);
        self.auto_hide_time = self
            .auto_hide_time
            .clamp(MIN_AUTO_HIDE_TIME, MAX_AUTO_HIDE_TIME);
        self.language = crate::i18n::normalize_pref(&self.language);
        self.log_level = normalize_log_level(&self.log_level);
    }
}

/// 通知开关：逐事件控制是否弹出系统通知。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notifications {
    /// 核心启动运行时的通知。
    #[serde(default = "default_true")]
    pub on_start: bool,
    /// 核心退出时的通知。
    #[serde(default = "default_true")]
    pub on_quit: bool,
    /// 开机自启状态变更时的通知。
    #[serde(default = "default_true")]
    pub on_autostart: bool,
    /// 每次隐藏窗口时的通知（默认关闭）。
    #[serde(default)]
    pub on_hide: bool,
    /// 每次显示窗口时的通知（默认关闭）。
    #[serde(default)]
    pub on_show: bool,
    /// 上次异常退出后接管隐藏记录时，发现有窗口与记录对不上的通知。
    #[serde(default = "default_true")]
    pub on_recovery_mismatch: bool,
    /// 切换工作区时的通知；文件里没有这个键时取 `on_show` 的值，见 [`Notifications::normalize`]。
    #[serde(default)]
    pub on_deck_switch: Option<bool>,
    /// 切换工作区时在鼠标所在显示器中央短暂显示工作区名（屏幕提示，OSD）。
    /// 不走系统通知：不抢焦点、不进通知中心。默认关闭，旧配置没有这个键时同样关闭。
    #[serde(default)]
    pub deck_switch_osd: bool,
}

impl Default for Notifications {
    fn default() -> Self {
        Self {
            on_start: true,
            on_quit: true,
            on_autostart: true,
            on_hide: false,
            on_show: false,
            on_recovery_mismatch: true,
            on_deck_switch: Some(false),
            deck_switch_osd: false,
        }
    }
}

impl Notifications {
    /// 补上缺省的 `on_deck_switch`：取 `on_show` 的值。幂等。
    /// `deck_switch_osd` 是后加的独立开关，不从任何旧键继承，这里不动它。
    pub fn normalize(&mut self) {
        self.on_deck_switch.get_or_insert(self.on_show);
    }

    /// 切换工作区时是否弹通知。
    pub fn deck_switch(&self) -> bool {
        self.on_deck_switch.unwrap_or(self.on_show)
    }
}

/// Verhub 相关的用户可见设置。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Verhub {
    /// 是否把预览版也算进更新检查；默认只看稳定版。
    #[serde(default)]
    pub include_preview: bool,
    /// 用户已读过的最新一条公告 id。
    #[serde(default)]
    pub seen_announcement_id: String,
    /// 匿名使用统计的授权：`None` 表示还没问过用户，首次启动时须征求同意；
    /// `Some(false)` 是明确拒绝，不再追问。
    #[serde(default)]
    pub analytics: Option<bool>,
    /// 「同意参与」是否已经上报过。同一台设备只报一次，反复开关不再重复。
    #[serde(default)]
    pub analytics_consent_sent: bool,
    /// 用户看过的隐私声明版本，比配置程序内置的旧就提示一次；当前版本号由界面持有。
    #[serde(default)]
    pub privacy_version: u32,
}
