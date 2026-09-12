//! 端到端：窗口恢复工具经 IPC 隐藏 / 释放窗口，核心记录与恢复文件同步更新。

mod support;

use zonedeck_common::ipc::Command;
use zonedeck_domain::recovery;

use support::{Agent, TestWindow, quiet_config};

const TEST_TITLE: &str = "ZoneDeckToolAlignmentTestWindow";

#[test]
fn adopt_and_release_keep_core_records_and_recovery_file_in_sync() {
    let window = TestWindow::open(TEST_TITLE);
    assert!(window.is_visible(), "测试前提：窗口可见");

    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    quiet_config().save(&config_path).unwrap();
    let recovery_path = dir.path().join(recovery::RECOVERY_FILE_NAME);

    let agent = Agent::start(&config_path, r"\\.\pipe\zonedeck_test_tool_alignment");

    // 恢复工具隐藏：窗口不可见、核心记录为隐藏态、恢复文件已写出。
    agent.send(Command::AdoptWindows {
        hwnds: vec![window.id()],
    });
    assert!(!window.is_visible(), "经核心隐藏后窗口应不可见");
    assert!(agent.hidden(), "核心记录应包含工具隐藏的窗口");
    assert!(recovery_path.exists(), "工具隐藏的窗口应受崩溃恢复保护");

    // 恢复工具释放：窗口找回、记录清空、恢复文件删除。
    agent.send(Command::ReleaseWindows {
        hwnds: vec![window.id()],
    });
    assert!(window.is_visible(), "释放后窗口应恢复可见");
    assert!(!agent.hidden(), "释放后核心不再藏着东西");
    assert!(!recovery_path.exists(), "记录清空后恢复文件应删除");

    agent.quit();
    window.close();
}
