//! 按注册表里登记的图标标识定位图标（Win11 22H2 起）。
//!
//! 注册表只说明某程序用过哪些标识，拿它搭配该程序此刻的窗口，
//! 再逐个问任务栏是否真有这个图标。这份注册表没有公开文档，读不到就当没有。

use std::collections::{HashMap, HashSet};

use windows::Win32::Foundation::{ERROR_SUCCESS, HWND, LPARAM};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW,
    RegGetValueW, RegOpenKeyExW,
};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, FindWindowExW, HWND_MESSAGE};
use windows::core::{BOOL, PCWSTR, PWSTR, w};

use super::{AppIcon, IconId, Presence, presence, window_pid};
use crate::wide::to_wide_null;

const SETTINGS_KEY: PCWSTR = w!("Control Panel\\NotifyIconSettings");

/// 路径值的缓冲长度（字符）；放不下的条目跳过。
const PATH_CHARS: usize = 2048;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum KnownIcon {
    Uid(u32),
    Guid(String),
}

/// `names`（pid → 小写映像名）里各进程此刻显示着的图标。
pub(super) fn visible_icons(names: &HashMap<u32, String>) -> Vec<AppIcon> {
    let wanted: HashSet<&str> = names.values().map(String::as_str).collect();
    let known = known_icons(&wanted);
    if known.is_empty() {
        return Vec::new();
    }
    let mut icons = Vec::new();
    for (exe, keys) in &known {
        for key in keys {
            if let KnownIcon::Guid(guid) = key {
                push_visible(&mut icons, IconId::Guid(guid.clone()), exe, 0);
            }
        }
    }
    for (hwnd, pid) in windows_of(names) {
        let exe = &names[&pid];
        for key in known.get(exe).into_iter().flatten() {
            if let KnownIcon::Uid(uid) = key {
                push_visible(&mut icons, IconId::Window { hwnd, uid: *uid }, exe, pid);
            }
        }
    }
    icons
}

fn push_visible(icons: &mut Vec<AppIcon>, id: IconId, exe: &str, pid: u32) {
    if presence(&id) == Presence::Visible {
        icons.push(AppIcon {
            id,
            exe: exe.to_string(),
            pid,
        });
    }
}

/// 登记过的图标标识，按小写映像名归类，只收 `wanted` 里的。
///
/// 只比对文件名：登记的路径可能含已知文件夹 GUID，应用商店程序的路径还带版本号。
fn known_icons(wanted: &HashSet<&str>) -> HashMap<String, HashSet<KnownIcon>> {
    let mut map: HashMap<String, HashSet<KnownIcon>> = HashMap::new();
    unsafe {
        let mut root = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, SETTINGS_KEY, None, KEY_READ, &mut root)
            != ERROR_SUCCESS
        {
            return map;
        }
        for index in 0.. {
            let mut name = [0u16; 256];
            let mut len = name.len() as u32;
            let status = RegEnumKeyExW(
                root,
                index,
                Some(PWSTR(name.as_mut_ptr())),
                &mut len,
                None,
                None,
                None,
                None,
            );
            if status != ERROR_SUCCESS {
                break;
            }
            let subkey = PCWSTR(name.as_ptr());
            let Some(path) = read_string(root, subkey, "ExecutablePath") else {
                continue;
            };
            let exe = image_name(&path);
            if !wanted.contains(exe.as_str()) {
                continue;
            }
            let icon = match read_string(root, subkey, "IconGuid").filter(|s| !s.is_empty()) {
                Some(guid) => KnownIcon::Guid(guid),
                None => match read_dword(root, subkey, "UID") {
                    Some(uid) => KnownIcon::Uid(uid),
                    None => continue,
                },
            };
            map.entry(exe).or_default().insert(icon);
        }
        let _ = RegCloseKey(root);
    }
    map
}

/// 路径末段，转成小写。
fn image_name(path: &str) -> String {
    path.rsplit('\\').next().unwrap_or(path).to_lowercase()
}

fn read_string(root: HKEY, subkey: PCWSTR, value: &str) -> Option<String> {
    let value = to_wide_null(value);
    let mut buf = vec![0u16; PATH_CHARS];
    let mut size = (buf.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            root,
            subkey,
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    (status == ERROR_SUCCESS).then(|| {
        let chars = (size as usize / 2).saturating_sub(1);
        String::from_utf16_lossy(&buf[..chars])
    })
}

fn read_dword(root: HKEY, subkey: PCWSTR, value: &str) -> Option<u32> {
    let value = to_wide_null(value);
    let mut data = 0u32;
    let mut size = size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            root,
            subkey,
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut data).cast()),
            Some(&mut size),
        )
    };
    (status == ERROR_SUCCESS).then_some(data)
}

/// 这些进程的顶层窗口与纯消息窗口，`(窗口, pid)`。
/// 后者 `EnumWindows` 不会返回，但常被用来挂托盘图标。
fn windows_of(names: &HashMap<u32, String>) -> Vec<(i64, u32)> {
    unsafe extern "system" fn collect(hwnd: HWND, list: LPARAM) -> BOOL {
        let list = unsafe { &mut *(list.0 as *mut Vec<i64>) };
        list.push(hwnd.0 as isize as i64);
        true.into()
    }

    let mut hwnds: Vec<i64> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&raw mut hwnds as isize));
        let mut prev = None;
        while let Ok(hwnd) = FindWindowExW(Some(HWND_MESSAGE), prev, None, None) {
            hwnds.push(hwnd.0 as isize as i64);
            prev = Some(hwnd);
        }
    }
    hwnds
        .into_iter()
        .map(|hwnd| (hwnd, window_pid(hwnd)))
        .filter(|(_, pid)| names.contains_key(pid))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_file_name_of_a_registered_path_counts() {
        assert_eq!(
            image_name(r"{6D809377-6AF0-444B-8957-A3773F02200E}\WindowsApps\x_1.0\WeChat.EXE"),
            "wechat.exe"
        );
        assert_eq!(image_name("Solo.exe"), "solo.exe");
    }
}
