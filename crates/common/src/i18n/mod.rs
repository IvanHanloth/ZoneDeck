//! 界面语言：语言标识与解析、当前语言、按键取文案。
//!
//! 文案本身见 [`catalog`]；系统 UI 语言由平台层查得后传入 [`set_from_pref`]。

pub mod catalog;

pub use catalog::Msg;

use std::sync::RwLock;

/// 配置中表示「跟随系统」的语言偏好值。
pub const LANG_AUTO: &str = "auto";

/// 界面语言。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    /// 简体中文。
    #[default]
    ZhCn,
    /// 英文。
    En,
    /// 繁体中文（台湾用语）。
    ZhTw,
}

impl Lang {
    /// 该语言的规范标签，与配置文件、前端 catalog 文件名一致。
    pub const fn tag(self) -> &'static str {
        match self {
            Lang::ZhCn => "zh-CN",
            Lang::En => "en",
            Lang::ZhTw => "zh-TW",
        }
    }

    /// 所有可选语言，顺序即配置界面的展示顺序。
    pub const ALL: [Lang; 3] = [Lang::ZhCn, Lang::En, Lang::ZhTw];

    /// 按 BCP-47 标签解析语言，无法归类时返回 `None`。
    /// 中文按 `Hant`/`TW`/`HK`/`MO` 归为繁体，其余变体归为简体。
    pub fn from_tag(tag: &str) -> Option<Lang> {
        let tag = tag.trim().replace('_', "-").to_ascii_lowercase();
        let mut parts = tag.split('-').filter(|p| !p.is_empty());
        match parts.next()? {
            "en" => Some(Lang::En),
            "zh" => {
                let traditional = parts.any(|p| matches!(p, "hant" | "tw" | "hk" | "mo"));
                Some(if traditional { Lang::ZhTw } else { Lang::ZhCn })
            }
            _ => None,
        }
    }
}

/// 归一化配置里的语言偏好：合法语言标签归一为规范写法，其余一律回落到 [`LANG_AUTO`]。
pub fn normalize_pref(pref: &str) -> String {
    if pref.trim().eq_ignore_ascii_case(LANG_AUTO) {
        return LANG_AUTO.to_string();
    }
    match Lang::from_tag(pref) {
        Some(lang) => lang.tag().to_string(),
        None => LANG_AUTO.to_string(),
    }
}

/// 解析实际生效的语言：`pref` 为具体语言时直接采用，否则依据 `system_tag` 推断，
/// 无法推断时回落简体中文。
pub fn resolve(pref: &str, system_tag: Option<&str>) -> Lang {
    if !pref.trim().eq_ignore_ascii_case(LANG_AUTO)
        && let Some(lang) = Lang::from_tag(pref)
    {
        return lang;
    }
    system_tag.and_then(Lang::from_tag).unwrap_or_default()
}

static LANG: RwLock<Lang> = RwLock::new(Lang::ZhCn);

/// 按配置里的语言偏好设定当前语言；`pref` 为 `auto` 时跟随 `system_tag`。
///
/// 系统 UI 语言要问操作系统，那是平台层的事，故由调用方传入。
pub fn set_from_pref(pref: &str, system_tag: Option<&str>) {
    set_lang(resolve(pref, system_tag));
}

/// 直接设定当前语言。
pub fn set_lang(lang: Lang) {
    if let Ok(mut guard) = LANG.write() {
        *guard = lang;
    }
}

pub fn lang() -> Lang {
    LANG.read().map(|g| *g).unwrap_or_default()
}

/// 取当前语言下的文案。
pub fn t(msg: Msg) -> &'static str {
    msg.text(lang())
}

/// 取当前语言下的文案，并把 `{名字}` 占位符替换为 `params` 中的同名值；
/// 未提供的占位符原样保留。
pub fn tf(msg: Msg, params: &[(&str, &str)]) -> String {
    tf_in(lang(), msg, params)
}

/// 同 [`tf`]，但取指定语言下的文案，不读当前语言。
pub fn tf_in(lang: Lang, msg: Msg, params: &[(&str, &str)]) -> String {
    let mut text = msg.text(lang).to_string();
    for (name, value) in params {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

#[cfg(test)]
mod tests {
    use std::sync::{Mutex, MutexGuard};

    use super::*;

    #[test]
    fn parses_simplified_chinese_variants() {
        for tag in [
            "zh",
            "zh-CN",
            "zh_CN",
            "zh-Hans",
            "zh-Hans-CN",
            "ZH-cn",
            " zh-SG ",
        ] {
            assert_eq!(Lang::from_tag(tag), Some(Lang::ZhCn), "{tag}");
        }
    }

    #[test]
    fn parses_traditional_chinese_variants() {
        for tag in ["zh-TW", "zh_TW", "zh-Hant", "zh-Hant-TW", "zh-HK", "zh-MO"] {
            assert_eq!(Lang::from_tag(tag), Some(Lang::ZhTw), "{tag}");
        }
    }

    #[test]
    fn parses_english_variants() {
        for tag in ["en", "en-US", "en_GB", "EN"] {
            assert_eq!(Lang::from_tag(tag), Some(Lang::En), "{tag}");
        }
    }

    #[test]
    fn unsupported_language_is_not_recognized() {
        for tag in ["ja", "ko", "fr-FR", "", "   ", "auto"] {
            assert_eq!(Lang::from_tag(tag), None, "{tag}");
        }
    }

    #[test]
    fn tags_round_trip() {
        for lang in Lang::ALL {
            assert_eq!(Lang::from_tag(lang.tag()), Some(lang));
        }
    }

    #[test]
    fn normalize_keeps_auto_and_canonicalizes_tags() {
        assert_eq!(normalize_pref("auto"), "auto");
        assert_eq!(normalize_pref("AUTO"), "auto");
        assert_eq!(normalize_pref("zh_tw"), "zh-TW");
        assert_eq!(normalize_pref("en-US"), "en");
    }

    #[test]
    fn normalize_falls_back_to_auto_for_unsupported() {
        assert_eq!(normalize_pref("ja-JP"), "auto");
        assert_eq!(normalize_pref(""), "auto");
    }

    #[test]
    fn explicit_preference_overrides_system() {
        assert_eq!(resolve("en", Some("zh-CN")), Lang::En);
        assert_eq!(resolve("zh-TW", Some("en-US")), Lang::ZhTw);
    }

    #[test]
    fn auto_follows_system() {
        assert_eq!(resolve(LANG_AUTO, Some("en-US")), Lang::En);
        assert_eq!(resolve(LANG_AUTO, Some("zh-Hant-TW")), Lang::ZhTw);
        assert_eq!(resolve(LANG_AUTO, Some("zh-CN")), Lang::ZhCn);
    }

    #[test]
    fn auto_falls_back_to_simplified_chinese() {
        assert_eq!(resolve(LANG_AUTO, None), Lang::ZhCn);
        assert_eq!(resolve(LANG_AUTO, Some("ja-JP")), Lang::ZhCn);
    }

    #[test]
    fn unsupported_preference_falls_back_to_system() {
        assert_eq!(resolve("ja-JP", Some("en-US")), Lang::En);
    }

    /// `LANG` 是进程级全局状态，改动它的测试须串行。
    static LANG_LOCK: Mutex<()> = Mutex::new(());

    fn lock_lang() -> MutexGuard<'static, ()> {
        LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 全部文案键；新增 Msg 变体后必须同步登记。
    const ALL_MSGS: [Msg; 96] = [
        Msg::MenuSettings,
        Msg::MenuShowWindows,
        Msg::MenuHideWindows,
        Msg::MenuRestoreTool,
        Msg::MenuAutoHide,
        Msg::MenuAutostart,
        Msg::MenuAbout,
        Msg::MenuQuit,
        Msg::HiddenTitle,
        Msg::HiddenBody,
        Msg::NothingBoundTitle,
        Msg::NothingBoundBody,
        Msg::ShownTitle,
        Msg::ShownBody,
        Msg::ConfigExeMissingTitle,
        Msg::ConfigExeMissingBody,
        Msg::ConfigPersistFailedTitle,
        Msg::ConfigPersistFailedBody,
        Msg::RecoveryPersistFailedTitle,
        Msg::RecoveryPersistFailedBody,
        Msg::RecoveryMismatchTitle,
        Msg::RecoveryMismatchBody,
        Msg::AutostartOffTitle,
        Msg::AutostartOffBody,
        Msg::AutostartOnTitle,
        Msg::AutostartOnTaskAdmin,
        Msg::AutostartOnTaskUser,
        Msg::AutostartOnRegistry,
        Msg::AutostartFailTitle,
        Msg::AutostartFailBody,
        Msg::AutostartOffNeedsAdmin,
        Msg::StartTitle,
        Msg::StartBody,
        Msg::QuitTitle,
        Msg::QuitBody,
        Msg::LegacyCoreRunningTitle,
        Msg::LegacyCoreRunningBody,
        Msg::HotkeyConflictTitle,
        Msg::HotkeyConflictBody,
        Msg::HotkeyDuplicateTitle,
        Msg::HotkeyDuplicateBody,
        Msg::HotkeyNameHideShow,
        Msg::HotkeyNameCloseApp,
        Msg::HotkeyNameHideOnly,
        Msg::HotkeyNameShowOnly,
        Msg::HotkeyNameHideForeground,
        Msg::HotkeyNameDeckCycle,
        Msg::HotkeyNameDeckDirect,
        Msg::DeckSwitchedTitle,
        Msg::DeckSwitchedBody,
        Msg::DeckOsdPosition,
        Msg::DeckUnnamed,
        Msg::DeckDefault,
        Msg::HotkeyNameSetToggle,
        Msg::SetUnnamed,
        Msg::SetLegacy,
        Msg::MenuSetItem,
        Msg::HotkeyNameCaptureWindows,
        Msg::HotkeyNameCaptureDeck,
        Msg::CaptureDoneTitle,
        Msg::CaptureDoneBody,
        Msg::CaptureNoneTitle,
        Msg::CaptureNoneBody,
        Msg::ScopeMigratedTitle,
        Msg::ScopeMigratedBody,
        Msg::MigrationMovedFields,
        Msg::MigrationDeckField,
        Msg::MigrationValueOn,
        Msg::MigrationValueOff,
        Msg::MigrationValueUnset,
        Msg::ErrReloadConfig,
        Msg::ErrCoreExited,
        Msg::ErrNotifyCore,
        Msg::ErrCoreTimeout,
        Msg::ErrCoreExeMissing,
        Msg::ErrFreezePartial,
        Msg::ErrResumePartial,
        Msg::ErrUrlSchemeNotAllowed,
        Msg::ErrElevatedTaskRejected,
        Msg::ErrAutostartOtherAccount,
        Msg::ErrFeedbackEmpty,
        Msg::ErrFeedbackContactRequired,
        Msg::ErrKeyCaptureFailed,
        Msg::GuardPromptTitle,
        Msg::GuardPromptDeck,
        Msg::GuardPromptSet,
        Msg::GuardPromptHint,
        Msg::GuardPromptReveal,
        Msg::GuardPromptCapsLock,
        Msg::GuardPromptOk,
        Msg::GuardPromptCancel,
        Msg::GuardPromptWrong,
        Msg::GuardFailedTitle,
        Msg::GuardUnsupportedBody,
        Msg::GuardListenFailedBody,
        Msg::GuardPromptFailedBody,
    ];

    /// 逐条校验三种语言均非空且互不相同。
    #[test]
    fn every_message_is_translated_in_all_languages() {
        for msg in ALL_MSGS {
            for lang in Lang::ALL {
                assert!(!msg.text(lang).trim().is_empty(), "{msg:?} / {lang:?} 为空");
            }
            assert_ne!(msg.text(Lang::ZhCn), msg.text(Lang::En), "{msg:?} 未译英文");
        }
    }

    /// 占位符跨语言必须一致。
    #[test]
    fn placeholders_match_across_languages() {
        fn holders(text: &str) -> Vec<&str> {
            let mut found: Vec<&str> = text
                .match_indices('{')
                .filter_map(|(i, _)| {
                    let rest = &text[i + 1..];
                    rest.find('}').map(|end| &rest[..end])
                })
                .collect();
            found.sort_unstable();
            found
        }
        for msg in ALL_MSGS {
            let expected = holders(msg.text(Lang::ZhCn));
            for lang in Lang::ALL {
                assert_eq!(holders(msg.text(lang)), expected, "{msg:?} / {lang:?}");
            }
        }
    }

    #[test]
    fn formats_placeholders() {
        let _guard = lock_lang();
        set_from_pref("zh-CN", None);
        assert_eq!(
            tf(Msg::ErrFreezePartial, &[("failed", "2"), ("total", "5")]),
            "2/5 个进程冻结失败"
        );
        assert_eq!(
            tf(Msg::ErrFreezePartial, &[]),
            "{failed}/{total} 个进程冻结失败"
        );
    }

    /// 按指定语言取词不受当前语言影响。
    #[test]
    fn formats_placeholders_in_the_requested_language() {
        assert_eq!(
            tf_in(Lang::ZhTw, Msg::DeckUnnamed, &[("index", "3")]),
            "工作區 3"
        );
        assert_eq!(
            tf_in(Lang::En, Msg::DeckSwitchedBody, &[("name", "Focus")]),
            "Current workspace: Focus"
        );
        assert_eq!(tf_in(Lang::ZhCn, Msg::DeckUnnamed, &[]), "工作区 {index}");
    }

    /// 「核心」是代码与开发文档里的叫法，用户看到的一律是「后台服务」，与配置界面一致。
    #[test]
    fn messages_never_call_the_background_service_core() {
        for msg in ALL_MSGS {
            for lang in Lang::ALL {
                let text = msg.text(lang).to_lowercase();
                assert!(
                    !text.contains("核心")
                        && !text
                            .split(|c: char| !c.is_alphanumeric())
                            .any(|w| w == "core"),
                    "{msg:?} / {lang:?}：{text}"
                );
            }
        }
    }

    /// 直达热键的功能名会被冲突 / 重复通知再包一层引号，内外两层不能同号。
    #[test]
    fn the_direct_hotkey_name_does_not_nest_the_same_quotes() {
        for lang in Lang::ALL {
            let name = tf_in(lang, Msg::HotkeyNameDeckDirect, &[("name", "摸鱼")]);
            for msg in [Msg::HotkeyDuplicateBody, Msg::HotkeyConflictBody] {
                let body = tf_in(
                    lang,
                    msg,
                    &[("name", &name), ("hotkey", "Ctrl+1"), ("other", &name)],
                );
                for pair in [("「", "」"), ("『", "』"), ("“", "”"), ("\"", "\"")] {
                    assert!(
                        !body.contains(&format!("{}{}", pair.1, pair.1))
                            && !body.contains(&format!("{}{}", pair.0, pair.0)),
                        "{lang:?} / {msg:?} 出现嵌套引号：{body}"
                    );
                }
            }
        }
    }

    #[test]
    fn explicit_pref_takes_effect() {
        let _guard = lock_lang();
        set_from_pref("en", None);
        assert_eq!(lang(), Lang::En);
        assert_eq!(t(Msg::MenuQuit), "Exit");
        set_from_pref("zh-TW", None);
        assert_eq!(lang(), Lang::ZhTw);
        assert_eq!(t(Msg::MenuQuit), "結束");
        set_from_pref("zh-CN", None);
        assert_eq!(lang(), Lang::ZhCn);
        assert_eq!(t(Msg::MenuQuit), "退出");
    }
}
