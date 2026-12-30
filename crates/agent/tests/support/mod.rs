//! 端到端测试共用：安静配置、测试窗口、进程内核心与轮询等待。
//!
//! 不碰跑测试的人的桌面与声音：窗口只显示不激活，配置不注册热键、不静音、不冻结。

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Child, Command as OsCommand, Stdio};
use std::sync::mpsc::channel;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    EnumThreadWindows, GetClassNameW, GetDlgItem, GetMessageW, IDCANCEL, IDOK, IsWindowVisible,
    MSG, PostMessageW, PostThreadMessageW, RegisterClassW, SW_SHOWNOACTIVATE, SendMessageW,
    ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WM_COMMAND, WM_GETTEXTLENGTH, WM_QUIT,
    WM_SETTEXT, WM_TIMER, WNDCLASSW, WS_OVERLAPPEDWINDOW,
};
use windows::core::{BOOL, PCWSTR, w};
use zonedeck_agent::{AgentOptions, run};
use zonedeck_common::ipc::{Command, PipeClient, Response, TemporaryGroup};
use zonedeck_common::{Config, DeckScope, MouseSetting};
use zonedeck_platform::ui::guard_prompt::{GUARD_PROMPT_CLASS, ID_EDIT};

/// 代理窗口的类名，见 `create_agent_window`。
const AGENT_CLASS: &str = "ZoneDeckAgentWindow";
/// 轮询等待的上限。
const WAIT_TIMEOUT: Duration = Duration::from_secs(5);
/// 核心收到退出命令后的收尾上限。
const QUIT_TIMEOUT: Duration = Duration::from_secs(10);
/// 测试用核心的兜底自动退出：用例中途失败也不会把核心留在后台。
const AUTO_QUIT_MS: u32 = 60_000;
/// 兜底退出定时器的 ID，与核心 `AUTO_QUIT_TIMER_ID` 一致。
const AUTO_QUIT_TIMER_ID: usize = 10;

/// 子进程核心的配置路径与管道名。
const CHILD_CONFIG: &str = "ZONEDECK_TEST_CHILD_CONFIG";
const CHILD_PIPE: &str = "ZONEDECK_TEST_CHILD_PIPE";
/// 子进程重入的用例名，见 [`ChildCore`]。
const CHILD_TEST: &str = "child_core";
/// 子进程核心就绪的等待上限。
const CHILD_READY_TIMEOUT: Duration = Duration::from_secs(20);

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
    config.setting.hide_icon_after_hide = false;
    config.setting.hide_config_after_hide = false;
    config.setting.hide_app_tray_icons = false;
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
    /// 主隐藏状态：隐藏热键藏着东西，或跟随主隐藏的窗口组被一并藏着。
    pub hidden: bool,
    pub auto_hide_enabled: bool,
    pub active_deck: String,
    pub config_rev: u64,
    pub hidden_sets: Vec<String>,
    pub auth_pending: bool,
}

/// 本进程里跑着的一个核心。
pub struct Agent {
    /// 退出之后为 `None`。
    thread: Option<JoinHandle<()>>,
    tid: u32,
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
        let tid = tid_rx.recv().expect("代理线程未上报线程 id");
        let hwnd = agent_window(tid);
        let client = PipeClient::new(pipe);
        // 窗口先于管道建好；机器忙时中间隔得比客户端自带的重试久。
        wait_until("核心应已就绪", || {
            matches!(client.send(&Command::GetState), Ok(Response::State { .. }))
        });
        Self {
            thread: Some(thread),
            tid,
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

    /// 显示或隐藏一个窗口组，返回此刻隐藏着的窗口组。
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
                auth_pending,
                ..
            } => Status {
                hidden,
                auto_hide_enabled,
                active_deck,
                config_rev,
                hidden_sets,
                auth_pending,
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

    /// 改写配置文件并让核心重载，应答须是 `Ok`。
    pub fn reload_with(&self, edit: impl FnOnce(&mut Config)) {
        assert_eq!(self.reload(edit), Response::Ok);
    }

    /// 同 [`Agent::reload_with`]，但原样返回应答。
    pub fn reload(&self, edit: impl FnOnce(&mut Config)) -> Response {
        let mut config = Config::load(&self.config_path).unwrap();
        edit(&mut config);
        config.save(&self.config_path).unwrap();
        self.client.send(&Command::ReloadConfig).unwrap()
    }

    /// 给代理窗口投递一条窗口消息，等同 shell 的托盘回调或菜单点击。
    pub fn post(&self, message: u32, wparam: usize, lparam: isize) {
        unsafe {
            PostMessageW(Some(self.hwnd), message, WPARAM(wparam), LPARAM(lparam))
                .expect("投递窗口消息失败");
        }
    }

    /// 发一条须先验证访问密码的命令：应答须是 `AuthRequired`，且核心正等着密码。
    pub fn ask(&self, command: Command) {
        assert_eq!(
            self.client.send(&command).unwrap(),
            Response::AuthRequired,
            "{command:?}"
        );
        assert!(self.status().auth_pending, "{command:?}");
    }

    /// 核心开着的密码输入框。
    pub fn prompt(&self) -> Option<HWND> {
        thread_window(self.tid, GUARD_PROMPT_CLASS)
    }

    /// 往密码输入框里填密码并提交。
    pub fn enter_password(&self, password: &str) {
        let prompt = self.prompt().expect("应有密码输入框");
        let wide: Vec<u16> = password.encode_utf16().chain(Some(0)).collect();
        unsafe {
            let edit = GetDlgItem(Some(prompt), ID_EDIT).expect("输入框里应有密码栏");
            SendMessageW(edit, WM_SETTEXT, None, Some(LPARAM(wide.as_ptr() as isize)));
            PostMessageW(Some(prompt), WM_COMMAND, WPARAM(IDOK.0 as usize), LPARAM(0))
                .expect("投递提交消息失败");
        }
    }

    /// 提交一个错误的密码：须清空密码栏、继续等着。
    pub fn enter_wrong_password(&self, password: &str) {
        self.enter_password(password);
        let prompt = self.prompt().expect("输错之后输入框应还在");
        wait_until("输错之后密码栏应清空", || unsafe {
            let edit = GetDlgItem(Some(prompt), ID_EDIT).expect("输入框里应有密码栏");
            SendMessageW(edit, WM_GETTEXTLENGTH, None, None).0 == 0
        });
        assert!(self.status().auth_pending, "输错之后仍应等着");
    }

    /// 在密码输入框上点「取消」。
    pub fn cancel_prompt(&self) {
        let prompt = self.prompt().expect("应有密码输入框");
        unsafe {
            let cancel = WPARAM(IDCANCEL.0 as usize);
            PostMessageW(Some(prompt), WM_COMMAND, cancel, LPARAM(0)).expect("投递取消消息失败");
        }
    }

    /// 发退出命令并等核心收尾。
    pub fn quit(mut self) {
        self.send(Command::Quit);
        self.join();
    }

    /// 还藏着受保护的窗口时退出：输入密码之后核心才收尾。
    pub fn quit_with_password(mut self, password: &str) {
        self.ask(Command::Quit);
        self.enter_password(password);
        self.join();
    }

    /// 核心已答应自行退出，等它收尾。
    pub fn wait_exit(mut self) {
        self.join();
    }

    fn join(&mut self) {
        let Some(thread) = self.thread.take() else {
            return;
        };
        let deadline = Instant::now() + QUIT_TIMEOUT;
        while !thread.is_finished() {
            assert!(Instant::now() < deadline, "代理线程未在退出命令后结束");
            std::thread::sleep(Duration::from_millis(50));
        }
        thread.join().unwrap();
    }
}

/// 用例中途失败时让核心走兜底退出：它不问密码，不会留着核心与输入框等人。
impl Drop for Agent {
    fn drop(&mut self) {
        if self.thread.as_ref().is_some_and(|t| !t.is_finished()) {
            unsafe {
                let id = WPARAM(AUTO_QUIT_TIMER_ID);
                let _ = PostMessageW(Some(self.hwnd), WM_TIMER, id, LPARAM(0));
            }
        }
    }
}

/// 另一个进程里跑着的核心，可以强行结束，模拟核心崩溃。
///
/// 子进程重入本测试程序，只跑名为 `child_core` 的用例；用到它的测试文件须定义
/// 这个用例，里面调用 [`serve_as_child_core`]。
pub struct ChildCore {
    process: Child,
    client: PipeClient,
}

impl ChildCore {
    /// 让子进程跑一个核心，等它应答后返回。
    pub fn spawn(config_path: &Path, pipe: &str) -> Self {
        let exe = std::env::current_exe().expect("取不到测试程序路径");
        let process = OsCommand::new(exe)
            .args(["--exact", CHILD_TEST])
            .env(CHILD_CONFIG, config_path)
            .env(CHILD_PIPE, pipe)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("启动子进程核心失败");
        let core = Self {
            process,
            client: PipeClient::new(pipe),
        };
        let deadline = Instant::now() + CHILD_READY_TIMEOUT;
        while !matches!(
            core.client.send(&Command::GetState),
            Ok(Response::State { .. })
        ) {
            assert!(Instant::now() < deadline, "子进程里的核心未在时限内就绪");
            std::thread::sleep(Duration::from_millis(100));
        }
        core
    }

    /// 发一条命令，不得报错，也不得停下来要密码。
    pub fn send(&self, command: Command) {
        let response = self.client.send(&command).unwrap();
        assert!(
            matches!(response, Response::Ok | Response::HiddenSets { .. }),
            "{command:?}: {response:?}"
        );
    }

    /// 强行结束：不走退出流程，窗口保持隐藏，恢复文件原样留着。
    pub fn kill(mut self) {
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
pub fn serve_as_child_core() {
    let (Ok(config), Ok(pipe)) = (std::env::var(CHILD_CONFIG), std::env::var(CHILD_PIPE)) else {
        return;
    };
    run(AgentOptions {
        pipe_name: pipe,
        enable_tray: false,
        auto_quit_ms: Some(AUTO_QUIT_MS),
        ..AgentOptions::standard(PathBuf::from(config))
    });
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

unsafe extern "system" fn match_class(hwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        let wanted = &mut *(lparam.0 as *mut (&str, Option<HWND>));
        let mut buf = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut buf);
        if len > 0 && String::from_utf16_lossy(&buf[..len as usize]) == wanted.0 {
            wanted.1 = Some(hwnd);
            return false.into();
        }
    }
    true.into()
}

/// 指定线程上某个窗口类的窗口。
fn thread_window(tid: u32, class: &str) -> Option<HWND> {
    let mut wanted: (&str, Option<HWND>) = (class, None);
    unsafe {
        let _ = EnumThreadWindows(tid, Some(match_class), LPARAM(&raw mut wanted as isize));
    }
    wanted.1
}

/// 找出指定线程上的代理窗口。按线程定位，避免误伤本机正在运行的真实核心。
fn agent_window(tid: u32) -> HWND {
    let deadline = Instant::now() + WAIT_TIMEOUT;
    loop {
        if let Some(hwnd) = thread_window(tid, AGENT_CLASS) {
            return hwnd;
        }
        assert!(Instant::now() < deadline, "未能在代理线程上找到代理窗口");
        std::thread::sleep(Duration::from_millis(20));
    }
}
