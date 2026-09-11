//! 工作区的切换、寄存与取回。
//!
//! 「当前启用的那个」的隐藏记录在控制器手上，其余各自寄存在 [`AgentState::deck_stash`]
//! 里休眠。切换即一次交接：先把当前这份收好，再把目标那份取回来。
//! 顶层配置恒为启用工作区的权威副本，与 `Config::normalize` 的约定一致。

use windows::Win32::Foundation::HWND;
use zonedeck_common::{Deck, log_warn};
use zonedeck_domain::hide::ShowOutcome;
use zonedeck_platform::i18n::{self, Msg};
use zonedeck_platform::logging;

use super::{AgentState, MENU_DECK_BASE, Trigger, menu};

impl AgentState {
    /// 切换到指定工作区：藏起当前工作区 → 换配置 → 恢复目标工作区上次藏起的窗口。
    ///
    /// 当前工作区的隐藏记录整体挪进抽屉（窗口保持隐藏，一个都不弹出来），
    /// 目标工作区的记录从抽屉里取出后逐条恢复。切换后配置立即落盘，
    /// 配置界面据此显示新的启用工作区。
    pub(super) fn switch_deck(&mut self, hwnd: HWND, id: &str, trigger: Trigger) -> bool {
        if id == self.config.active_deck {
            logging::debug(&format!("{trigger}：目标工作区已是当前工作区，不动作"));
            return false;
        }
        if !self.config.decks.iter().any(|d| d.id == id) {
            log_warn!("{trigger}：找不到工作区 {id}，忽略这次切换");
            return false;
        }

        let from = self.stash_current_deck();
        self.load_deck_into_config(id);
        let restored = self.restore_deck(id);

        let name = self.deck_display_name(id);
        match &restored {
            Some(outcome) => logging::info(&format!(
                "{trigger}：{from} → {id}（{name}），恢复 {} 个窗口",
                outcome.shown
            )),
            None => logging::info(&format!(
                "{trigger}：{from} → {id}（{name}），该工作区没有待恢复的窗口"
            )),
        }

        self.persist_config();
        self.persist_recovery();
        // 目标工作区的热键与鼠标设置各不相同，得整套重装：
        // 先摘掉旧组合，sync_monitoring 才会按新配置重新注册。
        self.hotkeys
            .sync(false, hwnd, &self.config, self.input_hooks.as_ref());
        self.sync_monitoring(hwnd);
        if self.config.notifications.on_show {
            self.notify_with(
                Msg::DeckSwitchedTitle,
                Msg::DeckSwitchedBody,
                &[("name", &name)],
            );
        }
        true
    }

    /// 收起当前工作区：还露在外面就先藏起来，再把隐藏记录整体挪进它的抽屉。
    /// 返回被收起的工作区 id。窗口一个都不会被弹出来。
    pub(super) fn stash_current_deck(&mut self) -> String {
        if !self.controller.is_hidden() {
            self.apply_hide(Trigger::DeckSwitch);
        }
        let from = std::mem::take(&mut self.config.active_deck);
        let dormant = self.controller.detach();
        if !dormant.is_empty() {
            self.deck_stash.insert(from.clone(), dormant);
        }
        from
    }

    /// 从抽屉里取出某个工作区上次藏起来的东西并全部恢复；没有记录时返回 `None`。
    pub(super) fn restore_deck(&mut self, id: &str) -> Option<ShowOutcome> {
        let state = self.deck_stash.remove(id)?;
        Some(self.controller.attach(state))
    }

    /// 放掉已被删除的工作区扣着的窗口。
    ///
    /// 工作区在配置界面里被删掉时，它藏起来的窗口还记在抽屉里。不管的话这些窗口
    /// 会一直藏着且再也没人认领——只能靠窗口恢复工具捞回来。删掉一个工作区
    /// 理应把它扣着的东西一并放掉，所以这里逐个恢复。
    pub(super) fn release_orphan_decks(&mut self) {
        let orphans: Vec<String> = self
            .deck_stash
            .keys()
            .filter(|id| !self.config.decks.iter().any(|d| &&d.id == id))
            .cloned()
            .collect();
        if orphans.is_empty() {
            return;
        }
        // 当前工作区的记录正在控制器手上，先挪开，免得被 attach 顶掉。
        let current = self.controller.detach();
        for id in orphans {
            let Some(state) = self.deck_stash.remove(&id) else {
                continue;
            };
            let outcome = self.controller.attach(state);
            logging::info(&format!(
                "工作区 {id} 已被删除，放回它扣着的 {} 个窗口",
                outcome.shown
            ));
        }
        self.controller.reattach(current);
    }

    /// 把某个工作区的规则与作用域设置装载到生效配置上。
    /// 顶层恒为启用工作区的权威副本，与 `Config::normalize` 的约定一致。
    pub(super) fn load_deck_into_config(&mut self, id: &str) {
        let Some(deck) = self.config.decks.iter().find(|d| d.id == id) else {
            return;
        };
        let window_rules = deck.window_rules.clone();
        let process_rules = deck.process_rules.clone();
        // 生效配置 = 全局配置叠上这个工作区自己的覆盖项。
        let scope = deck.overrides.resolve(&self.config.global_scope);
        self.config.window_rules = window_rules;
        self.config.process_rules = process_rules;
        scope.apply(&mut self.config.hotkey, &mut self.config.setting);
        self.config.active_deck = id.to_string();
    }

    /// 工作区的显示名；没起名的用它的编号，通知里总得有个说法。
    pub(super) fn deck_display_name(&self, id: &str) -> String {
        let Some((i, deck)) = self
            .config
            .decks
            .iter()
            .enumerate()
            .find(|(_, d)| d.id == id)
        else {
            return id.to_string();
        };
        if deck.name.is_empty() {
            i18n::tf(Msg::DeckUnnamed, &[("index", &(i + 1).to_string())])
        } else {
            deck.name.clone()
        }
    }

    /// 把顶层规则与作用域回灌当前工作区条目，保持「顶层即启用工作区」的约定。
    pub(super) fn sync_active_deck(&mut self) {
        let window_rules = self.config.window_rules.clone();
        let process_rules = self.config.process_rules.clone();
        let active_id = self.config.active_deck.clone();
        if let Some(deck) = self.config.decks.iter_mut().find(|d| d.id == active_id) {
            deck.window_rules = window_rules;
            deck.process_rules = process_rules;
        }
        // 设置类改动记成覆盖项；顶层本身是算出来的，不能当权威。
        self.config.capture_active_overrides();
    }

    /// 循环切到下一个工作区；只有一个工作区时不动作。
    /// 托盘菜单要显示的工作区清单，顺序与 `config.decks` 一致。
    pub(super) fn deck_menu_entries(&self) -> Vec<menu::DeckEntry> {
        self.config
            .decks
            .iter()
            .map(|d| menu::DeckEntry {
                name: self.deck_display_name(&d.id),
                active: d.id == self.config.active_deck,
            })
            .collect()
    }

    pub(super) fn cycle_deck(&mut self, hwnd: HWND, trigger: Trigger) {
        let decks = &self.config.decks;
        if decks.len() < 2 {
            logging::debug(&format!("{trigger}：只有一个工作区，无处可切"));
            return;
        }
        let current = decks
            .iter()
            .position(|d| d.id == self.config.active_deck)
            .unwrap_or(0);
        let next = decks[(current + 1) % decks.len()].id.clone();
        self.switch_deck(hwnd, &next, trigger);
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
}
