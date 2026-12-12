//! 端到端：托盘图标在隐藏、切换工作区与重载配置之后都与状态对齐；
//! 托盘菜单切换自动隐藏只写启用工作区的这一项覆盖。

mod support;

use std::path::Path;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::{NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, WM_COMMAND};
use windows::core::{PCWSTR, w};
use zonedeck_agent::MENU_AUTO_HIDE;
use zonedeck_common::config::MAX_AUTO_HIDE_TIME;
use zonedeck_common::ipc::Command;
use zonedeck_common::{Config, Deck, DeckOverrides, WindowRule};

use support::{Agent, TestWindow, quiet_config, wait_until};

/// 核心托盘图标的 uID，见平台层 `ui/tray.rs` 的 `TRAY_ID`。
const TRAY_ID: u32 = 1;
const BOUND_TITLE: &str = "ZoneDeckTraySyncBoundWindow";

/// 核心的托盘图标此刻是否挂在任务栏上。
fn tray_present(agent: HWND) -> bool {
    let id = NOTIFYICONIDENTIFIER {
        cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: agent,
        uID: TRAY_ID,
        ..Default::default()
    };
    unsafe { Shell_NotifyIconGetRect(&id).is_ok() }
}

/// 本机有没有托盘宿主（explorer 的任务栏）；没有时跳过托盘断言。
fn tray_host_available() -> bool {
    unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).is_ok() }
}

/// 启用工作区此刻在文件里的覆盖项。
fn active_overrides(path: &Path) -> DeckOverrides {
    let Config {
        decks, active_deck, ..
    } = Config::load(path).unwrap();
    decks
        .into_iter()
        .find(|d| d.id == active_deck)
        .expect("启用工作区须存在")
        .overrides
}

#[test]
fn the_tray_icon_follows_hiding_across_deck_switches_and_reloads() {
    if !tray_host_available() {
        eprintln!("本机没有托盘宿主（explorer 的任务栏），跳过托盘图标断言");
        return;
    }

    let bound = TestWindow::open(BOUND_TITLE);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let mut config = quiet_config();
    // 「同时隐藏托盘图标」随工作区，开在全局配置里，a / b 都跟随。
    config.global_scope.hide_icon_after_hide = true;
    config.decks = vec![
        Deck {
            id: "a".to_string(),
            window_rules: vec![WindowRule::from_regex(format!("^{BOUND_TITLE}$"))],
            adopt_new_windows: false,
            ..Deck::default()
        },
        Deck {
            id: "b".to_string(),
            order: 1,
            adopt_new_windows: false,
            ..Deck::default()
        },
    ];
    config.active_deck = "a".to_string();
    config.save(&path).unwrap();

    let agent = Agent::start_with_tray(&path, r"\\.\pipe\zonedeck_test_tray_sync");
    wait_until("托盘图标应已挂上", || tray_present(agent.hwnd));

    for round in 1..=10 {
        agent.send(Command::Hide);
        wait_until(
            &format!("第 {round} 轮：隐藏后图标应撤下"),
            || !bound.is_visible() && !tray_present(agent.hwnd),
        );
        agent.send(Command::SwitchDeck {
            id: "b".to_string(),
        });
        wait_until(
            &format!("第 {round} 轮：切到没有隐藏的 b 后图标应出现"),
            || tray_present(agent.hwnd),
        );
        agent.send(Command::SwitchDeck {
            id: "a".to_string(),
        });
        wait_until(
            &format!("第 {round} 轮：切回 a 并恢复窗口后图标应在"),
            || bound.is_visible() && tray_present(agent.hwnd),
        );
    }

    agent.send(Command::Hide);
    wait_until("隐藏后图标应撤下", || !tray_present(agent.hwnd));
    let set_a = |c: &mut Config, value: Option<bool>| {
        let a = c.decks.iter_mut().find(|d| d.id == "a").unwrap();
        a.overrides.hide_icon_after_hide = value;
    };
    agent.reload_with(|c| set_a(c, Some(false)));
    wait_until(
        "隐藏状态下 a 单独关掉「同时隐藏托盘图标」并重载，图标应出现",
        || tray_present(agent.hwnd),
    );
    agent.reload_with(|c| set_a(c, None));
    wait_until("a 改回跟随全局后图标应再撤下", || {
        !tray_present(agent.hwnd)
    });
    agent.reload_with(|c| c.global_scope.hide_icon_after_hide = false);
    wait_until(
        "隐藏状态下关掉「同时隐藏托盘图标」并重载，图标应出现",
        || tray_present(agent.hwnd),
    );

    agent.reload_with(|c| c.setting.tray_enabled = false);
    wait_until("关闭托盘并重载后图标应撤下", || {
        !tray_present(agent.hwnd)
    });
    agent.send(Command::Show);
    agent.send(Command::SwitchDeck {
        id: "b".to_string(),
    });
    agent.send(Command::SwitchDeck {
        id: "a".to_string(),
    });
    assert!(
        !tray_present(agent.hwnd),
        "托盘关闭时显示、切换都不该把图标挂回来"
    );

    agent.quit();
    bound.close();
}

#[test]
fn toggling_auto_hide_from_the_tray_writes_only_that_override() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let mut config = quiet_config();
    config.global_scope.auto_hide_time = MAX_AUTO_HIDE_TIME;
    config.decks[0].overrides.hide_current = Some(false);
    config.save(&path).unwrap();

    let agent = Agent::start(&path, r"\\.\pipe\zonedeck_test_tray_auto_hide");
    let rev = agent.status().config_rev;

    // 等同在托盘菜单里点「自动隐藏」。
    agent.post(WM_COMMAND, MENU_AUTO_HIDE, 0);
    wait_until("托盘切换后核心应启用自动隐藏", || {
        agent.status().auto_hide_enabled
    });
    assert_eq!(agent.status().config_rev, rev + 1, "托盘切换后核心写盘一次");
    assert_eq!(
        active_overrides(&path),
        DeckOverrides {
            hide_current: Some(false),
            auto_hide_enabled: Some(true),
            ..DeckOverrides::default()
        },
        "只多出自动隐藏这一项"
    );

    agent.post(WM_COMMAND, MENU_AUTO_HIDE, 0);
    wait_until("再切一次核心应暂停自动隐藏", || {
        !agent.status().auto_hide_enabled
    });
    assert_eq!(agent.status().config_rev, rev + 2);
    assert_eq!(
        active_overrides(&path),
        DeckOverrides {
            hide_current: Some(false),
            auto_hide_enabled: Some(false),
            ..DeckOverrides::default()
        },
        "切回与全局相同的值也仍是单独设置"
    );

    agent.quit();
}
