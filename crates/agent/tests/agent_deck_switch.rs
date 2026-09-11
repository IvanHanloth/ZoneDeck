//! 端到端：切换工作区只收起规则命中的窗口，前台那个未绑定的窗口保持可见（WP-2 验收 #2、#3）。
//!
//! 两条切换路径都走一遍：`SwitchDeck`（直达热键、托盘菜单同路）与配置界面改启用工作区后的
//! `ReloadConfig`。只有前台是测试自己的窗口时才打开「捎带前台窗口」，否则跳过前台断言；
//! 此刻有窗口的其他进程一律列入白名单兜底，测试出了岔子也碰不到用户的窗口。

mod support;

use std::path::Path;
use std::sync::mpsc::channel;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DestroyWindow, DispatchMessageW, GetForegroundWindow,
    GetMessageW, IsWindowVisible, MSG, PostThreadMessageW, SW_SHOW, SetForegroundWindow,
    ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WM_QUIT, WS_OVERLAPPEDWINDOW,
};
use windows::core::{PCWSTR, w};
use zonedeck_agent::{AgentOptions, run};
use zonedeck_common::ipc::{Command, PipeClient, Response};
use zonedeck_common::{Config, Deck, WhitelistRule, WindowRule};
use zonedeck_domain::ports::WindowManager;
use zonedeck_platform::window::WindowsWindowManager;

use support::quiet_config;

const BOUND_TITLE: &str = "ZoneDeckDeckSwitchBoundWindow";
const FRONT_TITLE: &str = "ZoneDeckDeckSwitchFrontWindow";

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

/// 请求把测试窗口推到前台；本进程不在前台时系统通常不允许，返回是否如愿。
fn take_foreground(hwnd: HWND) -> bool {
    unsafe {
        let _ = SetForegroundWindow(hwnd);
    }
    let deadline = Instant::now() + Duration::from_millis(500);
    while unsafe { GetForegroundWindow() } != hwnd {
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

/// 轮询到条件成立；超时即失败。
fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// 核心回报的启用工作区与配置版本。
fn status(client: &PipeClient) -> (String, u64) {
    match client.send(&Command::GetStatus).unwrap() {
        Response::Status {
            active_deck,
            config_rev,
            ..
        } => (active_deck, config_rev),
        other => panic!("GetStatus 应回 Status: {other:?}"),
    }
}

fn send_ok(client: &PipeClient, command: Command) {
    assert_eq!(client.send(&command).unwrap(), Response::Ok, "{command:?}");
}

/// 此刻有窗口的其他进程一律列入白名单（忽略隐藏、冻结、静音）。
fn shield_other_processes(config: &mut Config) {
    let own = std::process::id();
    let mut names: Vec<String> = WindowsWindowManager
        .enumerate()
        .into_iter()
        .filter(|w| w.pid != own && !w.process.is_empty())
        .map(|w| w.process)
        .collect();
    names.sort_unstable();
    names.dedup();
    config
        .whitelist
        .get_or_insert_with(Vec::new)
        .extend(names.into_iter().map(|process| WhitelistRule {
            process,
            path: String::new(),
            regex: None,
            by_name: true,
            ignore_hide: true,
            ignore_freeze: true,
            ignore_mute: true,
        }));
}

/// 两个工作区：a 绑定测试窗口，b 没有规则；`hide_current` 只在测试拿到前台时打开。
fn deck_config(hide_current: bool) -> Config {
    let mut config = quiet_config();
    config.global_scope.hide_current = hide_current;
    config.decks = vec![
        Deck {
            id: "a".to_string(),
            window_rules: vec![WindowRule::from_regex(format!("^{BOUND_TITLE}$"))],
            ..Deck::default()
        },
        Deck {
            id: "b".to_string(),
            order: 1,
            ..Deck::default()
        },
    ];
    config.active_deck = "a".to_string();
    shield_other_processes(&mut config);
    config
}

/// 像配置界面那样改启用工作区：整份经 `Config::from_value` 归一后写盘。
fn set_active_deck(path: &Path, id: &str) {
    let mut value = serde_json::to_value(Config::load(path).unwrap()).unwrap();
    value["active_deck"] = id.into();
    Config::from_value(value).unwrap().save(path).unwrap();
}

#[test]
fn switching_decks_hides_only_the_bound_windows() {
    let (bound, bound_tid, bound_thread) = spawn_window(BOUND_TITLE);
    let (front, front_tid, front_thread) = spawn_window(FRONT_TITLE);
    let owns_front = take_foreground(front);
    if !owns_front {
        eprintln!("前台不是测试窗口：关掉「捎带前台窗口」，前台相关断言不起作用");
    }

    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    deck_config(owns_front).save(&config_path).unwrap();

    let pipe = r"\\.\pipe\zonedeck_test_deck_switch";
    let options = AgentOptions {
        pipe_name: pipe.to_string(),
        enable_tray: false,
        auto_quit_ms: Some(30_000),
        ..AgentOptions::standard(config_path.clone())
    };
    let agent = std::thread::spawn(move || run(options));
    let client = PipeClient::new(pipe);
    let (active, rev) = status(&client);
    assert_eq!(active, "a");

    // 直达切换：核心自己换配置并写盘。
    if owns_front && !take_foreground(front) {
        eprintln!("前台被别的窗口拿走，本段的前台断言不起作用");
    }
    send_ok(
        &client,
        Command::SwitchDeck {
            id: "b".to_string(),
        },
    );
    wait_until("切到 b 后，a 绑定的窗口应被收起", || {
        !is_visible(bound)
    });
    assert!(is_visible(front), "未绑定的前台窗口不该被收起");
    assert_eq!(
        status(&client),
        ("b".to_string(), rev + 1),
        "切换后核心写盘一次"
    );
    send_ok(
        &client,
        Command::SwitchDeck {
            id: "a".to_string(),
        },
    );
    wait_until("切回 a 后，绑定的窗口应恢复", || {
        is_visible(bound)
    });
    assert_eq!(status(&client), ("a".to_string(), rev + 2));

    // 配置界面改启用工作区：核心重载时按旧规则收起上一个工作区，不算自己写盘。
    if owns_front && !take_foreground(front) {
        eprintln!("前台被别的窗口拿走，本段的前台断言不起作用");
    }
    set_active_deck(&config_path, "b");
    send_ok(&client, Command::ReloadConfig);
    wait_until("重载切到 b 后，a 绑定的窗口应被收起", || {
        !is_visible(bound)
    });
    assert!(is_visible(front), "未绑定的前台窗口不该被收起");
    assert_eq!(
        status(&client),
        ("b".to_string(), rev + 2),
        "重载不算核心自己写盘"
    );
    set_active_deck(&config_path, "a");
    send_ok(&client, Command::ReloadConfig);
    wait_until("重载切回 a 后，绑定的窗口应恢复", || {
        is_visible(bound)
    });

    // 对照：同样的前台，普通隐藏会把它一并收起，说明上面的前台准备有效。
    if owns_front && take_foreground(front) {
        send_ok(&client, Command::Hide);
        wait_until("普通隐藏应捎带前台窗口", || !is_visible(front));
        send_ok(&client, Command::Show);
        wait_until("显示后两个测试窗口都应恢复", || {
            is_visible(front) && is_visible(bound)
        });
    }

    send_ok(&client, Command::Quit);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !agent.is_finished() {
        assert!(Instant::now() < deadline, "代理线程未在退出命令后结束");
        std::thread::sleep(Duration::from_millis(50));
    }
    agent.join().unwrap();
    close_window(bound_tid, bound_thread);
    close_window(front_tid, front_thread);
}
