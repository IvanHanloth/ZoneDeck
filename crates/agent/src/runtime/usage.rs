//! 匿名用量记账：把核心里的动作折成计数，交给 [`UsageStore`] 按日累加。
//!
//! 核心不联网，这里只往本地账本里记数；上报由配置程序负责。计数项的名字是
//! 上报出去的属性名，改名等于换了一个指标。

use zonedeck_common::Config;
use zonedeck_domain::hide::ExternalShow;

use super::{AgentState, Trigger};

/// 用户是否同意匿名统计；没问过与明确拒绝都算没同意。
pub(super) fn consented(config: &Config) -> bool {
    config.verhub.analytics == Some(true)
}

/// 触发来源对应的计数项。核心自己发起的收尾动作不算用户操作，不计。
fn trigger_key(trigger: Trigger) -> Option<&'static str> {
    match trigger {
        Trigger::Hotkey => Some("by_hotkey"),
        Trigger::MouseButton => Some("by_mouse"),
        Trigger::Corner => Some("by_corner"),
        Trigger::Idle => Some("by_idle"),
        Trigger::TrayClick => Some("by_tray_click"),
        Trigger::TrayMenu => Some("by_tray_menu"),
        Trigger::FloatWindow => Some("by_float_window"),
        Trigger::Ipc => Some("by_config"),
        Trigger::Quit | Trigger::DeckSwitch => None,
    }
}

impl AgentState {
    /// 记一次用户动作：动作本身一笔，触发来源一笔。
    pub(super) fn count_action(&self, action: &str, trigger: Trigger) {
        let Some(by) = trigger_key(trigger) else {
            return;
        };
        self.usage.add(action, 1);
        self.usage.add(by, 1);
    }

    /// 记一次「藏起的窗口自己又冒出来」：压回去了与没压住各记各的。
    /// `ours` 为窗口是否真由我们藏起；本来就不可见的窗口被程序自己打开很正常，不算。
    pub(super) fn count_reappeared(&self, ours: bool, outcome: ExternalShow) {
        match outcome {
            ExternalShow::Rehidden if ours => self.usage.add("windows_rehidden", 1),
            ExternalShow::Released if ours => self.usage.add("windows_reappeared", 1),
            _ => {}
        }
    }

    /// 记一次「触发了隐藏却什么都没藏」。空闲到点时没有窗口开着很平常，不算。
    /// 其中一个窗口都没绑定的另记一笔，与「绑了但没开着」分开。
    pub(super) fn count_empty_hide(&self, trigger: Trigger) {
        if trigger != Trigger::Idle && trigger_key(trigger).is_some() {
            self.usage.add("hide_empty", 1);
            if self.config.main_hide_unbound() {
                self.usage.add("hide_empty_unbound", 1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn housekeeping_triggers_are_not_user_actions() {
        assert_eq!(trigger_key(Trigger::Quit), None);
        assert_eq!(trigger_key(Trigger::DeckSwitch), None);
        assert_eq!(trigger_key(Trigger::Hotkey), Some("by_hotkey"));
    }

    #[test]
    fn only_an_explicit_yes_counts_as_consent() {
        let mut config = Config::default();
        assert!(!consented(&config));
        config.verhub.analytics = Some(false);
        assert!(!consented(&config));
        config.verhub.analytics = Some(true);
        assert!(consented(&config));
    }
}
