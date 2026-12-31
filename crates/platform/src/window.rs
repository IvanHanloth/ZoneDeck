use std::ffi::c_void;

use windows::Win32::Foundation::{CloseHandle, FILETIME, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromRect,
};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GWL_EXSTYLE, GetForegroundWindow, GetWindow, GetWindowLongPtrW,
    GetWindowPlacement, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, IsZoomed, SW_HIDE, SW_RESTORE,
    SW_SHOW, SW_SHOWMAXIMIZED, SW_SHOWMINNOACTIVE, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER,
    SetWindowPlacement, SetWindowPos, ShowWindow, WINDOWPLACEMENT, WS_EX_APPWINDOW,
};
use windows::core::{BOOL, PWSTR};
use zonedeck_common::{NO_TITLE, WindowInfo};

use crate::ui::guard_prompt::is_guard_prompt;
use zonedeck_domain::ports::{Frame, Placement, Restore, WindowManager};

const PATH_BUF_LEN: usize = 1024;

fn hwnd_from(raw: i64) -> HWND {
    HWND(raw as isize as *mut c_void)
}

fn hwnd_to_i64(hwnd: HWND) -> i64 {
    hwnd.0 as isize as i64
}

fn window_title(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return NO_TITLE.to_string();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let read = GetWindowTextW(hwnd, &mut buf);
        if read <= 0 {
            return NO_TITLE.to_string();
        }
        let title = String::from_utf16_lossy(&buf[..read as usize]);
        if title.is_empty() {
            NO_TITLE.to_string()
        } else {
            title
        }
    }
}

fn window_pid(hwnd: HWND) -> u32 {
    let mut pid: u32 = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid as *mut u32));
    }
    pid
}

pub fn process_path(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    unsafe {
        let handle = match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            Ok(h) => h,
            Err(_) => return String::new(),
        };
        let mut buf = vec![0u16; PATH_BUF_LEN];
        let mut size = buf.len() as u32;
        let result = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(handle);
        match result {
            Ok(()) => String::from_utf16_lossy(&buf[..size as usize]),
            Err(_) => String::new(),
        }
    }
}

/// FILETIME（1601 起 100ns）→ Unix 毫秒。
fn filetime_to_unix_ms(ft: FILETIME) -> i64 {
    const EPOCH_DIFF_100NS: i64 = 116_444_736_000_000_000;
    let raw = ((ft.dwHighDateTime as i64) << 32) | ft.dwLowDateTime as i64;
    (raw - EPOCH_DIFF_100NS) / 10_000
}

/// 进程创建时刻（Unix 毫秒）；打不开进程时返回 0。
pub fn process_start_time(pid: u32) -> i64 {
    if pid == 0 {
        return 0;
    }
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return 0;
        };
        let mut created = FILETIME::default();
        let mut exited = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        let result = GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user);
        let _ = CloseHandle(handle);
        match result {
            Ok(()) => filetime_to_unix_ms(created),
            Err(_) => 0,
        }
    }
}

fn process_name_from_path(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string()
}

/// 用系统进程快照补上 `OpenProcess` 拿不到的映像名。
/// 反作弊等会削掉自身进程对象的 DACL，查路径必被拒（如魔兽世界），
/// 但快照不需要进程句柄，仍能给出映像名，按文件名匹配的规则据此可用。
fn fill_missing_names(windows: &mut [WindowInfo]) {
    if !windows.iter().any(|w| w.process.is_empty() && w.pid != 0) {
        return;
    }
    let names = crate::process::freeze::process_names();
    for w in windows.iter_mut().filter(|w| w.process.is_empty()) {
        if let Some(name) = names.get(&w.pid) {
            w.process = name.clone();
        }
    }
}

/// 是否把该顶层窗口列入枚举结果；只挡掉归属于某个主窗口的附属窗口
/// （对话框、浮动工具栏等），它们多半没有标题，单独列出来也匹配不上，
/// 改由 [`WindowManager::owned_windows`] 跟着宿主一并带走。
///
/// 工具窗口（`WS_EX_TOOLWINDOW`）照常列出：桌面歌词、悬浮球一类的悬浮窗大多
/// 带这个样式，滤掉就再也匹配不到。
fn is_listable_window(ex_style: u32, has_owner: bool) -> bool {
    !has_owner || ex_style & WS_EX_APPWINDOW.0 != 0
}

/// 还原窗口形态前是否要先 `SW_SHOW`。
///
/// `SW_RESTORE` / `SW_SHOWMAXIMIZED` 能把隐藏中的窗口一步显示出来，但 Office
/// 应付不了这一步：从「隐藏 + 最小化」直接还原，Excel 会销毁承载功能区与状态栏的
/// `MsoCommandBar` 且不再重建，事后怎么显示都回不来。先 `SW_SHOW` 让它可见，
/// 再发形态命令即可。只改可见性的两个命令不受影响。
fn needs_show_before_restore(how: Restore, visible: bool) -> bool {
    !visible && matches!(how, Restore::Normal | Restore::Maximized)
}

/// 窗口的实际外框；最小化着的外框没有意义，返回 `None`。
fn window_frame(hwnd: HWND) -> Option<Frame> {
    let mut r = RECT::default();
    unsafe {
        if IsIconic(hwnd).as_bool() {
            return None;
        }
        GetWindowRect(hwnd, &mut r).ok()?;
    }
    Some(frame_from(r))
}

fn frame_from(r: RECT) -> Frame {
    Frame {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

/// 外框所在显示器的 `(整屏, 工作区)`。一台都不沾（显示器拔掉了）时，
/// `nearest` 为真取最近的一台，否则返回 `None`。
fn screen_of(frame: Frame, nearest: bool) -> Option<(Frame, Frame)> {
    let rect = RECT {
        left: frame.left,
        top: frame.top,
        right: frame.right,
        bottom: frame.bottom,
    };
    let fallback = if nearest {
        MONITOR_DEFAULTTONEAREST
    } else {
        MONITOR_DEFAULTTONULL
    };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        let monitor = MonitorFromRect(&rect, fallback);
        (!monitor.is_invalid() && GetMonitorInfoW(monitor, &mut info).as_bool())
            .then(|| (frame_from(info.rcMonitor), frame_from(info.rcWork)))
    }
}

/// 记录时窗口是不是就在普通形态的位置上，即既没贴靠也没最大化。
///
/// 普通形态的矩形是工作区坐标，与屏幕坐标差着任务栏占去的左、上边距；
/// 工具窗口例外，两者一致。
fn frame_is_normal_spot(frame: Frame, placement: &Placement) -> bool {
    let shifted_by = |dx: i32, dy: i32| {
        frame.left == placement.left + dx
            && frame.top == placement.top + dy
            && frame.right == placement.right + dx
            && frame.bottom == placement.bottom + dy
    };
    shifted_by(0, 0)
        || screen_of(frame, false)
            .is_some_and(|(all, work)| shifted_by(work.left - all.left, work.top - all.top))
}

/// 贴靠或最大化的窗口该摆回的外框；说不准时返回 `None`，交给系统按普通形态安排。
///
/// 屏幕与记录时一致就用原来的外框。变过的：最大化的按窗口如今该在的那块屏幕重新铺满
/// （旧尺寸会超出或填不满），贴靠的放弃。
fn frame_to_put_back(frame: Frame, recorded_work: Option<Frame>, maximized: bool) -> Option<Frame> {
    if recorded_work.is_some() && screen_of(frame, false).map(|(_, work)| work) == recorded_work {
        return Some(frame);
    }
    let old = recorded_work.filter(|_| maximized)?;
    let (_, new) = screen_of(frame, true)?;
    // 最大化的外框比工作区略大一圈（边框藏在屏外），这一圈照旧。
    Some(Frame {
        left: new.left + (frame.left - old.left),
        top: new.top + (frame.top - old.top),
        right: new.right + (frame.right - old.right),
        bottom: new.bottom + (frame.bottom - old.bottom),
    })
}

/// 把窗口搬到指定外框，不显示、不激活、不动前后次序。
fn move_to_frame(hwnd: HWND, frame: Frame) {
    // 跨到缩放不同的显示器时，窗口会按新缩放自行改一次大小，须再摆一遍。
    for _ in 0..2 {
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                None,
                frame.left,
                frame.top,
                frame.right - frame.left,
                frame.bottom - frame.top,
                SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE,
            );
        }
        if window_frame(hwnd) == Some(frame) {
            break;
        }
    }
}

/// 把 `roots` 展开为归属于它们的全部附属窗口，不含 `roots` 自身。
/// `pairs` 为 `(窗口, 它的 owner)`；逐层推进，覆盖「附属窗口自己又带附属窗口」。
fn expand_owned(pairs: &[(i64, i64)], roots: &[i64]) -> Vec<i64> {
    let mut hosts: std::collections::HashSet<i64> =
        roots.iter().copied().filter(|h| *h != 0).collect();
    let mut out: Vec<i64> = Vec::new();
    loop {
        let mut grew = false;
        for &(hwnd, owner) in pairs {
            if hwnd != 0 && hosts.contains(&owner) && hosts.insert(hwnd) {
                out.push(hwnd);
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    out
}

/// 收集可见顶层窗口的 `(窗口, 它的 owner)`；无 owner 的不收。
unsafe extern "system" fn owner_pair_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        if IsWindowVisible(hwnd).as_bool()
            && let Ok(owner) = GetWindow(hwnd, GW_OWNER)
            && !owner.is_invalid()
        {
            let sink = &mut *(lparam.0 as *mut Vec<(i64, i64)>);
            sink.push((hwnd_to_i64(hwnd), hwnd_to_i64(owner)));
        }
    }
    BOOL(1)
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // 密码输入框不得被规则、前台捎带、临时归属或恢复工具当成普通窗口藏掉。
    if is_guard_prompt(hwnd) {
        return BOOL(1);
    }
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let has_owner = GetWindow(hwnd, GW_OWNER).is_ok_and(|o| !o.is_invalid());
        if !is_listable_window(ex_style, has_owner) {
            return BOOL(1);
        }

        let sink = &mut *(lparam.0 as *mut Vec<WindowInfo>);
        let visible = IsWindowVisible(hwnd).as_bool();
        let title = window_title(hwnd);
        let pid = window_pid(hwnd);
        let path = process_path(pid);
        let process = process_name_from_path(&path);
        sink.push(
            WindowInfo::new(title, hwnd_to_i64(hwnd), process, pid, path).with_visibility(visible),
        );
    }
    BOOL(1)
}

/// 隐藏没生效时记一条警告，写明是谁的窗口、为什么藏不住。
///
/// 最常见的原因是权限：目标以管理员身份运行而本程序没有，系统（UIPI）会拒绝
/// 低权限进程操作高权限进程的窗口，且不报任何错。
fn log_hide_failure(hwnd: HWND) {
    use crate::process::elevation::{is_elevated, process_is_elevated};
    let pid = window_pid(hwnd);
    let mut process = process_name_from_path(&process_path(pid));
    if process.is_empty() {
        process = "未知进程".to_string();
    }
    let raw = hwnd_to_i64(hwnd);
    if is_elevated() {
        zonedeck_common::log_warn!(
            "隐藏未生效：{process}(pid={pid}, hwnd={raw}) 的窗口发出隐藏后仍然可见，可能是程序自己拒绝隐藏或受系统保护"
        );
        return;
    }
    match process_is_elevated(pid) {
        Some(true) => zonedeck_common::log_warn!(
            "隐藏失败，权限不足：{process}(pid={pid}, hwnd={raw}) 以管理员身份运行，而本程序是普通权限，系统不允许操作它的窗口。请以管理员身份重启后台服务，或在通用设置里开启「始终以管理员身份运行」"
        ),
        Some(false) => zonedeck_common::log_warn!(
            "隐藏未生效：{process}(pid={pid}, hwnd={raw}) 的窗口发出隐藏后仍然可见，可能是程序自己拒绝隐藏"
        ),
        None => zonedeck_common::log_warn!(
            "隐藏未生效：{process}(pid={pid}, hwnd={raw}) 的窗口发出隐藏后仍然可见，且查不到该进程的权限，多半是它的权限高于本程序。请以管理员身份重启后台服务，或在通用设置里开启「始终以管理员身份运行」"
        ),
    }
}

pub struct WindowsWindowManager;

impl WindowManager for WindowsWindowManager {
    fn enumerate(&self) -> Vec<WindowInfo> {
        let mut result: Vec<WindowInfo> = Vec::new();
        unsafe {
            let _ = EnumWindows(
                Some(enum_proc),
                LPARAM(&mut result as *mut Vec<WindowInfo> as isize),
            );
        }
        fill_missing_names(&mut result);
        result.sort_by(|a, b| a.title.cmp(&b.title));
        result
    }

    fn hide(&self, hwnd: i64) {
        let h = hwnd_from(hwnd);
        unsafe {
            let _ = ShowWindow(h, SW_HIDE);
            // ShowWindow 的返回值说明不了成败；发完还可见，就是没藏住。
            if IsWindowVisible(h).as_bool() {
                log_hide_failure(h);
            }
        }
    }

    fn show(&self, hwnd: i64) {
        unsafe {
            let _ = ShowWindow(hwnd_from(hwnd), SW_SHOW);
        }
    }

    fn minimize(&self, hwnd: i64) {
        unsafe {
            let _ = ShowWindow(hwnd_from(hwnd), SW_SHOWMINNOACTIVE);
        }
    }

    fn restore_mode(&self, hwnd: i64) -> Restore {
        unsafe {
            let hwnd = hwnd_from(hwnd);
            // 顺序要紧：最小化的最大化窗口两个判定都为真，应按最小化记。
            if IsIconic(hwnd).as_bool() {
                Restore::Minimized
            } else if IsZoomed(hwnd).as_bool() {
                Restore::Maximized
            } else {
                Restore::Normal
            }
        }
    }

    fn placement(&self, hwnd: i64) -> Option<Placement> {
        let mut wp = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        unsafe { GetWindowPlacement(hwnd_from(hwnd), &mut wp).ok()? };
        let r = wp.rcNormalPosition;
        let frame = window_frame(hwnd_from(hwnd));
        let p = Placement {
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
            frame,
            work: frame
                .and_then(|f| screen_of(f, false))
                .map(|(_, work)| work),
        };
        p.is_valid().then_some(p)
    }

    fn set_placement(&self, hwnd: i64, placement: Placement) {
        if !placement.is_valid() {
            return;
        }
        let mut wp = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        let h = hwnd_from(hwnd);
        let minimized = unsafe { IsIconic(h).as_bool() };
        // 贴靠与最大化的窗口照实际外框摆：改普通形态的矩形会让它们脱离原来的位置。
        if !minimized
            && let Some(frame) = placement.frame
            && !frame_is_normal_spot(frame, &placement)
            && let Some(frame) =
                frame_to_put_back(frame, placement.work, unsafe { IsZoomed(h).as_bool() })
        {
            move_to_frame(h, frame);
            return;
        }
        unsafe {
            // 先读回来：只改普通形态的矩形，免得把最大化 / 最小化状态一并按记录改掉。
            if GetWindowPlacement(h, &mut wp).is_err() {
                return;
            }
            // 读回来的 showCmd 从不是「隐藏」，原样写回会把窗口提前显示出来，还可能激活它。
            if !IsWindowVisible(h).as_bool() {
                wp.showCmd = SW_HIDE.0 as u32;
            } else if minimized {
                wp.showCmd = SW_SHOWMINNOACTIVE.0 as u32;
            }
            wp.rcNormalPosition = RECT {
                left: placement.left,
                top: placement.top,
                right: placement.right,
                bottom: placement.bottom,
            };
            // 与 [`move_to_frame`] 同理：跨到缩放不同的显示器时位置对了、大小却变了，须再摆一遍。
            for _ in 0..2 {
                let _ = SetWindowPlacement(h, &wp);
                if window_frame(h) == placement.frame {
                    break;
                }
            }
        }
    }

    fn restore(&self, hwnd: i64, how: Restore) {
        let cmd = match how {
            Restore::Skip => return,
            Restore::Show => SW_SHOW,
            Restore::Normal => SW_RESTORE,
            Restore::Maximized => SW_SHOWMAXIMIZED,
            Restore::Minimized => SW_SHOWMINNOACTIVE,
        };
        unsafe {
            let hwnd = hwnd_from(hwnd);
            if needs_show_before_restore(how, IsWindowVisible(hwnd).as_bool()) {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
            let _ = ShowWindow(hwnd, cmd);
        }
    }

    fn owned_windows(&self, owners: &[i64]) -> Vec<i64> {
        if owners.is_empty() {
            return Vec::new();
        }
        let mut pairs: Vec<(i64, i64)> = Vec::new();
        unsafe {
            let _ = EnumWindows(
                Some(owner_pair_proc),
                LPARAM(&mut pairs as *mut Vec<(i64, i64)> as isize),
            );
        }
        expand_owned(&pairs, owners)
    }

    fn is_visible(&self, hwnd: i64) -> bool {
        unsafe { IsWindowVisible(hwnd_from(hwnd)).as_bool() }
    }

    fn foreground(&self) -> i64 {
        let hwnd = unsafe { GetForegroundWindow() };
        // 枚举不到的前台窗口也会被「捎带前台窗口」带上，密码输入框须在这里一并排除。
        if is_guard_prompt(hwnd) {
            return 0;
        }
        hwnd_to_i64(hwnd)
    }

    fn release_held_keys(&self, hwnd: i64) {
        crate::input::release::release_held_keys(hwnd_from(hwnd));
    }

    fn is_window(&self, hwnd: i64) -> bool {
        unsafe { IsWindow(Some(hwnd_from(hwnd))).as_bool() }
    }

    fn window_pid(&self, hwnd: i64) -> u32 {
        window_pid(hwnd_from(hwnd))
    }

    fn process_path(&self, pid: u32) -> String {
        process_path(pid)
    }

    fn process_name(&self, pid: u32) -> String {
        let name = process_name_from_path(&process_path(pid));
        if !name.is_empty() || pid == 0 {
            return name;
        }
        crate::process::freeze::process_names()
            .remove(&pid)
            .unwrap_or_default()
    }

    fn window_title(&self, hwnd: i64) -> String {
        window_title(hwnd_from(hwnd))
    }

    fn process_start_time(&self, pid: u32) -> i64 {
        process_start_time(pid)
    }
}

/// DWM 是否把窗口「隐去」（UWP 挂起、不在当前虚拟桌面、输入法宿主等）。
/// 这类窗口 `IsWindowVisible` 为真，屏幕上却看不见。
pub fn is_cloaked(hwnd: i64) -> bool {
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    let mut value: u32 = 0;
    unsafe {
        DwmGetWindowAttribute(
            hwnd_from(hwnd),
            DWMWA_CLOAKED,
            (&raw mut value).cast::<c_void>(),
            size_of::<u32>() as u32,
        )
        .is_ok()
            && value != 0
    }
}

/// 桌面、任务栏与系统外壳的顶层窗口类名：它们从来不是用户意义上的「应用窗口」。
const SHELL_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
    "NotifyIconOverflowWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "XamlExplorerHostIslandWindow",
    "MultitaskingViewFrame",
    "ForegroundStaging",
    "Shell_InputSwitchTopLevelWindow",
];

/// 窗口类名；取不到时为空串。
pub fn class_name(hwnd: i64) -> String {
    use windows::Win32::UI::WindowsAndMessaging::GetClassNameW;
    let mut buf = [0u16; 256];
    let len = unsafe { GetClassNameW(hwnd_from(hwnd), &mut buf) };
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize])
}

/// 是不是桌面、任务栏等系统外壳窗口（按类名，外加桌面窗口与外壳窗口本身）。
pub fn is_shell_window(hwnd: i64) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetDesktopWindow, GetShellWindow};
    let h = hwnd_from(hwnd);
    if unsafe { h == GetDesktopWindow() || h == GetShellWindow() } {
        return true;
    }
    is_shell_class(&class_name(hwnd))
}

fn is_shell_class(class: &str) -> bool {
    SHELL_CLASSES.contains(&class)
}

/// 本平台的窗口管理实现。
pub fn manager() -> impl WindowManager {
    WindowsWindowManager
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_and_taskbar_classes_are_shell_windows() {
        for class in [
            "Progman",
            "WorkerW",
            "Shell_TrayWnd",
            "Windows.UI.Core.CoreWindow",
        ] {
            assert!(is_shell_class(class), "{class}");
        }
        for class in [
            "Notepad",
            "Chrome_WidgetWin_1",
            "ApplicationFrameWindow",
            "",
        ] {
            assert!(!is_shell_class(class), "{class}");
        }
    }

    #[test]
    fn process_name_extracts_basename() {
        assert_eq!(
            process_name_from_path("C:\\Windows\\notepad.exe"),
            "notepad.exe"
        );
        assert_eq!(process_name_from_path("D:\\a\\b\\WeChat.exe"), "WeChat.exe");
        assert_eq!(process_name_from_path(""), "");
    }

    #[test]
    fn hwnd_round_trips_through_i64() {
        let h = hwnd_from(123456);
        assert_eq!(hwnd_to_i64(h), 123456);
    }

    #[test]
    fn is_listable_window_keeps_tool_windows_and_drops_owned_ones() {
        const TOOL: u32 = windows::Win32::UI::WindowsAndMessaging::WS_EX_TOOLWINDOW.0;
        const APP: u32 = WS_EX_APPWINDOW.0;

        assert!(is_listable_window(0, false));
        assert!(is_listable_window(TOOL, false), "悬浮窗多为无主的工具窗口");
        assert!(!is_listable_window(0, true), "附属窗口跟着宿主走");
        assert!(!is_listable_window(TOOL, true));
        assert!(
            is_listable_window(APP, true),
            "自称应用窗口的附属窗口仍列出"
        );
    }

    #[test]
    fn expand_owned_walks_the_whole_ownership_chain() {
        // 10 是宿主；11 归属 10，12 归属 11；20 属于别的窗口。
        let pairs = [(11, 10), (12, 11), (20, 99)];
        let mut got = expand_owned(&pairs, &[10]);
        got.sort_unstable();
        assert_eq!(got, vec![11, 12], "多级归属应逐层展开，且不含宿主自身");

        assert!(
            expand_owned(&pairs, &[]).is_empty(),
            "没有宿主就没有附属窗口"
        );
        assert!(
            expand_owned(&pairs, &[0]).is_empty(),
            "owner 为 0 表示无归属，不得当成宿主"
        );
        assert_eq!(expand_owned(&pairs, &[99]), vec![20]);
    }

    #[test]
    fn hidden_windows_are_shown_before_their_shape_is_restored() {
        assert!(
            needs_show_before_restore(Restore::Normal, false),
            "隐藏中的窗口不得一步 SW_RESTORE：Office 会丢掉功能区"
        );
        assert!(needs_show_before_restore(Restore::Maximized, false));
        assert!(
            !needs_show_before_restore(Restore::Normal, true),
            "已经可见的窗口一步改形态即可"
        );
        assert!(!needs_show_before_restore(Restore::Maximized, true));
        assert!(
            !needs_show_before_restore(Restore::Show, false),
            "只改可见性，本身就是 SW_SHOW"
        );
        assert!(
            !needs_show_before_restore(Restore::Minimized, false),
            "保持最小化，不改形态"
        );
        assert!(!needs_show_before_restore(Restore::Skip, false));
    }

    use windows::Win32::UI::WindowsAndMessaging::{
        CW_USEDEFAULT, CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
    };
    use windows::core::w;

    #[test]
    fn window_show_hide_enumerate_round_trip() {
        unsafe {
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("Static"),
                w!("ZoneDeckTestWindow"),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                200,
                120,
                None,
                None,
                None,
                None,
            )
            .expect("创建测试窗口失败");

            let wm = WindowsWindowManager;
            let id = hwnd_to_i64(hwnd);

            assert!(!wm.is_visible(id), "新建窗口初始应不可见");

            wm.show(id);
            assert!(wm.is_visible(id), "显示后应可见");
            assert!(
                wm.enumerate().iter().any(|w| w.hwnd == id),
                "显示后应能枚举到测试窗口"
            );

            wm.hide(id);
            assert!(!wm.is_visible(id), "隐藏后应不可见");
            let hidden_entry = wm.enumerate().into_iter().find(|w| w.hwnd == id);
            assert!(
                hidden_entry.is_some(),
                "隐藏后仍应能枚举到窗口（供界面后台分组展示）"
            );
            assert!(
                !hidden_entry.unwrap().visible,
                "隐藏后枚举结果的 visible 应为 false"
            );

            let _ = DestroyWindow(hwnd);
        }
    }

    #[test]
    fn filetime_epoch_maps_to_zero() {
        let ft = FILETIME {
            dwLowDateTime: (116_444_736_000_000_000u64 & 0xFFFF_FFFF) as u32,
            dwHighDateTime: (116_444_736_000_000_000u64 >> 32) as u32,
        };
        assert_eq!(filetime_to_unix_ms(ft), 0);
    }

    #[test]
    fn dead_handle_and_pid_are_detected() {
        unsafe {
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("Static"),
                w!("ZoneDeckIdentityTestWindow"),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                100,
                80,
                None,
                None,
                None,
                None,
            )
            .expect("创建测试窗口失败");
            let wm = WindowsWindowManager;
            let id = hwnd_to_i64(hwnd);

            assert!(wm.is_window(id), "存活窗口应通过 IsWindow");
            assert_eq!(
                wm.window_pid(id),
                std::process::id(),
                "自建窗口应属于本进程"
            );

            let _ = DestroyWindow(hwnd);
            assert!(!wm.is_window(id), "销毁后句柄应判定失效");
            assert_eq!(wm.window_pid(id), 0, "失效句柄查不到 PID");
        }
    }

    #[test]
    fn own_process_start_time_is_recent_and_stable() {
        let wm = WindowsWindowManager;
        let t1 = wm.process_start_time(std::process::id());
        let t2 = wm.process_start_time(std::process::id());
        assert!(t1 > 0, "本进程创建时刻应可查询");
        assert_eq!(t1, t2, "同一进程两次查询应一致");
        assert_eq!(wm.process_start_time(0), 0, "PID 0 应返回 0");
        assert_eq!(wm.process_start_time(0xFFFF_FFF0), 0, "无效 PID 应返回 0");
    }

    /// 创建一个测试窗口并交给 `body`，收尾销毁。
    fn with_test_window(title: windows::core::PCWSTR, body: impl FnOnce(i64)) {
        with_window_of_class(w!("Static"), title, body);
    }

    unsafe extern "system" fn default_proc(
        hwnd: HWND,
        msg: u32,
        wparam: windows::Win32::Foundation::WPARAM,
        lparam: LPARAM,
    ) -> windows::Win32::Foundation::LRESULT {
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }

    /// 与 [`with_test_window`] 相同，但边框照常响应鼠标：`Static` 类的窗口贴靠不了。
    fn with_snappable_window(title: windows::core::PCWSTR, body: impl FnOnce(i64)) {
        use windows::Win32::UI::WindowsAndMessaging::{RegisterClassW, WNDCLASSW};
        let class = w!("ZoneDeckSnappableTestWindow");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(default_proc),
            lpszClassName: class,
            ..Default::default()
        };
        unsafe { RegisterClassW(&wc) };
        with_window_of_class(class, title, body);
    }

    fn with_window_of_class(
        class: windows::core::PCWSTR,
        title: windows::core::PCWSTR,
        body: impl FnOnce(i64),
    ) {
        unsafe {
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class,
                title,
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                300,
                200,
                None,
                None,
                None,
                None,
            )
            .expect("创建测试窗口失败");
            body(hwnd_to_i64(hwnd));
            let _ = DestroyWindow(hwnd);
        }
    }

    #[test]
    fn restore_mode_reports_the_three_window_shapes() {
        with_test_window(w!("ZoneDeckPlacementTestWindow"), |id| {
            let wm = WindowsWindowManager;
            wm.show(id);
            assert_eq!(wm.restore_mode(id), Restore::Normal, "普通窗口");

            unsafe {
                let _ = ShowWindow(hwnd_from(id), SW_SHOWMAXIMIZED);
            }
            assert_eq!(wm.restore_mode(id), Restore::Maximized, "最大化窗口");

            wm.minimize(id);
            assert_eq!(
                wm.restore_mode(id),
                Restore::Minimized,
                "最小化的最大化窗口应按最小化记，恢复时不该替它还原成最大化"
            );
        });
    }

    #[test]
    fn restore_brings_hidden_window_back_in_its_recorded_shape() {
        with_test_window(w!("ZoneDeckRestoreTestWindow"), |id| {
            let wm = WindowsWindowManager;

            // 普通窗口：最小化 + 隐藏后应能一步恢复。
            wm.show(id);
            wm.minimize(id);
            wm.hide(id);
            assert!(!wm.is_visible(id));
            wm.restore(id, Restore::Normal);
            assert!(wm.is_visible(id), "恢复后应可见");
            assert_eq!(wm.restore_mode(id), Restore::Normal, "应还原为普通大小");

            // 最大化窗口：恢复后仍是最大化。
            unsafe {
                let _ = ShowWindow(hwnd_from(id), SW_SHOWMAXIMIZED);
            }
            wm.minimize(id);
            wm.hide(id);
            wm.restore(id, Restore::Maximized);
            assert!(wm.is_visible(id));
            assert_eq!(wm.restore_mode(id), Restore::Maximized, "应还原为最大化");

            // 本就最小化的窗口：恢复后重新可见但保持最小化。
            wm.minimize(id);
            wm.hide(id);
            wm.restore(id, Restore::Minimized);
            assert!(wm.is_visible(id), "应重新可见");
            assert_eq!(
                wm.restore_mode(id),
                Restore::Minimized,
                "本就最小化的窗口不该被还原大小"
            );
        });
    }

    fn frame_of(id: i64) -> Frame {
        window_frame(hwnd_from(id)).expect("应能取到外框")
    }

    fn move_window(id: i64, left: i32, top: i32, width: i32, height: i32) {
        unsafe {
            SetWindowPos(
                hwnd_from(id),
                None,
                left,
                top,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
            .expect("移动测试窗口失败");
        }
    }

    /// 双击上边框让系统把窗口竖向铺满，得到一个真正贴靠着的窗口。
    fn snap_vertically(id: i64) {
        use windows::Win32::Foundation::WPARAM;
        use windows::Win32::UI::WindowsAndMessaging::{HTTOP, SendMessageW, WM_NCLBUTTONDBLCLK};
        let f = frame_of(id);
        let point = ((f.top + 2) << 16) | ((f.left + 100) & 0xFFFF);
        unsafe {
            SendMessageW(
                hwnd_from(id),
                WM_NCLBUTTONDBLCLK,
                Some(WPARAM(HTTOP as usize)),
                Some(LPARAM(point as isize)),
            );
        }
    }

    /// 藏起来再恢复，期间没被挪动：控制器据 `same_spot` 不去摆它，窗口须留在原地。
    #[test]
    fn a_snapped_or_maximized_window_counts_as_unmoved_while_hidden() {
        with_snappable_window(w!("ZoneDeckSnapTestWindow"), |id| {
            let wm = WindowsWindowManager;
            wm.show(id);
            move_window(id, 200, 200, 400, 300);
            snap_vertically(id);
            for shape in ["贴靠", "最大化"] {
                if shape == "最大化" {
                    unsafe {
                        let _ = ShowWindow(hwnd_from(id), SW_SHOWMAXIMIZED);
                    }
                }
                let before = wm.placement(id).unwrap();
                assert!(
                    !frame_is_normal_spot(before.frame.unwrap(), &before),
                    "没能进入{shape}"
                );
                wm.hide(id);
                assert!(wm.placement(id).unwrap().same_spot(&before), "{shape}");
                wm.restore(id, Restore::Show);
                assert_eq!(Some(frame_of(id)), before.frame, "{shape}");
            }
        });
    }

    /// 跨到缩放不同的显示器时，窗口一挪过去就按新缩放改大小；摆回来的仍须是原来的大小。
    #[test]
    fn a_window_that_rescales_itself_still_gets_its_size_back() {
        use windows::Win32::UI::WindowsAndMessaging::{
            DefWindowProcW, RegisterClassW, WM_WINDOWPOSCHANGED, WNDCLASSW,
        };
        thread_local!(static RESCALE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

        /// 单屏上没有真的缩放变化，由窗口在下一次被挪动时自己放大一次来代替。
        unsafe extern "system" fn rescaling_proc(
            hwnd: HWND,
            msg: u32,
            wparam: windows::Win32::Foundation::WPARAM,
            lparam: LPARAM,
        ) -> windows::Win32::Foundation::LRESULT {
            if msg == WM_WINDOWPOSCHANGED && RESCALE.replace(false) {
                move_window(hwnd_to_i64(hwnd), 200, 200, 600, 450);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }

        let class = w!("ZoneDeckRescalingTestWindow");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(rescaling_proc),
            lpszClassName: class,
            ..Default::default()
        };
        unsafe { RegisterClassW(&wc) };
        with_window_of_class(class, w!("ZoneDeckRescalingTest"), |id| {
            let wm = WindowsWindowManager;
            wm.show(id);
            move_window(id, 200, 200, 400, 300);
            let before = wm.placement(id).unwrap();
            wm.hide(id);
            move_window(id, 500, 400, 400, 300);

            RESCALE.set(true);
            wm.set_placement(id, before);
            assert!(!RESCALE.get(), "窗口应已自行改过一次大小");
            assert_eq!(Some(frame_of(id)), before.frame);
            assert!(!wm.is_visible(id), "不提前显示");
        });
    }

    /// 藏着期间真被挪走的，摆回实际外框而不是普通形态的位置，且不提前显示。
    #[test]
    fn a_moved_window_goes_back_to_its_real_frame_without_showing() {
        with_test_window(w!("ZoneDeckMovedTestWindow"), |id| {
            let wm = WindowsWindowManager;
            wm.show(id);
            move_window(id, 200, 200, 400, 300);

            // 普通窗口。
            let normal = wm.placement(id).unwrap();
            wm.hide(id);
            move_window(id, 20, 30, 250, 180);
            assert!(!wm.placement(id).unwrap().same_spot(&normal));
            wm.set_placement(id, normal);
            assert!(!wm.is_visible(id), "摆位置不得把窗口显示出来");
            assert_eq!(Some(frame_of(id)), normal.frame);

            // 最大化窗口：普通形态的矩形与实际外框不同。
            unsafe {
                let _ = ShowWindow(hwnd_from(id), SW_SHOWMAXIMIZED);
            }
            let maximized = wm.placement(id).unwrap();
            assert!(!frame_is_normal_spot(maximized.frame.unwrap(), &maximized));
            wm.hide(id);
            move_window(id, 60, 60, 500, 400);
            wm.set_placement(id, maximized);
            assert!(!wm.is_visible(id));
            assert_eq!(Some(frame_of(id)), maximized.frame);
            assert_eq!(wm.restore_mode(id), Restore::Maximized, "仍是最大化");
        });
    }

    /// 屏幕变过：最大化的按现在的屏幕铺满，不留在旧尺寸；最小化着的只改记录，不提前显示。
    #[test]
    fn a_maximized_window_refills_a_changed_screen() {
        with_test_window(w!("ZoneDeckResizedScreenTestWindow"), |id| {
            let wm = WindowsWindowManager;
            unsafe {
                let _ = ShowWindow(hwnd_from(id), SW_SHOWMAXIMIZED);
            }
            let proper = wm.placement(id).unwrap();
            wm.hide(id);
            // 假装记录时屏幕小一圈，窗口也还是那时的尺寸。
            let shrink = |f: Frame| Frame {
                right: f.right - 300,
                bottom: f.bottom - 200,
                ..f
            };
            let recorded = Placement {
                frame: proper.frame.map(shrink),
                work: proper.work.map(shrink),
                ..proper
            };
            let f = recorded.frame.unwrap();
            move_window(id, f.left, f.top, f.right - f.left, f.bottom - f.top);
            assert!(!wm.placement(id).unwrap().same_spot(&recorded));
            wm.set_placement(id, recorded);
            assert!(!wm.is_visible(id));
            assert_eq!(Some(frame_of(id)), proper.frame);
        });
    }

    #[test]
    fn repositioning_a_minimized_hidden_window_does_not_show_it() {
        with_test_window(w!("ZoneDeckMinimizedMoveTestWindow"), |id| {
            let wm = WindowsWindowManager;
            wm.minimize(id);
            wm.hide(id);
            let target = Placement {
                left: 50,
                top: 60,
                right: 450,
                bottom: 360,
                ..Placement::default()
            };
            wm.set_placement(id, target);
            assert!(!wm.is_visible(id));
            assert_eq!(wm.restore_mode(id), Restore::Minimized);
            assert!(wm.placement(id).unwrap().same_spot(&target));
        });
    }

    /// 贴靠时那台显示器已经不在：不往看不见的地方摆，交给系统按普通形态安排。
    #[test]
    fn a_window_is_not_moved_onto_a_missing_monitor() {
        with_test_window(w!("ZoneDeckLostMonitorTestWindow"), |id| {
            let wm = WindowsWindowManager;
            move_window(id, 200, 200, 400, 300);
            let gone = Frame {
                left: 90_000,
                top: 90_000,
                right: 90_800,
                bottom: 90_600,
            };
            let recorded = Placement {
                left: 10,
                top: 10,
                right: 300,
                bottom: 300,
                frame: Some(gone),
                work: Some(gone),
            };
            wm.set_placement(id, recorded);
            assert!(
                screen_of(frame_of(id), false).is_some(),
                "须落在看得见的地方"
            );
        });
    }

    #[test]
    fn restore_skip_leaves_the_window_alone() {
        with_test_window(w!("ZoneDeckSkipTestWindow"), |id| {
            let wm = WindowsWindowManager;
            wm.hide(id);
            wm.restore(id, Restore::Skip);
            assert!(
                !wm.is_visible(id),
                "本程序没让它可见，恢复时也不得把它弹出来"
            );
        });
    }
}
