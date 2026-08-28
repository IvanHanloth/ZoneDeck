//! 窗口捕捉器：鼠标指到哪个窗口，就在那个窗口范围内叠加显示它的窗口与进程信息。
//!
//! 覆盖层是鼠标穿透的分层窗口，命中测试直接落到底下的窗口上，因此按键状态用
//! `GetAsyncKeyState` 轮询而不是消息。左键 / 空格锁定，ESC 退出。

mod info;

use std::ffi::c_void;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Globalization::CP_UTF8;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateDIBSection,
    CreateFontIndirectW, CreateSolidBrush, DEFAULT_CHARSET, DIB_RGB_COLORS, DeleteDC, DeleteObject,
    FillRect, GetDC, GetTextExtentPoint32W, HDC, HFONT, HGDIOBJ, LOGFONTW, OUT_TT_PRECIS,
    ReleaseDC, SelectObject, SetBkMode, SetTextColor, TRANSPARENT, TextOutW,
};
use windows::Win32::System::Console::SetConsoleOutputCP;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetCursorPos,
    GetMessageW, GetSystemMetrics, GetWindowLongPtrW, HTTRANSPARENT, HWND_TOPMOST, IDC_ARROW,
    LoadCursorW, MSG, PostQuitMessage, RegisterClassW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage, ULW_ALPHA,
    UpdateLayeredWindow, WINDOW_EX_STYLE, WM_DESTROY, WM_NCDESTROY, WM_NCHITTEST, WM_TIMER,
    WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    WS_POPUP, WindowFromPoint,
};
use windows::core::{PCWSTR, w};

use info::{Line, Snapshot};

const TIMER_ID: usize = 1;
const TIMER_MS: u32 = 40;
/// 目标未变时的全量重采样间隔（tick 数），用来跟上标题、尺寸的变化。
const RESAMPLE_TICKS: u32 = 12;
/// 信息面板的不透明度，留一点透明好确认底下压住的是哪个窗口。
const PANEL_ALPHA: u8 = 236;

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

const BORDER_TRACK: COLORREF = rgb(0, 210, 100);
const BORDER_LOCKED: COLORREF = rgb(255, 150, 0);
const PANEL_BG: COLORREF = rgb(18, 18, 22);
const LABEL_FG: COLORREF = rgb(150, 152, 160);
const VALUE_FG: COLORREF = rgb(238, 238, 240);
const SECTION_FG: COLORREF = rgb(90, 190, 255);
const HINT_FG: COLORREF = rgb(140, 140, 150);

const HINT: &str = "左键 / 空格 = 锁定或解锁    ESC = 退出";

struct State {
    dpi: u32,
    font: HFONT,
    font_bold: HFONT,
    line_h: i32,
    snapshot: Option<Snapshot>,
    /// 目标窗口与信息面板的屏幕矩形，以及覆盖窗口自身的屏幕矩形。
    target: RECT,
    panel: RECT,
    overlay: RECT,
    label_w: i32,
    locked: bool,
    tick: u32,
    /// 上一帧的 (命中窗口, 目标矩形)，用来判断要不要重画。
    last: (isize, RECT),
    prev_lbutton: bool,
    prev_space: bool,
}

impl State {
    /// 按系统 DPI 缩放的像素值。
    fn sc(&self, v: i32) -> i32 {
        v * self.dpi as i32 / 96
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn make_font(px: i32, bold: bool) -> HFONT {
    let mut lf = LOGFONTW {
        lfHeight: -px,
        lfWeight: if bold { 600 } else { 400 },
        lfCharSet: DEFAULT_CHARSET,
        lfOutPrecision: OUT_TT_PRECIS,
        lfClipPrecision: CLIP_DEFAULT_PRECIS,
        lfQuality: CLEARTYPE_QUALITY,
        ..Default::default()
    };
    let name = wide("Microsoft YaHei UI");
    lf.lfFaceName[..name.len()].copy_from_slice(&name);
    unsafe { CreateFontIndirectW(&lf) }
}

fn text_size(hdc: HDC, text: &str) -> SIZE {
    let buf = wide(text);
    let mut size = SIZE::default();
    if buf.is_empty() {
        return size;
    }
    unsafe {
        let _ = GetTextExtentPoint32W(hdc, &buf, &mut size);
    }
    size
}

fn virtual_screen() -> RECT {
    unsafe {
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        RECT {
            left: x,
            top: y,
            right: x + GetSystemMetrics(SM_CXVIRTUALSCREEN),
            bottom: y + GetSystemMetrics(SM_CYVIRTUALSCREEN),
        }
    }
}

fn union(a: RECT, b: RECT) -> RECT {
    RECT {
        left: a.left.min(b.left),
        top: a.top.min(b.top),
        right: a.right.max(b.right),
        bottom: a.bottom.max(b.bottom),
    }
}

fn deflate(r: RECT, by: i32) -> RECT {
    RECT {
        left: r.left + by,
        top: r.top + by,
        right: r.right - by,
        bottom: r.bottom - by,
    }
}

/// 矩形的四条边，用来画边框。
fn edges(r: RECT, w: i32) -> [RECT; 4] {
    [
        RECT {
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.top + w,
        },
        RECT {
            left: r.left,
            top: r.bottom - w,
            right: r.right,
            bottom: r.bottom,
        },
        RECT {
            left: r.left,
            top: r.top + w,
            right: r.left + w,
            bottom: r.bottom - w,
        },
        RECT {
            left: r.right - w,
            top: r.top + w,
            right: r.right,
            bottom: r.bottom - w,
        },
    ]
}

/// 把矩形整体平移进 `bounds`，装不下时优先保住左上角。
fn nudge_into(r: RECT, bounds: RECT) -> RECT {
    let w = r.right - r.left;
    let h = r.bottom - r.top;
    let left = r.left.min(bounds.right - w).max(bounds.left);
    let top = r.top.min(bounds.bottom - h).max(bounds.top);
    RECT {
        left,
        top,
        right: left + w,
        bottom: top + h,
    }
}

fn state_of(hwnd: HWND) -> Option<&'static mut State> {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut State;
    if ptr.is_null() {
        None
    } else {
        Some(unsafe { &mut *ptr })
    }
}

fn key_down(vk: u16) -> bool {
    unsafe { (GetAsyncKeyState(i32::from(vk)) as u16 & 0x8000) != 0 }
}

fn header_text(locked: bool) -> &'static str {
    if locked {
        "窗口捕捉器 · 已锁定"
    } else {
        "窗口捕捉器 · 跟随鼠标"
    }
}

/// 分节标题前留一行间距；测量与绘制共用，避免两处布局算不到一块去。
fn lead_gap(line: &Line, section_gap: i32) -> i32 {
    match line {
        Line::Section(_) => section_gap,
        Line::Item(..) => 0,
    }
}

/// 把文本按像素宽度截到 `max_px` 以内，放得下则返回 `None`。
fn clip_to_width(hdc: HDC, text: &str, max_px: i32) -> Option<String> {
    if text_size(hdc, text).cx <= max_px {
        return None;
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = lo.midpoint(hi) + 1;
        let candidate: String = chars[..mid].iter().collect::<String>() + "…";
        if text_size(hdc, &candidate).cx <= max_px {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    Some(chars[..lo].iter().collect::<String>() + "…")
}

/// 量出信息面板的尺寸与标签列宽度，顺便把过宽的值截短。
///
/// 面板宽度先向目标窗口看齐：能塞进窗口就不外溢；窗口太窄时给一个下限保证可读，
/// 同时不超过屏幕的一小半。超出的值（多半是长路径）按像素截断。
fn measure_panel(st: &State, snapshot: &mut Snapshot, target: RECT) -> (i32, i32, i32) {
    let pad = st.sc(12);
    let gap = st.sc(10);
    let section_gap = st.sc(8);

    let screen = unsafe { GetDC(None) };
    let old = unsafe { SelectObject(screen, HGDIOBJ(st.font.0)) };

    let mut label_w = 0;
    let mut plain_w = 0;
    for line in &snapshot.lines {
        match line {
            Line::Section(title) => plain_w = plain_w.max(text_size(screen, title).cx),
            Line::Item(label, _) => label_w = label_w.max(text_size(screen, label).cx),
        }
    }
    let label_col = label_w + gap;

    let bounds = virtual_screen();
    let widest = ((bounds.right - bounds.left) * 45 / 100).max(st.sc(460));
    let cap = (target.right - target.left - gap * 2).clamp(st.sc(460), widest);
    let value_cap = cap - pad * 2 - label_col;

    let mut value_w = 0;
    for line in &mut snapshot.lines {
        if let Line::Item(_, value) = line {
            if let Some(short) = clip_to_width(screen, value, value_cap) {
                *value = short;
            }
            value_w = value_w.max(text_size(screen, value).cx);
        }
    }

    unsafe { SelectObject(screen, HGDIOBJ(st.font_bold.0)) };
    let head_w = text_size(screen, header_text(st.locked)).cx;
    let hint_w = text_size(screen, HINT).cx;
    unsafe {
        SelectObject(screen, old);
        ReleaseDC(None, screen);
    }

    let content = (label_col + value_w).max(plain_w).max(head_w).max(hint_w);

    let mut h = pad + st.line_h * 2 + section_gap;
    for line in &snapshot.lines {
        h += lead_gap(line, section_gap) + st.line_h;
    }
    (content + pad * 2, h + pad, label_col)
}

/// 面板优先摆在目标窗口内部左上角；窗口装不下就贴到窗口外侧，最后夹回屏幕内。
fn layout(st: &mut State, snapshot: &mut Snapshot) {
    let screen = virtual_screen();
    let target = snapshot.rect;
    let (pw, ph, label_col) = measure_panel(st, snapshot, target);
    let gap = st.sc(14);

    let fits =
        target.right - target.left >= pw + gap * 2 && target.bottom - target.top >= ph + gap * 2;
    let (px, py) = if fits {
        (target.left + gap, target.top + gap)
    } else if target.bottom + gap + ph <= screen.bottom {
        (target.left, target.bottom + gap)
    } else if target.top - gap - ph >= screen.top {
        (target.left, target.top - gap - ph)
    } else {
        // 上下都塞不下，就压在窗口内部左上角，至少还贴着目标。
        (target.left + gap, target.top + gap)
    };

    let panel = nudge_into(
        RECT {
            left: px,
            top: py,
            right: px + pw,
            bottom: py + ph,
        },
        screen,
    );

    st.target = target;
    st.panel = panel;
    st.label_w = label_col;
    st.overlay = union(target, panel);
    st.overlay.left = st.overlay.left.max(screen.left);
    st.overlay.top = st.overlay.top.max(screen.top);
    st.overlay.right = st.overlay.right.min(screen.right);
    st.overlay.bottom = st.overlay.bottom.min(screen.bottom);
}

fn fill(hdc: HDC, r: RECT, color: COLORREF) {
    unsafe {
        let brush = CreateSolidBrush(color);
        FillRect(hdc, &r, brush);
        let _ = DeleteObject(HGDIOBJ(brush.0));
    }
}

/// 给一块区域盖上不透明度并做 alpha 预乘。
///
/// GDI 不写 32 位位图的 alpha 通道（文字、填充都只动 RGB），`UpdateLayeredWindow`
/// 又要求预乘过的 BGRA，所以画完之后按区域补一遍。区域外的像素保持全 0，即完全透明。
fn shade(bits: *mut u32, w: i32, h: i32, r: RECT, alpha: u8) {
    let a = alpha as u32;
    for y in r.top.max(0)..r.bottom.min(h) {
        for x in r.left.max(0)..r.right.min(w) {
            unsafe {
                let px = bits.offset((y * w + x) as isize);
                let v = *px;
                let b = (v & 0xFF) * a / 255;
                let g = ((v >> 8) & 0xFF) * a / 255;
                let red = ((v >> 16) & 0xFF) * a / 255;
                *px = (a << 24) | (red << 16) | (g << 8) | b;
            }
        }
    }
}

fn draw(hdc: HDC, st: &State, snapshot: &Snapshot) {
    let ox = st.overlay.left;
    let oy = st.overlay.top;
    let accent = if st.locked {
        BORDER_LOCKED
    } else {
        BORDER_TRACK
    };

    let to_local = |r: RECT| RECT {
        left: r.left - ox,
        top: r.top - oy,
        right: r.right - ox,
        bottom: r.bottom - oy,
    };

    for edge in edges(to_local(st.target), st.sc(3)) {
        fill(hdc, edge, accent);
    }

    let p = to_local(st.panel);
    fill(hdc, p, PANEL_BG);
    for edge in edges(p, st.sc(1)) {
        fill(hdc, edge, accent);
    }

    let pad = st.sc(12);
    let section_gap = st.sc(8);
    let x = p.left + pad;
    let mut y = p.top + pad;

    unsafe {
        SetBkMode(hdc, TRANSPARENT);
        let old = SelectObject(hdc, HGDIOBJ(st.font_bold.0));
        SetTextColor(hdc, accent);
        let _ = TextOutW(hdc, x, y, &wide(header_text(st.locked)));
        y += st.line_h;
        SetTextColor(hdc, HINT_FG);
        let _ = TextOutW(hdc, x, y, &wide(HINT));
        y += st.line_h + section_gap;

        for line in &snapshot.lines {
            y += lead_gap(line, section_gap);
            match line {
                Line::Section(title) => {
                    SelectObject(hdc, HGDIOBJ(st.font_bold.0));
                    SetTextColor(hdc, SECTION_FG);
                    let _ = TextOutW(hdc, x, y, &wide(title));
                }
                Line::Item(label, value) => {
                    SelectObject(hdc, HGDIOBJ(st.font.0));
                    SetTextColor(hdc, LABEL_FG);
                    let _ = TextOutW(hdc, x, y, &wide(label));
                    SetTextColor(hdc, VALUE_FG);
                    let _ = TextOutW(hdc, x + st.label_w, y, &wide(value));
                }
            }
            y += st.line_h;
        }
        SelectObject(hdc, old);
    }
}

/// 画进 32 位 DIB 再整幅提交；分层窗口按像素 alpha 合成，高亮框中间是真透明。
fn render(hwnd: HWND, st: &State) {
    let Some(snapshot) = st.snapshot.as_ref() else {
        return;
    };
    let w = st.overlay.right - st.overlay.left;
    let h = st.overlay.bottom - st.overlay.top;
    if w <= 0 || h <= 0 {
        return;
    }

    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                // 负高度 = 自上而下，行序与屏幕坐标一致。
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let Ok(dib) = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0)
        else {
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
            return;
        };
        let old = SelectObject(mem, HGDIOBJ(dib.0));

        draw(mem, st, snapshot);

        let pixels = bits.cast::<u32>();
        let p = RECT {
            left: st.panel.left - st.overlay.left,
            top: st.panel.top - st.overlay.top,
            right: st.panel.right - st.overlay.left,
            bottom: st.panel.bottom - st.overlay.top,
        };
        let e = st.sc(1);
        shade(pixels, w, h, deflate(p, e), PANEL_ALPHA);
        for edge in edges(p, e) {
            shade(pixels, w, h, edge, 255);
        }
        let t = RECT {
            left: st.target.left - st.overlay.left,
            top: st.target.top - st.overlay.top,
            right: st.target.right - st.overlay.left,
            bottom: st.target.bottom - st.overlay.top,
        };
        for edge in edges(t, st.sc(3)) {
            shade(pixels, w, h, edge, 255);
        }

        let pos = POINT {
            x: st.overlay.left,
            y: st.overlay.top,
        };
        let size = SIZE { cx: w, cy: h };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let _ = UpdateLayeredWindow(
            hwnd,
            Some(screen),
            Some(&pos),
            Some(&size),
            Some(mem),
            Some(&src),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );

        SelectObject(mem, old);
        let _ = DeleteObject(HGDIOBJ(dib.0));
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
    }
}

/// 提交这一帧，并把覆盖层顶回最前。
fn present(hwnd: HWND, st: &State) {
    render(hwnd, st);
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

/// 一次轮询：处理按键、重采样目标窗口、必要时重画。
fn on_tick(hwnd: HWND, st: &mut State) {
    let lbutton = key_down(VK_LBUTTON.0);
    let space = key_down(VK_SPACE.0);
    let toggle = (lbutton && !st.prev_lbutton) || (space && !st.prev_space);
    st.prev_lbutton = lbutton;
    st.prev_space = space;

    if key_down(VK_ESCAPE.0) {
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
        return;
    }

    if toggle && st.snapshot.is_some() {
        st.locked = !st.locked;
        if st.locked {
            // 面板里的值为了排版被截过，控制台重新采一份完整的。
            info::dump(&info::collect(HWND(st.last.0 as *mut c_void)));
        }
        // 标题行会跟着换，面板宽度也可能变，重排一次。
        if let Some(mut snapshot) = st.snapshot.take() {
            layout(st, &mut snapshot);
            st.snapshot = Some(snapshot);
        }
        present(hwnd, st);
        return;
    }
    if st.locked {
        return;
    }

    st.tick = st.tick.wrapping_add(1);
    let mut pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    let hit = unsafe { WindowFromPoint(pt) };
    if hit.is_invalid() || hit == hwnd || info::root_of(hit) == hwnd {
        return;
    }

    let same = st.last.0 == hit.0 as isize;
    if same && !st.tick.is_multiple_of(RESAMPLE_TICKS) {
        // 目标没换时只跟一下窗口移动，省去每帧开进程句柄的开销。
        if info::window_rect(info::root_of(hit)) == st.last.1 {
            return;
        }
    }

    let mut snapshot = info::collect(hit);
    let changed = !same || snapshot.rect != st.last.1;
    st.last = (hit.0 as isize, snapshot.rect);
    layout(st, &mut snapshot);
    st.snapshot = Some(snapshot);
    if changed {
        present(hwnd, st);
    }
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            if let Some(st) = state_of(hwnd) {
                on_tick(hwnd, st);
            }
            LRESULT(0)
        }
        // 命中测试全部放行，鼠标事件落到底下的窗口上。
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        WM_NCDESTROY => {
            let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut State;
            if !ptr.is_null() {
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    let st = Box::from_raw(ptr);
                    let _ = DeleteObject(HGDIOBJ(st.font.0));
                    let _ = DeleteObject(HGDIOBJ(st.font_bold.0));
                }
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn main() -> windows::core::Result<()> {
    unsafe {
        let _ = SetConsoleOutputCP(CP_UTF8);
        // 不声明 DPI 感知的话，GetWindowRect 拿到的是被系统缩放过的假坐标。
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    println!("窗口捕捉器已启动");
    println!("  · 移动鼠标：实时框住指向的窗口并显示信息");
    println!("  · 左键 / 空格：锁定或解锁当前窗口（锁定时信息同时打印到本控制台）");
    println!("  · ESC：退出");

    unsafe {
        let hinstance = GetModuleHandleW(PCWSTR::null())?;
        let class_name = w!("WindowInspectorOverlay");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(
                WS_EX_LAYERED.0
                    | WS_EX_TRANSPARENT.0
                    | WS_EX_TOOLWINDOW.0
                    | WS_EX_TOPMOST.0
                    | WS_EX_NOACTIVATE.0,
            ),
            class_name,
            w!("Window Inspector"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinstance.into()),
            None,
        )?;

        let dpi = GetDpiForSystem().max(96);
        let px = 13 * dpi as i32 / 96;
        let state = Box::new(State {
            dpi,
            font: make_font(px, false),
            font_bold: make_font(px + 1, true),
            line_h: px + 8 * dpi as i32 / 96,
            snapshot: None,
            target: RECT::default(),
            panel: RECT::default(),
            overlay: RECT::default(),
            label_w: 0,
            locked: false,
            tick: 0,
            last: (0, RECT::default()),
            prev_lbutton: false,
            prev_space: false,
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);

        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(Some(hwnd), TIMER_ID, TIMER_MS, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    println!("窗口捕捉器已退出");
    Ok(())
}
