//! 能效控制：冻结 / 解冻进程、效率模式统计。

use zonedeck_common::ipc::Command;

use crate::blocking;
use crate::core_proc::notify_core;
use crate::paths::{exe_dir, stats_path};
use zonedeck_common::ipc::Response;
use zonedeck_platform::i18n::{self, Msg};

/// 冻结指定进程（窗口恢复工具）。`scope` 为作用范围（`self` / `tree` / `image`），
/// `enhanced` 为真且 pssuspend64.exe 可用时走增强冻结。失败个数汇总到错误信息。
#[tauri::command]
pub async fn freeze_pids(pids: Vec<u32>, enhanced: bool, scope: String) -> Result<(), String> {
    run_freeze(pids, enhanced, scope, true).await
}

/// 解冻指定进程（窗口恢复工具）；参数含义同 [`freeze_pids`]。
#[tauri::command]
pub async fn resume_pids(pids: Vec<u32>, enhanced: bool, scope: String) -> Result<(), String> {
    run_freeze(pids, enhanced, scope, false).await
}

/// freeze_pids / resume_pids 的公共实现：`suspend=true` 冻结，否则解冻。
pub(crate) async fn run_freeze(
    pids: Vec<u32>,
    enhanced: bool,
    scope: String,
    suspend: bool,
) -> Result<(), String> {
    blocking(move || {
        use zonedeck_platform::process::freeze;
        let dir = exe_dir();
        let use_enhanced = enhanced && freeze::pssuspend_available(&dir);
        let names = freeze::process_names();
        // 与核心的 `scoped_pids` 同一套范围语义。
        let targets = match zonedeck_common::config::normalize_power_scope(&scope).as_str() {
            zonedeck_common::POWER_SCOPE_TREE => {
                zonedeck_domain::hide::expand_descendants(&pids, &freeze::process_tree())
            }
            zonedeck_common::POWER_SCOPE_IMAGE => {
                zonedeck_domain::hide::expand_same_image(&pids, &names)
            }
            _ => pids,
        };
        // 配置程序不再受内置保护，冻结前须把本进程连同 WebView2 子进程摘出去：
        // 挂起自己就再也醒不过来了。核心那边冻结配置程序不受此限。
        let own: Vec<u32> = if suspend {
            zonedeck_domain::hide::expand_descendants(
                &[std::process::id()],
                &freeze::process_tree(),
            )
        } else {
            Vec::new()
        };
        let targets: Vec<u32> = targets
            .into_iter()
            .filter(|pid| {
                !suspend
                    || (!own.contains(pid)
                        && !zonedeck_common::is_builtin_freeze_guarded(
                            names.get(pid).map(String::as_str).unwrap_or_default(),
                        ))
            })
            .collect();
        let mut failed = 0usize;
        for pid in &targets {
            if *pid == 0 {
                continue;
            }
            let result = match (suspend, use_enhanced) {
                (true, true) => freeze::suspend_enhanced(&dir, *pid),
                (true, false) => freeze::suspend_process(*pid),
                (false, true) => freeze::resume_enhanced(&dir, *pid),
                (false, false) => freeze::resume_process(*pid),
            };
            if result.is_err() {
                failed += 1;
            }
        }
        if failed == 0 {
            Ok(())
        } else {
            let msg = if suspend {
                Msg::ErrFreezePartial
            } else {
                Msg::ErrResumePartial
            };
            Err(i18n::tf(
                msg,
                &[
                    ("failed", &failed.to_string()),
                    ("total", &targets.len().to_string()),
                ],
            ))
        }
    })
    .await
}

/// 增强冻结是否可用：需要 exe 同目录存在 pssuspend64.exe。
#[tauri::command]
pub async fn pssuspend_available() -> bool {
    blocking(|| zonedeck_platform::process::freeze::pssuspend_available(&exe_dir())).await
}

/// 累计能效统计。核心独占写入，这里只读；核心没运行时读到的是上次的成绩。
#[tauri::command]
pub async fn power_stats() -> zonedeck_domain::stats::PowerStats {
    blocking(|| zonedeck_domain::stats::read_or_default(&stats_path())).await
}

/// 把能效统计清零。核心在运行时须由它自己清，否则它内存里的旧值会再覆盖回文件。
#[tauri::command]
pub async fn reset_power_stats() -> Result<(), String> {
    blocking(|| match notify_core(&Command::ResetPowerStats) {
        Ok(Response::Error { message }) => Err(message),
        Ok(_) => Ok(()),
        // 连不上核心即它没在运行，此时文件没人占着，直接删掉。
        Err(_) => {
            zonedeck_domain::stats::clear(&stats_path());
            Ok(())
        }
    })
    .await
}
