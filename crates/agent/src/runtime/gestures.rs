//! 鼠标按键、屏幕四角与空闲自动隐藏：绑定表的下发与触发的派发。
//!
//! 启用工作区与每个窗口组各有一套手势（见 [`GestureTable`]）。钩子只报「哪颗键第几下 /
//! 哪个角」，这里查表决定触发谁：
//! - 同一个手势绑给了好几个目标时全部触发，各自切换自己；
//! - 同一颗键还绑着更长的连击时，短的先挂起，等连击窗口过去、没有下一下才触发
//!   （见 [`zonedeck_domain::gesture::decide_click`]）；连上了下一下就作废，下一下另起
//!   一串（过了窗口、或换了修饰键）则说明没连上，挂起的立即触发。
//!
//! 空闲自动隐藏共用一个 5 秒的轮询：启用工作区照旧，开了空闲隐藏的窗口组各按自己的时长
//! 只藏自己，每段空闲只处理一次。

use std::collections::HashMap;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
use zonedeck_common::{Config, log_warn};
use zonedeck_domain::gesture::{BUTTON_COUNT, GestureTable, GestureTarget, idle_sets};
use zonedeck_domain::idle::{group_idle_step, should_auto_hide};
use zonedeck_platform::input::mouse::{self, HookConfig, MouseTrigger};
use zonedeck_platform::logging;

use super::guard::GuardedAction;
use super::{AUTO_HIDE_INTERVAL_MS, AUTO_HIDE_TIMER_ID, AgentState, Trigger};

/// 挂起的短连击各占一个定时器：第 i 颗键用 `CLICK_DEFER_TIMER_BASE + i`。
pub(super) const CLICK_DEFER_TIMER_BASE: usize = 20;

/// 手势的运行期状态：绑定表、挂起的短连击、窗口组的空闲闩。
#[derive(Debug, Default)]
pub(super) struct Gestures {
    table: GestureTable,
    /// 每颗键上挂起、等着确认没有下一下的短连击命中的目标。
    deferred: [Option<Vec<GestureTarget>>; BUTTON_COUNT],
    /// 开了空闲隐藏的窗口组及其时长（分钟）。
    idle_sets: Vec<(String, u32)>,
    /// 窗口组在这一段空闲里是否已经处理过，见 [`group_idle_step`]。
    idle_fired: HashMap<String, bool>,
}

/// 钩子要盯的东西：绑定表汇总出的按键 / 角落，加上全局的连击窗口与「仅快速移动」。
pub(super) fn hook_config(table: &GestureTable, config: &Config) -> HookConfig {
    HookConfig {
        clicks: table.click_reach(),
        corners: table.corner_mask(),
        fast_only: config.setting.corner_fast_only,
        multi_click_ms: config.setting.multi_click_ms,
        sided: config.setting.distinguish_modifier_sides,
    }
}

impl AgentState {
    /// 按当前配置重建绑定表，下发给鼠标钩子，并按需开关空闲轮询。挂起的短连击一律作废。
    pub(super) fn configure_gestures(&mut self, hwnd: HWND) {
        self.cancel_deferred_clicks(hwnd);
        let table = GestureTable::from_config(&self.config);
        let hook = hook_config(&table, &self.config);
        // 监控停用期间不装鼠标钩子。
        let want_mouse = self.monitoring && hook.wants_hook();
        if want_mouse {
            mouse::configure(&hook);
        } else if self.monitoring && self.mouse_hook_wanted != Some(false) {
            logging::debug("鼠标按键与四角均未启用，不安装鼠标钩子");
        }
        self.mouse_hook_wanted = self.monitoring.then_some(want_mouse);
        let mouse_armed = self
            .input_hooks
            .as_ref()
            .is_some_and(|hooks| hooks.set_mouse(want_mouse));
        if want_mouse && !mouse_armed {
            log_warn!("鼠标钩子安装失败，鼠标按键绑定与四角触发不生效");
        }
        self.gestures.table = table;

        let idle = idle_sets(&self.config);
        let stale = &mut self.gestures.idle_fired;
        stale.retain(|id, _| idle.iter().any(|(s, _)| s == id));
        self.gestures.idle_sets = idle;
        unsafe {
            let _ = KillTimer(Some(hwnd), AUTO_HIDE_TIMER_ID);
            if self.config.setting.auto_hide_enabled || !self.gestures.idle_sets.is_empty() {
                SetTimer(Some(hwnd), AUTO_HIDE_TIMER_ID, AUTO_HIDE_INTERVAL_MS, None);
            }
        }
    }

    /// 钩子报来的一次按键或角落。
    pub(super) fn on_mouse_trigger(&mut self, hwnd: HWND, wparam: usize, lparam: isize) {
        match MouseTrigger::decode(wparam, lparam) {
            Some(MouseTrigger::Corner { corner }) => {
                let targets = self.gestures.table.corner_targets(corner).to_vec();
                let restore = self.config.setting.allow_move_restore;
                self.fire_gesture(&targets, Trigger::Corner, restore);
            }
            Some(MouseTrigger::Button {
                button,
                count,
                modifiers,
            }) => {
                if count > 1 {
                    // 连上了下一下：挂起的短连击作废，由这一下重新定夺。
                    self.cancel_deferred_click(hwnd, button);
                } else {
                    // 另起一串（过了窗口或换了修饰键）：挂起的短连击已确定没有下一下，先触发它。
                    self.on_deferred_click(hwnd, button);
                }
                let decision = self.gestures.table.decide_click(button, count, modifiers);
                if decision.targets.is_empty() {
                    return;
                }
                if decision.defer {
                    self.gestures.deferred[button] = Some(decision.targets);
                    unsafe {
                        SetTimer(
                            Some(hwnd),
                            CLICK_DEFER_TIMER_BASE + button,
                            self.config.setting.multi_click_ms,
                            None,
                        );
                    }
                } else {
                    let restore = self.config.setting.allow_click_restore;
                    self.fire_gesture(&decision.targets, Trigger::MouseButton, restore);
                }
            }
            None => {}
        }
    }

    /// 挂起的短连击到点：连击窗口里没有下一下，照它触发。
    pub(super) fn on_deferred_click(&mut self, hwnd: HWND, button: usize) {
        unsafe {
            let _ = KillTimer(Some(hwnd), CLICK_DEFER_TIMER_BASE + button);
        }
        let Some(targets) = self
            .gestures
            .deferred
            .get_mut(button)
            .and_then(Option::take)
        else {
            return;
        };
        let restore = self.config.setting.allow_click_restore;
        self.fire_gesture(&targets, Trigger::MouseButton, restore);
    }

    fn cancel_deferred_click(&mut self, hwnd: HWND, button: usize) {
        if let Some(slot) = self.gestures.deferred.get_mut(button)
            && slot.take().is_some()
        {
            unsafe {
                let _ = KillTimer(Some(hwnd), CLICK_DEFER_TIMER_BASE + button);
            }
        }
    }

    fn cancel_deferred_clicks(&mut self, hwnd: HWND) {
        for button in 0..BUTTON_COUNT {
            self.cancel_deferred_click(hwnd, button);
        }
    }

    /// 一个手势命中的目标逐个切换：显示着的藏起来；隐藏着的只有 `restore`（按键恢复 /
    /// 角落恢复）开着才放出来。各目标的去向按触发前的状态定，前一个目标的动作已经顺带
    /// 做到的（主隐藏一并藏起了跟随它的窗口组）不再重复。
    /// 要验证访问密码的留到最后合成一次请求：逐个请求的话，后一个会把前一个顶掉。
    pub(super) fn fire_gesture(
        &mut self,
        targets: &[GestureTarget],
        trigger: Trigger,
        restore: bool,
    ) {
        let before: Vec<(GestureTarget, bool)> = targets
            .iter()
            .map(|t| (t.clone(), self.target_hidden(t)))
            .collect();
        let mut locked: Vec<GuardedAction> = Vec::new();
        for (target, was_hidden) in before {
            let now_hidden = self.target_hidden(&target);
            if was_hidden != now_hidden {
                continue;
            }
            if was_hidden && !restore {
                continue;
            }
            match (target, was_hidden) {
                (GestureTarget::Main, false) => self.apply_hide(trigger),
                (GestureTarget::Set(id), false) => {
                    self.toggle_set(&id, trigger);
                }
                (target, true) => {
                    let action = match target {
                        GestureTarget::Main => GuardedAction::ShowMain,
                        GestureTarget::Set(id) => GuardedAction::ShowSet { id },
                    };
                    if self.locked_groups(std::slice::from_ref(&action)).is_empty() {
                        self.request(vec![action], trigger);
                    } else {
                        locked.push(action);
                    }
                }
            }
        }
        if !locked.is_empty() {
            self.request(locked, trigger);
        }
    }

    fn target_hidden(&self, target: &GestureTarget) -> bool {
        match target {
            GestureTarget::Main => self.main_hidden(),
            GestureTarget::Set(id) => self.set_stash.contains_key(id),
        }
    }

    /// 空闲轮询：启用工作区照旧，开了空闲隐藏的窗口组各按自己的时长只藏自己。
    pub(super) fn on_idle_tick(&mut self) {
        let idle_ms = zonedeck_platform::idle::idle_millis().unwrap_or(0);
        if self.config.setting.auto_hide_enabled
            && should_auto_hide(
                idle_ms,
                self.config.setting.auto_hide_time,
                self.controller.tracks_any() || self.main_hidden(),
            )
        {
            self.apply_hide(Trigger::Idle);
        }
        for (id, minutes) in self.gestures.idle_sets.clone() {
            let fired = self.gestures.idle_fired.get(&id).copied().unwrap_or(false);
            let hidden = self.set_stash.contains_key(&id);
            let step = group_idle_step(fired, idle_ms, minutes, hidden);
            self.gestures.idle_fired.insert(id.clone(), step.fired);
            if step.hide
                && let Some(index) = self.config.sets.iter().position(|s| s.id == id)
            {
                self.cancel_auth("空闲自动隐藏");
                self.hide_set(index, Trigger::Idle);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zonedeck_common::{Deck, MouseSetting};
    use zonedeck_domain::gesture::MODIFIER_COMBOS;
    use zonedeck_domain::hotkey::MOD_CONTROL;

    #[test]
    fn the_hook_follows_every_target_and_the_global_mechanics() {
        let mut config = Config::default();
        config.setting.mouse = MouseSetting::all_off();
        config.global_scope = zonedeck_common::DeckScope::capture(&config.setting);
        let mut set = Deck {
            id: "a".into(),
            ..Deck::default()
        };
        set.overrides.corners_enabled = Some(true);
        set.overrides.top_right_hide = Some(true);
        config.sets.push(set);
        config.setting.corner_fast_only = false;
        config.setting.multi_click_ms = 500;
        config.normalize();

        let hook = hook_config(&GestureTable::from_config(&config), &config);
        assert!(hook.wants_hook(), "窗口组绑了角落也要装钩子");
        assert_eq!(hook.corners, [false, true, false, false]);
        assert_eq!(hook.clicks, [[0; MODIFIER_COMBOS]; BUTTON_COUNT]);
        assert!(!hook.fast_only);
        assert_eq!(hook.multi_click_ms, 500);
    }

    /// 启用工作区绑中键单击、窗口组绑 Ctrl+中键双击：不按 Ctrl 时钩子数到一下就从头数。
    #[test]
    fn the_hook_learns_the_longest_streak_per_modifier_combo() {
        let mut config = Config::default();
        config.setting.mouse = MouseSetting::all_off();
        config.setting.mouse.middle.enabled = true;
        config.setting.mouse.middle.clicks = 1;
        config.global_scope = zonedeck_common::DeckScope::capture(&config.setting);
        let mut set = Deck {
            id: "a".into(),
            ..Deck::default()
        };
        let mut mouse = MouseSetting::all_off();
        mouse.middle.enabled = true;
        mouse.middle.clicks = 2;
        mouse.middle.modifiers = "Ctrl".into();
        set.overrides.mouse_enabled = Some(true);
        set.overrides.mouse = Some(mouse);
        config.sets.push(set);
        config.normalize();

        let hook = hook_config(&GestureTable::from_config(&config), &config);
        let middle = hook.clicks[1];
        assert_eq!(middle[0], 1, "不按 Ctrl 时单击就到头");
        assert_eq!(middle[MOD_CONTROL as usize], 2);
    }
}
