//! 配置的读写，以及规则合法性的即时校验。

use serde::Serialize;
use zonedeck_common::Config;
use zonedeck_common::ipc::{Command, Response};
use zonedeck_platform::i18n;

use super::guard;
use crate::core_proc::{Outcome, notify_core};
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

/// 保存配置的结果；能返回它就说明已经落盘。
#[derive(Serialize, Debug, PartialEq)]
pub(crate) struct Saved {
    outcome: Outcome,
    /// 核心回报的、没能照新配置生效的原因（如没法索要访问密码），已是当前语言；没有则为 `None`。
    message: Option<String>,
}

/// 由核心对重载指令的应答得出保存结果。核心没在运行或没能应答不算问题，忽略。
fn saved(reply: Result<Response, String>) -> Saved {
    let (outcome, message) = match reply {
        Ok(Response::AuthRequired) => (Outcome::AuthRequired, None),
        Ok(Response::Error { message }) => (Outcome::Done, Some(message)),
        _ => (Outcome::Done, None),
    };
    Saved { outcome, message }
}

/// 入参用 JSON 值而非 `Config`：经 [`Config::from_value`] 剥离 `null` 后再反序列化，
/// 界面上被清空的输入框不会导致整份配置保存失败。
///
/// 动了没解锁的访问密码时拒绝保存，错误为 [`guard::ERR_GUARD_LOCKED`]。
/// 结果为 [`Outcome::AuthRequired`] 表示已落盘，但核心生效前还在等用户输入密码
/// （新的启用工作区要放出受保护的窗口）；带 `message` 表示已落盘，但核心没照办。
#[tauri::command]
pub async fn save_config(config: serde_json::Value) -> Result<Saved, String> {
    blocking(move || {
        let config = Config::from_value(config).map_err(|e| e.to_string())?;
        guard::check_save(&config)?;
        i18n::set_from_pref(&config.setting.language);
        analytics::apply_consent(config.verhub.analytics);
        config.save(&config_path()).map_err(|e| e.to_string())?;
        Ok(saved(notify_core(&Command::ReloadConfig)))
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

#[cfg(test)]
mod tests {
    use super::*;

    /// 已经落盘的保存不因核心没照办而算失败，原因原样带给界面。
    #[test]
    fn a_refusal_from_the_core_is_still_saved_and_explained() {
        let refused = saved(Ok(Response::Error {
            message: "没法验证".into(),
        }));
        assert_eq!(
            serde_json::to_value(&refused).unwrap(),
            serde_json::json!({"outcome": "done", "message": "没法验证"})
        );
        assert_eq!(
            serde_json::to_value(saved(Ok(Response::AuthRequired))).unwrap(),
            serde_json::json!({"outcome": "auth_required", "message": null})
        );
    }

    #[test]
    fn a_silent_or_offline_core_needs_no_explanation() {
        for reply in [Ok(Response::Ok), Err("没有管道".to_string())] {
            assert_eq!(
                saved(reply),
                Saved {
                    outcome: Outcome::Done,
                    message: None
                }
            );
        }
    }
}
