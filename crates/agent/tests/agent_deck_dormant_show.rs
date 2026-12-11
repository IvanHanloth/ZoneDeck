//! 端到端：被切走的工作区里，寄存着的窗口被程序自己显示出来时按宽限期规则处理——
//! 刚切走就弹出的压回去；之后被拉回正常形态的视为用户恢复，移出寄存记录、恢复文件随之清空。
//!
//! 窗口事件钩子把事件转给进程里最后一个核心，所以这个用例单独成一个测试程序。

mod support;

use zonedeck_common::ipc::Command;
use zonedeck_common::{Config, Deck, WindowRule};
use zonedeck_domain::recovery;

use support::{Agent, TestWindow, quiet_config, wait_until};

const TITLE: &str = "ZoneDeckDormantShowWindow";

/// 两个工作区：a 绑定测试窗口，b 没有规则，a 启用。
fn deck_config() -> Config {
    let mut config = quiet_config();
    config.decks = vec![
        Deck {
            id: "a".to_string(),
            window_rules: vec![WindowRule::from_regex(format!("^{TITLE}$"))],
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
fn a_parked_deck_window_that_shows_itself_is_put_back() {
    let window = TestWindow::open(TITLE);

    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    deck_config().save(&config_path).unwrap();
    let recovery_path = dir.path().join(recovery::RECOVERY_FILE_NAME);

    let agent = Agent::start(&config_path, r"\\.\pipe\zonedeck_test_deck_dormant_show");
    agent.send(Command::SwitchDeck {
        id: "b".to_string(),
    });
    wait_until("切到 b 后窗口应被收起", || !window.is_visible());
    assert!(recovery_path.exists(), "寄存的记录应落进恢复文件");

    // 刚切走，程序就把窗口弹出来：宽限期内压回去，不出现在 b 的场景里。
    window.show();
    wait_until("寄存的窗口自行显示后应被压回去", || {
        !window.is_visible()
    });
    assert!(recovery_path.exists(), "压回去的窗口仍在寄存记录里");

    // 再被拉回正常形态：视为用户恢复，不再去抢，记录随之清掉。
    window.show();
    wait_until("被真恢复的窗口应移出寄存记录", || {
        !recovery_path.exists()
    });
    assert!(window.is_visible(), "不得再去动被用户恢复的窗口");

    // 切回 a：抽屉已空，窗口照旧显示。
    agent.send(Command::SwitchDeck {
        id: "a".to_string(),
    });
    assert!(window.is_visible());

    agent.quit();
    window.close();
}
