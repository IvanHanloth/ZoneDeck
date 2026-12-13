//! 窗口组：各自独立地显示或隐藏一组窗口。
//!
//! 与工作区不同，窗口组没有「当前」之分，可以同时藏好几个，也不随工作区切换。
//! 隐藏着的窗口组把记录寄存在 [`AgentState::set_stash`] 里，键为窗口组 id；
//! 在里面就是隐藏着，不在就是显示着。
//!
//! 显示规则：窗口显示 =（属于当前工作区，或不属于任何工作区）且 不在任何隐藏着的窗口组里。
//! 所以任何一份记录要恢复之前，先把也属于某个隐藏着的窗口组的窗口转交给它继续藏着，
//! 见 [`AgentState::withhold_for_hidden_sets`]。
//!
//! 窗口这样转手之后仍记着是从哪个工作区来的（[`AgentState::note_taken`]）：那个工作区设了
//! 访问密码时，放出它照样要那份密码，否则新建一个没密码的窗口组就能把窗口借道放出来。

use std::collections::HashMap;

use zonedeck_common::{Config, Deck, LEGACY_SET_ID, Setting, WindowInfo};
use zonedeck_domain::hide::{
    DormantState, ShowOutcome, TargetMode, dormant_pids, resolve_targets_with,
};
use zonedeck_domain::ports::Restore;
use zonedeck_platform::i18n::{self, Lang, Msg};
use zonedeck_platform::logging;

use super::guard::{Gate, GuardedAction};
use super::{AgentState, Trigger, menu};

impl AgentState {
    /// 此刻隐藏着的窗口组 id，按配置里的次序。
    pub(super) fn hidden_set_ids(&self) -> Vec<String> {
        self.config
            .sets
            .iter()
            .filter(|s| self.set_stash.contains_key(&s.id))
            .map(|s| s.id.clone())
            .collect()
    }

    /// 显示或隐藏一个窗口组；要显示的设了访问密码时先验证。找不到这个窗口组时什么都不做。
    pub(super) fn toggle_set(&mut self, id: &str, trigger: Trigger) -> Gate {
        if self.set_stash.contains_key(id) {
            return self.request(vec![GuardedAction::ShowSet { id: id.to_string() }], trigger);
        }
        self.main_followers.retain(|f| f != id);
        let Some(index) = self.config.sets.iter().position(|s| s.id == id) else {
            logging::debug(&format!("{trigger}：找不到窗口组 {id}，忽略"));
            return Gate::Done;
        };
        self.cancel_auth("隐藏窗口组");
        self.count_action("set_toggle", trigger);
        self.hide_set(index, trigger);
        Gate::Done
    }

    /// 手动显示一个隐藏着的窗口组。
    pub(super) fn show_set_now(&mut self, id: &str, trigger: Trigger) {
        // 手动切换过的窗口组不再随主显示放出，也不再算进主隐藏状态。
        self.main_followers.retain(|f| f != id);
        self.count_action("set_toggle", trigger);
        self.show_set(id, trigger);
    }

    /// 主隐藏时一并藏起此刻显示着的「跟随主隐藏」窗口组，并记下来等主显示时放出。
    /// 已经隐藏着的跟随主隐藏窗口组按规则再收一遍：回到桌面上的、新开的命中窗口
    /// 补藏进它原有的记录里——v3.2.0 每次隐藏都重新按规则收，升级的用户不该察觉差别。
    /// 返回是否藏起了至少一个窗口。
    pub(super) fn hide_main_followers(&mut self, trigger: Trigger) -> bool {
        // 被外部叫出来、已不再隐藏着的不必记着。
        let stash = &self.set_stash;
        self.main_followers.retain(|id| stash.contains_key(id));
        let followers: Vec<(usize, String)> = self
            .config
            .sets
            .iter()
            .enumerate()
            .filter(|(_, s)| s.follow_main_hide)
            .map(|(i, s)| (i, s.id.clone()))
            .collect();
        let mut any = false;
        for (index, id) in followers {
            if self.set_stash.contains_key(&id) {
                any |= self.rehide_set(index, trigger);
            } else {
                // 先记上再藏：藏的途中就会落盘，异常退出后主显示才放得出它。
                if !self.main_followers.contains(&id) {
                    self.main_followers.push(id.clone());
                }
                if self.hide_set(index, trigger) {
                    any = true;
                } else {
                    self.main_followers.retain(|f| *f != id);
                }
            }
        }
        any
    }

    /// 主显示时放出被主隐藏一并藏起来、此刻仍隐藏着的窗口组。
    pub(super) fn show_main_followers(&mut self, trigger: Trigger) {
        for id in std::mem::take(&mut self.main_followers) {
            if self.set_stash.contains_key(&id) {
                self.show_set(&id, trigger);
            }
        }
    }

    /// 藏起第 `index` 个窗口组：规则此刻命中的可见窗口藏起来，已经被隐藏热键或
    /// 工作区抽屉藏着的也接管过来，记录一并寄存进它的抽屉。
    /// 当前工作区自己的记录原样留在控制器上。
    ///
    /// 什么都没真藏起来时（命中的窗口都本来就不可见，或被白名单声明忽略隐藏）不算隐藏：
    /// 不进抽屉、不改主隐藏状态，口径同 [`DormantState::is_hiding`]。
    pub(super) fn hide_set(&mut self, index: usize, trigger: Trigger) -> bool {
        let set = self.config.sets[index].clone();
        let name = set_label(&set, index, i18n::lang());
        let windows = self.controller.enumerate();
        let (mut state, fresh) = self.hide_set_windows(index, &windows, &[]);
        let claimed = self.claim_for_set(&set, &windows, &mut state);

        if !state.is_hiding() {
            // 只剩 Skip 记录：本程序没改过它们的可见性，照常收尾放掉即可。
            if !state.is_empty() {
                self.attach_beside_current(state);
                self.persist_recovery();
            }
            logging::info(&format!(
                "{trigger}：窗口组 {}（{name}）此刻没有可隐藏的窗口",
                set.id
            ));
            return false;
        }
        self.set_stash.insert(set.id.clone(), state);
        self.persist_recovery();
        logging::info(&format!(
            "{trigger}：隐藏窗口组 {}（{name}），新藏 {fresh} 个窗口，接管 {claimed} 个已藏着的",
            set.id
        ));
        self.sync_tray();
        true
    }

    /// 已隐藏着的第 `index` 个窗口组按规则再收一遍：此刻命中、还露在桌面上的窗口藏起来，
    /// 隐藏热键与各工作区抽屉里也属于它的接管过来，统统并进它原有的记录。
    /// 返回是否新藏起或接管了窗口。
    fn rehide_set(&mut self, index: usize, trigger: Trigger) -> bool {
        let set = self.config.sets[index].clone();
        let windows = self.controller.enumerate();
        // 已在任何一份记录里的（压成最小化继续跟踪的等）不再重复记一遍。
        let tracked: Vec<i64> = windows
            .iter()
            .map(|w| w.hwnd)
            .filter(|h| self.tracked_anywhere(*h))
            .collect();
        let (mut state, fresh) = self.hide_set_windows(index, &windows, &tracked);
        let claimed = self.claim_for_set(&set, &windows, &mut state);
        if state.is_empty() {
            return false;
        }
        let hiding = state.is_hiding();
        match self.set_stash.get_mut(&set.id) {
            Some(stash) => stash.absorb(state),
            None => {
                // 调用方确认过它隐藏着；万一不在了，记录也不能丢，原样放回去。
                self.attach_beside_current(state);
                return false;
            }
        }
        self.persist_recovery();
        if hiding {
            let name = set_label(&set, index, i18n::lang());
            logging::info(&format!(
                "{trigger}：窗口组 {}（{name}）已隐藏着，补藏 {fresh} 个窗口，接管 {claimed} 个已藏着的",
                set.id
            ));
        }
        self.sync_tray();
        fresh > 0 || claimed > 0
    }

    /// 按第 `index` 个窗口组的规则藏起此刻命中的可见窗口（`exclude` 里的不藏），
    /// 用它自己的设置施加副作用，返回新藏起来的那份记录与真被藏起的窗口数。
    /// 当前工作区自己的记录原样留在控制器上。
    fn hide_set_windows(
        &mut self,
        index: usize,
        windows: &[WindowInfo],
        exclude: &[i64],
    ) -> (DormantState, usize) {
        let set = self.config.sets[index].clone();
        let mut probe = Config {
            window_rules: set.window_rules.clone(),
            process_rules: set.process_rules.clone(),
            ..self.config.clone()
        };
        let (mut targets, _) = resolve_targets_with(&mut probe, windows, 0, TargetMode::RulesOnly);
        // 规则里记下的新句柄留在内存里，下次不必再按标题找。
        self.config.sets[index].window_rules = probe.window_rules;
        targets.retain(|t| !exclude.contains(&t.hwnd));

        let current = self.controller.detach();
        let fresh = if targets.is_empty() {
            0
        } else {
            let setting = self.set_setting(&set);
            // 补藏时，它原有记录里已冻结 / 静音 / 降效率模式的进程不再重复施加。
            let held: Vec<u32> = self
                .set_stash
                .get(&set.id)
                .map(|s| {
                    let snap = s.snapshot();
                    snap.frozen
                        .iter()
                        .map(|r| r.pid)
                        .chain(snap.muted.iter().map(|r| r.pid))
                        .chain(snap.efficiency.iter().map(|r| r.pid))
                        .collect()
                })
                .unwrap_or_default();
            let mut dormant = dormant_pids(&targets, windows);
            dormant.retain(|pid| !held.contains(pid));
            let (mut freeze, mut efficiency) = self.power_targets_with(&setting, &dormant);
            freeze.retain(|pid| !held.contains(pid));
            efficiency.retain(|pid| !held.contains(pid));
            let whitelist = self.config.whitelist().to_vec();
            let plan = self.controller.plan_hide(
                &setting,
                &targets,
                &freeze,
                &efficiency,
                &dormant,
                &whitelist,
            );
            // 意图先行：连同当前工作区与各抽屉一起落盘，再真正动手。
            let planned = self.controller.planned_snapshot(&plan);
            self.persist_planned_set(current.snapshot().clone(), &set.id, planned);
            let fresh = plan
                .fresh
                .iter()
                .filter(|t| t.restore != Restore::Skip)
                .count();
            self.controller.commit_hide(plan);
            fresh
        };
        let state = self.controller.detach();
        self.controller.reattach(current);
        (state, fresh)
    }

    /// 把隐藏热键与各工作区抽屉里、也属于这个窗口组的窗口接管进 `state`。
    /// 不接管的话，那些记录恢复时窗口会冒出来，而用户明明藏起了这个窗口组。
    /// 返回接管的窗口数。
    fn claim_for_set(
        &mut self,
        set: &Deck,
        windows: &[WindowInfo],
        state: &mut DormantState,
    ) -> usize {
        let mut hidden = self.controller.hidden_hwnds();
        for stash in self.deck_stash.values() {
            hidden.extend(stash.hidden_hwnds());
        }
        let matched = self.matched_hwnds(set, windows, &hidden);
        if matched.is_empty() {
            return 0;
        }
        let mut claimed = 0;
        let mut current = self.controller.detach();
        let mut taken: Vec<(String, Vec<i64>)> = Vec::new();
        for (deck, stash) in
            std::iter::once((&self.config.active_deck, &mut current)).chain(&mut self.deck_stash)
        {
            let mine: Vec<i64> = matched
                .iter()
                .copied()
                .filter(|h| stash.tracks_window(*h))
                .collect();
            if !mine.is_empty() {
                claimed += mine.len();
                let part = stash.split_off(&mine);
                taken.push((deck.clone(), part.hiding_hwnds()));
                state.absorb(part);
            }
        }
        for (deck, hwnds) in taken {
            self.note_taken(&hwnds, &deck);
        }
        self.controller.reattach(current);
        self.deck_stash.retain(|_, s| !s.is_empty());
        claimed
    }

    /// 放出一个隐藏着的窗口组。也属于别的隐藏着的窗口组的窗口留给那一组继续藏着；
    /// 只属于别的（非当前）工作区的窗口交回那个工作区的抽屉，切过去时再出来。
    fn show_set(&mut self, id: &str, trigger: Trigger) {
        let Some(mut state) = self.set_stash.remove(id) else {
            return;
        };
        self.withhold_for_hidden_sets(&mut state, None);
        self.withhold_for_inactive_decks(&mut state);
        let outcome = self.attach_beside_current(state);
        logging::info(&format!(
            "{trigger}：显示窗口组 {id}，恢复 {} 个窗口",
            outcome.shown
        ));
        self.persist_recovery();
        self.sync_tray();
    }

    /// 把 `state` 里只属于非当前工作区的窗口交回那个工作区的抽屉，
    /// 归属怎么算见 [`Self::inactive_deck_claims`]。
    pub(super) fn withhold_for_inactive_decks(&mut self, state: &mut DormantState) {
        if state.is_empty() || self.config.decks.len() < 2 {
            return;
        }
        let windows = self.controller.enumerate();
        for (deck, mut theirs) in self.inactive_deck_claims(&windows, &state.hidden_hwnds()) {
            // 排在前面的工作区已经领走的不再领。
            theirs.retain(|h| state.tracks_window(*h));
            if theirs.is_empty() {
                continue;
            }
            logging::debug(&format!(
                "工作区 {deck} 不是当前工作区，它绑着的 {} 个窗口回它的抽屉",
                theirs.len()
            ));
            let part = state.split_off(&theirs);
            self.deck_stash.entry(deck).or_default().absorb(part);
        }
    }

    /// `hidden` 里各窗口归哪个非当前工作区，按优先次序列出；一个窗口可能出现不止一次。
    ///
    /// 绑着它的、临时收下它的工作区都算。同时绑在当前工作区上的、常驻的不归任何一个，
    /// 该留在桌面上；从设了访问密码的工作区转来的例外，始终归那个工作区。
    /// 常驻也不豁免设了密码的工作区：把窗口加进常驻列表不用密码。
    fn inactive_deck_claims(
        &self,
        windows: &[WindowInfo],
        hidden: &[i64],
    ) -> Vec<(String, Vec<i64>)> {
        let (here, inactive): (Vec<&Deck>, Vec<&Deck>) = self
            .config
            .decks
            .iter()
            .partition(|d| d.id == self.config.active_deck);
        let mut claims: Vec<(String, Vec<i64>)> = inactive
            .iter()
            .filter(|d| d.guard.is_some())
            .map(|d| (d.id.clone(), self.taken_among(hidden, &d.id)))
            .collect();
        let bound_here: Vec<i64> = here
            .into_iter()
            .flat_map(|d| self.matched_hwnds(d, windows, hidden))
            .collect();
        let pinned = self.pinned_hwnds(windows, hidden);
        for deck in inactive {
            let mut theirs = self.matched_hwnds(deck, windows, hidden);
            theirs.extend(self.adoption.members_of(&deck.id));
            theirs.retain(|h| {
                hidden.contains(h)
                    && !bound_here.contains(h)
                    && (deck.guard.is_some() || !pinned.contains(h))
            });
            theirs.sort_unstable();
            theirs.dedup();
            claims.push((deck.id.clone(), theirs));
        }
        claims.retain(|(_, theirs)| !theirs.is_empty());
        claims
    }

    /// 记下这些窗口从工作区 `deck` 的隐藏记录转到了窗口组名下。
    /// 不论它设没设密码都记：密码可能是之后才设的。返回是否记下了新的。
    fn note_taken(&mut self, hwnds: &[i64], deck: &str) -> bool {
        let mut noted = false;
        for hwnd in hwnds {
            let from = self.taken_from.entry(*hwnd).or_default();
            if !from.iter().any(|d| d == deck) {
                from.push(deck.to_string());
                noted = true;
            }
        }
        noted
    }

    /// 工作区 `deck` 已经放出来了，从它那里转来的窗口不再算它的。
    pub(super) fn forget_taken(&mut self, deck: &str) {
        for from in self.taken_from.values_mut() {
            from.retain(|d| d != deck);
        }
    }

    /// 已不在窗口组名下的窗口，来源一并忘掉。
    pub(super) fn prune_taken(&mut self) {
        let sets = &self.set_stash;
        self.taken_from
            .retain(|h, from| !from.is_empty() && sets.values().any(|s| s.tracks_window(*h)));
    }

    /// `hwnds` 里从工作区 `deck` 转来的那些。
    fn taken_among(&self, hwnds: &[i64], deck: &str) -> Vec<i64> {
        hwnds
            .iter()
            .copied()
            .filter(|h| {
                self.taken_from
                    .get(h)
                    .is_some_and(|from| from.iter().any(|d| d == deck))
            })
            .collect()
    }

    /// 离开当前工作区：它的窗口若正由隐藏着的窗口组藏着，就没有跟着进它的抽屉，
    /// 在这里记作从它那里转来的。目标工作区 `to` 也绑着的除外，它们本就留在桌面上。
    pub(super) fn note_left_behind(&mut self, to: &Deck, windows: &[WindowInfo]) {
        let hidden: Vec<i64> = self
            .set_stash
            .values()
            .flat_map(DormantState::hiding_hwnds)
            .collect();
        if hidden.is_empty() {
            return;
        }
        let from = self.config.active_deck.clone();
        let mut theirs = self.adoption.members_of(&from);
        if let Some(deck) = self.config.decks.iter().find(|d| d.id == from) {
            theirs.extend(self.matched_hwnds(deck, windows, &hidden));
        }
        let shared = self.matched_hwnds(to, windows, &hidden);
        theirs.retain(|h| hidden.contains(h) && !shared.contains(h));
        self.note_taken(&theirs, &from);
    }

    /// 主隐藏藏起了当前工作区：先前已由窗口组藏着的、当前工作区也绑着的窗口不会进它的记录，
    /// 在这里记作从它那里转来的，否则放出那个窗口组就绕过了它的密码。
    pub(super) fn note_held_by_sets(&mut self, windows: &[WindowInfo]) {
        if !self.controller.is_hidden() {
            return;
        }
        let hidden: Vec<i64> = self
            .set_stash
            .values()
            .flat_map(DormantState::hiding_hwnds)
            .collect();
        if hidden.is_empty() {
            return;
        }
        let active = self.config.active_deck.clone();
        let Some(deck) = self.config.decks.iter().find(|d| d.id == active) else {
            return;
        };
        let mut theirs = self.matched_hwnds(deck, windows, &hidden);
        theirs.retain(|h| hidden.contains(h));
        if self.note_taken(&theirs, &active) {
            self.persist_recovery();
        }
    }

    /// 窗口组藏着的窗口里，除了窗口组自己，放出来还牵涉到哪些组：窗口 → 那些组。
    ///
    /// 转来的算它原先的工作区；`by_rule` 时再按此刻的规则算上它该回的非当前工作区，
    /// 以及也绑着它、设了访问密码且隐藏着的窗口组。显示窗口组时后两种窗口会被留下、
    /// 不露面，用不着算；恢复工具与退出则不管归属，一概放出。
    pub(super) fn set_windows_claims(&self, by_rule: bool) -> HashMap<i64, Vec<String>> {
        let mut claims = self.taken_from.clone();
        let hidden: Vec<i64> = self
            .set_stash
            .values()
            .flat_map(DormantState::hiding_hwnds)
            .collect();
        if !by_rule || hidden.is_empty() {
            return claims;
        }
        let windows = self.controller.enumerate();
        let mut bound = self.inactive_deck_claims(&windows, &hidden);
        bound.extend(
            self.config
                .sets
                .iter()
                .filter(|s| s.guard.is_some() && self.set_stash.contains_key(&s.id))
                .map(|s| (s.id.clone(), self.matched_hwnds(s, &windows, &hidden))),
        );
        for (group, hwnds) in bound {
            for hwnd in hwnds {
                claims.entry(hwnd).or_default().push(group.clone());
            }
        }
        claims
    }

    /// 把 `state` 里从当前工作区转来的窗口还给它继续藏着。
    /// 只在它设了访问密码、而这次放出又没问过密码时用。
    fn withhold_for_guarded_current(&mut self, state: &mut DormantState) {
        let active = self.config.active_deck.clone();
        if !self.is_guarded(&active) {
            return;
        }
        let theirs = self.taken_among(&state.hidden_hwnds(), &active);
        if theirs.is_empty() {
            return;
        }
        let mut current = self.controller.detach();
        current.absorb(state.split_off(&theirs));
        self.controller.reattach(current);
    }

    /// 恢复一份记录而不碰控制器上当前工作区的那份。
    pub(super) fn attach_beside_current(&mut self, state: DormantState) -> ShowOutcome {
        let current = self.controller.detach();
        let outcome = self.controller.attach(state);
        self.controller.reattach(current);
        outcome
    }

    /// 把 `state` 里也属于某个隐藏着的窗口组的窗口摘出来，并进那个窗口组的抽屉。
    /// 任何一份记录（窗口组、工作区、隐藏热键）恢复之前都先过这一道。
    /// `from` 为 `state` 所属的工作区，转手后要记着来源时才给；它已经解锁、正要放出来时不必。
    pub(super) fn withhold_for_hidden_sets(
        &mut self,
        state: &mut DormantState,
        from: Option<&str>,
    ) {
        if self.set_stash.is_empty() || state.is_empty() {
            return;
        }
        let hidden = state.hidden_hwnds();
        let windows = self.controller.enumerate();
        let sets: Vec<Deck> = self
            .config
            .sets
            .iter()
            .filter(|s| self.set_stash.contains_key(&s.id))
            .cloned()
            .collect();
        for set in sets {
            let claimed: Vec<i64> = self
                .matched_hwnds(&set, &windows, &hidden)
                .into_iter()
                .filter(|h| state.tracks_window(*h))
                .collect();
            if claimed.is_empty() {
                continue;
            }
            let part = state.split_off(&claimed);
            if let Some(deck) = from {
                self.note_taken(&part.hiding_hwnds(), deck);
            }
            logging::debug(&format!(
                "窗口组 {} 仍隐藏着，它也绑着的 {} 个窗口继续藏着",
                set.id,
                claimed.len()
            ));
            if let Some(stash) = self.set_stash.get_mut(&set.id) {
                stash.absorb(part);
            }
        }
    }

    /// 控制器当前那份记录（隐藏热键藏起来的）恢复之前过一遍 [`Self::withhold_for_hidden_sets`]。
    pub(super) fn withhold_current_for_hidden_sets(&mut self, from: Option<&str>) {
        if self.set_stash.is_empty() {
            return;
        }
        let mut current = self.controller.detach();
        self.withhold_for_hidden_sets(&mut current, from);
        self.controller.reattach(current);
    }

    /// 某一组的规则此刻命中的窗口。`hidden` 里的窗口被本程序藏着，按可见算——
    /// 它们藏起来之前是可见的，否则只看可见窗口的规则认不出它们。
    pub(super) fn matched_hwnds(
        &self,
        group: &Deck,
        windows: &[WindowInfo],
        hidden: &[i64],
    ) -> Vec<i64> {
        let windows: Vec<WindowInfo> = windows
            .iter()
            .map(|w| {
                let mut w = w.clone();
                w.visible |= hidden.contains(&w.hwnd);
                w
            })
            .collect();
        let mut probe = Config {
            window_rules: group.window_rules.clone(),
            process_rules: group.process_rules.clone(),
            ..self.config.clone()
        };
        let (targets, _) = resolve_targets_with(&mut probe, &windows, 0, TargetMode::RulesOnly);
        targets.iter().map(|t| t.hwnd).collect()
    }

    /// 窗口组自己的生效设置：全局叠上它的覆盖项。窗口组从不捎带前台窗口，也不藏托盘图标
    /// 与配置窗口——这两项随主隐藏，取启用工作区的生效值（见 `sync_tray`）。
    fn set_setting(&self, set: &Deck) -> Setting {
        let mut setting = self.config.setting.clone();
        set.overrides
            .resolve(&self.config.global_scope)
            .apply(&mut setting);
        setting.hide_current = false;
        setting.hide_icon_after_hide = false;
        setting.hide_config_after_hide = false;
        setting.normalize();
        setting
    }

    /// 收拾抽屉：清空了的工作区抽屉撤掉；窗口组的记录里已不再真藏着任何东西的
    /// （窗口全被关掉或叫出来了，只剩 Skip 记录）放回去——它就算显示着了，
    /// 主隐藏状态、托盘与状态回报随之对齐。返回是否撤掉了什么。
    pub(super) fn prune_stashes(&mut self) -> bool {
        let before = self.deck_stash.len();
        self.deck_stash.retain(|_, s| !s.is_empty());
        let mut pruned = self.deck_stash.len() != before;
        let idle: Vec<String> = self
            .set_stash
            .iter()
            .filter(|(_, s)| !s.is_hiding())
            .map(|(id, _)| id.clone())
            .collect();
        for id in idle {
            if let Some(state) = self.set_stash.remove(&id) {
                if !state.is_empty() {
                    self.attach_beside_current(state);
                }
                logging::debug(&format!("窗口组 {id} 已没有藏着的窗口，算作显示着"));
                pruned = true;
            }
        }
        let stash = &self.set_stash;
        self.main_followers.retain(|id| stash.contains_key(id));
        pruned
    }

    /// 窗口恢复工具点名的窗口若寄存在工作区或窗口组的抽屉里，借控制器按
    /// [`zonedeck_domain::hide::HideController::release_windows`] 的规矩放出来：
    /// 整进程释放，连同解冻、取消静音、清除效率模式。返回释放的窗口数。
    pub(super) fn release_from_stashes(&mut self, hwnds: &[i64]) -> usize {
        let holds = |s: &DormantState| hwnds.iter().any(|h| s.tracks_window(*h));
        let decks: Vec<String> = self
            .deck_stash
            .iter()
            .filter(|(_, s)| holds(s))
            .map(|(id, _)| id.clone())
            .collect();
        let sets: Vec<String> = self
            .set_stash
            .iter()
            .filter(|(_, s)| holds(s))
            .map(|(id, _)| id.clone())
            .collect();
        if decks.is_empty() && sets.is_empty() {
            return 0;
        }
        let current = self.controller.detach();
        let mut released = 0;
        for (stash, ids) in [(&mut self.deck_stash, decks), (&mut self.set_stash, sets)] {
            for id in ids {
                let Some(state) = stash.remove(&id) else {
                    continue;
                };
                let mine: Vec<i64> = hwnds
                    .iter()
                    .copied()
                    .filter(|h| state.tracks_window(*h))
                    .collect();
                self.controller.reattach(state);
                released += self.controller.release_windows(&mine);
                stash.insert(id, self.controller.detach());
            }
        }
        self.controller.reattach(current);
        for hwnd in hwnds {
            self.switch_hidden.remove(hwnd);
        }
        self.prune_stashes();
        released
    }

    /// 放回所有隐藏着的窗口组，退出时用。
    pub(super) fn release_all_sets(&mut self) -> Vec<ShowOutcome> {
        let states: Vec<DormantState> = self.set_stash.drain().map(|(_, s)| s).collect();
        states
            .into_iter()
            .map(|state| self.attach_beside_current(state))
            .collect()
    }

    /// 放回已被删除的窗口组扣着的窗口。也归别处管的照 [`Self::show_set`] 的规矩留给别处；
    /// 删除不问密码，从设了密码的当前工作区转来的也还给它继续藏着。
    pub(super) fn release_orphan_sets(&mut self) {
        let orphans: Vec<String> = self
            .set_stash
            .keys()
            .filter(|id| !self.config.sets.iter().any(|s| &&s.id == id))
            .cloned()
            .collect();
        for id in orphans {
            if let Some(mut state) = self.set_stash.remove(&id) {
                self.withhold_for_hidden_sets(&mut state, None);
                // 先还给设了密码的当前工作区，免得被别的也绑着它、没设密码的工作区领走。
                self.withhold_for_guarded_current(&mut state);
                self.withhold_for_inactive_decks(&mut state);
                let outcome = self.attach_beside_current(state);
                logging::info(&format!(
                    "窗口组 {id} 已被删除，放回它扣着的 {} 个窗口",
                    outcome.shown
                ));
            }
        }
    }
}

/// 窗口组的显示名，与配置界面一致：未命名的为「窗口组 {n}」，`index` 为它在列表里的下标。
/// 从 v3.2.0 迁移来的那一组未命名时叫「原隐藏列表」，升级的用户一眼认得出它是什么。
pub(super) fn set_label(set: &Deck, index: usize, lang: Lang) -> String {
    if !set.name.is_empty() {
        return set.name.clone();
    }
    if set.id == LEGACY_SET_ID {
        return Msg::SetLegacy.text(lang).to_string();
    }
    i18n::tf_in(
        lang,
        Msg::SetUnnamed,
        &[("index", &(index + 1).to_string())],
    )
}

/// 托盘菜单要列出的窗口组：显示名与此刻是不是显示着。
pub(super) fn set_entries(state: &AgentState, lang: Lang) -> Vec<menu::SetEntry> {
    state
        .config
        .sets
        .iter()
        .enumerate()
        .map(|(i, set)| menu::SetEntry {
            label: i18n::tf_in(
                lang,
                Msg::MenuSetItem,
                &[("name", &set_label(set, i, lang))],
            ),
            visible: !state.set_stash.contains_key(&set.id),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unnamed_set_is_numbered_in_every_language() {
        let set = Deck::default();
        assert_eq!(set_label(&set, 2, Lang::ZhCn), "窗口组 3");
        assert_eq!(set_label(&set, 0, Lang::En), "Window group 1");
        assert_eq!(set_label(&set, 1, Lang::ZhTw), "視窗組 2");
        let named = Deck {
            name: "聊天".to_string(),
            ..Deck::default()
        };
        assert_eq!(set_label(&named, 0, Lang::En), "聊天");
    }

    #[test]
    fn the_set_migrated_from_v320_is_named_after_the_old_hide_list() {
        let legacy = Deck {
            id: LEGACY_SET_ID.to_string(),
            ..Deck::default()
        };
        assert_eq!(set_label(&legacy, 0, Lang::ZhCn), "原隐藏列表");
        assert_eq!(set_label(&legacy, 0, Lang::ZhTw), "原隱藏清單");
        assert_eq!(set_label(&legacy, 0, Lang::En), "Previous hide list");
        let renamed = Deck {
            name: "旧绑定".to_string(),
            ..legacy
        };
        assert_eq!(
            set_label(&renamed, 0, Lang::En),
            "旧绑定",
            "用户改过名就用它的名字"
        );
    }
}
