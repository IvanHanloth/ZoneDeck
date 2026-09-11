//! 端到端：配置里两条热键组合相同时，核心启动后在日志里指明与哪一条 ZoneDeck 热键重复，
//! 不归入「被其他程序占用」（WP-7 验收 #4）。通知与这条日志同源，测试里的通知线程是静默的。

mod support;

use std::path::Path;
use std::time::{Duration, Instant};

use zonedeck_agent::{AgentOptions, run};
use zonedeck_common::ipc::{Command, PipeClient, Response};
use zonedeck_platform::logging;

use support::quiet_config;

/// 冷僻组合：测试期间注册着也碰不到用户的按键。
const COMBO: &str = "Ctrl+Alt+Shift+F22";

/// 日志目录里的全部内容。
fn log_text(dir: &Path) -> String {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| std::fs::read_to_string(entry.path()).unwrap_or_default())
        .collect()
}

#[test]
fn a_hotkey_repeating_another_one_is_reported_as_a_duplicate() {
    let dir = tempfile::tempdir().unwrap();
    let log_dir = dir.path().join("logs");
    logging::init(log_dir.clone(), 7, logging::Level::Warn);

    let config_path = dir.path().join("config.json");
    let mut config = quiet_config();
    config.hotkey.hide_hotkey = COMBO.to_string();
    config.decks[0].name = "摸鱼".to_string();
    config.decks[0].hotkey = COMBO.to_lowercase();
    config.save(&config_path).unwrap();

    let pipe = r"\\.\pipe\zonedeck_test_hotkey_duplicates";
    let options = AgentOptions {
        pipe_name: pipe.to_string(),
        enable_tray: false,
        auto_quit_ms: Some(15_000),
        ..AgentOptions::standard(config_path)
    };
    let agent = std::thread::spawn(move || run(options));
    let client = PipeClient::new(pipe);
    assert_eq!(
        client.send(&Command::GetState).unwrap(),
        Response::State { hidden: false },
        "核心应已就绪"
    );
    assert_eq!(client.send(&Command::Quit).unwrap(), Response::Ok);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !agent.is_finished() {
        assert!(Instant::now() < deadline, "代理线程未在退出命令后结束");
        std::thread::sleep(Duration::from_millis(50));
    }
    agent.join().unwrap();

    let log = log_text(&log_dir);
    assert!(
        log.contains("工作区「摸鱼」直达热键与 ZoneDeck 的「隐藏」热键重复"),
        "日志应指明与哪一条 ZoneDeck 热键重复:\n{log}"
    );
    assert!(
        !log.contains("已被其他程序占用"),
        "与自己重复不该报成被其他程序占用:\n{log}"
    );
}
