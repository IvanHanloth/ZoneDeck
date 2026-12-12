//! 鼠标按键与屏幕四角的绑定表：谁绑了哪颗键、哪个角，以及一串连击该触发谁。
//!
//! 绑定的目标有两类：启用工作区（[`GestureTarget::Main`]，动作同隐藏热键）与各个窗口组
//! （[`GestureTarget::Set`]，动作同它自己的热键）。同一个手势绑给了好几个目标时全部触发。
//!
//! 钩子只负责数连击（见平台层），这里决定一串连击数到第几下时该触发哪些绑定，以及要不要
//! 先等一等：同一颗键还绑着更长的连击、且修饰键也对得上时，短的那个须等连击窗口过去、
//! 确认没有下一下才触发。

use zonedeck_common::{Config, MouseButton, MouseSetting};

use crate::hotkey::{self, MOD_KINDS, left, parse_modifiers, right};

/// 鼠标按键数，下标顺序同 [`MouseSetting::buttons`]：左、中、右、侧键 1、侧键 2。
pub const BUTTON_COUNT: usize = 5;
/// 屏幕四角，下标顺序：左上、右上、左下、右下。
pub const CORNER_COUNT: usize = 4;
/// 一串连击最多数到几下，同 [`zonedeck_common::config::MAX_CLICKS`]。
const MAX_CLICKS: u8 = zonedeck_common::config::MAX_CLICKS;

/// 手势的作用对象。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum GestureTarget {
    /// 启用工作区：隐藏热键的那一套（含跟随主隐藏的窗口组）。
    Main,
    /// 一个窗口组，按 id。
    Set(String),
}

/// 一颗键上的一条绑定。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonBinding {
    /// 连击几下（1..=3）。
    pub clicks: u8,
    /// 须按住的修饰键位掩码；0 表示不限。
    pub modifiers: u32,
    pub target: GestureTarget,
}

/// 一串连击数到某一下时的结论。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClickDecision {
    /// 这一下命中的目标，按绑定表的次序、不重复。
    pub targets: Vec<GestureTarget>,
    /// 同一颗键还绑着更长、修饰键也对得上的连击：命中的目标须等连击窗口过去、
    /// 没有下一下时才触发；下一下来了就作废。
    pub defer: bool,
}

/// 此刻按住的修饰键共有几种组合：Alt / Ctrl / Shift / Win 四种，左右各一位。
pub const MODIFIER_COMBOS: usize = 256;

/// 一颗键在每种修饰键组合下最长能连到几下（下标见 [`reach_index`]）；0 表示此刻什么都触发不了。
pub type ClickReach = [u8; MODIFIER_COMBOS];

/// 修饰键掩码在 [`ClickReach`] 里的下标：低四位为左侧、高四位为右侧；没带左右信息的按左侧算。
pub fn reach_index(modifiers: u32) -> usize {
    let (l, r) = ((modifiers >> 4) & MOD_KINDS, (modifiers >> 8) & MOD_KINDS);
    let unsided = modifiers & MOD_KINDS & !(l | r);
    ((l | unsided) | (r << 4)) as usize
}

/// [`reach_index`] 的逆。
fn reach_modifiers(index: usize) -> u32 {
    let index = index as u32;
    left(index & MOD_KINDS) | right(index >> 4)
}

/// 绑定要求的修饰键与此刻按住的是否相符：不要求时什么都行，要求时须完全一致
/// （指明了左右的，左右也须一致）。
pub fn modifiers_match(required: u32, current: u32) -> bool {
    required == 0 || hotkey::modifiers_match(required, current)
}

/// 一颗键的连击数到第 `count` 下、按住 `modifiers` 时该触发谁。
pub fn decide_click(bindings: &[ButtonBinding], count: u8, modifiers: u32) -> ClickDecision {
    let mut targets: Vec<GestureTarget> = Vec::new();
    for b in bindings {
        if b.clicks == count
            && modifiers_match(b.modifiers, modifiers)
            && !targets.contains(&b.target)
        {
            targets.push(b.target.clone());
        }
    }
    let defer = !targets.is_empty()
        && bindings
            .iter()
            .any(|b| b.clicks > count && modifiers_match(b.modifiers, modifiers));
    ClickDecision { targets, defer }
}

/// 一颗键的绑定在每种修饰键组合下最长连到几下，与 [`decide_click`] 用同一条吻合规则：
/// 钩子数到这里就该从头数，因为再往下数已不可能命中任何绑定。
pub fn click_reach(bindings: &[ButtonBinding]) -> ClickReach {
    std::array::from_fn(|index| {
        bindings
            .iter()
            .filter(|b| modifiers_match(b.modifiers, reach_modifiers(index)))
            .map(|b| b.clicks)
            .max()
            .unwrap_or(0)
    })
}

/// 一个目标的手势配置：按键、四角，已按通道开关过滤。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetGestures {
    pub target: GestureTarget,
    /// 鼠标按键；通道关掉时全关。
    pub mouse: MouseSetting,
    /// 四角，顺序同 [`CORNER_COUNT`]；通道关掉时全关。
    pub corners: [bool; CORNER_COUNT],
}

impl TargetGestures {
    /// 从一套生效配置里取出手势，关掉的通道当作没配。
    pub fn new(
        target: GestureTarget,
        mouse_enabled: bool,
        mouse: &MouseSetting,
        corners_enabled: bool,
        corners: [bool; CORNER_COUNT],
    ) -> Self {
        Self {
            target,
            mouse: if mouse_enabled {
                mouse.clone()
            } else {
                MouseSetting::all_off()
            },
            corners: if corners_enabled {
                corners
            } else {
                [false; CORNER_COUNT]
            },
        }
    }
}

/// 所有目标的手势汇总成按键 / 角落索引的绑定表。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GestureTable {
    /// 每颗键上的绑定，按目标次序（启用工作区在前，窗口组按配置次序）。
    pub buttons: [Vec<ButtonBinding>; BUTTON_COUNT],
    /// 每个角绑给了谁。
    pub corners: [Vec<GestureTarget>; CORNER_COUNT],
}

impl GestureTable {
    pub fn build(targets: &[TargetGestures]) -> Self {
        let mut table = Self::default();
        for t in targets {
            for (slot, button) in table.buttons.iter_mut().zip(t.mouse.buttons()) {
                if let Some(binding) = binding_of(button, &t.target) {
                    slot.push(binding);
                }
            }
            for (slot, on) in table.corners.iter_mut().zip(t.corners) {
                if on {
                    slot.push(t.target.clone());
                }
            }
        }
        table
    }

    /// 启用工作区与各窗口组的手势：启用工作区取顶层生效配置，窗口组取各自的生效配置。
    /// 没开「区分左右修饰键」时，绑定里的左右信息不起作用。
    pub fn from_config(config: &Config) -> Self {
        let mut table = Self::build(&config_targets(config));
        if !config.setting.distinguish_modifier_sides {
            for binding in table.buttons.iter_mut().flatten() {
                binding.modifiers &= MOD_KINDS;
            }
        }
        table
    }

    /// 每颗键最长要数到几下；0 表示没有绑定，钩子不必理它。
    pub fn max_clicks(&self) -> [u8; BUTTON_COUNT] {
        self.buttons
            .each_ref()
            .map(|list| list.iter().map(|b| b.clicks).max().unwrap_or(0))
    }

    /// 每颗键按修饰键组合细分的最长连击，见 [`click_reach`]。
    pub fn click_reach(&self) -> [ClickReach; BUTTON_COUNT] {
        self.buttons.each_ref().map(|list| click_reach(list))
    }

    /// 哪几个角有人绑。
    pub fn corner_mask(&self) -> [bool; CORNER_COUNT] {
        self.corners.each_ref().map(|list| !list.is_empty())
    }

    /// 一颗绑定都没有：不必装鼠标钩子。
    pub fn is_empty(&self) -> bool {
        self.buttons.iter().all(Vec::is_empty) && self.corners.iter().all(Vec::is_empty)
    }

    /// 第 `button` 颗键连到第 `count` 下时该触发谁；下标越界时什么都不触发。
    pub fn decide_click(&self, button: usize, count: u8, modifiers: u32) -> ClickDecision {
        self.buttons
            .get(button)
            .map(|list| decide_click(list, count, modifiers))
            .unwrap_or_default()
    }

    /// 第 `corner` 个角绑给了谁。
    pub fn corner_targets(&self, corner: usize) -> &[GestureTarget] {
        self.corners.get(corner).map_or(&[], Vec::as_slice)
    }
}

fn binding_of(button: &MouseButton, target: &GestureTarget) -> Option<ButtonBinding> {
    button.enabled.then(|| ButtonBinding {
        clicks: button.clicks.clamp(1, MAX_CLICKS),
        modifiers: parse_modifiers(&button.modifiers),
        target: target.clone(),
    })
}

/// 配置里所有手势目标：启用工作区在前，窗口组按配置次序。
pub fn config_targets(config: &Config) -> Vec<TargetGestures> {
    let s = &config.setting;
    let mut targets = vec![TargetGestures::new(
        GestureTarget::Main,
        s.mouse_enabled,
        &s.mouse,
        s.corners_enabled,
        [
            s.top_left_hide,
            s.top_right_hide,
            s.bottom_left_hide,
            s.bottom_right_hide,
        ],
    )];
    for set in &config.sets {
        let scope = config.effective_scope(&set.id);
        targets.push(TargetGestures::new(
            GestureTarget::Set(set.id.clone()),
            scope.mouse_enabled,
            &scope.mouse,
            scope.corners_enabled,
            [
                scope.top_left_hide,
                scope.top_right_hide,
                scope.bottom_left_hide,
                scope.bottom_right_hide,
            ],
        ));
    }
    targets
}

/// 开着空闲自动隐藏的窗口组及其阈值（分钟），按配置次序。启用工作区的见顶层配置。
pub fn idle_sets(config: &Config) -> Vec<(String, u32)> {
    config
        .sets
        .iter()
        .filter_map(|set| {
            let scope = config.effective_scope(&set.id);
            scope
                .auto_hide_enabled
                .then(|| (set.id.clone(), scope.auto_hide_time))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hotkey::{MOD_CONTROL, MOD_SHIFT};
    use zonedeck_common::Deck;

    fn set(id: &str) -> GestureTarget {
        GestureTarget::Set(id.to_string())
    }

    fn bind(clicks: u8, modifiers: u32, target: GestureTarget) -> ButtonBinding {
        ButtonBinding {
            clicks,
            modifiers,
            target,
        }
    }

    #[test]
    fn modifiers_match_any_when_unrequired_and_exactly_otherwise() {
        assert!(modifiers_match(0, 0));
        assert!(modifiers_match(0, MOD_CONTROL));
        assert!(modifiers_match(MOD_CONTROL, MOD_CONTROL));
        assert!(!modifiers_match(MOD_CONTROL, 0));
        assert!(!modifiers_match(MOD_CONTROL, MOD_CONTROL | MOD_SHIFT));
    }

    #[test]
    fn one_gesture_bound_to_several_targets_fires_them_all() {
        let list = [
            bind(2, 0, GestureTarget::Main),
            bind(2, 0, set("a")),
            bind(2, 0, set("b")),
        ];
        let d = decide_click(&list, 2, 0);
        assert_eq!(d.targets, vec![GestureTarget::Main, set("a"), set("b")]);
        assert!(!d.defer);
        assert_eq!(decide_click(&list, 1, 0), ClickDecision::default());
    }

    #[test]
    fn a_shorter_streak_waits_for_a_longer_one_on_the_same_button() {
        let list = [bind(2, 0, set("a")), bind(3, 0, set("b"))];
        let second = decide_click(&list, 2, 0);
        assert_eq!(second.targets, vec![set("a")]);
        assert!(second.defer, "还可能连到第三下，先等");
        let third = decide_click(&list, 3, 0);
        assert_eq!(third.targets, vec![set("b")]);
        assert!(!third.defer, "没有更长的了，立即触发");
    }

    #[test]
    fn a_longer_streak_with_other_modifiers_does_not_hold_the_shorter_one() {
        let list = [bind(2, 0, set("a")), bind(3, MOD_CONTROL, set("b"))];
        let d = decide_click(&list, 2, 0);
        assert_eq!(d.targets, vec![set("a")]);
        assert!(!d.defer, "没按 Ctrl，三连击那条不可能成立");
        let d = decide_click(&list, 2, MOD_CONTROL);
        assert!(d.defer, "按着 Ctrl 时三连击仍可能成立");
    }

    #[test]
    fn modifiers_are_checked_per_binding() {
        let list = [
            bind(1, MOD_CONTROL, GestureTarget::Main),
            bind(1, 0, set("a")),
        ];
        assert_eq!(decide_click(&list, 1, 0).targets, vec![set("a")]);
        assert_eq!(
            decide_click(&list, 1, MOD_CONTROL).targets,
            vec![GestureTarget::Main, set("a")]
        );
        assert_eq!(
            decide_click(&list, 1, MOD_SHIFT).targets,
            vec![set("a")],
            "要求 Ctrl 的那条须完全吻合"
        );
    }

    #[test]
    fn the_reach_of_a_button_depends_on_the_modifiers_held() {
        // 启用工作区：中键单击；窗口组：Ctrl+中键双击。
        let list = [
            bind(1, 0, GestureTarget::Main),
            bind(2, MOD_CONTROL, set("a")),
        ];
        let reach = click_reach(&list);
        assert_eq!(reach[0], 1, "不按修饰键时单击就到头，下一下从头数");
        assert_eq!(reach[MOD_CONTROL as usize], 2);
        assert_eq!(reach[MOD_SHIFT as usize], 1, "不限修饰键的单击照样算");
        let d = decide_click(&list, 1, 0);
        assert!(!d.defer, "数到头的那一下立即触发");

        let only_ctrl = click_reach(&[bind(3, MOD_CONTROL, set("a"))]);
        assert_eq!(only_ctrl[0], 0);
        assert_eq!(only_ctrl[MOD_CONTROL as usize], 3);
        assert_eq!(click_reach(&[]), [0; MODIFIER_COMBOS]);
    }

    #[test]
    fn nothing_matched_means_nothing_to_wait_for() {
        let list = [bind(3, 0, set("a"))];
        let d = decide_click(&list, 2, 0);
        assert!(d.targets.is_empty() && !d.defer);
    }

    fn group(id: &str) -> Deck {
        Deck {
            id: id.to_string(),
            ..Deck::default()
        }
    }

    #[test]
    fn the_table_collects_main_and_group_bindings() {
        let mut config = Config::default();
        config.setting.mouse = MouseSetting::all_off();
        config.setting.mouse.middle.enabled = true;
        config.setting.mouse.middle.clicks = 2;
        config.global_scope = zonedeck_common::DeckScope::capture(&config.setting);
        let mut a = group("a");
        let mut mouse = MouseSetting::all_off();
        mouse.middle.enabled = true;
        mouse.middle.clicks = 3;
        mouse.side1.enabled = true;
        mouse.side1.modifiers = "Ctrl".into();
        a.overrides.mouse_enabled = Some(true);
        a.overrides.mouse = Some(mouse);
        a.overrides.corners_enabled = Some(true);
        a.overrides.bottom_right_hide = Some(true);
        let mut b = group("b");
        // 通道关着：绑定不算数。
        b.overrides.mouse_enabled = Some(false);
        b.overrides.mouse = Some(MouseSetting::default());
        b.overrides.top_left_hide = Some(true);
        config.sets = vec![a, b];
        config.normalize();

        let table = GestureTable::from_config(&config);
        assert_eq!(
            table.buttons[1],
            vec![bind(2, 0, GestureTarget::Main), bind(3, 0, set("a"))]
        );
        assert_eq!(table.buttons[3], vec![bind(1, MOD_CONTROL, set("a"))]);
        assert!(table.buttons[0].is_empty());
        assert_eq!(table.max_clicks(), [0, 3, 0, 1, 0]);
        assert_eq!(table.corner_mask(), [false, false, false, true]);
        assert_eq!(table.corner_targets(3), &[set("a")]);
        assert!(table.corner_targets(0).is_empty(), "b 的四角通道关着");

        let d = table.decide_click(1, 2, 0);
        assert_eq!(d.targets, vec![GestureTarget::Main]);
        assert!(d.defer, "a 绑了中键三连击");
        assert_eq!(table.decide_click(9, 1, 0), ClickDecision::default());
    }

    #[test]
    fn a_new_group_has_no_gestures_and_an_all_off_config_needs_no_hook() {
        let mut config = Config::default();
        config.setting.mouse = MouseSetting::all_off();
        config.global_scope = zonedeck_common::DeckScope::capture(&config.setting);
        config.sets = vec![group("a")];
        config.normalize();
        assert!(GestureTable::from_config(&config).is_empty());
        assert!(idle_sets(&config).is_empty());
    }

    #[test]
    fn groups_with_idle_hide_are_listed_with_their_own_threshold() {
        let mut config = Config::default();
        let mut a = group("a");
        a.overrides.auto_hide_enabled = Some(true);
        a.overrides.auto_hide_time = Some(30);
        config.sets = vec![a, group("b")];
        config.normalize();
        assert_eq!(idle_sets(&config), vec![("a".to_string(), 30)]);
    }

    #[test]
    fn reach_index_tells_the_sides_apart() {
        for index in 0..MODIFIER_COMBOS {
            assert_eq!(reach_index(reach_modifiers(index)), index);
        }
        assert_eq!(reach_index(MOD_CONTROL), reach_index(left(MOD_CONTROL)));
    }

    /// 左 Ctrl 单击、右 Ctrl 双击各归各的：按着左 Ctrl 时数到一下就到头。
    #[test]
    fn sides_count_only_when_the_setting_is_on() {
        let mut config = Config::default();
        config.setting.mouse = MouseSetting::all_off();
        config.setting.mouse.middle.enabled = true;
        config.setting.mouse.middle.modifiers = "LCtrl".into();
        let (l, r) = (left(MOD_CONTROL), right(MOD_CONTROL));

        config.setting.distinguish_modifier_sides = true;
        let table = GestureTable::from_config(&config);
        assert_eq!(
            table.decide_click(1, 1, l).targets,
            vec![GestureTarget::Main]
        );
        assert!(table.decide_click(1, 1, r).targets.is_empty());
        let reach = table.click_reach()[1];
        assert_eq!((reach[reach_index(l)], reach[reach_index(r)]), (1, 0));

        config.setting.distinguish_modifier_sides = false;
        let table = GestureTable::from_config(&config);
        assert_eq!(
            table.decide_click(1, 1, r).targets,
            vec![GestureTarget::Main]
        );
    }
}
