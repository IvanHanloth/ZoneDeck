//! 端到端：核心启动时发现崩溃残留的 recovery.json，应恢复窗口并清除文件。

mod support;

use zonedeck_domain::hide::Target;
use zonedeck_domain::recovery::{self, Snapshot};

use support::{Agent, TestWindow, quiet_config};

const KEPT_TITLE: &str = "ZoneDeckRecoveryKeptWindow";
const STALE_TITLE: &str = "ZoneDeckRecoveryStaleWindow";

/// 上一轮异常退出时窗口还藏着：核心接手后应继续藏，不把它弹出来。
#[test]
fn agent_keeps_windows_that_a_crash_left_hidden() {
    let window = TestWindow::open_hidden(KEPT_TITLE);
    assert!(!window.is_visible(), "测试前提：窗口已隐藏");

    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    quiet_config().save(&config_path).unwrap();

    let recovery_path = dir.path().join(recovery::RECOVERY_FILE_NAME);
    // 测试窗口属于本进程，pid 须如实填写以通过恢复侧的身份校验。
    recovery::save(
        &recovery_path,
        &Snapshot {
            hidden: vec![Target::bare(window.id(), std::process::id())],
            frozen: vec![],
            muted: vec![],
            enhanced: false,
            ..Default::default()
        },
        zonedeck_platform::clock::boot_time_ms(),
    )
    .unwrap();

    let agent = Agent::start(&config_path, r"\\.\pipe\zonedeck_test_agent_recovery");
    assert!(agent.hidden(), "接管之后核心应处于隐藏状态");
    assert!(
        !window.is_visible(),
        "崩溃前藏着的窗口应继续藏着，核心接手不得把它弹出来"
    );
    assert!(
        recovery_path.exists(),
        "接管后的记录须重新落盘，以防再次异常退出"
    );

    agent.quit();
    assert!(window.is_visible(), "核心正常退出时应把接管的窗口还回来");
    window.close();
}

/// 跨重启的快照里 HWND 与 PID 都已失效，核心不得执行恢复动作，只清除文件。
#[test]
fn agent_discards_snapshot_from_a_previous_boot() {
    let window = TestWindow::open_hidden(STALE_TITLE);
    assert!(!window.is_visible(), "测试前提：窗口已隐藏");

    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    quiet_config().save(&config_path).unwrap();

    // 手工构造「上一次开机」留下的快照。
    let recovery_path = dir.path().join(recovery::RECOVERY_FILE_NAME);
    let stale = Snapshot {
        schema: recovery::SCHEMA_CURRENT,
        boot_time_ms: zonedeck_platform::clock::boot_time_ms() - 86_400_000,
        hidden: vec![Target::bare(window.id(), std::process::id())],
        frozen: vec![],
        muted: vec![],
        efficiency: vec![],
        enhanced: false,
    };
    std::fs::write(&recovery_path, serde_json::to_string(&stale).unwrap()).unwrap();

    let agent = Agent::start(&config_path, r"\\.\pipe\zonedeck_test_agent_recovery_stale");
    assert!(!agent.hidden(), "过期快照不该被接管");
    assert!(
        !window.is_visible(),
        "跨重启快照中的句柄不可信，不得执行恢复动作"
    );
    assert!(!recovery_path.exists(), "过期快照应被清除，不再反复触发");

    agent.quit();
    window.close();
}
