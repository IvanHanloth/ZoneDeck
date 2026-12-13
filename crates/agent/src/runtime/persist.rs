//! 落盘：配置与恢复快照。
//!
//! 恢复快照写失败每次运行只提醒一次。

use zonedeck_common::log_warn;
use zonedeck_domain::hide::DormantState;
use zonedeck_domain::recovery::{self, Snapshot};
use zonedeck_platform::i18n::Msg;

use super::AgentState;

use zonedeck_common::log_error;

impl AgentState {
    /// 把快照连同各工作区与各窗口组抽屉里寄存的记录一起落盘；失败不阻断本次隐藏，每次运行提醒用户一次。
    pub(super) fn persist_snapshot(&mut self, snapshot: &Snapshot) {
        let snapshot = with_stashed(
            snapshot,
            self.deck_stash
                .values()
                .chain(self.set_stash.values())
                .map(DormantState::snapshot),
        );
        if let Err(e) = recovery::save(
            &self.recovery_path,
            &snapshot,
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
        self.persist_snapshot(&snapshot);
        self.sync_app_icons();
    }

    /// 把当前配置写回文件并递增 `config_rev`；失败只记日志，`what` 写明是哪次改动。
    pub(super) fn persist_config(&mut self, what: &str) {
        match self.config.save(&self.config_path) {
            Ok(()) => self.config_rev += 1,
            Err(e) => log_warn!("{what}后写配置失败，核心重启后本次改动会丢失: {e}"),
        }
    }
}

/// 叠上各工作区抽屉里寄存的记录，崩溃后它们同样找得回来；任一份用过增强冻结就按增强解冻。
pub(super) fn with_stashed<'a>(
    snapshot: &Snapshot,
    stashed: impl IntoIterator<Item = &'a Snapshot>,
) -> Snapshot {
    let mut merged = snapshot.clone();
    for part in stashed {
        merged.hidden.extend(part.hidden.iter().cloned());
        merged.frozen.extend(&part.frozen);
        merged.muted.extend(part.muted.iter().cloned());
        merged.efficiency.extend(&part.efficiency);
        merged.enhanced |= part.enhanced;
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use zonedeck_domain::hide::Target;
    use zonedeck_domain::recovery::ProcRecord;

    #[test]
    fn the_recovery_snapshot_includes_every_stashed_deck() {
        let active = Snapshot {
            hidden: vec![Target::bare(1, 10)],
            ..Snapshot::default()
        };
        let parked = Snapshot {
            hidden: vec![Target::bare(2, 20)],
            frozen: vec![ProcRecord::bare(20)],
            enhanced: true,
            ..Snapshot::default()
        };

        let merged = with_stashed(&active, [&parked]);
        assert_eq!(
            merged.hidden.iter().map(|t| t.hwnd).collect::<Vec<_>>(),
            [1, 2]
        );
        assert_eq!(merged.frozen, [ProcRecord::bare(20)]);
        assert!(merged.enhanced, "抽屉里用过增强冻结，解冻也须走增强");
        assert_eq!(
            with_stashed(&active, std::iter::empty()),
            active,
            "没有抽屉时原样落盘"
        );
    }
}
