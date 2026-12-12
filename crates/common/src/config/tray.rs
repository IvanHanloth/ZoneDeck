//! 托盘图标的外观与点击行为：状态角标配色、单击 / 双击 / 右键各干什么。

use serde::{Deserialize, Serialize};

/// 托盘角标可绑定的状态源取值（空串 = 不显示该颜色）。
pub const TRAY_STATUS_HIDDEN: &str = "hidden";
pub const TRAY_STATUS_AUTO_HIDE: &str = "auto_hide";
pub const TRAY_STATUS_HIDE_CURRENT: &str = "hide_current";
pub const TRAY_STATUS_FREEZE: &str = "freeze";
pub const TRAY_STATUS_ELEVATED: &str = "elevated";
pub const TRAY_STATUS_MONITOR_PAUSED: &str = "monitor_paused";
/// 全部合法的非空状态源。
pub const TRAY_STATUSES: [&str; 6] = [
    TRAY_STATUS_HIDDEN,
    TRAY_STATUS_AUTO_HIDE,
    TRAY_STATUS_HIDE_CURRENT,
    TRAY_STATUS_FREEZE,
    TRAY_STATUS_ELEVATED,
    TRAY_STATUS_MONITOR_PAUSED,
];

fn default_badge_red() -> String {
    TRAY_STATUS_HIDDEN.to_string()
}
fn default_badge_green() -> String {
    TRAY_STATUS_AUTO_HIDE.to_string()
}
fn default_badge_yellow() -> String {
    TRAY_STATUS_HIDE_CURRENT.to_string()
}
fn default_badge_blue() -> String {
    TRAY_STATUS_FREEZE.to_string()
}

/// 托盘图标状态角标：四种颜色各自绑定一个状态源，多个同时活跃时按
/// 红 > 绿 > 黄 > 蓝 只显示一个；置空表示不显示该颜色。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrayBadges {
    #[serde(default = "default_badge_red")]
    pub red: String,
    #[serde(default = "default_badge_green")]
    pub green: String,
    #[serde(default = "default_badge_yellow")]
    pub yellow: String,
    #[serde(default = "default_badge_blue")]
    pub blue: String,
}

impl Default for TrayBadges {
    fn default() -> Self {
        Self {
            red: default_badge_red(),
            green: default_badge_green(),
            yellow: default_badge_yellow(),
            blue: default_badge_blue(),
        }
    }
}

impl TrayBadges {
    /// 未知状态源归一为置空。幂等。
    pub fn normalize(&mut self) {
        for v in [
            &mut self.red,
            &mut self.green,
            &mut self.yellow,
            &mut self.blue,
        ] {
            if !v.is_empty() && !TRAY_STATUSES.contains(&v.as_str()) {
                v.clear();
            }
        }
    }
}

/// 点击托盘图标可执行的动作。
pub const TRAY_ACTION_NONE: &str = "none";
/// 隐藏 / 显示当前工作区（切换）。
pub const TRAY_ACTION_TOGGLE: &str = "toggle";
/// 弹出托盘菜单。
pub const TRAY_ACTION_MENU: &str = "menu";
/// 打开配置界面。
pub const TRAY_ACTION_SETTINGS: &str = "settings";
/// 全部合法取值。
pub const TRAY_ACTIONS: [&str; 4] = [
    TRAY_ACTION_NONE,
    TRAY_ACTION_TOGGLE,
    TRAY_ACTION_MENU,
    TRAY_ACTION_SETTINGS,
];

/// 归一点击动作：忽略大小写与首尾空白，无法识别时回落 [`TRAY_ACTION_NONE`]。
pub fn normalize_tray_action(value: &str) -> String {
    let v = value.trim().to_ascii_lowercase();
    if TRAY_ACTIONS.contains(&v.as_str()) {
        v
    } else {
        TRAY_ACTION_NONE.to_string()
    }
}

fn default_tray_double() -> String {
    TRAY_ACTION_SETTINGS.to_string()
}
fn default_tray_right() -> String {
    TRAY_ACTION_MENU.to_string()
}

/// 托盘图标三种点击各自触发的动作，取值见 [`TRAY_ACTIONS`]。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrayClicks {
    /// 左键单击。缺省为空串，由 [`Setting::normalize`] 按旧版 `click_to_hide` 填上。
    #[serde(default)]
    pub left: String,
    /// 左键双击。绑定了动作时单击须等过双击判定窗口才执行。
    #[serde(default = "default_tray_double")]
    pub double: String,
    #[serde(default = "default_tray_right")]
    pub right: String,
}

/// 全新安装的默认：单击切换隐藏、双击开配置界面、右键出菜单。
impl Default for TrayClicks {
    fn default() -> Self {
        Self {
            left: TRAY_ACTION_TOGGLE.to_string(),
            ..Self::unset()
        }
    }
}

impl TrayClicks {
    /// 配置文件没有 `tray_clicks` 一节时用的值：左键待迁移（空串），其余同默认。
    pub(super) fn unset() -> Self {
        Self {
            left: String::new(),
            double: default_tray_double(),
            right: default_tray_right(),
        }
    }

    /// 未知动作归一为不做事。幂等。
    pub fn normalize(&mut self) {
        for v in [&mut self.left, &mut self.double, &mut self.right] {
            *v = normalize_tray_action(v);
        }
    }
}
