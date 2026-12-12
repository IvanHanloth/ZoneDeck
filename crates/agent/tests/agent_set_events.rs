//! 端到端：窗口组碰上窗口事件——窗口被关掉、被外部叫回来、被恢复工具放出来。
//!
//! 窗口事件钩子把事件转发给本进程里最后启动的那个核心（见 `zonedeck_platform::win_event`），
//! 并行跑的话一个核心收不到自己窗口的销毁 / 显示事件。本文件的用例因此串行执行。

mod support;

use std::sync::Mutex;
use std::time::Duration;

use zonedeck_common::ipc::Command;
use zonedeck_common::{Config, Deck, WindowRule};

use support::{Agent, TestWindow, quiet_config, wait_until};

/// 本文件的用例逐个执行，见模块说明。
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

struct Titles {
    chat: String,
    work: String,
}

fn titles(case: &str) -> Titles {
    Titles {
        chat: format!("ZoneDeckSetEventsChat_{case}"),
        work: format!("ZoneDeckSetEventsWork_{case}"),
    }
}

fn rule(title: &str) -> WindowRule {
    WindowRule::from_regex(format!("^{title}$"))
}

/// 工作区 a 绑着 chat 与 work，工作区 b 什么都不绑；窗口组 chat 只绑 chat。
fn sets_config(t: &Titles) -> Config {
    let mut config = quiet_config();
    config.decks = vec![
        Deck {
            id: "a".to_string(),
            window_rules: vec![rule(&t.chat), rule(&t.work)],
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
    config.sets = vec![Deck {
        id: "chat".to_string(),
        window_rules: vec![rule(&t.chat)],
        ..Deck::default()
    }];
    config.active_deck = "a".to_string();
    config
}

/// 默认工作区什么都不绑；窗口组 chat 跟随主隐藏（同 v3.2.0 迁移来的那一组）。
fn follower_config(t: &Titles) -> Config {
    let mut config = quiet_config();
    config.sets = vec![Deck {
        id: "chat".to_string(),
        window_rules: vec![rule(&t.chat)],
        follow_main_hide: true,
        ..Deck::default()
    }];
    config
}

fn start_with(config: Config, pipe: &str) -> (tempfile::TempDir, Agent) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    config.save(&path).unwrap();
    let agent = Agent::start(&path, pipe);
    (dir, agent)
}

fn start_followers(t: &Titles, pipe: &str) -> (tempfile::TempDir, Agent) {
    start_with(follower_config(t), pipe)
}

#[test]
fn closing_the_last_window_of_a_followed_set_ends_the_main_hide() {
    let _serial = serial();
    let t = titles("closed");
    let chat = TestWindow::open(&t.chat);
    let (_dir, agent) = start_followers(&t, r"\\.\pipe\zonedeck_test_set_events_closed");

    agent.send(Command::Toggle);
    wait_until("主隐藏藏起 chat", || !chat.is_visible());
    assert!(agent.status().hidden);
    chat.close();
    wait_until(
        "窗口关掉后窗口组与主隐藏状态都应撤掉",
        || {
            let status = agent.status();
            !status.hidden && status.hidden_sets.is_empty()
        },
    );

    // 切换键回到「隐藏」，而不是空跑一次显示。
    let again = TestWindow::open(&t.chat);
    agent.send(Command::Toggle);
    wait_until("切换键照常隐藏", || !again.is_visible());
    agent.send(Command::Toggle);
    wait_until("再按一下回来", || again.is_visible());
    agent.quit();
    again.close();
}

#[test]
fn a_second_main_hide_also_hides_new_and_returned_windows_of_a_hidden_set() {
    let _serial = serial();
    let t = titles("rehide");
    let first = TestWindow::open(&t.chat);
    let (_dir, agent) = start_followers(&t, r"\\.\pipe\zonedeck_test_set_events_rehide");

    agent.send(Command::Hide);
    wait_until("主隐藏藏起 chat", || !first.is_visible());
    // 隐藏着的时候又开了一个命中规则的窗口：再按一次只隐藏，它也该藏起来。
    let second = TestWindow::open(&t.chat);
    agent.send(Command::Hide);
    wait_until("再次主隐藏补藏新窗口", || !second.is_visible());
    assert_eq!(agent.status().hidden_sets, ["chat"]);

    // 被外部叫回来（过了宽限期，不再自动压回去）的绑定窗口，再隐藏一次也该回去。
    std::thread::sleep(Duration::from_millis(3300));
    first.show();
    wait_until("窗口被外部叫回来", || first.is_visible());
    std::thread::sleep(Duration::from_millis(300));
    assert!(first.is_visible());
    agent.send(Command::Hide);
    wait_until("再次主隐藏把它藏回去", || !first.is_visible());
    assert!(!second.is_visible(), "先前补藏的还藏着");

    agent.send(Command::Show);
    wait_until("主显示一并放出", || {
        first.is_visible() && second.is_visible()
    });
    assert!(!agent.status().hidden);
    agent.quit();
    first.close();
    second.close();
}

#[test]
fn the_restore_tool_releases_windows_held_by_sets_and_drawers() {
    let _serial = serial();
    let t = titles("restore");
    let chat = TestWindow::open(&t.chat);
    let work = TestWindow::open(&t.work);
    let (_dir, agent) = start_with(
        sets_config(&t),
        r"\\.\pipe\zonedeck_test_set_events_restore",
    );

    // 窗口组藏着的窗口：放出来，窗口组随之算显示着。
    agent.toggle_set("chat");
    wait_until("聊天被藏起", || !chat.is_visible());
    agent.send(Command::ReleaseWindows {
        hwnds: vec![chat.id()],
    });
    wait_until("恢复工具放出聊天", || chat.is_visible());
    std::thread::sleep(Duration::from_millis(300));
    assert!(chat.is_visible(), "放出来就不再被当成自我显示压回去");
    assert!(
        agent.status().hidden_sets.is_empty(),
        "窗口组的记录随之清掉"
    );

    // 工作区抽屉里的窗口同样放出来，且不在抽屉里留记录。
    agent.send(Command::SwitchDeck {
        id: "b".to_string(),
    });
    wait_until("切到 b，WORK 收进 a 的抽屉", || !work.is_visible());
    agent.send(Command::ReleaseWindows {
        hwnds: vec![work.id()],
    });
    wait_until("恢复工具放出 WORK", || work.is_visible());
    std::thread::sleep(Duration::from_millis(300));
    assert!(work.is_visible());
    agent.send(Command::SwitchDeck {
        id: "a".to_string(),
    });
    agent.send(Command::SwitchDeck {
        id: "b".to_string(),
    });
    wait_until("记录已放掉，之后照常随 a 收起", || {
        !work.is_visible()
    });
    agent.quit();
    chat.close();
    work.close();
}
