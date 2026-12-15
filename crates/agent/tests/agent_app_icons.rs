//! 端到端：隐藏窗口时连同所属程序的托盘图标一起藏起，恢复、关掉开关与退出时还原。
//!
//! 图标须属于另一个进程（核心从不动自己的图标），故由本测试程序再起一份自己来扮演。

mod support;

use std::io::Read;
use std::process::{Child, Command as Process, Stdio};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, NOTIFYICONIDENTIFIER,
    Shell_NotifyIconGetRect, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, IDI_INFORMATION, IsWindowVisible, LoadIconW,
};
use windows::core::{HSTRING, PCWSTR, w};
use zonedeck_common::WindowRule;
use zonedeck_common::ipc::Command;

use support::{Agent, TestWindow, quiet_config, wait_until};

const HOST_ENV: &str = "ZONEDECK_TEST_ICON_HOST";
const TITLE: &str = "ZoneDeckAppIconHostWindow";
const ICON_UID: u32 = 4711;
const RECORD: &str = "tray_icons.json";

fn raw(id: i64) -> HWND {
    HWND(id as isize as *mut std::ffi::c_void)
}

/// 图标此刻是否露着；被隐藏的图标仍存在，但位置是空矩形。
fn icon_shown(hwnd: i64) -> bool {
    let id = NOTIFYICONIDENTIFIER {
        cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: raw(hwnd),
        uID: ICON_UID,
        ..Default::default()
    };
    unsafe { Shell_NotifyIconGetRect(&id) }.is_ok_and(|r| r.right > r.left)
}

fn window_visible(hwnd: i64) -> bool {
    unsafe { IsWindowVisible(raw(hwnd)).as_bool() }
}

/// 扮演「别的程序」：开一个窗口、挂一个托盘图标，直到标准输入被关掉。
/// 平时直接返回，只有由下面的用例带着环境变量拉起时才干活。
#[test]
fn icon_host() {
    if std::env::var_os(HOST_ENV).is_none() {
        return;
    }
    let window = TestWindow::open(TITLE);
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: raw(window.id()),
        uID: ICON_UID,
        uFlags: NIF_ICON | NIF_TIP,
        hIcon: unsafe { LoadIconW(None, IDI_INFORMATION) }.unwrap(),
        ..Default::default()
    };
    for (dst, src) in data.szTip.iter_mut().zip("ZoneDeck test".encode_utf16()) {
        *dst = src;
    }
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &data);
    }
    let _ = std::io::stdin().read(&mut [0u8; 1]);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &data);
    }
    window.close();
}

/// 扮演「别的程序」的子进程；丢弃时关掉它的标准输入，等它摘掉图标后退出。
struct IconHost {
    child: Child,
    hwnd: i64,
}

impl IconHost {
    fn start() -> Self {
        let child = Process::new(std::env::current_exe().unwrap())
            .args(["--exact", "icon_host"])
            .env(HOST_ENV, "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let mut host = Self { child, hwnd: 0 };
        wait_until("子进程的窗口与图标应已就绪", || {
            let found = unsafe { FindWindowW(PCWSTR::null(), &HSTRING::from(TITLE)) };
            host.hwnd = found.map_or(0, |h| h.0 as isize as i64);
            host.hwnd != 0 && icon_shown(host.hwnd)
        });
        host
    }
}

impl Drop for IconHost {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _ = self.child.wait();
    }
}

#[test]
fn app_icons_follow_their_windows() {
    if unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) }.is_err() {
        eprintln!("本机没有托盘宿主（explorer 的任务栏），跳过");
        return;
    }
    let host = IconHost::start();
    let hwnd = host.hwnd;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let mut config = quiet_config();
    config.decks[0].window_rules = vec![WindowRule::from_regex(format!("^{TITLE}$"))];
    config.save(&path).unwrap();
    let record = dir.path().join(RECORD);

    let agent = Agent::start(&path, r"\\.\pipe\zonedeck_test_app_icons");

    // 开关关着（quiet_config）：窗口藏了，图标留着。
    agent.send(Command::Hide);
    wait_until("窗口应隐藏", || !window_visible(hwnd));
    assert!(icon_shown(hwnd) && !record.exists(), "没开开关不得动图标");

    // 隐藏着的时候打开、关掉，立即跟上。
    agent.reload_with(|c| c.global_scope.hide_app_tray_icons = true);
    wait_until("打开开关后图标应隐藏", || !icon_shown(hwnd));
    assert!(record.exists(), "藏着图标时须有记录");
    agent.reload_with(|c| c.global_scope.hide_app_tray_icons = false);
    wait_until("关掉开关后图标应出现", || icon_shown(hwnd));
    agent.reload_with(|c| c.global_scope.hide_app_tray_icons = true);
    wait_until("再打开后图标应隐藏", || !icon_shown(hwnd));

    agent.send(Command::Show);
    wait_until("恢复后窗口与图标都应出现", || {
        window_visible(hwnd) && icon_shown(hwnd)
    });
    wait_until("全部还原后记录应删除", || !record.exists());

    agent.send(Command::Hide);
    wait_until("再次隐藏后图标应隐藏", || !icon_shown(hwnd));
    agent.quit();
    assert!(
        window_visible(hwnd) && icon_shown(hwnd),
        "退出前须把窗口与图标都还回去"
    );
    assert!(!record.exists());
}
