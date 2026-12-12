//! 配置文件的读写：原子替换、schema 版本迁移、损坏隔离、作用域迁移说明。
//!
//! 三条约定：写盘先写临时文件再 rename；文件 schema 比程序新就先备份再按默认值走；
//! 解析失败的文件挪到 `.bad` 留档而不是就地覆盖。

use std::cmp::Ordering;
use std::fmt;
use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use super::Config;
use super::deck::DeckScope;
use super::hotkey::{Hotkey, MouseSetting};
use super::setting::Setting;
use crate::APP_CONFIG_VERSION;
use crate::i18n::{Lang, Msg, tf_in};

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
    /// 隐藏类热键与悬浮窗开关移出工作区级后，个别工作区原来的取值与现在的全局值不同，逐项列出。
    ScopeMigrated(ScopeMigration),
}

impl LoadNote {
    /// 供日志与界面展示的说明文本。
    pub fn message(&self) -> String {
        match self {
            LoadNote::Corrupt(s) | LoadNote::NewerSchema(s) => s.clone(),
            LoadNote::ScopeMigrated(migration) => migration.to_string(),
        }
    }
}

/// 作用域迁移的明细：记下被统一的项，正文在展示时按语言生成。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScopeMigration {
    /// 隐藏类热键与悬浮窗开关里被统一的项。
    fields: Vec<FieldChange>,
}

/// 某个工作区里一个字段迁移前后的取值。
#[derive(Debug, Clone, PartialEq, Eq)]
struct FieldChange {
    deck: String,
    field: String,
    old: Value,
    new: Value,
}

/// 迁移说明里并列项之间的标点。
const fn separator(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "; ",
        _ => "；",
    }
}

impl ScopeMigration {
    /// 是否有工作区原来的隐藏类热键或悬浮窗开关被统一成了全局的值。
    pub fn has_moved_fields(&self) -> bool {
        !self.fields.is_empty()
    }

    /// 指定语言下的逐项明细。
    pub fn text(&self, lang: Lang) -> String {
        if self.fields.is_empty() {
            return String::new();
        }
        let items: Vec<String> = self
            .fields
            .iter()
            .map(|c| {
                tf_in(
                    lang,
                    Msg::MigrationDeckField,
                    &[
                        ("deck", &c.deck),
                        ("field", &c.field),
                        ("old", &show(&c.old, lang)),
                        ("new", &show(&c.new, lang)),
                    ],
                )
            })
            .collect();
        tf_in(
            lang,
            Msg::MigrationMovedFields,
            &[("items", &items.join(separator(lang)))],
        )
    }
}

impl fmt::Display for ScopeMigration {
    /// 按当前语言写出明细。
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text(crate::i18n::lang()))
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
/// 移出工作区级、改为全局的设置字段。「隐藏时」两项（托盘图标、配置窗口）在 v3.3.1.0
/// 一度移出，后来又回到工作区级，旧工作区的取值原样生效，不在此列。
const MOVED_SETTING_KEYS: [&str; 1] = ["show_float_window"];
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
    /// 记下被统一掉的项；都相同时为 `None`。只对早于那次迁移的配置生成。
    pub(super) fn note(&self, config: &Config) -> Option<LoadNote> {
        if !older_than(&config.version, SCOPE_MIGRATION_VERSION) {
            return None;
        }
        let migration = ScopeMigration {
            fields: self.moved_changes(config),
        };
        migration
            .has_moved_fields()
            .then_some(LoadNote::ScopeMigrated(migration))
    }

    /// 隐藏类热键与悬浮窗开关：逐项列出与新全局值不同的。
    fn moved_changes(&self, config: &Config) -> Vec<FieldChange> {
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
                    changes.push(FieldChange {
                        deck: label.clone(),
                        field: key.clone(),
                        old: old.clone(),
                        new: new.clone(),
                    });
                }
            }
        }
        changes
    }
}

/// 连击判定窗口与按键恢复是全局的，放在 `setting` 顶层；更早的开发版把它们写在
/// `setting.mouse` 里。顶层没有时从那里提上来。就地改原始 JSON，幂等。
pub(super) fn lift_mouse_mechanics(raw: &mut Value) {
    let Some(setting) = raw.get_mut("setting").and_then(Value::as_object_mut) else {
        return;
    };
    let Some(mouse) = setting.get("mouse").and_then(Value::as_object) else {
        return;
    };
    let lifted: Vec<(String, Value)> = MOUSE_MECHANICS_KEYS
        .iter()
        .filter(|key| !setting.contains_key(**key))
        .filter_map(|key| Some((key.to_string(), mouse.get(*key)?.clone())))
        .collect();
    setting.extend(lifted);
}

/// 全局的鼠标机制字段：曾在 `setting.mouse` 里。
const MOUSE_MECHANICS_KEYS: [&str; 2] = ["multi_click_ms", "allow_click_restore"];

/// 属于工作区级的手势绑定字段。
const SCOPE_GESTURE_KEYS: [&str; 5] = [
    "mouse",
    "top_left_hide",
    "top_right_hide",
    "bottom_left_hide",
    "bottom_right_hide",
];

/// 「隐藏时」两项：回到工作区级的字段。
const SCOPE_HIDING_KEYS: [&str; 2] = ["hide_icon_after_hide", "hide_config_after_hide"];

/// 开发版把手势绑定（v3.3.2）与「隐藏时」两项（v3.3.1 起）放在全局的 `setting` 里，
/// 全局配置里没有。已有工作区、而 `global_scope` 缺这些键时，用 `setting` 里的值补上，
/// 用户原来的取值照旧生效。读不进来的值不搬。两处都没有鼠标按键时补「全关」，同 `setting`
/// 缺这一节时的含义，而不是全局配置默认的中键双击；「隐藏时」两项同理按 `setting` 缺键时
/// 的读法补。就地改原始 JSON，幂等。没有工作区的旧格式不动，它的全局配置取自顶层。
pub(super) fn seed_global_scope(raw: &mut Value) {
    let has_decks = raw
        .get("decks")
        .and_then(Value::as_array)
        .is_some_and(|decks| !decks.is_empty());
    if !has_decks {
        return;
    }
    let setting = raw
        .get("setting")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let Some(root) = raw.as_object_mut() else {
        return;
    };
    let Some(scope) = root
        .entry("global_scope")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
    else {
        return;
    };
    for key in SCOPE_GESTURE_KEYS.iter().chain(&SCOPE_HIDING_KEYS) {
        if scope.contains_key(*key) {
            continue;
        }
        if let Some(value) = setting.get(*key).filter(|v| fits::<DeckScope>(key, v)) {
            scope.insert(key.to_string(), value.clone());
        }
    }
    // `setting` 里也没有（或读不进来）的「隐藏时」项，按 `Setting` 缺键时的默认补上。
    if SCOPE_HIDING_KEYS
        .iter()
        .any(|key| !scope.contains_key(*key))
        && let Ok(fallback) = serde_json::from_value::<Setting>(Value::Object(Map::new()))
        && let Ok(Value::Object(fallback)) = serde_json::to_value(fallback)
    {
        for key in SCOPE_HIDING_KEYS {
            if !scope.contains_key(key)
                && let Some(value) = fallback.get(key)
            {
                scope.insert(key.to_string(), value.clone());
            }
        }
    }
    if !scope.contains_key("mouse")
        && let Ok(off) = serde_json::to_value(MouseSetting::all_off())
    {
        scope.insert("mouse".to_string(), off);
    }
}

/// 取出对象里的移出字段，`null` 视为缺失；不是对象时为空。
fn moved_entries(section: Option<&Value>) -> Map<String, Value> {
    let Some(section) = section.and_then(Value::as_object) else {
        return Map::new();
    };
    MOVED_HOTKEY_KEYS
        .iter()
        .chain(&MOVED_SETTING_KEYS)
        .filter_map(|key| {
            let value = section.get(*key).filter(|v| !v.is_null())?;
            Some((key.to_string(), value.clone()))
        })
        .collect()
}

/// 逐键取第一层里类型相符的值；层里都没有这个键时回落 `T` 的默认值（即工作区级字段的
/// 默认值，与缺整节时的回落一致），键在而值读不进来时按该字段的 serde 缺省处理。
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
        match found {
            Some(value) => {
                picked.insert(key.to_string(), value.clone());
            }
            None if layers.iter().any(|layer| layer.contains_key(*key)) => {
                picked.remove(*key);
            }
            None => {}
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
fn show(value: &Value, lang: Lang) -> String {
    let text = |msg: Msg| msg.text(lang).to_string();
    match value {
        Value::Bool(true) => text(Msg::MigrationValueOn),
        Value::Bool(false) => text(Msg::MigrationValueOff),
        Value::String(s) if s.is_empty() => text(Msg::MigrationValueUnset),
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

/// 隐藏类热键与悬浮窗开关移出工作区级时的 schema 版本；更早的配置才需要迁移说明。
const SCOPE_MIGRATION_VERSION: &str = "v3.3.1.0";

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
