//! 界面语言的平台入口：把系统 UI 语言接到 [`zonedeck_common::i18n`] 上。

pub use zonedeck_common::i18n::{Lang, Msg, lang, set_lang, t, tf, tf_in};

/// 按配置里的语言偏好设定当前语言；`pref` 为 `auto` 时跟随系统 UI 语言。
pub fn set_from_pref(pref: &str) {
    zonedeck_common::i18n::set_from_pref(pref, crate::locale::system_tag().as_deref());
}
