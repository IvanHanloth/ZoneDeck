//! 匿名用量账本：核心按自然日累加各动作的次数并落盘，由配置程序代为上报。
//!
//! 核心自己从不联网——它只往这个文件里记数。两条硬性约束：
//! 1. 用户没同意匿名统计时不记、不写盘；撤回同意时连已有的文件一并删掉。
//! 2. 只记计数，键名是代码里写死的常量；窗口标题、进程名、路径一概不进这个文件。
//!
//! 账本文件由核心独占写入；「哪些天已经报过」记在配置程序自己的
//! [`SENT_FILE_NAME`] 里，两个进程不写同一个文件。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use zonedeck_common::{APP_VERSION, log_warn};

/// 账本文件名（与 config.json 同目录）。
pub const USAGE_FILE_NAME: &str = "usage.json";
/// 上报进度文件名，由配置程序读写。
pub const SENT_FILE_NAME: &str = "usage_sent.json";

/// 当前账本格式版本；与之不符的文件按空账本处理，不做迁移。
pub const SCHEMA_CURRENT: u32 = 1;

/// 账本最多留这么多天。配置程序两个月没上报过的话，更早的用量就放弃了。
pub const KEEP_DAYS: usize = 60;

/// 落盘节流：连续操作合并成一次写盘。
const SAVE_THROTTLE: Duration = Duration::from_secs(5);

/// 当天核心在运行的标记，值恒为 1。
const RUNNING: &str = "running";

/// 一天里各计数项的累计值，键是计数项名。
pub type DayCounters = BTreeMap<String, u64>;

/// 账本：日期（UTC，`YYYY-MM-DD`）→ 当天的计数。日期串按字典序即时间序。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UsageLog {
    #[serde(default)]
    pub schema: u32,
    #[serde(default)]
    pub days: BTreeMap<String, DayCounters>,
    /// 日期 → 当天记数的程序版本；当天升级过的取升级后的。旧版本写的账本没有这一项。
    #[serde(default)]
    pub versions: BTreeMap<String, String>,
}

/// 带节流落盘的账本仓库，核心持有。
pub struct UsageStore {
    path: PathBuf,
    inner: Mutex<Inner>,
}

struct Inner {
    log: UsageLog,
    enabled: bool,
    dirty: bool,
    /// None 表示本次运行还没落过盘，下一笔改动即写。
    last_save: Option<Instant>,
}

impl UsageStore {
    /// `enabled` 为用户是否同意匿名统计。没同意就不读旧账本，并把残留文件删掉。
    pub fn load(path: PathBuf, enabled: bool) -> Arc<Self> {
        let log = if enabled {
            read(&path).unwrap_or_default()
        } else {
            clear(&path);
            UsageLog::default()
        };
        Arc::new(Self {
            path,
            inner: Mutex::new(Inner {
                log,
                enabled,
                dirty: false,
                last_save: None,
            }),
        })
    }

    /// 配置重载后同步授权状态。撤回同意即清空内存里的账本并删除文件。
    pub fn set_enabled(&self, enabled: bool) {
        let mut inner = self.lock();
        if inner.enabled == enabled {
            return;
        }
        inner.enabled = enabled;
        if !enabled {
            inner.log = UsageLog::default();
            inner.dirty = false;
            clear(&self.path);
        }
    }

    /// 给今天的 `key` 记 `n` 次；未获授权时什么也不做。
    pub fn add(&self, key: &str, n: u64) {
        self.add_on(&today(), key, n);
    }

    /// 记下核心今天在运行；一天只记一次，可以放心地频繁调用。
    /// 电脑长期只睡眠不重启时 `starts` 不会增加，得靠它分辨「没用」与「没开」。
    pub fn mark_running(&self) {
        self.mark_running_on(&today());
    }

    fn mark_running_on(&self, day: &str) {
        let marked = self
            .lock()
            .log
            .days
            .get(day)
            .is_some_and(|counters| counters.contains_key(RUNNING));
        if !marked {
            self.add_on(day, RUNNING, 1);
        }
    }

    fn add_on(&self, day: &str, key: &str, n: u64) {
        let mut inner = self.lock();
        if !inner.enabled || n == 0 {
            return;
        }
        let counters = inner.log.days.entry(day.to_string()).or_default();
        *counters.entry(key.to_string()).or_default() += n;
        inner
            .log
            .versions
            .insert(day.to_string(), APP_VERSION.to_string());
        while inner.log.days.len() > KEEP_DAYS {
            if let Some((oldest, _)) = inner.log.days.pop_first() {
                inner.log.versions.remove(&oldest);
            }
        }
        inner.dirty = true;
        if inner.last_save.is_none_or(|t| t.elapsed() >= SAVE_THROTTLE) {
            self.write(&mut inner);
        }
    }

    /// 无视节流立即落盘；核心退出前调一次。
    pub fn flush(&self) {
        let mut inner = self.lock();
        if inner.dirty {
            self.write(&mut inner);
        }
    }

    pub fn snapshot(&self) -> UsageLog {
        self.lock().log.clone()
    }

    fn write(&self, inner: &mut Inner) {
        inner.log.schema = SCHEMA_CURRENT;
        if let Err(e) = write_json(&self.path, &inner.log) {
            log_warn!(
                "写入用量账本失败，本次的计数不会保留: {} — {e}",
                self.path.display()
            );
        }
        inner.dirty = false;
        inner.last_save = Some(Instant::now());
    }

    /// 记账失败不该拖垮隐藏，锁中毒后照常沿用里面的数据。
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// 读账本。不存在、损坏或版本不符时返回 None——计数丢了不值得打扰用户，不留现场。
pub fn read(path: &Path) -> Option<UsageLog> {
    let content = std::fs::read_to_string(path).ok()?;
    let log: UsageLog = serde_json::from_str(&content).ok()?;
    (log.schema == SCHEMA_CURRENT).then_some(log)
}

/// 删除文件；不存在时静默成功。
pub fn clear(path: &Path) {
    if let Err(e) = std::fs::remove_file(path)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        log_warn!("删除用量文件失败: {} — {e}", path.display());
    }
}

/// 上报进度：这一天及更早的都已交给上报队列。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SentMark {
    #[serde(default)]
    pub last_day: String,
}

pub fn read_sent(path: &Path) -> SentMark {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn write_sent(path: &Path, mark: &SentMark) -> std::io::Result<()> {
    write_json(path, mark)
}

/// 该上报的那些天：晚于 `sent`、早于 `today`。今天还没过完，留到明天再报，
/// 这样每一天只报一条、报的是全天的数。
pub fn pending<'a>(
    log: &'a UsageLog,
    sent: &SentMark,
    today: &str,
) -> Vec<(&'a String, &'a DayCounters)> {
    log.days
        .iter()
        .filter(|(day, counters)| {
            day.as_str() > sent.last_day.as_str() && day.as_str() < today && !counters.is_empty()
        })
        .collect()
}

/// 今天的日期（UTC）。用 UTC 而不是本地时间：与服务端的日桶同一口径，
/// 也不必为了一个日期引入时区库。
pub fn today() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    day_string(secs.div_euclid(86_400))
}

/// 自 1970-01-01 起的天数 → `YYYY-MM-DD`（公历，Howard Hinnant 的 civil_from_days）。
fn day_string(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// 写入 tmp 后 rename 原子替换，读方不会撞见写到一半的文件。
fn write_json<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    let json = serde_json::to_string(value)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    let tmp = path.with_file_name(name);
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file() -> PathBuf {
        tempfile::tempdir()
            .expect("创建临时目录失败")
            .keep()
            .join(USAGE_FILE_NAME)
    }

    #[test]
    fn day_strings_follow_the_gregorian_calendar() {
        assert_eq!(day_string(0), "1970-01-01");
        assert_eq!(day_string(59), "1970-03-01");
        assert_eq!(day_string(11_016), "2000-02-29");
        assert_eq!(day_string(11_017), "2000-03-01");
        assert_eq!(day_string(20_799), "2026-12-12");
        assert_eq!(day_string(-1), "1969-12-31");
    }

    #[test]
    fn counts_accumulate_per_day_and_round_trip() {
        let path = temp_file();
        let store = UsageStore::load(path.clone(), true);
        store.add_on("2026-12-11", "hide", 1);
        store.add_on("2026-12-11", "hide", 2);
        store.add_on("2026-12-12", "show", 1);
        store.flush();

        let saved = read(&path).expect("应能读回");
        assert_eq!(saved.days["2026-12-11"]["hide"], 3);
        assert_eq!(saved.days["2026-12-12"]["show"], 1);

        let reopened = UsageStore::load(path, true);
        reopened.add_on("2026-12-11", "hide", 1);
        assert_eq!(reopened.snapshot().days["2026-12-11"]["hide"], 4);
    }

    #[test]
    fn nothing_is_recorded_or_written_without_consent() {
        let path = temp_file();
        let store = UsageStore::load(path.clone(), false);
        store.add_on("2026-12-12", "hide", 1);
        store.flush();
        assert!(store.snapshot().days.is_empty());
        assert!(!path.exists(), "未获授权不该写盘");
    }

    #[test]
    fn loading_without_consent_removes_a_leftover_file() {
        let path = temp_file();
        let store = UsageStore::load(path.clone(), true);
        store.add_on("2026-12-12", "hide", 1);
        store.flush();
        assert!(path.exists());

        UsageStore::load(path.clone(), false);
        assert!(!path.exists(), "没有授权时旧账本不该留着");
    }

    #[test]
    fn revoking_consent_wipes_memory_and_file() {
        let path = temp_file();
        let store = UsageStore::load(path.clone(), true);
        store.add_on("2026-12-12", "hide", 1);
        store.flush();

        store.set_enabled(false);
        assert!(store.snapshot().days.is_empty());
        assert!(!path.exists());

        store.set_enabled(true);
        store.add_on("2026-12-12", "hide", 1);
        assert_eq!(
            store.snapshot().days["2026-12-12"]["hide"],
            1,
            "重新同意后从零记起"
        );
    }

    #[test]
    fn only_the_most_recent_days_are_kept() {
        let store = UsageStore::load(temp_file(), true);
        for day in 0..(KEEP_DAYS as i64 + 5) {
            store.add_on(&day_string(20_000 + day), "hide", 1);
        }
        let log = store.snapshot();
        assert_eq!(log.days.len(), KEEP_DAYS);
        assert_eq!(log.days.keys().next().unwrap(), &day_string(20_005));
        assert!(
            log.days.keys().eq(log.versions.keys()),
            "版本随日期一起清理"
        );
    }

    #[test]
    fn a_running_day_is_marked_once() {
        let store = UsageStore::load(temp_file(), true);
        store.mark_running_on("2026-12-12");
        store.mark_running_on("2026-12-12");
        store.mark_running_on("2026-12-13");
        let log = store.snapshot();
        assert_eq!(log.days["2026-12-12"][RUNNING], 1);
        assert_eq!(log.days["2026-12-13"][RUNNING], 1);
    }

    #[test]
    fn days_written_by_an_older_version_have_no_version() {
        let path = temp_file();
        std::fs::write(&path, r#"{"schema":1,"days":{"2026-12-11":{"hide":2}}}"#).unwrap();
        let store = UsageStore::load(path, true);
        store.add_on("2026-12-12", "hide", 1);
        let log = store.snapshot();
        assert_eq!(log.days["2026-12-11"]["hide"], 2, "旧账本照常读取");
        assert_eq!(log.versions.get("2026-12-11"), None);
        assert_eq!(log.versions["2026-12-12"], APP_VERSION);
    }

    #[test]
    fn a_file_from_another_schema_or_a_corrupt_one_reads_as_nothing() {
        let path = temp_file();
        std::fs::write(&path, r#"{"schema":999,"days":{}}"#).unwrap();
        assert_eq!(read(&path), None);
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(read(&path), None);
    }

    #[test]
    fn pending_skips_sent_days_today_and_empty_days() {
        let mut log = UsageLog::default();
        for day in ["2026-12-09", "2026-12-10", "2026-12-11", "2026-12-12"] {
            log.days.insert(
                day.to_string(),
                DayCounters::from([("hide".to_string(), 1)]),
            );
        }
        log.days
            .insert("2026-12-08".to_string(), DayCounters::new());
        let sent = SentMark {
            last_day: "2026-12-09".to_string(),
        };
        let days: Vec<&str> = pending(&log, &sent, "2026-12-12")
            .into_iter()
            .map(|(day, _)| day.as_str())
            .collect();
        assert_eq!(days, ["2026-12-10", "2026-12-11"]);

        let all: Vec<&str> = pending(&log, &SentMark::default(), "2026-12-12")
            .into_iter()
            .map(|(day, _)| day.as_str())
            .collect();
        assert_eq!(all, ["2026-12-09", "2026-12-10", "2026-12-11"]);
    }

    #[test]
    fn the_sent_mark_round_trips_and_defaults_to_empty() {
        let path = temp_file().with_file_name(SENT_FILE_NAME);
        assert_eq!(read_sent(&path), SentMark::default());
        let mark = SentMark {
            last_day: "2026-12-11".to_string(),
        };
        write_sent(&path, &mark).unwrap();
        assert_eq!(read_sent(&path), mark);
    }
}
