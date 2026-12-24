//! 用量上报：把核心记在本地账本里的按日计数发给 Verhub。
//!
//! 核心从不联网，网络请求只出自本程序。两条入口共用这一份逻辑：
//! - 配置界面启动时顺手报一次；
//! - 带 [`zonedeck_common::ARG_REPORT`] 参数启动时不开窗口，报完即退（登录时触发）。
//!
//! 每个自然日只报一条 `usage_daily`，日期放在属性 `day` 里：补发的旧数据到得晚，
//! 服务端又只信任七天内的事件时间，分析时须以 `day` 为准。

use serde_json::{Map, Value};
use zonedeck_common::Config;
use zonedeck_domain::usage::{self, DayCounters, SENT_FILE_NAME, SentMark, USAGE_FILE_NAME};
use zonedeck_platform::single_instance::SingleInstance;

use crate::analytics;
use crate::paths::{config_path, data_dir};

/// 上报互斥体。界面进程启动时拿住直到退出，无窗口模式拿不到就直接退出——
/// 两个进程同时报会把同一天发两遍，也会争抢 SDK 的待发队列文件。
const LOCK_NAME: &str = "ZoneDeckUsageReport";

/// 配置界面启动时调用：占住上报权直到进程退出，并在后台报一次。
/// 无窗口实例正在报就让它报完，本次不报。
pub fn start_from_ui() {
    let lock = SingleInstance::acquire(LOCK_NAME);
    let free = !lock.already_running();
    // 互斥体留到进程结束：界面开着的时候，登录触发的无窗口实例不该插进来。
    std::mem::forget(lock);
    if free {
        tauri::async_runtime::spawn(async {
            report().await;
        });
    }
}

/// 无窗口模式：界面开着（或另一个上报实例在跑）就什么都不做。
pub fn run_headless() {
    let lock = SingleInstance::acquire(LOCK_NAME);
    if lock.already_running() {
        return;
    }
    let days = tauri::async_runtime::block_on(report());
    zonedeck_platform::logging::debug(&format!("用量上报（无窗口模式）：交出 {days} 天的计数"));
}

/// 把还没报过的整天交给上报队列，返回交出的天数。用户没同意匿名统计时一个请求都不发。
async fn report() -> usize {
    let config = Config::load(&config_path()).unwrap_or_default();
    if config.verhub.analytics != Some(true) {
        return 0;
    }
    let dir = data_dir();
    let Some(log) = usage::read(&dir.join(USAGE_FILE_NAME)) else {
        return 0;
    };
    let sent_path = dir.join(SENT_FILE_NAME);
    let sent = usage::read_sent(&sent_path);
    let days = usage::pending(&log, &sent, &usage::today());
    let Some((last_day, _)) = days.last() else {
        return 0;
    };

    analytics::apply_consent(Some(true));
    for (day, counters) in &days {
        analytics::track_usage(props(
            day,
            log.versions.get(*day).map(String::as_str),
            counters,
        ))
        .await;
    }
    // 进队列即算交出：队列是落盘的，这次没发出去的下次启动会补发，事件自带幂等键。
    // 进度写不下去的话下次会重报这几天，宁可不标记也不能在没入队时标记，故放在入队之后。
    let mark = SentMark {
        last_day: (*last_day).clone(),
    };
    if let Err(e) = usage::write_sent(&sent_path, &mark) {
        zonedeck_common::log_warn!("写入用量上报进度失败，这几天下次可能重复上报: {e}");
    }
    analytics::flush().await;
    days.len()
}

/// 一天的属性：日期、当天记数的程序版本，加上账本里的各项计数。
/// 旧版本写的账本没记版本，报 `unknown`，不能拿此刻的版本顶替：这些天多半是升级前用的。
fn props(day: &str, version: Option<&str>, counters: &DayCounters) -> Value {
    let mut map = Map::new();
    map.insert("day".into(), Value::from(day));
    map.insert("version".into(), Value::from(version.unwrap_or("unknown")));
    for (key, count) in counters {
        map.insert(key.clone(), Value::from(*count));
    }
    Value::Object(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn props_carry_the_day_the_version_and_plain_counts() {
        let counters = DayCounters::from([("hide".to_string(), 3), ("by_hotkey".to_string(), 2)]);
        let value = props("2026-12-11", Some("4.0.0"), &counters);
        assert_eq!(value["day"], "2026-12-11");
        assert_eq!(value["version"], "4.0.0");
        assert_eq!(value["hide"], 3);
        assert_eq!(value["by_hotkey"], 2);
        assert_eq!(value.as_object().unwrap().len(), 4);
        assert_eq!(props("2026-12-11", None, &counters)["version"], "unknown");
    }
}
