//! 落盘：配置与恢复快照。
//!
//! 恢复快照是崩溃后捞回窗口的唯一凭据，写失败只提醒一次，免得变成骚扰。

use zonedeck_common::log_warn;
use zonedeck_domain::recovery;
use zonedeck_platform::i18n::Msg;

use super::AgentState;

use zonedeck_common::log_error;

impl AgentState {
    /// 把指定快照落盘；失败不阻断本次隐藏，每次运行提醒用户一次。
    pub(super) fn persist_snapshot(&mut self, snapshot: &recovery::Snapshot) {
        if let Err(e) = recovery::save(
            &self.recovery_path,
            snapshot,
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

    /// 按控制器当前状态落盘。
    pub(super) fn persist_recovery(&mut self) {
        let snapshot = self.controller.snapshot();
        self.persist_snapshot(&snapshot);
    }

    /// 把当前配置写回文件；失败只记日志，不打断切换。
    pub(super) fn persist_config(&self) {
        if let Err(e) = self.config.save(&self.config_path) {
            log_warn!("工作区切换后写配置失败，重启核心会回到旧的启用工作区: {e}");
        }
    }
}
