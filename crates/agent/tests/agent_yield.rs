//! 端到端：管理员实例请普通权限的核心让位。别的工作区里还藏着窗口时不答应，
//! 窗口也不得因此冒出来；什么都没藏时答应并退出。

mod support;

use zonedeck_common::ipc::{Command, Response};
use zonedeck_common::{Deck, WindowRule};

use support::{Agent, TestWindow, quiet_config, wait_until};

const TITLE: &str = "ZoneDeckYieldTestWindow";

#[test]
fn the_core_only_yields_when_nothing_is_hidden_anywhere() {
    let window = TestWindow::open(TITLE);
    let deck = |id: &str, order, window_rules| Deck {
        id: id.to_string(),
        order,
        window_rules,
        adopt_new_windows: false,
        ..Deck::default()
    };
    let mut config = quiet_config();
    config.decks = vec![
        deck("a", 0, vec![WindowRule::from_regex(format!("^{TITLE}$"))]),
        deck("b", 1, Vec::new()),
    ];
    config.active_deck = "a".to_string();
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    config.save(&config_path).unwrap();

    let agent = Agent::start(&config_path, r"\\.\pipe\zonedeck_test_yield");
    let ask = || agent.client.send(&Command::YieldToElevated).unwrap();
    let switch = |id: &str| agent.send(Command::SwitchDeck { id: id.to_string() });

    switch("b");
    wait_until("切到 b 后窗口应被收起", || !window.is_visible());
    assert!(!agent.hidden(), "当前工作区没藏东西，窗口在 a 的寄存记录里");
    assert_eq!(ask(), Response::Yielding { accepted: false });
    assert!(!window.is_visible(), "不答应就什么都不动");

    switch("a");
    wait_until("切回 a 后窗口应恢复", || window.is_visible());
    // 以管理员身份跑测试时核心本就是管理员，不该让位。
    let accepted = !zonedeck_platform::process::elevation::is_elevated();
    assert_eq!(ask(), Response::Yielding { accepted });
    if accepted {
        agent.wait_exit();
    } else {
        agent.quit();
    }
    window.close();
}
