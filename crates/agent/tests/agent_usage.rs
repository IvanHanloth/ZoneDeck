//! 匿名用量里「隐藏」相关计数的口径：只数真正藏起来的窗口，空按另记一项。

mod support;

use zonedeck_common::WindowRule;
use zonedeck_common::ipc::Command;
use zonedeck_domain::usage::{USAGE_FILE_NAME, UsageLog};

use support::{Agent, TestWindow, quiet_config, wait_until};

#[test]
fn only_windows_taken_off_the_desktop_are_counted() {
    let shown = TestWindow::open("ZoneDeckUsage_shown");
    let background: Vec<_> = (0..3)
        .map(|_| TestWindow::open_hidden("ZoneDeckUsage_background"))
        .collect();

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let mut config = quiet_config();
    config.verhub.analytics = Some(true);
    config.save(&path).unwrap();
    let agent = Agent::start(&path, r"\\.\pipe\zonedeck_test_usage");

    // 还没有绑定：什么都没藏，记一次空按。
    agent.send(Command::Hide);
    assert!(!agent.hidden());

    // 规则同时命中一个可见窗口与几个本来就不可见的窗口。
    agent.reload_with(|c| {
        c.decks[0].window_rules = vec![WindowRule::from_regex("^ZoneDeckUsage_".to_string())];
    });
    agent.send(Command::Hide);
    wait_until("窗口应隐藏", || !shown.is_visible());
    // 已经藏着时再按一次隐藏不算空按。
    agent.send(Command::Hide);
    agent.send(Command::Show);
    wait_until("窗口应恢复", || shown.is_visible());
    assert!(
        background.iter().all(|w| !w.is_visible()),
        "本来就不可见的不该弹出来"
    );

    // 隐藏后程序自己把窗口显示出来：我们藏的那个记一笔，本来就不可见的不算。
    agent.send(Command::Hide);
    wait_until("窗口应再次隐藏", || !shown.is_visible());
    background[0].show();
    shown.show();
    wait_until("自我显示的窗口应被压回去", || {
        !shown.is_visible()
    });
    agent.quit();

    let log = std::fs::read_to_string(dir.path().join(USAGE_FILE_NAME)).unwrap();
    let log: UsageLog = serde_json::from_str(&log).unwrap();
    let total = |key: &str| log.days.values().filter_map(|d| d.get(key)).sum::<u64>();
    assert_eq!(total("hide"), 2);
    assert_eq!(total("windows_hidden"), 2, "不可见的窗口不计入");
    assert_eq!(total("hide_empty"), 1);
    assert_eq!(total("hide_empty_unbound"), 1);
    assert_eq!(total("windows_rehidden"), 1);
    assert_eq!(total("windows_reappeared"), 0);
    // 测试跨过零点时会有两天，每天各标一次。
    assert!(
        log.days
            .values()
            .all(|d| d.get("running").is_none_or(|n| *n == 1))
    );
    assert!(total("running") >= 1);
    assert!(log.days.keys().eq(log.versions.keys()));

    shown.close();
    for w in background {
        w.close();
    }
}
