//! 程序自己的目录与文件位置。全部由可执行文件所在目录推出，便携版与安装版同源。

use std::path::PathBuf;
use zonedeck_platform::i18n::{self, Msg};

pub(crate) const CORE_EXE: &str = "ZoneDeck.exe";

/// 程序自身所在目录：只用来找同目录下的可执行文件（核心、pssuspend）。
/// 数据文件一律走 [`zonedeck_common::paths`]。
pub(crate) fn exe_dir() -> PathBuf {
    zonedeck_common::paths::exe_dir()
}

/// 数据目录（配置、日志、恢复文件、缓存）。
pub(crate) fn data_dir() -> PathBuf {
    zonedeck_common::paths::data_dir()
}

pub(crate) fn config_path() -> PathBuf {
    zonedeck_common::paths::config_path()
}

pub(crate) fn log_dir() -> PathBuf {
    data_dir().join(zonedeck_platform::logging::LOG_DIR_NAME)
}

/// 定位同目录下的核心程序，不存在时报错。
pub(crate) fn core_exe_path() -> Result<PathBuf, String> {
    let exe = exe_dir().join(CORE_EXE);
    if exe.exists() {
        Ok(exe)
    } else {
        Err(i18n::tf(Msg::ErrCoreExeMissing, &[("exe", CORE_EXE)]))
    }
}

pub(crate) fn stats_path() -> PathBuf {
    data_dir().join(zonedeck_domain::stats::STATS_FILE_NAME)
}
