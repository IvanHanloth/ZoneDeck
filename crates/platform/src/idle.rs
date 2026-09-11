//! 用户空闲时长。是否据此自动隐藏见 [`zonedeck_domain::idle`]。

use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

/// 距上一次键鼠输入过了多少毫秒；取不到时返回 `None`。
pub fn idle_millis() -> Option<u32> {
    let mut info = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    unsafe {
        if GetLastInputInfo(&mut info).as_bool() {
            let now = GetTickCount64() as u32;
            Some(now.wrapping_sub(info.dwTime))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_millis_returns_a_value() {
        assert!(idle_millis().is_some(), "GetLastInputInfo 应返回有效值");
    }
}
