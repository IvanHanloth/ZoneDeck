//! 低级鼠标钩子：承载鼠标按键绑定与四角触发。
//!
//! 回调只数连击、判角，再 `PostMessageW` 报给代理（哪颗键第几下 / 哪个角，见
//! [`MouseTrigger`]）；触发谁、要不要等更长的连击，都在代理窗口的消息处理里定；
//! 由 [`crate::input::hooks`] 的专职线程安装。

use std::sync::Mutex;
use std::sync::atomic::{AtomicIsize, AtomicU32, AtomicU64, Ordering::Relaxed};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, HHOOK, MSLLHOOKSTRUCT, PostMessageW, SetWindowsHookExW, UnhookWindowsHookEx,
    WH_MOUSE_LL, WM_APP, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_MOUSEMOVE, WM_RBUTTONDOWN,
    WM_XBUTTONDOWN,
};
use windows::core::PCWSTR;
use zonedeck_common::config::MAX_CLICKS;
use zonedeck_domain::gesture::reach_index;
pub use zonedeck_domain::gesture::{BUTTON_COUNT, CORNER_COUNT, ClickReach, MODIFIER_COMBOS};
use zonedeck_domain::hotkey::MOD_KINDS;

use crate::input::modifiers::current_modifiers;
use crate::ui::monitor::ScreenRect;

pub const WM_MOUSE_TRIGGER: u32 = WM_APP + 3;
pub const TRIGGER_BUTTON: usize = 0;
pub const TRIGGER_CORNER: usize = 1;

const F_TL: u32 = 8;
const F_TR: u32 = 16;
const F_BL: u32 = 32;
const F_BR: u32 = 64;
const CORNER_MASK: u32 = F_TL | F_TR | F_BL | F_BR;
/// 四个角的标志位，下标顺序同 [`CORNER_COUNT`]：左上、右上、左下、右下。
const CORNER_BITS: [u32; CORNER_COUNT] = [F_TL, F_TR, F_BL, F_BR];
/// 只认「快速移动」角落。
const F_FAST: u32 = 128;

const CORNER_THRESHOLD: i32 = 10;
const CORNER_COOLDOWN_MS: u64 = 1000;
/// 移入角落的速度门槛（像素/毫秒），约 1500 px/s。
const FAST_SPEED_PX_PER_MS: f32 = 1.5;
/// 两次移动采样间隔超过此值则不算同一次。
const SPEED_SAMPLE_MAX_MS: u64 = 120;

/// 五颗键在 [`Buttons`] 数组里的下标，和 `MouseSetting::buttons` 的次序一一对应。
const BTN_LEFT: usize = 0;
const BTN_MIDDLE: usize = 1;
const BTN_RIGHT: usize = 2;
const BTN_SIDE1: usize = 3;
const BTN_SIDE2: usize = 4;

static HWND_RAW: AtomicIsize = AtomicIsize::new(0);
static CORNER_FLAGS: AtomicU32 = AtomicU32::new(0);
static LAST_CORNER: AtomicU64 = AtomicU64::new(0);
/// 上一个鼠标位置与时刻，用来估算甩入角落的速度；时刻为 0 表示尚无采样。
static LAST_MOVE_POS: AtomicU64 = AtomicU64::new(0);
static LAST_MOVE_MS: AtomicU64 = AtomicU64::new(0);
static BUTTONS: Mutex<Buttons> = Mutex::new(Buttons::new());

/// 钩子要盯的东西。由代理按绑定表汇总（见 `zonedeck_domain::gesture::GestureTable`）：
/// 钩子只数连击、判角，至于触发谁、要不要等更长的连击，由代理定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HookConfig {
    /// 每颗键在每种修饰键组合下最长绑到几连击（见 [`ClickReach`]）；全 0 表示这颗键没有绑定。
    pub clicks: [ClickReach; BUTTON_COUNT],
    /// 哪几个角有绑定。
    pub corners: [bool; CORNER_COUNT],
    /// 仅快速甩到角落才算（全局）。
    pub fast_only: bool,
    /// 连击判定窗口（毫秒，全局）。
    pub multi_click_ms: u32,
    /// 区分左右修饰键；关着时报上去的修饰键不带左右，连击途中换一侧按住也不打断。
    pub sided: bool,
}

impl HookConfig {
    /// 有任何按键或角落绑定才需要装钩子。
    pub fn wants_hook(&self) -> bool {
        self.clicks.iter().flatten().any(|&c| c > 0) || self.corners.iter().any(|&c| c)
    }

    fn corner_flags(&self) -> u32 {
        let mut f = if self.fast_only { F_FAST } else { 0 };
        for (on, bit) in self.corners.iter().zip(CORNER_BITS) {
            if *on {
                f |= bit;
            }
        }
        f
    }
}

/// 钩子报给代理的一次触发，经 [`WM_MOUSE_TRIGGER`] 投递。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseTrigger {
    /// 第 `button` 颗键的一串连击数到了第 `count` 下，此刻按住 `modifiers`。
    Button {
        button: usize,
        count: u8,
        modifiers: u32,
    },
    /// 光标进了第 `corner` 个角。
    Corner { corner: usize },
}

impl MouseTrigger {
    /// 打包成消息的 `(wparam, lparam)`。按键：lparam 低 4 位是键、再 4 位是连击数、
    /// 再往上是修饰键；角落：lparam 就是角的下标。
    pub fn encode(self) -> (usize, isize) {
        match self {
            MouseTrigger::Button {
                button,
                count,
                modifiers,
            } => (
                TRIGGER_BUTTON,
                ((button & 0xF)
                    | (usize::from(count & 0xF) << 4)
                    | ((modifiers as usize & 0xFFFF) << 8)) as isize,
            ),
            MouseTrigger::Corner { corner } => (TRIGGER_CORNER, corner as isize),
        }
    }

    /// [`Self::encode`] 的逆；认不出的消息为 `None`。
    pub fn decode(wparam: usize, lparam: isize) -> Option<Self> {
        let l = lparam as usize;
        match wparam {
            TRIGGER_BUTTON => {
                let button = l & 0xF;
                let count = ((l >> 4) & 0xF) as u8;
                (button < BUTTON_COUNT && count > 0).then_some(MouseTrigger::Button {
                    button,
                    count,
                    modifiers: ((l >> 8) & 0xFFFF) as u32,
                })
            }
            TRIGGER_CORNER => (l < CORNER_COUNT).then_some(MouseTrigger::Corner { corner: l }),
            _ => None,
        }
    }
}

/// 一颗键上正在数的连击。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ButtonState {
    /// 按住各种修饰键时这颗键最长绑到几连击；数到这里就从头数。全 0 表示没有绑定，不报。
    reach: ClickReach,
    /// 当前已经连到第几下。
    count: u8,
    /// 这串连击按住的修饰键；中途换了修饰键就从头数。
    modifiers: u32,
    /// 上一次计入的点击时刻（`GetTickCount64`）。
    last_ms: u64,
}

impl ButtonState {
    fn is_bound(&self) -> bool {
        self.reach.iter().any(|&c| c > 0)
    }

    const fn new() -> Self {
        Self {
            reach: [0; MODIFIER_COMBOS],
            count: 0,
            modifiers: 0,
            last_ms: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Buttons {
    states: [ButtonState; BUTTON_COUNT],
    /// 连击判定窗口（毫秒）。
    window_ms: u64,
    /// 区分左右修饰键。
    sided: bool,
}

impl Buttons {
    const fn new() -> Self {
        Self {
            states: [ButtonState::new(); BUTTON_COUNT],
            window_ms: 400,
            sided: false,
        }
    }
}

fn buttons_from(cfg: &HookConfig) -> Buttons {
    let mut b = Buttons::new();
    for (state, reach) in b.states.iter_mut().zip(cfg.clicks) {
        state.reach = reach.map(|c| c.min(MAX_CLICKS));
    }
    b.window_ms = u64::from(cfg.multi_click_ms);
    b.sided = cfg.sided;
    b
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MoveSample {
    x: i32,
    y: i32,
    ms: u64,
}

/// 把坐标打包进一个 `u64`：高 32 位 x、低 32 位 y。
fn pack_pos(x: i32, y: i32) -> u64 {
    ((x as u32 as u64) << 32) | y as u32 as u64
}

fn unpack_pos(v: u64) -> (i32, i32) {
    ((v >> 32) as u32 as i32, v as u32 as i32)
}

/// 取出上一次采样并换上这一次；无上一次采样时返回 None。
fn swap_last_move(sample: MoveSample) -> Option<MoveSample> {
    let ms = LAST_MOVE_MS.swap(sample.ms, Relaxed);
    let pos = LAST_MOVE_POS.swap(pack_pos(sample.x, sample.y), Relaxed);
    if ms == 0 {
        return None;
    }
    let (x, y) = unpack_pos(pos);
    Some(MoveSample { x, y, ms })
}

/// 这一步移动是否算「甩」：位移 / 用时超过速度门槛，且采样间隔有效。
fn is_fast_move(from: MoveSample, to: MoveSample) -> bool {
    let dt = to.ms.saturating_sub(from.ms);
    if dt == 0 || dt > SPEED_SAMPLE_MAX_MS {
        return false;
    }
    let dx = (to.x - from.x) as f32;
    let dy = (to.y - from.y) as f32;
    (dx * dx + dy * dy).sqrt() / dt as f32 >= FAST_SPEED_PX_PER_MS
}

/// 换上新的绑定：正在数的连击一律作废。
pub fn configure(cfg: &HookConfig) {
    CORNER_FLAGS.store(cfg.corner_flags(), Relaxed);
    if let Ok(mut b) = BUTTONS.lock() {
        *b = buttons_from(cfg);
    }
}

/// 记一次点击：窗口内、修饰键没变时累加，否则从 1 重数。返回这一下是第几下；
/// 数到此刻修饰键下最长的绑定就清零重来：那一下已立即触发（没有更长的可等），
/// 下一下须算作新的一串，不能当成谁也够不着的第 N+1 下被吞掉。
/// 没有绑定、或此刻的修饰键下什么都触发不了时返回 `None`。
fn register_click(state: &mut ButtonState, now: u64, window_ms: u64, modifiers: u32) -> Option<u8> {
    let reach = state.reach[reach_index(modifiers)];
    if reach == 0 {
        state.count = 0;
        return None;
    }
    if state.count > 0
        && now.wrapping_sub(state.last_ms) <= window_ms
        && state.modifiers == modifiers
    {
        state.count += 1;
    } else {
        state.count = 1;
    }
    state.modifiers = modifiers;
    state.last_ms = now;
    let count = state.count;
    if count >= reach {
        state.count = 0;
    }
    Some(count)
}

/// 鼠标消息 → 按键下标；不关心的消息返回 None。
fn button_index(msg: u32, mouse_data: u32) -> Option<usize> {
    match msg {
        WM_LBUTTONDOWN => Some(BTN_LEFT),
        WM_MBUTTONDOWN => Some(BTN_MIDDLE),
        WM_RBUTTONDOWN => Some(BTN_RIGHT),
        WM_XBUTTONDOWN => match (mouse_data >> 16) as u16 {
            1 => Some(BTN_SIDE1),
            2 => Some(BTN_SIDE2),
            _ => None,
        },
        _ => None,
    }
}

/// 光标落在所在显示器的哪个被启用的角上（下标同 [`CORNER_COUNT`]）。
///
/// `screen` 必须是**光标所在那块显示器**的矩形，不能是主显示器的宽高：钩子给的
/// 坐标是虚拟屏幕坐标，主屏左边的副屏上 x 恒为负，拿主屏宽高判会把副屏整条
/// 上下边缘都当成「左上 / 左下角」。
fn corner_hit(x: i32, y: i32, screen: ScreenRect, flags: u32) -> Option<usize> {
    // 落在这块显示器之外不算它的角：显示器非矩形排列时，光标可能停在两块之间的
    // 空隙里，而 `MONITOR_DEFAULTTONEAREST` 仍会给出最近的一块。
    if x < screen.left || x >= screen.right || y < screen.top || y >= screen.bottom {
        return None;
    }
    let t = CORNER_THRESHOLD;
    let left = x <= screen.left + t;
    let right = x >= screen.right - t;
    let top = y <= screen.top + t;
    let bottom = y >= screen.bottom - t;
    [top && left, top && right, bottom && left, bottom && right]
        .iter()
        .zip(CORNER_BITS)
        .position(|(&inside, bit)| inside && flags & bit != 0)
}

fn post(trigger: MouseTrigger) {
    let raw = HWND_RAW.load(Relaxed);
    if raw == 0 {
        return;
    }
    let (wparam, lparam) = trigger.encode();
    unsafe {
        let hwnd = HWND(raw as *mut std::ffi::c_void);
        let _ = PostMessageW(Some(hwnd), WM_MOUSE_TRIGGER, WPARAM(wparam), LPARAM(lparam));
    }
}

fn handle_event(msg: u32, data: &MSLLHOOKSTRUCT) {
    if msg == WM_MOUSEMOVE {
        let flags = CORNER_FLAGS.load(Relaxed);
        if flags & CORNER_MASK == 0 {
            return;
        }
        let now = unsafe { GetTickCount64() };
        let sample = MoveSample {
            x: data.pt.x,
            y: data.pt.y,
            ms: now,
        };
        // 须在早退之前记下采样，供下次算速度。
        let previous = swap_last_move(sample);

        if now.wrapping_sub(LAST_CORNER.load(Relaxed)) < CORNER_COOLDOWN_MS {
            return;
        }
        // 按光标所在的那块显示器判角；查不到就当没命中，别拿主屏尺寸硬套。
        let Some(screen) = crate::ui::monitor::at_point(sample.x, sample.y).map(|m| m.bounds)
        else {
            return;
        };
        let Some(corner) = corner_hit(sample.x, sample.y, screen, flags) else {
            return;
        };
        if flags & F_FAST != 0 && !previous.is_some_and(|p| is_fast_move(p, sample)) {
            return;
        }
        LAST_CORNER.store(now, Relaxed);
        post(MouseTrigger::Corner { corner });
        return;
    }

    let Some(idx) = button_index(msg, data.mouseData) else {
        return;
    };
    let Ok(mut buttons) = BUTTONS.lock() else {
        return;
    };
    let window_ms = buttons.window_ms;
    let sided = buttons.sided;
    let state = &mut buttons.states[idx];
    if !state.is_bound() {
        return;
    }
    let mut modifiers = current_modifiers();
    if !sided {
        modifiers &= MOD_KINDS;
    }
    let now = unsafe { GetTickCount64() };
    let count = register_click(state, now, window_ms, modifiers);
    drop(buttons);
    if let Some(count) = count {
        post(MouseTrigger::Button {
            button: idx,
            count,
            modifiers,
        });
    }
}

unsafe extern "system" fn hook_proc(ncode: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if ncode == 0 {
            let data = &*(lparam.0 as *const MSLLHOOKSTRUCT);
            handle_event(wparam.0 as u32, data);
        }
        // 只观察，不吞事件。
        CallNextHookEx(None, ncode, wparam, lparam)
    }
}

pub struct MouseHook {
    handle: HHOOK,
}

impl MouseHook {
    /// 安装钩子；须在 [`crate::input::hooks`] 的专职线程上调用。
    /// 触发条件由 [`configure`] 单独设置。
    pub fn install(agent_hwnd: HWND) -> Option<MouseHook> {
        HWND_RAW.store(agent_hwnd.0 as isize, Relaxed);
        // 上一轮的采样已过时。
        LAST_MOVE_MS.store(0, Relaxed);
        unsafe {
            let hinstance = GetModuleHandleW(PCWSTR::null()).ok()?;
            let handle =
                SetWindowsHookExW(WH_MOUSE_LL, Some(hook_proc), Some(hinstance.into()), 0).ok()?;
            Some(MouseHook { handle })
        }
    }
}

impl Drop for MouseHook {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWindowsHookEx(self.handle);
        }
        HWND_RAW.store(0, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zonedeck_domain::hotkey::{MOD_CONTROL, MOD_SHIFT};

    /// 是否命中任一被启用的角。
    fn hits(x: i32, y: i32, screen: ScreenRect, flags: u32) -> bool {
        corner_hit(x, y, screen, flags).is_some()
    }

    /// 不限修饰键的绑定：每颗键在任何修饰键下都最长连到 `max_clicks[i]` 下。
    fn config(max_clicks: [u8; BUTTON_COUNT], corners: [bool; CORNER_COUNT]) -> HookConfig {
        HookConfig {
            clicks: max_clicks.map(|max| [max; MODIFIER_COMBOS]),
            corners,
            fast_only: true,
            multi_click_ms: 350,
            sided: false,
        }
    }

    /// 不限修饰键、最长绑到 `max` 连击的按键状态。
    fn armed(max: u8) -> ButtonState {
        ButtonState {
            reach: [max; MODIFIER_COMBOS],
            ..ButtonState::new()
        }
    }

    #[test]
    fn wants_hook_only_when_something_is_bound() {
        assert!(!config([0; 5], [false; 4]).wants_hook());
        assert!(config([0, 2, 0, 0, 0], [false; 4]).wants_hook());
        assert!(config([0; 5], [false, false, false, true]).wants_hook());
        assert!(
            !HookConfig {
                fast_only: true,
                ..config([0; 5], [false; 4])
            }
            .wants_hook(),
            "只开「仅快速移动」而没选角落、也没绑按键，不该装钩子"
        );
    }

    #[test]
    fn buttons_take_the_longest_streak_and_the_window() {
        let b = buttons_from(&HookConfig {
            multi_click_ms: 250,
            ..config([0, 0, 3, 9, 0], [false; 4])
        });
        assert_eq!(b.states[BTN_RIGHT].reach, [3; MODIFIER_COMBOS]);
        assert_eq!(
            b.states[BTN_SIDE1].reach, [MAX_CLICKS; MODIFIER_COMBOS],
            "夹到上限"
        );
        assert!(!b.states[BTN_LEFT].is_bound());
        assert_eq!(b.window_ms, 250);
    }

    #[test]
    fn corner_flags_carry_the_fast_only_bit_and_each_corner() {
        let cfg = config([0; 5], [true, false, false, true]);
        assert_eq!(cfg.corner_flags(), F_FAST | F_TL | F_BR);
        let slow = HookConfig {
            fast_only: false,
            ..cfg
        };
        assert_eq!(slow.corner_flags() & F_FAST, 0);
    }

    #[test]
    fn triggers_survive_the_message_round_trip() {
        for t in [
            MouseTrigger::Button {
                button: BTN_SIDE2,
                count: 3,
                modifiers: MOD_CONTROL | MOD_SHIFT,
            },
            MouseTrigger::Button {
                button: BTN_LEFT,
                count: 1,
                modifiers: 0,
            },
            MouseTrigger::Corner { corner: 3 },
            MouseTrigger::Corner { corner: 0 },
        ] {
            let (w, l) = t.encode();
            assert_eq!(MouseTrigger::decode(w, l), Some(t));
        }
        assert_eq!(MouseTrigger::decode(TRIGGER_CORNER, 4), None);
        assert_eq!(MouseTrigger::decode(TRIGGER_BUTTON, 5), None, "键越界");
        assert_eq!(MouseTrigger::decode(TRIGGER_BUTTON, 1), None, "连击数为 0");
        assert_eq!(MouseTrigger::decode(7, 0), None);
    }

    #[test]
    fn button_index_maps_messages_and_xbuttons() {
        assert_eq!(button_index(WM_LBUTTONDOWN, 0), Some(BTN_LEFT));
        assert_eq!(button_index(WM_MBUTTONDOWN, 0), Some(BTN_MIDDLE));
        assert_eq!(button_index(WM_RBUTTONDOWN, 0), Some(BTN_RIGHT));
        assert_eq!(button_index(WM_XBUTTONDOWN, 1 << 16), Some(BTN_SIDE1));
        assert_eq!(button_index(WM_XBUTTONDOWN, 2 << 16), Some(BTN_SIDE2));
        assert_eq!(button_index(WM_XBUTTONDOWN, 3 << 16), None);
        assert_eq!(button_index(WM_MOUSEMOVE, 0), None);
    }

    #[test]
    fn an_unbound_button_reports_nothing() {
        let mut st = armed(0);
        assert_eq!(register_click(&mut st, 100, 400, 0), None);
    }

    #[test]
    fn single_click_reports_every_time() {
        let mut st = armed(1);
        assert_eq!(register_click(&mut st, 100, 400, 0), Some(1));
        assert_eq!(register_click(&mut st, 200, 400, 0), Some(1), "数满即清零");
        assert_eq!(register_click(&mut st, 5_000, 400, 0), Some(1));
    }

    #[test]
    fn a_streak_counts_up_to_the_longest_binding_then_restarts() {
        let mut st = armed(3);
        assert_eq!(register_click(&mut st, 1000, 400, 0), Some(1));
        assert_eq!(register_click(&mut st, 1300, 400, 0), Some(2));
        assert_eq!(register_click(&mut st, 1600, 400, 0), Some(3));
        assert_eq!(register_click(&mut st, 1700, 400, 0), Some(1), "从头数");
    }

    #[test]
    fn slow_clicks_never_get_past_the_first() {
        let mut st = armed(3);
        for t in [1000, 1500, 2000, 2500] {
            assert_eq!(register_click(&mut st, t, 400, 0), Some(1), "间隔超窗口");
        }
    }

    #[test]
    fn changing_modifiers_mid_streak_restarts_it() {
        let mut st = armed(3);
        assert_eq!(register_click(&mut st, 1000, 400, MOD_CONTROL), Some(1));
        assert_eq!(register_click(&mut st, 1100, 400, MOD_CONTROL), Some(2));
        assert_eq!(
            register_click(&mut st, 1200, 400, 0),
            Some(1),
            "松开了 Ctrl"
        );
        assert_eq!(register_click(&mut st, 1300, 400, 0), Some(2));
    }

    /// 启用工作区绑中键单击、窗口组绑 Ctrl+中键双击：单击立即触发后，紧接着的下一下单击
    /// 是新的一串，不能数成第二下而被吞掉；按着 Ctrl 时照旧能连到第二下。
    #[test]
    fn a_streak_restarts_at_the_longest_binding_for_the_modifiers_held() {
        let mut reach = [1; MODIFIER_COMBOS];
        reach[MOD_CONTROL as usize] = 2;
        let mut st = ButtonState {
            reach,
            ..ButtonState::new()
        };
        for t in [1000, 1100, 1200, 1300] {
            assert_eq!(register_click(&mut st, t, 400, 0), Some(1), "每下都是单击");
        }
        assert_eq!(register_click(&mut st, 1400, 400, MOD_CONTROL), Some(1));
        assert_eq!(register_click(&mut st, 1500, 400, MOD_CONTROL), Some(2));
        assert_eq!(register_click(&mut st, 1600, 400, MOD_CONTROL), Some(1));
    }

    #[test]
    fn a_click_no_binding_can_take_is_not_reported_and_breaks_the_streak() {
        let mut reach = [0; MODIFIER_COMBOS];
        reach[MOD_CONTROL as usize] = 2;
        let mut st = ButtonState {
            reach,
            ..ButtonState::new()
        };
        assert!(st.is_bound());
        assert_eq!(register_click(&mut st, 1000, 400, MOD_CONTROL), Some(1));
        assert_eq!(
            register_click(&mut st, 1100, 400, 0),
            None,
            "没按 Ctrl 不报"
        );
        assert_eq!(register_click(&mut st, 1200, 400, MOD_CONTROL), Some(1));
    }

    fn sample(x: i32, y: i32, ms: u64) -> MoveSample {
        MoveSample { x, y, ms }
    }

    #[test]
    fn fast_flick_is_recognised_slow_drift_is_not() {
        assert!(is_fast_move(
            sample(1700, 900, 1000),
            sample(1900, 1070, 1020)
        ));
        assert!(!is_fast_move(
            sample(1870, 1050, 1000),
            sample(1900, 1070, 1200)
        ));
    }

    #[test]
    fn positions_survive_the_atomic_round_trip() {
        // 主屏左侧 / 上方的显示器坐标为负。
        for (x, y) in [(0, 0), (1919, 1079), (-1920, -300), (i32::MIN, i32::MAX)] {
            assert_eq!(unpack_pos(pack_pos(x, y)), (x, y));
        }
    }

    #[test]
    fn swapping_yields_the_previous_sample_and_nothing_on_the_first() {
        LAST_MOVE_MS.store(0, Relaxed);
        assert_eq!(
            swap_last_move(sample(-5, 1070, 1000)),
            None,
            "首次采样没有上一次"
        );
        assert_eq!(
            swap_last_move(sample(1900, 3, 1200)),
            Some(sample(-5, 1070, 1000))
        );
        LAST_MOVE_MS.store(0, Relaxed);
    }

    #[test]
    fn stale_or_zero_interval_samples_are_not_trusted() {
        assert!(!is_fast_move(sample(0, 0, 1000), sample(1900, 1070, 1500)));
        assert!(!is_fast_move(sample(0, 0, 1000), sample(1900, 1070, 1000)));
    }

    /// 主显示器：虚拟屏幕坐标原点在它的左上角。
    const PRIMARY: ScreenRect = ScreenRect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };

    /// 摆在主显示器**左边**的副屏，x 坐标整段为负——正是旧实现失手的地方。
    const LEFT_OF_PRIMARY: ScreenRect = ScreenRect {
        left: -1920,
        top: 0,
        right: 0,
        bottom: 1080,
    };

    /// 摆在主显示器右边的副屏。
    const RIGHT_OF_PRIMARY: ScreenRect = ScreenRect {
        left: 1920,
        top: 0,
        right: 3840,
        bottom: 1080,
    };

    #[test]
    fn corner_hit_names_the_corner() {
        assert_eq!(corner_hit(0, 0, PRIMARY, CORNER_MASK), Some(0));
        assert_eq!(corner_hit(1919, 0, PRIMARY, CORNER_MASK), Some(1));
        assert_eq!(corner_hit(0, 1079, PRIMARY, CORNER_MASK), Some(2));
        assert_eq!(corner_hit(1919, 1079, PRIMARY, CORNER_MASK), Some(3));
        assert_eq!(corner_hit(1919, 1079, PRIMARY, F_TL), None);
    }

    #[test]
    fn corner_hit_detects_each_enabled_corner() {
        assert!(hits(0, 0, PRIMARY, F_TL));
        assert!(hits(1919, 0, PRIMARY, F_TR));
        assert!(hits(0, 1079, PRIMARY, F_BL));
        assert!(hits(1919, 1079, PRIMARY, F_BR));
    }

    #[test]
    fn corner_hit_ignores_disabled_corners_and_center() {
        assert!(!hits(0, 0, PRIMARY, F_TR), "左上角未启用时不触发");
        assert!(!hits(960, 540, PRIMARY, CORNER_MASK), "屏幕中心不触发");
    }

    // ---- 多显示器 ----------------------------------------------------------
    // 钩子给的是虚拟屏幕坐标：主屏左边的副屏 x 恒为负，右边的副屏 x 恒大于主屏宽度。
    // 判定必须按「光标所在的那块显示器」来，拿主屏宽高硬套会把副屏整条边缘都当成角。

    #[test]
    fn a_monitor_left_of_primary_has_its_corners_at_negative_coordinates() {
        assert!(hits(-1920, 0, LEFT_OF_PRIMARY, F_TL), "副屏左上角");
        assert!(hits(-1, 0, LEFT_OF_PRIMARY, F_TR), "副屏右上角");
        assert!(hits(-1920, 1079, LEFT_OF_PRIMARY, F_BL), "副屏左下角");
        assert!(hits(-1, 1079, LEFT_OF_PRIMARY, F_BR), "副屏右下角");
    }

    #[test]
    fn the_top_edge_of_a_left_monitor_is_not_one_long_corner() {
        // 旧实现里 `x <= 10` 对整块左副屏恒真，沿上边缘走一趟就会不停误触发。
        for x in [-1500, -1000, -600, -200, -50] {
            assert!(
                !hits(x, 0, LEFT_OF_PRIMARY, CORNER_MASK),
                "上边缘中段 x={x} 不该算角落"
            );
            assert!(
                !hits(x, 1079, LEFT_OF_PRIMARY, CORNER_MASK),
                "下边缘中段 x={x} 不该算角落"
            );
        }
    }

    #[test]
    fn the_edge_of_a_right_monitor_is_not_one_long_corner() {
        // 对称的另一半：旧实现里右副屏 `x >= 主屏宽-10` 恒真。
        for x in [2000, 2600, 3200, 3800] {
            assert!(
                !hits(x, 0, RIGHT_OF_PRIMARY, CORNER_MASK),
                "上边缘中段 x={x} 不该算角落"
            );
        }
        assert!(hits(3839, 0, RIGHT_OF_PRIMARY, F_TR), "真正的右上角");
    }

    #[test]
    fn the_seam_between_two_monitors_only_counts_for_the_side_it_belongs_to() {
        // 主屏左边界 x=0 与左副屏右边界 x=-1 紧贴；各自只在自己的矩形里算角。
        assert!(hits(0, 0, PRIMARY, F_TL), "x=0 是主屏的左上角");
        assert!(
            !hits(0, 0, LEFT_OF_PRIMARY, CORNER_MASK),
            "x=0 已经出了左副屏的范围，不是它的角"
        );
    }

    #[test]
    fn monitors_of_different_sizes_each_use_their_own_bounds() {
        // 副屏分辨率与主屏不同是常态，阈值须相对各自的边界。
        let small = ScreenRect {
            left: 1920,
            top: 0,
            right: 3200,
            bottom: 720,
        };
        assert!(hits(3199, 719, small, F_BR), "小屏自己的右下角");
        assert!(
            !hits(1919, 1079, small, CORNER_MASK),
            "主屏的右下角坐标不该命中小屏"
        );
    }

    #[test]
    fn a_monitor_above_primary_has_negative_y() {
        let above = ScreenRect {
            left: 0,
            top: -1080,
            right: 1920,
            bottom: 0,
        };
        assert!(hits(0, -1080, above, F_TL), "上方副屏的左上角");
        assert!(
            !hits(960, -1080, above, CORNER_MASK),
            "上边缘中段不该算角落"
        );
    }

    #[test]
    fn the_threshold_is_a_small_band_not_half_the_screen() {
        // 边界内 CORNER_THRESHOLD 像素算命中，再往里就不算。
        assert!(hits(CORNER_THRESHOLD, 0, PRIMARY, F_TL));
        assert!(!hits(CORNER_THRESHOLD + 1, 0, PRIMARY, F_TL));
    }

    #[test]
    fn single_monitor_hit_zones_are_unchanged_by_the_multi_monitor_fix() {
        // 主显示器的 left/top 都是 0，改用显示器矩形后判定必须与旧的
        // 「x <= t / x >= 宽度 - t」逐像素等价——这次改的是多显示器，
        // 不该顺带挪动单显示器下的角落热区。
        let t = CORNER_THRESHOLD;
        let (w, h) = (PRIMARY.right, PRIMARY.bottom);
        for x in [0, 1, t - 1, t, t + 1, w - t - 1, w - t, w - 1] {
            for y in [0, t, t + 1, h - t - 1, h - t, h - 1] {
                let old = {
                    let left = x <= t;
                    let right = x >= w - t;
                    let top = y <= t;
                    let bottom = y >= h - t;
                    // 四项展开是旧实现的原样，留着好逐项对照，不做等价化简。
                    #[allow(clippy::nonminimal_bool)]
                    {
                        (top && left) || (top && right) || (bottom && left) || (bottom && right)
                    }
                };
                assert_eq!(
                    hits(x, y, PRIMARY, CORNER_MASK),
                    old,
                    "({x}, {y}) 的判定与旧实现不一致"
                );
            }
        }
    }

    #[test]
    fn a_point_outside_the_monitor_is_never_a_corner_of_it() {
        // 显示器非矩形排列时光标可能停在空隙里，而查询是「取最近的一块」，
        // 点并不在其中；此时不能把它当成那块的角。
        let gap_point = (-5, 2000);
        assert!(
            !hits(gap_point.0, gap_point.1, PRIMARY, CORNER_MASK),
            "主屏之外的点不是主屏的角"
        );
        assert!(
            !hits(gap_point.0, gap_point.1, LEFT_OF_PRIMARY, CORNER_MASK),
            "左副屏之外的点不是它的角"
        );
    }
}
