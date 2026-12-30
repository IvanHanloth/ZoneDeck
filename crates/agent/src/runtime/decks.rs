//! 工作区的切换、寄存与取回。
//!
//! 「当前启用的那个」的隐藏记录在控制器手上，其余各自寄存在 [`AgentState::deck_stash`]
//! 里休眠。切换即一次交接：先把当前这份收好，再把目标那份取回来。
//! 顶层配置是启用工作区的生效副本，见 `Config::normalize`。

use zonedeck_common::config::DEFAULT_DECK_ID;
use zonedeck_common::{Config, Deck, WindowInfo, log_warn};
use zonedeck_domain::hide::{
    DormantState, ExternalShow, HideController, HidePlan, ShowOutcome, Target, TargetMode,
    resolve_targets_with,
};
use zonedeck_domain::ports::Restore;
use zonedeck_platform::i18n::{self, Lang, Msg};
use zonedeck_platform::logging;
use zonedeck_platform::ui::osd::Osd;
use zonedeck_platform::{AsyncEffects, WindowsWindowManager};

use super::guard::{Gate, GuardedAction};
use super::{AgentState, MENU_DECK_BASE, Trigger, menu};

impl AgentState {
    /// 切换到指定工作区；目标设了访问密码时先验证。
    pub(super) fn switch_deck(&mut self, id: &str, trigger: Trigger) -> Gate {
        self.request(
            vec![GuardedAction::SwitchDeck { id: id.to_string() }],
            trigger,
        )
    }

    /// 收起当前工作区 → 换配置 → 恢复目标工作区上次收起的窗口，
    /// 随后落盘、重装热键并对齐托盘图标。
    pub(super) fn switch_deck_now(&mut self, id: &str, trigger: Trigger) {
        let hwnd = self.hwnd;
        if id == self.config.active_deck {
            logging::debug(&format!("{trigger}：目标工作区已是当前工作区，不动作"));
            return;
        }
        let Some(to) = self.config.decks.iter().find(|d| d.id == id).cloned() else {
            log_warn!("{trigger}：找不到工作区 {id}，忽略这次切换");
            return;
        };

        let from = self.stash_current_deck(&to);
        self.load_deck_into_config(id);
        let restored = self.restore_deck(id);

        let name = deck_name(&self.config.decks, id, i18n::lang());
        match &restored {
            Some(outcome) => logging::info(&format!(
                "{trigger}：{from} → {id}（{name}），恢复 {} 个窗口",
                outcome.shown
            )),
            None => logging::info(&format!(
                "{trigger}：{from} → {id}（{name}），该工作区没有待恢复的窗口"
            )),
        }

        self.count_action("deck_switch", trigger);
        self.persist_config("切换工作区");
        self.persist_recovery();
        // 先摘掉旧组合，sync_monitoring 再按新配置重新注册。
        self.hotkeys
            .sync(false, hwnd, &self.config, self.input_hooks.as_ref());
        self.sync_monitoring(hwnd);
        self.sync_tray();
        if self.config.notifications.deck_switch_osd {
            self.show_deck_osd(id, &name);
        }
        if self.config.notifications.deck_switch() {
            self.notify_with(
                Msg::DeckSwitchedTitle,
                Msg::DeckSwitchedBody,
                &[("name", &name)],
            );
        }
    }

    /// 在鼠标所在显示器中央闪一下工作区的序号与名称。窗口首次用到时才创建，
    /// 连续切换复用同一个窗口；创建失败只记一次日志，不影响切换本身。
    fn show_deck_osd(&mut self, id: &str, name: &str) {
        let Some((index, count)) = deck_position(&self.config.decks, id) else {
            return;
        };
        if self.osd.is_none() && !self.osd_failed {
            self.osd = Osd::create();
            if self.osd.is_none() {
                self.osd_failed = true;
                log_warn!("切换工作区的屏幕提示窗口创建失败，本次运行不再显示，切换本身不受影响");
            }
        }
        if let Some(osd) = &self.osd {
            let caption = i18n::tf(
                Msg::DeckOsdPosition,
                &[("index", &index.to_string()), ("count", &count.to_string())],
            );
            osd.show(&caption, name);
        }
    }

    /// 收起当前工作区：绑定的窗口还露在外面就先藏起来，临时归入它的窗口也一并藏起，
    /// 再把隐藏记录整体挪进它的抽屉。返回被收起的工作区 id。
    ///
    /// 目标工作区 `to` 也绑着的窗口与进程不收：还露着的留在桌面上，已经藏起来的
    /// （当前工作区先前被隐藏热键藏过）当场交给目标工作区放出来，不进旧工作区的抽屉，
    /// 免得切回旧工作区时再被「恢复」一次。常驻窗口在所有工作区都显示，同样对待。
    /// 当前工作区设了访问密码时已经藏起来的一律不交：离开它不问密码，交出去就等于绕过了。
    pub(super) fn stash_current_deck(&mut self, to: &Deck) -> String {
        let windows = self.controller.enumerate();
        let mut spared = self.spared_by(to, &windows);
        self.spare_pinned(&windows, &mut spared);
        let temporaries = self.temporary_targets(&self.config.active_deck, &windows, &spared);
        let plan = if self.controller.is_hidden() {
            self.hide_leftovers(&windows, &spared, temporaries)
        } else {
            Some(self.apply_hide_sparing(Trigger::DeckSwitch, &windows, &spared, &temporaries))
        };
        if let Some(plan) = plan {
            self.switch_hidden.extend(
                plan.fresh
                    .iter()
                    .filter(|t| t.restore != Restore::Skip)
                    .map(|t| t.hwnd),
            );
        }
        // 也属于隐藏着的窗口组的窗口不跟着交出去。
        let from = self.config.active_deck.clone();
        self.withhold_current_for_hidden_sets(Some(&from));
        self.note_left_behind(to, &windows);
        let handed = self.controller.hand_over(&spared.hwnds, &spared.pids);
        if handed > 0 {
            logging::info(&format!(
                "切换工作区：{handed} 个窗口也绑在目标工作区 {} 上，交给它放出来",
                to.id
            ));
        }
        self.config.active_deck.clear();
        let dormant = self.controller.detach();
        if !dormant.is_empty() {
            self.deck_stash.insert(from.clone(), dormant);
        }
        from
    }

    /// 切走时当前工作区已经藏着东西：隐藏热键藏起的未必是全部（「隐藏前台窗口」只藏一个，
    /// 之后也可能又开了窗口），规则命中、仍露着的连同临时成员补收起来。没有可收的返回 `None`。
    fn hide_leftovers(
        &mut self,
        windows: &[WindowInfo],
        spared: &Spared,
        temporaries: Vec<Target>,
    ) -> Option<HidePlan> {
        let (mut targets, _) =
            resolve_targets_with(&mut self.config, windows, 0, TargetMode::RulesOnly);
        // 本来就不可见的在上一轮隐藏时已经记过，不再添一遍 Skip 记录。
        targets.retain(|t| {
            windows.iter().any(|w| w.hwnd == t.hwnd && w.visible)
                && !spared.hwnds.contains(&t.hwnd)
                && !self.tracked_anywhere(t.hwnd)
        });
        targets.extend(temporaries);
        if targets.is_empty() {
            return None;
        }
        let plan = self.hide_targets_sparing(&targets, windows, &spared.pids);
        logging::debug(&format!(
            "切换工作区：当前工作区已藏着东西，补收 {} 个仍露着的窗口",
            plan.fresh.len()
        ));
        Some(plan)
    }

    /// 工作区 `to` 的规则此刻命中的窗口与它们的进程。
    ///
    /// 当前工作区藏起来的窗口按隐藏前算——它们藏起来之前是可见的，
    /// 否则只看可见窗口的规则（正则、进程规则）会认不出它们。
    fn spared_by(&self, to: &Deck, windows: &[WindowInfo]) -> Spared {
        let hidden = self.controller.hidden_hwnds();
        let windows: Vec<WindowInfo> = windows
            .iter()
            .map(|w| {
                let mut w = w.clone();
                w.visible |= hidden.contains(&w.hwnd);
                w
            })
            .collect();
        let mut probe = Config {
            window_rules: to.window_rules.clone(),
            process_rules: to.process_rules.clone(),
            ..self.config.clone()
        };
        let (mut targets, _) = resolve_targets_with(&mut probe, &windows, 0, TargetMode::RulesOnly);
        if self.is_guarded(&self.config.active_deck) {
            targets.retain(|t| !hidden.contains(&t.hwnd));
        }
        let hwnds: Vec<i64> = targets.iter().map(|t| t.hwnd).collect();
        let mut pids: Vec<u32> = targets.iter().map(|t| t.pid).filter(|p| *p != 0).collect();
        pids.sort_unstable();
        pids.dedup();
        Spared { hwnds, pids }
    }

    /// 把常驻窗口与它们的进程并进 `spared`：切换时不藏，已藏着的交给目标工作区放出来。
    /// 当前工作区设了访问密码时，已藏着的不因常驻就放出来。
    fn spare_pinned(&self, windows: &[WindowInfo], spared: &mut Spared) {
        let hidden = self.controller.hidden_hwnds();
        let pinned = self.pinned_hwnds(windows, &hidden);
        let locked = self.is_guarded(&self.config.active_deck);
        for hwnd in pinned {
            if spared.hwnds.contains(&hwnd) || (locked && hidden.contains(&hwnd)) {
                continue;
            }
            spared.hwnds.push(hwnd);
            if let Some(pid) = windows.iter().find(|w| w.hwnd == hwnd).map(|w| w.pid)
                && pid != 0
                && !spared.pids.contains(&pid)
            {
                spared.pids.push(pid);
            }
        }
    }

    /// 各抽屉里静音着、进程仍在运行的映像路径。已退出的不算：替它守着只会让同一程序
    /// 回到桌面的实例一直没有声音。
    pub(super) fn muted_in_drawers(&self) -> Vec<String> {
        self.deck_stash
            .values()
            .chain(self.set_stash.values())
            .flat_map(|s| self.controller.live_muted_paths(&s.snapshot().muted))
            .collect()
    }

    /// 把一份抽屉拿在手上交给 `f` 处理，再放回原处；`f` 另拿到其余各处（当前工作区与
    /// 别的抽屉）静音着的映像路径。
    fn with_drawer<R>(
        &mut self,
        in_sets: bool,
        id: &str,
        f: impl FnOnce(
            &mut HideController<WindowsWindowManager, AsyncEffects>,
            &mut DormantState,
            &[String],
        ) -> R,
    ) -> Option<R> {
        let mut state = if in_sets {
            self.set_stash.remove(id)
        } else {
            self.deck_stash.remove(id)
        }?;
        let mut elsewhere = self.muted_in_drawers();
        let current = self.controller.snapshot().muted;
        elsewhere.extend(self.controller.live_muted_paths(&current));
        let result = f(&mut self.controller, &mut state, &elsewhere);
        if in_sets {
            self.set_stash.insert(id.to_string(), state);
        } else {
            self.deck_stash.insert(id.to_string(), state);
        }
        Some(result)
    }

    /// 寄存着这个窗口的抽屉，窗口组在前：`(是不是窗口组, id)`。
    fn drawers_tracking(&self, hwnd: i64) -> Vec<(bool, String)> {
        [(true, &self.set_stash), (false, &self.deck_stash)]
            .into_iter()
            .flat_map(|(in_sets, stash)| stash.iter().map(move |(id, s)| (in_sets, id, s)))
            .filter(|(_, _, s)| s.tracks_window(hwnd))
            .map(|(in_sets, id, _)| (in_sets, id.clone()))
            .collect()
    }

    /// 寄存在别的工作区里的窗口被重新显示：按宽限期规则压回去或移出寄存记录，
    /// 让抽屉里的记录与屏幕上的实际状态保持一致。
    pub(super) fn on_dormant_show(&mut self, hwnd: i64) {
        let Some((in_sets, id)) = self.drawers_tracking(hwnd).into_iter().next() else {
            return;
        };
        let Some((ours, outcome)) = self.with_drawer(in_sets, &id, |c, state, elsewhere| {
            let ours = state.took_off_desktop(hwnd);
            (ours, c.on_dormant_show(state, hwnd, elsewhere))
        }) else {
            return;
        };
        self.count_reappeared(ours, outcome);
        match outcome {
            ExternalShow::Rehidden => {
                logging::debug(&format!(
                    "工作区 {id} 寄存的窗口(hwnd={hwnd})被程序自我显示，已压成最小化继续隐藏"
                ));
                self.persist_recovery();
            }
            ExternalShow::Released => {
                logging::debug(&format!(
                    "工作区 {id} 寄存的窗口(hwnd={hwnd})被外部恢复显示，移出它的寄存记录"
                ));
                // 窗口组的窗口全被叫出来了，它也就算显示着了。
                if self.prune_stashes() {
                    self.sync_tray();
                }
                self.persist_recovery();
            }
            ExternalShow::KeptMinimized | ExternalShow::StillHidden | ExternalShow::NotTracked => {}
        }
    }

    /// 窗口已销毁，从各工作区与窗口组的寄存记录里移除；返回是否有记录被移除。
    pub(super) fn forget_dormant_window(&mut self, hwnd: i64) -> bool {
        let mut forgot = false;
        for (in_sets, id) in self.drawers_tracking(hwnd) {
            forgot |= self
                .with_drawer(in_sets, &id, |c, state, elsewhere| {
                    c.on_dormant_destroyed(state, hwnd, elsewhere)
                })
                .unwrap_or(false);
        }
        forgot
    }

    /// 从抽屉里取出某个工作区上次藏起来的东西并全部恢复；没有记录时返回 `None`。
    pub(super) fn restore_deck(&mut self, id: &str) -> Option<ShowOutcome> {
        // 它成了当前工作区并放出来了，窗口组手里那些也就不必再替它守着。
        self.forget_taken(id);
        let mut state = self.deck_stash.remove(id)?;
        for hwnd in state.hidden_hwnds() {
            self.switch_hidden.remove(&hwnd);
        }
        // 也属于隐藏着的窗口组的窗口不跟着回来。
        self.withhold_for_hidden_sets(&mut state, None);
        Some(self.controller.attach(state))
    }

    /// 把某个工作区的抽屉原样搬到控制器手上，一个窗口都不放出来：它成了当前工作区，
    /// 但仍处于隐藏状态。控制器此时应当是空的。
    pub(super) fn take_drawer_hidden(&mut self, id: &str) {
        if let Some(state) = self.deck_stash.remove(id) {
            for hwnd in state.hidden_hwnds() {
                self.switch_hidden.remove(&hwnd);
            }
            self.controller.reattach(state);
        }
    }

    /// 恢复已删除工作区寄存着的窗口；临时归入它的窗口随之解除归属，成为不属于任何工作区的窗口。
    pub(super) fn release_orphan_decks(&mut self) {
        self.drop_orphan_temporaries();
        let orphans: Vec<String> = self
            .deck_stash
            .keys()
            .filter(|id| !self.config.decks.iter().any(|d| &&d.id == id))
            .cloned()
            .collect();
        for (id, outcome) in self.release_stashes(orphans) {
            logging::info(&format!(
                "工作区 {id} 已被删除，放回它扣着的 {} 个窗口",
                outcome.shown
            ));
        }
    }

    /// 把指定工作区抽屉里寄存的记录逐个装回并全部恢复，返回各自的恢复结果。
    pub(super) fn release_stashes(&mut self, ids: Vec<String>) -> Vec<(String, ShowOutcome)> {
        if ids.is_empty() {
            return Vec::new();
        }
        // 当前工作区的记录正在控制器手上，先挪开，免得被 attach 顶掉。
        let current = self.controller.detach();
        let outcomes = ids
            .into_iter()
            .filter_map(|id| {
                let state = self.deck_stash.remove(&id)?;
                for hwnd in state.hidden_hwnds() {
                    self.switch_hidden.remove(&hwnd);
                }
                Some((id, self.controller.attach(state)))
            })
            .collect();
        self.controller.reattach(current);
        outcomes
    }

    /// 把某个工作区的规则与工作区级设置装载到生效配置上，并与加载时一样归一。
    pub(super) fn load_deck_into_config(&mut self, id: &str) {
        let Some(deck) = self.config.decks.iter().find(|d| d.id == id) else {
            return;
        };
        let window_rules = deck.window_rules.clone();
        let process_rules = deck.process_rules.clone();
        let scope = deck.overrides.resolve(&self.config.global_scope);
        self.config.window_rules = window_rules;
        self.config.process_rules = process_rules;
        scope.apply(&mut self.config.setting);
        self.config.setting.normalize();
        self.config.active_deck = id.to_string();
    }

    /// 把顶层规则写回启用工作区，并把顶层工作区级设置里与生效值不同的项记为覆盖。
    pub(super) fn sync_active_deck(&mut self) {
        let window_rules = self.config.window_rules.clone();
        let process_rules = self.config.process_rules.clone();
        let active_id = self.config.active_deck.clone();
        if let Some(deck) = self.config.decks.iter_mut().find(|d| d.id == active_id) {
            deck.window_rules = window_rules;
            deck.process_rules = process_rules;
        }
        self.config.capture_active_overrides();
    }

    /// 循环切到下一个工作区；只有一个工作区时不动作。
    /// 正等着验证切去某个工作区时从它往后走，没有密码的人才越得过它。
    /// 没法向用户要密码的工作区不会有验证可等，当场越过，否则循环永远卡在它前面；
    /// 转了一圈都走不通才告诉用户。
    pub(super) fn cycle_deck(&mut self, trigger: Trigger) -> Gate {
        let active = self.config.active_deck.clone();
        let mut from = self.pending_switch().unwrap_or(&active).to_string();
        let mut refused: Option<String> = None;
        for _ in 0..self.config.decks.len() {
            let Some(next) = next_deck(&self.config.decks, &from, &active) else {
                break;
            };
            if next == active && refused.is_some() {
                break;
            }
            let action = GuardedAction::SwitchDeck { id: next.clone() };
            match self.try_request(vec![action], trigger) {
                Gate::Refused(message) => {
                    refused.get_or_insert(message);
                    from = next;
                }
                gate => return gate,
            }
        }
        match refused {
            Some(message) => self.announce(Gate::Refused(message)),
            None => {
                logging::debug(&format!("{trigger}：只有一个工作区，无处可切"));
                Gate::Done
            }
        }
    }
}

/// 循环次序里 `from` 的下一个工作区；`from` 已被删掉时从 `active` 算起。
/// 只有一个工作区时返回 `None`。
fn next_deck(decks: &[Deck], from: &str, active: &str) -> Option<String> {
    if decks.len() < 2 {
        return None;
    }
    let at = |id: &str| decks.iter().position(|d| d.id == id);
    let current = at(from).or_else(|| at(active)).unwrap_or(0);
    Some(decks[(current + 1) % decks.len()].id.clone())
}

/// 切换工作区时留在桌面上的东西：目标工作区也绑着的窗口与它们的进程。
#[derive(Debug, Default)]
pub(super) struct Spared {
    pub(super) hwnds: Vec<i64>,
    pub(super) pids: Vec<u32>,
}

/// 工作区的显示名，与配置界面一致：未命名的默认工作区为「默认工作区」，
/// 其余未命名的为「工作区 {n}」，`index` 为它在列表里的下标。
pub(super) fn deck_label(deck: &Deck, index: usize, lang: Lang) -> String {
    if !deck.name.is_empty() {
        return deck.name.clone();
    }
    if deck.id == DEFAULT_DECK_ID {
        return Msg::DeckDefault.text(lang).to_string();
    }
    i18n::tf_in(
        lang,
        Msg::DeckUnnamed,
        &[("index", &(index + 1).to_string())],
    )
}

/// 按 id 取工作区的显示名，见 [`deck_label`]；没有这个工作区时原样返回 id。
pub(super) fn deck_name(decks: &[Deck], id: &str, lang: Lang) -> String {
    decks
        .iter()
        .enumerate()
        .find(|(_, d)| d.id == id)
        .map_or_else(|| id.to_string(), |(i, deck)| deck_label(deck, i, lang))
}

/// 工作区在列表里的序号（从 1 起）与工作区总数，供屏幕提示显示「第几个 / 共几个」；
/// 没有这个工作区时返回 `None`。
pub(super) fn deck_position(decks: &[Deck], id: &str) -> Option<(usize, usize)> {
    let index = decks.iter().position(|d| d.id == id)?;
    Some((index + 1, decks.len()))
}

/// 托盘菜单要显示的工作区清单，顺序与 `config.decks` 一致。
pub(super) fn deck_entries(config: &Config, lang: Lang) -> Vec<menu::DeckEntry> {
    config
        .decks
        .iter()
        .enumerate()
        .map(|(i, deck)| menu::DeckEntry {
            name: deck_label(deck, i, lang),
            active: deck.id == config.active_deck,
        })
        .collect()
}

/// 新建工作区写入的名称，与配置界面同一规则：「工作区 {n}」，n 从现有工作区
/// 数量加 1 起，与任一工作区的显示名重复就继续递增。
pub(super) fn next_deck_name(decks: &[Deck], lang: Lang) -> String {
    let taken: Vec<String> = decks
        .iter()
        .enumerate()
        .map(|(i, deck)| deck_label(deck, i, lang))
        .collect();
    let mut n = decks.len() + 1;
    loop {
        let name = i18n::tf_in(lang, Msg::DeckUnnamed, &[("index", &n.to_string())]);
        if !taken.contains(&name) {
            return name;
        }
        n += 1;
    }
}

/// 托盘菜单项 ID 反查工作区下标。
///
/// 菜单项 ID 由 Windows 原样回传，越界的（菜单刚显示完工作区就被删了）
/// 必须挡掉，不能拿去索引。
pub(super) fn deck_index_from_menu_id(id: usize, deck_count: usize) -> Option<usize> {
    let index = id.checked_sub(MENU_DECK_BASE)?;
    (index < deck_count).then_some(index)
}

/// 挑一个没被占用的工作区 id；同名时追加序号。
pub(super) fn unique_deck_id(decks: &[Deck], mut candidate: String) -> String {
    let mut n = decks.len() + 1;
    while decks.iter().any(|d| d.id == candidate) {
        n += 1;
        candidate = format!("deck-{n}");
    }
    candidate
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::{MENU_QUIT, MENU_SETTINGS};

    #[test]
    fn tray_menu_ids_map_back_to_their_deck() {
        assert_eq!(deck_index_from_menu_id(MENU_DECK_BASE, 3), Some(0));
        assert_eq!(deck_index_from_menu_id(MENU_DECK_BASE + 2, 3), Some(2));
    }

    /// 菜单刚弹完工作区就被删了，回传的 ID 会越界，不能拿去索引。
    #[test]
    fn a_stale_tray_menu_id_is_rejected() {
        assert_eq!(deck_index_from_menu_id(MENU_DECK_BASE + 3, 3), None);
        assert_eq!(deck_index_from_menu_id(MENU_DECK_BASE, 0), None);
    }

    /// 固定菜单项的 ID 落在工作区区段之外，不能被误认成工作区。
    #[test]
    fn fixed_menu_items_are_not_mistaken_for_decks() {
        assert_eq!(deck_index_from_menu_id(MENU_SETTINGS, 8), None);
        assert_eq!(deck_index_from_menu_id(MENU_QUIT, 8), None);
    }

    #[test]
    fn a_new_deck_id_never_collides_with_an_existing_one() {
        let decks: Vec<Deck> = ["deck-2", "deck-3"]
            .iter()
            .map(|id| Deck {
                id: id.to_string(),
                ..Deck::default()
            })
            .collect();
        let id = unique_deck_id(&decks, "deck-2".to_string());
        assert!(!decks.iter().any(|d| d.id == id), "撞名时须换一个: {id}");
    }

    /// 在 default 上按循环键停在 deck-2 的密码前，再按就越过它；转完一圈回到当前工作区。
    #[test]
    fn cycling_goes_on_from_the_deck_waiting_for_its_password() {
        let decks = sample_decks();
        let next = |from: &str| next_deck(&decks, from, DEFAULT_DECK_ID).unwrap();
        assert_eq!(next(DEFAULT_DECK_ID), "deck-2");
        assert_eq!(next("deck-2"), "deck-3");
        assert_eq!(next("deck-3"), DEFAULT_DECK_ID);
        assert_eq!(next("gone"), "deck-2", "等着的那个已被删掉");
        assert_eq!(
            next_deck(&decks[..1], DEFAULT_DECK_ID, DEFAULT_DECK_ID),
            None
        );
    }

    /// 未命名的默认工作区、未命名的普通工作区、有名字的工作区各一个。
    fn sample_decks() -> Vec<Deck> {
        vec![
            Deck {
                id: DEFAULT_DECK_ID.to_string(),
                ..Deck::default()
            },
            Deck {
                id: "deck-2".to_string(),
                order: 1,
                ..Deck::default()
            },
            Deck {
                id: "deck-3".to_string(),
                name: "摸鱼".to_string(),
                order: 2,
                ..Deck::default()
            },
        ]
    }

    /// 切换通知与日志里的名字取自 `deck_name`，与配置界面的 `fallbackName` 一致。
    #[test]
    fn the_unnamed_default_deck_is_named_like_the_settings_app() {
        let decks = sample_decks();
        for (lang, default_name, second, notice) in [
            (
                Lang::ZhCn,
                "默认工作区",
                "工作区 2",
                "当前工作区：默认工作区",
            ),
            (
                Lang::En,
                "Default workspace",
                "Workspace 2",
                "Current workspace: Default workspace",
            ),
            (
                Lang::ZhTw,
                "預設工作區",
                "工作區 2",
                "目前工作區：預設工作區",
            ),
        ] {
            assert_eq!(deck_label(&decks[0], 0, lang), default_name, "{lang:?}");
            assert_eq!(deck_label(&decks[1], 1, lang), second, "{lang:?}");
            assert_eq!(deck_label(&decks[2], 2, lang), "摸鱼", "有名字的照用名字");

            let name = deck_name(&decks, DEFAULT_DECK_ID, lang);
            assert_eq!(name, default_name);
            assert_eq!(
                i18n::tf_in(lang, Msg::DeckSwitchedBody, &[("name", &name)]),
                notice,
                "切换通知用的就是这个名字"
            );
        }
    }

    /// 屏幕提示的「第几个 / 共几个」按列表顺序从 1 数起。
    #[test]
    fn the_osd_shows_the_deck_position_counting_from_one() {
        let decks = sample_decks();
        assert_eq!(deck_position(&decks, DEFAULT_DECK_ID), Some((1, 3)));
        assert_eq!(deck_position(&decks, "deck-3"), Some((3, 3)));
        assert_eq!(deck_position(&decks, "gone"), None);
        for (lang, expected) in [
            (Lang::ZhCn, "工作区 3 / 3"),
            (Lang::En, "Workspace 3 of 3"),
            (Lang::ZhTw, "工作區 3 / 3"),
        ] {
            assert_eq!(
                i18n::tf_in(
                    lang,
                    Msg::DeckOsdPosition,
                    &[("index", "3"), ("count", "3")]
                ),
                expected
            );
        }
    }

    /// 名字被改过的默认工作区不再套用专名。
    #[test]
    fn a_renamed_default_deck_keeps_its_own_name() {
        let mut decks = sample_decks();
        decks[0].name = "主力".to_string();
        assert_eq!(deck_label(&decks[0], 0, Lang::ZhCn), "主力");
    }

    #[test]
    fn the_tray_menu_lists_every_deck_by_its_display_name() {
        let config = Config {
            decks: sample_decks(),
            active_deck: "deck-3".to_string(),
            ..Config::default()
        };
        for (lang, expected) in [
            (Lang::ZhCn, ["默认工作区", "工作区 2", "摸鱼"]),
            (Lang::En, ["Default workspace", "Workspace 2", "摸鱼"]),
            (Lang::ZhTw, ["預設工作區", "工作區 2", "摸鱼"]),
        ] {
            let entries = deck_entries(&config, lang);
            let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
            assert_eq!(names, expected, "{lang:?}");
            assert_eq!(
                entries.iter().position(|e| e.active),
                Some(2),
                "只有启用的那条打勾"
            );
        }
    }

    /// 与配置界面的 `nextDeckName` 同一规则：编号从现有数量加 1 起。
    #[test]
    fn a_new_deck_is_named_after_the_first_free_number() {
        let decks = sample_decks();
        for (lang, expected) in [
            (Lang::ZhCn, "工作区 4"),
            (Lang::En, "Workspace 4"),
            (Lang::ZhTw, "工作區 4"),
        ] {
            assert_eq!(next_deck_name(&decks, lang), expected, "{lang:?}");
        }
    }

    /// 与任一工作区的显示名重复就继续递增。
    #[test]
    fn a_new_deck_name_skips_the_ones_already_in_use() {
        let mut decks = sample_decks();
        decks[2].name = "工作区 4".to_string();
        assert_eq!(next_deck_name(&decks, Lang::ZhCn), "工作区 5");

        decks[1].name = "工作区 5".to_string();
        assert_eq!(next_deck_name(&decks, Lang::ZhCn), "工作区 6");
        assert_eq!(
            next_deck_name(&decks, Lang::En),
            "Workspace 4",
            "换一种语言，占着的是中文名字，4 号仍空着"
        );
    }
}
