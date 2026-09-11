//! 触发方式：热键组合与鼠标触发。
//!
//! 存的是组合的文本写法（`"Ctrl+Q"`），解析在 `zonedeck-domain`；
//! 本层只负责它们怎么落盘、缺字段时回落到什么。

use serde::{Deserialize, Serialize};

use super::default_true;

pub const DEFAULT_CLOSE_HOTKEY: &str = "Win+Esc";

pub const DEFAULT_HIDE_HOTKEY: &str = "Ctrl+Q";

fn default_hide_hotkey() -> String {
    DEFAULT_HIDE_HOTKEY.to_string()
}
fn default_close_hotkey() -> String {
    DEFAULT_CLOSE_HOTKEY.to_string()
}

fn default_clicks() -> u8 {
    1
}
fn default_multi_click_ms() -> u32 {
    DEFAULT_MULTI_CLICK_MS
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hotkey {
    #[serde(default = "default_hide_hotkey")]
    pub hide_hotkey: String,
    #[serde(default = "default_close_hotkey")]
    pub close_hotkey: String,
    /// 只隐藏、不恢复的热键；默认置空（关闭）。
    #[serde(default)]
    pub hide_only_hotkey: String,
    /// 只恢复、不隐藏的热键；默认置空（关闭）。
    #[serde(default)]
    pub show_only_hotkey: String,
    /// 只隐藏当前前台窗口的热键，可连续触发逐个隐藏；默认置空（关闭）。
    #[serde(default)]
    pub hide_foreground_hotkey: String,
    /// 隐藏热键是否改用低级键盘钩子触发（而不是 `RegisterHotKey`）。
    #[serde(default)]
    pub hide_hook: bool,
    /// 关闭热键是否改用低级键盘钩子触发。
    #[serde(default)]
    pub close_hook: bool,
    /// 仅隐藏热键是否改用低级键盘钩子触发。
    #[serde(default)]
    pub hide_only_hook: bool,
    /// 仅显示热键是否改用低级键盘钩子触发。
    #[serde(default)]
    pub show_only_hook: bool,
    /// 隐藏前台窗口热键是否改用低级键盘钩子触发。
    #[serde(default)]
    pub hide_foreground_hook: bool,
    /// 隐藏热键是否不传递给其他程序（需要键盘钩子）。
    #[serde(default)]
    pub hide_intercept: bool,
    /// 关闭热键是否不传递给其他程序（需要键盘钩子）。
    #[serde(default)]
    pub close_intercept: bool,
    /// 仅隐藏热键是否不传递给其他程序。
    #[serde(default)]
    pub hide_only_intercept: bool,
    /// 仅显示热键是否不传递给其他程序。
    #[serde(default)]
    pub show_only_intercept: bool,
    /// 隐藏前台窗口热键是否不传递给其他程序。
    #[serde(default)]
    pub hide_foreground_intercept: bool,
    /// 循环切换工作区的热键；空串关闭。核心侧支持将在后续阶段加入。
    #[serde(default)]
    pub deck_cycle_hotkey: String,
    /// 循环切换热键是否改用低级键盘钩子触发。
    #[serde(default)]
    pub deck_cycle_hook: bool,
    /// 循环切换热键是否不传递给其他程序。
    #[serde(default)]
    pub deck_cycle_intercept: bool,
    /// 把当前开着的窗口一键收进当前工作区的热键；空串关闭。
    #[serde(default)]
    pub capture_windows_hotkey: String,
    #[serde(default)]
    pub capture_windows_hook: bool,
    #[serde(default)]
    pub capture_windows_intercept: bool,
    /// 按当前窗口布局新建一个工作区并切过去的热键；空串关闭。
    #[serde(default)]
    pub capture_deck_hotkey: String,
    #[serde(default)]
    pub capture_deck_hook: bool,
    #[serde(default)]
    pub capture_deck_intercept: bool,
}

impl Default for Hotkey {
    fn default() -> Self {
        Self {
            hide_hotkey: default_hide_hotkey(),
            close_hotkey: default_close_hotkey(),
            hide_only_hotkey: String::new(),
            show_only_hotkey: String::new(),
            hide_foreground_hotkey: String::new(),
            hide_hook: false,
            close_hook: false,
            hide_only_hook: false,
            show_only_hook: false,
            hide_foreground_hook: false,
            hide_intercept: false,
            close_intercept: false,
            hide_only_intercept: false,
            show_only_intercept: false,
            hide_foreground_intercept: false,
            deck_cycle_hotkey: String::new(),
            deck_cycle_hook: false,
            deck_cycle_intercept: false,
            capture_windows_hotkey: String::new(),
            capture_windows_hook: false,
            capture_windows_intercept: false,
            capture_deck_hotkey: String::new(),
            capture_deck_hook: false,
            capture_deck_intercept: false,
        }
    }
}

impl Hotkey {
    /// 「不传递」只有键盘钩子做得到，故它蕴含「走钩子」。这一条同时完成旧配置的迁移：
    /// 旧版只有 `*_intercept`，语义是「走钩子且吞键」，归一后两个开关都为真。幂等。
    pub fn normalize(&mut self) {
        for (hook, intercept) in [
            (&mut self.hide_hook, self.hide_intercept),
            (&mut self.close_hook, self.close_intercept),
            (&mut self.hide_only_hook, self.hide_only_intercept),
            (&mut self.show_only_hook, self.show_only_intercept),
            (
                &mut self.hide_foreground_hook,
                self.hide_foreground_intercept,
            ),
            (&mut self.deck_cycle_hook, self.deck_cycle_intercept),
            (
                &mut self.capture_windows_hook,
                self.capture_windows_intercept,
            ),
            (&mut self.capture_deck_hook, self.capture_deck_intercept),
        ] {
            *hook |= intercept;
        }
    }
}

/// 一颗鼠标键的触发条件：连击几次、要不要同时按住修饰键。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MouseButton {
    #[serde(default)]
    pub enabled: bool,
    /// 连击次数，1..=[`MAX_CLICKS`]。
    #[serde(default = "default_clicks")]
    pub clicks: u8,
    /// 修饰键组合，如 `"Ctrl+Shift"`；空串表示不需要修饰键。
    #[serde(default)]
    pub modifiers: String,
}

impl Default for MouseButton {
    fn default() -> Self {
        Self {
            enabled: false,
            clicks: default_clicks(),
            modifiers: String::new(),
        }
    }
}

impl MouseButton {
    pub(super) fn normalize(&mut self) {
        self.clicks = self.clicks.clamp(1, MAX_CLICKS);
    }
}

/// 五颗鼠标键各自的触发条件 + 全局的连击判定窗口。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MouseSetting {
    #[serde(default)]
    pub left: MouseButton,
    #[serde(default)]
    pub middle: MouseButton,
    #[serde(default)]
    pub right: MouseButton,
    /// 侧键 1（前进键）。
    #[serde(default)]
    pub side1: MouseButton,
    /// 侧键 2（后退键）。
    #[serde(default)]
    pub side2: MouseButton,
    /// 连击判定窗口（毫秒），[`MIN_MULTI_CLICK_MS`]..=[`MAX_MULTI_CLICK_MS`]。
    #[serde(default = "default_multi_click_ms")]
    pub multi_click_ms: u32,
    /// 是否允许再按一次同样的键恢复窗口。
    #[serde(default = "default_true")]
    pub allow_click_restore: bool,
}

/// 全新安装的默认：中键双击隐藏，允许再按一次恢复。
impl Default for MouseSetting {
    fn default() -> Self {
        Self {
            middle: MouseButton {
                enabled: true,
                clicks: 2,
                ..MouseButton::default()
            },
            ..Self::all_off()
        }
    }
}

impl MouseSetting {
    /// 鼠标触发全部关闭。配置文件没有 `mouse` 一节时回落到它。
    pub fn all_off() -> Self {
        Self {
            left: MouseButton::default(),
            middle: MouseButton::default(),
            right: MouseButton::default(),
            side1: MouseButton::default(),
            side2: MouseButton::default(),
            multi_click_ms: default_multi_click_ms(),
            allow_click_restore: true,
        }
    }

    pub fn buttons(&self) -> [&MouseButton; 5] {
        [
            &self.left,
            &self.middle,
            &self.right,
            &self.side1,
            &self.side2,
        ]
    }

    pub fn any_enabled(&self) -> bool {
        self.buttons().iter().any(|b| b.enabled)
    }

    pub(super) fn normalize(&mut self) {
        for b in [
            &mut self.left,
            &mut self.middle,
            &mut self.right,
            &mut self.side1,
            &mut self.side2,
        ] {
            b.normalize();
        }
        self.multi_click_ms = self
            .multi_click_ms
            .clamp(MIN_MULTI_CLICK_MS, MAX_MULTI_CLICK_MS);
    }
}

/// 连击判定窗口默认值（毫秒）：两次点击间隔不超过它才算连击。
pub const DEFAULT_MULTI_CLICK_MS: u32 = 350;
pub const MIN_MULTI_CLICK_MS: u32 = 150;
pub const MAX_MULTI_CLICK_MS: u32 = 1000;
/// 最多支持三连击。
pub const MAX_CLICKS: u8 = 3;
