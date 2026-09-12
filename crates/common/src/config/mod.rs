//! 配置的内存表示与读写。
//!
//! 按主题分成几块：[`hotkey`] 触发方式、[`tray`] 托盘外观、[`setting`] 通用设置、
//! [`deck`] 工作区级配置、[`store`] 文件读写与迁移。本模块只放顶层的 [`Config`]
//! 与它的归一化规则，并把各块的公开项重新导出，对外仍是一个 `config::` 命名空间。

pub mod deck;
pub mod hotkey;
pub mod setting;
pub mod store;
pub mod tray;

pub use deck::{DeckOverrides, DeckScope};
pub use hotkey::{
    DEFAULT_CLOSE_HOTKEY, DEFAULT_HIDE_HOTKEY, DEFAULT_MULTI_CLICK_MS, Hotkey, MAX_CLICKS,
    MAX_MULTI_CLICK_MS, MIN_MULTI_CLICK_MS, MouseButton, MouseSetting,
};
pub use setting::{
    DEFAULT_AUTO_HIDE_TIME, DEFAULT_DECK_ID, DEFAULT_LOG_LEVEL, DEFAULT_LOG_RETENTION_DAYS,
    LOG_LEVEL_DEBUG, LOG_LEVEL_ERROR, LOG_LEVEL_INFO, LOG_LEVEL_WARN, LOG_LEVELS,
    MAX_AUTO_HIDE_TIME, MIN_AUTO_HIDE_TIME, Notifications, POWER_SCOPE_IMAGE, POWER_SCOPE_SELF,
    POWER_SCOPE_TREE, POWER_SCOPES, Setting, Verhub, normalize_log_level, normalize_power_scope,
};
pub use store::{ConfigError, LoadNote, ScopeMigration};
pub use tray::{
    TRAY_ACTION_MENU, TRAY_ACTION_NONE, TRAY_ACTION_SETTINGS, TRAY_ACTION_TOGGLE, TRAY_ACTIONS,
    TRAY_STATUS_AUTO_HIDE, TRAY_STATUS_ELEVATED, TRAY_STATUS_FREEZE, TRAY_STATUS_HIDDEN,
    TRAY_STATUS_HIDE_CURRENT, TRAY_STATUS_MONITOR_PAUSED, TRAY_STATUSES, TrayBadges, TrayClicks,
    normalize_tray_action,
};

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::model::{Deck, ProcessRule, WhitelistRule, WindowInfo, WindowRule};
use store::{
    ScopeMigrationScan, backup_newer_schema, is_newer_schema, migrate_gesture_channels,
    quarantine_corrupt, strip_nulls, tmp_path,
};

/// `serde(default)` 用：布尔字段缺省为真。
pub(crate) fn default_true() -> bool {
    true
}

/// `serde(default)` 用：配置 schema 版本。
pub(crate) fn default_version() -> String {
    crate::APP_CONFIG_VERSION.to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    /// 配置 schema 版本（[`crate::APP_CONFIG_VERSION`]），结构变动时才动。
    #[serde(default = "default_version")]
    pub version: String,
    /// 上次运行过的程序版本（[`crate::APP_VERSION`]）；与之不符即「更新后首次启动」。
    #[serde(default)]
    pub app_version: String,
    /// 已废弃：仅为读得进旧文件而保留，[`Config::normalize`] 清空、不再写出。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<i64>,
    /// 已废弃，同 [`Config::history`]。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub frozen_pids: Vec<u32>,
    #[serde(default)]
    pub hotkey: Hotkey,
    #[serde(default)]
    pub setting: Setting,
    #[serde(default)]
    pub notifications: Notifications,
    #[serde(default)]
    pub verhub: Verhub,
    /// 「窗口」规则（细粒度）；恒为启用工作区规则的镜像。
    #[serde(default)]
    pub window_rules: Vec<WindowRule>,
    /// 「进程」规则（粗粒度）；恒为启用工作区规则的镜像。
    #[serde(default)]
    pub process_rules: Vec<ProcessRule>,
    /// 工作区列表；[`Config::normalize`] 保证至少含一个（默认工作区）。
    #[serde(default)]
    pub decks: Vec<Deck>,
    /// 当前启用的工作区 id；[`Config::normalize`] 保证指向 `decks` 中的有效条目。
    #[serde(default)]
    pub active_deck: String,
    /// 全局配置：各工作区未单独设置的项取这里的值。
    #[serde(default)]
    pub global_scope: DeckScope,
    /// 白名单：逐进程声明忽略隐藏 / 冻结 / 静音，见 [`Config::whitelist`]。
    /// `None` 表示文件里没有这个键，由 [`Config::normalize`] 播种默认项；
    /// 归一后恒为 `Some`。
    #[serde(default)]
    pub whitelist: Option<Vec<WhitelistRule>>,
    /// 仅用于反序列化迁移，迁移后清空、不再序列化。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hide_binding: Vec<WindowInfo>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: default_version(),
            app_version: String::new(),
            history: Vec::new(),
            frozen_pids: Vec::new(),
            hotkey: Hotkey::default(),
            setting: Setting::default(),
            notifications: Notifications::default(),
            verhub: Verhub::default(),
            window_rules: Vec::new(),
            process_rules: Vec::new(),
            decks: vec![Deck {
                id: DEFAULT_DECK_ID.to_string(),
                ..Deck::default()
            }],
            active_deck: DEFAULT_DECK_ID.to_string(),
            global_scope: DeckScope::default(),
            whitelist: Some(default_whitelist()),
            hide_binding: Vec::new(),
        }
    }
}

/// 全新配置预置的白名单：文件资源管理器（即桌面与任务栏）。这是普通条目，用户可以删掉。
/// ZoneDeck 自身的强制保护见 [`crate::matching::BUILTIN_FREEZE_GUARDS`]。
fn default_whitelist() -> Vec<WhitelistRule> {
    vec![WhitelistRule {
        process: "explorer.exe".to_string(),
        path: String::new(),
        regex: None,
        by_name: true,
        ignore_hide: true,
        ignore_freeze: true,
        ignore_mute: false,
    }]
}

impl Config {
    pub fn from_json(s: &str) -> Result<Self, ConfigError> {
        Self::from_value(serde_json::from_str(s)?)
    }

    /// 同 [`Config::from_json`]，入参为已解析的 JSON 值。反序列化前先剥离 `null`，
    /// 按「字段缺失」回落默认值。
    pub fn from_value(mut value: serde_json::Value) -> Result<Self, ConfigError> {
        strip_nulls(&mut value);
        migrate_gesture_channels(&mut value);
        let mut config: Config = serde_json::from_value(value)?;
        config.normalize();
        Ok(config)
    }

    /// 同 [`Config::from_json`]，并在反序列化前摘出移出工作区级字段的原始取值。
    fn from_json_scanned(s: &str) -> Result<(Self, ScopeMigrationScan), ConfigError> {
        let raw: serde_json::Value = serde_json::from_str(s)?;
        let scan = ScopeMigrationScan::from_raw(&raw);
        Ok((Self::from_value(raw)?, scan))
    }

    pub fn to_json(&self) -> Result<String, ConfigError> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// 无副作用的加载：解析失败回退默认值，原文件保持原样，回退原因被丢弃。
    /// 把结果作为本次生效配置时应改用 [`Config::load_reporting`]。
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        match std::fs::read_to_string(path) {
            Ok(s) => Ok(Self::from_json(&s).unwrap_or_default()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(ConfigError::io(path, e)),
        }
    }

    /// 同 [`Config::load`]，但额外报告加载异常与迁移说明，见 [`LoadNote`]；
    /// 同时出现时以 `Corrupt`、`NewerSchema` 为准。返回 `(配置, 说明)`，一切正常时第二项为 `None`。
    pub fn load_reporting(path: &Path) -> Result<(Self, Option<LoadNote>), ConfigError> {
        match std::fs::read_to_string(path) {
            Ok(s) => match Self::from_json_scanned(&s) {
                Ok((config, scan)) => {
                    let note = if is_newer_schema(&config.version) {
                        Some(LoadNote::NewerSchema(backup_newer_schema(
                            path,
                            &config.version,
                        )))
                    } else {
                        scan.note(&config)
                    };
                    Ok((config, note))
                }
                Err(e) => Ok((
                    Config::default(),
                    Some(LoadNote::Corrupt(quarantine_corrupt(path, &e))),
                )),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok((Config::default(), None)),
            Err(e) => Err(ConfigError::io(path, e)),
        }
    }

    /// 迁移旧版扁平绑定 `hide_binding` 为「窗口」精确规则。幂等。
    pub fn normalize(&mut self) {
        if self.window_rules.is_empty() && !self.hide_binding.is_empty() {
            self.window_rules = self
                .hide_binding
                .iter()
                .map(WindowRule::from_window)
                .collect();
        }
        self.hide_binding.clear();
        // 废弃字段不再写出。
        self.history.clear();
        self.frozen_pids.clear();
        // 缺这一节的配置播种默认白名单；`[]` 是用户清空的结果，不再播种。
        if self.whitelist.is_none() {
            self.whitelist = Some(default_whitelist());
        }
        self.hotkey.normalize();
        self.setting.normalize();
        self.notifications.normalize();
        self.normalize_decks();
    }

    /// 工作区归一：旧配置迁移出默认工作区，保证 id 非空唯一、`active_deck` 有效，
    /// 并以工作区的规则为准回写顶层。幂等。
    fn normalize_decks(&mut self) {
        // 旧配置迁移：顶层设置作为全局配置，规则收进不带覆盖项的默认工作区。
        if self.decks.is_empty() {
            self.global_scope = DeckScope::capture(&self.setting);
            self.decks.push(Deck {
                id: DEFAULT_DECK_ID.to_string(),
                window_rules: self.window_rules.clone(),
                process_rules: self.process_rules.clone(),
                ..Deck::default()
            });
            self.active_deck = DEFAULT_DECK_ID.to_string();
        }
        // id 缺失或重复时补发；顺序稳定，不受既有 id 影响。
        let mut seen = std::collections::HashSet::new();
        for (i, deck) in self.decks.iter_mut().enumerate() {
            if deck.id.is_empty() || !seen.insert(deck.id.clone()) {
                let mut n = i;
                deck.id = loop {
                    let candidate = format!("deck-{n}");
                    if seen.insert(candidate.clone()) {
                        break candidate;
                    }
                    n += 1;
                };
            }
        }

        // 按 order 排好并重排成 0,1,2…；文件里的空隙与重复到此为止。
        // 排序稳定，order 相同的保持原有先后。
        self.decks.sort_by_key(|d| d.order);
        for (i, deck) in self.decks.iter_mut().enumerate() {
            deck.order = i as i32;
        }

        // 排序之后再回落，指不到时取 order 最小的那个。
        if !self.decks.iter().any(|d| d.id == self.active_deck) {
            self.active_deck = self.decks[0].id.clone();
        }

        self.global_scope.normalize();

        // 顶层的工作区级字段 = 全局配置叠上启用工作区的覆盖项。
        let active = self
            .decks
            .iter()
            .find(|d| d.id == self.active_deck)
            .expect("active_deck 刚被归一为有效 id");
        let effective = active.overrides.resolve(&self.global_scope);
        let (window_rules, process_rules) =
            (active.window_rules.clone(), active.process_rules.clone());
        effective.apply(&mut self.setting);
        self.setting.normalize();
        self.window_rules = window_rules;
        self.process_rules = process_rules;
    }

    /// 把顶层工作区级字段此刻的值记回启用工作区的覆盖项，只记与生效值不同的项。
    /// 直接改了顶层工作区级字段后须调用，否则下次归一会被算回去。
    pub fn capture_active_overrides(&mut self) {
        let scope = DeckScope::capture(&self.setting);
        let effective = self.effective_scope(&self.active_deck.clone());
        let active = self.active_deck.clone();
        if let Some(deck) = self.decks.iter_mut().find(|d| d.id == active) {
            deck.overrides.merge_changes(&scope, &effective);
        }
    }

    /// 某个工作区实际生效的那一套配置：全局叠上它自己的覆盖项。
    pub fn effective_scope(&self, deck_id: &str) -> DeckScope {
        self.decks
            .iter()
            .find(|d| d.id == deck_id)
            .map(|d| d.overrides.resolve(&self.global_scope))
            .unwrap_or_else(|| self.global_scope.clone())
    }

    /// 当前生效的白名单；未归一的配置回落空表。
    pub fn whitelist(&self) -> &[WhitelistRule] {
        self.whitelist.as_deref().unwrap_or_default()
    }

    /// 写入配置：先写同目录临时文件再原子替换。
    /// `version` 一律以当前 [`crate::APP_CONFIG_VERSION`] 写出。
    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        let json = if self.version == crate::APP_CONFIG_VERSION {
            self.to_json()?
        } else {
            let mut current = self.clone();
            current.version = crate::APP_CONFIG_VERSION.to_string();
            current.to_json()?
        };
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|e| ConfigError::io(parent, e))?;
        }
        let tmp = tmp_path(path);
        std::fs::write(&tmp, json).map_err(|e| ConfigError::io(&tmp, e))?;
        std::fs::rename(&tmp, path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            ConfigError::io(path, e)
        })
    }
}
