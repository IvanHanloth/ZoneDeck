//! 热键的注册与撤销，以及「哪些冲突已经提醒过」的记忆。
//!
//! 只管注册这件事：组合怎么解析在 [`zonedeck_domain::hotkey`]，谁该在什么时候
//! 上下线由 [`super::AgentState`] 决定，冲突提醒也由它发——本模块把该提醒的返回去。

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, RegisterHotKey, UnregisterHotKey,
};
use zonedeck_common::config::Config;
use zonedeck_common::log_warn;
use zonedeck_domain::hotkey::{
    HotkeyParseError, MOD_KINDS, MOD_NOREPEAT, ParsedHotkey, is_disabled, parse_hotkey,
};
use zonedeck_platform::i18n::{self, Lang, Msg};
use zonedeck_platform::input::hooks::InputHooks;
use zonedeck_platform::input::{keyboard, listen};
use zonedeck_platform::logging;

use super::decks::deck_label;
use super::log_fmt::{hotkey_duplicate_message, hotkey_failure_message, is_hotkey_taken};
use super::sets::set_label;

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
/// 窗口组切换键的起始 ID，第 n 个窗口组占 `HK_SET_BASE + n`；须排在所有工作区之后。
pub(super) const HK_SET_BASE: i32 = 5000;

/// 一条没能生效的热键。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct HotkeyConflict {
    /// 功能名，随界面语言。
    pub name: String,
    /// 配置里的原始组合。
    pub raw: String,
    /// 与之重复的那条 ZoneDeck 热键的功能名；`None` 即被其他程序占用。
    pub duplicate_of: Option<String>,
}

/// 已提醒过的热键冲突，按（热键 ID，组合，是否重复）记；只提醒新出现的，消失后再出现会重新提醒。
#[derive(Default)]
struct ConflictMemo(Vec<(i32, String, bool)>);

impl ConflictMemo {
    /// 用本次的冲突刷新记忆，返回其中值得提醒的。
    fn refresh(&mut self, current: Vec<(i32, HotkeyConflict)>) -> Vec<HotkeyConflict> {
        let keys: Vec<(i32, String, bool)> = current
            .iter()
            .map(|(id, c)| (*id, c.raw.clone(), c.duplicate_of.is_some()))
            .collect();
        let fresh = current
            .into_iter()
            .zip(&keys)
            .filter(|(_, key)| !self.0.contains(key))
            .map(|((_, conflict), _)| conflict)
            .collect();
        self.0 = keys;
        fresh
    }
}

/// 一条待注册的热键。
struct HotkeySpec<'a> {
    id: i32,
    /// 日志里的中文名。
    label: String,
    /// 通知里的功能名，随界面语言。
    name: String,
    /// 配置里的原始组合。
    raw: &'a str,
    /// 「低级键盘钩子」开关。
    hook: bool,
    /// 「不传递」开关。
    swallow: bool,
}

impl<'a> HotkeySpec<'a> {
    fn fixed(
        id: i32,
        label: &str,
        name: Msg,
        raw: &'a str,
        hook: bool,
        swallow: bool,
        lang: Lang,
    ) -> Self {
        Self {
            id,
            label: label.to_string(),
            name: name.text(lang).to_string(),
            raw,
            hook,
            swallow,
        }
    }
}

/// 一条待装进键盘钩子的热键。
struct HookedHotkey {
    id: i32,
    /// 日志里的中文名。
    label: String,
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
    /// 已提醒过的热键冲突。
    conflicts: ConflictMemo,
    /// 热键当前是否已注册（避免重复 RegisterHotKey）。
    armed: bool,
}

impl HotkeyRegistry {
    /// 让热键与 `want` 对齐。幂等：已是目标状态时什么都不做。
    /// 返回本次新出现、值得提醒用户的冲突。
    pub(super) fn sync(
        &mut self,
        want: bool,
        hwnd: HWND,
        config: &Config,
        hooks: Option<&InputHooks>,
    ) -> Vec<HotkeyConflict> {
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

    /// 按配置注册全部热键，返回其中值得提醒用户的新增冲突。
    fn register_hotkeys(
        &mut self,
        hwnd: HWND,
        config: &Config,
        hooks: Option<&InputHooks>,
    ) -> Vec<HotkeyConflict> {
        let specs = hotkey_specs(config, i18n::lang());
        let raws: Vec<&str> = specs.iter().map(|s| s.raw).collect();
        let sided = config.setting.distinguish_modifier_sides;
        let mut registered: Vec<i32> = Vec::new();
        // 真正生效的那些，交给按键监听放行；被占用、没注册上的仍是普通按键。
        let mut live: Vec<ParsedHotkey> = Vec::new();
        let mut hooked: Vec<HookedHotkey> = Vec::new();
        let mut conflicts: Vec<(i32, HotkeyConflict)> = Vec::new();
        for (spec, duplicate) in specs.iter().zip(duplicate_of(&raws, sided)) {
            let (label, raw) = (&spec.label, spec.raw);
            if is_disabled(raw) {
                logging::debug(&format!("{label}热键已置空，不注册"));
                continue;
            }
            // 与更早一条组合相同的不再注册，先到的那条生效。
            if let Some(first) = duplicate.map(|i| &specs[i]) {
                log_warn!("{}", hotkey_duplicate_message(label, raw, &first.label));
                conflicts.push((
                    spec.id,
                    HotkeyConflict {
                        name: spec.name.clone(),
                        raw: raw.to_string(),
                        duplicate_of: Some(first.name.clone()),
                    },
                ));
                continue;
            }
            match parse(raw, sided) {
                // 纯修饰键、多主键与区分左右的组合 RegisterHotKey 表达不了，只能走钩子。
                Ok(hk) if spec.hook || hk.requires_hook() => hooked.push(HookedHotkey {
                    id: spec.id,
                    label: label.clone(),
                    raw: raw.to_string(),
                    hotkey: hk,
                    swallow: spec.swallow,
                }),
                Ok(hk) => {
                    let Some(vk) = hk.single() else { continue };
                    unsafe {
                        match register(hwnd, spec.id, hk.modifiers, vk) {
                            Ok(()) => {
                                registered.push(spec.id);
                                live.push(hk);
                                logging::debug(&format!("{label}热键已注册: {raw}"));
                            }
                            Err(e) => {
                                log_warn!("{}", hotkey_failure_message(label, raw, &e));
                                if is_hotkey_taken(&e) {
                                    conflicts.push((
                                        spec.id,
                                        HotkeyConflict {
                                            name: spec.name.clone(),
                                            raw: raw.to_string(),
                                            duplicate_of: None,
                                        },
                                    ));
                                }
                            }
                        }
                    }
                }
                Err(e) => log_warn!("{label}热键解析失败，该热键不生效: {raw} — {e}"),
            }
        }
        self.registered = registered;
        live.extend(self.arm_hook_hotkeys(hwnd, hooked, hooks));
        listen::set_hotkeys(&live);
        self.conflicts.refresh(conflicts)
    }

    /// 把走钩子的热键装载进键盘钩子；安装失败时能回退的回退 `RegisterHotKey`。
    /// 返回其中生效了的。
    fn arm_hook_hotkeys(
        &mut self,
        hwnd: HWND,
        hooked: Vec<HookedHotkey>,
        hooks: Option<&InputHooks>,
    ) -> Vec<ParsedHotkey> {
        if hooked.is_empty() {
            keyboard::set_hotkeys(&[]);
            set_keyboard_hook(hooks, false);
            return Vec::new();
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
            return hooked.into_iter().map(|h| h.hotkey).collect();
        }
        keyboard::set_hotkeys(&[]);
        log_warn!("键盘钩子安装失败，「不传递」不生效");
        let mut live = Vec::new();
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
                        live.push(h.hotkey.clone());
                        logging::debug(&format!("{}热键已回退为普通注册: {}", h.label, h.raw))
                    }
                    Err(e) => log_warn!("{}", hotkey_failure_message(&h.label, &h.raw, &e)),
                }
            }
        }
        live
    }

    fn unregister_hotkeys(&mut self, hwnd: HWND, hooks: Option<&InputHooks>) {
        unsafe {
            for id in self.registered.drain(..) {
                let _ = UnregisterHotKey(Some(hwnd), id);
            }
        }
        keyboard::set_hotkeys(&[]);
        listen::set_hotkeys(&[]);
        set_keyboard_hook(hooks, false);
    }
}

/// 全部热键，按注册顺序：固定功能键、逐个工作区的直达键，再是收录与循环切换。
///
/// 直达键不单独提供「键盘钩子 / 不传递」开关：多主键组合（例如 Ctrl+1+Q）
/// `RegisterHotKey` 表达不了，`requires_hook()` 会把它们自动送进钩子。
fn hotkey_specs(config: &Config, lang: Lang) -> Vec<HotkeySpec<'_>> {
    let h = &config.hotkey;
    let mut specs = vec![
        HotkeySpec::fixed(
            HK_HIDE,
            "隐藏",
            Msg::HotkeyNameHideShow,
            &h.hide_hotkey,
            h.hide_hook,
            h.hide_intercept,
            lang,
        ),
        HotkeySpec::fixed(
            HK_CLOSE,
            "关闭",
            Msg::HotkeyNameCloseApp,
            &h.close_hotkey,
            h.close_hook,
            h.close_intercept,
            lang,
        ),
        HotkeySpec::fixed(
            HK_HIDE_ONLY,
            "仅隐藏",
            Msg::HotkeyNameHideOnly,
            &h.hide_only_hotkey,
            h.hide_only_hook,
            h.hide_only_intercept,
            lang,
        ),
        HotkeySpec::fixed(
            HK_SHOW_ONLY,
            "仅显示",
            Msg::HotkeyNameShowOnly,
            &h.show_only_hotkey,
            h.show_only_hook,
            h.show_only_intercept,
            lang,
        ),
        HotkeySpec::fixed(
            HK_HIDE_FOREGROUND,
            "隐藏前台窗口",
            Msg::HotkeyNameHideForeground,
            &h.hide_foreground_hotkey,
            h.hide_foreground_hook,
            h.hide_foreground_intercept,
            lang,
        ),
    ];
    specs.extend(config.decks.iter().enumerate().map(|(i, deck)| {
        let name = deck_label(deck, i, lang);
        HotkeySpec {
            id: HK_DECK_BASE + i as i32,
            label: format!("工作区「{name}」直达"),
            name: i18n::tf_in(lang, Msg::HotkeyNameDeckDirect, &[("name", &name)]),
            raw: &deck.hotkey,
            hook: false,
            swallow: false,
        }
    }));
    specs.extend(config.sets.iter().enumerate().map(|(i, set)| {
        let name = set_label(set, i, lang);
        HotkeySpec {
            id: HK_SET_BASE + i as i32,
            label: format!("窗口组「{name}」切换"),
            name: i18n::tf_in(lang, Msg::HotkeyNameSetToggle, &[("name", &name)]),
            raw: &set.hotkey,
            hook: false,
            swallow: false,
        }
    }));
    specs.extend([
        HotkeySpec::fixed(
            HK_CAPTURE_WINDOWS,
            "收录当前窗口",
            Msg::HotkeyNameCaptureWindows,
            &h.capture_windows_hotkey,
            h.capture_windows_hook,
            h.capture_windows_intercept,
            lang,
        ),
        HotkeySpec::fixed(
            HK_CAPTURE_DECK,
            "从当前窗口新建工作区",
            Msg::HotkeyNameCaptureDeck,
            &h.capture_deck_hotkey,
            h.capture_deck_hook,
            h.capture_deck_intercept,
            lang,
        ),
        HotkeySpec::fixed(
            HK_DECK_CYCLE,
            "循环切换工作区",
            Msg::HotkeyNameDeckCycle,
            &h.deck_cycle_hotkey,
            h.deck_cycle_hook,
            h.deck_cycle_intercept,
            lang,
        ),
    ]);
    specs
}

/// 解析一条热键；没开「区分左右修饰键」时，写明的左右不起作用。
fn parse(raw: &str, sided: bool) -> Result<ParsedHotkey, HotkeyParseError> {
    let hk = parse_hotkey(raw)?;
    Ok(if sided { hk } else { hk.without_sides() })
}

/// 逐条找出与更早一条冲突的热键，返回那一条的下标。按解析结果比较，
/// 大小写、修饰键顺序、别名不同的同一组合也算重复，`Ctrl+Q` 与 `LCtrl+Q` 会被同一次按键
/// 命中，同样算；置空与解析不了的不参与。
fn duplicate_of(raws: &[&str], sided: bool) -> Vec<Option<usize>> {
    let parsed: Vec<Option<ParsedHotkey>> = raws.iter().map(|raw| parse(raw, sided).ok()).collect();
    parsed
        .iter()
        .enumerate()
        .map(|(i, hk)| {
            let hk = hk.as_ref()?;
            parsed[..i]
                .iter()
                .position(|p| p.as_ref().is_some_and(|p| p.overlaps(hk)))
        })
        .collect()
}

/// 请求钩子线程把键盘钩子对齐 `on`，返回对齐后是否已装上。
fn set_keyboard_hook(hooks: Option<&InputHooks>, on: bool) -> bool {
    hooks.is_some_and(|h| h.set_keyboard(on))
}

/// 注册一个系统热键。`MOD_NOREPEAT` 让长按只触发一次；系统热键不分左右，侧位一律抹掉。
unsafe fn register(hwnd: HWND, id: i32, modifiers: u32, vk: u16) -> windows::core::Result<()> {
    unsafe {
        RegisterHotKey(
            Some(hwnd),
            id,
            HOT_KEY_MODIFIERS((modifiers & MOD_KINDS) | MOD_NOREPEAT),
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

    fn occupied(name: &str, raw: &str) -> HotkeyConflict {
        HotkeyConflict {
            name: name.to_string(),
            raw: raw.to_string(),
            duplicate_of: None,
        }
    }

    #[test]
    fn only_new_conflicts_are_worth_a_toast() {
        let hide = (HK_HIDE, occupied("隐藏 / 显示当前工作区", "Ctrl+Q"));
        let close = (HK_CLOSE, occupied("关闭核心", "Win+Esc"));
        let mut memo = ConflictMemo::default();

        assert_eq!(memo.refresh(vec![hide.clone()]), vec![hide.1.clone()]);
        assert!(
            memo.refresh(vec![hide.clone()]).is_empty(),
            "重注册同一条被占用的热键不该再提醒一次"
        );
        assert_eq!(
            memo.refresh(vec![hide.clone(), close.clone()]),
            vec![close.1],
            "只提醒新增的那条"
        );

        assert!(memo.refresh(Vec::new()).is_empty(), "冲突消失时无话可说");
        assert_eq!(
            memo.refresh(vec![hide.clone()]),
            vec![hide.1.clone()],
            "冲突消失后再出现，值得重新提醒"
        );

        let duplicate = HotkeyConflict {
            duplicate_of: Some("关闭核心".to_string()),
            ..hide.1
        };
        assert_eq!(
            memo.refresh(vec![(HK_HIDE, duplicate.clone())]),
            vec![duplicate],
            "同一组合从被占用变成与自己重复，须重新提醒"
        );
    }

    #[test]
    fn a_combo_written_again_duplicates_the_first_one() {
        assert_eq!(
            duplicate_of(
                &[
                    "Ctrl+Q",
                    "Alt+W",
                    "ctrl+q",
                    "",
                    "Q+Control",
                    "Shift+Ctrl+Q",
                    "W+Alt",
                ],
                false
            ),
            vec![None, None, Some(0), None, Some(0), None, Some(1)]
        );
        assert_eq!(
            duplicate_of(&["Ctrl+Q+W", "Ctrl+W+Q"], false),
            vec![None, Some(0)],
            "多主键组合不计按键顺序"
        );
    }

    #[test]
    fn left_and_right_are_different_hotkeys_only_when_the_setting_is_on() {
        let raws = ["LCtrl+Q", "RCtrl+Q", "Ctrl+Q"];
        assert_eq!(duplicate_of(&raws, true), vec![None, None, Some(0)]);
        assert_eq!(duplicate_of(&raws, false), vec![None, Some(0), Some(0)]);
        assert!(parse("LCtrl+Q", true).unwrap().requires_hook());
        assert!(!parse("LCtrl+Q", false).unwrap().requires_hook());
    }

    #[test]
    fn empty_and_unparsable_hotkeys_never_count_as_duplicates() {
        assert_eq!(
            duplicate_of(&["", " ", "Foo+Bar", "Foo+Bar"], false),
            vec![None; 4]
        );
    }

    /// 直达键的功能名（冲突通知里的名字）与日志名都用工作区的显示名。
    #[test]
    fn deck_direct_hotkeys_are_named_after_their_deck() {
        let mut config = Config::default();
        config.decks[0].name = "摸鱼".to_string();
        let specs = hotkey_specs(&config, Lang::ZhCn);
        let direct = specs
            .iter()
            .find(|s| s.id == HK_DECK_BASE)
            .expect("每个工作区都有一条直达键");
        assert!(direct.name.contains("摸鱼"), "{}", direct.name);
        assert!(
            !direct.name.contains("{name}"),
            "占位符须替换: {}",
            direct.name
        );
        assert!(direct.label.contains("摸鱼"), "{}", direct.label);
    }

    /// 未命名的默认工作区，冲突与重复通知里的功能名与配置界面一致。
    #[test]
    fn the_default_deck_hotkey_is_named_like_the_settings_app() {
        let config = Config::default();
        for (lang, expected) in [
            (Lang::ZhCn, "切换到工作区『默认工作区』"),
            (Lang::En, "Switch to workspace “Default workspace”"),
            (Lang::ZhTw, "切換到工作區『預設工作區』"),
        ] {
            let specs = hotkey_specs(&config, lang);
            let direct = specs
                .iter()
                .find(|s| s.id == HK_DECK_BASE)
                .expect("每个工作区都有一条直达键");
            assert_eq!(direct.name, expected, "{lang:?}");
        }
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

    #[test]
    fn a_duplicate_is_not_blamed_on_another_program() {
        let text = hotkey_duplicate_message("仅隐藏", "Ctrl+Q", "隐藏");
        assert!(text.contains("与 ZoneDeck 的「隐藏」热键重复"), "{text}");
        assert!(!text.contains("其他程序"), "{text}");
    }

    /// 生效着的单主键热键交给按键监听放行：注册上的与钩子装不上而回退注册的都算，
    /// 撤销后随即收回。
    #[test]
    fn the_key_listener_follows_the_hotkeys_in_effect() {
        use zonedeck_domain::hotkey::{MOD_CONTROL, MOD_SHIFT};
        const F22: u16 = 0x85;
        const F23: u16 = 0x86;
        let hwnd = test_window();
        let mut config = Config::default();
        config.hotkey.hide_hotkey = "Shift+F22".to_string();
        config.hotkey.close_hotkey = "Shift+F23".to_string();
        config.hotkey.close_hook = true;
        let mut registry = HotkeyRegistry::default();

        registry.sync(true, hwnd, &config, None);
        assert!(listen::is_hotkey(F22, MOD_SHIFT));
        assert!(listen::is_hotkey(F23, MOD_SHIFT));
        assert!(!listen::is_hotkey(F22, 0) && !listen::is_hotkey(F22, MOD_SHIFT | MOD_CONTROL));

        registry.sync(false, hwnd, &config, None);
        config.hotkey.hide_hotkey.clear();
        registry.sync(true, hwnd, &config, None);
        assert!(!listen::is_hotkey(F22, MOD_SHIFT), "重新注册后按新的来");
        assert!(listen::is_hotkey(F23, MOD_SHIFT));
        registry.sync(false, hwnd, &config, None);
        assert!(!listen::is_hotkey(F23, MOD_SHIFT));
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }

    fn test_window() -> HWND {
        unsafe {
            CreateWindowExW(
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
            .expect("创建测试窗口失败")
        }
    }

    /// 用重复注册制造真实的占用冲突，验证 RegisterHotKey 确实报出 1409。
    #[test]
    fn duplicate_registration_really_yields_the_occupied_message() {
        unsafe {
            let hwnd = test_window();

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
