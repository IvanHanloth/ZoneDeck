//! 端到端：手势全关时「不安装鼠标钩子」的日志在恢复监控后再记一次。

mod support;

use std::path::Path;

use zonedeck_common::ipc::Command;
use zonedeck_platform::logging;

use support::{Agent, quiet_config};

/// 不安装鼠标钩子的那条日志。
const SKIP_LOG: &str = "不安装鼠标钩子";

/// 日志目录里这条日志出现的次数。
fn skip_logs(dir: &Path) -> usize {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| {
            std::fs::read_to_string(entry.path())
                .unwrap_or_default()
                .matches(SKIP_LOG)
                .count()
        })
        .sum()
}

#[test]
fn the_skipped_mouse_hook_is_logged_again_after_monitoring_resumes() {
    let dir = tempfile::tempdir().unwrap();
    let log_dir = dir.path().join("logs");
    logging::init(log_dir.clone(), 7, logging::Level::Debug);
    let config_path = dir.path().join("config.json");
    quiet_config().save(&config_path).unwrap();

    let agent = Agent::start(&config_path, r"\\.\pipe\zonedeck_test_mouse_hook_log");
    assert_eq!(skip_logs(&log_dir), 1, "启动时手势全关，记一次");
    agent.send(Command::SetHotkeys { enabled: false });
    assert_eq!(skip_logs(&log_dir), 1, "监控停用的那一轮不记");
    agent.send(Command::SetHotkeys { enabled: true });
    assert_eq!(skip_logs(&log_dir), 2, "恢复监控算一次状态变化");
    agent.quit();
}
