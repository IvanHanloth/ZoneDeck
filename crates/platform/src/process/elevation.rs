use std::path::Path;

use windows::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, w};

use crate::wide::to_wide_null;

/// 当前进程是否以管理员（提升的令牌）运行。
pub fn is_elevated() -> bool {
    unsafe { IsUserAnAdmin().as_bool() }
}

/// 指定进程是否以提升的令牌运行；打不开进程或令牌时返回 `None`。
pub fn process_is_elevated(pid: u32) -> Option<bool> {
    use std::ffi::c_void;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    if pid == 0 {
        return None;
    }
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut token = HANDLE::default();
        let opened = OpenProcessToken(process, TOKEN_QUERY, &mut token);
        let _ = CloseHandle(process);
        opened.ok()?;
        let mut elevation = TOKEN_ELEVATION::default();
        let mut returned = 0u32;
        let got = GetTokenInformation(
            token,
            TokenElevation,
            Some((&raw mut elevation).cast::<c_void>()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        );
        let _ = CloseHandle(token);
        got.ok().map(|()| elevation.TokenIsElevated != 0)
    }
}

/// 以管理员身份（UAC 提权）启动指定程序；返回用户是否同意提权。
pub fn relaunch_as_admin(exe: &Path, args: &str) -> bool {
    let file = to_wide_null(&exe.to_string_lossy());
    let params = to_wide_null(args);
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("runas"),
            PCWSTR(file.as_ptr()),
            if args.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(params.as_ptr())
            },
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecute 约定：返回值 > 32 表示成功。
    result.0 as isize > 32
}

/// 以管理员身份（UAC 提权）运行指定程序并等它结束，返回退出码；
/// 用户拒绝提权或启动失败时返回 `None`。
pub fn run_as_admin_wait(exe: &Path, args: &str) -> Option<u32> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
    use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};

    let file = to_wide_null(&exe.to_string_lossy());
    let params = to_wide_null(args);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe {
        ShellExecuteExW(&mut info).ok()?;
        if info.hProcess.is_invalid() {
            return None;
        }
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code: u32 = 0;
        let got = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        got.ok().map(|()| code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_process_elevation_matches_is_elevated() {
        assert_eq!(
            process_is_elevated(std::process::id()),
            Some(is_elevated()),
            "查自己的进程应与 is_elevated 一致"
        );
        assert_eq!(process_is_elevated(0), None);
    }

    #[test]
    fn is_elevated_returns_without_panicking() {
        let _ = is_elevated();
    }
}
