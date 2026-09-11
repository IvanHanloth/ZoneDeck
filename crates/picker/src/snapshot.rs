//! 采集指定窗口的属性与其所属进程的信息。

use std::ffi::c_void;

use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MONITORINFOEXW, MonitorFromRect,
};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Threading::{
    IsWow64Process, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GW_OWNER, GWL_EXSTYLE, GWL_STYLE, GetAncestor, GetClassNameW, GetClientRect,
    GetParent, GetWindow, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed, WS_EX_LAYERED, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};
use windows::core::{BOOL, PWSTR};

/// 面板中的一行：分节标题，或「标签 + 值」。
pub enum Line {
    Section(String),
    Item(&'static str, String),
}

/// 一次采样的结果：顶层窗口的矩形，以及要展示的文本行。
pub struct Snapshot {
    /// 顶层窗口的屏幕矩形，高亮框与信息面板依此定位。
    pub rect: RECT,
    pub lines: Vec<Line>,
}

pub fn root_of(hwnd: HWND) -> HWND {
    unsafe { GetAncestor(hwnd, GA_ROOT) }
}

pub fn window_rect(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut r);
    }
    r
}

fn window_text(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        let read = GetWindowTextW(hwnd, &mut buf);
        if read <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..read as usize])
    }
}

fn class_name(hwnd: HWND) -> String {
    unsafe {
        let mut buf = [0u16; 256];
        let read = GetClassNameW(hwnd, &mut buf);
        if read <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..read as usize])
    }
}

fn handle_text(hwnd: HWND) -> String {
    let raw = hwnd.0 as isize;
    format!("0x{:08X}  ({raw})", raw as usize)
}

fn rect_text(r: RECT) -> String {
    format!(
        "({}, {}) - ({}, {})   {} x {}",
        r.left,
        r.top,
        r.right,
        r.bottom,
        r.right - r.left,
        r.bottom - r.top
    )
}

/// DWM 是否把窗口「隐去」（UWP 挂起、不在当前虚拟桌面等）；可见性判断绕不开它。
fn cloaked(hwnd: HWND) -> bool {
    let mut value: u32 = 0;
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&raw mut value).cast::<c_void>(),
            size_of::<u32>() as u32,
        )
        .is_ok()
            && value != 0
    }
}

fn state_text(hwnd: HWND, ex_style: u32) -> String {
    let mut parts: Vec<&str> = Vec::new();
    unsafe {
        parts.push(if IsWindowVisible(hwnd).as_bool() {
            "可见"
        } else {
            "隐藏"
        });
        if IsIconic(hwnd).as_bool() {
            parts.push("最小化");
        } else if IsZoomed(hwnd).as_bool() {
            parts.push("最大化");
        }
        if !IsWindowEnabled(hwnd).as_bool() {
            parts.push("禁用");
        }
    }
    if cloaked(hwnd) {
        parts.push("cloaked");
    }
    if ex_style & WS_EX_TOPMOST.0 != 0 {
        parts.push("置顶");
    }
    if ex_style & WS_EX_TOOLWINDOW.0 != 0 {
        parts.push("工具窗口");
    }
    if ex_style & WS_EX_LAYERED.0 != 0 {
        parts.push("分层");
    }
    if ex_style & WS_EX_TRANSPARENT.0 != 0 {
        parts.push("鼠标穿透");
    }
    parts.join(" / ")
}

fn dpi_text(hwnd: HWND) -> String {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 {
        return "未知".into();
    }
    format!("{dpi}  ({}%)", dpi * 100 / 96)
}

struct ProcessInfo {
    path: String,
    arch: String,
    elevated: String,
}

fn process_path(handle: HANDLE) -> String {
    unsafe {
        let mut buf = vec![0u16; 1024];
        let mut size = buf.len() as u32;
        match QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        ) {
            Ok(()) => String::from_utf16_lossy(&buf[..size as usize]),
            Err(_) => String::new(),
        }
    }
}

fn process_arch(handle: HANDLE) -> String {
    let mut wow = BOOL(0);
    unsafe {
        if IsWow64Process(handle, &mut wow).is_err() {
            return "未知".into();
        }
    }
    if wow.as_bool() {
        "32 位 (WOW64)".into()
    } else {
        "64 位 (原生)".into()
    }
}

/// 进程令牌是否已提升；拿不到令牌时返回「未知」。
fn process_elevated(handle: HANDLE) -> String {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(handle, TOKEN_QUERY, &mut token).is_err() {
            return "未知".into();
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut returned = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some((&raw mut elevation).cast::<c_void>()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        )
        .is_ok();
        let _ = CloseHandle(token);
        if !ok {
            return "未知".into();
        }
        if elevation.TokenIsElevated != 0 {
            "是（管理员）".into()
        } else {
            "否".into()
        }
    }
}

fn process_info(pid: u32) -> ProcessInfo {
    let denied = ProcessInfo {
        path: "<打不开进程，权限不足>".into(),
        arch: "未知".into(),
        elevated: "未知".into(),
    };
    if pid == 0 {
        return denied;
    }
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return denied;
        };
        let info = ProcessInfo {
            path: process_path(handle),
            arch: process_arch(handle),
            elevated: process_elevated(handle),
        };
        let _ = CloseHandle(handle);
        info
    }
}

fn file_name(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(path)
        .to_string()
}

/// 超长文本按字符截断，避免面板被超长标题 / 路径撑破。
fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    text.chars().take(max).collect::<String>() + "…"
}

fn or_else(text: String, fallback: &str) -> String {
    if text.trim().is_empty() {
        fallback.to_string()
    } else {
        text
    }
}

/// 汇总一个命中窗口的全部信息；`hit` 通常来自 `WindowFromPoint`。
pub fn collect(hit: HWND) -> Snapshot {
    let root = root_of(hit);
    let rect = window_rect(root);
    let mut client = RECT::default();
    unsafe {
        let _ = GetClientRect(root, &mut client);
    }

    let style = unsafe { GetWindowLongPtrW(root, GWL_STYLE) } as u32;
    let ex_style = unsafe { GetWindowLongPtrW(root, GWL_EXSTYLE) } as u32;

    let mut pid = 0u32;
    let tid = unsafe { GetWindowThreadProcessId(root, Some(&raw mut pid)) };
    let process = process_info(pid);

    let parent = unsafe { GetParent(root) }.unwrap_or_default();
    let owner = unsafe { GetWindow(root, GW_OWNER) }.unwrap_or_default();

    let mut lines = vec![
        Line::Section("窗口（顶层）".into()),
        Line::Item("HWND", handle_text(root)),
        Line::Item("标题", clip(&or_else(window_text(root), "<无标题>"), 400)),
        Line::Item("类名", or_else(class_name(root), "<无>")),
        Line::Item("矩形", rect_text(rect)),
        Line::Item(
            "客户区",
            format!(
                "{} x {}",
                client.right - client.left,
                client.bottom - client.top
            ),
        ),
        Line::Item("样式", format!("0x{style:08X}")),
        Line::Item("扩展样式", format!("0x{ex_style:08X}")),
        Line::Item("状态", state_text(root, ex_style)),
        Line::Item("DPI", dpi_text(root)),
    ];
    if !parent.is_invalid() || !owner.is_invalid() {
        let mut relation = Vec::new();
        if !parent.is_invalid() {
            relation.push(format!("父 0x{:08X}", parent.0 as isize as usize));
        }
        if !owner.is_invalid() {
            relation.push(format!("属主 0x{:08X}", owner.0 as isize as usize));
        }
        lines.push(Line::Item("归属", relation.join("   ")));
    }

    lines.push(Line::Section("进程".into()));
    lines.push(Line::Item("PID", format!("{pid}   (0x{pid:X})")));
    lines.push(Line::Item("线程 TID", format!("{tid}   (0x{tid:X})")));
    lines.push(Line::Item(
        "映像名",
        or_else(file_name(&process.path), "<未知>"),
    ));
    lines.push(Line::Item(
        "路径",
        clip(&or_else(process.path, "<未知>"), 400),
    ));
    lines.push(Line::Item("架构", process.arch));
    let target_elevated = process.elevated.clone();
    lines.push(Line::Item("已提升", process.elevated));

    if hit != root {
        lines.push(Line::Section("命中的子窗口".into()));
        lines.push(Line::Item("HWND", handle_text(hit)));
        lines.push(Line::Item("类名", or_else(class_name(hit), "<无>")));
        lines.push(Line::Item(
            "标题",
            clip(&or_else(window_text(hit), "<无标题>"), 400),
        ));
        lines.push(Line::Item("矩形", rect_text(window_rect(hit))));
    }

    monitor_lines(rect, &mut lines);
    zonedeck_lines(&target_elevated, &mut lines);

    Snapshot { rect, lines }
}

/// `MONITORINFOF_PRIMARY`：这版 windows crate 未导出该常量，按文档取值。
const MONITORINFOF_PRIMARY: u32 = 1;

/// 追加「显示器」一节：窗口落在哪块屏、那块屏多大、窗口在其中的相对位置。
///
/// 多显示器与缩放是隐藏 / 恢复出问题的高发区，用户报障时这几项最说明问题。
fn monitor_lines(rect: RECT, out: &mut Vec<Line>) {
    let mut mi = MONITORINFOEXW {
        monitorInfo: MONITORINFO {
            cbSize: size_of::<MONITORINFOEXW>() as u32,
            ..Default::default()
        },
        ..Default::default()
    };
    let ok = unsafe {
        let hmon = MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(hmon, (&raw mut mi).cast::<MONITORINFO>()).as_bool()
    };
    if !ok {
        return;
    }
    let m = mi.monitorInfo.rcMonitor;
    let work = mi.monitorInfo.rcWork;
    let primary = mi.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0;
    let name = String::from_utf16_lossy(&mi.szDevice)
        .trim_end_matches('\0')
        .to_string();

    out.push(Line::Section("显示器".into()));
    out.push(Line::Item(
        "设备",
        format!("{name}{}", if primary { "   (主显示器)" } else { "" }),
    ));
    out.push(Line::Item("屏幕矩形", rect_text(m)));
    out.push(Line::Item("工作区", rect_text(work)));
    out.push(Line::Item(
        "相对屏幕",
        format!(
            "左上偏移 ({}, {})   {}",
            rect.left - m.left,
            rect.top - m.top,
            coverage_text(rect, m)
        ),
    ));
    if !contained(rect, m) {
        out.push(Line::Item("跨屏", "窗口有部分落在这块屏之外".into()));
    }
}

/// 窗口占了这块屏多大比例；判断「几乎全屏」「小浮窗」一眼就够。
fn coverage_text(rect: RECT, monitor: RECT) -> String {
    let (mw, mh) = (monitor.right - monitor.left, monitor.bottom - monitor.top);
    if mw <= 0 || mh <= 0 {
        return String::new();
    }
    let w = (rect.right - rect.left).max(0);
    let h = (rect.bottom - rect.top).max(0);
    format!("占屏 {}% x {}%", w * 100 / mw, h * 100 / mh)
}

fn contained(inner: RECT, outer: RECT) -> bool {
    inner.left >= outer.left
        && inner.top >= outer.top
        && inner.right <= outer.right
        && inner.bottom <= outer.bottom
}

/// 追加「ZoneDeck」一节：本程序自身的处境，决定了它能不能操作这个窗口。
///
/// 「目标已提升而本程序没有」是隐藏失败最常见的原因，直接写在面板上，
/// 用户不必再去翻日志。
fn zonedeck_lines(target_elevated: &str, out: &mut Vec<Line>) {
    let self_elevated = zonedeck_platform::process::elevation::is_elevated();
    out.push(Line::Section("ZoneDeck".into()));
    out.push(Line::Item(
        "本程序已提升",
        if self_elevated { "是" } else { "否" }.into(),
    ));
    if target_elevated == "是" && !self_elevated {
        out.push(Line::Item(
            "提示",
            "目标以管理员运行而本程序没有，隐藏 / 冻结多半会失败；请以管理员重启核心".into(),
        ));
    }
    out.push(Line::Item("程序版本", zonedeck_common::APP_VERSION.into()));
}

/// 把一次采样摊平成纯文本，供复制到剪贴板后贴进反馈。
pub fn to_plain_text(snapshot: &Snapshot) -> String {
    let mut out = String::new();
    for line in &snapshot.lines {
        match line {
            Line::Section(title) => {
                if !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(&format!(
                    "[{title}]
"
                ));
            }
            Line::Item(label, value) => {
                out.push_str(&format!(
                    "{label}: {value}
"
                ));
            }
        }
    }
    out
}
