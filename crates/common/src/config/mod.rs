//! 配置的内存表示与读写。
//!
//! 按主题分成几块：[`hotkey`] 触发方式、[`tray`] 托盘外观、[`setting`] 通用设置、
//! [`deck`] 工作区级配置、[`store`] 文件读写与迁移。本模块只放顶层的 [`Config`]
//! 与它的归一化规则，并把各块的公开项重新导出，对外仍是一个 `config::` 命名空间。

pub mod deck;
pub mod guard;
pub mod hotkey;
pub mod onboarding;
pub mod setting;
pub mod store;
pub mod tray;

pub use deck::{DeckOverrides, DeckScope};
pub use guard::{
    GUARD_MAX_KEYS, GUARD_METHOD_KEYS, GUARD_METHOD_TEXT, GUARD_METHODS, GUARD_MIN_KEYS, Guard,
};
pub use hotkey::{
    DEFAULT_CLOSE_HOTKEY, DEFAULT_HIDE_HOTKEY, DEFAULT_MULTI_CLICK_MS, Hotkey, MAX_CLICKS,
    MAX_MULTI_CLICK_MS, MIN_MULTI_CLICK_MS, MouseButton, MouseSetting,
};
pub use onboarding::{ONBOARDING_FRESH, ONBOARDING_UPGRADE, ONBOARDING_VERSION, Onboarding};
pub use setting::{
    DEFAULT_AUTO_HIDE_TIME, DEFAULT_DECK_ID, DEFAULT_LOG_LEVEL, DEFAULT_LOG_RETENTION_DAYS,
    LOG_LEVEL_DEBUG, LOG_LEVEL_ERROR, LOG_LEVEL_INFO, LOG_LEVEL_WARN, LOG_LEVELS,
    MAX_AUTO_HIDE_TIME, MIN_AUTO_HIDE_TIME, Notifications, POWER_SCOPE_IMAGE, POWER_SCOPE_SELF,
    POWER_SCOPE_TREE, POWER_SCOPES, Setting, Verhub, normalize_log_level, normalize_power_scope,
};
pub use store::{ConfigError, LoadNote, ScopeMigration};

/// 从 v3.2.0 迁移来的窗口组的 id。
pub const LEGACY_SET_ID: &str = "set-legacy";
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
    ScopeMigrationScan, backup_newer_schema, is_newer_schema, lift_mouse_mechanics,
    quarantine_corrupt, seed_global_scope, strip_nulls, tmp_path,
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
    /// 窗口组列表：各自独立地显示或隐藏一组窗口，不参与工作区切换，也没有「当前」之分。
    /// 结构与工作区相同（规则、热键、覆盖项、次序），热键的含义是「显示 / 隐藏这一组」。
    /// id 与 `decks` 共用一个命名空间，[`Config::normalize`] 保证两边不撞。
    #[serde(default)]
    pub sets: Vec<Deck>,
    /// 常驻窗口：在所有工作区都显示，切换工作区不藏它们，也不会临时归入哪个工作区。
    /// 只管切换；隐藏热键与窗口组照常作用于它们。
    #[serde(default)]
    pub pinned_windows: Vec<WindowRule>,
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
    /// 新手引导待办，见 [`Onboarding`]。文件里没有这个键视为已走完。
    #[serde(default = "Onboarding::done")]
    pub onboarding: Onboarding,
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
            sets: Vec::new(),
            pinned_windows: Vec::new(),
            active_deck: DEFAULT_DECK_ID.to_string(),
            global_scope: DeckScope::default(),
            whitelist: Some(default_whitelist()),
            hide_binding: Vec::new(),
            onboarding: Onboarding::default(),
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
        lift_mouse_mechanics(&mut value);
        seed_global_scope(&mut value);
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
        self.onboarding.normalize();
        self.normalize_decks();
    }

    /// 工作区归一：旧配置迁移出默认工作区，保证 id 非空唯一、`active_deck` 有效，
    /// 并以工作区的规则为准回写顶层。幂等。
    fn normalize_decks(&mut self) {
        // v3.2.0 迁移：顶层设置作为全局配置（旧的扁平鼠标开关已由 `Setting::normalize` 并进
        // `mouse`，手势随之进入全局配置）。旧版那一组绑定的用法是「按一下藏、再按一下出来」，
        // 正是窗口组，所以规则收进一个跟随主隐藏的窗口组，隐藏热键、鼠标、角落、空闲照旧藏它；
        // 它自己的手势全关（见 [`Config::normalize_group_gestures`]），免得与主隐藏各藏各的。
        // 默认工作区留空，也不收新窗口，免得升级后一切换就有窗口跟着消失。
        if self.decks.is_empty() {
            self.global_scope = DeckScope::capture(&self.setting);
            self.decks.push(Deck {
                id: DEFAULT_DECK_ID.to_string(),
                adopt_new_windows: false,
                ..Deck::default()
            });
            self.active_deck = DEFAULT_DECK_ID.to_string();
            if !self.window_rules.is_empty() || !self.process_rules.is_empty() {
                self.sets.push(Deck {
                    id: LEGACY_SET_ID.to_string(),
                    window_rules: std::mem::take(&mut self.window_rules),
                    process_rules: std::mem::take(&mut self.process_rules),
                    follow_main_hide: true,
                    ..Deck::default()
                });
            }
            // 没有工作区的文件要么是全新的，要么来自 v3.2.0：有旧绑定的走升级引导。
            self.onboarding.pending = if self.sets.iter().any(|s| s.id == LEGACY_SET_ID) {
                ONBOARDING_UPGRADE
            } else {
                ONBOARDING_FRESH
            }
            .to_string();
        }
        // id 缺失或重复时补发；顺序稳定，不受既有 id 影响。
        // 工作区与窗口组共用一个命名空间：界面按 id 找要编辑的那一组，不能撞。
        let mut seen = std::collections::HashSet::new();
        repair_ids(&mut self.decks, "deck", &mut seen);
        repair_ids(&mut self.sets, "set", &mut seen);

        // 按 order 排好并重排成 0,1,2…；文件里的空隙与重复到此为止。
        // 排序稳定，order 相同的保持原有先后。两种组各排各的。
        renumber(&mut self.decks);
        renumber(&mut self.sets);
        // 窗口组只管自己绑定的窗口，不捎带前台窗口，这一项对它没有意义；托盘图标与配置窗口
        // 随主隐藏走，窗口组也不管。窗口组也没有「启用期间」，收不了新窗口。
        // 跟随主隐藏反过来只对窗口组有意义。
        for set in &mut self.sets {
            set.overrides.hide_current = None;
            set.overrides.hide_icon_after_hide = None;
            set.overrides.hide_config_after_hide = None;
            set.adopt_new_windows = false;
        }
        for deck in &mut self.decks {
            deck.follow_main_hide = false;
        }

        // 排序之后再回落，指不到时取 order 最小的那个。
        if !self.decks.iter().any(|d| d.id == self.active_deck) {
            self.active_deck = self.decks[0].id.clone();
        }

        self.global_scope.normalize();
        self.normalize_group_gestures();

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

    /// 手势绑定的归一：覆盖项里的连击次数与空闲时长夹到合法范围；窗口组的手势一律写成
    /// 显式值——窗口组从不跟随全局配置的手势，缺的项按「关」补上，空闲时长取全局值。幂等。
    fn normalize_group_gestures(&mut self) {
        for group in self.decks.iter_mut().chain(&mut self.sets) {
            let o = &mut group.overrides;
            if let Some(mouse) = &mut o.mouse {
                mouse.normalize();
            }
            if let Some(time) = &mut o.auto_hide_time {
                *time = (*time).clamp(MIN_AUTO_HIDE_TIME, MAX_AUTO_HIDE_TIME);
            }
        }
        let idle_time = self.global_scope.auto_hide_time;
        for set in &mut self.sets {
            let o = &mut set.overrides;
            o.mouse_enabled.get_or_insert(false);
            o.mouse.get_or_insert_with(MouseSetting::all_off);
            o.corners_enabled.get_or_insert(false);
            for corner in [
                &mut o.top_left_hide,
                &mut o.top_right_hide,
                &mut o.bottom_left_hide,
                &mut o.bottom_right_hide,
            ] {
                corner.get_or_insert(false);
            }
            o.auto_hide_enabled.get_or_insert(false);
            o.auto_hide_time.get_or_insert(idle_time);
        }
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

    /// 某个工作区或窗口组实际生效的那一套配置：全局叠上它自己的覆盖项。
    pub fn effective_scope(&self, deck_id: &str) -> DeckScope {
        self.decks
            .iter()
            .chain(&self.sets)
            .find(|d| d.id == deck_id)
            .map(|d| d.overrides.resolve(&self.global_scope))
            .unwrap_or_else(|| self.global_scope.clone())
    }

    /// 主隐藏是否注定藏不到东西：启用的工作区没有绑定、不捎带前台窗口，
    /// 也没有跟随主隐藏且绑了窗口的窗口组。配置窗口自己不算。
    pub fn main_hide_unbound(&self) -> bool {
        self.window_rules.is_empty()
            && self.process_rules.is_empty()
            && !self.setting.hide_current
            && !self.sets.iter().any(|s| {
                s.follow_main_hide && !(s.window_rules.is_empty() && s.process_rules.is_empty())
            })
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

/// 补发缺失或重复的 id，形如 `{prefix}-{n}`；`seen` 跨两种组共用。
fn repair_ids(groups: &mut [Deck], prefix: &str, seen: &mut std::collections::HashSet<String>) {
    for (i, group) in groups.iter_mut().enumerate() {
        if group.id.is_empty() || !seen.insert(group.id.clone()) {
            let mut n = i;
            group.id = loop {
                let candidate = format!("{prefix}-{n}");
                if seen.insert(candidate.clone()) {
                    break candidate;
                }
                n += 1;
            };
        }
    }
}

/// 按 order 稳定排序，再重排成 0,1,2…。
fn renumber(groups: &mut [Deck]) {
    groups.sort_by_key(|d| d.order);
    for (i, group) in groups.iter_mut().enumerate() {
        group.order = i as i32;
    }
}
