//! 端到端：寄存在其他工作区抽屉里的窗口，核心退出时一并恢复；
//! 运行中的恢复文件也记着它们，崩溃后下次启动能接管并找回。

mod support;

use std::path::Path;
use std::sync::mpsc::channel;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DestroyWindow, DispatchMessageW, GetMessageW, IsWindowVisible,
    MSG, PostThreadMessageW, SW_SHOW, ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WM_QUIT,
    WS_OVERLAPPEDWINDOW,
};
use windows::core::{PCWSTR, w};
use zonedeck_agent::{AgentOptions, run};
use zonedeck_common::ipc::{Command, PipeClient, Response};
use zonedeck_common::{Config, Deck, WindowRule};
use zonedeck_domain::recovery;

use support::quiet_config;

const QUIT_TITLE: &str = "ZoneDeckDrawerQuitWindow";
const CRASH_TITLE: &str = "ZoneDeckDrawerCrashWindow";

/// 在带消息循环的独立线程上创建一个可见的测试窗口，收到 WM_QUIT 后销毁。
fn spawn_window(title: &'static str) -> (HWND, u32, JoinHandle<()>) {
    let (tx, rx) = channel::<(isize, u32)>();
    let handle = std::thread::spawn(move || unsafe {
        let wide: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("Static"),
            PCWSTR(wide.as_ptr()),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            240,
            120,
            None,
            None,
            None,
            None,
        )
        .expect("创建测试窗口失败");
        let _ = ShowWindow(hwnd, SW_SHOW);
        tx.send((hwnd.0 as isize, GetCurrentThreadId())).unwrap();

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = DestroyWindow(hwnd);
    });
    let (hwnd, tid) = rx.recv().expect("窗口线程未上报句柄");
    (HWND(hwnd as *mut std::ffi::c_void), tid, handle)
}

fn close_window(tid: u32, thread: JoinHandle<()>) {
    unsafe {
        let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
    }
    thread.join().unwrap();
}

fn is_visible(hwnd: HWND) -> bool {
    unsafe { IsWindowVisible(hwnd).as_bool() }
}

/// 轮询到条件成立；超时即失败。
fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// 两个工作区：a 绑定测试窗口，b 没有规则，a 启用。
fn deck_config(title: &str) -> Config {
    let mut config = quiet_config();
    config.decks = vec![
        Deck {
            id: "a".to_string(),
            window_rules: vec![WindowRule::from_regex(format!("^{title}$"))],
            ..Deck::default()
        },
        Deck {
            id: "b".to_string(),
            order: 1,
            ..Deck::default()
        },
    ];
    config.active_deck = "a".to_string();
    config
}

/// 本进程里跑着的一个核心。
struct Agent {
    thread: JoinHandle<()>,
    client: PipeClient,
}

impl Agent {
    fn start(config_path: &Path, pipe: &str) -> Self {
        let options = AgentOptions {
            pipe_name: pipe.to_string(),
            enable_tray: false,
            auto_quit_ms: Some(30_000),
            ..AgentOptions::standard(config_path.to_path_buf())
        };
        let thread = std::thread::spawn(move || run(options));
        let client = PipeClient::new(pipe);
        assert!(
            matches!(
                client.send(&Command::GetState).unwrap(),
                Response::State { .. }
            ),
            "核心应已就绪"
        );
        Self { thread, client }
    }

    fn send(&self, command: Command) {
        assert_eq!(
            self.client.send(&command).unwrap(),
            Response::Ok,
            "{command:?}"
        );
    }

    fn hidden(&self) -> bool {
        matches!(
            self.client.send(&Command::GetState).unwrap(),
            Response::State { hidden: true }
        )
    }

    fn quit(self) {
        self.send(Command::Quit);
        let deadline = Instant::now() + Duration::from_secs(10);
        while !self.thread.is_finished() {
            assert!(Instant::now() < deadline, "代理线程未在退出命令后结束");
            std::thread::sleep(Duration::from_millis(50));
        }
        self.thread.join().unwrap();
    }
}

#[test]
fn quitting_restores_windows_parked_in_another_deck() {
    let (window, window_tid, window_thread) = spawn_window(QUIT_TITLE);
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    deck_config(QUIT_TITLE).save(&config_path).unwrap();

    let agent = Agent::start(&config_path, r"\\.\pipe\zonedeck_test_drawer_quit");
    agent.send(Command::SwitchDeck {
        id: "b".to_string(),
    });
    wait_until(
        "切到 b 后，a 绑定的窗口应收进 a 的抽屉",
        || !is_visible(window),
    );
    assert!(!agent.hidden(), "启用中的 b 自己没有藏着东西");

    agent.quit();
    assert!(
        is_visible(window),
        "核心退出时，其他工作区抽屉里的窗口也应恢复"
    );
    close_window(window_tid, window_thread);
}

#[test]
fn the_recovery_file_keeps_parked_windows_for_a_restart_after_a_crash() {
    let (window, window_tid, window_thread) = spawn_window(CRASH_TITLE);
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    deck_config(CRASH_TITLE).save(&config_path).unwrap();
    let recovery_path = dir.path().join(recovery::RECOVERY_FILE_NAME);

    let agent = Agent::start(&config_path, r"\\.\pipe\zonedeck_test_drawer_crash");
    agent.send(Command::SwitchDeck {
        id: "b".to_string(),
    });
    wait_until(
        "切到 b 后，a 绑定的窗口应收进 a 的抽屉",
        || !is_visible(window),
    );
    let snapshot = recovery::load(&recovery_path).expect("抽屉里藏着窗口时恢复文件应在");
    assert!(
        snapshot
            .hidden
            .iter()
            .any(|t| t.hwnd == window.0 as isize as i64),
        "恢复文件应记着抽屉里的窗口"
    );

    // 模拟崩溃：把此刻落在盘上的配置与恢复文件交给另一个核心启动。
    let crashed = tempfile::tempdir().unwrap();
    let crashed_config = crashed.path().join("config.json");
    std::fs::copy(&config_path, &crashed_config).unwrap();
    std::fs::copy(
        &recovery_path,
        crashed.path().join(recovery::RECOVERY_FILE_NAME),
    )
    .unwrap();
    let restarted = Agent::start(&crashed_config, r"\\.\pipe\zonedeck_test_drawer_restart");
    assert!(restarted.hidden(), "重启后的核心应接管抽屉里的窗口");
    restarted.send(Command::Show);
    wait_until("接管之后显示，应把窗口找回来", || {
        is_visible(window)
    });

    restarted.quit();
    agent.quit();
    close_window(window_tid, window_thread);
}
