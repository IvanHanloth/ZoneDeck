//! 端到端：被隐藏的窗口自行销毁后，窗口事件追踪应实时移除记录并更新恢复文件。

mod support;

use zonedeck_common::ipc::Command;
use zonedeck_domain::recovery;

use support::{Agent, TestWindow, quiet_config, wait_until};

const TEST_TITLE: &str = "ZoneDeckTrackingTestWindow";

#[test]
fn destroying_a_hidden_window_clears_the_record_in_real_time() {
    let window = TestWindow::open(TEST_TITLE);

    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    quiet_config().save(&config_path).unwrap();
    let recovery_path = dir.path().join(recovery::RECOVERY_FILE_NAME);

    let agent = Agent::start(&config_path, r"\\.\pipe\zonedeck_test_window_tracking");
    agent.send(Command::AdoptWindows {
        hwnds: vec![window.id()],
    });
    assert!(agent.hidden(), "核心记录应包含工具隐藏的窗口");
    assert!(recovery_path.exists());

    // 结束窗口线程后事件钩子应让核心实时移除记录。
    window.close();
    wait_until("窗口销毁后核心未在时限内移除隐藏记录", || !agent.hidden());
    assert!(!recovery_path.exists(), "记录清空后恢复文件应同步清除");

    agent.quit();
}
