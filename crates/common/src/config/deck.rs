//! 工作区级配置：哪些字段随工作区切换，以及「覆盖了没有」怎么表达。
//!
//! 字段清单只写一遍（见 [`deck_scope!`]），[`DeckScope`]、[`DeckOverrides`]
//! 与两者之间的取值 / 落值一并生成，避免三份清单各自漂移。

use serde::{Deserialize, Serialize};

use super::hotkey::{Hotkey, MouseSetting};
use super::setting::Setting;

/// 声明工作区级配置：一处写明字段，结构体与 [`DeckScope::capture`]／
/// [`DeckScope::apply`] 一并生成，避免三份清单各自漂移。
macro_rules! deck_scope {
    (
        hotkey { $($h:ident: $ht:ty),* $(,)? }
        setting { $($s:ident: $st:ty),* $(,)? }
    ) => {
        /// 随工作区切换的那部分配置：隐藏行为、能效控制、热键与鼠标触发。
        ///
        /// 通用设置（托盘、日志、语言、开机自启、通知、白名单）与应用级热键
        /// （关闭核心、循环切换工作区、隐藏前台窗口）不在此列，全实例共享。
        ///
        /// 容器级 `serde(default)` 让缺字段的手改配置逐项回落到程序默认值，
        /// 而不是 `String::default()` 那样的空热键。
        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(default)]
        pub struct DeckScope {
            $(pub $h: $ht,)*
            $(pub $s: $st,)*
        }

        impl DeckScope {
            /// 从当前生效的配置取一份快照。
            pub fn capture(hotkey: &Hotkey, setting: &Setting) -> Self {
                Self {
                    $($h: hotkey.$h.clone(),)*
                    $($s: setting.$s.clone(),)*
                }
            }

            /// 覆盖到生效配置上；不属于工作区级的字段一律不碰。
            pub fn apply(&self, hotkey: &mut Hotkey, setting: &mut Setting) {
                $(hotkey.$h = self.$h.clone();)*
                $(setting.$s = self.$s.clone();)*
            }
        }

        /// 一个工作区对全局配置的逐项覆盖。
        ///
        /// 稀疏：`None` 表示这一项沿用全局配置，改回全局即把它置回 `None`。
        /// 只有被改过的项才写进文件，故全局配置日后调整时，没覆盖过的工作区
        /// 会自动跟着变——这正是「使用全局配置」该有的样子。
        #[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
        pub struct DeckOverrides {
            $(
                #[serde(default, skip_serializing_if = "Option::is_none")]
                pub $h: Option<$ht>,
            )*
            $(
                #[serde(default, skip_serializing_if = "Option::is_none")]
                pub $s: Option<$st>,
            )*
        }

        impl DeckOverrides {
            /// 全局配置叠上本工作区的覆盖项，得到它实际生效的那一套。
            pub fn resolve(&self, global: &DeckScope) -> DeckScope {
                DeckScope {
                    $($h: self.$h.clone().unwrap_or_else(|| global.$h.clone()),)*
                    $($s: self.$s.clone().unwrap_or_else(|| global.$s.clone()),)*
                }
            }

            /// 把一套值并进覆盖项：与当前生效值不同的记为覆盖，相同的保持原状
            /// （本来用全局的继续用全局，本来已覆盖的保留覆盖）。
            ///
            /// 刻意不按「与全局相同就收回」来判定：用户显式设的值可能恰好等于
            /// 全局，那样会被静默降级，此后全局一变它就跟着漂走。「改回全局」
            /// 是一个明确动作，见 [`Self::clear`]。
            pub fn merge_changes(&mut self, scope: &DeckScope, effective: &DeckScope) {
                $(if scope.$h != effective.$h { self.$h = Some(scope.$h.clone()); })*
                $(if scope.$s != effective.$s { self.$s = Some(scope.$s.clone()); })*
            }

            /// 把所有项改回使用全局配置。
            pub fn clear(&mut self) {
                *self = Self::default();
            }

            /// 有没有任何一项走的是工作区级配置。
            pub fn is_empty(&self) -> bool {
                true $(&& self.$h.is_none())* $(&& self.$s.is_none())*
            }
        }
    };
}

deck_scope! {
    hotkey {
        hide_hotkey: String,
        hide_hook: bool,
        hide_intercept: bool,
        hide_only_hotkey: String,
        hide_only_hook: bool,
        hide_only_intercept: bool,
        show_only_hotkey: String,
        show_only_hook: bool,
        show_only_intercept: bool,
    }
    setting {
        mute_after_hide: bool,
        send_before_hide: bool,
        resume_media_after_show: bool,
        minimize_before_hide: bool,
        hide_current: bool,
        hide_icon_after_hide: bool,
        hide_config_after_hide: bool,
        show_float_window: bool,
        freeze_after_hide: bool,
        enhanced_freeze: bool,
        power_scope: String,
        efficiency_after_hide: bool,
        efficiency_scope: String,
        trim_memory_after_freeze: bool,
        mouse: MouseSetting,
        auto_hide_enabled: bool,
        auto_hide_time: u32,
        top_left_hide: bool,
        top_right_hide: bool,
        bottom_left_hide: bool,
        bottom_right_hide: bool,
        allow_move_restore: bool,
        corner_fast_only: bool,
    }
}

/// 默认值取自程序默认配置，容器级 `serde(default)` 据此逐字段回落。
impl Default for DeckScope {
    fn default() -> Self {
        Self::capture(&Hotkey::default(), &Setting::default())
    }
}

impl DeckScope {
    /// 归一：借一份默认配置走一遍既有的 normalize，再取回来。
    /// 未启用工作区的设置同样得是合法值，切过去时界面才不会显示空档。
    pub(super) fn normalize(&mut self) {
        let mut hotkey = Hotkey::default();
        let mut setting = Setting::default();
        self.apply(&mut hotkey, &mut setting);
        hotkey.normalize();
        setting.normalize();
        *self = Self::capture(&hotkey, &setting);
    }
}
