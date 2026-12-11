//! 端到端：寄存在其他工作区抽屉里的窗口，核心退出时一并恢复、恢复文件随之清空；
//! 核心被强行结束时它们留在恢复文件里，下一个核心接管后能找回。

mod support;

use std::path::{Path, PathBuf};
use std::process::{Child, Command as OsCommand, Stdio};
use std::time::{Duration, Instant};

use zonedeck_agent::{AgentOptions, run};
use zonedeck_common::ipc::{Command, PipeClient, Response};
use zonedeck_common::{Config, Deck, WindowRule};
use zonedeck_domain::recovery;

use support::{Agent, TestWindow, quiet_config, wait_until};

const QUIT_TITLE: &str = "ZoneDeckDrawerQuitWindow";
const CRASH_TITLE: &str = "ZoneDeckDrawerCrashWindow";

/// 子进程核心的配置路径与管道名。
const CHILD_CONFIG: &str = "ZONEDECK_TEST_CHILD_CONFIG";
const CHILD_PIPE: &str = "ZONEDECK_TEST_CHILD_PIPE";
/// 崩溃用例的名字：子进程照它重入本测试程序。
const CRASH_TEST: &str = "a_killed_core_leaves_its_parked_windows_to_the_next_one";
/// 子进程核心就绪的等待上限。
const CHILD_READY_TIMEOUT: Duration = Duration::from_secs(20);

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

/// 另一个进程里跑着的核心，可以强行结束，模拟核心崩溃。
struct ChildCore {
    process: Child,
    client: PipeClient,
}

impl ChildCore {
    /// 重入本测试程序，让子进程跑一个核心，等它应答后返回。
    fn spawn(config_path: &Path, pipe: &str) -> Self {
        let exe = std::env::current_exe().expect("取不到测试程序路径");
        let process = OsCommand::new(exe)
            .args(["--exact", CRASH_TEST])
            .env(CHILD_CONFIG, config_path)
            .env(CHILD_PIPE, pipe)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("启动子进程核心失败");
        let client = PipeClient::new(pipe);
        let deadline = Instant::now() + CHILD_READY_TIMEOUT;
        while !matches!(client.send(&Command::GetState), Ok(Response::State { .. })) {
            assert!(Instant::now() < deadline, "子进程里的核心未在时限内就绪");
            std::thread::sleep(Duration::from_millis(100));
        }
        Self { process, client }
    }

    fn send(&self, command: Command) {
        assert_eq!(
            self.client.send(&command).unwrap(),
            Response::Ok,
            "{command:?}"
        );
    }

    /// 强行结束：不走退出流程，窗口保持隐藏，恢复文件原样留着。
    fn kill(&mut self) {
        let _ = self.process.kill();
        self.process.wait().expect("等待子进程核心退出失败");
    }
}

impl Drop for ChildCore {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

/// 本进程若是 [`ChildCore`] 起的子进程，就在这里跑核心，直到被强行结束。
fn serve_as_child_core() -> bool {
    let (Ok(config), Ok(pipe)) = (std::env::var(CHILD_CONFIG), std::env::var(CHILD_PIPE)) else {
        return false;
    };
    let options = AgentOptions {
        pipe_name: pipe,
        enable_tray: false,
        auto_quit_ms: Some(60_000),
        ..AgentOptions::standard(PathBuf::from(config))
    };
    run(options);
    true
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

#[test]
fn a_killed_core_leaves_its_parked_windows_to_the_next_one() {
    // 子进程跑的也是本用例，它只充当那个被强行结束的核心。
    if serve_as_child_core() {
        return;
    }

    let window = TestWindow::open(CRASH_TITLE);
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    deck_config(CRASH_TITLE).save(&config_path).unwrap();
    let recovery_path = dir.path().join(recovery::RECOVERY_FILE_NAME);

    let mut crashed = ChildCore::spawn(&config_path, r"\\.\pipe\zonedeck_test_drawer_crash");
    crashed.send(Command::SwitchDeck {
        id: "b".to_string(),
    });
    wait_until(
        "切到 b 后，a 绑定的窗口应收进 a 的抽屉",
        || !window.is_visible(),
    );
    let snapshot = recovery::load(&recovery_path).expect("抽屉里藏着窗口时恢复文件应在");
    assert!(
        snapshot.hidden.iter().any(|t| t.hwnd == window.id()),
        "恢复文件应记着抽屉里的窗口"
    );

    crashed.kill();
    assert!(!window.is_visible(), "核心被强行结束，窗口应还藏着");
    assert!(recovery_path.exists(), "崩溃后恢复文件应留给下一个核心");

    // 前一个核心已经没了，这一个从同一份配置与恢复文件接手。
    let restarted = Agent::start(&config_path, r"\\.\pipe\zonedeck_test_drawer_restart");
    assert!(restarted.hidden(), "接管后的核心应认下抽屉里的窗口");
    restarted.send(Command::Show);
    wait_until("接管之后显示，应把窗口找回来", || {
        window.is_visible()
    });

    restarted.quit();
    window.close();
}
