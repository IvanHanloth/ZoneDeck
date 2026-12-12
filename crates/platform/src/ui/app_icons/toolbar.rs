//! 从托盘工具栏控件读出图标（Win10 与早期 Win11）。
//!
//! 托盘在这些系统上是资源管理器里的标准工具栏，每个按钮的附加数据指向一段未公开的
//! 结构，开头是注册图标时给的窗口与编号。取按钮信息要求缓冲区在对方进程里，
//! 故须在资源管理器中临时申请一小块内存。

use std::collections::HashMap;
use std::ffi::c_void;

use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::Memory::{
    MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAllocEx, VirtualFreeEx,
};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_VM_OPERATION, PROCESS_VM_READ};
use windows::Win32::UI::Controls::{TB_BUTTONCOUNT, TB_GETBUTTON, TBBUTTON, TBSTATE_HIDDEN};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, SMTO_ABORTIFHUNG, SendMessageTimeoutW,
};
use windows::core::{PCWSTR, w};

use super::{AppIcon, IconId, window_pid};

/// 单条消息的等待上限；资源管理器卡住时宁可这次不藏图标。
const MESSAGE_TIMEOUT_MS: u32 = 1000;

/// 按钮附加数据的开头部分；其后的字段用不到。
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
struct TrayData {
    hwnd: isize,
    uid: u32,
}

/// `names`（pid → 小写映像名）里各进程此刻显示着的图标。
pub(super) fn visible_icons(names: &HashMap<u32, String>) -> Vec<AppIcon> {
    toolbars()
        .into_iter()
        .flat_map(read_visible)
        .filter_map(|data| {
            let hwnd = data.hwnd as i64;
            let pid = window_pid(hwnd);
            names.get(&pid).map(|exe| AppIcon {
                id: IconId::Window {
                    hwnd,
                    uid: data.uid,
                },
                exe: exe.clone(),
                pid,
            })
        })
        .collect()
}

/// 任务栏角落与折叠区的两个工具栏；新版 Win11 上一个都没有。
fn toolbars() -> Vec<HWND> {
    let child = |parent: HWND, class: PCWSTR| unsafe {
        FindWindowExW(Some(parent), None, class, None).ok()
    };
    let top = |class: PCWSTR| unsafe { FindWindowW(class, None).ok() };

    let corner = top(w!("Shell_TrayWnd"))
        .and_then(|h| child(h, w!("TrayNotifyWnd")))
        .and_then(|h| child(h, w!("SysPager")))
        .and_then(|h| child(h, w!("ToolbarWindow32")));
    let overflow =
        top(w!("NotifyIconOverflowWindow")).and_then(|h| child(h, w!("ToolbarWindow32")));
    corner.into_iter().chain(overflow).collect()
}

/// 读出一个工具栏里全部未隐藏的按钮；任何一步失败都只是少读到几个。
fn read_visible(toolbar: HWND) -> Vec<TrayData> {
    let Some(count) = send(toolbar, TB_BUTTONCOUNT, 0, 0) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    unsafe {
        let pid = window_pid(toolbar.0 as isize as i64);
        let Ok(process) = OpenProcess(PROCESS_VM_OPERATION | PROCESS_VM_READ, false, pid) else {
            return found;
        };
        let remote = VirtualAllocEx(
            process,
            None,
            size_of::<TBBUTTON>(),
            MEM_COMMIT | MEM_RESERVE,
            PAGE_READWRITE,
        );
        if !remote.is_null() {
            let mut answered = true;
            for index in 0..count {
                // 超时的消息对方稍后仍会处理，那时还要往这块内存里写，不能释放。
                let Some(ok) = send(toolbar, TB_GETBUTTON, index, remote as isize) else {
                    answered = false;
                    break;
                };
                if ok == 0 {
                    continue;
                }
                let Some(button) = read::<TBBUTTON>(process, remote) else {
                    continue;
                };
                if u32::from(button.fsState) & TBSTATE_HIDDEN != 0 || button.dwData == 0 {
                    continue;
                }
                if let Some(data) = read::<TrayData>(process, button.dwData as *const c_void) {
                    found.push(data);
                }
            }
            if answered {
                let _ = VirtualFreeEx(process, remote, 0, MEM_RELEASE);
            }
        }
        let _ = CloseHandle(process);
    }
    found
}

/// 带超时的 `SendMessage`；对方没在限时内应答时为 `None`。
fn send(hwnd: HWND, message: u32, wparam: usize, lparam: isize) -> Option<usize> {
    let mut result = 0usize;
    let answered = unsafe {
        SendMessageTimeoutW(
            hwnd,
            message,
            WPARAM(wparam),
            LPARAM(lparam),
            SMTO_ABORTIFHUNG,
            MESSAGE_TIMEOUT_MS,
            Some(&mut result),
        )
    };
    (answered.0 != 0).then_some(result)
}

/// 从对方进程读一个值。`T` 须是任意位模式都合法的 C 结构。
unsafe fn read<T: Copy + Default>(process: HANDLE, address: *const c_void) -> Option<T> {
    let mut value = T::default();
    unsafe {
        ReadProcessMemory(
            process,
            address,
            (&raw mut value).cast(),
            size_of::<T>(),
            None,
        )
    }
    .ok()
    .map(|()| value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::Controls::{
        BTNS_BUTTON, ICC_BAR_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, TB_ADDBUTTONSW,
        TB_BUTTONSTRUCTSIZE, TBSTATE_ENABLED,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, SendMessageW, WINDOW_EX_STYLE, WS_POPUP,
    };

    /// 新系统上没有托盘工具栏可读，用一个自建的真工具栏验证读取的每一步。
    #[test]
    fn visible_buttons_are_read_from_a_real_toolbar() {
        unsafe {
            let icc = INITCOMMONCONTROLSEX {
                dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_BAR_CLASSES,
            };
            let _ = InitCommonControlsEx(&icc);
            let toolbar = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("ToolbarWindow32"),
                None,
                WS_POPUP,
                0,
                0,
                200,
                30,
                None,
                None,
                None,
                None,
            )
            .expect("创建工具栏失败");
            SendMessageW(
                toolbar,
                TB_BUTTONSTRUCTSIZE,
                Some(WPARAM(size_of::<TBBUTTON>())),
                None,
            );

            let data = [
                TrayData {
                    hwnd: 0x1234,
                    uid: 7,
                },
                TrayData {
                    hwnd: 0x5678,
                    uid: 8,
                },
                TrayData {
                    hwnd: 0x9abc,
                    uid: u32::MAX,
                },
            ];
            let button = |i: i32, state: u32, data: usize| TBBUTTON {
                idCommand: i,
                fsState: state as u8,
                fsStyle: BTNS_BUTTON as u8,
                dwData: data,
                ..Default::default()
            };
            let address = |i: usize| &raw const data[i] as usize;
            let buttons = [
                button(0, TBSTATE_ENABLED, address(0)),
                button(1, TBSTATE_ENABLED | TBSTATE_HIDDEN, address(1)),
                button(2, TBSTATE_ENABLED, 0),
                button(3, TBSTATE_ENABLED, address(2)),
            ];
            SendMessageW(
                toolbar,
                TB_ADDBUTTONSW,
                Some(WPARAM(buttons.len())),
                Some(LPARAM(buttons.as_ptr() as isize)),
            );

            let found: Vec<(isize, u32)> = read_visible(toolbar)
                .into_iter()
                .map(|d| (d.hwnd, d.uid))
                .collect();
            let _ = DestroyWindow(toolbar);
            assert_eq!(
                found,
                [(0x1234, 7), (0x9abc, u32::MAX)],
                "已隐藏的与没有附加数据的按钮应跳过"
            );
        }
    }
}
