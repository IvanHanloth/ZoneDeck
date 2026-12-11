//! 端到端测试共用：安静配置、测试窗口、进程内核心与轮询等待。
//!
//! 不碰跑测试的人的桌面与声音：窗口只显示不激活，配置不注册热键、不静音、不冻结。

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    EnumThreadWindows, GetClassNameW, GetMessageW, IsWindowVisible, MSG, PostMessageW,
    PostThreadMessageW, RegisterClassW, SW_SHOWNOACTIVATE, ShowWindow, TranslateMessage,
    WINDOW_EX_STYLE, WM_QUIT, WNDCLASSW, WS_OVERLAPPEDWINDOW,
};
use windows::core::{BOOL, PCWSTR, w};
use zonedeck_agent::{AgentOptions, run};
use zonedeck_common::ipc::{Command, PipeClient, Response, TemporaryGroup};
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
///
/// 默认工作区不收新窗口：测试并行跑在同一个进程里，别的测试随后开的窗口
/// 会被临时归入这个核心的工作区，一切换就被藏掉。自己建工作区的测试同样须关掉它，
/// 只有专测临时归属的用例（串行执行）才打开。
pub fn quiet_config() -> Config {
    let mut config = Config::default();
    for deck in &mut config.decks {
        deck.adopt_new_windows = false;
    }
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

    /// 开一个可见、但被 DWM 隐去（cloaked）的测试窗口，模拟输入法宿主一类
    /// `IsWindowVisible` 为真、屏幕上却看不见的窗口。
    pub fn open_cloaked(title: &str) -> Self {
        Self::spawn_with(title, None, true, true)
    }

    /// 用指定窗口类开一个可见的测试窗口，模拟系统外壳窗口。类名在本进程里注册。
    pub fn open_with_class(title: &str, class: &str) -> Self {
        Self::spawn_with(title, Some(class.to_string()), true, false)
    }

    fn spawn(title: &str, visible: bool) -> Self {
        Self::spawn_with(title, None, visible, false)
    }

    fn spawn_with(title: &str, class: Option<String>, visible: bool, cloaked: bool) -> Self {
        let title = title.to_string();
        let (tx, rx) = channel::<(isize, u32)>();
        let thread = std::thread::spawn(move || unsafe {
            let wide: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
            let class_wide: Option<Vec<u16>> =
                class.map(|c| c.encode_utf16().chain(Some(0)).collect());
            if let Some(name) = &class_wide {
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(default_proc),
                    lpszClassName: PCWSTR(name.as_ptr()),
                    ..Default::default()
                };
                // 别的用例已注册过同名类时会失败，照用即可。
                let _ = RegisterClassW(&wc);
            }
            let class_name = class_wide
                .as_ref()
                .map_or(w!("Static"), |name| PCWSTR(name.as_ptr()));
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class_name,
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
            if cloaked {
                let on = BOOL(1);
                DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_CLOAK,
                    (&raw const on).cast::<std::ffi::c_void>(),
                    size_of::<BOOL>() as u32,
                )
                .expect("隐去测试窗口失败");
            }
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
    /// 主隐藏状态：隐藏热键藏着东西，或跟随主隐藏的程序集被一并藏着。
    pub hidden: bool,
    pub auto_hide_enabled: bool,
    pub active_deck: String,
    pub config_rev: u64,
    pub hidden_sets: Vec<String>,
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

    /// 显示或隐藏一个程序集，返回此刻隐藏着的程序集。
    pub fn toggle_set(&self, id: &str) -> Vec<String> {
        match self
            .client
            .send(&Command::ToggleSet { id: id.to_string() })
            .unwrap()
        {
            Response::HiddenSets { ids } => ids,
            other => panic!("ToggleSet 应回 HiddenSets: {other:?}"),
        }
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
                hidden,
                auto_hide_enabled,
                active_deck,
                config_rev,
                hidden_sets,
                ..
            } => Status {
                hidden,
                auto_hide_enabled,
                active_deck,
                config_rev,
                hidden_sets,
            },
            other => panic!("GetStatus 应回 Status: {other:?}"),
        }
    }

    /// 各工作区的临时成员。
    pub fn temporary_windows(&self) -> Vec<TemporaryGroup> {
        match self.client.send(&Command::GetTemporaryWindows).unwrap() {
            Response::TemporaryWindows { groups } => groups,
            other => panic!("GetTemporaryWindows 应回 TemporaryWindows: {other:?}"),
        }
    }

    /// 某个窗口临时归入的工作区；不是临时成员时为 `None`。
    pub fn temporary_deck_of(&self, hwnd: i64) -> Option<String> {
        self.temporary_windows()
            .into_iter()
            .find(|g| g.windows.iter().any(|w| w.hwnd == hwnd))
            .map(|g| g.deck_id)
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

/// 自注册窗口类的窗口过程：全交给系统默认处理。
unsafe extern "system" fn default_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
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
