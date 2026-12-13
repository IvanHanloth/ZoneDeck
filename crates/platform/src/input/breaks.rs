//! 输入中断的通知：解锁、睡眠唤醒、从安全桌面（UAC、Ctrl+Alt+Del）返回。
//!
//! 这期间的按键不经过本会话的低级钩子，按着的键收不到抬起；钩子也可能已被系统摘除，
//! 而系统不会告知。通知全部收在钩子线程上，与按键回调天然串行。

use windows::Win32::Foundation::{HANDLE, HWND, WPARAM};
use windows::Win32::System::Power::{
    HPOWERNOTIFY, RegisterSuspendResumeNotification, UnregisterSuspendResumeNotification,
};
use windows::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    DEVICE_NOTIFY_WINDOW_HANDLE, EVENT_SYSTEM_DESKTOPSWITCH, PBT_APMRESUMEAUTOMATIC,
    WINEVENT_OUTOFCONTEXT, WM_POWERBROADCAST, WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK,
};
use zonedeck_common::logging;

/// 这条窗口消息是不是宣告输入中断结束；是则返回写日志用的原因。
pub(super) fn reason(msg: u32, wparam: WPARAM) -> Option<&'static str> {
    match (msg, wparam.0 as u32) {
        (WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK) => Some("会话解锁"),
        (WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC) => Some("睡眠唤醒"),
        _ => None,
    }
}

/// 各路通知的订阅；析构时退订。须在窗口所属、且有消息循环的线程上创建与析构。
pub(super) struct BreakNotices {
    hwnd: HWND,
    session: bool,
    power: Option<HPOWERNOTIFY>,
    desktop: HWINEVENTHOOK,
}

impl BreakNotices {
    /// 锁屏与唤醒以窗口消息送到 `hwnd`（见 [`reason`]），桌面切换直接回调。
    /// 哪一路订不上只少那一路，其余照常。
    pub(super) fn subscribe(hwnd: HWND) -> Self {
        unsafe {
            let session = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION)
                .inspect_err(|e| warn_unavailable("会话解锁", e))
                .is_ok();
            // 仅消息窗口收不到广播，须单独登记。
            let power =
                RegisterSuspendResumeNotification(HANDLE(hwnd.0), DEVICE_NOTIFY_WINDOW_HANDLE)
                    .inspect_err(|e| warn_unavailable("睡眠唤醒", e))
                    .ok();
            let desktop = SetWinEventHook(
                EVENT_SYSTEM_DESKTOPSWITCH,
                EVENT_SYSTEM_DESKTOPSWITCH,
                None,
                Some(on_desktop_switch),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            );
            if desktop.is_invalid() {
                logging::warn(
                    "订阅桌面切换通知失败，从 UAC 等安全桌面返回后热键可能需要重按修饰键",
                );
            }
            Self {
                hwnd,
                session,
                power,
                desktop,
            }
        }
    }
}

impl Drop for BreakNotices {
    fn drop(&mut self) {
        unsafe {
            if self.session {
                let _ = WTSUnRegisterSessionNotification(self.hwnd);
            }
            if let Some(power) = self.power {
                let _ = UnregisterSuspendResumeNotification(power);
            }
            if !self.desktop.is_invalid() {
                let _ = UnhookWinEvent(self.desktop);
            }
        }
    }
}

fn warn_unavailable(what: &str, e: &windows::core::Error) {
    zonedeck_common::log_warn!(
        "订阅{what}通知失败，届时热键可能需要重按修饰键: {}",
        crate::wide::win_err(e)
    );
}

/// 离开与返回各来一次，事件里分不出方向；离开时多做一次无害。
unsafe extern "system" fn on_desktop_switch(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _id_thread: u32,
    _time: u32,
) {
    super::hooks::recover("桌面切换");
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{PBT_APMSUSPEND, WM_NULL, WTS_SESSION_LOCK};

    #[test]
    fn only_the_end_of_a_break_counts() {
        let at = |msg, event: u32| reason(msg, WPARAM(event as usize)).is_some();
        assert!(at(WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK));
        assert!(at(WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC));
        assert!(!at(WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK));
        assert!(!at(WM_POWERBROADCAST, PBT_APMSUSPEND));
        assert!(!at(WM_NULL, WTS_SESSION_UNLOCK));
    }
}
