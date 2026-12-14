//! 落盘：配置与恢复快照。
//!
//! 恢复快照写失败每次运行只提醒一次；配置写失败提醒一次，写成功过才会再提醒。

use std::collections::HashMap;

use zonedeck_common::log_warn;
use zonedeck_domain::hide::{AdoptOutcome, DormantState};
use zonedeck_domain::recovery::{self, RecoveryFile, Snapshot};
use zonedeck_platform::i18n::{self, Msg};

use super::AgentState;

use zonedeck_common::log_error;

impl AgentState {
    /// 把启用工作区的快照 `current` 连同各工作区与各窗口组寄存的记录一起落盘，各记各的归属；
    /// 失败不阻断本次隐藏，每次运行提醒用户一次。
    pub(super) fn persist_snapshot(&mut self, current: Snapshot) {
        let file = self.recovery_file(current);
        self.save_recovery(&file);
    }

    /// 正要藏起窗口组 `set`：它将有的记录 `planned` 记在它名下，其余照旧。
    pub(super) fn persist_planned_set(&mut self, current: Snapshot, set: &str, planned: Snapshot) {
        let mut file = self.recovery_file(current);
        file.sets.entry(set.to_string()).or_default().merge(planned);
        self.save_recovery(&file);
    }

    fn recovery_file(&self, current: Snapshot) -> RecoveryFile {
        let records = |stash: &HashMap<String, DormantState>| {
            stash
                .iter()
                .map(|(id, state)| (id.clone(), state.snapshot().clone()))
                .collect()
        };
        RecoveryFile {
            active_deck: self.config.active_deck.clone(),
            current,
            decks: records(&self.deck_stash),
            sets: records(&self.set_stash),
            taken_from: self
                .taken_from
                .iter()
                .map(|(hwnd, from)| (*hwnd, from.clone()))
                .collect(),
            main_followers: self.main_followers.clone(),
            switch_hidden: self.switch_hidden.iter().copied().collect(),
            ..RecoveryFile::default()
        }
    }

    fn save_recovery(&mut self, file: &RecoveryFile) {
        if let Err(e) = recovery::save(
            &self.recovery_path,
            file,
            zonedeck_platform::clock::boot_time_ms(),
        ) {
            log_error!(
                "写入崩溃恢复文件失败，核心若异常退出将无法自动找回窗口: {} — {e}",
                self.recovery_path.display()
            );
            if !self.persist_warned {
                self.persist_warned = true;
                self.notify(
                    Msg::RecoveryPersistFailedTitle,
                    Msg::RecoveryPersistFailedBody,
                );
            }
        }
    }

    /// 按控制器当前状态落盘。隐藏记录的每次变动都经过这里，托盘图标随之对齐。
    pub(super) fn persist_recovery(&mut self) {
        self.prune_taken();
        let snapshot = self.controller.snapshot();
        self.persist_snapshot(snapshot);
        self.sync_app_icons();
    }

    /// 接管上次异常退出留下的记录：核对之后放回各自的工作区与窗口组，窗口一律继续藏着。
    ///
    /// 启用工作区以现在的配置为准，核心停着的时候它可能被改过，也可能正切换到一半。
    /// 已不在配置里的工作区与窗口组，记录归启用工作区；但窗口组手里有别的工作区的窗口，
    /// 先还给那些工作区，免得受保护的窗口借着删掉窗口组脱身。
    pub(super) fn adopt_recovery(&mut self, file: RecoveryFile) -> AdoptOutcome {
        let mut total = AdoptOutcome::default();
        let mut current = DormantState::default();
        for (id, snapshot) in std::iter::once((file.active_deck, file.current)).chain(file.decks) {
            let state = self.adopt_part(snapshot, &mut total);
            if state.is_empty() {
                continue;
            }
            let elsewhere =
                id != self.config.active_deck && self.config.decks.iter().any(|d| d.id == id);
            if elsewhere {
                self.deck_stash.entry(id).or_default().absorb(state);
            } else {
                current.absorb(state);
            }
        }
        self.taken_from = file.taken_from.into_iter().collect();
        for (id, snapshot) in file.sets {
            let mut state = self.adopt_part(snapshot, &mut total);
            if state.is_empty() {
                continue;
            }
            if self.config.sets.iter().any(|s| s.id == id) {
                self.set_stash.insert(id, state);
            } else {
                self.withhold_for_inactive_decks(&mut state);
                current.absorb(state);
            }
        }
        self.controller.reattach(current);
        self.main_followers = file.main_followers;
        self.switch_hidden = file.switch_hidden.into_iter().collect();
        self.switch_hidden
            .retain(|h| self.deck_stash.values().any(|s| s.tracks_window(*h)));
        // 窗口全没了、只剩 Skip 记录的窗口组算显示着；顺带清掉不再隐藏着的跟随者。
        self.prune_stashes();
        total
    }

    /// 借空着的控制器核对一份记录，把对得上的收成寄存记录，结果累加进 `total`。
    fn adopt_part(&mut self, snapshot: Snapshot, total: &mut AdoptOutcome) -> DormantState {
        let outcome = self.controller.adopt_from(snapshot);
        total.kept += outcome.kept;
        total.mismatched += outcome.mismatched;
        total.released += outcome.released;
        self.controller.detach()
    }

    /// 把当前配置写回文件并递增 `config_rev`；失败时记日志并提醒用户，`what` 写明是哪次改动。
    pub(super) fn persist_config(&mut self, what: &str) {
        match self.config.save(&self.config_path) {
            Ok(()) => {
                self.config_rev += 1;
                self.config_warned = false;
            }
            Err(e) => {
                log_warn!("{what}后写配置失败，核心重启后本次改动会丢失: {e}");
                self.warn_config_unwritable();
            }
        }
    }

    /// 通知用户配置写不进去，点击通知打开配置所在文件夹；连续失败只提醒一次。
    pub(super) fn warn_config_unwritable(&mut self) {
        if std::mem::replace(&mut self.config_warned, true) {
            return;
        }
        // 点击由系统打开文件夹，相对路径到那边就没了参照。
        let path =
            std::path::absolute(&self.config_path).unwrap_or_else(|_| self.config_path.clone());
        let body = i18n::tf(
            Msg::ConfigPersistFailedBody,
            &[("path", &path.display().to_string())],
        );
        self.toast.show_with_folder(
            i18n::t(Msg::ConfigPersistFailedTitle),
            &body,
            path.parent().unwrap_or(&path),
        );
    }
}
