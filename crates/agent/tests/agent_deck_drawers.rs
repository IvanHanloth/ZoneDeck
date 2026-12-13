//! 端到端：寄存在其他工作区抽屉里的窗口，核心退出时一并恢复、恢复文件随之清空。
//! 核心被强行结束的情形见 `agent_recovery.rs`。

mod support;

use zonedeck_common::ipc::Command;
use zonedeck_common::{Config, Deck, WindowRule};
use zonedeck_domain::recovery;

use support::{Agent, TestWindow, quiet_config, wait_until};

const QUIT_TITLE: &str = "ZoneDeckDrawerQuitWindow";

/// 两个工作区：a 绑定测试窗口，b 没有规则，a 启用。
fn deck_config(title: &str) -> Config {
    let mut config = quiet_config();
    config.decks = vec![
        Deck {
            id: "a".to_string(),
            window_rules: vec![WindowRule::from_regex(format!("^{title}$"))],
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
    config
}

#[test]
fn quitting_restores_windows_parked_in_another_deck() {
    let window = TestWindow::open(QUIT_TITLE);
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    deck_config(QUIT_TITLE).save(&config_path).unwrap();
    let recovery_path = dir.path().join(recovery::RECOVERY_FILE_NAME);

    let agent = Agent::start(&config_path, r"\\.\pipe\zonedeck_test_drawer_quit");
    agent.send(Command::SwitchDeck {
        id: "b".to_string(),
    });
    wait_until(
        "切到 b 后，a 绑定的窗口应收进 a 的抽屉",
        || !window.is_visible(),
    );
    assert!(!agent.hidden(), "启用中的 b 自己没有藏着东西");
    assert!(recovery_path.exists(), "抽屉里藏着窗口，恢复文件须记着");

    agent.quit();
    assert!(
        window.is_visible(),
        "核心退出时，其他工作区抽屉里的窗口也应恢复"
    );
    assert!(!recovery_path.exists(), "退出后恢复文件应已清除");
    window.close();
}
