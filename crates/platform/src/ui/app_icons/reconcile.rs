//! 让实际藏着的图标对齐「此刻该藏哪些程序」，并把藏了什么落盘。
//!
//! 只认目标状态，不认触发来源：隐藏、恢复、切换工作区、窗口组、重载配置与接管上次
//! 异常退出，都归结为换一份程序名单再对齐一次。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use zonedeck_common::log_warn;
use zonedeck_domain::recovery::same_boot;

use super::{AppIcon, IconShell};
use crate::logging;

/// 落盘格式。句柄跨重启即失效，故带上开机时刻。
#[derive(Debug, Default, Serialize, Deserialize)]
struct Record {
    boot_time_ms: i64,
    icons: Vec<AppIcon>,
}

pub(super) struct Reconciler<S> {
    shell: S,
    path: PathBuf,
    boot_time_ms: i64,
    /// 由本程序藏起、尚未放出的图标。
    hidden: Vec<AppIcon>,
    /// 写盘失败是否已记过日志（每次运行只记一次）。
    save_warned: bool,
}

impl<S: IconShell> Reconciler<S> {
    /// 接上 `path` 里上一次异常退出留下的记录；来自上一次开机的作废。
    pub(super) fn new(shell: S, path: PathBuf, boot_time_ms: i64) -> Self {
        Self {
            hidden: load(&path, boot_time_ms),
            shell,
            path,
            boot_time_ms,
            save_warned: false,
        }
    }

    /// 对齐一次：放出不在 `wanted` 里的，藏起 `wanted` 里此刻露着的。
    /// 返回是否还有该放出却没放成的，调用方应稍后再来一次。
    pub(super) fn align(&mut self, wanted: &BTreeSet<String>) -> bool {
        let before = self.hidden.clone();
        let mut pending = false;
        let shell = &self.shell;
        self.hidden.retain(|icon| {
            // 属主已退出或句柄换了主人，图标早已不在，绝不去动别人的。
            if !shell.owner_alive(icon) {
                return false;
            }
            if wanted.contains(&icon.exe) {
                return true;
            }
            let shown = shell.set_hidden(&icon.id, false);
            pending |= !shown;
            !shown
        });

        // 只收露着的：程序自己藏起来的图标不归本程序管，恢复时不得把它放出来。
        let fresh = if wanted.is_empty() {
            Vec::new()
        } else {
            self.shell.visible_icons(wanted)
        };
        for icon in &fresh {
            if !self.hidden.iter().any(|h| h.id == icon.id) {
                self.hidden.push(icon.clone());
            }
        }
        // 先落盘再隐藏：中途崩溃时宁可多记，也不能漏记。
        if self.hidden != before {
            self.save();
        }

        let mut refused = Vec::new();
        for icon in &fresh {
            if self.shell.set_hidden(&icon.id, true) {
                logging::debug(&format!("已隐藏 {} 的托盘图标", icon.exe));
            } else {
                refused.push(icon.id.clone());
            }
        }
        if !refused.is_empty() {
            logging::debug(&format!(
                "{} 个托盘图标隐藏失败，任务栏未接受",
                refused.len()
            ));
            self.hidden.retain(|h| !refused.contains(&h.id));
            self.save();
        }
        pending
    }

    fn save(&mut self) {
        let result = if self.hidden.is_empty() {
            match std::fs::remove_file(&self.path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            }
        } else {
            write(
                &self.path,
                &Record {
                    boot_time_ms: self.boot_time_ms,
                    icons: self.hidden.clone(),
                },
            )
        };
        if let Err(e) = result
            && !std::mem::replace(&mut self.save_warned, true)
        {
            log_warn!(
                "写入托盘图标记录失败，核心若异常退出，已隐藏的图标要等对应程序重启才会出现: {} — {e}",
                self.path.display()
            );
        }
    }
}

/// 写入 tmp 后 rename 原子替换。
fn write(path: &Path, record: &Record) -> std::io::Result<()> {
    let json = serde_json::to_string_pretty(record).map_err(std::io::Error::other)?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, path)
}

fn load(path: &Path, boot_time_ms: i64) -> Vec<AppIcon> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let icons = match serde_json::from_str::<Record>(&text) {
        Ok(record) if same_boot(record.boot_time_ms, boot_time_ms) => record.icons,
        Ok(_) => Vec::new(),
        Err(e) => {
            log_warn!("托盘图标记录解析失败，上次遗留的图标不予恢复: {e}");
            Vec::new()
        }
    };
    if icons.is_empty() {
        let _ = std::fs::remove_file(path);
    }
    icons
}

#[cfg(test)]
mod tests {
    use super::super::IconId;
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;

    const BOOT: i64 = 1_700_000_000_000;

    /// 假任务栏：图标 → 是否隐藏。
    #[derive(Default)]
    struct FakeBar {
        icons: RefCell<HashMap<IconId, (AppIcon, bool)>>,
        /// 为真时拒绝一切修改。
        stuck: Cell<bool>,
    }

    impl FakeBar {
        fn add(&self, exe: &str, hwnd: i64, hidden: bool) -> IconId {
            let icon = AppIcon {
                id: IconId::Window { hwnd, uid: 1 },
                exe: exe.into(),
                pid: 100,
            };
            let id = icon.id.clone();
            self.icons.borrow_mut().insert(id.clone(), (icon, hidden));
            id
        }
        fn is_hidden(&self, id: &IconId) -> bool {
            self.icons.borrow()[id].1
        }
    }

    impl IconShell for &FakeBar {
        fn visible_icons(&self, exes: &BTreeSet<String>) -> Vec<AppIcon> {
            self.icons
                .borrow()
                .values()
                .filter(|(icon, hidden)| !hidden && exes.contains(&icon.exe))
                .map(|(icon, _)| icon.clone())
                .collect()
        }
        fn set_hidden(&self, id: &IconId, hidden: bool) -> bool {
            if self.stuck.get() {
                return false;
            }
            match self.icons.borrow_mut().get_mut(id) {
                Some(entry) => {
                    entry.1 = hidden;
                    true
                }
                None => false,
            }
        }
        fn owner_alive(&self, icon: &AppIcon) -> bool {
            self.icons.borrow().contains_key(&icon.id)
        }
    }

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    struct Fixture {
        bar: FakeBar,
        dir: tempfile::TempDir,
    }

    impl Fixture {
        fn new() -> Self {
            Self {
                bar: FakeBar::default(),
                dir: tempfile::tempdir().unwrap(),
            }
        }
        fn path(&self) -> PathBuf {
            self.dir.path().join(super::super::APP_ICONS_FILE_NAME)
        }
        fn start(&self, boot: i64) -> Reconciler<&FakeBar> {
            Reconciler::new(&self.bar, self.path(), boot)
        }
    }

    #[test]
    fn icons_follow_the_wanted_list() {
        let f = Fixture::new();
        let (a, b) = (f.bar.add("a.exe", 1, false), f.bar.add("b.exe", 2, false));
        let mut r = f.start(BOOT);

        assert!(!r.align(&set(&["a.exe"])));
        assert!(f.bar.is_hidden(&a) && !f.bar.is_hidden(&b));
        assert!(f.path().exists(), "藏着图标时须有记录");

        r.align(&set(&["b.exe"]));
        assert!(
            !f.bar.is_hidden(&a) && f.bar.is_hidden(&b),
            "换名单即换着藏"
        );

        r.align(&set(&[]));
        assert!(!f.bar.is_hidden(&b));
        assert!(!f.path().exists(), "全部放出后记录应删除");
    }

    #[test]
    fn an_icon_the_app_hid_itself_is_never_shown() {
        let f = Fixture::new();
        let own = f.bar.add("a.exe", 1, true);
        let mut r = f.start(BOOT);
        r.align(&set(&["a.exe"]));
        r.align(&set(&[]));
        assert!(f.bar.is_hidden(&own));
    }

    #[test]
    fn an_icon_that_comes_back_is_hidden_again() {
        let f = Fixture::new();
        let a = f.bar.add("a.exe", 1, false);
        let mut r = f.start(BOOT);
        r.align(&set(&["a.exe"]));
        // 资源管理器重启后程序重新挂上图标。
        f.bar.add("a.exe", 1, false);
        r.align(&set(&["a.exe"]));
        assert!(f.bar.is_hidden(&a));
        r.align(&set(&[]));
        assert!(!f.bar.is_hidden(&a));
    }

    #[test]
    fn records_survive_a_crash_within_the_same_boot() {
        let f = Fixture::new();
        let a = f.bar.add("a.exe", 1, false);
        f.start(BOOT).align(&set(&["a.exe"]));

        let mut next = f.start(BOOT + 1_000);
        next.align(&set(&["a.exe"]));
        assert!(f.bar.is_hidden(&a), "仍该藏着的接着藏");
        next.align(&set(&[]));
        assert!(!f.bar.is_hidden(&a), "接管来的记录也能放出");
    }

    #[test]
    fn records_from_an_earlier_boot_are_dropped() {
        let f = Fixture::new();
        let a = f.bar.add("a.exe", 1, false);
        f.start(BOOT).align(&set(&["a.exe"]));

        f.start(BOOT + 3_600_000).align(&set(&[]));
        assert!(f.bar.is_hidden(&a), "句柄已失效，不得去动");
        assert!(!f.path().exists());
    }

    #[test]
    fn a_failed_restore_is_kept_for_a_retry() {
        let f = Fixture::new();
        let a = f.bar.add("a.exe", 1, false);
        let mut r = f.start(BOOT);
        r.align(&set(&["a.exe"]));

        f.bar.stuck.set(true);
        assert!(r.align(&set(&[])), "没放成须要求重试");
        assert!(f.path().exists(), "没放成的记录不能丢");

        f.bar.stuck.set(false);
        assert!(!r.align(&set(&[])));
        assert!(!f.bar.is_hidden(&a));
    }

    #[test]
    fn icons_of_an_exited_app_are_forgotten() {
        let f = Fixture::new();
        let a = f.bar.add("a.exe", 1, false);
        let mut r = f.start(BOOT);
        r.align(&set(&["a.exe"]));
        f.bar.icons.borrow_mut().remove(&a);
        assert!(!r.align(&set(&["a.exe"])));
        assert!(!f.path().exists());
    }

    #[test]
    fn a_refused_hide_leaves_no_record() {
        let f = Fixture::new();
        f.bar.add("a.exe", 1, false);
        f.bar.stuck.set(true);
        let mut r = f.start(BOOT);
        r.align(&set(&["a.exe"]));
        assert!(!f.path().exists());
    }

    #[test]
    fn a_damaged_record_is_discarded() {
        let f = Fixture::new();
        std::fs::write(f.path(), "{坏").unwrap();
        assert!(f.start(BOOT).hidden.is_empty());
        assert!(!f.path().exists());
    }
}
