//! 日志的平台入口：把系统本地时间接到 [`zonedeck_common::logging`] 上。
//!
//! 日志格式、切割与脱敏都在 common，本模块只补上「现在几点」。

pub use zonedeck_common::logging::{
    LOG_DIR_NAME, Level, LogPage, debug, error, error_at, info, install_panic_hook, latest_session,
    level, log_dates, read_entries, session_exit, session_start, set_level, warn, warn_at,
};

use std::path::PathBuf;

/// 初始化全局日志；`retention_days == 0` 表示关闭日志。
pub fn init(dir: PathBuf, retention_days: u32, level: Level) {
    zonedeck_common::logging::init(dir, retention_days, level, crate::clock::local_time);
}
