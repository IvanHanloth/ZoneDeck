//! 静默监听按键：用户要输入一串按键来解锁时，把按键从前台程序那里截下来，
//! 逐个投递给代理窗口去比对。
//!
//! 截的是打字用的键：修饰键、带 Ctrl / Alt / Win 的组合、ZoneDeck 此刻生效的热键与
//! NumLock 照常放行、不算输入。注入的按键（屏幕键盘、远程控制软件）同样算。
//!
//! 搭在 [`super::keyboard`] 的键盘钩子上，自己不装钩子。按键内容只随窗口消息传给代理
//! 线程，绝不写日志；比对（哈希）很慢，也不在钩子回调里做。

use std::sync::Mutex;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
use zonedeck_domain::hotkey::{MOD_ALT, MOD_CONTROL, MOD_WIN, ParsedHotkey, modifiers_match};

use super::modifiers::{self, is_modifier};

/// 监听到一次按键；`wparam` 为虚拟键码，`lparam` 为 [`begin`] 给的会话号。
/// `wparam` 为 0 表示监听结束后，先前截下的按键都已松开，钩子可以卸了。
pub const WM_GUARD_KEY: u32 = WM_APP + 8;

/// 监听期间照常起作用：数字小键盘的状态不对时，用户得能切回来。
const VK_NUMLOCK: u16 = 0x90;

static LISTENER: Mutex<Listener> = Mutex::new(Listener::new());

/// 一个正按着的键当初是怎么处置的。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    /// 按下被截走了，抬起也得截走。
    Eaten,
    /// 按下已经放给前台（监听开始前就按着，或属于某个组合键），抬起照样放行。
    Passed,
}

/// 对一条按键事件的处置。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Heard {
    /// 不归监听管，照常处理。
    Pass,
    /// 截走，但不算输入（长按的重复、配对的抬起）。
    Swallow,
    /// 截走，并算作一次输入。
    Report,
}

#[derive(Debug)]
struct Listener {
    active: bool,
    session: isize,
    held: Vec<(u16, Held)>,
    /// 此刻生效的单主键热键：`(修饰键掩码, 主键)`。
    hotkeys: Vec<(u32, u16)>,
}

impl Listener {
    const fn new() -> Self {
        Self {
            active: false,
            session: 0,
            held: Vec::new(),
            hotkeys: Vec::new(),
        }
    }

    /// 开始新一轮；`down` 是此刻已经按着的键，它们不算输入。
    fn begin(&mut self, down: impl IntoIterator<Item = u16>) -> isize {
        self.active = true;
        self.session += 1;
        for vk in down {
            if !is_modifier(vk) && !self.held.iter().any(|(k, _)| *k == vk) {
                self.held.push((vk, Held::Passed));
            }
        }
        self.session
    }

    /// 结束监听，返回是否还有截走了按下、尚未松开的键。
    fn stop(&mut self) -> bool {
        self.active = false;
        self.held.retain(|(_, how)| *how == Held::Eaten);
        !self.held.is_empty()
    }

    /// 先前按着的键收不到抬起了，按 `down`（此刻真正按着的）重记。
    /// 返回 `true` 表示监听早已结束、只差这些抬起，钩子可以交还了。
    fn reset_held(&mut self, down: impl IntoIterator<Item = u16>) -> bool {
        let was_drained = self.drained();
        self.held.clear();
        if self.active {
            self.held.extend(
                down.into_iter()
                    .filter(|vk| !is_modifier(*vk))
                    .map(|vk| (vk, Held::Passed)),
            );
        }
        !was_drained && self.drained()
    }

    fn drained(&self) -> bool {
        !self.active && self.held.is_empty()
    }

    fn is_hotkey(&self, vk: u16, pressed: u32) -> bool {
        self.hotkeys
            .iter()
            .any(|(modifiers, key)| *key == vk && modifiers_match(*modifiers, pressed))
    }

    /// `pressed` 为本次事件之后按着的修饰键。
    fn hear(&mut self, vk: u16, down: bool, pressed: u32) -> Heard {
        if is_modifier(vk) || vk == VK_NUMLOCK {
            return Heard::Pass;
        }
        let known = self.held.iter().position(|(k, _)| *k == vk);
        if !down {
            return match known.map(|i| self.held.swap_remove(i).1) {
                Some(Held::Eaten) => Heard::Swallow,
                Some(Held::Passed) | None => Heard::Pass,
            };
        }
        // Ctrl+Q 之类的热键在监听期间仍要好用；Shift 不算，大写字母也是常见输入，
        // 只用 Shift 或不带修饰键的热键（F12、Shift+F9）得逐条认。
        let combo = pressed & (MOD_CONTROL | MOD_ALT | MOD_WIN) != 0 || self.is_hotkey(vk, pressed);
        match known.map(|i| self.held[i].1) {
            Some(Held::Eaten) => Heard::Swallow,
            // 先松开修饰键、主键还按着：重复按下既不算输入，也不能漏给前台。
            Some(Held::Passed) if self.active && !combo => Heard::Swallow,
            Some(Held::Passed) => Heard::Pass,
            None if !self.active => Heard::Pass,
            None if combo => {
                self.held.push((vk, Held::Passed));
                Heard::Pass
            }
            None => {
                self.held.push((vk, Held::Eaten));
                Heard::Report
            }
        }
    }
}

/// 系统认为此刻按着的键。
fn keys_down() -> Vec<u16> {
    (1u16..=254)
        .filter(|vk| unsafe { GetAsyncKeyState(i32::from(*vk)) } as u16 & 0x8000 != 0)
        .collect()
}

/// 输入中断过后重记按着的键；监听若只差它们的抬起，替它们向代理窗口 `agent` 报松开，
/// 否则钩子再也交还不了。进行中的监听不受影响。
pub(super) fn reset_held(agent: isize) {
    let Ok(mut listener) = LISTENER.lock() else {
        return;
    };
    if listener.reset_held(keys_down()) {
        report(agent, 0, listener.session);
    }
}

/// 向代理窗口投递 [`WM_GUARD_KEY`]；`agent` 为 0 时不投。
fn report(agent: isize, vk: u16, session: isize) {
    if agent == 0 {
        return;
    }
    unsafe {
        let _ = PostMessageW(
            Some(HWND(agent as *mut std::ffi::c_void)),
            WM_GUARD_KEY,
            WPARAM(vk as usize),
            LPARAM(session),
        );
    }
}

/// 开始监听，返回会话号。须在键盘钩子装上之后调用，否则中间按下的键会被当成新输入。
pub fn begin() -> isize {
    // 锁屏（Win+L）会吞掉 Win 的抬起，自跟踪的位集里它还按着；不校准的话，
    // 接下来每个键都被当成组合键，整串密码漏给前台。
    modifiers::resync();
    let Ok(mut listener) = LISTENER.lock() else {
        return 0;
    };
    let mut down = keys_down();
    // 被「不传递」热键截走的键系统不知道它按着，得问热键自己的记录。
    down.extend(super::keyboard::held_hotkey_keys());
    listener.begin(down)
}

/// 交代此刻生效的热键（覆盖式），监听期间它们照常触发、不算输入。
/// 多主键与纯修饰键的不在此列：它们的单个按键就是普通输入。
pub fn set_hotkeys(list: &[ParsedHotkey]) {
    if let Ok(mut listener) = LISTENER.lock() {
        listener.hotkeys = list
            .iter()
            .filter_map(|hk| hk.single().map(|vk| (hk.modifiers, vk)))
            .collect();
    }
}

/// 这次按键在监听期间会不会被认作热键。
pub fn is_hotkey(vk: u16, pressed: u32) -> bool {
    LISTENER
        .lock()
        .map(|l| l.is_hotkey(vk, pressed))
        .unwrap_or(false)
}

/// 最近一轮监听的会话号；集成测试据此模拟按键。
pub fn session() -> isize {
    LISTENER.lock().map(|l| l.session).unwrap_or(0)
}

/// 结束监听。返回 `true` 表示还有截下的键没松开，钩子须留到 [`WM_GUARD_KEY`] 报
/// 全部松开为止，否则长按着的最后一个键会接着漏给前台程序。
pub fn stop() -> bool {
    LISTENER.lock().map(|mut l| l.stop()).unwrap_or(false)
}

/// 钩子回调里的一步：判定并在需要时投递给代理窗口 `agent`。
pub(super) fn on_key(agent: isize, vk: u16, down: bool, pressed: u32) -> Heard {
    let Ok(mut listener) = LISTENER.lock() else {
        return Heard::Pass;
    };
    if listener.drained() {
        return Heard::Pass;
    }
    let heard = listener.hear(vk, down, pressed);
    match heard {
        Heard::Report => report(agent, vk, listener.session),
        _ if listener.drained() => report(agent, 0, listener.session),
        _ => {}
    }
    heard
}

#[cfg(test)]
mod tests {
    use super::*;
    use zonedeck_domain::hotkey::{MOD_SHIFT, parse_hotkey};

    const A: u16 = 0x41;
    const Q: u16 = 0x51;
    const LCTRL: u16 = 0xA2;
    const LSHIFT: u16 = 0xA0;

    fn listening(down: &[u16]) -> Listener {
        let mut l = Listener::new();
        l.begin(down.iter().copied());
        l
    }

    #[test]
    fn a_fresh_press_counts_once_and_is_swallowed_until_released() {
        let mut l = listening(&[]);
        assert_eq!(l.hear(A, true, 0), Heard::Report);
        assert_eq!(l.hear(A, true, 0), Heard::Swallow, "长按的重复不算新输入");
        assert_eq!(
            l.hear(A, false, 0),
            Heard::Swallow,
            "按下截走了，抬起也截走"
        );
        assert_eq!(l.hear(A, true, 0), Heard::Report, "松开再按才算下一次");
    }

    #[test]
    fn keys_already_held_at_the_start_do_not_count() {
        let mut l = listening(&[Q]);
        assert_eq!(l.hear(Q, true, 0), Heard::Swallow);
        assert_eq!(l.hear(Q, false, 0), Heard::Pass, "按下给过前台，抬起放行");
        assert_eq!(l.hear(Q, true, 0), Heard::Report);
    }

    #[test]
    fn a_lost_release_does_not_block_the_key_after_a_reset() {
        let mut l = listening(&[]);
        assert_eq!(l.hear(A, true, 0), Heard::Report);
        assert!(!l.reset_held([Q, LSHIFT]), "还在监听，钩子不能交还");
        assert_eq!(l.hear(A, true, 0), Heard::Report, "抬起丢了，再按仍算输入");
        assert_eq!(l.hear(Q, true, 0), Heard::Swallow, "此刻就按着的不算输入");
    }

    #[test]
    fn a_reset_finishes_a_listener_waiting_only_for_releases() {
        let mut l = listening(&[]);
        l.hear(A, true, 0);
        assert!(l.stop());
        assert!(l.reset_held([A]), "等的抬起不会来了，须报告可以交还钩子");
        assert!(l.drained());
        assert!(!l.reset_held([]), "只报一次");
    }

    #[test]
    fn hotkeys_keep_working_while_listening() {
        let mut l = listening(&[]);
        assert_eq!(l.hear(LCTRL, true, MOD_CONTROL), Heard::Pass);
        assert_eq!(l.hear(Q, true, MOD_CONTROL), Heard::Pass);
        assert_eq!(
            l.hear(Q, true, 0),
            Heard::Swallow,
            "Ctrl 先松开，Q 还按着：不算输入也不漏"
        );
        assert_eq!(l.hear(Q, false, 0), Heard::Pass);
        for kind in [MOD_ALT, MOD_WIN] {
            assert_eq!(l.hear(A, true, kind), Heard::Pass);
            assert_eq!(l.hear(A, false, kind), Heard::Pass);
        }
    }

    /// Ctrl+Q 触发监听后接着按成 Ctrl+Q+1：1 属于热键，不算密码，也不截走。
    #[test]
    fn extending_the_triggering_hotkey_is_not_input() {
        const ONE: u16 = 0x31;
        let mut l = listening(&[Q]);
        assert_eq!(l.hear(ONE, true, MOD_CONTROL), Heard::Pass);
        assert_eq!(l.hear(ONE, false, MOD_CONTROL), Heard::Pass);
        assert_eq!(l.hear(Q, false, MOD_CONTROL), Heard::Pass);
        assert_eq!(l.hear(LCTRL, false, 0), Heard::Pass);
        assert_eq!(l.hear(ONE, true, 0), Heard::Report, "单独再按才算输入");
    }

    #[test]
    fn single_key_hotkeys_keep_working_while_listening() {
        const F9: u16 = 0x78;
        const F12: u16 = 0x7B;
        let mut l = listening(&[]);
        l.hotkeys = vec![(0, F12), (MOD_SHIFT, F9)];
        assert_eq!(l.hear(F12, true, 0), Heard::Pass);
        assert_eq!(l.hear(F12, true, 0), Heard::Pass, "长按也一样");
        assert_eq!(l.hear(F12, false, 0), Heard::Pass);
        assert_eq!(l.hear(F9, true, MOD_SHIFT), Heard::Pass);
        assert_eq!(l.hear(F9, false, MOD_SHIFT), Heard::Pass);

        assert_eq!(l.hear(F9, true, 0), Heard::Report, "修饰键须完全吻合");
        assert_eq!(l.hear(F9, false, 0), Heard::Swallow);
        assert_eq!(l.hear(F12, true, MOD_SHIFT), Heard::Report);
        assert_eq!(l.hear(F12, false, MOD_SHIFT), Heard::Swallow);

        l.hotkeys.clear();
        assert_eq!(l.hear(F12, true, 0), Heard::Report, "热键撤了就是普通键");
    }

    #[test]
    fn num_lock_still_toggles_and_never_counts() {
        let mut l = listening(&[]);
        assert_eq!(l.hear(VK_NUMLOCK, true, 0), Heard::Pass);
        assert_eq!(l.hear(VK_NUMLOCK, false, 0), Heard::Pass);
        assert!(!l.stop(), "没有截过它");
    }

    #[test]
    fn only_single_key_hotkeys_are_let_through() {
        let _serial = modifiers::serial();
        let list = ["Shift+F9", "F1+F2", "Shift"].map(|raw| parse_hotkey(raw).unwrap());
        set_hotkeys(&list);
        assert!(is_hotkey(0x78, MOD_SHIFT));
        assert!(!is_hotkey(0x78, 0));
        assert!(!is_hotkey(0x70, 0), "F1 单独按不是热键");
        set_hotkeys(&[]);
        assert!(!is_hotkey(0x78, MOD_SHIFT));
    }

    /// 锁屏吞掉了 Win 的抬起：开始监听时须校准，否则每个键都成了 Win 组合键。
    #[test]
    fn beginning_forgets_a_win_key_whose_release_was_lost() {
        let _serial = modifiers::serial();
        modifiers::begin_tracking();
        modifiers::note_key(0x5B, true);
        assert_eq!(modifiers::current_modifiers() & MOD_WIN, MOD_WIN);
        begin();
        stop();
        let after = modifiers::current_modifiers();
        modifiers::end_tracking();
        assert_eq!(after & MOD_WIN, modifiers::pressed_modifiers() & MOD_WIN);
    }

    #[test]
    fn shift_neither_counts_nor_gets_in_the_way() {
        let mut l = listening(&[]);
        assert_eq!(l.hear(LSHIFT, true, MOD_SHIFT), Heard::Pass);
        assert_eq!(l.hear(A, true, MOD_SHIFT), Heard::Report);
        assert_eq!(l.hear(A, false, MOD_SHIFT), Heard::Swallow);
        assert_eq!(l.hear(LSHIFT, false, 0), Heard::Pass);
    }

    #[test]
    fn after_stopping_only_the_keys_still_held_are_swallowed() {
        let mut l = listening(&[Q]);
        assert_eq!(l.hear(A, true, 0), Heard::Report);
        assert!(l.stop(), "A 的按下截走了，还没松开");
        assert_eq!(l.hear(A, true, 0), Heard::Swallow, "长按不能漏给前台");
        assert_eq!(l.hear(Q, true, 0), Heard::Pass, "别的键立即恢复");
        assert!(!l.drained());
        assert_eq!(l.hear(A, false, 0), Heard::Swallow);
        assert!(l.drained());
        assert_eq!(l.hear(A, true, 0), Heard::Pass);

        let mut l = listening(&[Q]);
        assert!(!l.stop(), "没截过键就不用等");
    }

    #[test]
    fn a_new_round_still_owes_the_release_of_the_last_one() {
        let mut l = listening(&[]);
        assert_eq!(l.hear(A, true, 0), Heard::Report);
        l.stop();
        let first = l.session;
        assert_ne!(l.begin([]), first, "会话号换新，旧消息作废");
        assert_eq!(l.hear(A, true, 0), Heard::Swallow);
        assert_eq!(l.hear(A, false, 0), Heard::Swallow);
        assert_eq!(l.hear(A, true, 0), Heard::Report);
    }
}
