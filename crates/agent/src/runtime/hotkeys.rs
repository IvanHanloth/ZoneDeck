//! 热键的注册与撤销，以及「哪些占用已经提醒过」的记忆。
//!
//! 只管注册这件事：组合怎么解析在 [`zonedeck_domain::hotkey`]，谁该在什么时候
//! 上下线由 [`super::AgentState`] 决定，占用提醒也由它发——本模块把该提醒的返回去。

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, RegisterHotKey, UnregisterHotKey,
};
use zonedeck_common::config::Config;
use zonedeck_common::log_warn;
use zonedeck_domain::hotkey::{MOD_NOREPEAT, ParsedHotkey, is_disabled, parse_hotkey};
use zonedeck_platform::i18n::Msg;
use zonedeck_platform::input::hooks::InputHooks;
use zonedeck_platform::input::keyboard;
use zonedeck_platform::logging;

use super::log_fmt::{hotkey_failure_message, is_hotkey_taken};

/// 固定功能的热键 ID。工作区直达键另从 [`HK_DECK_BASE`] 起排。
pub(super) const HK_HIDE: i32 = 1;
pub(super) const HK_CLOSE: i32 = 2;
pub(super) const HK_HIDE_ONLY: i32 = 3;
pub(super) const HK_SHOW_ONLY: i32 = 4;
pub(super) const HK_HIDE_FOREGROUND: i32 = 5;
pub(super) const HK_DECK_CYCLE: i32 = 6;
pub(super) const HK_CAPTURE_WINDOWS: i32 = 7;
pub(super) const HK_CAPTURE_DECK: i32 = 8;
/// 工作区直达键的起始 ID，第 n 个工作区占 `HK_DECK_BASE + n`。
pub(super) const HK_DECK_BASE: i32 = 100;

/// 一条被别的程序占用的热键：热键 ID、功能名与配置里的原始组合。
type Conflict = (i32, Msg, String);

/// 已提醒过的热键占用。配置界面会频繁停用 / 恢复监控，每次重注册都提醒会变成骚扰，
/// 故只提醒新出现的那些；冲突消失后再出现会重新提醒。
#[derive(Default)]
struct ConflictMemo(Vec<(i32, String)>);

impl ConflictMemo {
    /// 用本次的占用刷新记忆，返回其中值得提醒的（功能名，组合）。
    fn refresh(&mut self, current: &[Conflict]) -> Vec<(Msg, String)> {
        let fresh = current
            .iter()
            .filter(|(id, _, raw)| !self.0.iter().any(|(s, r)| s == id && r == raw))
            .map(|(_, name, raw)| (*name, raw.clone()))
            .collect();
        self.0 = current
            .iter()
            .map(|(id, _, raw)| (*id, raw.clone()))
            .collect();
        fresh
    }
}

/// 一条待装进键盘钩子的热键。
struct HookedHotkey {
    id: i32,
    /// 日志里的中文名。
    label: &'static str,
    /// 配置里的原始组合字符串，只用于日志。
    raw: String,
    hotkey: ParsedHotkey,
    /// 「不传递」开关。
    swallow: bool,
}

/// 本轮在系统里挂着的热键。
#[derive(Default)]
pub(super) struct HotkeyRegistry {
    /// 本轮真正 `RegisterHotKey` 成功的 ID。工作区直达键的 ID 随工作区数量增减，
    /// 照着固定清单注销会漏掉，漏掉的会一直占着组合并派发到错位的工作区。
    registered: Vec<i32>,
    /// 已提醒过的热键占用。
    conflicts: ConflictMemo,
    /// 热键当前是否已注册（避免重复 RegisterHotKey）。
    armed: bool,
}

impl HotkeyRegistry {
    /// 让热键与 `want` 对齐。幂等：已是目标状态时什么都不做。
    /// 返回本次新出现、值得提醒用户的占用。
    pub(super) fn sync(
        &mut self,
        want: bool,
        hwnd: HWND,
        config: &Config,
        hooks: Option<&InputHooks>,
    ) -> Vec<(Msg, String)> {
        if want && !self.armed {
            self.armed = true;
            return self.register_hotkeys(hwnd, config, hooks);
        }
        if !want && self.armed {
            self.unregister_hotkeys(hwnd, hooks);
            self.armed = false;
        }
        Vec::new()
    }

    /// 按配置注册全部热键，返回其中值得提醒用户的新增占用。
    fn register_hotkeys(
        &mut self,
        hwnd: HWND,
        config: &Config,
        hooks: Option<&InputHooks>,
    ) -> Vec<(Msg, String)> {
        let mut registered: Vec<i32> = Vec::new();
        let mut hooked: Vec<HookedHotkey> = Vec::new();
        let mut conflicts: Vec<Conflict> = Vec::new();
        for (id, label, name, raw, want_hook, swallow) in [
            (
                HK_HIDE,
                "隐藏",
                Msg::HotkeyNameHideShow,
                &config.hotkey.hide_hotkey,
                config.hotkey.hide_hook,
                config.hotkey.hide_intercept,
            ),
            (
                HK_CLOSE,
                "关闭",
                Msg::HotkeyNameCloseApp,
                &config.hotkey.close_hotkey,
                config.hotkey.close_hook,
                config.hotkey.close_intercept,
            ),
            (
                HK_HIDE_ONLY,
                "仅隐藏",
                Msg::HotkeyNameHideOnly,
                &config.hotkey.hide_only_hotkey,
                config.hotkey.hide_only_hook,
                config.hotkey.hide_only_intercept,
            ),
            (
                HK_SHOW_ONLY,
                "仅显示",
                Msg::HotkeyNameShowOnly,
                &config.hotkey.show_only_hotkey,
                config.hotkey.show_only_hook,
                config.hotkey.show_only_intercept,
            ),
            (
                HK_HIDE_FOREGROUND,
                "隐藏前台窗口",
                Msg::HotkeyNameHideForeground,
                &config.hotkey.hide_foreground_hotkey,
                config.hotkey.hide_foreground_hook,
                config.hotkey.hide_foreground_intercept,
            ),
        ]
        .into_iter()
        .chain(deck_hotkey_specs(config))
        {
            if is_disabled(raw) {
                logging::debug(&format!("{label}热键已置空，不注册"));
                continue;
            }
            match parse_hotkey(raw) {
                // 纯修饰键与多主键组合 RegisterHotKey 表达不了，只能走钩子。
                Ok(hk) if want_hook || hk.requires_hook() => hooked.push(HookedHotkey {
                    id,
                    label,
                    raw: raw.clone(),
                    hotkey: hk,
                    swallow,
                }),
                Ok(hk) => {
                    let Some(vk) = hk.single() else { continue };
                    unsafe {
                        match register(hwnd, id, hk.modifiers, vk) {
                            Ok(()) => {
                                registered.push(id);
                                logging::debug(&format!("{label}热键已注册: {raw}"));
                            }
                            Err(e) => {
                                log_warn!("{}", hotkey_failure_message(label, raw, &e));
                                if is_hotkey_taken(&e) {
                                    conflicts.push((id, name, raw.clone()));
                                }
                            }
                        }
                    }
                }
                Err(e) => log_warn!("{label}热键解析失败，该热键不生效: {raw} — {e}"),
            }
        }
        self.registered = registered;
        self.arm_hook_hotkeys(hwnd, hooked, hooks);
        self.conflicts.refresh(&conflicts)
    }

    /// 把走钩子的热键装载进键盘钩子；安装失败时能回退的回退 `RegisterHotKey`。
    fn arm_hook_hotkeys(
        &mut self,
        hwnd: HWND,
        hooked: Vec<HookedHotkey>,
        hooks: Option<&InputHooks>,
    ) {
        if hooked.is_empty() {
            keyboard::set_hotkeys(&[]);
            set_keyboard_hook(hooks, false);
            return;
        }
        let specs: Vec<(i32, ParsedHotkey, bool)> = hooked
            .iter()
            .map(|h| (h.id, h.hotkey.clone(), h.swallow))
            .collect();
        keyboard::set_hotkeys(&specs);
        if set_keyboard_hook(hooks, true) {
            for h in &hooked {
                let pass = if h.swallow {
                    "不传递"
                } else {
                    "照常传递"
                };
                logging::debug(&format!(
                    "{}热键已由键盘钩子承载（{pass}）: {}",
                    h.label, h.raw
                ));
            }
            return;
        }
        keyboard::set_hotkeys(&[]);
        log_warn!("键盘钩子安装失败，「不传递」不生效");
        for h in &hooked {
            let Some(vk) = h.hotkey.single() else {
                log_warn!(
                    "{}热键的组合只有键盘钩子承载得了，钩子装不上，该热键本次不生效: {}",
                    h.label,
                    h.raw
                );
                continue;
            };
            unsafe {
                match register(hwnd, h.id, h.hotkey.modifiers, vk) {
                    Ok(()) => {
                        self.registered.push(h.id);
                        logging::debug(&format!("{}热键已回退为普通注册: {}", h.label, h.raw))
                    }
                    Err(e) => log_warn!("{}", hotkey_failure_message(h.label, &h.raw, &e)),
                }
            }
        }
    }

    fn unregister_hotkeys(&mut self, hwnd: HWND, hooks: Option<&InputHooks>) {
        unsafe {
            for id in self.registered.drain(..) {
                let _ = UnregisterHotKey(Some(hwnd), id);
            }
        }
        keyboard::set_hotkeys(&[]);
        set_keyboard_hook(hooks, false);
    }
}

/// 工作区相关的热键：逐个工作区的直达键 + 一个循环切换键。
/// 形状与固定热键表一致，直接接在它后面一起注册。
///
/// 直达键不单独提供「键盘钩子 / 不传递」开关：多主键组合（例如 Ctrl+1+Q）
/// `RegisterHotKey` 表达不了，`requires_hook()` 会把它们自动送进钩子。
fn deck_hotkey_specs(config: &Config) -> Vec<(i32, &'static str, Msg, &String, bool, bool)> {
    let mut specs: Vec<(i32, &'static str, Msg, &String, bool, bool)> = config
        .decks
        .iter()
        .enumerate()
        .map(|(i, deck)| {
            (
                HK_DECK_BASE + i as i32,
                "工作区直达",
                Msg::HotkeyNameDeckDirect,
                &deck.hotkey,
                false,
                false,
            )
        })
        .collect();
    specs.push((
        HK_CAPTURE_WINDOWS,
        "一键收录当前窗口",
        Msg::HotkeyNameCaptureWindows,
        &config.hotkey.capture_windows_hotkey,
        config.hotkey.capture_windows_hook,
        config.hotkey.capture_windows_intercept,
    ));
    specs.push((
        HK_CAPTURE_DECK,
        "按当前布局新建工作区",
        Msg::HotkeyNameCaptureDeck,
        &config.hotkey.capture_deck_hotkey,
        config.hotkey.capture_deck_hook,
        config.hotkey.capture_deck_intercept,
    ));
    specs.push((
        HK_DECK_CYCLE,
        "工作区循环切换",
        Msg::HotkeyNameDeckCycle,
        &config.hotkey.deck_cycle_hotkey,
        config.hotkey.deck_cycle_hook,
        config.hotkey.deck_cycle_intercept,
    ));
    specs
}

/// 请求钩子线程把键盘钩子对齐 `on`，返回对齐后是否已装上。
fn set_keyboard_hook(hooks: Option<&InputHooks>, on: bool) -> bool {
    hooks.is_some_and(|h| h.set_keyboard(on))
}

/// 注册一个系统热键。`MOD_NOREPEAT` 让长按只触发一次。
unsafe fn register(hwnd: HWND, id: i32, modifiers: u32, vk: u16) -> windows::core::Result<()> {
    unsafe {
        RegisterHotKey(
            Some(hwnd),
            id,
            HOT_KEY_MODIFIERS(modifiers | MOD_NOREPEAT),
            vk as u32,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        CW_USEDEFAULT, CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_OVERLAPPED,
    };
    use windows::core::w;

    #[test]
    fn only_newly_occupied_hotkeys_are_worth_a_toast() {
        let hide = (HK_HIDE, Msg::HotkeyNameHideShow, "Ctrl+Q".to_string());
        let close = (HK_CLOSE, Msg::HotkeyNameCloseApp, "Win+Esc".to_string());
        let mut memo = ConflictMemo::default();

        assert_eq!(
            memo.refresh(std::slice::from_ref(&hide)),
            vec![(Msg::HotkeyNameHideShow, "Ctrl+Q".to_string())]
        );
        assert!(
            memo.refresh(std::slice::from_ref(&hide)).is_empty(),
            "重注册同一条被占用的热键不该再提醒一次"
        );
        assert_eq!(
            memo.refresh(&[hide.clone(), close]),
            vec![(Msg::HotkeyNameCloseApp, "Win+Esc".to_string())],
            "只提醒新增的那条"
        );

        assert!(memo.refresh(&[]).is_empty(), "占用消失时无话可说");
        assert_eq!(
            memo.refresh(&[hide]),
            vec![(Msg::HotkeyNameHideShow, "Ctrl+Q".to_string())],
            "冲突消失后再出现，值得重新提醒"
        );
    }

    #[test]
    fn hotkey_occupied_is_named_explicitly() {
        let e = windows::core::Error::from_hresult(
            windows::Win32::Foundation::ERROR_HOTKEY_ALREADY_REGISTERED.to_hresult(),
        );
        assert_eq!(
            hotkey_failure_message("隐藏", "Ctrl+Q", &e),
            "隐藏热键注册失败，已被其他程序占用，该热键不生效: Ctrl+Q"
        );
    }

    /// 用重复注册制造真实的占用冲突，验证 RegisterHotKey 确实报出 1409。
    #[test]
    fn duplicate_registration_really_yields_the_occupied_message() {
        unsafe {
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("Static"),
                w!("ZoneDeckHotkeyTestWindow"),
                WS_OVERLAPPED,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                0,
                0,
                None,
                None,
                None,
                None,
            )
            .expect("创建测试窗口失败");

            // F24 + 三修饰键，避免与真实热键冲突。
            let modifiers = zonedeck_domain::hotkey::MOD_CONTROL
                | zonedeck_domain::hotkey::MOD_ALT
                | zonedeck_domain::hotkey::MOD_SHIFT;
            register(hwnd, HK_HIDE, modifiers, 0x87).expect("首次注册应成功");
            let e = register(hwnd, HK_CLOSE, modifiers, 0x87).expect_err("重复注册同一组合应失败");

            assert!(
                hotkey_failure_message("隐藏", "Ctrl+Alt+Shift+F24", &e)
                    .contains("已被其他程序占用"),
                "真实的占用冲突应被识别为占用，而非退化成裸错误码: {}",
                zonedeck_platform::wide::win_err(&e)
            );

            let _ = UnregisterHotKey(Some(hwnd), HK_HIDE);
            let _ = DestroyWindow(hwnd);
        }
    }

    #[test]
    fn other_hotkey_failures_report_the_error_code_instead_of_guessing() {
        // 非 1409 的失败应带出真实错误码。
        let e = windows::core::Error::from_hresult(windows::core::HRESULT(0x8007_0005u32 as i32));
        let text = hotkey_failure_message("关闭", "Win+Esc", &e);
        assert!(!text.contains("已被其他程序占用"), "不应猜测原因: {text}");
        assert!(text.contains("Win+Esc"), "应带出热键: {text}");
        assert!(text.contains("0x80070005"), "应带出系统错误码: {text}");
    }
}
