//! 系统时钟：日志时间戳与开机时刻的来源。

use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount64};
use zonedeck_common::logging::DateTime;

/// 系统本地时间，供日志时间戳与按天切割使用。
pub fn local_time() -> DateTime {
    let t = unsafe { GetLocalTime() };
    DateTime {
        year: t.wYear,
        month: t.wMonth,
        day: t.wDay,
        hour: t.wHour,
        minute: t.wMinute,
        second: t.wSecond,
    }
}

/// 开机以来的毫秒数。
pub fn uptime_ms() -> u64 {
    unsafe { GetTickCount64() }
}

/// 本次开机时刻（Unix 毫秒），用于判断恢复快照是否还属于这次开机。
pub fn boot_time_ms() -> i64 {
    zonedeck_domain::recovery::boot_time_ms(uptime_ms())
}
