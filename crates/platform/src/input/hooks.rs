//! 输入钩子专职线程：`WH_MOUSE_LL` 与 `WH_KEYBOARD_LL` 都挂在这条线程上。
//!
//! 低级钩子的回调由安装线程的消息泵派发，系统要等钩子链返回才继续投递事件，
//! 故不与代理窗口共用线程。

use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use std::sync::mpsc::channel;
use std::thread::JoinHandle;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    HWND_MESSAGE, MSG, PostMessageW, PostQuitMessage, RegisterClassW, SendMessageW,
    TranslateMessage, WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_DESTROY, WNDCLASSW, WS_OVERLAPPED,
};
use windows::core::{PCWSTR, w};

use crate::input::breaks::{self, BreakNotices};
use crate::input::keyboard::{self, KeyboardHook};
use crate::input::listen;
use crate::input::mouse::MouseHook;
use zonedeck_common::logging;

/// 装 / 卸某个钩子；`wparam` 为钩子种类，`lparam` 非 0 表示装。
/// 返回值非 0 表示该钩子当前已装上。
const WM_HOOK_SET: u32 = WM_APP + 7;

const HOOK_MOUSE: usize = 0;
const HOOK_KEYBOARD: usize = 1;
const HOOK_LISTEN: usize = 2;

/// 代理窗口句柄，钩子命中后把触发投递给它。
static AGENT_HWND: AtomicIsize = AtomicIsize::new(0);

/// 钩子句柄只在钩子线程上创建与销毁，存在该线程的 TLS 里。
#[derive(Default)]
struct Installed {
    mouse: Option<MouseHook>,
    keyboard: Option<KeyboardHook>,
    /// 键盘钩子有两个用户：热键与按键监听。有一个要就装着，
    /// 免得监听期间重新注册热键把钩子卸了，或监听结束连累热键。
    keyboard_for_hotkeys: bool,
    keyboard_for_listen: bool,
    /// 解锁、唤醒等通知的订阅，随钩子窗口存亡。
    notices: Option<BreakNotices>,
}

thread_local! {
    static INSTALLED: std::cell::RefCell<Installed> = std::cell::RefCell::new(Installed::default());
}

/// 把某个钩子对齐到目标状态，返回对齐后是否已装上。幂等。
fn apply(kind: usize, want: bool) -> bool {
    let agent = HWND(AGENT_HWND.load(Relaxed) as *mut std::ffi::c_void);
    INSTALLED.with(|cell| {
        let mut installed = cell.borrow_mut();
        match kind {
            HOOK_MOUSE => {
                if !want {
                    installed.mouse = None;
                } else if installed.mouse.is_none() {
                    installed.mouse = MouseHook::install(agent);
                }
                installed.mouse.is_some()
            }
            HOOK_KEYBOARD | HOOK_LISTEN => {
                if kind == HOOK_KEYBOARD {
                    installed.keyboard_for_hotkeys = want;
                } else {
                    installed.keyboard_for_listen = want;
                }
                if !installed.keyboard_for_hotkeys && !installed.keyboard_for_listen {
                    installed.keyboard = None;
                } else if installed.keyboard.is_none() {
                    installed.keyboard = KeyboardHook::install(agent);
                }
                installed.keyboard.is_some()
            }
            _ => false,
        }
    })
}

/// 输入中断过后调用：重装已装的钩子，按键状态按系统此刻的情况重来。
/// 钩子可能已被系统摘除而无从得知，故不判断，一律重装。只能在钩子线程上调用。
pub(super) fn recover(reason: &str) {
    let agent = HWND(AGENT_HWND.load(Relaxed) as *mut std::ffi::c_void);
    let (wanted, ok) = INSTALLED.with(|cell| {
        let mut installed = cell.borrow_mut();
        let mouse = installed.mouse.is_some();
        let keyboard = installed.keyboard_for_hotkeys || installed.keyboard_for_listen;
        // 须先卸后装：钩子析构会清掉新旧共用的全局状态。
        if mouse {
            installed.mouse = None;
            installed.mouse = MouseHook::install(agent);
        }
        if keyboard {
            installed.keyboard = None;
            // 修饰键位集在安装时按系统状态重新播种。
            installed.keyboard = KeyboardHook::install(agent);
        }
        (
            mouse || keyboard,
            mouse == installed.mouse.is_some() && keyboard == installed.keyboard.is_some(),
        )
    });
    if !wanted {
        return;
    }
    keyboard::reset_held();
    listen::reset_held(agent.0 as isize);
    if ok {
        logging::debug(&format!("{reason}：已重置按键状态并重装输入钩子"));
    } else {
        zonedeck_common::log_warn!(
            "{reason}：输入钩子重装失败，鼠标绑定与走键盘钩子的热键可能不生效"
        );
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if let Some(reason) = breaks::reason(msg, wparam) {
        recover(reason);
    }
    match msg {
        WM_HOOK_SET => LRESULT(apply(wparam.0, lparam.0 != 0) as isize),
        WM_DESTROY => {
            INSTALLED.with(|cell| *cell.borrow_mut() = Installed::default());
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// 钩子线程自己的仅消息窗口，作为装卸请求的收口。
fn create_hook_window() -> windows::core::Result<HWND> {
    unsafe {
        let hinstance = GetModuleHandleW(PCWSTR::null())?;
        let class_name = w!("ZoneDeckInputHookWindow");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassW(&wc);

        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!("ZoneDeck Input Hooks"),
            WS_OVERLAPPED,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(hinstance.into()),
            None,
        )
    }
}

/// 钩子线程的句柄；析构时通知线程退出并等它收尾（卸钩子）。
pub struct InputHooks {
    hwnd: isize,
    thread: Option<JoinHandle<()>>,
}

impl InputHooks {
    /// 起线程并等它把仅消息窗口建好；窗口建不出来时返回 None。
    pub fn spawn(agent_hwnd: HWND) -> Option<InputHooks> {
        AGENT_HWND.store(agent_hwnd.0 as isize, Relaxed);
        let (tx, rx) = channel::<isize>();
        let thread = std::thread::Builder::new()
            .name("zonedeck-input-hooks".into())
            .spawn(move || {
                unsafe {
                    // 不上 TIME_CRITICAL，避免抢走前台程序的调度权。
                    let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
                }
                let hwnd = match create_hook_window() {
                    Ok(hwnd) => hwnd,
                    Err(e) => {
                        zonedeck_common::log_error!(
                            "创建输入钩子窗口失败，鼠标绑定与「不传递」热键将不可用: {}",
                            crate::wide::win_err(&e)
                        );
                        let _ = tx.send(0);
                        return;
                    }
                };
                if tx.send(hwnd.0 as isize).is_err() {
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                    return;
                }
                let notices = BreakNotices::subscribe(hwnd);
                INSTALLED.with(|cell| cell.borrow_mut().notices = Some(notices));
                unsafe {
                    let mut msg: MSG = std::mem::zeroed();
                    loop {
                        let ret = GetMessageW(&mut msg, None, 0, 0);
                        if ret.0 <= 0 {
                            break;
                        }
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
            });
        let thread = match thread {
            Ok(thread) => thread,
            Err(e) => {
                zonedeck_common::log_error!(
                    "创建输入钩子线程失败，鼠标绑定与「不传递」热键将不可用: {e}"
                );
                return None;
            }
        };

        match rx.recv() {
            Ok(hwnd) if hwnd != 0 => Some(InputHooks {
                hwnd,
                thread: Some(thread),
            }),
            _ => {
                let _ = thread.join();
                None
            }
        }
    }

    /// 让鼠标钩子对齐 `on`，返回对齐后是否已装上。
    pub fn set_mouse(&self, on: bool) -> bool {
        self.set(HOOK_MOUSE, on)
    }

    /// 热键要不要键盘钩子。返回对齐后是否已装上。
    pub fn set_keyboard(&self, on: bool) -> bool {
        self.set(HOOK_KEYBOARD, on)
    }

    /// 按键监听（[`crate::input::listen`]）要不要键盘钩子。返回对齐后是否已装上。
    pub fn set_listen(&self, on: bool) -> bool {
        self.set(HOOK_LISTEN, on)
    }

    /// 钩子线程从不阻塞、也从不回发消息给代理线程，故 `SendMessageW` 不会死锁。
    fn set(&self, kind: usize, on: bool) -> bool {
        unsafe {
            let hwnd = HWND(self.hwnd as *mut std::ffi::c_void);
            SendMessageW(
                hwnd,
                WM_HOOK_SET,
                Some(WPARAM(kind)),
                Some(LPARAM(on as isize)),
            )
            .0 != 0
        }
    }
}

impl Drop for InputHooks {
    fn drop(&mut self) {
        unsafe {
            let hwnd = HWND(self.hwnd as *mut std::ffi::c_void);
            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            logging::warn("输入钩子线程异常退出");
        }
        AGENT_HWND.store(0, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::modifiers;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowThreadProcessId, WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK,
    };

    /// 代理窗口句柄传 0：钩子照常装得上，命中时的 `PostMessageW` 会被挡掉。
    fn hooks() -> InputHooks {
        InputHooks::spawn(HWND(std::ptr::null_mut())).expect("输入钩子线程应能启动")
    }

    /// 直接验证承载钩子的消息窗口属于另一条线程。
    #[test]
    fn hooks_live_on_their_own_thread() {
        let _serial = modifiers::serial();
        let hooks = hooks();
        let owner =
            unsafe { GetWindowThreadProcessId(HWND(hooks.hwnd as *mut std::ffi::c_void), None) };
        assert_ne!(owner, 0, "钩子窗口应存活");
        assert_ne!(
            owner,
            unsafe { GetCurrentThreadId() },
            "钩子必须挂在专职线程上，否则调用方的重活会拖慢全局输入"
        );
    }

    /// 低级钩子只能装在跑消息泵的线程上，能装上即说明请求落到了钩子线程。
    #[test]
    fn mouse_and_keyboard_hooks_arm_and_disarm_independently() {
        let _serial = modifiers::serial();
        let hooks = hooks();
        assert!(hooks.set_mouse(true));
        assert!(hooks.set_mouse(true), "重复请求应幂等，不重复安装");
        assert!(!hooks.set_keyboard(false), "另一个钩子不受影响");

        assert!(hooks.set_keyboard(true));
        assert!(!hooks.set_mouse(false));
        assert!(hooks.set_keyboard(true), "卸掉鼠标钩子不应连累键盘钩子");

        assert!(!hooks.set_keyboard(false));
    }

    /// 热键与按键监听共用一个键盘钩子，一方不要了不得卸掉另一方的。
    #[test]
    fn the_keyboard_hook_stays_while_either_user_needs_it() {
        let _serial = modifiers::serial();
        let hooks = hooks();
        assert!(hooks.set_listen(true));
        assert!(hooks.set_keyboard(false), "监听期间重新注册热键不卸钩子");
        assert!(hooks.set_keyboard(true));
        assert!(hooks.set_listen(false), "监听结束后热键照旧");
        assert!(!hooks.set_keyboard(false));
    }

    /// 锁屏吞掉 Win 的抬起后，解锁须把它清掉；钩子重装后仍在，且还认得代理窗口。
    #[test]
    fn unlocking_drops_stale_modifiers_and_keeps_the_hooks() {
        use windows::Win32::UI::Input::KeyboardAndMouse::{VK_LWIN, VK_RWIN};
        let _serial = modifiers::serial();
        let agent = HWND(0x7FFF_FFF0 as *mut std::ffi::c_void);
        let hooks = InputHooks::spawn(agent).expect("输入钩子线程应能启动");
        assert!(hooks.set_keyboard(true));
        assert!(hooks.set_mouse(true));
        modifiers::note_key(VK_LWIN.0, true);
        modifiers::note_key(VK_RWIN.0, true);
        let stale = modifiers::current_modifiers();

        unsafe {
            SendMessageW(
                HWND(hooks.hwnd as *mut std::ffi::c_void),
                WM_WTSSESSION_CHANGE,
                Some(WPARAM(WTS_SESSION_UNLOCK as usize)),
                None,
            );
        }
        assert_ne!(stale, 0);
        assert_eq!(
            modifiers::current_modifiers(),
            modifiers::pressed_modifiers(),
            "位集应与系统状态一致"
        );
        assert_eq!(keyboard::agent_hwnd(), agent.0 as isize);
        assert!(hooks.set_mouse(true));
        assert!(!hooks.set_mouse(false));
        assert!(!hooks.set_keyboard(false), "重装不该改变谁在用钩子");
    }

    /// 没装钩子时解锁不该顺手装上。
    #[test]
    fn unlocking_installs_nothing_new() {
        let _serial = modifiers::serial();
        let hooks = hooks();
        unsafe {
            SendMessageW(
                HWND(hooks.hwnd as *mut std::ffi::c_void),
                WM_WTSSESSION_CHANGE,
                Some(WPARAM(WTS_SESSION_UNLOCK as usize)),
                None,
            );
        }
        assert_eq!(keyboard::agent_hwnd(), 0);
    }

    /// 析构须让线程退出。
    #[test]
    fn dropping_stops_the_thread_and_destroys_its_window() {
        let _serial = modifiers::serial();
        let hwnd = {
            let hooks = hooks();
            hooks.set_mouse(true);
            hooks.hwnd
        };
        let owner = unsafe { GetWindowThreadProcessId(HWND(hwnd as *mut std::ffi::c_void), None) };
        assert_eq!(owner, 0, "线程退出后钩子窗口应已销毁");
    }
}
