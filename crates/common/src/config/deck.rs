//! 工作区级配置：哪些字段随工作区切换，以及「覆盖了没有」怎么表达。
//!
//! 字段清单只写一遍（见 [`deck_scope!`]），[`DeckScope`]、[`DeckOverrides`]
//! 及两者之间的取值 / 落值一并生成。

use serde::{Deserialize, Serialize};

use super::hotkey::MouseSetting;
use super::setting::Setting;

/// 声明工作区级字段（均取自 [`Setting`]），一并生成 [`DeckScope`] 与 [`DeckOverrides`]。
macro_rules! deck_scope {
    ($($f:ident: $t:ty),* $(,)?) => {
        /// 工作区级配置：隐藏行为、能效控制、鼠标按键与四角绑定、空闲。缺字段时逐项回落程序默认值。
        /// 连击判定窗口、按键恢复、角落恢复与「仅快速移动」是全局的，不在这里。
        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(default)]
        pub struct DeckScope {
            $(pub $f: $t,)*
        }

        impl DeckScope {
            /// 从生效配置取一份快照。
            pub fn capture(setting: &Setting) -> Self {
                Self {
                    $($f: setting.$f.clone(),)*
                }
            }

            /// 覆盖到生效配置上；不属于工作区级的字段一律不碰。
            pub fn apply(&self, setting: &mut Setting) {
                $(setting.$f = self.$f.clone();)*
            }
        }

        /// 一个工作区对全局配置的逐项覆盖；`None` 表示跟随全局配置。
        #[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
        pub struct DeckOverrides {
            $(
                #[serde(default, skip_serializing_if = "Option::is_none")]
                pub $f: Option<$t>,
            )*
        }

        impl DeckOverrides {
            /// 全局配置叠上本工作区的覆盖项，得到它实际生效的那一套。
            pub fn resolve(&self, global: &DeckScope) -> DeckScope {
                DeckScope {
                    $($f: self.$f.clone().unwrap_or_else(|| global.$f.clone()),)*
                }
            }

            /// 把一套值并进覆盖项：与当前生效值不同的记为覆盖，相同的保持原状。
            /// 新值恰好等于全局也记为覆盖；改回全局用 [`Self::clear`]。
            pub fn merge_changes(&mut self, scope: &DeckScope, effective: &DeckScope) {
                $(if scope.$f != effective.$f { self.$f = Some(scope.$f.clone()); })*
            }

            /// 把所有项改回使用全局配置。
            pub fn clear(&mut self) {
                *self = Self::default();
            }

            /// 是否一项都没有覆盖。
            pub fn is_empty(&self) -> bool {
                true $(&& self.$f.is_none())*
            }
        }
    };
}

deck_scope! {
    mute_after_hide: bool,
    send_before_hide: bool,
    resume_media_after_show: bool,
    minimize_before_hide: bool,
    hide_current: bool,
    hide_icon_after_hide: bool,
    hide_config_after_hide: bool,
    hide_app_tray_icons: bool,
    freeze_after_hide: bool,
    enhanced_freeze: bool,
    power_scope: String,
    efficiency_after_hide: bool,
    efficiency_scope: String,
    trim_memory_after_freeze: bool,
    mouse_enabled: bool,
    corners_enabled: bool,
    auto_hide_enabled: bool,
    auto_hide_time: u32,
    mouse: MouseSetting,
    top_left_hide: bool,
    top_right_hide: bool,
    bottom_left_hide: bool,
    bottom_right_hide: bool,
}

impl Default for DeckScope {
    fn default() -> Self {
        Self::capture(&Setting::default())
    }
}

impl DeckScope {
    /// 借一份默认 [`Setting`] 走一遍它的归一。
    pub(super) fn normalize(&mut self) {
        let mut setting = Setting::default();
        self.apply(&mut setting);
        setting.normalize();
        *self = Self::capture(&setting);
    }
}
