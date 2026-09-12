//! 端到端：托盘点击按配置分发动作，且单击与双击不互相串味。
//!
//! 托盘回调是 shell 发给代理窗口的普通消息，这里直接投递同样的消息序列，
//! 从而覆盖真人点不出来的边角 —— 尤其是双击尾部那次抬起必须被吞掉。

mod support;

use std::time::Duration;

use windows::Win32::UI::WindowsAndMessaging::{WM_LBUTTONDBLCLK, WM_LBUTTONUP};
use zonedeck_agent::WM_APP_TRAY;
use zonedeck_common::WindowRule;

use support::{Agent, TestWindow, quiet_config, wait_until};

/// 测试窗口的标题，配置里的规则按它匹配。
const TEST_WINDOW_TITLE: &str = "ZoneDeckTrayClickTestWindow";
/// 「什么都没发生」的观察窗口，须长于系统双击判定时间（默认 500 毫秒）。
const SETTLE: Duration = Duration::from_millis(1500);

/// 投递一条托盘回调消息，等同 shell 在用户点击图标时做的事。
fn post_tray(agent: &Agent, mouse_msg: u32) {
    agent.post(WM_APP_TRAY, 1, mouse_msg as isize);
}

/// 等到隐藏态变为 `want`；超时即失败。
fn wait_hidden(agent: &Agent, want: bool, what: &str) {
    wait_until(what, || agent.hidden() == want);
}

/// 写入托盘点击配置并让核心重载。
fn set_clicks(agent: &Agent, left: &str, double: &str) {
    agent.reload_with(|config| {
        config.setting.tray_clicks.left = left.to_string();
        config.setting.tray_clicks.double = double.to_string();
    });
}

#[test]
fn tray_clicks_run_the_configured_actions() {
    let window = TestWindow::open(TEST_WINDOW_TITLE);

    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    // 隐藏只针对启用工作区这条规则命中的测试窗口，别碰跑测试的人的桌面。
    let mut config = quiet_config();
    config.decks[0].window_rules = vec![WindowRule::from_regex(format!("^{TEST_WINDOW_TITLE}$"))];
    config.save(&config_path).unwrap();

    let agent = Agent::start(&config_path, r"\\.\pipe\zonedeck_test_tray_clicks");
    assert!(!agent.hidden(), "核心应已就绪且初始未隐藏");

    // 1) 双击不做事时，单击立即执行左键动作，一次隐藏一次恢复。
    set_clicks(&agent, "toggle", "none");
    post_tray(&agent, WM_LBUTTONUP);
    wait_hidden(&agent, true, "单击托盘未触发隐藏");
    post_tray(&agent, WM_LBUTTONUP);
    wait_hidden(&agent, false, "再次单击托盘未触发恢复");

    // 2) 左键置空时，单击什么都不做。
    set_clicks(&agent, "none", "none");
    post_tray(&agent, WM_LBUTTONUP);
    std::thread::sleep(SETTLE);
    assert!(!agent.hidden(), "左键置空时单击不该动窗口");

    // 3) 完整的双击序列「抬起 → 双击 → 抬起」只该执行一次动作：
    //    尾部那次抬起若没被吞掉，会在双击判定过后再翻转一次。
    set_clicks(&agent, "toggle", "toggle");
    post_tray(&agent, WM_LBUTTONUP);
    post_tray(&agent, WM_LBUTTONDBLCLK);
    post_tray(&agent, WM_LBUTTONUP);
    wait_hidden(&agent, true, "双击托盘未触发双击动作");
    // 等过双击判定窗口，确认没有第二次翻转。
    std::thread::sleep(SETTLE);
    assert!(agent.hidden(), "双击尾部的抬起未被吞掉，动作被执行了两次");

    // 收尾：结束窗口线程，核心会实时移除记录。
    window.close();

    agent.quit();
}
