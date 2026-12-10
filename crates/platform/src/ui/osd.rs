//! 屏幕提示（OSD）：切换工作区时在鼠标所在显示器中央一闪而过的半透明小窗。
//!
//! 与 [`super::float_window`] 是两回事：悬浮窗常驻、可拖、接收点击；这里要的是
//! 不抢焦点、鼠标穿透、整窗淡出、跟随深浅色与 DPI，只在被叫到时短暂露面。两者只共用
//! 显示器几何（[`super::monitor`]），窗口本身各写各的，免得一个窗口过程里塞两套行为。
//!
//! 隐蔽性：`WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE` 不进任务栏与 Alt+Tab，也永远不成为
//! 前台窗口；`WS_EX_LAYERED | WS_EX_TRANSPARENT` 加上 `HTTRANSPARENT` 让鼠标直接穿透；
//! 它只是个普通窗口，不经过 Toast，不会留在通知中心里。窗口标题留空，
//! 「收录当前窗口」一类只认带标题窗口的流程也不会把它收进去。

use std::time::Instant;

use windows::Win32::Foundation::{
    COLORREF, ERROR_SUCCESS, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateFontW, CreatePen,
    CreateRoundRectRgn, CreateSolidBrush, DEFAULT_CHARSET, DEFAULT_PITCH, DT_CALCRECT, DT_CENTER,
    DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW,
    EndPaint, FF_DONTCARE, FW_NORMAL, FW_SEMIBOLD, HDC, HFONT, HGDIOBJ, InvalidateRect,
    MONITOR_DEFAULTTONEAREST, MonitorFromPoint, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID,
    RoundRect, SelectObject, SetBkMode, SetTextColor, SetWindowRgn, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetCursorPos, GetWindowLongPtrW,
    HTTRANSPARENT, HWND_TOPMOST, KillTimer, LWA_ALPHA, MA_NOACTIVATE, RegisterClassW, SW_HIDE,
    SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SetLayeredWindowAttributes, SetTimer, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, WM_DPICHANGED, WM_MOUSEACTIVATE, WM_NCDESTROY, WM_NCHITTEST,
    WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{PCWSTR, w};

use super::monitor::{self, ScreenRect};

/// 完全显示的停留时长，之后开始淡出。
pub const HOLD_MS: u32 = 800;
/// 淡出时长；与停留时长合计约 1 秒。
pub const FADE_MS: u32 = 250;
/// 淡出动画的帧间隔。
const FADE_TICK_MS: u32 = 15;
/// 完全显示时的整窗不透明度（0–255）：半透明，能隐约看到背后的内容。
pub const OPACITY: u8 = 235;

const HOLD_TIMER: usize = 1;
const FADE_TIMER: usize = 2;

/// 以下尺寸均为 96 DPI 下的逻辑像素，实际绘制前按显示器 DPI 缩放。
const PAD_X: i32 = 28;
const PAD_Y: i32 = 18;
const LINE_GAP: i32 = 4;
const CAPTION_PX: i32 = 14;
const TITLE_PX: i32 = 26;
const MIN_WIDTH: i32 = 220;
const CORNER: i32 = 16;
/// 面板最宽占显示器工作区宽度的比例（分子 / 分母）；再长的名字截断加省略号。
const MAX_WIDTH_RATIO: (i32, i32) = (3, 5);

/// 把 96 DPI 下的逻辑像素换算到给定 DPI，四舍五入。
pub fn scale(px: i32, dpi: u32) -> i32 {
    let dpi = if dpi == 0 { 96 } else { dpi as i32 };
    (px * dpi + 48) / 96
}

/// 面板宽度：两行文字中较宽的一行加左右内边距，夹在最小宽度与工作区比例上限之间。
/// 上限比最小宽度还小（极窄的屏幕）时取上限，保证不出屏。
pub fn panel_width(text_width: i32, dpi: u32, work_width: i32) -> i32 {
    let wanted = text_width + 2 * scale(PAD_X, dpi);
    let max = work_width * MAX_WIDTH_RATIO.0 / MAX_WIDTH_RATIO.1;
    wanted.max(scale(MIN_WIDTH, dpi)).min(max.max(1))
}

/// 面板左上角：在工作区内居中；面板比工作区还大时贴工作区左上角。
pub fn centered(work: ScreenRect, width: i32, height: i32) -> (i32, i32) {
    let x = work.left + (work.width() - width) / 2;
    let y = work.top + (work.height() - height) / 2;
    (x.max(work.left), y.max(work.top))
}

/// 淡出开始后 `elapsed_ms` 毫秒时的不透明度：从 [`OPACITY`] 线性降到 0。
pub fn fade_alpha(elapsed_ms: u32) -> u8 {
    if elapsed_ms >= FADE_MS {
        return 0;
    }
    let left = (FADE_MS - elapsed_ms) as u64;
    (OPACITY as u64 * left / FADE_MS as u64) as u8
}

/// 面板配色，跟随系统「应用模式」的深浅色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub background: COLORREF,
    pub border: COLORREF,
    pub caption: COLORREF,
    pub title: COLORREF,
}

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}

/// 深色与浅色两套配色，取自 Windows 11 浮出层的常用色值。
pub const fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            background: rgb(0x2C, 0x2C, 0x2C),
            border: rgb(0x45, 0x45, 0x45),
            caption: rgb(0xC5, 0xC5, 0xC5),
            title: rgb(0xFF, 0xFF, 0xFF),
        }
    } else {
        Palette {
            background: rgb(0xF9, 0xF9, 0xF9),
            border: rgb(0xD8, 0xD8, 0xD8),
            caption: rgb(0x5C, 0x5C, 0x5C),
            title: rgb(0x1A, 0x1A, 0x1A),
        }
    }
}

/// 系统「应用模式」是否为深色。读不到时按浅色处理（Windows 的默认值）。
pub fn system_uses_dark_theme() -> bool {
    let mut value = 1u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    result == ERROR_SUCCESS && value == 0
}

/// 按界面语言挑字体：中文用对应的 UI 字体，免得 GDI 字体链接挑出风格不搭的字形。
fn font_face() -> PCWSTR {
    match crate::i18n::lang() {
        crate::i18n::Lang::ZhCn => w!("Microsoft YaHei UI"),
        crate::i18n::Lang::ZhTw => w!("Microsoft JhengHei UI"),
        crate::i18n::Lang::En => w!("Segoe UI"),
    }
}

fn create_font(px: i32, weight: i32) -> HFONT {
    unsafe {
        CreateFontW(
            -px,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            font_face(),
        )
    }
}

struct OsdState {
    caption: Vec<u16>,
    title: Vec<u16>,
    caption_font: HFONT,
    title_font: HFONT,
    palette: Palette,
    dpi: u32,
    /// 两行文字各自占的高度，绘制时按它分行。
    caption_h: i32,
    title_h: i32,
    fade_started: Option<Instant>,
}

impl OsdState {
    fn release_fonts(&mut self) {
        unsafe {
            for font in [self.caption_font, self.title_font] {
                if !font.is_invalid() {
                    let _ = DeleteObject(font.into());
                }
            }
        }
        self.caption_font = HFONT::default();
        self.title_font = HFONT::default();
    }
}

/// 复用的提示窗口：首次显示时创建，之后每次切换只刷新内容与计时。
pub struct Osd {
    hwnd: HWND,
}

impl Osd {
    /// 创建（隐藏着的）提示窗口；须在拥有消息循环的线程上调用，失败返回 `None`。
    pub fn create() -> Option<Osd> {
        unsafe {
            let hinstance = GetModuleHandleW(PCWSTR::null()).ok()?;
            let class_name = w!("ZoneDeckDeckOsd");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(osd_wndproc),
                hInstance: hinstance.into(),
                lpszClassName: class_name,
                ..Default::default()
            };
            // 重复注册会失败，但类已在，不影响下面创建。
            RegisterClassW(&wc);

            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT,
                class_name,
                PCWSTR::null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(hinstance.into()),
                None,
            )
            .ok()?;

            let state = Box::new(OsdState {
                caption: Vec::new(),
                title: Vec::new(),
                caption_font: HFONT::default(),
                title_font: HFONT::default(),
                palette: palette(false),
                dpi: 96,
                caption_h: 0,
                title_h: 0,
                fade_started: None,
            });
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);
            Some(Osd { hwnd })
        }
    }

    /// 窗口句柄，供测试与日志使用。
    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    /// 在鼠标所在显示器中央显示两行文字：上方小字 `caption`，下方大字 `title`。
    ///
    /// 正在显示或淡出时调用：原地换内容、回到完全不透明并重新计时，不会叠出第二个窗口。
    pub fn show(&self, caption: &str, title: &str) {
        let Some(st) = osd_state(self.hwnd) else {
            return;
        };
        let mut pt = POINT::default();
        let _ = unsafe { GetCursorPos(&mut pt) };
        let work = monitor::at_point(pt.x, pt.y)
            .or_else(monitor::primary)
            .map(|m| m.work);
        let Some(work) = work else {
            return;
        };
        let dpi = monitor_dpi(pt);

        st.release_fonts();
        st.caption = caption.encode_utf16().collect();
        st.title = title.encode_utf16().collect();
        st.caption_font = create_font(scale(CAPTION_PX, dpi), FW_NORMAL.0 as i32);
        st.title_font = create_font(scale(TITLE_PX, dpi), FW_SEMIBOLD.0 as i32);
        st.palette = palette(system_uses_dark_theme());
        st.dpi = dpi;
        st.fade_started = None;

        let (caption_w, caption_h) = measure(&mut st.caption.clone(), st.caption_font);
        let (title_w, title_h) = measure(&mut st.title.clone(), st.title_font);
        st.caption_h = caption_h;
        st.title_h = title_h;

        let width = panel_width(caption_w.max(title_w), dpi, work.width());
        let height = 2 * scale(PAD_Y, dpi) + caption_h + scale(LINE_GAP, dpi) + title_h;
        let (x, y) = centered(work, width, height);
        let corner = scale(CORNER, dpi);

        unsafe {
            let _ = KillTimer(Some(self.hwnd), FADE_TIMER);
            let _ = SetLayeredWindowAttributes(self.hwnd, COLORREF(0), OPACITY, LWA_ALPHA);
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE,
            );
            // 区域归系统所有，不再由我们释放。+1：区域右下是开区间。
            let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, corner, corner);
            SetWindowRgn(self.hwnd, Some(region), true);
            let _ = InvalidateRect(Some(self.hwnd), None, true);
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            // 同一 id 再设一次即重置计时，连续切换时从头再停一轮。
            SetTimer(Some(self.hwnd), HOLD_TIMER, HOLD_MS, None);
        }
    }
}

impl Drop for Osd {
    fn drop(&mut self) {
        // WM_NCDESTROY 会同步释放 OsdState 与字体，此处只销毁窗口。
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn osd_state<'a>(hwnd: HWND) -> Option<&'a mut OsdState> {
    unsafe {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut OsdState;
        ptr.as_mut()
    }
}

/// 某点所在显示器的有效 DPI；查不到时按 96。代理进程声明了 Per-Monitor V2，
/// 这里拿到的就是该显示器的真实缩放。
fn monitor_dpi(pt: POINT) -> u32 {
    let (mut x, mut y) = (96u32, 96u32);
    unsafe {
        let monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y).is_err() {
            return 96;
        }
    }
    x
}

/// 量一行文字在给定字体下的宽高（像素）。
fn measure(text: &mut [u16], font: HFONT) -> (i32, i32) {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let old = SelectObject(dc, font.into());
        let mut rc = RECT::default();
        DrawTextW(dc, text, &mut rc, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        (rc.right - rc.left, rc.bottom - rc.top)
    }
}

fn draw_line(dc: HDC, text: &[u16], font: HFONT, color: COLORREF, rc: &mut RECT) {
    if text.is_empty() {
        return;
    }
    let mut buf = text.to_vec();
    unsafe {
        let old: HGDIOBJ = SelectObject(dc, font.into());
        SetTextColor(dc, color);
        DrawTextW(
            dc,
            &mut buf,
            rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
        );
        SelectObject(dc, old);
    }
}

fn paint(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        if let Some(st) = osd_state(hwnd) {
            let mut client = RECT::default();
            let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut client);
            let corner = scale(CORNER, st.dpi);

            let brush = CreateSolidBrush(st.palette.background);
            let pen = CreatePen(PS_SOLID, scale(1, st.dpi).max(1), st.palette.border);
            let old_brush = SelectObject(dc, brush.into());
            let old_pen = SelectObject(dc, pen.into());
            let _ = RoundRect(
                dc,
                client.left,
                client.top,
                client.right,
                client.bottom,
                corner,
                corner,
            );
            SelectObject(dc, old_brush);
            SelectObject(dc, old_pen);
            let _ = DeleteObject(brush.into());
            let _ = DeleteObject(pen.into());

            SetBkMode(dc, TRANSPARENT);
            let pad_x = scale(PAD_X, st.dpi);
            let top = client.top + scale(PAD_Y, st.dpi);
            let mut caption_rc = RECT {
                left: client.left + pad_x,
                top,
                right: client.right - pad_x,
                bottom: top + st.caption_h,
            };
            draw_line(
                dc,
                &st.caption,
                st.caption_font,
                st.palette.caption,
                &mut caption_rc,
            );
            let title_top = caption_rc.bottom + scale(LINE_GAP, st.dpi);
            let mut title_rc = RECT {
                left: client.left + pad_x,
                top: title_top,
                right: client.right - pad_x,
                bottom: title_top + st.title_h,
            };
            draw_line(
                dc,
                &st.title,
                st.title_font,
                st.palette.title,
                &mut title_rc,
            );
        }
        let _ = EndPaint(hwnd, &ps);
    }
}

fn on_timer(hwnd: HWND, id: usize) {
    let Some(st) = osd_state(hwnd) else {
        return;
    };
    unsafe {
        match id {
            HOLD_TIMER => {
                let _ = KillTimer(Some(hwnd), HOLD_TIMER);
                st.fade_started = Some(Instant::now());
                SetTimer(Some(hwnd), FADE_TIMER, FADE_TICK_MS, None);
            }
            FADE_TIMER => {
                let elapsed = st.fade_started.map_or(FADE_MS, |t| {
                    t.elapsed().as_millis().min(FADE_MS as u128) as u32
                });
                let alpha = fade_alpha(elapsed);
                if alpha == 0 {
                    let _ = KillTimer(Some(hwnd), FADE_TIMER);
                    st.fade_started = None;
                    let _ = ShowWindow(hwnd, SW_HIDE);
                } else {
                    let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA);
                }
            }
            _ => {}
        }
    }
}

unsafe extern "system" fn osd_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        WM_TIMER => {
            on_timer(hwnd, wparam.0);
            LRESULT(0)
        }
        // 鼠标穿透：命中测试一律交给下面的窗口。
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        // 每次显示都按目标显示器的 DPI 重新排版，不采纳系统建议的尺寸。
        WM_DPICHANGED => LRESULT(0),
        WM_NCDESTROY => {
            let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut OsdState;
            if !ptr.is_null() {
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    let mut state = Box::from_raw(ptr);
                    state.release_fonts();
                }
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetForegroundWindow, GetWindowLongW, GetWindowRect, IsWindowVisible,
    };

    const FHD: ScreenRect = ScreenRect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };

    #[test]
    fn scaling_follows_the_monitor_dpi() {
        assert_eq!(scale(26, 96), 26);
        assert_eq!(scale(26, 144), 39, "150%");
        assert_eq!(scale(26, 192), 52, "200%");
        assert_eq!(scale(14, 120), 18, "125% 四舍五入");
        assert_eq!(scale(26, 0), 26, "取不到 DPI 时按 96");
    }

    #[test]
    fn the_panel_is_centred_on_the_work_area() {
        assert_eq!(centered(FHD, 300, 100), (810, 470));
    }

    #[test]
    fn the_panel_is_centred_on_a_secondary_monitor_with_negative_origin() {
        let left = ScreenRect {
            left: -2560,
            top: -200,
            right: 0,
            bottom: 1240,
        };
        assert_eq!(centered(left, 400, 120), (-1480, 460));
    }

    #[test]
    fn an_oversized_panel_sticks_to_the_top_left_of_the_work_area() {
        let tiny = ScreenRect {
            left: 100,
            top: 50,
            right: 300,
            bottom: 150,
        };
        assert_eq!(centered(tiny, 400, 200), (100, 50));
    }

    #[test]
    fn panel_width_has_a_floor_and_a_ceiling() {
        assert_eq!(panel_width(10, 96, 1920), MIN_WIDTH, "短名字也有最小宽度");
        assert_eq!(panel_width(300, 96, 1920), 300 + 2 * PAD_X);
        assert_eq!(
            panel_width(5000, 96, 1920),
            1920 * 3 / 5,
            "超长名字不超过工作区宽度的 3/5"
        );
        assert_eq!(
            panel_width(10, 192, 1920),
            MIN_WIDTH * 2,
            "最小宽度随 DPI 放大"
        );
        assert!(panel_width(10, 96, 200) <= 200, "极窄的屏幕上也不出屏");
    }

    #[test]
    fn the_fade_goes_from_opaque_to_gone() {
        assert_eq!(fade_alpha(0), OPACITY);
        let mid = fade_alpha(FADE_MS / 2);
        assert!(mid > 0 && mid < OPACITY, "{mid}");
        assert_eq!(fade_alpha(FADE_MS), 0);
        assert_eq!(fade_alpha(FADE_MS * 10), 0);
        let mut last = u8::MAX;
        for t in (0..=FADE_MS).step_by(5) {
            let a = fade_alpha(t);
            assert!(a <= last, "不透明度只降不升");
            last = a;
        }
    }

    #[test]
    fn the_whole_flash_lasts_about_a_second() {
        let total = HOLD_MS + FADE_MS;
        assert!((800..=1300).contains(&total), "{total}ms");
    }

    #[test]
    fn dark_and_light_palettes_keep_text_readable() {
        fn luma(c: COLORREF) -> u32 {
            let (r, g, b) = (c.0 & 0xFF, (c.0 >> 8) & 0xFF, (c.0 >> 16) & 0xFF);
            (r * 299 + g * 587 + b * 114) / 1000
        }
        for dark in [true, false] {
            let p = palette(dark);
            let gap = luma(p.title).abs_diff(luma(p.background));
            assert!(gap > 150, "dark={dark}: 标题与背景对比不足 {gap}");
            let gap = luma(p.caption).abs_diff(luma(p.background));
            assert!(gap > 90, "dark={dark}: 小字与背景对比不足 {gap}");
        }
        assert!(luma(palette(true).background) < luma(palette(false).background));
    }

    #[test]
    fn reading_the_system_theme_does_not_panic() {
        let _ = system_uses_dark_theme();
    }

    /// 实窗验证样式位与「不抢焦点」：反复显示只用同一个窗口。
    #[test]
    fn the_window_never_takes_focus_and_is_reused() {
        let osd = Osd::create().expect("应能创建提示窗口");
        let hwnd = osd.hwnd();
        let ex = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
        for (flag, name) in [
            (WS_EX_TOOLWINDOW.0, "TOOLWINDOW：不进任务栏与 Alt+Tab"),
            (WS_EX_NOACTIVATE.0, "NOACTIVATE：不抢焦点"),
            (WS_EX_TRANSPARENT.0, "TRANSPARENT：鼠标穿透"),
            (WS_EX_LAYERED.0, "LAYERED：半透明与淡出"),
            (WS_EX_TOPMOST.0, "TOPMOST：置顶"),
        ] {
            assert_ne!(ex & flag, 0, "缺少 {name}");
        }
        assert!(
            !unsafe { IsWindowVisible(hwnd) }.as_bool(),
            "创建后先不露面"
        );

        let before = unsafe { GetForegroundWindow() };
        osd.show("工作区 2 / 3", "摸鱼");
        assert!(unsafe { IsWindowVisible(hwnd) }.as_bool());
        assert_ne!(unsafe { GetForegroundWindow() }, hwnd, "不能成为前台窗口");
        assert_eq!(unsafe { GetForegroundWindow() }, before, "前台窗口不变");

        let mut first = RECT::default();
        let _ = unsafe { GetWindowRect(hwnd, &mut first) };
        osd.show(
            "Workspace 3 of 3",
            "A much longer workspace name than before",
        );
        let mut second = RECT::default();
        let _ = unsafe { GetWindowRect(hwnd, &mut second) };
        assert!(
            second.right - second.left >= first.right - first.left,
            "内容变长，同一窗口随之变宽"
        );
    }
}
