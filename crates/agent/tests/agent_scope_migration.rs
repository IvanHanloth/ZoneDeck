//! 端到端：旧 schema 的配置在核心启动时写回迁移结果，迁移说明只记一次。
//!
//! 迁移通知与这条日志由同一个迁移说明触发；测试里的通知线程是静默的，这里以日志为准。

mod support;

use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use zonedeck_agent::{AgentOptions, StartupConfig, run};
use zonedeck_common::ipc::{Command, PipeClient, Response};
use zonedeck_common::{APP_CONFIG_VERSION, Deck};
use zonedeck_platform::logging;

use support::quiet_config;

/// 移出工作区级的 10 个字段（「隐藏时」两项后来回到了工作区级）。
const MOVED: [&str; 10] = [
    "hide_hotkey",
    "hide_hook",
    "hide_intercept",
    "hide_only_hotkey",
    "hide_only_hook",
    "hide_only_intercept",
    "show_only_hotkey",
    "show_only_hook",
    "show_only_intercept",
    "show_float_window",
];
/// 冷僻组合：测试期间注册着也碰不到用户的按键。
const ACTIVE_HOTKEY: &str = "Ctrl+Alt+Shift+F22";
const OTHER_HOTKEY: &str = "Ctrl+Alt+Shift+F23";
const GLOBAL_HOTKEY: &str = "Ctrl+Alt+Shift+F24";
/// 启动时记下迁移说明的那条日志，见 `log_load_note`。
const MIGRATION_LOG: &str = "[WARN] 启动配置:";

/// v3.3.0.0 的写法：A 启用并覆盖隐藏热键，B 覆盖成另一个并把鼠标按键全关，C 跟随全局。
/// 鼠标按键是工作区级，B 的覆盖原样保留。
/// 界面语言设为英文，迁移明细须跟着走。
fn legacy_config() -> Value {
    let mut config = quiet_config();
    config.setting.language = "en".to_string();
    config.decks = ["A", "B", "C"]
        .into_iter()
        .map(|name| Deck {
            id: name.to_lowercase(),
            name: name.to_string(),
            ..Deck::default()
        })
        .collect();
    config.active_deck = "a".to_string();

    let mut value = serde_json::to_value(&config).unwrap();
    value["version"] = json!("v3.3.0.0");
    value["hotkey"]["hide_hotkey"] = json!(ACTIVE_HOTKEY);
    value["global_scope"]["hide_hotkey"] = json!(GLOBAL_HOTKEY);
    value["decks"][0]["overrides"]["hide_hotkey"] = json!(ACTIVE_HOTKEY);
    value["decks"][1]["overrides"]["hide_hotkey"] = json!(OTHER_HOTKEY);
    value["decks"][1]["overrides"]["mouse"] = json!({"middle": {"enabled": false}});
    value
}

/// 在本进程里跑一轮核心：等它应答后发退出命令，等它收尾。
fn start_and_quit(config_path: &Path, pipe: &str) {
    let options = AgentOptions {
        pipe_name: pipe.to_string(),
        enable_tray: false,
        auto_quit_ms: Some(15_000),
        persist_migration: true,
        ..AgentOptions::standard(config_path.to_path_buf())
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
}

/// 日志目录里所有日志的内容。
fn logs(dir: &Path) -> String {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| std::fs::read_to_string(entry.path()).unwrap_or_default())
        .collect()
}

/// 日志目录里迁移说明出现的次数。
fn migration_logs(dir: &Path) -> usize {
    logs(dir).matches(MIGRATION_LOG).count()
}

#[test]
fn a_migrated_config_is_saved_and_the_note_is_logged_once() {
    let dir = tempfile::tempdir().unwrap();
    let log_dir = dir.path().join("logs");
    logging::init(log_dir.clone(), 7, logging::Level::Warn);
    let config_path = dir.path().join("config.json");
    std::fs::write(&config_path, legacy_config().to_string()).unwrap();

    start_and_quit(
        &config_path,
        r"\\.\pipe\zonedeck_test_scope_migration_first",
    );

    let saved: Value =
        serde_json::from_str(&std::fs::read_to_string(&config_path).unwrap()).unwrap();
    assert_eq!(saved["version"], APP_CONFIG_VERSION, "迁移结果应写回");
    assert_eq!(
        saved["hotkey"]["hide_hotkey"], ACTIVE_HOTKEY,
        "全局值取迁移前启用工作区的生效值"
    );
    let decks = saved["decks"].as_array().unwrap();
    for scope in
        std::iter::once(&saved["global_scope"]).chain(decks.iter().map(|d| &d["overrides"]))
    {
        for key in MOVED {
            assert!(
                scope.get(key).is_none(),
                "{key} 已移出工作区级，不该再写出: {scope}"
            );
        }
    }
    assert_eq!(
        decks[1]["overrides"]["mouse"]["middle"]["enabled"], false,
        "工作区自己的鼠标按键覆盖原样保留"
    );
    assert!(
        decks[0]["overrides"].get("mouse").is_none()
            && decks[2]["overrides"].get("mouse").is_none(),
        "其他工作区跟随全局"
    );
    assert_eq!(migration_logs(&log_dir), 1, "首次启动记一条迁移说明");
    let text = logs(&log_dir);
    assert!(
        text.contains("These workspace values were unified")
            && !text.contains("Hide with mouse buttons"),
        "迁移明细须按配置里的语言写: {text}"
    );
    assert!(
        StartupConfig::load(&config_path).note.is_none(),
        "写回之后再读不再有迁移说明"
    );

    start_and_quit(
        &config_path,
        r"\\.\pipe\zonedeck_test_scope_migration_second",
    );
    assert_eq!(migration_logs(&log_dir), 1, "再次启动不再提示");
}
