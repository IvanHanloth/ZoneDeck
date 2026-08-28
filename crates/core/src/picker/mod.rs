//! 窗口拾取：鼠标指到哪个窗口就高亮哪个，并在那个窗口上浮出它的信息。
//!
//! 两种用法共用同一套覆盖层与交互：
//!
//! * [`PickMode::Bind`] —— 绑定用。面板只给图标、标题、进程名，点一下就选定并退出。
//! * [`PickMode::Inspect`] —— 调试用。面板铺开全部属性（窗口、进程、显示器、
//!   ZoneDeck 自身处境），点一下是锁定而非退出，锁定后可按 C 把内容复制走。
//!
//! 高亮层是鼠标穿透的分层窗口，命中测试直接落到底下的窗口上。选定的那一下左键
//! 由一个临时的低级鼠标钩子吞掉——拾取是「选窗口」，不该顺带点进目标程序里去。

pub mod info;

use std::cell::Cell;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET,
    DEFAULT_QUALITY, DeleteObject, EndPaint, FF_DONTCARE, FW_BOLD, FW_NORMAL, FillRect, GetDC,
    GetTextExtentPoint32W, HDC, HFONT, InvalidateRect, OUT_DEFAULT_PRECIS, PAINTSTRUCT, ReleaseDC,
    SelectObject, SetBkMode, SetTextColor, TRANSPARENT, TextOutW, VARIABLE_PITCH,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, DrawIconEx,
    GA_ROOT, GWLP_USERDATA, GetAncestor, GetCursorPos, GetWindowLongPtrW, GetWindowRect, HHOOK,
    HICON, IDC_ARROW, LWA_ALPHA, LWA_COLORKEY, LoadCursorW, MSG, PM_REMOVE, PeekMessageW,
    RegisterClassW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SetLayeredWindowAttributes,
    SetWindowLongPtrW, SetWindowPos, SetWindowsHookExW, ShowWindow, TranslateMessage,
    UnhookWindowsHookEx, WH_MOUSE_LL, WINDOW_EX_STYLE, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_PAINT,
    WM_RBUTTONDOWN, WM_RBUTTONUP, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP, WindowFromPoint,
};
use windows::core::{PCWSTR, w};

use crate::logging;
use info::Line;

/// 拾取的用途。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickMode {
    /// 绑定：面板从简，点一下就选定退出。
    Bind,
    /// 调试：面板铺开全部信息，点一下是锁定，可复制，ESC 才退出。
    Inspect,
}

/// 高亮框线宽（像素）。
const BORDER: i32 = 4;
/// 高亮框颜色（COLORREF 为 0x00BBGGRR），取品牌翡翠的亮色调。
const HIGHLIGHT: COLORREF = COLORREF(0x0099_D334);
/// 锁定后换个颜色，一眼看出「这一帧被冻住了」。
const HIGHLIGHT_LOCKED: COLORREF = COLORREF(0x0000_A5FF);
/// 色键：填这个色的像素变全透明，露出底下的真实窗口。
const COLOR_KEY: COLORREF = COLORREF(0x00FF_00FF);
/// 面板底色与文字色。
const PANEL_BG: COLORREF = COLORREF(0x0020_1A18);
const PANEL_FG: COLORREF = COLORREF(0x00F0_F0F0);
const PANEL_LABEL: COLORREF = COLORREF(0x00A0_A0A0);
/// 覆盖层整体不透明度：留一点透明，好确认底下压住的是哪个窗口。
const OVERLAY_ALPHA: u8 = 236;
/// 面板内边距与行距。
const PAD: i32 = 12;
const GAP: i32 = 6;
/// 绑定模式的图标边长。
const ICON_PX: i32 = 32;
/// 轮询间隔（毫秒）：跟手即可，不必逐帧。
const POLL_MS: u64 = 16;

thread_local! {
    /// 鼠标钩子记下的这一次交互结果。
    static CLICKED: Cell<bool> = const { Cell::new(false) };
    static CANCELLED: Cell<bool> = const { Cell::new(false) };
}

/// 某个窗口能不能作为拾取目标。
///
/// 高亮层自己当然不算；`excluded` 用来排除桌面与任务栏这类壳窗口——
/// 把它们绑进隐藏列表只会把整个桌面藏掉。
pub(crate) fn is_pickable(root: i64, overlay: i64, excluded: &[i64]) -> bool {
    root != 0 && root != overlay && !excluded.contains(&root)
}

/// 面板里的一行：左边标签、右边值；标签为空即整行铺开（标题与提示行）。
struct PanelLine {
    label: String,
    value: String,
    /// 分节标题用粗体，且上方留一行间距。
    section: bool,
}

/// 覆盖层的绘制状态，挂在窗口的 `GWLP_USERDATA` 上。
struct PaintState {
    /// 高亮框相对覆盖层左上角的位置。
    frame: RECT,
    /// 面板相对覆盖层左上角的位置。
    panel: RECT,
    lines: Vec<PanelLine>,
    icon: Option<HICON>,
    /// 标签列宽，值从这里起画。
    label_w: i32,
    font: HFONT,
    font_bold: HFONT,
    line_h: i32,
    locked: bool,
}

/// 让用户用鼠标指定一个窗口，返回它的句柄。
///
/// [`PickMode::Bind`] 下点击即选定并返回；[`PickMode::Inspect`] 下点击只是锁定，
/// 始终以 ESC / 右键结束，返回 `None`。阻塞调用，自带消息循环。
pub fn pick_window(mode: PickMode) -> Option<i64> {
    CLICKED.with(|c| c.set(false));
    CANCELLED.with(|c| c.set(false));

    let overlay = create_overlay()?;
    let hook = install_mouse_hook();
    if hook.is_none() {
        // 钩子装不上也能用，只是选定的那一下会传给目标程序。
        logging::debug("窗口拾取：鼠标钩子安装失败，选定时的左键会传给目标程序");
    }

    let excluded = shell_windows();
    let result = run_loop(overlay, mode, &excluded);

    unsafe {
        if let Some(h) = hook {
            let _ = UnhookWindowsHookEx(h);
        }
        let _ = DestroyWindow(overlay);
    }
    result
}

/// 拾取主循环：跟随鼠标挪高亮框与面板，等一个选定 / 锁定 / 取消。
fn run_loop(overlay: HWND, mode: PickMode, excluded: &[i64]) -> Option<i64> {
    let mut target: i64 = 0;
    let mut locked = false;
    let mut copied_at: u64 = 0;
    let mut tick: u64 = 0;

    loop {
        pump_messages();
        tick += 1;

        if CANCELLED.with(|c| c.get()) || escape_pressed() {
            return None;
        }

        // 锁定期间停止跟随，好让用户把鼠标移开去读面板。
        if !locked {
            let root = root_of(window_under_cursor());
            let next = if is_pickable(root, overlay.0 as i64, excluded) {
                root
            } else {
                0
            };
            // 目标没变也要隔一阵重采一次，跟上标题与尺寸的变化。
            if next != target || tick % 30 == 0 {
                target = next;
                render(overlay, target, mode, locked, false);
            }
        }

        if CLICKED.with(|c| c.replace(false)) && target != 0 {
            match mode {
                PickMode::Bind => return Some(target),
                PickMode::Inspect => {
                    locked = !locked;
                    render(overlay, target, mode, locked, false);
                }
            }
        }

        // 调试模式：锁定后按 C 把整份信息复制走。
        if mode == PickMode::Inspect
            && locked
            && target != 0
            && copy_pressed()
            && tick > copied_at + 20
        {
            copied_at = tick;
            let text = info::to_plain_text(&info::collect(HWND(target as *mut _)));
            let ok = set_clipboard_text(&text);
            logging::debug(if ok {
                "窗口拾取：信息已复制到剪贴板"
            } else {
                "窗口拾取：复制到剪贴板失败"
            });
            render(overlay, target, mode, locked, ok);
        }

        std::thread::sleep(std::time::Duration::from_millis(POLL_MS));
    }
}

/// 采样目标窗口、算好版面、把覆盖层挪到位并重画。
fn render(overlay: HWND, target: i64, mode: PickMode, locked: bool, copied: bool) {
    unsafe {
        let Some(state) = paint_state(overlay) else {
            return;
        };
        if target == 0 {
            state.lines.clear();
            release_icon(state);
            let _ = SetWindowPos(overlay, None, -32000, -32000, 0, 0, SWP_NOACTIVATE);
            return;
        }

        let hwnd = HWND(target as *mut _);
        let snapshot = info::collect(hwnd);
        let frame = snapshot.rect;

        release_icon(state);
        state.lines = match mode {
            PickMode::Bind => {
                state.icon = brief_icon(&snapshot);
                brief_lines(&snapshot, copied)
            }
            PickMode::Inspect => {
                state.icon = None;
                inspect_lines(&snapshot, locked, copied)
            }
        };
        state.locked = locked;

        let (panel_w, panel_h, label_w) = measure(state, mode);
        state.label_w = label_w;
        let panel = place_panel(frame, panel_w, panel_h);

        // 覆盖层要同时罩住高亮框与面板：面板可能被挤到窗口外面去。
        let union = RECT {
            left: frame.left.min(panel.left),
            top: frame.top.min(panel.top),
            right: frame.right.max(panel.right),
            bottom: frame.bottom.max(panel.bottom),
        };
        state.frame = offset(frame, union.left, union.top);
        state.panel = offset(panel, union.left, union.top);

        let _ = SetWindowPos(
            overlay,
            Some(HWND(-1isize as *mut _)), // HWND_TOPMOST：始终压在目标之上
            union.left,
            union.top,
            (union.right - union.left).max(1),
            (union.bottom - union.top).max(1),
            SWP_NOACTIVATE,
        );
        let _ = InvalidateRect(Some(overlay), None, true);
    }
}

fn offset(r: RECT, dx: i32, dy: i32) -> RECT {
    RECT {
        left: r.left - dx,
        top: r.top - dy,
        right: r.right - dx,
        bottom: r.bottom - dy,
    }
}

/// 绑定模式的面板内容：标题、进程名，外加一行操作提示。
fn brief_lines(snapshot: &info::Snapshot, _copied: bool) -> Vec<PanelLine> {
    let title = find_item(snapshot, "标题").unwrap_or_else(|| "<无标题>".into());
    let image = find_item(snapshot, "映像名").unwrap_or_else(|| "<未知>".into());
    vec![
        PanelLine {
            label: String::new(),
            value: title,
            section: true,
        },
        PanelLine {
            label: String::new(),
            value: image,
            section: false,
        },
        PanelLine {
            label: String::new(),
            value: "左键绑定 · ESC / 右键取消".into(),
            section: false,
        },
    ]
}

/// 调试模式的面板内容：采样到的全部行，加一行状态与操作提示。
fn inspect_lines(snapshot: &info::Snapshot, locked: bool, copied: bool) -> Vec<PanelLine> {
    let mut out: Vec<PanelLine> = snapshot
        .lines
        .iter()
        .map(|l| match l {
            Line::Section(title) => PanelLine {
                label: String::new(),
                value: title.clone(),
                section: true,
            },
            Line::Item(label, value) => PanelLine {
                label: (*label).to_string(),
                value: value.clone(),
                section: false,
            },
        })
        .collect();
    let hint = if copied {
        "已复制到剪贴板 · 左键解锁 · ESC 退出"
    } else if locked {
        "已锁定 · 按 C 复制全部信息 · 左键解锁 · ESC 退出"
    } else {
        "左键锁定当前窗口 · ESC / 右键退出"
    };
    out.push(PanelLine {
        label: String::new(),
        value: hint.into(),
        section: true,
    });
    out
}

fn find_item(snapshot: &info::Snapshot, label: &str) -> Option<String> {
    snapshot.lines.iter().find_map(|l| match l {
        Line::Item(name, value) if *name == label => Some(value.clone()),
        _ => None,
    })
}

/// 取目标进程可执行文件的图标，用于绑定模式的面板。
fn brief_icon(snapshot: &info::Snapshot) -> Option<HICON> {
    let path = find_item(snapshot, "路径")?;
    if path.starts_with('<') {
        return None;
    }
    load_icon(&path)
}

fn load_icon(path: &str) -> Option<HICON> {
    use windows::Win32::UI::Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW};
    unsafe {
        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        let mut fi = SHFILEINFOW::default();
        let ok = SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            Default::default(),
            Some(&mut fi),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        (ok != 0 && !fi.hIcon.is_invalid()).then_some(fi.hIcon)
    }
}

fn release_icon(state: &mut PaintState) {
    if let Some(icon) = state.icon.take() {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::DestroyIcon(icon);
        }
    }
}

/// 量出面板尺寸与标签列宽。
fn measure(state: &PaintState, mode: PickMode) -> (i32, i32, i32) {
    unsafe {
        let hdc = GetDC(None);
        let old = SelectObject(hdc, state.font.into());

        let mut label_w = 0;
        let mut value_w = 0;
        let mut height = PAD * 2;
        for (i, line) in state.lines.iter().enumerate() {
            if line.section && i > 0 {
                height += GAP;
            }
            height += state.line_h;
            if !line.label.is_empty() {
                label_w = label_w.max(text_width(hdc, &line.label));
            }
            value_w = value_w.max(text_width(hdc, &line.value));
        }
        if label_w > 0 {
            label_w += GAP * 2;
        }

        let icon_w = if mode == PickMode::Bind && state.icon.is_some() {
            ICON_PX + GAP * 2
        } else {
            0
        };
        let width = PAD * 2 + icon_w + label_w + value_w;
        let height = height.max(if icon_w > 0 { ICON_PX + PAD * 2 } else { 0 });

        SelectObject(hdc, old);
        ReleaseDC(None, hdc);
        (width, height, label_w)
    }
}

fn text_width(hdc: HDC, text: &str) -> i32 {
    unsafe {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut size = windows::Win32::Foundation::SIZE::default();
        let _ = GetTextExtentPoint32W(hdc, &wide, &mut size);
        size.cx
    }
}

/// 面板优先摆在目标窗口内部左上角；装不下就贴到窗口外侧，最后夹回屏幕内。
fn place_panel(frame: RECT, w: i32, h: i32) -> RECT {
    let (mut x, mut y) = (frame.left + PAD, frame.top + PAD);
    if frame.right - frame.left < w + PAD * 2 || frame.bottom - frame.top < h + PAD * 2 {
        // 窗口太小塞不下，摆到它下方；再不行就贴着上边。
        y = frame.bottom + GAP;
        x = frame.left;
    }
    let (sw, sh) = screen_size();
    x = x.min(sw - w).max(0);
    y = y.min(sh - h).max(0);
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}

fn screen_size() -> (i32, i32) {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    };
    unsafe {
        let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        (if w > 0 { w } else { 1920 }, if h > 0 { h } else { 1080 })
    }
}

/// 处理本线程排队的消息；低级鼠标钩子要靠它才回得来。
fn pump_messages() {
    unsafe {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn escape_pressed() -> bool {
    unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) < 0 }
}

/// 调试模式的复制键。
fn copy_pressed() -> bool {
    unsafe { GetAsyncKeyState(b'C' as i32) < 0 }
}

fn window_under_cursor() -> i64 {
    unsafe {
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_err() {
            return 0;
        }
        WindowFromPoint(pt).0 as i64
    }
}

/// 命中的多半是子控件，往上找到顶层窗口才是要绑的那个。
fn root_of(hwnd: i64) -> i64 {
    if hwnd == 0 {
        return 0;
    }
    unsafe { GetAncestor(HWND(hwnd as *mut _), GA_ROOT).0 as i64 }
}

/// 桌面与任务栏：拾取时必须排除，否则一绑就是整个桌面。
fn shell_windows() -> Vec<i64> {
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{
            FindWindowW, GetDesktopWindow, GetShellWindow,
        };
        let mut out = vec![GetDesktopWindow().0 as i64, GetShellWindow().0 as i64];
        for class in [w!("Shell_TrayWnd"), w!("Progman"), w!("WorkerW")] {
            if let Ok(h) = FindWindowW(class, PCWSTR::null()) {
                out.push(h.0 as i64);
            }
        }
        out.retain(|h| *h != 0);
        out
    }
}

/// 把文本放进剪贴板（CF_UNICODETEXT）。
fn set_clipboard_text(text: &str) -> bool {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};

    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        if OpenClipboard(None).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let bytes = wide.len() * 2;
        let Ok(mem) = GlobalAlloc(GMEM_MOVEABLE, bytes) else {
            let _ = CloseClipboard();
            return false;
        };
        let dst = GlobalLock(mem);
        if dst.is_null() {
            let _ = CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), dst.cast::<u16>(), wide.len());
        let _ = GlobalUnlock(mem);
        // 交给剪贴板之后内存归系统所有，不能再自己释放。
        const CF_UNICODETEXT: u32 = 13;
        let ok = SetClipboardData(CF_UNICODETEXT, Some(HANDLE(mem.0))).is_ok();
        let _ = CloseClipboard();
        ok
    }
}

/// 把高亮框套到目标窗口上；目标为 0 时把整层挪出屏幕藏起来。
fn create_overlay() -> Option<HWND> {
    unsafe {
        let hinstance = GetModuleHandleW(PCWSTR::null()).ok()?;
        let class_name = w!("ZoneDeckPickerOverlay");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(overlay_wndproc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(
                WS_EX_LAYERED.0
                    | WS_EX_TRANSPARENT.0 // 鼠标穿透，命中测试才落到底下的窗口
                    | WS_EX_TOOLWINDOW.0
                    | WS_EX_TOPMOST.0
                    | WS_EX_NOACTIVATE.0,
            ),
            class_name,
            w!("ZoneDeck"),
            WS_POPUP,
            -32000,
            -32000,
            0,
            0,
            None,
            None,
            Some(hinstance.into()),
            None,
        )
        .ok()?;

        let px = 13;
        let state = Box::new(PaintState {
            frame: RECT::default(),
            panel: RECT::default(),
            lines: Vec::new(),
            icon: None,
            label_w: 0,
            font: make_font(px, false),
            font_bold: make_font(px + 1, true),
            line_h: px + 9,
            locked: false,
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);

        let _ =
            SetLayeredWindowAttributes(hwnd, COLOR_KEY, OVERLAY_ALPHA, LWA_COLORKEY | LWA_ALPHA);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        Some(hwnd)
    }
}

fn make_font(px: i32, bold: bool) -> HFONT {
    unsafe {
        CreateFontW(
            -px,
            0,
            0,
            0,
            if bold {
                FW_BOLD.0 as i32
            } else {
                FW_NORMAL.0 as i32
            },
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            DEFAULT_QUALITY,
            (VARIABLE_PITCH.0 | FF_DONTCARE.0) as u32,
            w!("Microsoft YaHei UI"),
        )
    }
}

fn paint_state<'a>(hwnd: HWND) -> Option<&'a mut PaintState> {
    unsafe {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PaintState;
        ptr.as_mut()
    }
}

/// 画高亮框与信息面板：整块先填色键（透明），再描框、铺面板。
extern "system" fn overlay_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        if msg != WM_PAINT {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rc = RECT::default();
        let _ = GetWindowRect(hwnd, &mut rc);
        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);

        let key = CreateSolidBrush(COLOR_KEY);
        let full = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        FillRect(hdc, &full, key);
        let _ = DeleteObject(key.into());

        if let Some(state) = paint_state(hwnd) {
            draw_frame(hdc, state);
            draw_panel(hdc, state);
        }
        let _ = EndPaint(hwnd, &ps);
        LRESULT(0)
    }
}

fn draw_frame(hdc: HDC, state: &PaintState) {
    unsafe {
        let f = state.frame;
        let (w, h) = (f.right - f.left, f.bottom - f.top);
        if w <= 0 || h <= 0 {
            return;
        }
        let color = if state.locked {
            HIGHLIGHT_LOCKED
        } else {
            HIGHLIGHT
        };
        let brush = CreateSolidBrush(color);
        for edge in [
            RECT {
                left: f.left,
                top: f.top,
                right: f.right,
                bottom: f.top + BORDER,
            },
            RECT {
                left: f.left,
                top: f.bottom - BORDER,
                right: f.right,
                bottom: f.bottom,
            },
            RECT {
                left: f.left,
                top: f.top,
                right: f.left + BORDER,
                bottom: f.bottom,
            },
            RECT {
                left: f.right - BORDER,
                top: f.top,
                right: f.right,
                bottom: f.bottom,
            },
        ] {
            FillRect(hdc, &edge, brush);
        }
        let _ = DeleteObject(brush.into());
    }
}

fn draw_panel(hdc: HDC, state: &PaintState) {
    if state.lines.is_empty() {
        return;
    }
    unsafe {
        let p = state.panel;
        let bg = CreateSolidBrush(PANEL_BG);
        FillRect(hdc, &p, bg);
        let _ = DeleteObject(bg.into());

        SetBkMode(hdc, TRANSPARENT);
        let old = SelectObject(hdc, state.font.into());

        let mut x = p.left + PAD;
        if let Some(icon) = state.icon {
            let _ = DrawIconEx(
                hdc,
                x,
                p.top + PAD,
                icon,
                ICON_PX,
                ICON_PX,
                0,
                None,
                windows::Win32::UI::WindowsAndMessaging::DI_NORMAL,
            );
            x += ICON_PX + GAP * 2;
        }

        let mut y = p.top + PAD;
        for (i, line) in state.lines.iter().enumerate() {
            if line.section && i > 0 {
                y += GAP;
            }
            if line.section {
                SelectObject(hdc, state.font_bold.into());
                SetTextColor(hdc, PANEL_FG);
                draw_text(hdc, x, y, &line.value);
                SelectObject(hdc, state.font.into());
            } else {
                if !line.label.is_empty() {
                    SetTextColor(hdc, PANEL_LABEL);
                    draw_text(hdc, x, y, &line.label);
                }
                SetTextColor(hdc, PANEL_FG);
                draw_text(hdc, x + state.label_w, y, &line.value);
            }
            y += state.line_h;
        }
        SelectObject(hdc, old);
    }
}

fn draw_text(hdc: HDC, x: i32, y: i32, text: &str) {
    unsafe {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let _ = TextOutW(hdc, x, y, &wide);
    }
}

/// 装一个临时的低级鼠标钩子，把拾取期间的左右键整个吞掉。
fn install_mouse_hook() -> Option<HHOOK> {
    unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0).ok() }
}

/// 左键按下即选定 / 锁定，右键按下即取消；两者的按下与抬起都不放行，
/// 否则目标程序会收到一次真实点击。
extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        match wparam.0 as u32 {
            WM_LBUTTONDOWN => {
                CLICKED.with(|c| c.set(true));
                return LRESULT(1);
            }
            WM_RBUTTONDOWN => {
                CANCELLED.with(|c| c.set(true));
                return LRESULT(1);
            }
            // 按下已被吞掉，抬起也不能放行，否则目标程序收到半次点击。
            WM_LBUTTONUP | WM_RBUTTONUP => return LRESULT(1),
            _ => {}
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_overlay_is_never_its_own_target() {
        assert!(!is_pickable(42, 42, &[]), "高亮框不能把自己选中");
        assert!(is_pickable(42, 7, &[]));
    }

    #[test]
    fn shell_windows_are_not_pickable() {
        // 绑上桌面或任务栏，一按热键整个桌面就没了。
        assert!(!is_pickable(10, 1, &[10, 11]));
        assert!(!is_pickable(11, 1, &[10, 11]));
        assert!(is_pickable(12, 1, &[10, 11]));
    }

    #[test]
    fn a_miss_yields_no_target() {
        // WindowFromPoint 落空时给的是 0。
        assert!(!is_pickable(0, 1, &[]));
    }

    #[test]
    fn a_roomy_window_hosts_the_panel_inside_itself() {
        let frame = RECT {
            left: 100,
            top: 100,
            right: 900,
            bottom: 700,
        };
        let panel = place_panel(frame, 300, 200);
        assert!(panel.left >= frame.left && panel.top >= frame.top);
        assert!(panel.right <= frame.right && panel.bottom <= frame.bottom);
    }

    #[test]
    fn a_cramped_window_pushes_the_panel_outside() {
        // 窗口比面板还小，面板只能贴到窗口下方去。
        let frame = RECT {
            left: 100,
            top: 100,
            right: 260,
            bottom: 180,
        };
        let panel = place_panel(frame, 300, 200);
        assert!(panel.top >= frame.bottom, "面板应摆到窗口下方: {panel:?}");
    }

    #[test]
    fn the_panel_never_leaves_the_screen() {
        let (sw, sh) = screen_size();
        // 目标贴在屏幕右下角，面板要被夹回屏幕内。
        let frame = RECT {
            left: sw - 40,
            top: sh - 40,
            right: sw,
            bottom: sh,
        };
        let panel = place_panel(frame, 400, 300);
        assert!(panel.left >= 0 && panel.top >= 0);
        assert!(panel.right <= sw && panel.bottom <= sh);
    }
}
