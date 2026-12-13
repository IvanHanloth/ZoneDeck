//! 崩溃恢复：隐藏状态落盘，核心异常退出后下次启动自动找回窗口。
//!
//! 写入在隐藏动作执行前发生，走 tmp + rename 原子替换；快照带开机时刻与进程
//! 创建时刻，跨重启后失效的快照在加载侧被丢弃。
//!
//! 隐藏记录按归属分开存（[`RecoveryFile`]）：接管时放回原来的工作区或窗口组，
//! 设了访问密码的仍由那份密码守着。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::hide::Target;
use zonedeck_common::log_warn;

/// 恢复文件名（与 config.json 同目录）。
pub const RECOVERY_FILE_NAME: &str = "recovery.json";

/// 当前快照格式版本；缺省 0 的旧版快照不含身份信息，加载时丢弃。
pub const SCHEMA_CURRENT: u32 = 1;

/// 判定「同一次开机」的容差。
const BOOT_TOLERANCE_MS: i64 = 5_000;

/// 带创建时刻的进程记录；PID 会被系统回收复用，须配合创建时刻标识进程。
/// `created_at` 为 0 表示记录时查不到，恢复时不做身份校验。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcRecord {
    pub pid: u32,
    #[serde(default)]
    pub created_at: i64,
}

impl ProcRecord {
    pub fn bare(pid: u32) -> Self {
        Self { pid, created_at: 0 }
    }
}

/// 静音记录。除进程身份外还带映像路径：静音波及的是同映像的全部会话，
/// 目标进程即使已退出，那些会话仍须解除，靠路径才找得回来。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MuteRecord {
    pub pid: u32,
    #[serde(default)]
    pub created_at: i64,
    /// 静音时该进程的映像路径；查不到时为空，那时只能按 PID 解除。
    #[serde(default)]
    pub path: String,
}

/// 一份隐藏记录：藏起来的窗口与被施加副作用的进程。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub hidden: Vec<Target>,
    pub frozen: Vec<ProcRecord>,
    pub muted: Vec<MuteRecord>,
    /// 被降到效率模式的进程；旧快照没有这一项，缺省为空。
    #[serde(default)]
    pub efficiency: Vec<ProcRecord>,
    pub enhanced: bool,
}

impl Snapshot {
    /// 没有任何需要恢复的内容。
    pub fn is_empty(&self) -> bool {
        self.hidden.is_empty()
            && self.frozen.is_empty()
            && self.muted.is_empty()
            && self.efficiency.is_empty()
    }

    /// 把另一份记录并进来；任一份用过增强冻结就按增强解冻。
    pub fn merge(&mut self, other: Snapshot) {
        self.hidden.extend(other.hidden);
        self.frozen.extend(other.frozen);
        self.muted.extend(other.muted);
        self.efficiency.extend(other.efficiency);
        self.enhanced |= other.enhanced;
    }
}

/// 恢复文件的内容：每份隐藏记录连同它归谁。
///
/// 启用工作区的记录平铺在顶层，与不分归属的旧格式是同一个位置：旧文件缺少其余各项，
/// 读出来就是「全归当前工作区」。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveryFile {
    /// 格式版本；与 [`SCHEMA_CURRENT`] 不符即丢弃。
    #[serde(default)]
    pub schema: u32,
    /// 写入时刻推算出的本次开机时刻（Unix 毫秒）。
    #[serde(default)]
    pub boot_time_ms: i64,
    /// 写入时启用的工作区，顶层那份记录归它；旧格式为空。
    #[serde(default)]
    pub active_deck: String,
    #[serde(flatten)]
    pub current: Snapshot,
    /// 其余工作区各自寄存的记录，键为工作区 id。
    #[serde(default)]
    pub decks: BTreeMap<String, Snapshot>,
    /// 隐藏着的窗口组各自的记录，键为窗口组 id。
    #[serde(default)]
    pub sets: BTreeMap<String, Snapshot>,
    /// 窗口组藏着的窗口是从哪些工作区转来的：窗口句柄 → 工作区 id。
    #[serde(default)]
    pub taken_from: BTreeMap<i64, Vec<String>>,
    /// 主隐藏一并藏起来、主显示时要一并放出的窗口组。
    #[serde(default)]
    pub main_followers: Vec<String>,
    /// 因切换工作区才藏起来的窗口。
    #[serde(default)]
    pub switch_hidden: Vec<i64>,
}

impl RecoveryFile {
    /// 没有任何需要恢复的内容。
    pub fn is_empty(&self) -> bool {
        self.current.is_empty()
            && self
                .decks
                .values()
                .chain(self.sets.values())
                .all(Snapshot::is_empty)
    }

    /// 快照是否可用于恢复：格式为当前版本，且写入时与现在处于同一次开机。
    pub fn is_restorable(&self, now_boot_time_ms: i64) -> bool {
        self.schema == SCHEMA_CURRENT && same_boot(self.boot_time_ms, now_boot_time_ms)
    }
}

/// 由「当前时间 − 开机以来的毫秒数」推算本次开机时刻（Unix 毫秒）。
///
/// `uptime_ms` 由平台层提供；本层不问操作系统。
pub fn boot_time_ms(uptime_ms: u64) -> i64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    now - uptime_ms as i64
}

/// 两个推算出的开机时刻是否指同一次开机（容差内）。
pub fn same_boot(a: i64, b: i64) -> bool {
    (a - b).abs() <= BOOT_TOLERANCE_MS
}

/// 保存快照：盖上版本与开机时刻，写入 tmp 后 rename 原子替换。
/// 快照为空时等价于清除。
pub fn save(path: &Path, snapshot: &RecoveryFile, boot_time_ms: i64) -> std::io::Result<()> {
    if snapshot.is_empty() {
        clear(path);
        return Ok(());
    }
    let mut stamped = snapshot.clone();
    stamped.schema = SCHEMA_CURRENT;
    stamped.boot_time_ms = boot_time_ms;
    let json = serde_json::to_string_pretty(&stamped)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let tmp = tmp_path(path);
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, path)
}

fn tmp_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    path.with_file_name(name)
}

/// 读取快照。文件不存在或内容为空时返回 None；损坏时改名保留现场并 warn。
pub fn load(path: &Path) -> Option<RecoveryFile> {
    let content = std::fs::read_to_string(path).ok()?;
    let snapshot: RecoveryFile = match serde_json::from_str(&content) {
        Ok(s) => s,
        Err(e) => {
            let corrupt = corrupt_path(path);
            let kept = match std::fs::rename(path, &corrupt) {
                Ok(()) => format!("原文件已改名为 {}", corrupt.display()),
                Err(rename_err) => format!(
                    "原文件改名保留失败（{rename_err}），仍在 {}",
                    path.display()
                ),
            };
            log_warn!("恢复文件解析失败，上次异常退出遗留的窗口本次不予恢复；{kept}: {e}");
            return None;
        }
    };
    if snapshot.is_empty() {
        None
    } else {
        Some(snapshot)
    }
}

fn corrupt_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".corrupt");
    path.with_file_name(name)
}

/// 删除恢复文件；不存在时静默成功，其余失败都会记录。
pub fn clear(path: &Path) {
    if let Err(e) = std::fs::remove_file(path)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        log_warn!(
            "删除恢复文件失败，下次启动可能误判为异常退出并重复执行恢复: {} — {e}",
            path.display()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 测试里不问操作系统，用一个固定的开机时刻。
    fn boot() -> i64 {
        1_700_000_000_000
    }
    use std::path::PathBuf;

    fn temp_file() -> PathBuf {
        tempfile::tempdir()
            .expect("创建临时目录失败")
            .keep()
            .join(RECOVERY_FILE_NAME)
    }

    fn sample() -> RecoveryFile {
        RecoveryFile {
            current: Snapshot {
                hidden: vec![Target::bare(10, 100), Target::bare(20, 200)],
                frozen: vec![ProcRecord {
                    pid: 100,
                    created_at: 111,
                }],
                muted: vec![MuteRecord {
                    pid: 200,
                    ..Default::default()
                }],
                enhanced: true,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn holding(hwnd: i64) -> Snapshot {
        Snapshot {
            hidden: vec![Target::bare(hwnd, 100)],
            ..Default::default()
        }
    }

    #[test]
    fn every_record_comes_back_under_its_owner() {
        let path = temp_file();
        let file = RecoveryFile {
            active_deck: "a".to_string(),
            decks: BTreeMap::from([("b".to_string(), holding(30))]),
            sets: BTreeMap::from([("s".to_string(), holding(40))]),
            taken_from: BTreeMap::from([(40, vec!["b".to_string()])]),
            main_followers: vec!["s".to_string()],
            switch_hidden: vec![30],
            ..sample()
        };
        save(&path, &file, boot()).unwrap();
        assert_eq!(
            load(&path),
            Some(RecoveryFile {
                schema: SCHEMA_CURRENT,
                boot_time_ms: boot(),
                ..file
            })
        );
    }

    /// 启用工作区什么都没藏、只有抽屉或窗口组里有记录时，文件照样要留着。
    #[test]
    fn a_stashed_record_alone_keeps_the_file() {
        let path = temp_file();
        for file in [
            RecoveryFile {
                decks: BTreeMap::from([("b".to_string(), holding(30))]),
                ..Default::default()
            },
            RecoveryFile {
                sets: BTreeMap::from([("s".to_string(), holding(40))]),
                ..Default::default()
            },
        ] {
            save(&path, &file, boot()).unwrap();
            assert!(load(&path).is_some(), "{file:?}");
        }
    }

    #[test]
    fn merging_keeps_both_records_and_the_enhanced_flag() {
        let mut merged = holding(1);
        merged.merge(Snapshot {
            frozen: vec![ProcRecord::bare(20)],
            enhanced: true,
            ..holding(2)
        });
        let hwnds: Vec<i64> = merged.hidden.iter().map(|t| t.hwnd).collect();
        assert_eq!(hwnds, [1, 2]);
        assert_eq!(merged.frozen, [ProcRecord::bare(20)]);
        assert!(merged.enhanced, "任一份用过增强冻结，解冻也须走增强");
    }

    /// 旧快照不分归属，静音记录也没有 `path` 字段。schema 版本没跟着变，这类文件仍要能读：
    /// 记录全在顶层，缺的路径留空——那时只能按 PID 解除静音。
    #[test]
    fn a_file_without_owners_or_mute_paths_still_loads() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(RECOVERY_FILE_NAME);
        let json = format!(
            r#"{{"schema":{},"boot_time_ms":{},"hidden":[],"frozen":[],
               "muted":[{{"pid":200,"created_at":123}}],"enhanced":false}}"#,
            SCHEMA_CURRENT,
            boot()
        );
        std::fs::write(&path, json).unwrap();

        let loaded = load(&path).expect("旧格式快照应能读出来");
        assert_eq!(loaded.current.muted.len(), 1);
        assert_eq!(loaded.current.muted[0].pid, 200);
        assert_eq!(loaded.current.muted[0].created_at, 123);
        assert!(
            loaded.current.muted[0].path.is_empty(),
            "缺字段应留空而不是解析失败"
        );
        assert!(loaded.active_deck.is_empty() && loaded.decks.is_empty() && loaded.sets.is_empty());
        assert!(loaded.is_restorable(boot()));
    }

    #[test]
    fn save_load_round_trip_and_stamps_identity() {
        let path = temp_file();
        save(&path, &sample(), boot()).expect("保存快照应成功");
        let loaded = load(&path).expect("应能读回");
        assert_eq!(loaded.current, sample().current);
        assert_eq!(loaded.schema, SCHEMA_CURRENT, "保存时应盖上版本");
        assert!(
            same_boot(loaded.boot_time_ms, boot()),
            "保存时应盖上本次开机时刻"
        );
        assert!(loaded.is_restorable(boot()));
        assert!(!path.with_file_name("recovery.json.tmp").exists());
    }

    #[test]
    fn load_missing_file_returns_none() {
        assert_eq!(
            load(Path::new("Z:\\definitely\\missing\\recovery.json")),
            None
        );
    }

    #[test]
    fn load_corrupt_file_renames_it_for_inspection() {
        let path = temp_file();
        std::fs::write(&path, "{ not valid json !!").unwrap();
        assert_eq!(load(&path), None, "损坏文件应按无快照处理而非 panic");
        assert!(!path.exists(), "损坏文件不应留在原名");
        assert!(corrupt_path(&path).exists(), "损坏文件应改名保留现场供排查");
    }

    #[test]
    fn snapshot_from_previous_boot_is_not_restorable() {
        let now = boot();
        let mut snapshot = sample();
        snapshot.schema = SCHEMA_CURRENT;
        snapshot.boot_time_ms = now - 3_600_000; // 一小时前的「开机」
        assert!(!snapshot.is_restorable(now), "跨重启的快照不可恢复");
        snapshot.boot_time_ms = now - 1_000; // 容差内
        assert!(snapshot.is_restorable(now));
    }

    #[test]
    fn legacy_snapshot_without_schema_is_not_restorable() {
        // 旧版快照应能解析但不可恢复。
        let json = r#"{"hidden":[{"hwnd":10,"pid":100}],"frozen":[],"muted":[],"enhanced":false}"#;
        let snapshot: RecoveryFile = serde_json::from_str(json).unwrap();
        assert_eq!(snapshot.schema, 0);
        assert!(!snapshot.is_restorable(boot()));
    }

    #[test]
    fn empty_snapshot_is_treated_as_absent() {
        let path = temp_file();
        save(&path, &sample(), boot()).unwrap();
        save(&path, &RecoveryFile::default(), boot()).unwrap();
        assert!(!path.exists(), "空快照应删除恢复文件");
        assert_eq!(load(&path), None);
    }

    #[test]
    fn clear_removes_file_and_tolerates_missing() {
        let path = temp_file();
        save(&path, &sample(), boot()).unwrap();
        clear(&path);
        assert!(!path.exists());
        clear(&path);
    }

    #[test]
    fn same_boot_respects_tolerance() {
        assert!(same_boot(1_000_000, 1_000_000));
        assert!(same_boot(1_000_000, 1_000_000 + BOOT_TOLERANCE_MS));
        assert!(!same_boot(1_000_000, 1_000_000 + BOOT_TOLERANCE_MS + 1));
        assert!(!same_boot(1_000_000, 995_000 - 1));
    }
}
