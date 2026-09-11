//! 配置文件的读写：原子替换、schema 版本迁移、损坏隔离。
//!
//! 三条约定：写盘先写临时文件再 rename；文件 schema 比程序新就先备份再按默认值走；
//! 解析失败的文件挪到 `.bad` 留档而不是就地覆盖。

use std::path::Path;

use crate::APP_CONFIG_VERSION;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("配置文件读写错误: {source}（路径: {path}）")]
    Io {
        path: String,
        source: std::io::Error,
    },
    #[error("配置文件 JSON 解析错误: {0}")]
    Json(#[from] serde_json::Error),
}

impl ConfigError {
    pub(super) fn io(path: &Path, source: std::io::Error) -> Self {
        Self::Io {
            path: path.display().to_string(),
            source,
        }
    }
}

/// [`Config::load_reporting`] 需要让用户知道的加载异常。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadNote {
    /// 解析失败，已回退默认配置；原文件改名为 `*.bad` 备份。
    Corrupt(String),
    /// 配置来自更高的 schema 版本，已复制留底；配置本身照常生效。
    NewerSchema(String),
}

impl LoadNote {
    /// 供日志与界面展示的说明文本。
    pub fn message(&self) -> &str {
        match self {
            LoadNote::Corrupt(s) | LoadNote::NewerSchema(s) => s,
        }
    }
}

/// 把 `v?X.Y.Z.W` 形式的 schema 版本解析为可比较的数段；无法解析时返回 `None`。
pub(super) fn parse_schema_version(value: &str) -> Option<Vec<u64>> {
    let body = value.trim().trim_start_matches(['v', 'V']);
    if body.is_empty() {
        return None;
    }
    body.split('.').map(|p| p.parse::<u64>().ok()).collect()
}

/// 文件里的 schema 版本是否高于本程序支持的版本；任一方解析失败都返回 false。
/// 比较时短的一方按 0 补齐。
pub(super) fn is_newer_schema(file_version: &str) -> bool {
    let (Some(file), Some(app)) = (
        parse_schema_version(file_version),
        parse_schema_version(APP_CONFIG_VERSION),
    ) else {
        return false;
    };
    let len = file.len().max(app.len());
    for i in 0..len {
        let a = file.get(i).copied().unwrap_or(0);
        let b = app.get(i).copied().unwrap_or(0);
        if a != b {
            return a > b;
        }
    }
    false
}

/// 备份文件名里可安全使用的版本串：只留 `[A-Za-z0-9._-]` 并限长。
pub(super) fn sanitize_version_for_filename(value: &str) -> String {
    let cleaned: String = value
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .take(32)
        .collect();
    if cleaned.is_empty() {
        "unknown".to_string()
    } else {
        cleaned
    }
}

/// 把来自更高 schema 版本的配置复制一份留底，返回供调用方记日志的说明。
/// 复制而非改名：原文件随后仍要正常使用。
pub(super) fn backup_newer_schema(path: &Path, file_version: &str) -> String {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(
        ".{}.bak",
        sanitize_version_for_filename(file_version)
    ));
    let backup = path.with_file_name(name);
    match std::fs::copy(path, &backup) {
        Ok(_) => format!(
            "配置来自更高的 schema 版本（{file_version} > {APP_CONFIG_VERSION}），\
             本程序不认识的设置项会在下次保存时丢失，已留底为 {}",
            backup.display()
        ),
        Err(e) => format!(
            "配置来自更高的 schema 版本（{file_version} > {APP_CONFIG_VERSION}），\
             本程序不认识的设置项会在下次保存时丢失，且留底失败: {e}"
        ),
    }
}

/// 递归剥离 JSON 中的 `null`：对象里的键按「字段缺失」处理，数组里的元素丢弃。
pub(super) fn strip_nulls(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            map.retain(|_, v| !v.is_null());
            for v in map.values_mut() {
                strip_nulls(v);
            }
        }
        serde_json::Value::Array(items) => {
            items.retain(|v| !v.is_null());
            for v in items.iter_mut() {
                strip_nulls(v);
            }
        }
        _ => {}
    }
}

/// 原子写入用的临时文件路径（与目标同目录，rename 才是原子的）。
pub(super) fn tmp_path(path: &Path) -> std::path::PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    path.with_file_name(name)
}

/// 把解析失败的配置文件改名为同目录 `*.bad` 备份，返回供调用方记日志的回退原因。
/// 备份失败不阻断回退，但原因里会注明数据仍会被随后的保存覆写。
pub(super) fn quarantine_corrupt(path: &Path, parse_error: &ConfigError) -> String {
    let backup = bad_path(path);
    match std::fs::rename(path, &backup) {
        Ok(()) => format!("{parse_error}（原文件已备份为 {}）", backup.display()),
        Err(e) => format!("{parse_error}（备份原文件失败，随后的保存会将其覆盖: {e}）"),
    }
}

/// 损坏配置的备份路径（与原文件同目录，文件名追加 `.bad`）。
pub(super) fn bad_path(path: &Path) -> std::path::PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".bad");
    path.with_file_name(name)
}
