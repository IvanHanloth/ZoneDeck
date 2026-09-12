//! 端到端：切换工作区只收起规则命中的窗口，没被绑定的窗口留在桌面上。
//!
//! 两条切换路径都走一遍：`SwitchDeck`（直达热键、托盘菜单同路）与配置界面改启用工作区后的
//! `ReloadConfig`。「捎带前台窗口」与配置窗口那两支要求测试抢占前台或伪装成配置程序，
//! 改由 `zonedeck_domain::hide` 的用例覆盖。

mod support;

use std::path::Path;

use zonedeck_common::ipc::Command;
use zonedeck_common::{Config, Deck, WindowRule};

use support::{Agent, TestWindow, quiet_config, wait_until};

const BOUND_TITLE: &str = "ZoneDeckDeckSwitchBoundWindow";
const FREE_TITLE: &str = "ZoneDeckDeckSwitchFreeWindow";

/// 两个工作区：a 绑定测试窗口，b 没有规则。
fn deck_config() -> Config {
    let mut config = quiet_config();
    config.decks = vec![
        Deck {
            id: "a".to_string(),
            window_rules: vec![WindowRule::from_regex(format!("^{BOUND_TITLE}$"))],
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

/// 像配置界面那样改启用工作区：整份经 `Config::from_value` 归一后写盘。
fn set_active_deck(path: &Path, id: &str) {
    let mut value = serde_json::to_value(Config::load(path).unwrap()).unwrap();
    value["active_deck"] = id.into();
    Config::from_value(value).unwrap().save(path).unwrap();
}

#[test]
fn switching_decks_hides_only_the_bound_windows() {
    let bound = TestWindow::open(BOUND_TITLE);
    let free = TestWindow::open(FREE_TITLE);

    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    deck_config().save(&config_path).unwrap();

    let agent = Agent::start(&config_path, r"\\.\pipe\zonedeck_test_deck_switch");
    let rev = agent.status().config_rev;
    assert_eq!(agent.status().active_deck, "a");

    // 直达切换：核心自己换配置并写盘。
    agent.send(Command::SwitchDeck {
        id: "b".to_string(),
    });
    wait_until("切到 b 后，a 绑定的窗口应被收起", || {
        !bound.is_visible()
    });
    assert!(free.is_visible(), "没被绑定的窗口不该被收起");
    let status = agent.status();
    assert_eq!(
        (status.active_deck.as_str(), status.config_rev),
        ("b", rev + 1),
        "切换后核心写盘一次"
    );

    agent.send(Command::SwitchDeck {
        id: "a".to_string(),
    });
    wait_until("切回 a 后，绑定的窗口应恢复", || {
        bound.is_visible()
    });
    assert_eq!(agent.status().config_rev, rev + 2);

    // 配置界面改启用工作区：核心重载时按旧规则收起上一个工作区，不算自己写盘。
    set_active_deck(&config_path, "b");
    agent.send(Command::ReloadConfig);
    wait_until("重载切到 b 后，a 绑定的窗口应被收起", || {
        !bound.is_visible()
    });
    assert!(free.is_visible(), "没被绑定的窗口不该被收起");
    let status = agent.status();
    assert_eq!(
        (status.active_deck.as_str(), status.config_rev),
        ("b", rev + 2),
        "重载不算核心自己写盘"
    );

    set_active_deck(&config_path, "a");
    agent.send(Command::ReloadConfig);
    wait_until("重载切回 a 后，绑定的窗口应恢复", || {
        bound.is_visible()
    });

    agent.quit();
    bound.close();
    free.close();
}
