//! 端到端：托盘图标在隐藏、切换工作区与重载配置之后都与状态对齐（WP-2 验收 #4）；
//! 托盘菜单切换自动隐藏只写启用工作区的这一项覆盖（WP-2 验收 #5）。

mod support;

use std::path::Path;
use std::sync::mpsc::channel;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Shell::{NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect};
use windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DestroyWindow, DispatchMessageW, EnumThreadWindows,
    GetClassNameW, GetMessageW, IsWindowVisible, MSG, PostMessageW, PostThreadMessageW, SW_SHOW,
    ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WM_COMMAND, WM_QUIT, WS_OVERLAPPEDWINDOW,
};
use windows::core::{PCWSTR, w};
use zonedeck_agent::{AgentOptions, MENU_AUTO_HIDE, run};
use zonedeck_common::config::MAX_AUTO_HIDE_TIME;
use zonedeck_common::ipc::{Command, PipeClient, Response};
use zonedeck_common::{Config, Deck, DeckOverrides, WindowRule};

use support::quiet_config;

/// 代理窗口的类名，见 `create_agent_window`。
const AGENT_CLASS: &str = "ZoneDeckAgentWindow";
/// 核心托盘图标的 uID，见平台层 `ui/tray.rs` 的 `TRAY_ID`。
const TRAY_ID: u32 = 1;
const BOUND_TITLE: &str = "ZoneDeckTraySyncBoundWindow";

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

unsafe extern "system" fn collect_agent_window(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
    unsafe {
        let mut buf = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut buf);
        if len > 0 && String::from_utf16_lossy(&buf[..len as usize]) == AGENT_CLASS {
            *(lparam.0 as *mut isize) = hwnd.0 as isize;
            return false.into();
        }
    }
    true.into()
}

/// 找出指定线程上的代理窗口。按线程定位，避免误伤本机正在运行的真实核心。
fn agent_window(tid: u32) -> HWND {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let mut found: isize = 0;
        unsafe {
            let _ = EnumThreadWindows(
                tid,
                Some(collect_agent_window),
                LPARAM(&mut found as *mut isize as isize),
            );
        }
        if found != 0 {
            return HWND(found as *mut std::ffi::c_void);
        }
        assert!(Instant::now() < deadline, "未能在代理线程上找到代理窗口");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// 核心的托盘图标此刻是否挂在任务栏上。
fn tray_present(agent: HWND) -> bool {
    let id = NOTIFYICONIDENTIFIER {
        cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: agent,
        uID: TRAY_ID,
        ..Default::default()
    };
    unsafe { Shell_NotifyIconGetRect(&id).is_ok() }
}

/// 轮询到条件成立；超时即失败。
fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// 本进程里跑着的一个核心。
struct Agent {
    thread: JoinHandle<()>,
    hwnd: HWND,
    client: PipeClient,
}

impl Agent {
    fn start(config_path: &Path, pipe: &str, enable_tray: bool) -> Self {
        let options = AgentOptions {
            pipe_name: pipe.to_string(),
            enable_tray,
            auto_quit_ms: Some(60_000),
            ..AgentOptions::standard(config_path.to_path_buf())
        };
        let (tid_tx, tid_rx) = channel::<u32>();
        let thread = std::thread::spawn(move || {
            tid_tx.send(unsafe { GetCurrentThreadId() }).unwrap();
            run(options);
        });
        let hwnd = agent_window(tid_rx.recv().unwrap());
        let client = PipeClient::new(pipe);
        assert_eq!(
            client.send(&Command::GetState).unwrap(),
            Response::State { hidden: false },
            "核心应已就绪"
        );
        Self {
            thread,
            hwnd,
            client,
        }
    }

    fn send(&self, command: Command) {
        assert_eq!(
            self.client.send(&command).unwrap(),
            Response::Ok,
            "{command:?}"
        );
    }

    /// 改写配置文件并让核心重载。
    fn reload_with(&self, path: &Path, edit: impl FnOnce(&mut Config)) {
        let mut config = Config::load(path).unwrap();
        edit(&mut config);
        config.save(path).unwrap();
        self.send(Command::ReloadConfig);
    }

    /// 核心回报的自动隐藏开关与配置版本。
    fn auto_hide_status(&self) -> (bool, u64) {
        match self.client.send(&Command::GetStatus).unwrap() {
            Response::Status {
                auto_hide_enabled,
                config_rev,
                ..
            } => (auto_hide_enabled, config_rev),
            other => panic!("GetStatus 应回 Status: {other:?}"),
        }
    }

    /// 等同在托盘菜单里点「自动隐藏」。
    fn click_auto_hide(&self) {
        unsafe {
            PostMessageW(
                Some(self.hwnd),
                WM_COMMAND,
                WPARAM(MENU_AUTO_HIDE),
                LPARAM(0),
            )
            .expect("投递菜单命令失败");
        }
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

/// 启用工作区此刻在文件里的覆盖项。
fn active_overrides(path: &Path) -> DeckOverrides {
    let Config {
        decks, active_deck, ..
    } = Config::load(path).unwrap();
    decks
        .into_iter()
        .find(|d| d.id == active_deck)
        .expect("启用工作区须存在")
        .overrides
}

#[test]
fn the_tray_icon_follows_hiding_across_deck_switches_and_reloads() {
    let (bound, bound_tid, bound_thread) = spawn_window(BOUND_TITLE);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let mut config = quiet_config();
    config.setting.hide_icon_after_hide = true;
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
    config.save(&path).unwrap();

    let agent = Agent::start(&path, r"\\.\pipe\zonedeck_test_tray_sync", true);
    wait_until("托盘图标应已挂上", || tray_present(agent.hwnd));

    for round in 1..=10 {
        agent.send(Command::Hide);
        wait_until(
            &format!("第 {round} 轮：隐藏后图标应撤下"),
            || !is_visible(bound) && !tray_present(agent.hwnd),
        );
        agent.send(Command::SwitchDeck {
            id: "b".to_string(),
        });
        wait_until(
            &format!("第 {round} 轮：切到没有隐藏的 b 后图标应出现"),
            || tray_present(agent.hwnd),
        );
        agent.send(Command::SwitchDeck {
            id: "a".to_string(),
        });
        wait_until(
            &format!("第 {round} 轮：切回 a 并恢复窗口后图标应在"),
            || is_visible(bound) && tray_present(agent.hwnd),
        );
    }

    agent.send(Command::Hide);
    wait_until("隐藏后图标应撤下", || !tray_present(agent.hwnd));
    agent.reload_with(&path, |c| c.setting.hide_icon_after_hide = false);
    wait_until(
        "隐藏状态下关掉「同时隐藏托盘图标」并重载，图标应出现",
        || tray_present(agent.hwnd),
    );

    agent.reload_with(&path, |c| c.setting.tray_enabled = false);
    wait_until("关闭托盘并重载后图标应撤下", || {
        !tray_present(agent.hwnd)
    });
    agent.send(Command::Show);
    agent.send(Command::SwitchDeck {
        id: "b".to_string(),
    });
    agent.send(Command::SwitchDeck {
        id: "a".to_string(),
    });
    assert!(
        !tray_present(agent.hwnd),
        "托盘关闭时显示、切换都不该把图标挂回来"
    );

    agent.quit();
    close_window(bound_tid, bound_thread);
}

#[test]
fn toggling_auto_hide_from_the_tray_writes_only_that_override() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let mut config = quiet_config();
    config.global_scope.auto_hide_time = MAX_AUTO_HIDE_TIME;
    config.decks[0].overrides.hide_current = Some(false);
    config.save(&path).unwrap();

    let agent = Agent::start(&path, r"\\.\pipe\zonedeck_test_tray_auto_hide", false);
    let (_, rev) = agent.auto_hide_status();

    agent.click_auto_hide();
    wait_until("托盘切换后核心应启用自动隐藏", || {
        agent.auto_hide_status().0
    });
    assert_eq!(
        agent.auto_hide_status().1,
        rev + 1,
        "托盘切换后核心写盘一次"
    );
    assert_eq!(
        active_overrides(&path),
        DeckOverrides {
            hide_current: Some(false),
            auto_hide_enabled: Some(true),
            ..DeckOverrides::default()
        },
        "只多出自动隐藏这一项"
    );

    agent.click_auto_hide();
    wait_until("再切一次核心应暂停自动隐藏", || {
        !agent.auto_hide_status().0
    });
    assert_eq!(agent.auto_hide_status().1, rev + 2);
    assert_eq!(
        active_overrides(&path),
        DeckOverrides {
            hide_current: Some(false),
            ..DeckOverrides::default()
        },
        "切回与全局相同的值后不留自动隐藏的覆盖"
    );

    agent.quit();
}
