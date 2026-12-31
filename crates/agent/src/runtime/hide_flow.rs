//! 隐藏与恢复的编排：把配置、窗口现状与能效范围算成一份计划，交给控制器执行。
//!
//! 决策规则本身在 [`zonedeck_domain::hide`]，这里只负责把运行期的零件凑齐——
//! 作用域内的进程、能效目标、副作用通道，以及事后的落盘与通知。

use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_DESTROY, EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_SHOW,
};
use zonedeck_common::WindowInfo;
use zonedeck_domain::hide::{DormantState, HidePlan, Target};
use zonedeck_platform::i18n::Msg;
use zonedeck_platform::logging;

use super::decks::Spared;
use super::guard::{Gate, GuardedAction};
use super::{AgentState, Trigger, log_hide, log_show};

use zonedeck_common::{IgnoreMode, Setting};
use zonedeck_domain::hide::{
    ExternalShow, TargetMode, dormant_pids, expand_descendants, expand_same_image,
    filter_freeze_whitelist, foreground_target, resolve_targets_with,
};

impl AgentState {
    /// 意图先行：先落盘计划后的快照，再隐藏窗口。
    /// `dormant` 为 [`dormant_pids`] 的结果，静音直接用它，
    /// 冻结与效率模式各用它按自己的作用范围展开后的结果。
    pub(super) fn hide_with_plan(
        &mut self,
        targets: &[zonedeck_domain::hide::Target],
        freeze_set: &[u32],
        efficiency_set: &[u32],
        dormant: &[u32],
    ) -> HidePlan {
        let setting = self.config.setting.clone();
        let whitelist = self.config.whitelist().to_vec();
        let plan = self.hide_with_plan_using(
            &setting,
            targets,
            freeze_set,
            efficiency_set,
            dormant,
            &whitelist,
        );
        if self.config.notifications.on_hide && !plan.fresh.is_empty() {
            self.notify(Msg::HiddenTitle, Msg::HiddenBody);
        }
        plan
    }

    /// [`Self::hide_with_plan`] 的按指定设置版本，供恢复工具的手动隐藏使用。
    pub(super) fn hide_with_plan_using(
        &mut self,
        setting: &Setting,
        targets: &[zonedeck_domain::hide::Target],
        freeze_set: &[u32],
        efficiency_set: &[u32],
        mute_set: &[u32],
        whitelist: &[zonedeck_common::WhitelistRule],
    ) -> HidePlan {
        let plan = self.controller.plan_hide(
            setting,
            targets,
            freeze_set,
            efficiency_set,
            mute_set,
            whitelist,
        );
        let planned = self.controller.planned_snapshot(&plan);
        self.persist_snapshot(planned);
        self.controller.commit_hide(plan.clone());
        self.sync_tray();
        plan
    }

    /// 按作用范围展开候选 PID，再过白名单，得到要施加能效控制的集合。
    /// 顺序不可颠倒：ZoneDeck 自己往往是展开后才出现在集合里的。
    ///
    /// `scope` 由调用方给出，冻结与效率模式各有各的范围设置。白名单共用
    /// [`IgnoreMode::Freeze`]：两者都是「别动这个进程的性能」。
    /// `snapshot` 由调用方取一次传进来。
    pub(super) fn scoped_pids(
        &self,
        roots: Vec<u32>,
        scope: &str,
        snapshot: &zonedeck_platform::process::freeze::ProcessSnapshot,
    ) -> Vec<u32> {
        let names = &snapshot.names;
        let pids = match scope {
            zonedeck_common::POWER_SCOPE_TREE => expand_descendants(&roots, &snapshot.edges),
            zonedeck_common::POWER_SCOPE_IMAGE => expand_same_image(&roots, names),
            _ => roots,
        };

        let whitelist = self.config.whitelist();
        // 完整路径要逐 PID OpenProcess，没有按路径的条目就不查。
        let paths = if zonedeck_common::whitelist_needs_paths(whitelist, IgnoreMode::Freeze) {
            pids.iter()
                .map(|&pid| (pid, zonedeck_platform::window::process_path(pid)))
                .collect()
        } else {
            std::collections::HashMap::new()
        };

        let mut pids = filter_freeze_whitelist(pids, names, &paths, whitelist);
        // 无论映像名叫什么，都不能把自己冻死。
        let self_pid = std::process::id();
        pids.retain(|pid| *pid != self_pid);
        pids
    }

    /// 冻结与效率模式各自的目标集合；两者范围设置独立，共用一次进程快照。
    pub(super) fn power_targets(&self, dormant: &[u32]) -> (Vec<u32>, Vec<u32>) {
        self.power_targets_with(&self.config.setting, dormant)
    }

    /// 同 [`Self::power_targets`]，按指定设置算；窗口组用它自己的那一套。
    pub(super) fn power_targets_with(
        &self,
        setting: &Setting,
        dormant: &[u32],
    ) -> (Vec<u32>, Vec<u32>) {
        if !setting.freeze_after_hide && !setting.efficiency_after_hide {
            return (Vec::new(), Vec::new());
        }
        let snapshot = zonedeck_platform::process::freeze::process_snapshot();
        let freeze = if setting.freeze_after_hide {
            self.scoped_pids(dormant.to_vec(), &setting.power_scope, &snapshot)
        } else {
            Vec::new()
        };
        let efficiency = if setting.efficiency_after_hide {
            self.scoped_pids(dormant.to_vec(), &setting.efficiency_scope, &snapshot)
        } else {
            Vec::new()
        };
        (freeze, efficiency)
    }

    /// 主隐藏：按规则隐藏（枚举 → 解析规则 → 展开能效目标 → 执行并记日志），
    /// 再把此刻显示着的「跟随主隐藏」窗口组一并藏起来。
    pub(super) fn apply_hide(&mut self, trigger: Trigger) {
        self.cancel_auth("隐藏窗口");
        let already_hidden = self.main_hidden();
        let windows = self.controller.enumerate();
        let plan = self.apply_hide_sparing(trigger, &windows, &Spared::default(), &[]);
        let followed = self.hide_main_followers(trigger);
        self.note_held_by_sets(&windows);
        if followed || plan.has_effect() {
            self.count_action("hide", trigger);
            self.usage.add("windows_hidden", plan.hidden_count() as u64);
        } else if !already_hidden {
            self.count_empty_hide(trigger);
        }
        self.hint_nothing_bound(trigger);
        // 规则什么都没藏、只藏了窗口组时，通知由这里补上（从 v3.2.0 升级来的用户就是这样）。
        if followed && plan.fresh.is_empty() && self.config.notifications.on_hide {
            self.notify(Msg::HiddenTitle, Msg::HiddenBody);
        }
        self.sync_tray();
    }

    /// 一个窗口都没绑定时按下隐藏，除了配置窗口什么都不会变，用户会以为热键坏了：
    /// 弹一次通知说明原因。每次运行只提示一次；空闲与屏幕四角可能是无意触发，
    /// 配置界面有自己的反馈，都不提示。
    fn hint_nothing_bound(&mut self, trigger: Trigger) {
        let deliberate = matches!(
            trigger,
            Trigger::Hotkey
                | Trigger::MouseButton
                | Trigger::TrayClick
                | Trigger::TrayMenu
                | Trigger::FloatWindow
        );
        if self.nothing_bound_hinted || !deliberate || !self.config.main_hide_unbound() {
            return;
        }
        self.nothing_bound_hinted = true;
        self.notify(Msg::NothingBoundTitle, Msg::NothingBoundBody);
    }

    /// 主隐藏状态：隐藏热键藏着东西，或有跟随主隐藏的窗口组被它一并藏着。
    /// 切换键的去向、状态回报与托盘显示都以它为准。
    pub(super) fn main_hidden(&self) -> bool {
        self.controller.is_hidden()
            || self
                .main_followers
                .iter()
                .any(|id| self.set_stash.get(id).is_some_and(DormantState::is_hiding))
    }

    /// 同按规则隐藏，但 `spared` 里的窗口不藏、进程不冻结 / 静音 / 降效率模式；
    /// `extra` 是规则之外要一并藏起的目标（切换工作区时的临时成员）。
    /// 切换工作区时用它把目标工作区也绑着的东西留在桌面上。
    pub(super) fn apply_hide_sparing(
        &mut self,
        trigger: Trigger,
        windows: &[WindowInfo],
        spared: &Spared,
        extra: &[Target],
    ) -> HidePlan {
        let foreground = self.controller.foreground();
        let (mut targets, outcomes) =
            resolve_targets_with(&mut self.config, windows, foreground, target_mode(trigger));
        targets.extend(extra.iter().cloned());
        targets.retain(|t| !spared.hwnds.contains(&t.hwnd));
        let plan = self.hide_targets_sparing(&targets, windows, &spared.pids);
        log_hide(trigger, &self.config, &outcomes, &plan);
        plan
    }

    /// 只隐藏当前前台窗口，可连续触发逐个隐藏。
    pub(super) fn apply_hide_foreground(&mut self, trigger: Trigger) {
        self.cancel_auth("隐藏前台窗口");
        let windows = self.controller.enumerate();
        let foreground = self.controller.foreground();
        let Some(target) = foreground_target(&windows, foreground) else {
            logging::debug(&format!(
                "{trigger}触发隐藏前台窗口：当前没有可隐藏的前台窗口"
            ));
            return;
        };

        let plan = self.hide_targets(&[target], &windows);
        if !plan.fresh.is_empty() {
            self.count_action("hide_foreground", trigger);
        }
        if let Some(t) = plan.fresh.first() {
            logging::debug(&format!("{trigger}触发隐藏前台窗口: {}", t.describe()));
        }
    }

    /// 隐藏一组已选定的目标：展开冻结 / 效率模式的作用范围，再交给控制器执行。
    pub(super) fn hide_targets(&mut self, targets: &[Target], windows: &[WindowInfo]) -> HidePlan {
        self.hide_targets_sparing(targets, windows, &[])
    }

    /// 同 [`Self::hide_targets`]，`spared_pids` 不受静音、冻结与效率模式波及——
    /// 作用范围展开（进程树 / 同映像）之后再剔，免得被兄弟进程连带。
    pub(super) fn hide_targets_sparing(
        &mut self,
        targets: &[Target],
        windows: &[WindowInfo],
        spared_pids: &[u32],
    ) -> HidePlan {
        let mut dormant = dormant_pids(targets, windows);
        dormant.retain(|pid| !spared_pids.contains(pid));
        let (mut freeze_set, mut efficiency_set) = self.power_targets(&dormant);
        freeze_set.retain(|pid| !spared_pids.contains(pid));
        efficiency_set.retain(|pid| !spared_pids.contains(pid));
        self.hide_with_plan(targets, &freeze_set, &efficiency_set, &dormant)
    }

    /// 处理窗口事件：销毁的窗口移出隐藏记录；被外部重新显示的窗口先尝试
    /// 升级压制（自我显示型悬浮窗），压不住才移出记录；标题变化同步进
    /// 隐藏记录与规则（仅内存）。
    pub(super) fn on_win_event(&mut self, event: u32, hwnd: i64) {
        match event {
            EVENT_OBJECT_DESTROY => {
                let elsewhere = self.muted_in_drawers();
                if self.controller.on_window_destroyed(hwnd, &elsewhere) {
                    self.persist_recovery();
                    self.sync_tray();
                } else if self.forget_dormant_window(hwnd) {
                    // 窗口组最后一个窗口关掉了，它就算显示着了；不撤掉的话主隐藏状态
                    // 一直为真，托盘显示错、空闲自动隐藏不再触发、下次切换键成了空显示。
                    self.prune_stashes();
                    self.persist_recovery();
                    self.sync_tray();
                }
                self.forget_adoption(hwnd);
            }
            EVENT_OBJECT_SHOW => {
                self.usage.mark_running();
                let ours = self.controller.took_off_desktop(hwnd);
                let elsewhere = self.muted_in_drawers();
                let outcome = self.controller.on_external_show(hwnd, &elsewhere);
                self.count_reappeared(ours, outcome);
                match outcome {
                    ExternalShow::Released => {
                        logging::debug(&format!(
                            "窗口(hwnd={hwnd})被重新显示，移出隐藏记录，它的进程随之取消静音与冻结"
                        ));
                        self.persist_recovery();
                        self.sync_tray();
                    }
                    ExternalShow::Rehidden => {
                        logging::debug(&format!(
                            "窗口(hwnd={hwnd})被程序自我显示，已压成最小化继续隐藏"
                        ));
                        self.persist_recovery();
                    }
                    ExternalShow::KeptMinimized | ExternalShow::StillHidden => {}
                    // 不归当前工作区管的，可能寄存在被切走的工作区里。
                    ExternalShow::NotTracked => self.on_dormant_show(hwnd),
                }
                // 启动后第一次显示的新窗口，看要不要临时归入启用的工作区。
                self.on_window_shown(hwnd);
            }
            EVENT_OBJECT_NAMECHANGE => {
                self.on_window_renamed(hwnd);
                let tracked_rule = self
                    .config
                    .window_rules
                    .iter()
                    .any(|r| r.regex.is_none() && r.hwnd == hwnd);
                if !tracked_rule && !self.controller.tracks_window(hwnd) {
                    return;
                }
                let title = self.controller.window_title(hwnd);
                self.controller.update_title(hwnd, &title);
                zonedeck_domain::hide::sync_rule_titles(
                    &mut self.config.window_rules,
                    hwnd,
                    &title,
                );
            }
            _ => {}
        }
    }

    /// 主显示；会放出设了访问密码的窗口时先验证。
    pub(super) fn apply_show(&mut self, trigger: Trigger) -> Gate {
        self.request(vec![GuardedAction::ShowMain], trigger)
    }

    /// 先放出被主隐藏一并藏起来的窗口组，再恢复隐藏热键藏起来的窗口。
    pub(super) fn show_now(&mut self, trigger: Trigger) {
        // 没藏着东西时不问当前工作区的密码，它那份接管来源就不能算数了。
        if self.controller.is_hidden() {
            self.forget_taken(&self.config.active_deck.clone());
        }
        self.show_main_followers(trigger);
        // 也属于隐藏着的窗口组的窗口不跟着回来。
        self.withhold_current_for_hidden_sets(None);
        let outcome = self.controller.show();
        log_show(trigger, outcome);
        self.count_action("show", trigger);
        self.persist_recovery();
        self.sync_tray();
        if self.config.notifications.on_show {
            self.notify(Msg::ShownTitle, Msg::ShownBody);
        }
    }

    pub(super) fn apply_toggle(&mut self, trigger: Trigger) -> Gate {
        if self.main_hidden() {
            return self.apply_show(trigger);
        }
        self.apply_hide(trigger);
        Gate::Done
    }
}

/// 切换工作区时的收尾隐藏只收规则命中的窗口。新增触发源须在这里表态。
fn target_mode(trigger: Trigger) -> TargetMode {
    match trigger {
        Trigger::DeckSwitch => TargetMode::RulesOnly,
        Trigger::Hotkey
        | Trigger::MouseButton
        | Trigger::Corner
        | Trigger::Idle
        | Trigger::TrayClick
        | Trigger::TrayMenu
        | Trigger::FloatWindow
        | Trigger::Ipc
        | Trigger::Quit => TargetMode::Trigger,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_deck_switch_hide_is_limited_to_rules() {
        assert_eq!(target_mode(Trigger::DeckSwitch), TargetMode::RulesOnly);
        for trigger in [
            Trigger::Hotkey,
            Trigger::MouseButton,
            Trigger::Corner,
            Trigger::Idle,
            Trigger::TrayClick,
            Trigger::TrayMenu,
            Trigger::FloatWindow,
            Trigger::Ipc,
            Trigger::Quit,
        ] {
            assert_eq!(target_mode(trigger), TargetMode::Trigger, "{trigger}");
        }
    }
}
