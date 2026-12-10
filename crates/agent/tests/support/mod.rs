//! 端到端测试共用：安静配置、测试窗口、进程内核心与轮询等待。
//!
//! 不碰跑测试的人的桌面与声音：窗口只显示不激活，配置不注册热键、不静音、不冻结。

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DestroyWindow, DispatchMessageW, EnumThreadWindows,
    GetClassNameW, GetMessageW, IsWindowVisible, MSG, PostMessageW, PostThreadMessageW,
    SW_SHOWNOACTIVATE, ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WM_QUIT, WS_OVERLAPPEDWINDOW,
};
use windows::core::{PCWSTR, w};
use zonedeck_agent::{AgentOptions, run};
use zonedeck_common::ipc::{Command, PipeClient, Response};
use zonedeck_common::{Config, DeckScope, MouseSetting};

/// 代理窗口的类名，见 `create_agent_window`。
const AGENT_CLASS: &str = "ZoneDeckAgentWindow";
/// 轮询等待的上限。
const WAIT_TIMEOUT: Duration = Duration::from_secs(5);
/// 核心收到退出命令后的收尾上限。
const QUIT_TIMEOUT: Duration = Duration::from_secs(10);
/// 测试用核心的兜底自动退出：用例中途失败也不会把核心留在后台。
const AUTO_QUIT_MS: u32 = 60_000;

/// 不注册热键、不装鼠标钩子；隐藏时不捎带前台窗口与配置窗口，不静音、不冻结、不降效率模式。
/// 工作区级字段须写进全局配置，归一之后才留得住。
pub fn quiet_config() -> Config {
    let mut config = Config::default();
    config.hotkey.hide_hotkey.clear();
    config.hotkey.close_hotkey.clear();
    config.setting.hide_current = false;
    config.setting.hide_config_after_hide = false;
    config.setting.mute_after_hide = false;
    config.setting.freeze_after_hide = false;
    config.setting.efficiency_after_hide = false;
    config.setting.mouse = MouseSetting::all_off();
    config.global_scope = DeckScope::capture(&config.setting);
    config
}

/// 轮询到条件成立；超时即失败。
pub fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT_TIMEOUT;
    while !done() {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// 测试自己的窗口：在带消息循环的独立线程上创建，收到 WM_QUIT 后销毁。
pub struct TestWindow {
    hwnd: HWND,
    tid: u32,
    thread: JoinHandle<()>,
}

impl TestWindow {
    /// 开一个可见的测试窗口；`title` 供规则精确匹配。
    pub fn open(title: &str) -> Self {
        Self::spawn(title, true)
    }

    /// 开一个尚不可见的测试窗口，用于模拟「已经被藏起来」的窗口。
    pub fn open_hidden(title: &str) -> Self {
        Self::spawn(title, false)
    }

    fn spawn(title: &str, visible: bool) -> Self {
        let title = title.to_string();
        let (tx, rx) = channel::<(isize, u32)>();
        let thread = std::thread::spawn(move || unsafe {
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
            if visible {
                // 只显示不激活，不抢前台。
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
            tx.send((hwnd.0 as isize, GetCurrentThreadId())).unwrap();

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let _ = DestroyWindow(hwnd);
        });
        let (hwnd, tid) = rx.recv().expect("窗口线程未上报句柄");
        Self {
            hwnd: HWND(hwnd as *mut std::ffi::c_void),
            tid,
            thread,
        }
    }

    /// 句柄的 IPC 写法。
    pub fn id(&self) -> i64 {
        self.hwnd.0 as isize as i64
    }

    /// 从外部把窗口显示出来（不激活），模拟程序自己弹出窗口。
    pub fn show(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
    }

    pub fn is_visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd).as_bool() }
    }

    /// 销毁窗口并等它的线程收尾。
    pub fn close(self) {
        unsafe {
            let _ = PostThreadMessageW(self.tid, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        self.thread.join().unwrap();
    }
}

/// `GetStatus` 应答里测试关心的几项。
#[derive(Debug)]
pub struct Status {
    pub auto_hide_enabled: bool,
    pub active_deck: String,
    pub config_rev: u64,
}

/// 本进程里跑着的一个核心。
pub struct Agent {
    thread: JoinHandle<()>,
    config_path: PathBuf,
    /// 代理窗口，供测试投递托盘回调与菜单命令。
    pub hwnd: HWND,
    pub client: PipeClient,
}

impl Agent {
    /// 起一个不挂托盘图标的核心，等它应答后返回。
    pub fn start(config_path: &Path, pipe: &str) -> Self {
        Self::launch(config_path, pipe, false)
    }

    /// 同 [`Agent::start`]，但按配置挂托盘图标。
    pub fn start_with_tray(config_path: &Path, pipe: &str) -> Self {
        Self::launch(config_path, pipe, true)
    }

    fn launch(config_path: &Path, pipe: &str, enable_tray: bool) -> Self {
        let options = AgentOptions {
            pipe_name: pipe.to_string(),
            enable_tray,
            auto_quit_ms: Some(AUTO_QUIT_MS),
            ..AgentOptions::standard(config_path.to_path_buf())
        };
        let (tid_tx, tid_rx) = channel::<u32>();
        let thread = std::thread::spawn(move || {
            tid_tx.send(unsafe { GetCurrentThreadId() }).unwrap();
            run(options);
        });
        let hwnd = agent_window(tid_rx.recv().expect("代理线程未上报线程 id"));
        let client = PipeClient::new(pipe);
        assert!(
            matches!(
                client.send(&Command::GetState).unwrap(),
                Response::State { .. }
            ),
            "核心应已就绪"
        );
        Self {
            thread,
            config_path: config_path.to_path_buf(),
            hwnd,
            client,
        }
    }

    /// 发一条命令，应答须是 `Ok`。
    pub fn send(&self, command: Command) {
        assert_eq!(
            self.client.send(&command).unwrap(),
            Response::Ok,
            "{command:?}"
        );
    }

    /// 核心此刻是不是藏着东西。
    pub fn hidden(&self) -> bool {
        matches!(
            self.client.send(&Command::GetState).unwrap(),
            Response::State { hidden: true }
        )
    }

    pub fn status(&self) -> Status {
        match self.client.send(&Command::GetStatus).unwrap() {
            Response::Status {
                auto_hide_enabled,
                active_deck,
                config_rev,
                ..
            } => Status {
                auto_hide_enabled,
                active_deck,
                config_rev,
            },
            other => panic!("GetStatus 应回 Status: {other:?}"),
        }
    }

    /// 改写配置文件并让核心重载。
    pub fn reload_with(&self, edit: impl FnOnce(&mut Config)) {
        let mut config = Config::load(&self.config_path).unwrap();
        edit(&mut config);
        config.save(&self.config_path).unwrap();
        self.send(Command::ReloadConfig);
    }

    /// 给代理窗口投递一条窗口消息，等同 shell 的托盘回调或菜单点击。
    pub fn post(&self, message: u32, wparam: usize, lparam: isize) {
        unsafe {
            PostMessageW(Some(self.hwnd), message, WPARAM(wparam), LPARAM(lparam))
                .expect("投递窗口消息失败");
        }
    }

    /// 发退出命令并等核心收尾。
    pub fn quit(self) {
        self.send(Command::Quit);
        let deadline = Instant::now() + QUIT_TIMEOUT;
        while !self.thread.is_finished() {
            assert!(Instant::now() < deadline, "代理线程未在退出命令后结束");
            std::thread::sleep(Duration::from_millis(50));
        }
        self.thread.join().unwrap();
    }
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
    let deadline = Instant::now() + WAIT_TIMEOUT;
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
