//! 配置的读写，以及规则合法性的即时校验。

use serde::Serialize;
use zonedeck_common::Config;
use zonedeck_common::ipc::Command;
use zonedeck_platform::i18n;

use crate::core_proc::notify_core;
use crate::paths::config_path;
use crate::{analytics, blocking};

#[derive(Serialize)]
pub(crate) struct LoadedConfig {
    config: Config,
    /// 解析失败回退默认值时的原因（含备份去向）；正常加载为 `None`。
    fallback: Option<String>,
    /// 配置来自更高 schema 版本时的说明（含留底去向）；配置本身照常生效。
    schema_note: Option<String>,
}

#[tauri::command]
pub fn load_config() -> Result<LoadedConfig, String> {
    use zonedeck_common::LoadNote;
    let path = config_path();
    let (config, note) = Config::load_reporting(&path).map_err(|e| e.to_string())?;
    i18n::set_from_pref(&config.setting.language);
    // 采集的开闸状态不落盘，每次读配置都要重新对齐一次。
    analytics::apply_consent(config.verhub.analytics);
    let (fallback, schema_note) = match note {
        None => (None, None),
        // 迁移说明记进与核心共用的日志。
        Some(LoadNote::ScopeMigrated(s)) => {
            zonedeck_platform::logging::warn(&format!(
                "配置程序读入配置: {} — {s}",
                path.display()
            ));
            (None, None)
        }
        Some(LoadNote::Corrupt(s)) => (Some(s), None),
        Some(LoadNote::NewerSchema(s)) => (None, Some(s)),
    };
    Ok(LoadedConfig {
        config,
        fallback,
        schema_note,
    })
}

/// 入参用 JSON 值而非 `Config`：经 [`Config::from_value`] 剥离 `null` 后再反序列化，
/// 界面上被清空的输入框不会导致整份配置保存失败。
#[tauri::command]
pub async fn save_config(config: serde_json::Value) -> Result<(), String> {
    blocking(move || {
        let config = Config::from_value(config).map_err(|e| e.to_string())?;
        i18n::set_from_pref(&config.setting.language);
        analytics::apply_consent(config.verhub.analytics);
        config.save(&config_path()).map_err(|e| e.to_string())?;
        // 通知核心热重载；核心未运行时忽略错误。
        let _ = notify_core(&Command::ReloadConfig);
        Ok(())
    })
    .await
}

/// 一批正则各自命中随机样本的条数；`None` 表示该条正则编译失败。
/// 判定放在后端，与核心共用同一个 `regex` 引擎。
#[tauri::command]
pub async fn regex_breadth(patterns: Vec<String>) -> Vec<Option<usize>> {
    blocking(move || {
        patterns
            .iter()
            .map(|p| zonedeck_common::regex_breadth(p))
            .collect()
    })
    .await
}

/// 白名单里不可删除的内置项（永不冻结的自有进程），供界面渲染锁定行。
#[derive(Serialize)]
pub(crate) struct BuiltinWhitelistEntry {
    /// 稳定标识，界面据此查本地化的角色名。
    key: &'static str,
    /// 该角色覆盖的全部映像名。
    names: &'static [&'static str],
}

#[tauri::command]
pub fn whitelist_builtins() -> Vec<BuiltinWhitelistEntry> {
    zonedeck_common::BUILTIN_FREEZE_GUARDS
        .iter()
        .map(|g| BuiltinWhitelistEntry {
            key: g.key,
            names: g.names,
        })
        .collect()
}
