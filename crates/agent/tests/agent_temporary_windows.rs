//! 端到端：ZoneDeck 启动后新打开、没被任何规则认领的窗口临时归入启用的工作区，
//! 切走时跟着它藏起来、切回来再出现；启动前就在的、规则或常驻列表认领的不收。
//!
//! 临时归属认的是「启动之后新出现的窗口」，而测试窗口都开在同一个进程里：
//! 并行跑的话，一个核心会把别的用例的窗口也收进来。本文件的用例因此串行执行。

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

fn title(case: &str, what: &str) -> String {
    format!("ZoneDeckTemp_{case}_{what}")
}

fn rule(title: &str) -> WindowRule {
    WindowRule::from_regex(format!("^{title}$"))
}

/// 两个都收新窗口的工作区，a 启用。
fn two_decks() -> Config {
    let mut config = quiet_config();
    config.decks = vec![
        Deck {
            id: "a".to_string(),
            ..Deck::default()
        },
        Deck {
            id: "b".to_string(),
            order: 1,
            ..Deck::default()
        },
    ];
    config.active_deck = "a".to_string();
    config
}

fn start(config: Config, pipe: &str) -> (tempfile::TempDir, Agent) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    config.save(&path).unwrap();
    let agent = Agent::start(&path, pipe);
    (dir, agent)
}

fn switch(agent: &Agent, id: &str) {
    agent.send(Command::SwitchDeck { id: id.to_string() });
}

/// 等核心把这个窗口收进某个工作区。
fn wait_adopted(agent: &Agent, window: &TestWindow, deck: &str) {
    wait_until(&format!("新窗口应临时归入工作区 {deck}"), || {
        agent.temporary_deck_of(window.id()).as_deref() == Some(deck)
    });
}

#[test]
fn a_new_window_follows_the_workspace_it_was_opened_in() {
    let _serial = serial();
    let before = TestWindow::open(&title("follow", "before"));
    let (_dir, agent) = start(two_decks(), r"\\.\pipe\zonedeck_test_temp_follow");
    let fresh = TestWindow::open(&title("follow", "fresh"));

    wait_adopted(&agent, &fresh, "a");
    assert_eq!(
        agent.temporary_deck_of(before.id()),
        None,
        "启动前就在的窗口不收"
    );

    // 隐藏热键只认规则，临时成员不受它影响。
    agent.send(Command::Hide);
    std::thread::sleep(Duration::from_millis(300));
    assert!(fresh.is_visible(), "隐藏热键不藏临时成员");
    agent.send(Command::Show);

    switch(&agent, "b");
    wait_until("切到 b，临时归入 a 的窗口应藏起", || {
        !fresh.is_visible()
    });
    assert!(before.is_visible(), "不属于任何工作区的窗口留在桌面上");
    let groups = agent.temporary_windows();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].deck_id, "a");
    assert!(!groups[0].windows[0].visible, "藏在 a 的抽屉里");

    switch(&agent, "a");
    wait_until("切回 a，它应回来", || fresh.is_visible());
    assert_eq!(
        agent.temporary_deck_of(fresh.id()).as_deref(),
        Some("a"),
        "被 ZoneDeck 自己恢复的窗口归属不变"
    );

    fresh.close();
    wait_until("窗口关掉后归属随之解除", || {
        agent.temporary_windows().is_empty()
    });
    agent.quit();
    before.close();
}

#[test]
fn a_workspace_that_takes_no_new_windows_leaves_them_alone() {
    let _serial = serial();
    let mut config = two_decks();
    config.decks[0].adopt_new_windows = false;
    let (_dir, agent) = start(config, r"\\.\pipe\zonedeck_test_temp_off");
    let fresh = TestWindow::open(&title("off", "fresh"));

    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(agent.temporary_deck_of(fresh.id()), None);
    switch(&agent, "b");
    std::thread::sleep(Duration::from_millis(300));
    assert!(fresh.is_visible(), "没被收编的窗口切换时不动");

    agent.quit();
    fresh.close();
}

#[test]
fn pinned_windows_stay_on_screen_in_every_workspace() {
    let _serial = serial();
    let bound = title("pinned", "bound");
    let late = title("pinned", "late");
    let mut config = two_decks();
    // 绑在 a 上、又常驻的窗口：常驻优先，切走 a 也不藏。
    config.decks[0].window_rules = vec![rule(&bound)];
    config.pinned_windows = vec![rule(&bound), rule(&late)];
    let pinned_bound = TestWindow::open(&bound);
    let (_dir, agent) = start(config, r"\\.\pipe\zonedeck_test_temp_pinned");
    let pinned_late = TestWindow::open(&late);
    let fresh = TestWindow::open(&title("pinned", "fresh"));

    // 后开的窗口已被收编，说明先开的常驻窗口的显示事件也处理过了。
    wait_adopted(&agent, &fresh, "a");
    assert_eq!(
        agent.temporary_deck_of(pinned_late.id()),
        None,
        "常驻窗口不会临时归入哪个工作区"
    );

    switch(&agent, "b");
    wait_until("切到 b，临时成员藏起", || !fresh.is_visible());
    assert!(pinned_bound.is_visible(), "常驻窗口即便绑在 a 上也不藏");
    assert!(pinned_late.is_visible());

    agent.quit();
    pinned_bound.close();
    pinned_late.close();
    fresh.close();
}

#[test]
fn pinning_a_window_parked_by_a_switch_brings_it_back() {
    let _serial = serial();
    let parked = title("repin", "parked");
    let mut config = two_decks();
    config.decks[0].window_rules = vec![rule(&parked)];
    let window = TestWindow::open(&parked);
    let (_dir, agent) = start(config, r"\\.\pipe\zonedeck_test_temp_repin");

    switch(&agent, "b");
    wait_until("切到 b，a 绑着的窗口收进抽屉", || {
        !window.is_visible()
    });
    agent.reload_with(|c| c.pinned_windows = vec![rule(&parked)]);
    wait_until("设为常驻后它应回到桌面上", || {
        window.is_visible()
    });

    switch(&agent, "a");
    switch(&agent, "b");
    std::thread::sleep(Duration::from_millis(300));
    assert!(window.is_visible(), "常驻之后来回切换都不再藏它");

    agent.quit();
    window.close();
}

#[test]
fn a_rule_claiming_a_temporary_window_ends_its_adoption() {
    let _serial = serial();
    let claimed = title("claim", "fresh");
    let (_dir, agent) = start(two_decks(), r"\\.\pipe\zonedeck_test_temp_claim");
    let fresh = TestWindow::open(&claimed);
    wait_adopted(&agent, &fresh, "a");

    agent.reload_with(|c| {
        c.sets = vec![Deck {
            id: "set-claim".to_string(),
            window_rules: vec![rule(&claimed)],
            ..Deck::default()
        }];
    });
    wait_until("被窗口组的规则认领后解除临时归属", || {
        agent.temporary_deck_of(fresh.id()).is_none()
    });
    switch(&agent, "b");
    std::thread::sleep(Duration::from_millis(300));
    assert!(fresh.is_visible(), "不再属于 a，切走也不藏");

    agent.quit();
    fresh.close();
}

#[test]
fn temporary_windows_are_listed_per_workspace_in_config_order() {
    let _serial = serial();
    let mut config = two_decks();
    config.active_deck = "b".to_string();
    let (_dir, agent) = start(config, r"\\.\pipe\zonedeck_test_temp_list");
    let in_b = TestWindow::open(&title("list", "in_b"));
    wait_adopted(&agent, &in_b, "b");

    switch(&agent, "a");
    wait_until("切到 a，b 的临时成员藏起", || !in_b.is_visible());
    let in_a = TestWindow::open(&title("list", "in_a"));
    wait_adopted(&agent, &in_a, "a");

    let groups = agent.temporary_windows();
    let ids: Vec<&str> = groups.iter().map(|g| g.deck_id.as_str()).collect();
    assert_eq!(ids, ["a", "b"], "按配置里的次序，不按收编先后");
    let a = &groups[0].windows[0];
    assert_eq!(a.hwnd, in_a.id());
    assert_eq!(a.title, title("list", "in_a"));
    assert!(a.process.to_ascii_lowercase().ends_with(".exe"), "{a:?}");
    assert!(!a.path.is_empty());
    assert!(a.visible);
    assert_eq!(groups[1].windows[0].hwnd, in_b.id());
    assert!(!groups[1].windows[0].visible, "藏在 b 的抽屉里");

    agent.quit();
    assert!(in_b.is_visible(), "退出时抽屉里的临时成员也要还回来");
    in_a.close();
    in_b.close();
}

#[test]
fn deleting_a_workspace_releases_its_temporary_windows() {
    let _serial = serial();
    let (_dir, agent) = start(two_decks(), r"\\.\pipe\zonedeck_test_temp_delete");
    let fresh = TestWindow::open(&title("delete", "fresh"));
    wait_adopted(&agent, &fresh, "a");

    switch(&agent, "b");
    wait_until("切到 b，临时成员藏起", || !fresh.is_visible());
    agent.reload_with(|c| c.decks.retain(|d| d.id != "a"));
    wait_until(
        "工作区 a 删掉后它的临时成员回到桌面上",
        || fresh.is_visible(),
    );
    assert!(agent.temporary_windows().is_empty(), "归属随工作区一起解除");

    agent.quit();
    fresh.close();
}

#[test]
fn cloaked_and_shell_windows_are_never_adopted() {
    let _serial = serial();
    let (_dir, agent) = start(two_decks(), r"\\.\pipe\zonedeck_test_temp_shell");
    let cloaked = TestWindow::open_cloaked(&title("shell", "cloaked"));
    let shell = TestWindow::open_with_class(&title("shell", "core"), "Windows.UI.Core.CoreWindow");
    let fresh = TestWindow::open(&title("shell", "fresh"));

    // 后开的窗口已被收编，说明先开的两个的显示事件也处理过了。
    wait_adopted(&agent, &fresh, "a");
    assert!(
        zonedeck_platform::window::is_cloaked(cloaked.id()),
        "前提：窗口被 DWM 隐去"
    );
    assert!(
        cloaked.is_visible(),
        "前提：被隐去的窗口 IsWindowVisible 仍为真"
    );
    assert_eq!(
        agent.temporary_deck_of(cloaked.id()),
        None,
        "被 DWM 隐去的窗口不收"
    );
    assert_eq!(agent.temporary_deck_of(shell.id()), None, "外壳窗口不收");

    switch(&agent, "b");
    wait_until("切到 b，临时成员藏起", || !fresh.is_visible());
    assert!(cloaked.is_visible(), "没被收编，切换时不会被 SW_HIDE");
    assert!(shell.is_visible());

    agent.quit();
    cloaked.close();
    shell.close();
    fresh.close();
}
