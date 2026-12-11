//! 托盘菜单的构建与菜单项对应的动作。

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, MF_CHECKED, MF_SEPARATOR, MF_STRING, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
};
use windows::core::PCWSTR;

use zonedeck_common::{Config, log_warn};
use zonedeck_platform::i18n::{self, Lang, Msg};
use zonedeck_platform::logging;
use zonedeck_platform::wide::{append_menu_item, append_menu_text};

use super::commands::autostart_method_name;
use super::{
    AgentState, MENU_ABOUT, MENU_AUTO_HIDE, MENU_AUTOSTART, MENU_DECK_BASE, MENU_QUIT,
    MENU_RESTORE, MENU_SET_BASE, MENU_SETTINGS, MENU_TOGGLE,
};

/// 托盘菜单切换自动隐藏：只改启用工作区的这一项，落盘后生效。
pub(super) fn toggle_auto_hide(state: &mut AgentState, hwnd: HWND) {
    let enabled = flip_auto_hide(&mut state.config);
    logging::debug(if enabled {
        "托盘菜单：已启用自动隐藏"
    } else {
        "托盘菜单：已暂停自动隐藏"
    });
    state.persist_config("托盘切换自动隐藏");
    state.refresh_runtime(hwnd);
}

/// 翻转启用工作区的自动隐藏：按 [`auto_hide_override`] 写它的覆盖项并同步顶层，返回新值。
fn flip_auto_hide(config: &mut Config) -> bool {
    let enabled = !config.setting.auto_hide_enabled;
    let global = config.global_scope.auto_hide_enabled;
    let active = config.active_deck.clone();
    if let Some(deck) = config.decks.iter_mut().find(|d| d.id == active) {
        deck.overrides.auto_hide_enabled = auto_hide_override(enabled, global);
    }
    config.setting.auto_hide_enabled = enabled;
    enabled
}

/// 托盘切换后的覆盖值：与全局相同即跟随全局。
fn auto_hide_override(new: bool, global: bool) -> Option<bool> {
    (new != global).then_some(new)
}

pub(super) fn toggle_autostart(state: &AgentState) {
    let auto = match zonedeck_platform::autostart::Autostart::standard() {
        Ok(auto) => auto,
        Err(e) => {
            log_warn!("托盘菜单切换开机自启失败，无法确定核心程序路径，自启状态未改变: {e}");
            return;
        }
    };
    let admin = state.config.setting.autostart_admin;
    let (title, message) = if auto.status().is_some() {
        auto.disable();
        logging::debug("托盘菜单：已关闭开机自启");
        (Msg::AutostartOffTitle, Msg::AutostartOffBody)
    } else {
        match auto.enable(admin) {
            Ok(method) => {
                logging::debug(&format!(
                    "托盘菜单：已开启开机自启，方式为{}（管理员权限={admin}）",
                    autostart_method_name(method)
                ));
                match method {
                    zonedeck_platform::autostart::Method::TaskScheduler if admin => {
                        (Msg::AutostartOnTitle, Msg::AutostartOnTaskAdmin)
                    }
                    zonedeck_platform::autostart::Method::TaskScheduler => {
                        (Msg::AutostartOnTitle, Msg::AutostartOnTaskUser)
                    }
                    zonedeck_platform::autostart::Method::Registry => {
                        (Msg::AutostartOnTitle, Msg::AutostartOnRegistry)
                    }
                }
            }
            Err(e) => {
                log_warn!(
                    "托盘菜单开启开机自启失败，开机后核心不会自动运行（管理员权限={admin}，任务名 {}）: {e}",
                    zonedeck_platform::autostart::TASK_NAME
                );
                (Msg::AutostartFailTitle, Msg::AutostartFailBody)
            }
        }
    };
    if state.config.notifications.on_autostart {
        state.notify(title, message);
    }
}

/// 托盘菜单里的一条工作区：显示名与是不是当前启用的那个。
pub(super) struct DeckEntry {
    pub name: String,
    pub active: bool,
}

/// 托盘菜单里的一条程序集：「显示「名字」」，显示着就打勾。
pub(super) struct SetEntry {
    pub label: String,
    pub visible: bool,
}

/// 托盘菜单「自动隐藏」一项的文字，带上启用工作区的名字。
fn auto_hide_label(decks: &[DeckEntry], lang: Lang) -> String {
    let active = decks.iter().find(|d| d.active).map_or("", |d| &d.name);
    i18n::tf_in(lang, Msg::MenuAutoHide, &[("name", active)])
}

pub(super) fn show_tray_menu(
    hwnd: HWND,
    hidden: bool,
    auto_hide_on: bool,
    decks: &[DeckEntry],
    sets: &[SetEntry],
) -> bool {
    let autostart_on = zonedeck_platform::autostart::Autostart::standard()
        .map(|a| a.status().is_some())
        .unwrap_or(false);
    let toggle_label = if hidden {
        Msg::MenuShowWindows
    } else {
        Msg::MenuHideWindows
    };
    let auto_hide_text = auto_hide_label(decks, i18n::lang());
    let checked = |on: bool| {
        if on {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        }
    };
    zonedeck_platform::wide::show_popup_menu(hwnd, TPM_LEFTALIGN | TPM_BOTTOMALIGN, |menu| unsafe {
        append_menu_item(menu, MF_STRING, MENU_SETTINGS, Msg::MenuSettings);
        append_menu_item(menu, MF_STRING, MENU_TOGGLE, toggle_label);
        append_menu_item(menu, MF_STRING, MENU_RESTORE, Msg::MenuRestoreTool);
        append_menu_text(menu, checked(auto_hide_on), MENU_AUTO_HIDE, &auto_hide_text);
        append_menu_item(
            menu,
            checked(autostart_on),
            MENU_AUTOSTART,
            Msg::MenuAutostart,
        );
        append_menu_item(menu, MF_STRING, MENU_ABOUT, Msg::MenuAbout);
        // 工作区不止一个时才列出。
        if decks.len() > 1 {
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            for (i, deck) in decks.iter().enumerate() {
                append_menu_text(menu, checked(deck.active), MENU_DECK_BASE + i, &deck.name);
            }
        }
        // 程序集各自独立，勾选项表示「显示着」，点一下切换。
        if !sets.is_empty() {
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            for (i, set) in sets.iter().enumerate() {
                append_menu_text(menu, checked(set.visible), MENU_SET_BASE + i, &set.label);
            }
        }
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        append_menu_item(menu, MF_STRING, MENU_QUIT, Msg::MenuQuit);
    })
}

#[cfg(test)]
mod tests {
    use super::super::decks::deck_entries;
    use super::*;
    use zonedeck_common::config::DEFAULT_DECK_ID;
    use zonedeck_common::{Deck, DeckOverrides};

    fn active_overrides(config: &Config) -> &DeckOverrides {
        let active = config.decks.iter().find(|d| d.id == config.active_deck);
        &active.expect("默认配置自带启用工作区").overrides
    }

    #[test]
    fn the_override_follows_global_once_it_matches() {
        assert_eq!(auto_hide_override(true, false), Some(true));
        assert_eq!(auto_hide_override(false, true), Some(false));
        assert_eq!(auto_hide_override(true, true), None);
        assert_eq!(auto_hide_override(false, false), None);
    }

    /// 切一次记下新值且重新归一后仍保留；切回原值后不留覆盖。
    #[test]
    fn toggling_back_leaves_no_override() {
        let mut config = Config::default();
        let before = config.setting.auto_hide_enabled;

        assert_eq!(flip_auto_hide(&mut config), !before);
        assert_eq!(active_overrides(&config).auto_hide_enabled, Some(!before));
        let mut reloaded = config.clone();
        reloaded.normalize();
        assert_eq!(
            reloaded.setting.auto_hide_enabled, !before,
            "重新归一不得算回去"
        );

        assert_eq!(flip_auto_hide(&mut config), before);
        assert_eq!(active_overrides(&config).auto_hide_enabled, None);
    }

    /// 菜单项的名字取自工作区清单：有名字的用名字，未命名的默认工作区用专名。
    #[test]
    fn the_auto_hide_item_names_the_active_deck_in_every_language() {
        let config = Config {
            decks: vec![
                Deck {
                    id: DEFAULT_DECK_ID.to_string(),
                    ..Deck::default()
                },
                Deck {
                    id: "deck-2".to_string(),
                    name: "摸鱼".to_string(),
                    order: 1,
                    ..Deck::default()
                },
            ],
            active_deck: DEFAULT_DECK_ID.to_string(),
            ..Config::default()
        };
        let named = Config {
            active_deck: "deck-2".to_string(),
            ..config.clone()
        };
        for (lang, on_default, on_named) in [
            (Lang::ZhCn, "自动隐藏（默认工作区）", "自动隐藏（摸鱼）"),
            (
                Lang::En,
                "Auto Hide (Default workspace)",
                "Auto Hide (摸鱼)",
            ),
            (Lang::ZhTw, "自動隱藏（預設工作區）", "自動隱藏（摸鱼）"),
        ] {
            assert_eq!(
                auto_hide_label(&deck_entries(&config, lang), lang),
                on_default,
                "{lang:?}"
            );
            assert_eq!(
                auto_hide_label(&deck_entries(&named, lang), lang),
                on_named,
                "{lang:?}"
            );
        }
    }

    /// 顶层其余字段与生效值不一致时，也不会被顺带钉成覆盖。
    #[test]
    fn a_tray_toggle_writes_only_the_auto_hide_override() {
        let mut config = Config::default();
        config.setting.hide_current = !config.global_scope.hide_current;

        flip_auto_hide(&mut config);

        let overrides = active_overrides(&config);
        assert!(overrides.auto_hide_enabled.is_some());
        assert_eq!(overrides.hide_current, None);
    }
}
