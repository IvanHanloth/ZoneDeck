//! 一键收录：把此刻开着的窗口收进当前工作区，或据此新建一个工作区。

use windows::Win32::Foundation::HWND;
use zonedeck_common::{Deck, WindowRule};
use zonedeck_platform::i18n::Msg;
use zonedeck_platform::logging;

use super::decks::unique_deck_id;
use super::{AgentState, Trigger};

use zonedeck_common::DeckOverrides;
use zonedeck_common::matching::{capturable_windows, window_rule_covers};

impl AgentState {
    /// 把此刻开着的窗口一键收进当前工作区的绑定列表。
    ///
    /// 只收可见且有标题的窗口，跳过白名单与 ZoneDeck 自己；已绑过的不重复添加。
    /// 返回新增了几条。
    pub(super) fn capture_windows_into_active(&mut self, trigger: Trigger) -> usize {
        let windows = self.controller.enumerate();
        let picked = capturable_windows(&windows, self.config.whitelist());
        let before = self.config.window_rules.len();
        for w in &picked {
            if self
                .config
                .window_rules
                .iter()
                .any(|r| window_rule_covers(r, w))
            {
                continue;
            }
            self.config.window_rules.push(WindowRule::from_window(w));
        }
        let added = self.config.window_rules.len() - before;
        logging::info(&format!(
            "{trigger}：一键收录当前窗口，候选 {} 个，新增 {added} 条绑定",
            picked.len()
        ));
        added
    }

    /// 一键把当前窗口收进当前工作区，并落盘。
    pub(super) fn apply_capture_windows(&mut self, hwnd: HWND, trigger: Trigger) {
        let added = self.capture_windows_into_active(trigger);
        if added == 0 {
            self.notify(Msg::CaptureNoneTitle, Msg::CaptureNoneBody);
            return;
        }
        self.sync_active_deck();
        self.persist_config();
        self.refresh_runtime(hwnd);
        self.notify_with(
            Msg::CaptureDoneTitle,
            Msg::CaptureDoneBody,
            &[("count", &added.to_string())],
        );
    }

    /// 按当前窗口布局新建一个工作区，并切换过去。
    ///
    /// 新工作区从当前生效的设置起步，只换一套绑定；切过去时当前工作区照常收起。
    pub(super) fn apply_capture_as_deck(&mut self, hwnd: HWND, trigger: Trigger) {
        let windows = self.controller.enumerate();
        let picked = capturable_windows(&windows, self.config.whitelist());
        if picked.is_empty() {
            self.notify(Msg::CaptureNoneTitle, Msg::CaptureNoneBody);
            return;
        }

        let id = format!("deck-{}", self.config.decks.len() + 1);
        let id = unique_deck_id(&self.config.decks, id);
        let deck = Deck {
            id: id.clone(),
            name: String::new(),
            hotkey: String::new(),
            window_rules: picked.iter().map(WindowRule::from_window).collect(),
            process_rules: Vec::new(),
            // 一项都不覆盖：新工作区一律从全局配置起步。
            overrides: DeckOverrides::default(),
            order: self.config.decks.len() as i32,
        };
        let count = deck.window_rules.len();
        self.config.decks.push(deck);
        logging::info(&format!(
            "{trigger}：按当前布局新建工作区 {id}，收录 {count} 个窗口"
        ));
        self.switch_deck(hwnd, &id, trigger);
    }
}
