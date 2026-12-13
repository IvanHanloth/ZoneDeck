//! 访问密码输入框：要放出设了密码的一组窗口时，在鼠标所在显示器中央弹出的置顶小窗。
//!
//! 非模态：代理窗口的消息过程在重入时会丢消息，这里绝不能自己跑消息循环。提交与取消都
//! 投递 [`WM_GUARD_PROMPT`] 给代理窗口，由它取走输入去校验；Tab、Enter、Esc 靠代理的消息
//! 循环先过一遍 [`translate`]。
//!
//! 外观自绘：核心的清单没有启用新版公共控件，系统按钮是老式立体样式，也不跟随深色；
//! GDI 的圆角没有抗锯齿，圆角矩形逐像素算好再贴上去，见 [`rounded`]。标题栏并进客户区，
//! 拖动上半截即可挪窗。

use std::cell::Cell;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, CLIP_DEFAULT_PRECIS,
    COLOR_GRAYTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT,
    CreateFontW, CreateSolidBrush, DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER,
    DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, EndPaint, FF_DONTCARE,
    FW_NORMAL, FW_SEMIBOLD, FillRect, GetSysColor, HBRUSH, HDC, HFONT, InvalidateRect,
    OUT_DEFAULT_PRECIS, PAINTSTRUCT, SelectObject, SetBkColor, SetBkMode, SetDIBitsToDevice,
    SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::Controls::{
    DRAWITEMSTRUCT, EM_SETPASSWORDCHAR, MARGINS, ODS_DISABLED, ODS_FOCUS, ODS_SELECTED,
    WM_MOUSELEAVE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetFocus, GetKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS,
    KEYBDINPUT, KEYEVENTF_KEYUP, ReleaseCapture, SendInput, SetCapture, SetFocus, TME_LEAVE,
    TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY, VK_CAPITAL, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BS_OWNERDRAW, CREATESTRUCTW, CallWindowProcW, CreateWindowExW, DC_HASDEFID, DM_GETDEFID,
    DefWindowProcW, DestroyWindow, EN_CHANGE, EN_KILLFOCUS, EN_SETFOCUS, ES_AUTOHSCROLL,
    ES_PASSWORD, GWLP_USERDATA, GWLP_WNDPROC, GetClassNameW, GetClientRect, GetCursorPos,
    GetForegroundWindow, GetParent, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW,
    GetWindowTextW, HMENU, HTCAPTION, HTCLIENT, HWND_TOPMOST, IDC_ARROW, IDCANCEL, IDOK,
    IsDialogMessageW, IsWindowVisible, LoadCursorW, MSG, PostMessageW, RegisterClassW,
    SPI_GETHIGHCONTRAST, SW_HIDE, SW_SHOW, SW_SHOWNA, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
    SWP_NOZORDER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SendMessageW, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, SystemParametersInfoW,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_ACTIVATE, WM_APP, WM_CAPTURECHANGED, WM_CLOSE, WM_COMMAND,
    WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DPICHANGED, WM_DRAWITEM, WM_ERASEBKGND, WM_KEYDOWN,
    WM_KEYUP, WM_KILLFOCUS, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_NCCALCSIZE, WM_NCCREATE, WM_NCDESTROY, WM_NCHITTEST, WM_PAINT, WM_SETFOCUS, WM_SETFONT,
    WNDCLASSW, WNDPROC, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_EX_CONTROLPARENT,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};
use windows::core::{PCWSTR, w};

use super::monitor;
use super::osd::{Palette, centered, create_font, monitor_dpi, palette, rgb, scale};
use crate::i18n::{self, Msg};
use crate::input::OWN_KEY_TAG;
use crate::secret;
use crate::wide::to_wide_null;

/// 用户提交或取消；`wparam` 为 [`PROMPT_SUBMIT`] / [`PROMPT_CANCEL`]，
/// `lparam` 为输入框句柄，供代理认出已关掉的输入框留下的消息。
pub const WM_GUARD_PROMPT: u32 = WM_APP + 9;
pub const PROMPT_SUBMIT: usize = 1;
pub const PROMPT_CANCEL: usize = 2;

/// 输入框的窗口类名。
pub const GUARD_PROMPT_CLASS: &str = "ZoneDeckGuardPrompt";

/// 密码栏的控件 ID；集成测试据此往里填密码。
pub const ID_EDIT: i32 = 100;
const ID_NAME: i32 = 101;
const ID_HINT: i32 = 102;
const ID_NOTE: i32 = 103;
const ID_REVEAL: i32 = 104;

/// 以下尺寸均为 96 DPI 下的逻辑像素。
const WIDTH: i32 = 340;
const HEIGHT: i32 = 216;
const PAD: i32 = 24;
/// 左上角锁形图标的底板。
const BADGE_TOP: i32 = 22;
const BADGE: i32 = 40;
const FIELD_TOP: i32 = 80;
const FIELD_HEIGHT: i32 = 36;
/// 放按钮的底栏从这里开始；以上的空白处可拖动窗口。
const FOOTER_TOP: i32 = 152;
const BUTTON_GAP: i32 = 8;

/// 图标字体里的字形。
const GLYPH_LOCK: &str = "\u{E72E}";
const GLYPH_EYE: &str = "\u{E7B3}";
const MASK: char = '●';

/// `tpcshrd.h` 里的触摸手势查询，windows crate 没有收在常用模块里。
const WM_TABLET_QUERYSYSTEMGESTURESTATUS: u32 = 0x02CC;
const TABLET_DISABLE_PRESSANDHOLD: isize = 1;

thread_local! {
    /// 本线程上开着的输入框，供消息循环派发对话框按键。
    static OPEN: Cell<isize> = const { Cell::new(0) };
}

/// 是不是密码输入框。按窗口类认，别的进程（配置程序的窗口列表）也认得出。
pub fn is_guard_prompt(hwnd: HWND) -> bool {
    let mut buf = [0u16; 32];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    len > 0
        && GUARD_PROMPT_CLASS
            .encode_utf16()
            .eq(buf[..len as usize].iter().copied())
}

/// 消息循环里先过这一道：输入框开着时由它处理 Tab、Enter 与 Esc。返回是否已处理。
pub fn translate(msg: &MSG) -> bool {
    let raw = OPEN.get();
    if raw == 0 {
        return false;
    }
    let hwnd = hwnd_of(raw);
    if matches!(msg.message, WM_KEYDOWN | WM_KEYUP) && msg.wParam.0 == VK_CAPITAL.0 as usize {
        refresh_note(hwnd);
    }
    unsafe { IsDialogMessageW(hwnd, msg) }.as_bool()
}

fn hwnd_of(raw: isize) -> HWND {
    HWND(raw as *mut std::ffi::c_void)
}

#[derive(Clone, Copy)]
struct Colors {
    base: Palette,
    /// 底栏的底色。
    footer: COLORREF,
    /// 密码栏的底色。
    field: COLORREF,
    button: COLORREF,
    accent: COLORREF,
    on_accent: COLORREF,
    /// 「解锁」不可用时的底色与文字。
    disabled: COLORREF,
    on_disabled: COLORREF,
    error: COLORREF,
}

const fn colors(dark: bool) -> Colors {
    if dark {
        Colors {
            base: palette(true),
            footer: rgb(0x20, 0x20, 0x20),
            field: rgb(0x1F, 0x1F, 0x1F),
            button: rgb(0x37, 0x37, 0x37),
            accent: rgb(0x4C, 0xC2, 0xFF),
            on_accent: rgb(0x00, 0x00, 0x00),
            disabled: rgb(0x3F, 0x3F, 0x3F),
            on_disabled: rgb(0x9A, 0x9A, 0x9A),
            error: rgb(0xFF, 0x99, 0xA4),
        }
    } else {
        Colors {
            base: palette(false),
            footer: rgb(0xEE, 0xEE, 0xEE),
            field: rgb(0xFF, 0xFF, 0xFF),
            button: rgb(0xFD, 0xFD, 0xFD),
            accent: rgb(0x00, 0x5F, 0xB8),
            on_accent: rgb(0xFF, 0xFF, 0xFF),
            disabled: rgb(0xD0, 0xD0, 0xD0),
            on_disabled: rgb(0x6B, 0x6B, 0x6B),
            error: rgb(0xC4, 0x2B, 0x1C),
        }
    }
}

/// 系统开着对比度主题时改用它的颜色，固定的深浅两套在那里可能看不清。
fn contrast_colors() -> Option<Colors> {
    let mut info = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            info.cbSize,
            Some((&raw mut info).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    (read.is_ok() && info.dwFlags.contains(HCF_HIGHCONTRASTON)).then(system_colors)
}

fn system_colors() -> Colors {
    let color = |index| COLORREF(unsafe { GetSysColor(index) });
    let (window, text) = (color(COLOR_WINDOW), color(COLOR_WINDOWTEXT));
    Colors {
        base: Palette {
            background: window,
            border: text,
            caption: text,
            title: text,
        },
        footer: window,
        field: window,
        button: window,
        accent: color(COLOR_HIGHLIGHT),
        on_accent: color(COLOR_HIGHLIGHTTEXT),
        disabled: window,
        on_disabled: color(COLOR_GRAYTEXT),
        error: text,
    }
}

/// 从 `a` 到 `b` 按 `t`（0–1）混色。
fn mix(a: COLORREF, b: COLORREF, t: f32) -> COLORREF {
    let channel = |shift: u32| {
        let (x, y) = ((a.0 >> shift & 0xFF) as f32, (b.0 >> shift & 0xFF) as f32);
        ((x + (y - x) * t.clamp(0.0, 1.0)).round() as u32) << shift
    };
    COLORREF(channel(0) | channel(8) | channel(16))
}

struct State {
    agent: HWND,
    edit: HWND,
    name: HWND,
    hint: HWND,
    /// 密码栏下面那行：输错了或大写锁定开着。
    note: HWND,
    note_text: &'static str,
    reveal: HWND,
    ok: HWND,
    cancel: HWND,
    /// 鼠标停在哪个按钮上。
    hot: HWND,
    /// 系统按钮原来的窗口过程。
    button_proc: WNDPROC,
    /// 刚输错，还没开始重输。
    wrong: bool,
    /// 按着小眼睛，正显示明文。
    revealed: bool,
    dpi: u32,
    colors: Colors,
    background: HBRUSH,
    field: HBRUSH,
    /// 依次为标题、正文、小字、图标。
    fonts: [HFONT; 4],
}

impl State {
    fn new(agent: HWND, dpi: u32, colors: Colors) -> Self {
        Self {
            agent,
            edit: HWND::default(),
            name: HWND::default(),
            hint: HWND::default(),
            note: HWND::default(),
            note_text: "",
            reveal: HWND::default(),
            ok: HWND::default(),
            cancel: HWND::default(),
            hot: HWND::default(),
            button_proc: None,
            wrong: false,
            revealed: false,
            dpi,
            colors,
            background: unsafe { CreateSolidBrush(colors.base.background) },
            field: unsafe { CreateSolidBrush(colors.field) },
            fonts: [HFONT::default(); 4],
        }
    }

    /// 密码栏外面那圈边框的位置。
    fn field_rect(&self) -> RECT {
        let s = |px| scale(px, self.dpi);
        RECT {
            left: s(PAD),
            top: s(FIELD_TOP),
            right: s(WIDTH - PAD),
            bottom: s(FIELD_TOP + FIELD_HEIGHT),
        }
    }

    /// 按当前 DPI 换字体并摆放控件。
    fn layout(&mut self) {
        let s = |px| scale(px, self.dpi);
        let fonts = [
            create_font(s(16), FW_SEMIBOLD.0 as i32),
            create_font(s(14), FW_NORMAL.0 as i32),
            create_font(s(12), FW_NORMAL.0 as i32),
            create_glyph_font(s(16)),
        ];
        let [name_font, text_font, small_font, glyph_font] = fonts;
        let text_left = PAD + BADGE + 12;
        let text_width = WIDTH - PAD - text_left;
        let button_top = FOOTER_TOP + 16;
        let button_width = (WIDTH - 2 * PAD - BUTTON_GAP) / 2;
        let cancel_left = PAD + button_width + BUTTON_GAP;
        for (hwnd, font, x, y, width, height) in [
            (self.name, name_font, text_left, 20, text_width, 24),
            (self.hint, small_font, text_left, 45, text_width, 18),
            (
                self.edit,
                text_font,
                PAD + 12,
                FIELD_TOP + 8,
                WIDTH - 2 * PAD - 12 - 40,
                20,
            ),
            (
                self.reveal,
                glyph_font,
                WIDTH - PAD - 36,
                FIELD_TOP + 4,
                32,
                28,
            ),
            (self.note, small_font, PAD, 122, WIDTH - 2 * PAD, 18),
            (self.ok, text_font, PAD, button_top, button_width, 32),
            (
                self.cancel,
                text_font,
                cancel_left,
                button_top,
                button_width,
                32,
            ),
        ] {
            unsafe {
                SendMessageW(
                    hwnd,
                    WM_SETFONT,
                    Some(WPARAM(font.0 as usize)),
                    Some(LPARAM(1)),
                );
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    s(x),
                    s(y),
                    s(width),
                    s(height),
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
        // 控件都换上新字体之后才能删旧的。
        release_fonts(std::mem::replace(&mut self.fonts, fonts));
    }

    /// 上半截的空白处可拖动窗口，密码栏连同它的留白除外。
    fn hit_test(&self, x: i32, y: i32) -> u32 {
        let field = self.field_rect();
        let in_field =
            (field.left..field.right).contains(&x) && (field.top..field.bottom).contains(&y);
        if y < scale(FOOTER_TOP, self.dpi) && !in_field {
            HTCAPTION
        } else {
            HTCLIENT
        }
    }

    fn has_text(&self) -> bool {
        unsafe { GetWindowTextLengthW(self.edit) > 0 }
    }
}

impl Drop for State {
    fn drop(&mut self) {
        release_fonts(self.fonts);
        unsafe {
            let _ = DeleteObject(self.background.into());
            let _ = DeleteObject(self.field.into());
        }
    }
}

fn release_fonts(fonts: [HFONT; 4]) {
    for font in fonts {
        if !font.is_invalid() {
            unsafe {
                let _ = DeleteObject(font.into());
            }
        }
    }
}

/// 图标字体，Windows 10 与 11 都自带。
fn create_glyph_font(px: i32) -> HFONT {
    unsafe {
        CreateFontW(
            -px,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            w!("Segoe MDL2 Assets"),
        )
    }
}

/// 密码栏的内容变了：没输入时「解锁」不可用、小眼睛不出现；一开始重输就收起错误提示。
///
/// 这里与下面几个函数都先记好状态、抄出句柄，再调会重入窗口过程的 API，
/// 免得两处同时拿着状态的可变引用。
fn on_text_changed(hwnd: HWND) {
    let Some(st) = state_of(hwnd) else {
        return;
    };
    let has_text = st.has_text();
    if has_text {
        st.wrong = false;
    }
    let (ok, reveal) = (st.ok, st.reveal);
    unsafe {
        let _ = EnableWindow(ok, has_text);
        let _ = ShowWindow(reveal, if has_text { SW_SHOWNA } else { SW_HIDE });
    }
    if !has_text {
        set_revealed(hwnd, false);
    }
    refresh_note(hwnd);
}

fn set_revealed(hwnd: HWND, on: bool) {
    let Some(st) = state_of(hwnd) else {
        return;
    };
    if st.revealed == on {
        return;
    }
    st.revealed = on;
    let (edit, reveal) = (st.edit, st.reveal);
    let mask = if on { 0 } else { MASK as usize };
    unsafe {
        SendMessageW(edit, EM_SETPASSWORDCHAR, Some(WPARAM(mask)), None);
        let _ = InvalidateRect(Some(edit), None, true);
        let _ = InvalidateRect(Some(reveal), None, false);
    }
}

fn set_hot(hwnd: HWND, button: HWND) {
    let Some(st) = state_of(hwnd) else {
        return;
    };
    let old = std::mem::replace(&mut st.hot, button);
    for changed in [old, button] {
        if old != button && !changed.is_invalid() {
            unsafe {
                let _ = InvalidateRect(Some(changed), None, false);
            }
        }
    }
}

/// 更新密码栏下面那行提示。
fn refresh_note(hwnd: HWND) {
    let Some(st) = state_of(hwnd) else {
        return;
    };
    let caps = unsafe { GetKeyState(VK_CAPITAL.0 as i32) } & 1 != 0;
    let text = if st.wrong {
        i18n::t(Msg::GuardPromptWrong)
    } else if caps {
        i18n::t(Msg::GuardPromptCapsLock)
    } else {
        ""
    };
    let field = st.field_rect();
    unsafe {
        if st.note_text != text {
            st.note_text = text;
            let text = to_wide_null(text);
            let _ = SetWindowTextW(st.note, PCWSTR(text.as_ptr()));
        }
        let _ = InvalidateRect(Some(hwnd), Some(&field), false);
    }
}

/// 开着的密码输入框；丢弃即关闭，并把焦点还给弹出前的那个窗口。
pub struct GuardPrompt {
    hwnd: HWND,
    edit: HWND,
    previous: HWND,
    take_focus: bool,
}

impl GuardPrompt {
    /// 弹出输入框；`title` 写在最上面，旁人也看得见，不要放要解锁的那一组的名字。
    /// 须在拥有消息循环的线程上调用。
    /// `take_focus` 为假时只显示、不抢焦点，供自动化测试用。
    pub fn open(agent: HWND, title: &str, take_focus: bool) -> Option<GuardPrompt> {
        Self::create(
            agent,
            title,
            take_focus,
            super::osd::system_uses_dark_theme(),
            contrast_colors(),
        )
    }

    fn create(
        agent: HWND,
        heading: &str,
        take_focus: bool,
        dark: bool,
        contrast: Option<Colors>,
    ) -> Option<GuardPrompt> {
        unsafe {
            let hinstance = GetModuleHandleW(PCWSTR::null()).ok()?;
            let class_name = to_wide_null(GUARD_PROMPT_CLASS);
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wndproc),
                hInstance: hinstance.into(),
                lpszClassName: PCWSTR(class_name.as_ptr()),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                ..Default::default()
            };
            // 重复注册会失败，但类已在，不影响下面创建。
            RegisterClassW(&wc);

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let work = monitor::at_point(pt.x, pt.y)
                .or_else(monitor::primary)
                .map(|m| m.work)?;
            let dpi = monitor_dpi(pt);
            let (width, height) = (scale(WIDTH, dpi), scale(HEIGHT, dpi));
            let (x, y) = centered(work, width, height);

            let title = to_wide_null(i18n::t(Msg::GuardPromptTitle));
            // 从 WM_NCCREATE 起归窗口所有，WM_NCDESTROY 时释放。
            let state = Box::into_raw(Box::new(State::new(
                agent,
                dpi,
                contrast.unwrap_or(colors(dark)),
            )));
            let previous = GetForegroundWindow();
            let hwnd = CreateWindowExW(
                EX_STYLE,
                PCWSTR(class_name.as_ptr()),
                PCWSTR(title.as_ptr()),
                STYLE,
                x,
                y,
                width,
                height,
                None,
                None,
                Some(hinstance.into()),
                Some(state as *const std::ffi::c_void),
            )
            .ok()?;
            // 往下任何一步失败都随它的 Drop 销毁窗口。
            let mut prompt = GuardPrompt {
                hwnd,
                edit: HWND::default(),
                previous,
                take_focus,
            };
            let on = windows::core::BOOL::from(dark);
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&raw const on).cast(),
                size_of_val(&on) as u32,
            );
            // 没有了标题栏，阴影与圆角要另外讨：前者靠往客户区延伸一点边框，后者只有 Windows 11 有。
            let _ = DwmExtendFrameIntoClientArea(
                hwnd,
                &MARGINS {
                    cyBottomHeight: 1,
                    ..Default::default()
                },
            );
            let round = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&raw const round).cast(),
                size_of_val(&round) as u32,
            );

            // 建立次序即 Tab 次序；标题紧挨在密码栏前面，读屏软件拿它当密码栏的名字。
            const SS_NOPREFIX: u32 = 0x80;
            const SS_ENDELLIPSIS: u32 = 0x4000;
            let label = WINDOW_STYLE(SS_NOPREFIX | SS_ENDELLIPSIS);
            let password = WINDOW_STYLE((ES_PASSWORD | ES_AUTOHSCROLL) as u32) | WS_TABSTOP;
            let button = WINDOW_STYLE(BS_OWNERDRAW as u32) | WS_TABSTOP;
            let st = state_of(hwnd)?;
            let hint = i18n::t(Msg::GuardPromptHint);
            st.hint = child(hwnd, w!("STATIC"), hint, label, ID_HINT)?;
            st.name = child(hwnd, w!("STATIC"), heading, label, ID_NAME)?;
            st.edit = child(hwnd, w!("EDIT"), "", password, ID_EDIT)?;
            let reveal = i18n::t(Msg::GuardPromptReveal);
            st.reveal = child(hwnd, w!("BUTTON"), reveal, button, ID_REVEAL)?;
            st.note = child(hwnd, w!("STATIC"), "", label, ID_NOTE)?;
            let (ok, cancel) = (i18n::t(Msg::GuardPromptOk), i18n::t(Msg::GuardPromptCancel));
            st.ok = child(hwnd, w!("BUTTON"), ok, button, IDOK.0)?;
            st.cancel = child(hwnd, w!("BUTTON"), cancel, button, IDCANCEL.0)?;
            for button in [st.reveal, st.ok, st.cancel] {
                let old =
                    SetWindowLongPtrW(button, GWLP_WNDPROC, button_wndproc as *const () as isize);
                st.button_proc = std::mem::transmute::<isize, WNDPROC>(old);
            }
            SendMessageW(
                st.edit,
                EM_SETPASSWORDCHAR,
                Some(WPARAM(MASK as usize)),
                None,
            );
            st.layout();
            on_text_changed(hwnd);
            prompt.edit = st.edit;

            OPEN.set(hwnd.0 as isize);
            let how = if take_focus {
                SW_SHOW
            } else {
                SW_SHOWNOACTIVATE
            };
            let _ = ShowWindow(hwnd, how);
            prompt.focus();
            Some(prompt)
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    /// 把输入框带到前台并让光标落在密码栏里。
    pub fn focus(&self) {
        if !self.take_focus {
            return;
        }
        unsafe {
            if GetForegroundWindow() != self.hwnd {
                let _ = SetForegroundWindow(self.hwnd);
            }
            if GetForegroundWindow() != self.hwnd {
                // 前台锁只放行最近产生过输入的进程：补一次没有含义的按键再试。
                tap_unassigned_key();
                let _ = SetForegroundWindow(self.hwnd);
            }
            let _ = SetFocus(Some(self.edit));
        }
    }

    /// 取走输入的密码并清空密码栏；没输入时返回 `None`。用完须交给 [`secret::wipe_text`]。
    pub fn take_text(&self) -> Option<String> {
        unsafe {
            let len = GetWindowTextLengthW(self.edit);
            if len <= 0 {
                return None;
            }
            let mut buf = vec![0u16; len as usize + 1];
            let read = GetWindowTextW(self.edit, &mut buf);
            let text = String::from_utf16_lossy(&buf[..read.max(0) as usize]);
            secret::wipe(&mut buf);
            let _ = SetWindowTextW(self.edit, w!(""));
            (!text.is_empty()).then_some(text)
        }
    }

    /// 提示密码不对，等用户重输。
    pub fn reject(&self) {
        if let Some(st) = state_of(self.hwnd) {
            st.wrong = true;
        }
        refresh_note(self.hwnd);
        self.focus();
    }
}

impl Drop for GuardPrompt {
    fn drop(&mut self) {
        unsafe {
            if OPEN.get() == self.hwnd.0 as isize {
                OPEN.set(0);
            }
            if GetForegroundWindow() == self.hwnd && IsWindowVisible(self.previous).as_bool() {
                let _ = SetForegroundWindow(self.previous);
            }
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

const STYLE: WINDOW_STYLE =
    WINDOW_STYLE(WS_POPUP.0 | WS_CAPTION.0 | WS_SYSMENU.0 | WS_CLIPCHILDREN.0);
const EX_STYLE: WINDOW_EX_STYLE =
    WINDOW_EX_STYLE(WS_EX_TOPMOST.0 | WS_EX_TOOLWINDOW.0 | WS_EX_CONTROLPARENT.0);

fn child(parent: HWND, class: PCWSTR, text: &str, style: WINDOW_STYLE, id: i32) -> Option<HWND> {
    let text = to_wide_null(text);
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            PCWSTR(text.as_ptr()),
            WS_CHILD | WS_VISIBLE | style,
            0,
            0,
            0,
            0,
            Some(parent),
            Some(HMENU(id as isize as *mut std::ffi::c_void)),
            None,
            None,
        )
        .ok()
    }
}

/// 按一下没有分配含义的虚拟键（0xE8），任何程序都不会对它有反应。
fn tap_unassigned_key() {
    let key = |flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(0xE8),
                dwFlags: flags,
                dwExtraInfo: OWN_KEY_TAG,
                ..Default::default()
            },
        },
    };
    let inputs = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    unsafe {
        SendInput(&inputs, size_of::<INPUT>() as i32);
    }
}

fn state_of<'a>(hwnd: HWND) -> Option<&'a mut State> {
    unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State).as_mut() }
}

/// 圆角矩形的画法。
struct Rounded {
    radius: i32,
    fill: COLORREF,
    border: COLORREF,
    border_width: i32,
    /// 圆角外面露出的底色。
    backdrop: COLORREF,
    /// 底边加粗的一道，颜色与粗细。
    underline: Option<(COLORREF, i32)>,
}

impl Rounded {
    /// `x`、`y` 处那个像素的颜色：按它到圆角矩形边缘的距离估算覆盖了多少。
    fn pixel(&self, x: i32, y: i32, width: i32, height: i32) -> COLORREF {
        let (half_w, half_h) = (width as f32 / 2.0, height as f32 / 2.0);
        let r = (self.radius as f32).min(half_w).min(half_h);
        let dx = (x as f32 + 0.5 - half_w).abs() - (half_w - r);
        let dy = (y as f32 + 0.5 - half_h).abs() - (half_h - r);
        let outside = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r;
        let covered = (0.5 - outside).clamp(0.0, 1.0);
        let inner = (0.5 - outside - self.border_width as f32).clamp(0.0, 1.0);
        match self.underline {
            Some((color, thick)) if y >= height - thick => mix(self.backdrop, color, covered),
            _ => mix(mix(self.backdrop, self.border, covered), self.fill, inner),
        }
    }
}

/// 画一个边缘平滑的圆角矩形。
fn rounded(dc: HDC, rc: &RECT, shape: &Rounded) {
    let (width, height) = (rc.right - rc.left, rc.bottom - rc.top);
    if width <= 0 || height <= 0 {
        return;
    }
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        for x in 0..width {
            // COLORREF 是 0x00BBGGRR，位图要 0x00RRGGBB。
            pixels.push(shape.pixel(x, y, width, height).0.swap_bytes() >> 8);
        }
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            // 负数表示从上往下存。
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        SetDIBitsToDevice(
            dc,
            rc.left,
            rc.top,
            width as u32,
            height as u32,
            0,
            0,
            0,
            height as u32,
            pixels.as_ptr().cast(),
            &info,
            DIB_RGB_COLORS,
        );
    }
}

fn draw_centered(dc: HDC, rc: &RECT, text: &str, font: HFONT, color: COLORREF) {
    let mut text: Vec<u16> = text.encode_utf16().collect();
    let mut rc = *rc;
    unsafe {
        let old = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, color);
        DrawTextW(
            dc,
            &mut text,
            &mut rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(dc, old);
    }
}

fn erase(hwnd: HWND, dc: HDC, st: &State) {
    let mut rc = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut rc);
        FillRect(dc, &rc, st.background);
        rc.top = scale(FOOTER_TOP, st.dpi);
        let footer = CreateSolidBrush(st.colors.footer);
        FillRect(dc, &rc, footer);
        let _ = DeleteObject(footer.into());
    }
}

fn paint(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        if let Some(st) = state_of(hwnd) {
            let s = |px| scale(px, st.dpi);
            let c = &st.colors;
            let tint = mix(c.base.background, c.accent, 0.16);
            let badge = RECT {
                left: s(PAD),
                top: s(BADGE_TOP),
                right: s(PAD + BADGE),
                bottom: s(BADGE_TOP + BADGE),
            };
            let shape = Rounded {
                radius: s(8),
                fill: tint,
                border: tint,
                border_width: 0,
                backdrop: c.base.background,
                underline: None,
            };
            rounded(dc, &badge, &shape);
            draw_centered(dc, &badge, GLYPH_LOCK, st.fonts[3], c.accent);

            let underline = if st.wrong {
                Some((c.error, s(2)))
            } else if GetFocus() == st.edit {
                Some((c.accent, s(2)))
            } else {
                None
            };
            let shape = Rounded {
                radius: s(4),
                fill: c.field,
                border: c.base.border,
                border_width: s(1),
                backdrop: c.base.background,
                underline,
            };
            rounded(dc, &st.field_rect(), &shape);
        }
        let _ = EndPaint(hwnd, &ps);
    }
}

fn draw_button(st: &State, item: &DRAWITEMSTRUCT) {
    let c = &st.colors;
    let has = |flag: u32| item.itemState.0 & flag != 0;
    let hot = st.hot == item.hwndItem;
    let s = |px| scale(px, st.dpi);
    if item.CtlID == ID_REVEAL as u32 {
        let t = match (st.revealed, hot) {
            (true, _) => 0.14,
            (false, true) => 0.08,
            (false, false) => 0.0,
        };
        let fill = mix(c.field, c.base.title, t);
        let shape = Rounded {
            radius: s(4),
            fill,
            border: if has(ODS_FOCUS.0) { c.base.title } else { fill },
            border_width: s(1),
            backdrop: c.field,
            underline: None,
        };
        rounded(item.hDC, &item.rcItem, &shape);
        let color = if st.revealed {
            c.accent
        } else {
            c.base.caption
        };
        draw_centered(item.hDC, &item.rcItem, GLYPH_EYE, st.fonts[3], color);
        return;
    }

    let primary = item.CtlID == IDOK.0 as u32;
    let disabled = has(ODS_DISABLED.0);
    let (fill, text, label) = match (primary, disabled) {
        (true, true) => (c.disabled, c.on_disabled, Msg::GuardPromptOk),
        (true, false) => (c.accent, c.on_accent, Msg::GuardPromptOk),
        _ => (c.button, c.base.title, Msg::GuardPromptCancel),
    };
    // 悬停与按下都往背景靠拢，按下更明显。
    let fill = match (has(ODS_SELECTED.0), hot && !disabled) {
        (true, _) => mix(fill, c.footer, 0.35),
        (false, true) => mix(fill, c.footer, 0.16),
        (false, false) => fill,
    };
    let focused = has(ODS_FOCUS.0);
    let border = match (focused, primary) {
        (true, _) => c.base.title,
        (false, true) => fill,
        (false, false) => c.base.border,
    };
    let shape = Rounded {
        radius: s(4),
        fill,
        border,
        border_width: s(if focused { 2 } else { 1 }),
        backdrop: c.footer,
        underline: None,
    };
    rounded(item.hDC, &item.rcItem, &shape);
    draw_centered(item.hDC, &item.rcItem, i18n::t(label), st.fonts[1], text);
}

/// 按钮在系统行为之外：跟踪鼠标悬停；小眼睛按住鼠标或空格才显示明文，
/// 用鼠标按时不把焦点从密码栏抢走。
unsafe extern "system" fn button_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let parent = unsafe { GetParent(hwnd) }.unwrap_or_default();
    let Some((original, hot, reveal)) =
        state_of(parent).map(|st| (st.button_proc, st.hot, st.reveal))
    else {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    };
    let is_space = wparam.0 == VK_SPACE.0 as usize;
    match msg {
        WM_MOUSEMOVE if hot != hwnd => {
            set_hot(parent, hwnd);
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            unsafe {
                let _ = TrackMouseEvent(&mut track);
            }
        }
        WM_MOUSELEAVE if hot == hwnd => set_hot(parent, HWND::default()),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if hwnd == reveal => {
            set_revealed(parent, true);
            unsafe { SetCapture(hwnd) };
            return LRESULT(0);
        }
        WM_LBUTTONUP | WM_CAPTURECHANGED if hwnd == reveal => {
            set_revealed(parent, false);
            if msg == WM_LBUTTONUP {
                unsafe {
                    let _ = ReleaseCapture();
                }
            }
            return LRESULT(0);
        }
        WM_KEYDOWN | WM_KEYUP if hwnd == reveal && is_space => {
            set_revealed(parent, msg == WM_KEYDOWN);
            return LRESULT(0);
        }
        WM_KILLFOCUS if hwnd == reveal => set_revealed(parent, false),
        // 触摸屏上按住不放默认算右键，收不到按下；关掉它，按住才有用。
        WM_TABLET_QUERYSYSTEMGESTURESTATUS if hwnd == reveal => {
            return LRESULT(TABLET_DISABLE_PRESSANDHOLD);
        }
        _ => {}
    }
    unsafe { CallWindowProcW(original, hwnd, msg, wparam, lparam) }
}

fn post(hwnd: HWND, what: usize) {
    if let Some(st) = state_of(hwnd) {
        unsafe {
            let _ = PostMessageW(
                Some(st.agent),
                WM_GUARD_PROMPT,
                WPARAM(what),
                LPARAM(hwnd.0 as isize),
            );
        }
    }
}

/// 光标放回密码栏。
fn focus_edit(hwnd: HWND) {
    if let Some(st) = state_of(hwnd) {
        unsafe {
            let _ = SetFocus(Some(st.edit));
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let default = || unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    match msg {
        WM_NCCREATE => {
            unsafe {
                let create = &*(lparam.0 as *const CREATESTRUCTW);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
            }
            default()
        }
        // 标题栏那一块也归客户区。
        WM_NCCALCSIZE => LRESULT(0),
        WM_NCHITTEST => {
            let Some(st) = state_of(hwnd) else {
                return default();
            };
            let mut rc = RECT::default();
            unsafe {
                let _ = GetWindowRect(hwnd, &mut rc);
            }
            let x = lparam.0 as i16 as i32 - rc.left;
            let y = (lparam.0 >> 16) as i16 as i32 - rc.top;
            LRESULT(st.hit_test(x, y) as isize)
        }
        // 点在密码栏四周的留白上，也是想往里输入。
        WM_LBUTTONDOWN => {
            focus_edit(hwnd);
            LRESULT(0)
        }
        WM_COMMAND => {
            let (id, code) = ((wparam.0 & 0xFFFF) as i32, (wparam.0 >> 16) as u32);
            if id == IDOK.0 {
                post(hwnd, PROMPT_SUBMIT);
            } else if id == IDCANCEL.0 {
                post(hwnd, PROMPT_CANCEL);
            } else if id == ID_EDIT && code == EN_CHANGE {
                on_text_changed(hwnd);
            } else if id == ID_EDIT && (code == EN_SETFOCUS || code == EN_KILLFOCUS) {
                refresh_note(hwnd);
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            post(hwnd, PROMPT_CANCEL);
            LRESULT(0)
        }
        // 焦点停在「取消」上按 Enter 应当是取消；自绘按钮不会自己声明默认按钮。
        DM_GETDEFID => {
            let on_cancel = state_of(hwnd).is_some_and(|st| unsafe { GetFocus() } == st.cancel);
            let id = if on_cancel { IDCANCEL.0 } else { IDOK.0 };
            LRESULT((id as u32 | DC_HASDEFID << 16) as isize)
        }
        // 切走再切回来，光标仍落在密码栏里。
        WM_ACTIVATE if wparam.0 & 0xFFFF != 0 => {
            focus_edit(hwnd);
            LRESULT(0)
        }
        WM_SETFOCUS => {
            focus_edit(hwnd);
            LRESULT(0)
        }
        WM_ERASEBKGND => {
            let Some(st) = state_of(hwnd) else {
                return default();
            };
            erase(hwnd, HDC(wparam.0 as *mut std::ffi::c_void), st);
            LRESULT(1)
        }
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            let Some(st) = state_of(hwnd) else {
                return default();
            };
            let c = &st.colors;
            let (text, back, brush) = if msg == WM_CTLCOLOREDIT {
                (c.base.title, c.field, st.field)
            } else if hwnd_of(lparam.0) == st.note && st.wrong {
                (c.error, c.base.background, st.background)
            } else if hwnd_of(lparam.0) != st.name {
                (c.base.caption, c.base.background, st.background)
            } else {
                (c.base.title, c.base.background, st.background)
            };
            unsafe {
                let dc = HDC(wparam.0 as *mut std::ffi::c_void);
                SetTextColor(dc, text);
                SetBkColor(dc, back);
            }
            LRESULT(brush.0 as isize)
        }
        WM_DRAWITEM => {
            if let Some(st) = state_of(hwnd) {
                draw_button(st, unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) });
            }
            LRESULT(1)
        }
        WM_DPICHANGED => {
            if let Some(st) = state_of(hwnd) {
                st.dpi = (wparam.0 & 0xFFFF) as u32;
                let (width, height) = (scale(WIDTH, st.dpi), scale(HEIGHT, st.dpi));
                unsafe {
                    let rc = &*(lparam.0 as *const RECT);
                    let _ = SetWindowPos(
                        hwnd,
                        Some(HWND_TOPMOST),
                        rc.left,
                        rc.top,
                        width,
                        height,
                        SWP_NOACTIVATE,
                    );
                    st.layout();
                    let _ = InvalidateRect(Some(hwnd), None, true);
                }
            }
            LRESULT(0)
        }
        WM_NCDESTROY => {
            let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut State;
            if !ptr.is_null() {
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Box::from_raw(ptr));
                }
            }
            LRESULT(0)
        }
        _ => default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window::WindowsWindowManager;
    use windows::Win32::UI::Controls::EM_GETPASSWORDCHAR;
    use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
    use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, PM_REMOVE, PeekMessageW};
    use zonedeck_domain::ports::WindowManager;

    /// 取出投给「代理窗口」的消息；测试里代理窗口传空句柄，消息落在线程队列里。
    fn posted() -> Vec<usize> {
        let mut out = Vec::new();
        let mut msg = MSG::default();
        while unsafe { PeekMessageW(&mut msg, None, WM_GUARD_PROMPT, WM_GUARD_PROMPT, PM_REMOVE) }
            .as_bool()
        {
            out.push(msg.wParam.0);
        }
        out
    }

    fn open() -> GuardPrompt {
        GuardPrompt::open(HWND::default(), "财务", false).expect("应能弹出输入框")
    }

    #[test]
    fn taking_the_text_empties_the_field() {
        let prompt = open();
        assert_eq!(prompt.take_text(), None);
        let _ = unsafe { SetWindowTextW(prompt.edit, w!(" 开门 Pa55 ")) };
        assert_eq!(
            prompt.take_text().as_deref(),
            Some(" 开门 Pa55 "),
            "首尾空格也是密码的一部分"
        );
        assert_eq!(prompt.take_text(), None, "取过就清空");
    }

    #[test]
    fn enter_submits_while_escape_and_close_cancel() {
        let prompt = open();
        let _ = unsafe { SetWindowTextW(prompt.edit, w!("1")) };
        let key = |vk: usize| MSG {
            hwnd: prompt.edit,
            message: WM_KEYDOWN,
            wParam: WPARAM(vk),
            ..Default::default()
        };
        assert!(translate(&key(0x0D)));
        assert!(translate(&key(0x1B)));
        unsafe { SendMessageW(prompt.hwnd, WM_CLOSE, None, None) };
        assert_eq!(posted(), [PROMPT_SUBMIT, PROMPT_CANCEL, PROMPT_CANCEL]);
        assert!(
            unsafe { IsWindowVisible(prompt.hwnd) }.as_bool(),
            "关不关由代理定"
        );

        let hwnd = prompt.hwnd;
        drop(prompt);
        assert!(!translate(&MSG::default()));
        assert!(!is_guard_prompt(hwnd), "窗口已销毁");
    }

    #[test]
    fn nothing_typed_means_nothing_to_submit() {
        let prompt = open();
        let enabled = || {
            let st = state_of(prompt.hwnd).unwrap();
            unsafe { (IsWindowEnabled(st.ok), IsWindowVisible(st.reveal)) }
        };
        assert_eq!(enabled(), (false.into(), false.into()));
        let _ = unsafe { SetWindowTextW(prompt.edit, w!("1")) };
        assert_eq!(enabled(), (true.into(), true.into()));
        prompt.take_text();
        assert_eq!(enabled(), (false.into(), false.into()));
    }

    #[test]
    fn typing_again_clears_the_error() {
        let prompt = open();
        let wrong = || state_of(prompt.hwnd).unwrap().wrong;
        let _ = unsafe { SetWindowTextW(prompt.edit, w!("1")) };
        prompt.take_text();
        prompt.reject();
        assert!(wrong(), "清空密码栏不算重输");
        let _ = unsafe { SetWindowTextW(prompt.edit, w!("2")) };
        assert!(!wrong());
    }

    /// 明文只在按住小眼睛时露出来；松手、失去鼠标捕获或密码被取走都要遮回去。
    #[test]
    fn the_password_shows_only_while_the_eye_is_held() {
        let prompt = open();
        let st = || state_of(prompt.hwnd).unwrap();
        let send = |msg: u32| unsafe { SendMessageW(st().reveal, msg, None, None) };
        let mask = || unsafe { SendMessageW(prompt.edit, EM_GETPASSWORDCHAR, None, None) }.0;
        let _ = unsafe { SetWindowTextW(prompt.edit, w!("1")) };
        assert_eq!(mask(), MASK as isize);
        for end in [WM_LBUTTONUP, WM_CAPTURECHANGED] {
            send(WM_LBUTTONDOWN);
            assert_eq!(mask(), 0);
            send(end);
            assert_eq!(mask(), MASK as isize);
        }
        send(WM_LBUTTONDOWN);
        prompt.take_text();
        assert_eq!(mask(), MASK as isize);
        send(WM_LBUTTONUP);

        let _ = unsafe { SetWindowTextW(prompt.edit, w!("1")) };
        let space = |msg: u32| unsafe {
            SendMessageW(st().reveal, msg, Some(WPARAM(VK_SPACE.0 as usize)), None)
        };
        for end in [WM_KEYUP, WM_KILLFOCUS] {
            space(WM_KEYDOWN);
            assert_eq!(mask(), 0);
            space(end);
            assert_eq!(mask(), MASK as isize);
        }
    }

    #[test]
    fn the_window_drags_by_its_upper_half_but_not_by_the_field() {
        let prompt = open();
        let st = state_of(prompt.hwnd).unwrap();
        let at = |x, y| st.hit_test(scale(x, st.dpi), scale(y, st.dpi));
        assert_eq!(at(10, 10), HTCAPTION);
        assert_eq!(at(PAD + 2, FIELD_TOP + 2), HTCLIENT, "密码栏的留白");
        assert_eq!(at(10, FOOTER_TOP + 4), HTCLIENT);
    }

    #[test]
    fn rounded_corners_blend_into_the_backdrop() {
        let (fill, backdrop) = (rgb(255, 255, 255), rgb(0, 0, 0));
        let shape = Rounded {
            radius: 8,
            fill,
            border: fill,
            border_width: 0,
            backdrop,
            underline: None,
        };
        let at = |x, y| shape.pixel(x, y, 40, 30);
        assert_eq!(at(0, 0), backdrop);
        assert_eq!(at(20, 15), fill);
        assert_eq!(at(20, 0), fill, "直边不发虚");
        assert!((0..8).any(|x| ![fill, backdrop].contains(&at(x, 1))));
    }

    /// 规则、「隐藏前台窗口」与临时归属都从窗口枚举里取目标。
    #[test]
    fn the_prompt_is_never_listed_as_a_window() {
        let prompt = open();
        assert!(is_guard_prompt(prompt.hwnd));
        let raw = prompt.hwnd.0 as isize as i64;
        let windows = WindowsWindowManager.enumerate();
        assert!(windows.iter().all(|w| w.hwnd != raw));
    }

    /// 会抢走跑测试的人的焦点，只手动跑：
    /// `cargo test -p zonedeck-platform --lib -- --ignored the_prompt_takes`。
    #[test]
    #[ignore = "会抢走前台焦点"]
    fn the_prompt_takes_the_keyboard_focus() {
        let prompt = GuardPrompt::open(HWND::default(), "财务", true).expect("应能弹出输入框");
        prompt.reject();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        let mut msg = MSG::default();
        while std::time::Instant::now() < deadline {
            while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
                if !translate(&msg) {
                    unsafe { DispatchMessageW(&msg) };
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(unsafe { GetForegroundWindow() }, prompt.hwnd);
        assert_eq!(unsafe { GetFocus() }, prompt.edit);
        assert_eq!(WindowsWindowManager.foreground(), 0, "不当成前台窗口");
    }
}
