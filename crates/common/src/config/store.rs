//! 配置文件的读写：原子替换、schema 版本迁移、损坏隔离、作用域迁移说明。
//!
//! 三条约定：写盘先写临时文件再 rename；文件 schema 比程序新就先备份再按默认值走；
//! 解析失败的文件挪到 `.bad` 留档而不是就地覆盖。

use std::cmp::Ordering;
use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use super::Config;
use super::hotkey::Hotkey;
use super::setting::Setting;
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

/// [`Config::load_reporting`] 需要让用户知道的加载异常与迁移说明。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadNote {
    /// 解析失败，已回退默认配置；原文件改名为 `*.bad` 备份。
    Corrupt(String),
    /// 配置来自更高的 schema 版本，已复制留底；配置本身照常生效。
    NewerSchema(String),
    /// 部分字段移出工作区级后，个别工作区原来的取值与现在的全局值不同，逐项列出。
    ScopeMigrated(String),
}

impl LoadNote {
    /// 供日志与界面展示的说明文本。
    pub fn message(&self) -> &str {
        match self {
            LoadNote::Corrupt(s) | LoadNote::NewerSchema(s) | LoadNote::ScopeMigrated(s) => s,
        }
    }
}

/// 移出工作区级、改为全局的热键字段。
const MOVED_HOTKEY_KEYS: [&str; 9] = [
    "hide_hotkey",
    "hide_hook",
    "hide_intercept",
    "hide_only_hotkey",
    "hide_only_hook",
    "hide_only_intercept",
    "show_only_hotkey",
    "show_only_hook",
    "show_only_intercept",
];
/// 移出工作区级、改为全局的设置字段。
const MOVED_SETTING_KEYS: [&str; 3] = [
    "hide_icon_after_hide",
    "hide_config_after_hide",
    "show_float_window",
];
/// 手势定义改为全局的设置字段，工作区只留两个通道开关。
const MOVED_GESTURE_KEYS: [&str; 7] = [
    "mouse",
    "top_left_hide",
    "top_right_hide",
    "bottom_left_hide",
    "bottom_right_hide",
    "corner_fast_only",
    "allow_move_restore",
];
/// 四角字段：通道开关按整组判定。
const CORNER_KEYS: [&str; 4] = [
    "top_left_hide",
    "top_right_hide",
    "bottom_left_hide",
    "bottom_right_hide",
];

/// 反序列化前从原始 JSON 摘出的、移出字段在各工作区迁移前的取值来源。
pub(super) struct ScopeMigrationScan {
    /// `global_scope` 里的移出字段。
    global: Map<String, Value>,
    /// 各工作区的称呼与其 `overrides` 里的移出字段，按文件顺序。
    decks: Vec<(String, Map<String, Value>)>,
}

impl ScopeMigrationScan {
    pub(super) fn from_raw(raw: &Value) -> Self {
        let decks = raw
            .get("decks")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|deck| deck.is_object())
            .enumerate()
            .map(|(i, deck)| {
                (
                    deck_label(deck, i + 1),
                    moved_entries(deck.get("overrides")),
                )
            })
            .collect();
        Self {
            global: moved_entries(raw.get("global_scope")),
            decks,
        }
    }

    /// 各工作区迁移前的生效值（自身覆盖 → 全局配置 → 默认值）与现在的全局值比较，
    /// 逐波列出被统一掉的项；都相同时为 `None`。每一波只对早于它那个版本的配置生成。
    pub(super) fn note(&self, config: &Config) -> Option<LoadNote> {
        let mut parts = Vec::new();
        if older_than(&config.version, SCOPE_MIGRATION_VERSION) {
            let changes = self.moved_changes(config);
            if !changes.is_empty() {
                parts.push(format!(
                    "隐藏类热键与「隐藏时」选项改为全局设置，以下工作区原来的值已统一：{}",
                    changes.join("；")
                ));
            }
        }
        if older_than(&config.version, GESTURE_MIGRATION_VERSION) {
            let changes = self.gesture_changes(config);
            if !changes.is_empty() {
                parts.push(format!(
                    "鼠标与四角的手势改为全局设置，以下工作区原来的设置已统一：{}",
                    changes.join("；")
                ));
            }
            let closed = self.closed_channels();
            if !closed.is_empty() {
                parts.push(format!(
                    "以下工作区原来没开这类手势，已改为关掉对应的通道开关，行为不变：{}",
                    closed.join("；")
                ));
            }
        }
        (!parts.is_empty()).then(|| LoadNote::ScopeMigrated(parts.join("。")))
    }

    /// 隐藏类热键与「隐藏时」选项：逐项列出与新全局值不同的。
    fn moved_changes(&self, config: &Config) -> Vec<String> {
        let current = moved_values(&config.hotkey, &config.setting);
        let mut changes = Vec::new();
        for (label, overrides) in &self.decks {
            let layers = [overrides, &self.global];
            let mut old_hotkey: Hotkey = resolve_layers(&MOVED_HOTKEY_KEYS, &layers);
            old_hotkey.normalize();
            let old_setting: Setting = resolve_layers(&MOVED_SETTING_KEYS, &layers);
            for ((key, old), (_, new)) in
                moved_values(&old_hotkey, &old_setting).iter().zip(&current)
            {
                if old != new {
                    changes.push(format!("「{label}」{key}：{} → {}", show(old), show(new)));
                }
            }
        }
        changes
    }

    /// 迁移为关闭通道的工作区，逐个列出关掉的是哪个通道。
    fn closed_channels(&self) -> Vec<String> {
        let mut items = Vec::new();
        for (label, overrides) in &self.decks {
            let mut channels = Vec::new();
            if mouse_channel_off(overrides) {
                channels.push("鼠标按键隐藏");
            }
            if corners_channel_off(overrides, &self.global) {
                channels.push("移动到屏幕四角隐藏");
            }
            if !channels.is_empty() {
                items.push(format!("「{label}」{}", channels.join("、")));
            }
        }
        items
    }

    /// 手势定义：逐个工作区列出被统一掉的那几项；已迁移为关闭通道的不算。
    fn gesture_changes(&self, config: &Config) -> Vec<String> {
        let new = &config.setting;
        let mut changes = Vec::new();
        for (label, overrides) in &self.decks {
            let old: Setting = resolve_layers(&MOVED_GESTURE_KEYS, &[overrides, &self.global]);
            let mut items = Vec::new();
            if !mouse_channel_off(overrides) && old.mouse != new.mouse {
                items.push("鼠标按键隐藏");
            }
            if !corners_channel_off(overrides, &self.global) {
                if corners_of(&old) != corners_of(new) {
                    items.push("移动到屏幕四角隐藏");
                }
                if old.corner_fast_only != new.corner_fast_only {
                    items.push("仅快速移动触发");
                }
                if old.allow_move_restore != new.allow_move_restore {
                    items.push("角落恢复");
                }
            }
            if !items.is_empty() {
                changes.push(format!("「{label}」{}", items.join("、")));
            }
        }
        changes
    }
}

/// 手势改为全局时的迁移：顶层手势补成启用工作区迁移前的生效值，原先把鼠标按键全关、
/// 或四角全关的工作区改为关掉对应通道，行为不变。就地改原始 JSON，幂等。
pub(super) fn migrate_gesture_channels(raw: &mut Value) {
    // 没有 version 的配置按当前版本处理，不迁移。
    let stale = raw
        .get("version")
        .and_then(Value::as_str)
        .is_some_and(|v| older_than(v, GESTURE_MIGRATION_VERSION));
    if !stale {
        return;
    }
    let global = moved_entries(raw.get("global_scope"));
    seed_top_gestures(raw, &global);
    for deck in raw
        .get_mut("decks")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        let overrides = moved_entries(deck.get("overrides"));
        let channels = [
            ("mouse_enabled", mouse_channel_off(&overrides)),
            ("corners_enabled", corners_channel_off(&overrides, &global)),
        ];
        let Some(target) = deck.get_mut("overrides").and_then(Value::as_object_mut) else {
            continue;
        };
        for (key, closed) in channels {
            if closed {
                target.insert(key.to_string(), Value::Bool(false));
            }
        }
    }
}

/// 把顶层手势补成启用工作区迁移前的生效值：作用域里有的照搬，作用域里没有而顶层也缺的
/// 取默认值，顶层已有而作用域里没有的保持原样。没有工作区的旧格式不动，它的全局配置取自顶层。
fn seed_top_gestures(raw: &mut Value, global: &Map<String, Value>) {
    let Some(overrides) = active_deck_overrides(raw) else {
        return;
    };
    let resolved = serde_json::to_value(resolve_layers::<Setting>(
        &MOVED_GESTURE_KEYS,
        &[&overrides, global],
    ))
    .unwrap_or_default();
    let Some(root) = raw.as_object_mut() else {
        return;
    };
    let section = root
        .entry("setting")
        .or_insert_with(|| serde_json::to_value(Setting::default()).unwrap_or_default());
    let Some(setting) = section.as_object_mut() else {
        return;
    };
    for key in MOVED_GESTURE_KEYS {
        let in_scope = overrides.contains_key(key) || global.contains_key(key);
        if !in_scope && setting.contains_key(key) {
            continue;
        }
        if let Some(value) = resolved.get(key) {
            setting.insert(key.to_string(), value.clone());
        }
    }
}

/// 启用工作区 `overrides` 里的移出字段；`active_deck` 指不到时取 `order` 最小的那个，
/// 与工作区归一的回落一致。没有工作区时为 `None`。
fn active_deck_overrides(raw: &Value) -> Option<Map<String, Value>> {
    let decks: Vec<&Value> = raw
        .get("decks")
        .and_then(Value::as_array)?
        .iter()
        .filter(|deck| deck.is_object())
        .collect();
    let active = raw.get("active_deck").and_then(Value::as_str);
    let deck = decks
        .iter()
        .find(|deck| deck.get("id").and_then(Value::as_str) == active)
        .or_else(|| {
            decks
                .iter()
                .min_by_key(|deck| deck.get("order").and_then(Value::as_i64).unwrap_or(0))
        })?;
    Some(moved_entries(deck.get("overrides")))
}

/// 这个工作区原先是不是把鼠标按键全关了：整块覆盖过 `mouse`，且其中没有启用的键。
fn mouse_channel_off(overrides: &Map<String, Value>) -> bool {
    overrides.get("mouse").is_some_and(Value::is_object)
        && !resolve_layers::<Setting>(&["mouse"], &[overrides])
            .mouse
            .any_enabled()
}

/// 这个工作区原先是不是把四角全关了：覆盖过任一个角，且生效值里一个角都没开。
fn corners_channel_off(overrides: &Map<String, Value>, global: &Map<String, Value>) -> bool {
    CORNER_KEYS.iter().any(|key| overrides.contains_key(*key))
        && corners_of(&resolve_layers(&CORNER_KEYS, &[overrides, global])) == [false; 4]
}

/// 四个角的开关，顺序同 [`CORNER_KEYS`]。
fn corners_of(setting: &Setting) -> [bool; 4] {
    [
        setting.top_left_hide,
        setting.top_right_hide,
        setting.bottom_left_hide,
        setting.bottom_right_hide,
    ]
}

/// 取出对象里的移出字段，`null` 视为缺失；不是对象时为空。
fn moved_entries(section: Option<&Value>) -> Map<String, Value> {
    let Some(section) = section.and_then(Value::as_object) else {
        return Map::new();
    };
    MOVED_HOTKEY_KEYS
        .iter()
        .chain(&MOVED_SETTING_KEYS)
        .chain(&MOVED_GESTURE_KEYS)
        .filter_map(|key| {
            let value = section.get(*key).filter(|v| !v.is_null())?;
            Some((key.to_string(), value.clone()))
        })
        .collect()
}

/// 逐键取第一层里类型相符的值，都没有时回落 `T` 的默认值（即工作区级字段的默认值，
/// 与缺整节时的回落一致）。
fn resolve_layers<T: DeserializeOwned + Serialize + Default>(
    keys: &[&str],
    layers: &[&Map<String, Value>],
) -> T {
    let fallback = serde_json::to_value(T::default()).unwrap_or_default();
    let mut picked: Map<String, Value> = keys
        .iter()
        .filter_map(|key| Some((key.to_string(), fallback.get(*key)?.clone())))
        .collect();
    for key in keys {
        let found = layers
            .iter()
            .filter_map(|layer| layer.get(*key))
            .find(|value| fits::<T>(key, value));
        if let Some(value) = found {
            picked.insert(key.to_string(), value.clone());
        }
    }
    serde_json::from_value(Value::Object(picked)).unwrap_or_default()
}

/// 单个键的值能否按 `T` 里同名字段的类型读入。
fn fits<T: DeserializeOwned>(key: &str, value: &Value) -> bool {
    let mut probe = Map::new();
    probe.insert(key.to_string(), value.clone());
    serde_json::from_value::<T>(Value::Object(probe)).is_ok()
}

/// 移出字段的取值，键写成 `hotkey.xxx` / `setting.xxx`。
fn moved_values(hotkey: &Hotkey, setting: &Setting) -> Vec<(String, Value)> {
    let mut values = Vec::new();
    for (group, section, keys) in [
        (
            "hotkey",
            serde_json::to_value(hotkey),
            &MOVED_HOTKEY_KEYS[..],
        ),
        (
            "setting",
            serde_json::to_value(setting),
            &MOVED_SETTING_KEYS[..],
        ),
    ] {
        let section = section.unwrap_or_default();
        for key in keys {
            let value = section.get(*key).cloned().unwrap_or_default();
            values.push((format!("{group}.{key}"), value));
        }
    }
    values
}

/// 迁移说明里的取值写法。
fn show(value: &Value) -> String {
    match value {
        Value::Bool(true) => "开".to_string(),
        Value::Bool(false) => "关".to_string(),
        Value::String(s) if s.is_empty() => "未设置".to_string(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// 工作区在迁移说明里的称呼：名称，其次 id，都没有时用它在文件中的次序。
fn deck_label(deck: &Value, position: usize) -> String {
    let text = |key: &str| {
        deck.get(key)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    text("name")
        .or_else(|| text("id"))
        .unwrap_or_else(|| format!("#{position}"))
}

/// 把 `v?X.Y.Z.W` 形式的 schema 版本解析为可比较的数段；无法解析时返回 `None`。
pub(super) fn parse_schema_version(value: &str) -> Option<Vec<u64>> {
    let body = value.trim().trim_start_matches(['v', 'V']);
    if body.is_empty() {
        return None;
    }
    body.split('.').map(|p| p.parse::<u64>().ok()).collect()
}

/// 隐藏类热键与「隐藏时」选项移出工作区级时的 schema 版本；更早的配置才需要迁移说明。
const SCOPE_MIGRATION_VERSION: &str = "v3.3.1.0";
/// 鼠标与四角的手势移出工作区级时的 schema 版本。
const GESTURE_MIGRATION_VERSION: &str = "v3.3.2.0";

/// 文件的 schema 版本是否早于某一次迁移；任一方解析失败时为 false。
fn older_than(file_version: &str, migration: &str) -> bool {
    compare_schema(file_version, migration) == Some(Ordering::Less)
}

/// 两个 schema 版本的先后；任一方解析失败时为 `None`。比较时短的一方按 0 补齐。
fn compare_schema(a: &str, b: &str) -> Option<Ordering> {
    let (mut a, mut b) = (parse_schema_version(a)?, parse_schema_version(b)?);
    let len = a.len().max(b.len());
    a.resize(len, 0);
    b.resize(len, 0);
    Some(a.cmp(&b))
}

/// 文件里的 schema 版本是否高于本程序支持的版本；任一方解析失败都返回 false。
pub(super) fn is_newer_schema(file_version: &str) -> bool {
    compare_schema(file_version, APP_CONFIG_VERSION) == Some(Ordering::Greater)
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
