//! 其他程序的托盘图标：定位、隐藏与恢复。
//!
//! 隐藏用的是公开的 `Shell_NotifyIconW(NIM_MODIFY)` 加 `NIS_HIDDEN`，图标没有被删除，
//! 原程序照常更新它。难点在定位，系统没有枚举图标的接口，两条路各管一段：
//!
//! - [`registry`]：Win11 22H2 起托盘改为 XAML，没有控件可读，但注册表记着各程序用过的图标标识。
//! - [`toolbar`]：Win10 与早期 Win11 没有那份注册表，但托盘仍是标准工具栏控件。
//!
//! 两条都走一遍再合并，不按系统版本号判断。

mod reconcile;
mod registry;
mod toolbar;
mod worker;

use std::collections::{BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::{
    NIF_GUID, NIF_STATE, NIM_MODIFY, NIS_HIDDEN, NOTIFYICONDATAW, NOTIFYICONIDENTIFIER,
    Shell_NotifyIconGetRect, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
use windows::core::GUID;

pub use worker::AppIconWorker;

/// 记录文件名（与 config.json 同目录）；只在藏着图标时存在。
pub const APP_ICONS_FILE_NAME: &str = "tray_icons.json";

/// 资源管理器的托盘图标是音量、网络等系统图标，任何时候都不动。
const SHELL_EXE: &str = "explorer.exe";

/// 图标标识：注册时带了 GUID 的只认 GUID，其余认「窗口 + 编号」。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum IconId {
    Window { hwnd: i64, uid: u32 },
    Guid(String),
}

/// 一个找到的托盘图标。`exe` 为小写映像名。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct AppIcon {
    id: IconId,
    exe: String,
    /// 属主进程；GUID 图标查不到属主窗口，为 0。
    pid: u32,
}

/// 图标此刻在任务栏里的状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Presence {
    Missing,
    Visible,
    Hidden,
}

/// [`reconcile`] 对任务栏的要求；测试用假实现替换。
trait IconShell {
    /// `exes`（小写映像名）里各程序此刻显示着的图标。
    fn visible_icons(&self, exes: &BTreeSet<String>) -> Vec<AppIcon>;
    /// 设置图标的隐藏状态，返回任务栏是否接受。
    fn set_hidden(&self, id: &IconId, hidden: bool) -> bool;
    /// 图标的属主是否还是当初那个进程；句柄会被系统回收复用。
    fn owner_alive(&self, icon: &AppIcon) -> bool;
}

/// 真实的任务栏。
struct Taskbar;

impl IconShell for Taskbar {
    fn visible_icons(&self, exes: &BTreeSet<String>) -> Vec<AppIcon> {
        let self_pid = std::process::id();
        let names: HashMap<u32, String> = crate::process::freeze::process_names()
            .into_iter()
            .map(|(pid, name)| (pid, name.to_lowercase()))
            .filter(|(pid, name)| {
                *pid != self_pid && name != SHELL_EXE && exes.contains(name.as_str())
            })
            .collect();
        if names.is_empty() {
            return Vec::new();
        }
        let mut seen = HashSet::new();
        registry::visible_icons(&names)
            .into_iter()
            .chain(toolbar::visible_icons(&names))
            .filter(|icon| seen.insert(icon.id.clone()))
            .collect()
    }

    fn set_hidden(&self, id: &IconId, hidden: bool) -> bool {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            uFlags: NIF_STATE,
            dwStateMask: NIS_HIDDEN,
            ..Default::default()
        };
        if hidden {
            data.dwState = NIS_HIDDEN;
        }
        match id {
            IconId::Window { hwnd, uid } => {
                data.hWnd = to_hwnd(*hwnd);
                data.uID = *uid;
            }
            IconId::Guid(text) => {
                let Some(guid) = parse_guid(text) else {
                    return false;
                };
                data.uFlags |= NIF_GUID;
                data.guidItem = guid;
            }
        }
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.as_bool()
    }

    fn owner_alive(&self, icon: &AppIcon) -> bool {
        match icon.id {
            IconId::Window { hwnd, .. } => icon.pid != 0 && window_pid(hwnd) == icon.pid,
            IconId::Guid(_) => presence(&icon.id) != Presence::Missing,
        }
    }
}

/// 问任务栏图标当前的状态。
fn presence(id: &IconId) -> Presence {
    let mut ident = NOTIFYICONIDENTIFIER {
        cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
        ..Default::default()
    };
    match id {
        IconId::Window { hwnd, uid } => {
            ident.hWnd = to_hwnd(*hwnd);
            ident.uID = *uid;
        }
        IconId::Guid(text) => match parse_guid(text) {
            Some(guid) => ident.guidItem = guid,
            None => return Presence::Missing,
        },
    }
    // 图标存在但被隐藏时返回 S_FALSE，windows crate 视作成功，只能靠空矩形区分。
    match unsafe { Shell_NotifyIconGetRect(&ident) } {
        Err(_) => Presence::Missing,
        Ok(r) if r.left == r.right && r.top == r.bottom => Presence::Hidden,
        Ok(_) => Presence::Visible,
    }
}

fn to_hwnd(raw: i64) -> HWND {
    HWND(raw as isize as *mut std::ffi::c_void)
}

/// 窗口所属进程；窗口已销毁时为 0。
fn window_pid(hwnd: i64) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(to_hwnd(hwnd), Some(&mut pid)) };
    pid
}

/// 解析注册表里的 `{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}`。
fn parse_guid(text: &str) -> Option<GUID> {
    let hex: String = text
        .trim()
        .trim_matches(['{', '}'])
        .chars()
        .filter(|c| *c != '-')
        .collect();
    if hex.len() != 32 {
        return None;
    }
    u128::from_str_radix(&hex, 16).ok().map(GUID::from_u128)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_guids_are_parsed() {
        assert_eq!(
            parse_guid("{09F0353A-2EE2-A410-0801-79D150802F86}"),
            Some(GUID::from_u128(0x09F0353A_2EE2_A410_0801_79D150802F86))
        );
        assert_eq!(parse_guid("{09F0353A}"), None);
        assert_eq!(parse_guid(""), None);
    }

    #[test]
    fn an_icon_nobody_registered_is_missing() {
        assert_eq!(
            presence(&IconId::Window { hwnd: 0, uid: 1 }),
            Presence::Missing
        );
        assert_eq!(presence(&IconId::Guid("坏值".into())), Presence::Missing);
    }
}
