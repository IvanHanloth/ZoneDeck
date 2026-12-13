//! 访问密码输入框：要放出设了密码的一组窗口时，在鼠标所在显示器中央弹出的置顶小窗。
//!
//! 非模态：代理窗口的消息过程在重入时会丢消息，这里绝不能自己跑消息循环。提交与取消都
//! 投递 [`WM_GUARD_PROMPT`] 给代理窗口，由它取走输入去校验；Tab、Enter、Esc 靠代理的消息
//! 循环先过一遍 [`translate`]。
//!
//! 按钮自绘：核心的清单没有启用新版公共控件，系统按钮是老式立体样式，也不跟随深色。

use std::cell::Cell;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreatePen, CreateSolidBrush, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER,
    DeleteObject, DrawTextW, EndPaint, FW_NORMAL, FW_SEMIBOLD, FillRect, HBRUSH, HDC, HFONT,
    InvalidateRect, PAINTSTRUCT, PS_SOLID, RoundRect, SelectObject, SetBkColor, SetBkMode,
    SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, EM_SETPASSWORDCHAR, ODS_FOCUS, ODS_SELECTED};
use windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
    SendInput, SetFocus, VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BS_OWNERDRAW, CREATESTRUCTW, CreateWindowExW, DC_HASDEFID, DM_GETDEFID, DefWindowProcW,
    DestroyWindow, EN_KILLFOCUS, EN_SETFOCUS, ES_AUTOHSCROLL, ES_PASSWORD, GWLP_USERDATA,
    GetClassNameW, GetClientRect, GetCursorPos, GetForegroundWindow, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowTextW, HMENU, HWND_TOPMOST, IDC_ARROW, IDCANCEL, IDOK,
    IsDialogMessageW, IsWindowVisible, LoadCursorW, MSG, PostMessageW, RegisterClassW, SW_SHOW,
    SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_ACTIVATE, WM_APP, WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DPICHANGED,
    WM_DRAWITEM, WM_ERASEBKGND, WM_NCCREATE, WM_NCDESTROY, WM_PAINT, WM_SETFOCUS, WM_SETFONT,
    WNDCLASSW, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_EX_CONTROLPARENT, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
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
const ID_ERROR: i32 = 102;

/// 以下尺寸均为 96 DPI 下的逻辑像素。
const WIDTH: i32 = 320;
const HEIGHT: i32 = 166;
const PAD: i32 = 20;
const BUTTON_WIDTH: i32 = 88;
const BUTTON_TOP: i32 = 118;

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
    raw != 0 && unsafe { IsDialogMessageW(hwnd_of(raw), msg) }.as_bool()
}

fn hwnd_of(raw: isize) -> HWND {
    HWND(raw as *mut std::ffi::c_void)
}

#[derive(Clone, Copy)]
struct Colors {
    base: Palette,
    /// 密码栏的底色。
    field: COLORREF,
    button: COLORREF,
    accent: COLORREF,
    on_accent: COLORREF,
    error: COLORREF,
}

const fn colors(dark: bool) -> Colors {
    if dark {
        Colors {
            base: palette(true),
            field: rgb(0x1F, 0x1F, 0x1F),
            button: rgb(0x3A, 0x3A, 0x3A),
            accent: rgb(0x4C, 0xC2, 0xFF),
            on_accent: rgb(0x00, 0x00, 0x00),
            error: rgb(0xFF, 0x99, 0xA4),
        }
    } else {
        Colors {
            base: palette(false),
            field: rgb(0xFF, 0xFF, 0xFF),
            button: rgb(0xFF, 0xFF, 0xFF),
            accent: rgb(0x00, 0x5F, 0xB8),
            on_accent: rgb(0xFF, 0xFF, 0xFF),
            error: rgb(0xC4, 0x2B, 0x1C),
        }
    }
}

struct State {
    agent: HWND,
    edit: HWND,
    name: HWND,
    error: HWND,
    ok: HWND,
    cancel: HWND,
    dpi: u32,
    colors: Colors,
    background: HBRUSH,
    field: HBRUSH,
    /// 依次为组名、正文、错误提示。
    fonts: [HFONT; 3],
}

impl State {
    fn new(agent: HWND, dpi: u32, dark: bool) -> Self {
        let colors = colors(dark);
        Self {
            agent,
            edit: HWND::default(),
            name: HWND::default(),
            error: HWND::default(),
            ok: HWND::default(),
            cancel: HWND::default(),
            dpi,
            colors,
            background: unsafe { CreateSolidBrush(colors.base.background) },
            field: unsafe { CreateSolidBrush(colors.field) },
            fonts: [HFONT::default(); 3],
        }
    }

    /// 密码栏外面那圈边框的位置。
    fn field_rect(&self) -> RECT {
        let s = |px| scale(px, self.dpi);
        RECT {
            left: s(PAD),
            top: s(50),
            right: s(WIDTH - PAD),
            bottom: s(84),
        }
    }

    /// 按当前 DPI 换字体并摆放控件。
    fn layout(&mut self) {
        let s = |px| scale(px, self.dpi);
        let fonts = [
            create_font(s(16), FW_SEMIBOLD.0 as i32),
            create_font(s(14), FW_NORMAL.0 as i32),
            create_font(s(12), FW_NORMAL.0 as i32),
        ];
        let [name_font, text_font, error_font] = fonts;
        let field = self.field_rect();
        let inner = s(WIDTH - 2 * PAD);
        let (cancel_x, ok_x) = (
            WIDTH - PAD - BUTTON_WIDTH,
            WIDTH - PAD - 2 * BUTTON_WIDTH - 8,
        );
        let (button_w, button_h) = (s(BUTTON_WIDTH), s(32));
        for (hwnd, font, x, y, width, height) in [
            (self.name, name_font, s(PAD), s(16), inner, s(24)),
            (
                self.edit,
                text_font,
                field.left + s(10),
                field.top + s(8),
                field.right - field.left - 2 * s(10),
                s(19),
            ),
            (self.error, error_font, s(PAD), s(90), inner, s(18)),
            (
                self.ok,
                text_font,
                s(ok_x),
                s(BUTTON_TOP),
                button_w,
                button_h,
            ),
            (
                self.cancel,
                text_font,
                s(cancel_x),
                s(BUTTON_TOP),
                button_w,
                button_h,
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
                    x,
                    y,
                    width,
                    height,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
        // 控件都换上新字体之后才能删旧的。
        release_fonts(std::mem::replace(&mut self.fonts, fonts));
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

fn release_fonts(fonts: [HFONT; 3]) {
    for font in fonts {
        if !font.is_invalid() {
            unsafe {
                let _ = DeleteObject(font.into());
            }
        }
    }
}

/// 开着的密码输入框；丢弃即关闭，并把焦点还给弹出前的那个窗口。
pub struct GuardPrompt {
    hwnd: HWND,
    edit: HWND,
    error: HWND,
    previous: HWND,
    take_focus: bool,
}

impl GuardPrompt {
    /// 弹出输入框；`name` 为要解锁的那一组的名字。须在拥有消息循环的线程上调用。
    /// `take_focus` 为假时只显示、不抢焦点，供自动化测试用。
    pub fn open(agent: HWND, name: &str, take_focus: bool) -> Option<GuardPrompt> {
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
            let dark = super::osd::system_uses_dark_theme();
            let (width, height) = window_size(dpi);
            let (x, y) = centered(work, width, height);

            let title = to_wide_null(i18n::t(Msg::GuardPromptTitle));
            // 从 WM_NCCREATE 起归窗口所有，WM_NCDESTROY 时释放。
            let state = Box::into_raw(Box::new(State::new(agent, dpi, dark)));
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
                error: HWND::default(),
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

            // 建立次序即 Tab 次序；组名排在密码栏前面，读屏软件拿它当密码栏的名字。
            const SS_NOPREFIX: u32 = 0x80;
            const SS_ENDELLIPSIS: u32 = 0x4000;
            let label = WINDOW_STYLE(SS_NOPREFIX | SS_ENDELLIPSIS);
            let password = WINDOW_STYLE((ES_PASSWORD | ES_AUTOHSCROLL) as u32) | WS_TABSTOP;
            let button = WINDOW_STYLE(BS_OWNERDRAW as u32) | WS_TABSTOP;
            let st = state_of(hwnd)?;
            st.name = child(hwnd, w!("STATIC"), name, label, ID_NAME)?;
            st.edit = child(hwnd, w!("EDIT"), "", password, ID_EDIT)?;
            st.error = child(hwnd, w!("STATIC"), "", label, ID_ERROR)?;
            let (ok, cancel) = (i18n::t(Msg::GuardPromptOk), i18n::t(Msg::GuardPromptCancel));
            st.ok = child(hwnd, w!("BUTTON"), ok, button, IDOK.0)?;
            st.cancel = child(hwnd, w!("BUTTON"), cancel, button, IDCANCEL.0)?;
            SendMessageW(
                st.edit,
                EM_SETPASSWORDCHAR,
                Some(WPARAM('●' as usize)),
                None,
            );
            st.layout();
            prompt.edit = st.edit;
            prompt.error = st.error;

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
        let text = to_wide_null(i18n::t(Msg::GuardPromptWrong));
        unsafe {
            let _ = SetWindowTextW(self.error, PCWSTR(text.as_ptr()));
        }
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

/// 含标题栏的整窗尺寸。
fn window_size(dpi: u32) -> (i32, i32) {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: scale(WIDTH, dpi),
        bottom: scale(HEIGHT, dpi),
    };
    unsafe {
        let _ = AdjustWindowRectExForDpi(&mut rc, STYLE, false, EX_STYLE, dpi);
    }
    (rc.right - rc.left, rc.bottom - rc.top)
}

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

fn round_rect(dc: HDC, rc: &RECT, corner: i32, fill: COLORREF, border: COLORREF, width: i32) {
    unsafe {
        let brush = CreateSolidBrush(fill);
        let pen = CreatePen(PS_SOLID, width, border);
        let old_brush = SelectObject(dc, brush.into());
        let old_pen = SelectObject(dc, pen.into());
        let _ = RoundRect(dc, rc.left, rc.top, rc.right, rc.bottom, corner, corner);
        SelectObject(dc, old_brush);
        SelectObject(dc, old_pen);
        let _ = DeleteObject(brush.into());
        let _ = DeleteObject(pen.into());
    }
}

fn paint(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        if let Some(st) = state_of(hwnd) {
            let focused = GetFocus() == st.edit;
            let c = &st.colors;
            let border = if focused { c.accent } else { c.base.border };
            let width = scale(if focused { 2 } else { 1 }, st.dpi);
            let rc = st.field_rect();
            round_rect(dc, &rc, scale(6, st.dpi), c.field, border, width);
        }
        let _ = EndPaint(hwnd, &ps);
    }
}

fn draw_button(st: &State, item: &DRAWITEMSTRUCT) {
    let c = &st.colors;
    let primary = item.CtlID == IDOK.0 as u32;
    let (fill, text, label) = if primary {
        (c.accent, c.on_accent, Msg::GuardPromptOk)
    } else {
        (c.button, c.base.title, Msg::GuardPromptCancel)
    };
    let focused = item.itemState.0 & ODS_FOCUS.0 != 0;
    let border = match (focused, primary) {
        (true, _) => c.base.title,
        (false, true) => c.accent,
        (false, false) => c.base.border,
    };
    let width = scale(if focused { 2 } else { 1 }, st.dpi);
    let mut label: Vec<u16> = i18n::t(label).encode_utf16().collect();
    let mut rc = item.rcItem;
    unsafe {
        FillRect(item.hDC, &rc, st.background);
        round_rect(item.hDC, &rc, scale(6, st.dpi), fill, border, width);
        if item.itemState.0 & ODS_SELECTED.0 != 0 {
            rc.top += scale(2, st.dpi);
        }
        let old = SelectObject(item.hDC, st.fonts[1].into());
        SetBkMode(item.hDC, TRANSPARENT);
        SetTextColor(item.hDC, text);
        DrawTextW(
            item.hDC,
            &mut label,
            &mut rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(item.hDC, old);
    }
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
        WM_COMMAND => {
            let (id, code) = ((wparam.0 & 0xFFFF) as i32, (wparam.0 >> 16) as u32);
            if id == IDOK.0 {
                post(hwnd, PROMPT_SUBMIT);
            } else if id == IDCANCEL.0 {
                post(hwnd, PROMPT_CANCEL);
            } else if id == ID_EDIT && (code == EN_SETFOCUS || code == EN_KILLFOCUS) {
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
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
            unsafe {
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                FillRect(HDC(wparam.0 as *mut std::ffi::c_void), &rc, st.background);
            }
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
            } else if hwnd_of(lparam.0) == st.error {
                (c.error, c.base.background, st.background)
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
                let (width, height) = window_size(st.dpi);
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
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, PM_REMOVE, PeekMessageW, WM_KEYDOWN,
    };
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
