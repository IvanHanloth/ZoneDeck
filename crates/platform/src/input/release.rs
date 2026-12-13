//! 隐藏前台窗口之前，替它补上仍按着的键的抬起。
//!
//! 热键按下即触发，隐藏时修饰键多半还按着；窗口一藏，真正的抬起就发给了下一个前台窗口。
//! 远程桌面一类的程序会因此漏转发抬起，让对方电脑一直按着 Ctrl / Alt。
//!
//! 只把抬起消息投递给那个窗口，不用 `SendInput`：后者改的是全局按键状态，用户还没松手时
//! 长按的主键会打进下一个窗口，按住修饰键连续触发热键也会失灵。
//! 代价是只读 Raw Input 或键盘钩子的程序收不到。

use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, MAPVK_VK_TO_VSC_EX, MapVirtualKeyW, VK_CONTROL, VK_LCONTROL, VK_LMENU,
    VK_LSHIFT, VK_MENU, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GUITHREADINFO, GetGUIThreadInfo, GetWindowThreadProcessId, PostMessageW, WM_KEYUP,
};

/// 投递之后、隐藏之前留给目标处理消息的时间；隐藏须显得立即，不能更长。
const DELIVERY_DELAY: Duration = Duration::from_millis(20);

/// 给前台窗口 `hwnd` 补上此刻所有仍按着的键的抬起；没有键按着时立即返回。
pub fn release_held_keys(hwnd: HWND) {
    let held = held_keys();
    if held.is_empty() {
        return;
    }
    post_key_ups(focused_child(hwnd), &held);
    std::thread::sleep(DELIVERY_DELAY);
}

/// 此刻按着的键，修饰键分左右；鼠标按键与不分左右的通用码不计。
fn held_keys() -> Vec<u16> {
    (0x08u16..=0xFE)
        .filter(|vk| ![VK_SHIFT.0, VK_CONTROL.0, VK_MENU.0].contains(vk))
        .filter(|vk| unsafe { GetAsyncKeyState(i32::from(*vk)) } as u16 & 0x8000 != 0)
        .collect()
}

/// `hwnd` 所在线程里持有键盘焦点的窗口，按键消息平时就发给它；查不到时用 `hwnd` 本身。
fn focused_child(hwnd: HWND) -> HWND {
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        let thread = GetWindowThreadProcessId(hwnd, None);
        // 线程号为 0 时查的是当前前台线程，不是这个窗口的。
        if thread != 0
            && GetGUIThreadInfo(thread, &mut info).is_ok()
            && !info.hwndFocus.is_invalid()
        {
            return info.hwndFocus;
        }
    }
    hwnd
}

fn post_key_ups(hwnd: HWND, keys: &[u16]) {
    for &vk in keys {
        let scan = unsafe { MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_VSC_EX) };
        let (wparam, lparam) = key_up_params(vk, scan);
        unsafe {
            // 一律用 WM_KEYUP：Alt 的 WM_SYSKEYUP 会让窗口进入菜单模式。
            // 目标以更高权限运行时投递会被系统拒绝，那就只能作罢。
            let _ = PostMessageW(Some(hwnd), WM_KEYUP, wparam, lparam);
        }
    }
}

/// 按系统的格式拼出 `WM_KEYUP` 的参数：`wparam` 里修饰键用不分左右的通用码，
/// 左右由 `lparam` 的扫描码与扩展位区分。`scan` 的高字节为扩展前缀。
fn key_up_params(vk: u16, scan: u32) -> (WPARAM, LPARAM) {
    let generic = match vk {
        v if v == VK_LSHIFT.0 || v == VK_RSHIFT.0 => VK_SHIFT.0,
        v if v == VK_LCONTROL.0 || v == VK_RCONTROL.0 => VK_CONTROL.0,
        v if v == VK_LMENU.0 || v == VK_RMENU.0 => VK_MENU.0,
        v => v,
    };
    let extended = u32::from(matches!(scan >> 8, 0xE0 | 0xE1));
    // 第 30、31 位：先前按着、正在抬起。
    let lparam = 1 | (scan & 0xFF) << 16 | extended << 24 | 1 << 30 | 1 << 31;
    (WPARAM(usize::from(generic)), LPARAM(lparam as isize))
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, MSG, PM_REMOVE, PeekMessageW, WINDOW_EX_STYLE,
        WS_OVERLAPPEDWINDOW,
    };
    use windows::core::w;

    #[test]
    fn modifiers_use_the_generic_code_and_keep_their_side_in_lparam() {
        let (left, left_l) = key_up_params(VK_LCONTROL.0, 0x1D);
        let (right, right_l) = key_up_params(VK_RCONTROL.0, 0xE01D);
        assert_eq!(left.0, usize::from(VK_CONTROL.0));
        assert_eq!(right.0, usize::from(VK_CONTROL.0));
        assert_eq!(left_l.0 as u32, 0xC01D_0001);
        assert_eq!(right_l.0 as u32, 0xC11D_0001, "右侧须带扩展位");
    }

    #[test]
    fn ordinary_keys_keep_their_own_code() {
        let (vk, lparam) = key_up_params(0x51, 0x10);
        assert_eq!(vk.0, 0x51);
        assert_eq!(lparam.0 as u32, 0xC010_0001);
    }

    #[test]
    fn the_window_receives_one_key_up_per_held_key() {
        unsafe {
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("Static"),
                w!("release-test"),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                100,
                100,
                None,
                None,
                None,
                None,
            )
            .expect("创建测试窗口失败");
            post_key_ups(hwnd, &[VK_LCONTROL.0, VK_LMENU.0, 0x51]);

            let mut got = Vec::new();
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, Some(hwnd), WM_KEYUP, WM_KEYUP, PM_REMOVE).as_bool() {
                got.push(msg.wParam.0 as u16);
            }
            let _ = DestroyWindow(hwnd);
            assert_eq!(got, [VK_CONTROL.0, VK_MENU.0, 0x51]);
        }
    }
}
