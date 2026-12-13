//! 窗口捕获：鼠标指到哪个窗口就标出哪个，并显示它是谁。
//!
//! 两种用法共用同一套交互（鼠标穿透的分层窗口、低级钩子吞掉选定的那一下），
//! 但呈现方式不同：
//!
//! * [`PickMode::Bind`] —— 捕获用。整个目标窗口盖上一层遮罩，居中显示它的图标
//!   与进程路径，点一下就选定并退出。要的是「我选中的是这个」一望即知。
//! * [`PickMode::Inspect`] —— 调试用。只描一圈高亮边框，旁边浮一个面板铺开全部
//!   属性（窗口、进程、显示器、ZoneDeck 自身处境）；窗口内容得留着看，不能盖住。
//!   点一下是锁定而非退出，锁定后可按 C 把内容复制走。
//!
//! 选定的那一下左键由一个临时的低级鼠标钩子吞掉——捕获是「选窗口」，
//! 不该顺带点进目标程序里去。

pub mod snapshot;

use std::cell::Cell;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET,
    DEFAULT_QUALITY, DeleteObject, EndPaint, FF_DONTCARE, FW_BOLD, FW_NORMAL, FillRect, GetDC,
    GetTextExtentPoint32W, HDC, HFONT, InvalidateRect, OUT_DEFAULT_PRECIS, PAINTSTRUCT, ReleaseDC,
    SelectObject, SetBkMode, SetTextColor, TRANSPARENT, TextOutW, VARIABLE_PITCH,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE, VK_SPACE};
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

use snapshot::Line;
use zonedeck_common::logging;

/// 捕获的用途。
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
/// 色键：填这个色的像素变全透明，露出底下的真实窗口。仅调试模式用得着。
const COLOR_KEY: COLORREF = COLORREF(0x00FF_00FF);
/// 捕获模式遮罩层的底色。
const MASK_BG: COLORREF = COLORREF(0x0018_1412);
/// 面板底色与文字色。
const PANEL_BG: COLORREF = COLORREF(0x0020_1A18);
const PANEL_FG: COLORREF = COLORREF(0x00F0_F0F0);
const PANEL_LABEL: COLORREF = COLORREF(0x00A0_A0A0);
/// 调试模式覆盖层的不透明度：留一点透明，好确认底下压住的是哪个窗口。
const OVERLAY_ALPHA: u8 = 236;
/// 捕获模式遮罩层的不透明度。盖住窗口内容，但仍透出一点轮廓，
/// 让用户看得出遮的是哪一块。
const MASK_ALPHA: u8 = 205;
/// 面板内边距与行距。
const PAD: i32 = 12;
const GAP: i32 = 6;
/// 捕获模式居中图标的边长。
const ICON_PX: i32 = 64;
/// 居中内容各块之间的留白。
const MASK_GAP: i32 = 14;
/// 轮询间隔（毫秒）：跟手即可，不必逐帧。
const POLL_MS: u64 = 16;

thread_local! {
    /// 鼠标钩子记下的这一次交互结果。
    static CLICKED: Cell<bool> = const { Cell::new(false) };
    static CANCELLED: Cell<bool> = const { Cell::new(false) };
}

/// 某个窗口能不能作为捕获目标。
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
    mode: PickMode,
    /// 捕获模式是遮罩区（即整个目标窗口），调试模式是高亮框；
    /// 两者都相对覆盖层左上角。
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

    let overlay = create_overlay(mode)?;
    let hook = install_mouse_hook();
    if hook.is_none() {
        // 钩子装不上也能用，只是选定的那一下会传给目标程序。
        logging::debug("窗口捕获：鼠标钩子安装失败，选定时的左键会传给目标程序");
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

/// 捕获主循环：跟随鼠标挪高亮框与面板，等一个选定 / 锁定 / 取消。
fn run_loop(overlay: HWND, mode: PickMode, excluded: &[i64]) -> Option<i64> {
    let mut target: i64 = 0;
    let mut locked = false;
    let mut copied_at: u64 = 0;
    let mut tick: u64 = 0;
    let mut space_down = false;

    loop {
        pump_messages();
        tick += 1;

        if CANCELLED.with(|c| c.get()) || escape_pressed() {
            // 调试模式退出时把锁定的那个交回去，调用方好接着做自己的输出。
            return locked.then_some(target).filter(|t| *t != 0);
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
            if next != target || tick.is_multiple_of(30) {
                target = next;
                render(overlay, target, mode, locked, false);
            }
        }

        // 空格与左键等效；按住不放只算一次。
        let space = space_pressed();
        let space_hit = space && !space_down;
        space_down = space;

        if (CLICKED.with(|c| c.replace(false)) | space_hit) && target != 0 {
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
            let text = snapshot::to_plain_text(&snapshot::collect(HWND(target as *mut _)));
            let ok = set_clipboard_text(&text);
            logging::debug(if ok {
                "窗口捕获：信息已复制到剪贴板"
            } else {
                "窗口捕获：复制到剪贴板失败"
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

        let snapshot = snapshot::collect(HWND(target as *mut _));
        release_icon(state);
        state.locked = locked;

        let bounds = match mode {
            PickMode::Bind => layout_mask(state, &snapshot),
            PickMode::Inspect => layout_inspect(state, &snapshot, locked, copied),
        };

        let _ = SetWindowPos(
            overlay,
            Some(HWND(-1isize as *mut _)), // HWND_TOPMOST：始终压在目标之上
            bounds.left,
            bounds.top,
            (bounds.right - bounds.left).max(1),
            (bounds.bottom - bounds.top).max(1),
            SWP_NOACTIVATE,
        );
        let _ = InvalidateRect(Some(overlay), None, true);
    }
}

/// 捕获模式的版面：覆盖层正好等于目标窗口，内容居中，无需额外测量。
fn layout_mask(state: &mut PaintState, snapshot: &snapshot::Snapshot) -> RECT {
    let rect = snapshot.rect;
    state.icon = target_icon(snapshot);
    state.lines = mask_lines(snapshot);
    state.frame = offset(rect, rect.left, rect.top);
    state.panel = RECT::default();
    rect
}

/// 调试模式的版面：高亮框贴着窗口，面板另找地方摆，覆盖层要罩住两者。
fn layout_inspect(
    state: &mut PaintState,
    snapshot: &snapshot::Snapshot,
    locked: bool,
    copied: bool,
) -> RECT {
    let frame = snapshot.rect;
    state.icon = None;
    state.lines = inspect_lines(snapshot, locked, copied);

    let (panel_w, panel_h, label_w) = measure(state);
    state.label_w = label_w;
    let panel = place_panel(frame, panel_w, panel_h);

    // 面板可能被挤到窗口外面去，覆盖层得把两者都罩住。
    let bounds = RECT {
        left: frame.left.min(panel.left),
        top: frame.top.min(panel.top),
        right: frame.right.max(panel.right),
        bottom: frame.bottom.max(panel.bottom),
    };
    state.frame = offset(frame, bounds.left, bounds.top);
    state.panel = offset(panel, bounds.left, bounds.top);
    bounds
}

fn offset(r: RECT, dx: i32, dy: i32) -> RECT {
    RECT {
        left: r.left - dx,
        top: r.top - dy,
        right: r.right - dx,
        bottom: r.bottom - dy,
    }
}

/// 遮罩上居中显示的内容：进程路径一行，操作提示一行。
///
/// 路径取不到（如反作弊进程拒绝 `OpenProcess`）时退回映像名——
/// 那是系统进程快照给的，几乎总能拿到。
fn mask_lines(snapshot: &snapshot::Snapshot) -> Vec<PanelLine> {
    let path = find_item(snapshot, "路径")
        .filter(|p| !p.starts_with('<'))
        .or_else(|| find_item(snapshot, "映像名"))
        .unwrap_or_else(|| "<未知进程>".into());
    vec![
        PanelLine {
            label: String::new(),
            value: path,
            section: true,
        },
        PanelLine {
            label: String::new(),
            value: "左键捕获 · ESC / 右键取消".into(),
            section: false,
        },
    ]
}

/// 调试模式的面板内容：采样到的全部行，加一行状态与操作提示。
fn inspect_lines(snapshot: &snapshot::Snapshot, locked: bool, copied: bool) -> Vec<PanelLine> {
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

fn find_item(snapshot: &snapshot::Snapshot, label: &str) -> Option<String> {
    snapshot.lines.iter().find_map(|l| match l {
        Line::Item(name, value) if *name == label => Some(value.clone()),
        _ => None,
    })
}

/// 取目标进程可执行文件的图标，居中显示在遮罩上。
fn target_icon(snapshot: &snapshot::Snapshot) -> Option<HICON> {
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
        // 须在 COM 单元里调用，理由见 `zonedeck_platform::com`。
        let ok = zonedeck_platform::com::with_sta(|| {
            SHGetFileInfoW(
                PCWSTR(wide.as_ptr()),
                Default::default(),
                Some(&mut fi),
                size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON,
            )
        });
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

/// 量出调试面板的尺寸与标签列宽。
fn measure(state: &PaintState) -> (i32, i32, i32) {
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

        let width = PAD * 2 + label_w + value_w;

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

/// 空格是否刚按下。锁定时手已经离开鼠标去读面板，键盘更顺手。
fn space_pressed() -> bool {
    unsafe { GetAsyncKeyState(VK_SPACE.0 as i32) as u16 & 0x8000 != 0 }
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

/// 桌面与任务栏：捕获时必须排除，否则一绑就是整个桌面。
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
fn create_overlay(mode: PickMode) -> Option<HWND> {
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
            mode,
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

        // 捕获模式整片都是遮罩，没有要抠掉的区域，用不着色键。
        let _ = match mode {
            PickMode::Bind => SetLayeredWindowAttributes(hwnd, COLORREF(0), MASK_ALPHA, LWA_ALPHA),
            PickMode::Inspect => {
                SetLayeredWindowAttributes(hwnd, COLOR_KEY, OVERLAY_ALPHA, LWA_COLORKEY | LWA_ALPHA)
            }
        };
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

/// 捕获模式画整片遮罩；调试模式先把整块填成色键（透明），再描框、铺面板。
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

        let Some(state) = paint_state(hwnd) else {
            let _ = EndPaint(hwnd, &ps);
            return LRESULT(0);
        };

        match state.mode {
            PickMode::Bind => draw_mask(hdc, state, w, h),
            PickMode::Inspect => {
                let key = CreateSolidBrush(COLOR_KEY);
                let full = RECT {
                    left: 0,
                    top: 0,
                    right: w,
                    bottom: h,
                };
                FillRect(hdc, &full, key);
                let _ = DeleteObject(key.into());
                draw_frame(hdc, state);
                draw_panel(hdc, state);
            }
        }
        let _ = EndPaint(hwnd, &ps);
        LRESULT(0)
    }
}

/// 捕获模式：整个目标窗口盖上遮罩，描一圈高亮边，图标与进程路径居中。
///
/// 窗口小到放不下时逐项让位：先丢图标，再丢提示行，保证路径这一行总在。
fn draw_mask(hdc: HDC, state: &PaintState, w: i32, h: i32) {
    unsafe {
        let full = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        let bg = CreateSolidBrush(MASK_BG);
        FillRect(hdc, &full, bg);
        let _ = DeleteObject(bg.into());
        draw_edges(hdc, full, HIGHLIGHT);

        SetBkMode(hdc, TRANSPARENT);
        let old = SelectObject(hdc, state.font_bold.into());
        let avail = w - PAD * 2;
        if avail <= 0 {
            SelectObject(hdc, old);
            return;
        }

        let (show_icon, keep) = fit_block(
            h - PAD * 2,
            state.icon.is_some(),
            state.lines.len(),
            state.line_h,
        );
        let lines = &state.lines[..keep];

        let mut y = (h - block_height(show_icon, keep, state.line_h)) / 2;
        if show_icon && let Some(icon) = state.icon {
            let _ = DrawIconEx(
                hdc,
                (w - ICON_PX) / 2,
                y,
                icon,
                ICON_PX,
                ICON_PX,
                0,
                None,
                windows::Win32::UI::WindowsAndMessaging::DI_NORMAL,
            );
            y += ICON_PX + MASK_GAP;
        }

        for (i, line) in lines.iter().enumerate() {
            if i > 0 {
                y += GAP;
            }
            // 路径用粗体正文色，提示行用次要色，一眼分得出主次。
            let (font, color) = if line.section {
                (state.font_bold, PANEL_FG)
            } else {
                (state.font, PANEL_LABEL)
            };
            SelectObject(hdc, font.into());
            SetTextColor(hdc, color);
            let text = fit_text(hdc, &line.value, avail);
            let tw = text_width(hdc, &text);
            draw_text(hdc, (w - tw) / 2, y, &text);
            y += state.line_h;
        }
        SelectObject(hdc, old);
    }
}

/// 居中内容块的高度：可选的图标，加若干行文字。
fn block_height(icon: bool, lines: usize, line_h: i32) -> i32 {
    let icon_h = if icon { ICON_PX + MASK_GAP } else { 0 };
    let text_h = lines as i32 * line_h + lines.saturating_sub(1) as i32 * GAP;
    icon_h + text_h
}

/// 高度不够时按什么顺序让位：先丢图标，再从末尾丢文字行。
///
/// 返回 (还画不画图标, 保留几行)。第一行是进程路径，那是这个遮罩的全部意义，
/// 再挤也留着——哪怕它已经溢出窗口。
fn fit_block(avail_h: i32, has_icon: bool, lines: usize, line_h: i32) -> (bool, usize) {
    let mut icon = has_icon;
    let mut keep = lines;
    while block_height(icon, keep, line_h) > avail_h {
        if icon {
            icon = false;
        } else if keep > 1 {
            keep -= 1;
        } else {
            break;
        }
    }
    (icon, keep)
}

/// 把文本压到 `max_px` 以内，超出的部分从中间挖掉——路径的头尾都比中段有用。
fn fit_text(hdc: HDC, text: &str, max_px: i32) -> String {
    if text_width(hdc, text) <= max_px {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut keep = chars.len();
    while keep > 2 {
        keep -= 1;
        let head = keep.div_ceil(2);
        let tail = keep - head;
        let candidate: String = chars[..head]
            .iter()
            .chain(std::iter::once(&'…'))
            .chain(chars[chars.len() - tail..].iter())
            .collect();
        if text_width(hdc, &candidate) <= max_px {
            return candidate;
        }
    }
    "…".into()
}

/// 沿矩形内侧描一圈 [`BORDER`] 宽的边。
fn draw_edges(hdc: HDC, r: RECT, color: COLORREF) {
    unsafe {
        let brush = CreateSolidBrush(color);
        for edge in [
            RECT {
                left: r.left,
                top: r.top,
                right: r.right,
                bottom: r.top + BORDER,
            },
            RECT {
                left: r.left,
                top: r.bottom - BORDER,
                right: r.right,
                bottom: r.bottom,
            },
            RECT {
                left: r.left,
                top: r.top,
                right: r.left + BORDER,
                bottom: r.bottom,
            },
            RECT {
                left: r.right - BORDER,
                top: r.top,
                right: r.right,
                bottom: r.bottom,
            },
        ] {
            FillRect(hdc, &edge, brush);
        }
        let _ = DeleteObject(brush.into());
    }
}

fn draw_frame(hdc: HDC, state: &PaintState) {
    let f = state.frame;
    if f.right - f.left <= 0 || f.bottom - f.top <= 0 {
        return;
    }
    let color = if state.locked {
        HIGHLIGHT_LOCKED
    } else {
        HIGHLIGHT
    };
    draw_edges(hdc, f, color);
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

/// 装一个临时的低级鼠标钩子，把捕获期间的左右键整个吞掉。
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

    /// 行高取实际用的 22（字号 13 + 9）。
    const LH: i32 = 22;

    #[test]
    fn a_roomy_window_shows_the_icon_and_every_line() {
        assert_eq!(fit_block(600, true, 2, LH), (true, 2));
    }

    #[test]
    fn a_short_window_drops_the_icon_before_any_text() {
        // 放得下两行字（22*2+6=50）却放不下图标（64+14）。
        let (icon, keep) = fit_block(60, true, 2, LH);
        assert!(!icon, "该先丢图标");
        assert_eq!(keep, 2, "文字一行都不该丢");
    }

    #[test]
    fn an_even_shorter_window_drops_the_hint_line_next() {
        let (icon, keep) = fit_block(30, true, 2, LH);
        assert!(!icon);
        assert_eq!(keep, 1, "提示行让位，只留进程路径");
    }

    #[test]
    fn the_process_path_survives_however_small_the_window_gets() {
        let (icon, keep) = fit_block(1, true, 2, LH);
        assert!(!icon);
        assert_eq!(keep, 1, "路径是遮罩的全部意义，再挤也得留着");
    }

    #[test]
    fn no_icon_to_begin_with_just_fits_the_text() {
        assert_eq!(fit_block(600, false, 2, LH), (false, 2));
    }
}
