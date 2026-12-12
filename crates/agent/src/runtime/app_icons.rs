//! 其他程序的托盘图标：算出此刻该藏哪些程序，交给平台层的专职线程去对齐。
//!
//! 启用工作区、各工作区抽屉与各窗口组可以同时藏着东西，且各有各的开关。
//! 这里每次都从全部隐藏记录重新算一份完整名单，不跟踪是谁藏的、该由谁放。

use std::collections::BTreeSet;
use std::time::Duration;

use zonedeck_common::matching::is_ignored;
use zonedeck_common::{IgnoreMode, WhitelistRule, WindowInfo};
use zonedeck_domain::hide::{DormantState, Target, dormant_pids};
use zonedeck_platform::ui::app_icons::{APP_ICONS_FILE_NAME, AppIconWorker};

use super::AgentState;

/// 退出时等待图标全部放出的上限。
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);

/// 专职线程与它手上的名单；用到时才起线程。
#[derive(Default)]
pub(super) struct AppIcons {
    worker: Option<AppIconWorker>,
    sent: BTreeSet<String>,
}

impl AppIcons {
    /// 任务栏重建后各程序会重挂图标，重新藏一遍。
    pub(super) fn on_taskbar_created(&self) {
        if let Some(worker) = &self.worker {
            worker.recheck();
        }
    }

    /// 放出全部图标并结束线程。
    pub(super) fn shutdown(&mut self) {
        if let Some(worker) = self.worker.take() {
            worker.shutdown(SHUTDOWN_TIMEOUT);
        }
    }
}

impl AgentState {
    /// 启动时调用一次：上次异常退出留有记录的，接管过来并按现状放出或继续藏着。
    pub(super) fn resume_app_icons(&mut self) {
        let path = self.recovery_path.with_file_name(APP_ICONS_FILE_NAME);
        if path.exists()
            && let Some(worker) = AppIconWorker::spawn(path)
        {
            self.app_icons.sent = self.wanted_app_icons();
            worker.want(self.app_icons.sent.clone());
            self.app_icons.worker = Some(worker);
        }
        self.sync_app_icons();
    }

    /// 让被藏起的托盘图标对齐当前的隐藏记录与配置；名单没变时什么都不做。
    pub(super) fn sync_app_icons(&mut self) {
        let wanted = self.wanted_app_icons();
        if wanted == self.app_icons.sent {
            return;
        }
        if self.app_icons.worker.is_none() {
            let path = self.recovery_path.with_file_name(APP_ICONS_FILE_NAME);
            self.app_icons.worker = AppIconWorker::spawn(path);
        }
        if let Some(worker) = &self.app_icons.worker {
            worker.want(wanted.clone());
            self.app_icons.sent = wanted;
        }
    }

    fn wanted_app_icons(&self) -> BTreeSet<String> {
        let current = self.controller.snapshot();
        let stashed = self.deck_stash.iter().chain(&self.set_stash);
        let groups: Vec<Group> = std::iter::once(Group {
            hides_icons: self.config.setting.hide_app_tray_icons && self.controller.is_hidden(),
            records: &current.hidden,
        })
        .chain(stashed.map(|(id, state)| Group {
            hides_icons: DormantState::is_hiding(state)
                && self.config.effective_scope(id).hide_app_tray_icons,
            records: &state.snapshot().hidden,
        }))
        .collect();
        // 多数用户没开这一项，别为它白枚举一遍窗口。
        if !groups.iter().any(|g| g.hides_icons) {
            return BTreeSet::new();
        }
        wanted_exes(
            &groups,
            &self.controller.enumerate(),
            self.config.whitelist(),
        )
    }
}

/// 一组隐藏记录。
struct Group<'a> {
    /// 这一组正隐藏着，且开了隐藏托盘图标。
    hides_icons: bool,
    records: &'a [Target],
}

/// 该藏图标的程序（小写映像名）。门槛与静音、冻结相同：程序还有窗口露在桌面上就不藏；
/// 白名单声明忽略隐藏的程序也不藏。
fn wanted_exes(
    groups: &[Group],
    windows: &[WindowInfo],
    whitelist: &[WhitelistRule],
) -> BTreeSet<String> {
    // 别的组藏着的窗口同样不在桌面上，判断「还露着」时须一并算上。
    let all: Vec<Target> = groups
        .iter()
        .flat_map(|g| g.records.iter().cloned())
        .collect();
    let dormant = dormant_pids(&all, windows);
    groups
        .iter()
        .filter(|g| g.hides_icons)
        .flat_map(|g| g.records)
        .filter(|t| dormant.contains(&t.pid))
        .filter(|t| {
            !is_ignored(
                whitelist,
                &t.process_path,
                t.process_name(),
                IgnoreMode::Hide,
            )
        })
        .map(|t| t.process_name().to_lowercase())
        .filter(|name| !name.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(hwnd: i64, pid: u32, exe: &str) -> Target {
        Target {
            process: exe.into(),
            ..Target::bare(hwnd, pid)
        }
    }

    fn window(hwnd: i64, pid: u32, exe: &str, visible: bool) -> WindowInfo {
        WindowInfo {
            visible,
            ..WindowInfo::new("", hwnd, exe, pid, "")
        }
    }

    fn wanted(groups: &[(bool, &[Target])], windows: &[WindowInfo]) -> Vec<String> {
        let groups: Vec<Group> = groups
            .iter()
            .map(|(hides_icons, records)| Group {
                hides_icons: *hides_icons,
                records,
            })
            .collect();
        wanted_exes(&groups, windows, &[]).into_iter().collect()
    }

    #[test]
    fn only_groups_that_opted_in_contribute() {
        let (a, b) = ([target(1, 10, "A.exe")], [target(2, 20, "B.exe")]);
        assert_eq!(wanted(&[(true, &a), (false, &b)], &[]), ["a.exe"]);
    }

    #[test]
    fn an_app_with_a_window_on_the_desktop_keeps_its_icon() {
        let records = [target(1, 10, "A.exe")];
        let shown = [window(1, 10, "A.exe", false), window(2, 10, "A.exe", true)];
        assert!(wanted(&[(true, &records)], &shown).is_empty());
    }

    #[test]
    fn a_window_hidden_by_another_group_does_not_count_as_shown() {
        let (a, other) = ([target(1, 10, "A.exe")], [target(2, 10, "A.exe")]);
        // 压成最小化继续跟踪的窗口仍算可见，但它在别组的记录里。
        let windows = [window(2, 10, "A.exe", true)];
        assert_eq!(wanted(&[(true, &a), (false, &other)], &windows), ["a.exe"]);
    }

    #[test]
    fn whitelisted_apps_keep_their_icon() {
        let records = [target(1, 10, "A.exe"), target(2, 20, "B.exe")];
        let groups = [Group {
            hides_icons: true,
            records: &records,
        }];
        let rule = WhitelistRule {
            ignore_hide: true,
            ..WhitelistRule::from_window(&window(1, 10, "A.exe", true))
        };
        let got: Vec<String> = wanted_exes(&groups, &[], &[rule]).into_iter().collect();
        assert_eq!(got, ["b.exe"]);
    }
}
