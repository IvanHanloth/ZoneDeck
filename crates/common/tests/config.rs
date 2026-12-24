//! 配置的用例：默认值、归一化、工作区覆盖项、schema 迁移与损坏隔离。
//!
//! 只用公开 API，故放集成测试目录；文件 IO 的边角另见 `config_file_io.rs`。

use zonedeck_common::APP_CONFIG_VERSION;
use zonedeck_common::Deck;
use zonedeck_common::config::*;
use zonedeck_common::i18n::Lang;
use zonedeck_common::model::{ProcessRule, WhitelistRule, WindowInfo, WindowRule};

fn sample_json() -> &'static str {
    r#"{
        "version": "v2.1.0.0",
        "history": [111, 222],
        "frozen_pids": [4321],
        "hotkey": { "hide_hotkey": "Ctrl+Shift+H", "close_hotkey": "Win+Esc" },
        "setting": {
            "mute_after_hide": false,
            "send_before_hide": true,
            "hide_current": false,
            "click_to_hide": true,
            "hide_icon_after_hide": true,
            "freeze_after_hide": true,
            "enhanced_freeze": false,
            "show_float_window": true,
            "middle_button_hide": true,
            "side_button1_hide": false,
            "side_button2_hide": false,
            "auto_hide_enabled": true,
            "auto_hide_time": 15,
            "top_left_hide": true,
            "top_right_hide": false,
            "bottom_left_hide": false,
            "bottom_right_hide": false,
            "allow_move_restore": true
        },
        "hide_binding": [
            {"title": "微信", "hwnd": 6789, "process": "WeChat.exe", "PID": 8888, "path": "C:\\WeChat.exe"}
        ]
    }"#
}

#[test]
fn parses_full_v21_config_and_migrates_binding() {
    let c = Config::from_json(sample_json()).unwrap();
    assert_eq!(c.version, "v2.1.0.0");
    assert!(
        c.history.is_empty() && c.frozen_pids.is_empty(),
        "废弃字段读得进但归一时清空，陈旧的 hwnd / PID 不再写回"
    );
    assert_eq!(c.hotkey.hide_hotkey, "Ctrl+Shift+H");
    assert!(!c.setting.mute_after_hide);
    assert_eq!(c.setting.auto_hide_time, 15);
    assert!(c.hide_binding.is_empty(), "迁移后旧字段应清空");
    assert_eq!(c.sets[0].window_rules.len(), 1);
    assert_eq!(c.sets[0].window_rules[0].process, "WeChat.exe");
    assert_eq!(c.sets[0].window_rules[0].pid, 8888);
    assert!(
        !c.sets[0].window_rules[0].is_regex(),
        "迁移出的规则应为精确规则"
    );
}

#[test]
fn intercept_flags_default_off_for_old_configs() {
    let c =
        Config::from_json(r#"{"hotkey": {"hide_hotkey": "Ctrl+Q", "close_hotkey": "Win+Esc"}}"#)
            .unwrap();
    assert!(!c.hotkey.hide_intercept, "旧配置无此字段应默认关闭");
    assert!(!c.hotkey.close_intercept);
    assert!(!c.hotkey.hide_hook, "钩子开关同样默认关闭");
    assert!(!c.hotkey.close_hook);
    assert!(!Hotkey::default().hide_intercept, "全新配置也默认关闭");
    assert!(!Hotkey::default().close_intercept);
    assert!(!Hotkey::default().hide_hook);
    assert!(!Hotkey::default().close_hook);
}

#[test]
fn separate_hide_show_hotkeys_default_to_disabled() {
    let h = Hotkey::default();
    assert!(h.hide_only_hotkey.is_empty(), "仅隐藏热键默认置空");
    assert!(h.show_only_hotkey.is_empty(), "仅显示热键默认置空");
    assert!(h.hide_foreground_hotkey.is_empty(), "隐藏前台热键默认置空");
    assert!(!h.hide_only_intercept);
    assert!(!h.show_only_intercept);
    assert!(!h.hide_foreground_intercept);

    let c = Config::from_json(r#"{"hotkey": {"hide_hotkey": "Ctrl+Q"}}"#).unwrap();
    assert!(c.hotkey.hide_only_hotkey.is_empty(), "旧配置无此字段应置空");
    assert!(c.hotkey.show_only_hotkey.is_empty());
    assert!(c.hotkey.hide_foreground_hotkey.is_empty());
}

#[test]
fn separate_hide_show_hotkeys_round_trip() {
    let c = Config::from_json(
        r#"{"hotkey": {
            "hide_only_hotkey": "Ctrl+Alt+H",
            "show_only_hotkey": "Ctrl+Alt+S",
            "hide_foreground_hotkey": "Ctrl+Alt+F",
            "hide_foreground_intercept": true
        }}"#,
    )
    .unwrap();
    assert_eq!(c.hotkey.hide_only_hotkey, "Ctrl+Alt+H");
    assert_eq!(c.hotkey.show_only_hotkey, "Ctrl+Alt+S");
    assert_eq!(c.hotkey.hide_foreground_hotkey, "Ctrl+Alt+F");
    assert!(c.hotkey.hide_foreground_intercept);
    assert!(!c.hotkey.hide_only_intercept, "各热键的开关相互独立");

    let back = Config::from_json(&c.to_json().unwrap()).unwrap();
    assert_eq!(back.hotkey, c.hotkey, "写回后应保留");
}

#[test]
fn intercept_flags_round_trip_independently() {
    let c = Config::from_json(r#"{"hotkey": {"hide_intercept": true}}"#).unwrap();
    assert!(c.hotkey.hide_intercept);
    assert!(!c.hotkey.close_intercept, "两个开关相互独立");
    let back = Config::from_json(&c.to_json().unwrap()).unwrap();
    assert!(back.hotkey.hide_intercept, "写回后应保留");
    assert!(!back.hotkey.close_intercept);
}

#[test]
fn legacy_intercept_flag_migrates_to_the_hook_switch() {
    let c = Config::from_json(
        r#"{"hotkey": {"hide_intercept": true, "hide_foreground_intercept": true}}"#,
    )
    .unwrap();
    assert!(c.hotkey.hide_hook, "旧版「不传递」本来就是走钩子且吞键");
    assert!(c.hotkey.hide_intercept);
    assert!(c.hotkey.hide_foreground_hook);
    assert!(!c.hotkey.close_hook, "没开的热键不受影响");
    assert!(!c.hotkey.close_intercept);

    let back = Config::from_json(&c.to_json().unwrap()).unwrap();
    assert_eq!(back.hotkey, c.hotkey, "迁移幂等");
}

#[test]
fn the_hook_switch_works_without_swallowing() {
    let c = Config::from_json(r#"{"hotkey": {"hide_hook": true}}"#).unwrap();
    assert!(c.hotkey.hide_hook);
    assert!(!c.hotkey.hide_intercept, "走钩子不代表要吞掉按键");

    let back = Config::from_json(&c.to_json().unwrap()).unwrap();
    assert!(back.hotkey.hide_hook, "写回后应保留");
    assert!(!back.hotkey.hide_intercept);
}

#[test]
fn swallowing_always_implies_hooking() {
    let mut h = Hotkey {
        show_only_intercept: true,
        ..Hotkey::default()
    };
    h.normalize();
    assert!(h.show_only_hook, "「不传递」只有键盘钩子做得到");
    assert!(!h.hide_hook, "其余热键不受影响");
}

#[test]
fn legacy_mouse_flags_migrate_to_single_click_triggers() {
    let c = Config::from_json(
        r#"{"setting": {"middle_button_hide": true, "side_button2_hide": true}}"#,
    )
    .unwrap();
    assert!(c.setting.mouse.middle.enabled);
    assert!(c.setting.mouse.side2.enabled);
    assert!(!c.setting.mouse.side1.enabled);
    assert_eq!(c.setting.mouse.middle.clicks, 1, "旧开关迁移为单击");
    assert!(c.setting.mouse.middle.modifiers.is_empty());
    assert!(!c.setting.middle_button_hide, "迁移后旧字段清零");

    let json = c.to_json().unwrap();
    assert!(
        !json.contains("middle_button_hide"),
        "旧字段不应写回: {json}"
    );
}

#[test]
fn explicit_mouse_block_wins_over_legacy_flags() {
    let c = Config::from_json(
        r#"{"setting": {
            "middle_button_hide": true,
            "mouse": {"left": {"enabled": true, "clicks": 3, "modifiers": "Ctrl"}}
        }}"#,
    )
    .unwrap();
    assert!(c.setting.mouse.left.enabled);
    assert_eq!(c.setting.mouse.left.clicks, 3);
    assert_eq!(c.setting.mouse.left.modifiers, "Ctrl");
    assert!(!c.setting.mouse.middle.enabled, "旧开关不应再迁移");
}

#[test]
fn clicks_and_multi_click_window_are_clamped() {
    let c = Config::from_json(
        r#"{"setting": {"mouse": {
            "left": {"enabled": true, "clicks": 9},
            "right": {"enabled": true, "clicks": 0},
            "multi_click_ms": 5000
        }}}"#,
    )
    .unwrap();
    assert_eq!(c.setting.mouse.left.clicks, MAX_CLICKS);
    assert_eq!(c.setting.mouse.right.clicks, 1);
    assert_eq!(
        c.setting.multi_click_ms, MAX_MULTI_CLICK_MS,
        "旧位置（mouse 里）的连击窗口提到 setting 顶层后照样夹到范围内"
    );
}

#[test]
fn fresh_install_enables_middle_button_double_click() {
    let m = Config::default().setting.mouse;
    assert!(m.middle.enabled, "全新安装默认开中键");
    assert_eq!(m.middle.clicks, 2, "全新安装默认中键双击");
    assert!(m.middle.modifiers.is_empty());
    let s = Config::default().setting;
    assert!(s.allow_click_restore, "默认允许再按一次恢复");
    assert_eq!(s.multi_click_ms, DEFAULT_MULTI_CLICK_MS);
    assert_eq!(DEFAULT_MULTI_CLICK_MS, 350);
    assert!(
        !m.left.enabled && !m.right.enabled && !m.side1.enabled && !m.side2.enabled,
        "其余四颗键默认关闭"
    );
    assert!(
        [&m.left, &m.right, &m.side1, &m.side2]
            .iter()
            .all(|b| b.clicks == 1 && b.modifiers.is_empty())
    );
}

#[test]
fn old_config_without_mouse_section_stays_all_off() {
    let c = Config::from_json(r#"{"setting": {"mute_after_hide": true}}"#).unwrap();
    assert!(!c.setting.mouse.any_enabled(), "老配置不该被塞进默认的中键");
    assert!(c.setting.allow_click_restore);
}

#[test]
fn corner_fast_only_defaults_on() {
    assert!(Setting::default().corner_fast_only);
    let c = Config::from_json(r#"{"setting": {"corner_fast_only": false}}"#).unwrap();
    assert!(!c.setting.corner_fast_only);
}

#[test]
fn missing_setting_keys_use_defaults() {
    let c = Config::from_json(r#"{"setting": {}}"#).unwrap();
    assert!(c.setting.mute_after_hide);
    assert!(c.setting.hide_current);
    assert!(c.setting.tray_enabled, "托盘图标默认显示");
    assert!(!c.setting.freeze_after_hide);
    assert_eq!(
        c.setting.power_scope, POWER_SCOPE_SELF,
        "作用范围默认只管自己"
    );
    assert!(!c.setting.minimize_before_hide, "隐藏前先最小化默认关闭");
    assert!(!c.setting.trim_memory_after_freeze, "降低内存占用默认关闭");
    assert_eq!(c.setting.auto_hide_time, 5);
    assert_eq!(c.setting.log_retention_days, 7, "日志保留天数默认 7");
    assert_eq!(c.setting.log_level, "warn", "日志等级默认只记警告及以上");
    assert!(!c.setting.autostart_admin, "自启默认普通权限");
}

/// 数字输入框被清空时会提交 `null`，不应导致整份配置保存失败。
#[test]
fn null_numeric_fields_fall_back_to_defaults() {
    let c = Config::from_json(
        r#"{"setting": {
            "auto_hide_time": null,
            "log_retention_days": null,
            "mouse": {
                "multi_click_ms": null,
                "left": {"enabled": true, "clicks": null}
            }
        }}"#,
    )
    .unwrap();
    assert_eq!(c.setting.auto_hide_time, DEFAULT_AUTO_HIDE_TIME);
    assert_eq!(c.setting.log_retention_days, DEFAULT_LOG_RETENTION_DAYS);
    assert_eq!(c.setting.multi_click_ms, DEFAULT_MULTI_CLICK_MS);
    assert_eq!(c.setting.mouse.left.clicks, 1);
    assert!(c.setting.mouse.left.enabled, "同级字段不受影响");
}

/// 覆盖全部会写入文件的字段（含规则数组元素）的完整样例。
fn full_sample_config() -> Config {
    let w = WindowInfo::new("窗口", 42, "app.exe", 100, "D:\\app.exe");
    Config {
        history: vec![111],
        frozen_pids: vec![222],
        window_rules: vec![WindowRule::from_window(&w), WindowRule::from_regex("^a.*")],
        process_rules: vec![
            ProcessRule::from_window(&w),
            ProcessRule::from_regex(".*\\.exe$"),
        ],
        whitelist: Some(vec![
            WhitelistRule::from_window(&w),
            WhitelistRule::from_regex("^b.*"),
        ]),
        ..Config::default()
    }
}

/// 收集 JSON 中的全部路径（对象键与数组下标，含中间节点）。
fn collect_paths(value: &serde_json::Value, prefix: &str, out: &mut Vec<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                let path = format!("{prefix}/{k}");
                out.push(path.clone());
                collect_paths(v, &path, out);
            }
        }
        serde_json::Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                let path = format!("{prefix}/{i}");
                out.push(path.clone());
                collect_paths(v, &path, out);
            }
        }
        _ => {}
    }
}

fn set_null(value: &mut serde_json::Value, path: &str) {
    let mut cur = value;
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    for (i, part) in parts.iter().enumerate() {
        let last = i == parts.len() - 1;
        match cur {
            serde_json::Value::Object(map) => {
                let v = map.get_mut(*part).unwrap();
                if last {
                    *v = serde_json::Value::Null;
                    return;
                }
                cur = v;
            }
            serde_json::Value::Array(items) => {
                let v = &mut items[part.parse::<usize>().unwrap()];
                if last {
                    *v = serde_json::Value::Null;
                    return;
                }
                cur = v;
            }
            _ => unreachable!("路径中间节点必须是对象或数组: {path}"),
        }
    }
}

/// 配置里任意字段为 `null` 时读取与保存都不得失败。
#[test]
fn any_field_set_to_null_still_parses() {
    let base: serde_json::Value =
        serde_json::from_str(&full_sample_config().to_json().unwrap()).unwrap();
    let mut paths = Vec::new();
    collect_paths(&base, "", &mut paths);
    assert!(paths.len() > 60, "样例应覆盖全部字段，当前 {}", paths.len());
    for path in paths {
        let mut v = base.clone();
        set_null(&mut v, &path);
        let r = Config::from_json(&v.to_string());
        assert!(r.is_ok(), "字段 {path} 为 null 时解析失败: {r:?}");
    }
}

/// 整份配置为 `null` 或非对象时按损坏处理。
#[test]
fn top_level_null_is_still_an_error() {
    assert!(Config::from_json("null").is_err());
}

/// [`Config::from_value`] 与 [`Config::from_json`] 行为一致。
#[test]
fn from_value_strips_nulls_like_from_json() {
    let v = serde_json::json!({"setting": {"auto_hide_time": null}});
    let c = Config::from_value(v).unwrap();
    assert_eq!(c.setting.auto_hide_time, DEFAULT_AUTO_HIDE_TIME);
}

/// 数组里的 `null` 元素直接丢弃，其余元素保留。
#[test]
fn null_array_elements_are_dropped() {
    let c = Config::from_json(
        r#"{"process_rules": [null, {"path": "C:\\a.exe"}, null, {"path": "C:\\b.exe"}]}"#,
    )
    .unwrap();
    let paths: Vec<&str> = c.sets[0]
        .process_rules
        .iter()
        .map(|r| r.path.as_str())
        .collect();
    assert_eq!(paths, vec!["C:\\a.exe", "C:\\b.exe"]);
}

#[test]
fn log_level_round_trips_and_normalizes() {
    assert_eq!(Setting::default().log_level, LOG_LEVEL_WARN);

    let c = Config::from_json(r#"{"setting": {"log_level": "debug"}}"#).unwrap();
    assert_eq!(c.setting.log_level, LOG_LEVEL_DEBUG);
    let back = Config::from_json(&c.to_json().unwrap()).unwrap();
    assert_eq!(back.setting.log_level, LOG_LEVEL_DEBUG, "写回后应保留");

    assert_eq!(
        normalize_log_level(" INFO "),
        LOG_LEVEL_INFO,
        "忽略大小写与空白"
    );
    assert_eq!(
        normalize_log_level("warning"),
        LOG_LEVEL_WARN,
        "兼容 warning"
    );
    assert_eq!(
        normalize_log_level("verbose"),
        DEFAULT_LOG_LEVEL,
        "未知等级回落默认值"
    );
    let c = Config::from_json(r#"{"setting": {"log_level": "verbose"}}"#).unwrap();
    assert_eq!(c.setting.log_level, DEFAULT_LOG_LEVEL);
}

#[test]
fn tray_badges_default_bindings() {
    let d = TrayBadges::default();
    assert_eq!(
        d.red, TRAY_STATUS_HIDDEN,
        "红色默认绑定「存在隐藏中的窗口」"
    );
    assert_eq!(
        d.green, TRAY_STATUS_AUTO_HIDE,
        "绿色默认绑定「启用了自动隐藏」"
    );
    assert_eq!(
        d.yellow, TRAY_STATUS_HIDE_CURRENT,
        "黄色默认绑定「同时隐藏当前窗口」"
    );
    assert_eq!(d.blue, TRAY_STATUS_FREEZE, "蓝色默认绑定「启用了进程冻结」");
    assert!(Setting::default().tray_show_tooltip, "悬浮名称默认显示");
}

#[test]
fn tray_badges_round_trip_including_empty() {
    let c = Config::from_json(
        r#"{"setting": {"tray_badges": {"red": "", "green": "freeze"}, "tray_show_tooltip": false}}"#,
    )
    .unwrap();
    assert_eq!(c.setting.tray_badges.red, "", "置空表示不显示该颜色");
    assert_eq!(c.setting.tray_badges.green, TRAY_STATUS_FREEZE);
    assert_eq!(
        c.setting.tray_badges.yellow, TRAY_STATUS_HIDE_CURRENT,
        "缺失的颜色用默认绑定"
    );
    assert!(!c.setting.tray_show_tooltip);
    let back = Config::from_json(&c.to_json().unwrap()).unwrap();
    assert_eq!(
        back.setting.tray_badges, c.setting.tray_badges,
        "写回后应保留"
    );
    assert!(!back.setting.tray_show_tooltip, "写回后应保留");
}

#[test]
fn tray_badges_unknown_status_normalizes_to_empty() {
    let c =
        Config::from_json(r#"{"setting": {"tray_badges": {"red": "no_such_status"}}}"#).unwrap();
    assert_eq!(c.setting.tray_badges.red, "", "未知状态源应归一为置空");
    assert_eq!(
        c.setting.tray_badges.blue, TRAY_STATUS_FREEZE,
        "其余颜色不受影响"
    );
}

#[test]
fn tray_clicks_default_bindings() {
    let d = TrayClicks::default();
    assert_eq!(d.left, TRAY_ACTION_TOGGLE, "单击默认切换隐藏");
    assert_eq!(d.double, TRAY_ACTION_SETTINGS, "双击默认开配置界面");
    assert_eq!(d.right, TRAY_ACTION_MENU, "右键默认出菜单");
    assert!(Setting::default().tray_enabled, "托盘图标默认显示");
    assert!(
        Setting::default().hide_config_after_hide && Setting::default().hide_icon_after_hide,
        "隐藏时默认连 ZoneDeck 自己的窗口与托盘图标一起藏"
    );
}

/// v3.2.0 的配置升级上来：用户手动开过的「包含预览版」、「隐藏时」两项都保持原值。
#[test]
fn upgrading_from_v3_keeps_the_preview_channel_and_hiding_choices() {
    for on in [true, false] {
        let raw = serde_json::json!({
            "version": "v3.0.0.0",
            "setting": {"hide_icon_after_hide": on, "hide_config_after_hide": on},
            "verhub": {"include_preview": on, "seen_announcement_id": "a1", "analytics": true},
            "process_rules": [{"process": "WeChat.exe", "path": "C:\\WeChat.exe"}],
        });
        let upgraded = Config::from_json(&raw.to_string()).unwrap();
        // 核心把迁移后的配置写回磁盘，下次启动再读一遍。
        let again = Config::from_json(&upgraded.to_json().unwrap()).unwrap();
        for c in [&upgraded, &again] {
            assert_eq!(c.verhub.include_preview, on);
            assert_eq!(c.global_scope.hide_icon_after_hide, on);
            assert_eq!(c.setting.hide_config_after_hide, on);
        }
    }
}

#[test]
fn main_hide_is_unbound_only_without_rules_foreground_or_following_sets() {
    let mut c = Config::default();
    assert!(c.main_hide_unbound(), "全新安装还没绑定窗口");

    c.setting.hide_current = true;
    assert!(!c.main_hide_unbound(), "会藏前台窗口");
    c.setting.hide_current = false;

    let rule = WindowRule::from_regex("^x$".to_string());
    c.window_rules = vec![rule.clone()];
    assert!(!c.main_hide_unbound());
    c.window_rules.clear();

    c.sets = vec![Deck {
        window_rules: vec![rule],
        ..Deck::default()
    }];
    c.sets[0].follow_main_hide = false;
    assert!(c.main_hide_unbound(), "不跟随主隐藏的窗口组不算");
    c.sets[0].follow_main_hide = true;
    assert!(!c.main_hide_unbound());
}

#[test]
fn tray_clicks_round_trip() {
    let c = Config::from_json(
        r#"{"setting": {
            "tray_enabled": false,
            "tray_clicks": {"left": "settings", "double": "toggle", "right": "none"}
        }}"#,
    )
    .unwrap();
    assert!(!c.setting.tray_enabled);
    assert_eq!(c.setting.tray_clicks.left, TRAY_ACTION_SETTINGS);
    assert_eq!(c.setting.tray_clicks.double, TRAY_ACTION_TOGGLE);
    assert_eq!(c.setting.tray_clicks.right, TRAY_ACTION_NONE);

    let back = Config::from_json(&c.to_json().unwrap()).unwrap();
    assert_eq!(
        back.setting.tray_clicks, c.setting.tray_clicks,
        "写回后应保留"
    );
    assert!(!back.setting.tray_enabled, "写回后应保留");
}

#[test]
fn tray_clicks_unknown_action_normalizes_to_none() {
    let c =
        Config::from_json(r#"{"setting": {"tray_clicks": {"right": "self_destruct"}}}"#).unwrap();
    assert_eq!(
        c.setting.tray_clicks.right, TRAY_ACTION_NONE,
        "未知动作不做事"
    );
    assert_eq!(
        c.setting.tray_clicks.left, TRAY_ACTION_TOGGLE,
        "缺失的键仍走旧开关迁移"
    );
    assert_eq!(
        normalize_tray_action(" MENU "),
        TRAY_ACTION_MENU,
        "忽略大小写与空白"
    );
    assert_eq!(normalize_tray_action(""), TRAY_ACTION_NONE);
}

/// 「单击托盘图标切换隐藏」迁移为左键动作，且不再写回文件。
#[test]
fn legacy_click_to_hide_migrates_to_the_left_click_action() {
    let on = Config::from_json(r#"{"setting": {"click_to_hide": true}}"#).unwrap();
    assert_eq!(on.setting.tray_clicks.left, TRAY_ACTION_TOGGLE);
    assert!(!on.setting.click_to_hide, "迁移后旧字段清零");

    let off = Config::from_json(r#"{"setting": {"click_to_hide": false}}"#).unwrap();
    assert_eq!(off.setting.tray_clicks.left, TRAY_ACTION_NONE);

    // 老配置压根没有这个键，语义同「开启」。
    let old = Config::from_json(r#"{"setting": {"mute_after_hide": true}}"#).unwrap();
    assert_eq!(old.setting.tray_clicks.left, TRAY_ACTION_TOGGLE);

    let json = on.to_json().unwrap();
    assert!(!json.contains("click_to_hide"), "旧字段不应写回: {json}");

    let back = Config::from_json(&json).unwrap();
    assert_eq!(back.setting.tray_clicks, on.setting.tray_clicks, "迁移幂等");
}

/// 已显式配过 `tray_clicks` 的文件不受旧开关影响。
#[test]
fn explicit_tray_clicks_win_over_the_legacy_flag() {
    let c = Config::from_json(
        r#"{"setting": {"click_to_hide": true, "tray_clicks": {"left": "none"}}}"#,
    )
    .unwrap();
    assert_eq!(c.setting.tray_clicks.left, TRAY_ACTION_NONE);
}

#[test]
fn app_version_is_recorded_and_defaults_to_empty() {
    assert_eq!(
        Config::default().app_version,
        "",
        "默认值不写死当前版本：全新配置也要走一次「首次启动」流程"
    );
    let c = Config::from_json(r#"{"setting": {}}"#).unwrap();
    assert_eq!(c.app_version, "", "老配置没有该字段，视为未记录过");

    let c = Config {
        app_version: "3.1.0".to_string(),
        ..Config::default()
    };
    let back = Config::from_json(&c.to_json().unwrap()).unwrap();
    assert_eq!(back.app_version, "3.1.0", "写回后应保留");
}

#[test]
fn schema_version_and_app_version_are_separate_fields() {
    let json = Config::default().to_json().unwrap();
    assert!(json.contains("\"version\""), "配置 schema 版本仍要写出");
    assert!(json.contains("\"app_version\""), "程序版本单独记一份");
}

#[test]
fn always_admin_round_trips() {
    assert!(!Setting::default().always_admin, "默认关");
    let c = Config::from_json(r#"{"setting": {"always_admin": true}}"#).unwrap();
    assert!(c.setting.always_admin);
    let back = Config::from_json(&c.to_json().unwrap()).unwrap();
    assert!(back.setting.always_admin, "写回后应保留");
}

#[test]
fn autostart_admin_round_trips() {
    assert!(!Setting::default().autostart_admin, "默认关（普通权限）");
    let c = Config::from_json(r#"{"setting": {"autostart_admin": true}}"#).unwrap();
    assert!(c.setting.autostart_admin);
    let back = Config::from_json(&c.to_json().unwrap()).unwrap();
    assert!(back.setting.autostart_admin, "写回后应保留");
}

#[test]
fn minimize_and_trim_memory_round_trip() {
    let c = Config::from_json(
        r#"{"setting": {"minimize_before_hide": true, "trim_memory_after_freeze": true}}"#,
    )
    .unwrap();
    assert!(c.setting.minimize_before_hide);
    assert!(c.setting.trim_memory_after_freeze);

    let back = Config::from_json(&c.to_json().unwrap()).unwrap();
    assert!(back.setting.minimize_before_hide, "写回后应保留");
    assert!(back.setting.trim_memory_after_freeze, "写回后应保留");

    // 老配置没有这两个键，两项功能都不该被打开。
    let old = Config::from_json(r#"{"setting": {"mute_after_hide": true}}"#).unwrap();
    assert!(!old.setting.minimize_before_hide);
    assert!(!old.setting.trim_memory_after_freeze);
}

#[test]
fn power_scope_round_trips_and_normalizes() {
    assert_eq!(Setting::default().power_scope, POWER_SCOPE_SELF);

    for scope in POWER_SCOPES {
        let c =
            Config::from_json(&format!(r#"{{"setting": {{"power_scope": "{scope}"}}}}"#)).unwrap();
        assert_eq!(c.setting.power_scope, scope);
        let back = Config::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(back.setting.power_scope, scope, "写回后应保留");
    }

    assert_eq!(
        normalize_power_scope(" TREE "),
        POWER_SCOPE_TREE,
        "忽略大小写与空白"
    );
    assert_eq!(
        normalize_power_scope("everything"),
        POWER_SCOPE_SELF,
        "未知范围回落到最保守的「仅目标进程」"
    );
    let c = Config::from_json(r#"{"setting": {"power_scope": "everything"}}"#).unwrap();
    assert_eq!(c.setting.power_scope, POWER_SCOPE_SELF);
}

/// 「冻结完整进程」迁移为作用范围，且不再写回文件。
#[test]
fn legacy_freeze_whole_tree_migrates_to_power_scope() {
    let c = Config::from_json(r#"{"setting": {"freeze_whole_tree": true}}"#).unwrap();
    assert_eq!(c.setting.power_scope, POWER_SCOPE_TREE);
    assert!(!c.setting.freeze_whole_tree, "迁移后旧字段清零");

    let json = c.to_json().unwrap();
    assert!(
        !json.contains("freeze_whole_tree"),
        "旧字段不应写回: {json}"
    );

    let off = Config::from_json(r#"{"setting": {"freeze_whole_tree": false}}"#).unwrap();
    assert_eq!(off.setting.power_scope, POWER_SCOPE_SELF);
}

/// 已显式配过范围的文件不受旧开关影响。
#[test]
fn explicit_power_scope_wins_over_legacy_flag() {
    let c =
        Config::from_json(r#"{"setting": {"freeze_whole_tree": true, "power_scope": "image"}}"#)
            .unwrap();
    assert_eq!(c.setting.power_scope, POWER_SCOPE_IMAGE);
}

/// 「什么都没配」的配置文件：除 mouse 全关、前台窗口照旧跟着藏、托盘图标照旧留着外，
/// 其余同默认值。
fn setting_from_old_file() -> Setting {
    Setting {
        mouse: MouseSetting::all_off(),
        hide_current: true,
        hide_icon_after_hide: false,
        ..Setting::default()
    }
}

#[test]
fn legacy_path_match_key_is_ignored() {
    let c = Config::from_json(r#"{"setting": {"path_match": true}}"#).unwrap();
    assert_eq!(c.setting, setting_from_old_file());
}

#[test]
fn migration_is_idempotent_and_preserves_existing_rules() {
    let json = r#"{
        "window_rules": [{"title": "已存在", "hwnd": 1, "process": "a.exe", "PID": 2, "path": "C:\\a.exe"}],
        "hide_binding": [{"title": "旧的", "hwnd": 9, "process": "b.exe", "PID": 8, "path": "C:\\b.exe"}]
    }"#;
    let c = Config::from_json(json).unwrap();
    assert_eq!(c.sets[0].window_rules.len(), 1);
    assert_eq!(c.sets[0].window_rules[0].title, "已存在");
    assert!(c.hide_binding.is_empty());
}

#[test]
fn process_rules_round_trip() {
    let json = r#"{
        "process_rules": [
            {"process": "game.exe", "path": "C:\\game.exe"},
            {"regex": ".*\\\\WeChat\\.exe$"}
        ]
    }"#;
    let c = Config::from_json(json).unwrap();
    assert_eq!(c.sets[0].process_rules.len(), 2);
    assert!(!c.sets[0].process_rules[0].is_regex());
    assert!(c.sets[0].process_rules[1].is_regex());
}

/// 没有 `whitelist` 键时播种默认项。
#[test]
fn missing_whitelist_is_seeded_with_explorer() {
    let c = Config::from_json(r#"{"setting": {}}"#).unwrap();
    assert_eq!(c.whitelist().len(), 1);
    let rule = &c.whitelist()[0];
    assert_eq!(rule.process, "explorer.exe");
    assert!(rule.by_name, "按文件名匹配，不锁死安装目录");
    assert!(rule.ignore_hide, "隐藏它会连桌面图标一起没掉");
    assert!(rule.ignore_freeze, "冻结它会让整个外壳卡住");
    assert!(!rule.ignore_mute);
    assert_eq!(Config::default().whitelist(), c.whitelist(), "全新配置一致");
}

/// 用户清空白名单后必须保持为空。
#[test]
fn emptied_whitelist_is_not_reseeded() {
    let c = Config::from_json(r#"{"whitelist": []}"#).unwrap();
    assert!(c.whitelist().is_empty());
    let back = Config::from_json(&c.to_json().unwrap()).unwrap();
    assert!(back.whitelist().is_empty(), "写回再读仍应为空");
}

#[test]
fn whitelist_round_trips_all_three_modes() {
    let c = Config::from_json(
        r#"{"whitelist": [
            {"process": "a.exe", "ignore_hide": true, "ignore_mute": true},
            {"regex": "(?i)^b", "by_name": false, "ignore_freeze": true}
        ]}"#,
    )
    .unwrap();
    assert_eq!(c.whitelist().len(), 2);
    assert!(c.whitelist()[0].ignore_hide && c.whitelist()[0].ignore_mute);
    assert!(!c.whitelist()[0].ignore_freeze, "三个开关相互独立");
    assert!(c.whitelist()[1].is_regex() && !c.whitelist()[1].by_name);

    let back = Config::from_json(&c.to_json().unwrap()).unwrap();
    assert_eq!(back.whitelist, c.whitelist, "写回后应保留");
}

/// 归一后 `whitelist` 恒为 `Some`，写出的永远是数组。
#[test]
fn whitelist_is_always_written_as_an_array() {
    let json = Config::from_json(r#"{"whitelist": []}"#)
        .unwrap()
        .to_json()
        .unwrap();
    assert!(json.contains("\"whitelist\": []"), "应写出空数组: {json}");
    assert!(!json.contains("\"whitelist\": null"));
}

#[test]
fn empty_object_yields_all_defaults() {
    let c = Config::from_json("{}").unwrap();
    // 没有工作区列表的文件一律按 v3.2.0 迁移：默认工作区不收新窗口，其余同全新配置。
    let mut expected = Config::default();
    expected.decks[0].adopt_new_windows = false;
    assert_eq!(c, expected);
}

#[test]
fn corrupt_string_is_a_hard_error_via_from_json() {
    assert!(Config::from_json("{ this is not json ").is_err());
}

#[test]
fn round_trip_is_stable() {
    let c = Config::from_json(sample_json()).unwrap();
    let json = c.to_json().unwrap();
    let back = Config::from_json(&json).unwrap();
    assert_eq!(c, back);
}

#[test]
fn serialized_window_rule_uses_uppercase_pid() {
    let mut c = Config::default();
    c.window_rules
        .push(WindowRule::from_window(&WindowInfo::new(
            "t",
            1,
            "p.exe",
            77,
            "C:\\p.exe",
        )));
    let json = c.to_json().unwrap();
    assert!(json.contains("\"PID\": 77"), "应保留大写 PID: {json}");
}

#[test]
fn empty_hide_binding_is_not_serialized() {
    let json = Config::default().to_json().unwrap();
    assert!(
        !json.contains("hide_binding"),
        "空的旧字段不应写入文件: {json}"
    );
    assert!(json.contains("window_rules"));
    assert!(json.contains("process_rules"));
}

#[test]
fn unknown_fields_are_ignored() {
    let c = Config::from_json(r#"{"future_flag": true, "setting": {"brand_new": 1}}"#).unwrap();
    assert_eq!(c.setting, setting_from_old_file());
}

#[test]
fn old_config_migrates_rules_into_default_deck() {
    let c = Config::from_json(sample_json()).unwrap();
    assert_eq!(c.decks.len(), 1);
    assert_eq!(c.decks[0].id, DEFAULT_DECK_ID);
    assert_eq!(c.active_deck, DEFAULT_DECK_ID);
    assert_eq!(
        c.decks[0].window_rules, c.window_rules,
        "顶层规则迁入默认工作区"
    );
    assert_eq!(c.decks[0].process_rules, c.process_rules);
    assert!(c.decks[0].name.is_empty(), "默认工作区名由界面按语言显示");
}

#[test]
fn deck_migration_is_idempotent() {
    let c = Config::from_json(sample_json()).unwrap();
    let again = Config::from_json(&c.to_json().unwrap()).unwrap();
    assert_eq!(c, again);
}

#[test]
fn active_deck_rules_overwrite_top_level_rules() {
    let json = r#"{
        "window_rules": [{"title": "A", "hwnd": 1}],
        "decks": [
            {"id": "default", "window_rules": [{"title": "D", "hwnd": 3}]},
            {"id": "work", "window_rules": [{"title": "B", "hwnd": 2}]}
        ],
        "active_deck": "default"
    }"#;
    let c = Config::from_json(json).unwrap();
    let titles = |rules: &[WindowRule]| rules.iter().map(|r| r.title.clone()).collect::<Vec<_>>();
    assert_eq!(
        titles(&c.window_rules),
        ["D"],
        "以启用工作区为准，顶层的 A 被丢弃"
    );
    assert_eq!(titles(&c.decks[0].window_rules), ["D"]);
    assert_eq!(
        titles(&c.decks[1].window_rules),
        ["B"],
        "未启用工作区保持原样"
    );
}

#[test]
fn invalid_or_duplicate_deck_ids_are_repaired() {
    let json = r#"{
        "decks": [{"id": ""}, {"id": "a"}, {"id": "a"}],
        "active_deck": "missing"
    }"#;
    let c = Config::from_json(json).unwrap();
    let ids: Vec<_> = c.decks.iter().map(|d| d.id.as_str()).collect();
    assert_eq!(ids.len(), 3);
    assert!(ids.iter().all(|id| !id.is_empty()));
    let unique: std::collections::HashSet<_> = ids.iter().collect();
    assert_eq!(unique.len(), 3, "id 必须唯一: {ids:?}");
    assert_eq!(
        c.active_deck, c.decks[0].id,
        "无效的 active_deck 回落到第一个"
    );
}

#[test]
fn old_config_migrates_its_settings_into_the_global_scope() {
    // 旧配置的设置成为全局配置，默认工作区不带覆盖项。
    let c = Config::from_json(sample_json()).unwrap();
    assert_eq!(c.global_scope, DeckScope::capture(&c.setting));
    assert!(
        c.decks[0].overrides.is_empty(),
        "迁移出的工作区不该带覆盖项"
    );
}

#[test]
fn scope_round_trips_through_capture_and_apply() {
    // 取自非默认值的配置，逐字段核对 capture/apply 没有漏项。
    let source = Config::from_json(sample_json()).unwrap();
    let scope = DeckScope::capture(&source.setting);
    let mut setting = Setting::default();
    scope.apply(&mut setting);
    assert_eq!(DeckScope::capture(&setting), scope);
}

#[test]
fn applying_a_scope_leaves_shared_settings_alone() {
    let mut setting = Setting {
        language: "en".to_string(),
        log_level: LOG_LEVEL_DEBUG.to_string(),
        tray_enabled: false,
        autostart_admin: true,
        show_float_window: true,
        ..Setting::default()
    };
    let scope = DeckScope {
        freeze_after_hide: true,
        ..DeckScope::default()
    };
    scope.apply(&mut setting);

    assert!(setting.freeze_after_hide, "工作区级字段被覆盖");
    assert_eq!(setting.language, "en", "通用设置不受切换影响");
    assert_eq!(setting.log_level, LOG_LEVEL_DEBUG);
    assert!(!setting.tray_enabled);
    assert!(setting.autostart_admin);
    assert!(setting.show_float_window, "悬浮窗开关是全局的");
}

/// 没覆盖的项跟随全局配置。
#[test]
fn a_deck_without_overrides_follows_the_global_scope() {
    let global = DeckScope {
        power_scope: POWER_SCOPE_TREE.to_string(),
        freeze_after_hide: true,
        ..DeckScope::default()
    };
    assert_eq!(DeckOverrides::default().resolve(&global), global);
}

#[test]
fn an_override_wins_over_the_global_scope_field_by_field() {
    let global = DeckScope {
        power_scope: POWER_SCOPE_TREE.to_string(),
        freeze_after_hide: true,
        ..DeckScope::default()
    };
    let overrides = DeckOverrides {
        power_scope: Some(POWER_SCOPE_IMAGE.to_string()),
        ..DeckOverrides::default()
    };
    let got = overrides.resolve(&global);
    assert_eq!(got.power_scope, POWER_SCOPE_IMAGE, "覆盖过的用自己的");
    assert!(got.freeze_after_hide, "其余仍跟着全局");
}

/// 「改回使用全局配置」是显式动作；值恰好等于全局不算。
#[test]
fn an_override_that_happens_to_equal_global_is_still_an_override() {
    let mut global = DeckScope {
        freeze_after_hide: false,
        ..DeckScope::default()
    };
    let overrides = DeckOverrides {
        freeze_after_hide: Some(false),
        ..DeckOverrides::default()
    };
    assert!(
        !overrides.is_empty(),
        "显式设过就是工作区级，哪怕值与全局相同"
    );

    // 全局改了，显式覆盖过的这一项不该跟着漂。
    global.freeze_after_hide = true;
    assert!(!overrides.resolve(&global).freeze_after_hide);
}

#[test]
fn clearing_overrides_hands_every_field_back_to_global() {
    let global = DeckScope {
        freeze_after_hide: true,
        ..DeckScope::default()
    };
    let mut overrides = DeckOverrides {
        freeze_after_hide: Some(false),
        ..DeckOverrides::default()
    };
    overrides.clear();
    assert!(overrides.is_empty());
    assert!(
        overrides.resolve(&global).freeze_after_hide,
        "改回全局后跟着全局"
    );
}

#[test]
fn merge_changes_records_only_what_actually_changed() {
    let global = DeckScope::default();
    let mut overrides = DeckOverrides::default();
    let effective = overrides.resolve(&global);

    let mut scope = effective.clone();
    scope.freeze_after_hide = !effective.freeze_after_hide;
    overrides.merge_changes(&scope, &effective);

    assert_eq!(overrides.freeze_after_hide, Some(scope.freeze_after_hide));
    assert_eq!(overrides.power_scope, None, "没动过的项仍旧用全局");
}

/// 没动过的项回写后仍跟随全局。
#[test]
fn merge_changes_leaves_untouched_fields_following_global() {
    let mut global = DeckScope::default();
    let mut overrides = DeckOverrides::default();
    let effective = overrides.resolve(&global);
    overrides.merge_changes(&effective, &effective);
    assert!(overrides.is_empty(), "一项都没变就不该产生覆盖");

    global.power_scope = POWER_SCOPE_TREE.to_string();
    assert_eq!(overrides.resolve(&global).power_scope, POWER_SCOPE_TREE);
}

/// 顶层是算出来的：核心直接改了它之后，须记回当前工作区才不会被算掉。
#[test]
fn capturing_active_overrides_survives_the_next_normalize() {
    let mut c = Config::from_json(sample_json()).unwrap();
    let before = c.setting.auto_hide_enabled;
    c.setting.auto_hide_enabled = !before;
    c.capture_active_overrides();
    c.normalize();
    assert_eq!(
        c.setting.auto_hide_enabled, !before,
        "改动记进覆盖项后应当留得住"
    );
}

#[test]
fn a_top_level_change_that_is_not_captured_is_recomputed_away() {
    // 反证上一条：不记回去就会被全局值算回来。
    let mut c = Config::from_json(sample_json()).unwrap();
    let before = c.setting.auto_hide_enabled;
    c.setting.auto_hide_enabled = !before;
    c.normalize();
    assert_eq!(
        c.setting.auto_hide_enabled, before,
        "顶层不是权威，会被算回去"
    );
}

#[test]
fn a_hand_edited_global_scope_is_normalized() {
    let json = r#"{"decks": [{"id": "a"}], "active_deck": "a",
        "global_scope": {"power_scope": "乱写的"}}"#;
    let c = Config::from_json(json).unwrap();
    assert_eq!(c.global_scope.power_scope, POWER_SCOPE_SELF);
}

#[test]
fn decks_are_sorted_by_order_and_renumbered() {
    let json = r#"{
        "decks": [
            {"id": "c", "order": 9},
            {"id": "a", "order": 1},
            {"id": "b", "order": 5}
        ],
        "active_deck": "a"
    }"#;
    let c = Config::from_json(json).unwrap();
    let ids: Vec<_> = c.decks.iter().map(|d| d.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "b", "c"], "按 order 排好");
    let orders: Vec<_> = c.decks.iter().map(|d| d.order).collect();
    assert_eq!(orders, vec![0, 1, 2], "重排成连续序号，文件里的空隙无所谓");
}

#[test]
fn decks_without_an_order_keep_their_file_order() {
    // order 全为 0 时排序须稳定，否则每次加载顺序都可能变。
    let json = r#"{
        "decks": [{"id": "x"}, {"id": "y"}, {"id": "z"}],
        "active_deck": "x"
    }"#;
    let c = Config::from_json(json).unwrap();
    let ids: Vec<_> = c.decks.iter().map(|d| d.id.as_str()).collect();
    assert_eq!(ids, vec!["x", "y", "z"]);
}

#[test]
fn new_config_has_a_default_deck() {
    let c = Config::default();
    assert_eq!(c.decks.len(), 1);
    assert_eq!(c.active_deck, DEFAULT_DECK_ID);
}

/// 移出工作区级、改为全局的 10 个键。「隐藏时」两项后来回到了工作区级，不在此列。
const MOVED_KEYS: [&str; 10] = [
    "hide_hotkey",
    "hide_hook",
    "hide_intercept",
    "hide_only_hotkey",
    "hide_only_hook",
    "hide_only_intercept",
    "show_only_hotkey",
    "show_only_hook",
    "show_only_intercept",
    "show_float_window",
];

/// v3.3.0.0 格式：启用工作区 A 把隐藏热键覆盖为 F12，B 覆盖为 Ctrl+W，C 跟随全局的 Ctrl+Q。
fn pre_migration_json() -> &'static str {
    r#"{
        "version": "v3.3.0.0",
        "hotkey": {"hide_hotkey": "F12"},
        "setting": {"hide_config_after_hide": true, "mouse": {"middle": {"enabled": true, "clicks": 2}}},
        "decks": [
            {"id": "a", "name": "A", "overrides": {"hide_hotkey": "F12", "freeze_after_hide": true}},
            {"id": "b", "name": "B", "overrides": {"hide_hotkey": "Ctrl+W", "hide_config_after_hide": false}},
            {"id": "c", "name": "C"}
        ],
        "active_deck": "a",
        "global_scope": {
            "hide_hotkey": "Ctrl+Q",
            "hide_icon_after_hide": false,
            "hide_config_after_hide": true,
            "show_float_window": false
        }
    }"#
}

/// 把 JSON 写进临时文件后走 [`Config::load_reporting`]。
fn load_reporting_json(json: &str) -> (Config, Option<LoadNote>) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    std::fs::write(&path, json).unwrap();
    Config::load_reporting(&path).unwrap()
}

/// 迁移说明的简体中文明细。
fn migration_message(note: Option<LoadNote>) -> String {
    migration(note).text(Lang::ZhCn)
}

fn migration(note: Option<LoadNote>) -> ScopeMigration {
    match note {
        Some(LoadNote::ScopeMigrated(migration)) => migration,
        other => panic!("应报告 ScopeMigrated，实际 {other:?}"),
    }
}

#[test]
fn moved_fields_keep_the_active_decks_value() {
    let c = Config::from_json(pre_migration_json()).unwrap();
    assert_eq!(c.hotkey.hide_hotkey, "F12");
    assert!(c.setting.hide_config_after_hide);
    assert!(
        c.effective_scope("a").freeze_after_hide,
        "仍属工作区级的覆盖照旧保留"
    );

    // 切到任何工作区，热键与悬浮窗开关都不变。
    for deck in &c.decks {
        let mut switched = c.clone();
        c.effective_scope(&deck.id).apply(&mut switched.setting);
        switched.setting.normalize();
        assert_eq!(switched.hotkey, c.hotkey, "切到 {}", deck.id);
        assert_eq!(
            switched.setting.show_float_window, c.setting.show_float_window,
            "切到 {}",
            deck.id
        );
    }
    // 「隐藏时」两项回到了工作区级：B 原来的覆盖照旧生效。
    assert!(c.global_scope.hide_config_after_hide);
    assert_eq!(c.decks[1].overrides.hide_config_after_hide, Some(false));
    assert!(!c.effective_scope("b").hide_config_after_hide);

    let saved: serde_json::Value = serde_json::from_str(&c.to_json().unwrap()).unwrap();
    let decks = saved["decks"].as_array().unwrap();
    let scopes =
        std::iter::once(&saved["global_scope"]).chain(decks.iter().map(|d| &d["overrides"]));
    for scope in scopes {
        for key in MOVED_KEYS {
            assert!(scope.get(key).is_none(), "{key} 不应再写出: {scope}");
        }
    }
}

#[test]
fn scope_migration_note_lists_changed_decks() {
    let msg = migration_message(load_reporting_json(pre_migration_json()).1);
    assert!(
        msg.contains("「B」hotkey.hide_hotkey：Ctrl+W → F12"),
        "{msg}"
    );
    assert!(
        msg.contains("「C」hotkey.hide_hotkey：Ctrl+Q → F12"),
        "{msg}"
    );
    assert!(
        !msg.contains("hide_config_after_hide"),
        "「隐藏时」两项仍随工作区，不算统一: {msg}"
    );
    assert!(
        !msg.contains("「A」"),
        "启用工作区的值就是现在的全局值: {msg}"
    );
    assert!(
        !msg.contains("「C」setting"),
        "C 的设置本就与全局一致: {msg}"
    );
}

#[test]
fn scope_migration_note_is_not_repeated_after_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    std::fs::write(&path, pre_migration_json()).unwrap();

    let (config, note) = Config::load_reporting(&path).unwrap();
    migration_message(note);
    config.save(&path).unwrap();

    let (again, note) = Config::load_reporting(&path).unwrap();
    assert_eq!(note, None, "迁移说明只出现一次");
    assert_eq!(again.hotkey, config.hotkey);
    assert_eq!(again.decks, config.decks);

    let raw: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(raw["version"], APP_CONFIG_VERSION);
}

/// 手势绑定：回到工作区级的字段。
const SCOPE_GESTURE_KEYS: [&str; 5] = [
    "mouse",
    "top_left_hide",
    "top_right_hide",
    "bottom_left_hide",
    "bottom_right_hide",
];

/// v3.3.1.0 格式：手势还在工作区级。启用工作区 A 用中键双击 + 左上角；B 把鼠标按键全关，
/// C 把四个角全关，D 换了另一颗按键。
fn pre_gesture_json() -> &'static str {
    r#"{
        "version": "v3.3.1.0",
        "setting": {
            "mouse": {"middle": {"enabled": true, "clicks": 2}, "multi_click_ms": 500},
            "top_left_hide": true
        },
        "decks": [
            {"id": "a", "name": "A"},
            {"id": "b", "name": "B", "overrides": {"mouse": {"middle": {"enabled": false}}}},
            {"id": "c", "name": "C", "overrides": {
                "top_left_hide": false, "top_right_hide": false,
                "bottom_left_hide": false, "bottom_right_hide": false
            }},
            {"id": "d", "name": "D", "overrides": {"mouse": {"right": {"enabled": true}}}}
        ],
        "active_deck": "a",
        "global_scope": {
            "mouse": {"middle": {"enabled": true, "clicks": 2}},
            "top_left_hide": true
        }
    }"#
}

/// 手势回到工作区级：v3.3.1 的工作区手势覆盖原样生效，不报迁移。
#[test]
fn deck_gesture_overrides_from_v3_3_1_are_kept() {
    let (c, note) = load_reporting_json(pre_gesture_json());
    assert_eq!(note, None, "工作区手势本就是工作区级，不算迁移");
    assert!(c.global_scope.mouse.middle.enabled && c.global_scope.top_left_hide);
    assert!(
        c.setting.mouse.middle.enabled && c.setting.top_left_hide,
        "A 跟随全局"
    );
    assert_eq!(c.setting.multi_click_ms, 500, "连击窗口提到顶层");
    assert!(!c.effective_scope("b").mouse.any_enabled());
    let corners = |deck: &str| {
        let s = c.effective_scope(deck);
        [
            s.top_left_hide,
            s.top_right_hide,
            s.bottom_left_hide,
            s.bottom_right_hide,
        ]
    };
    assert_eq!(corners("c"), [false; 4]);
    assert!(c.effective_scope("c").mouse.middle.enabled, "C 只改了角落");
    let d = c.effective_scope("d").mouse;
    assert!(d.right.enabled && !d.middle.enabled, "整块覆盖，按键不叠加");

    let again = Config::from_json(&c.to_json().unwrap()).unwrap();
    assert_eq!(again, c, "再读一遍不变");
}

/// v3.3.2 开发版：手势写在全局的 `setting` 里，`global_scope` 没有；读进来时补进全局配置，
/// 连击窗口与按键恢复从 `setting.mouse` 提到 `setting` 顶层。
fn dev_gesture_json() -> &'static str {
    r#"{
        "version": "v3.3.2.0",
        "setting": {
            "mouse": {
                "side1": {"enabled": true, "clicks": 2, "modifiers": "Ctrl"},
                "multi_click_ms": 600,
                "allow_click_restore": false
            },
            "top_right_hide": true,
            "corner_fast_only": false,
            "allow_move_restore": true
        },
        "decks": [
            {"id": "a", "name": "A", "overrides": {"mouse_enabled": false}},
            {"id": "b", "name": "B"}
        ],
        "active_deck": "b",
        "global_scope": {"mute_after_hide": false}
    }"#
}

#[test]
fn a_dev_config_seeds_the_global_gestures_from_setting() {
    let (c, note) = load_reporting_json(dev_gesture_json());
    assert_eq!(note, None);
    let side1 = &c.global_scope.mouse.side1;
    assert!(side1.enabled && side1.clicks == 2 && side1.modifiers == "Ctrl");
    assert!(!c.global_scope.mouse.middle.enabled, "不补成默认的中键双击");
    assert!(c.global_scope.top_right_hide && !c.global_scope.top_left_hide);
    assert!(!c.global_scope.mute_after_hide, "原有的全局配置不受影响");
    assert_eq!(c.setting.multi_click_ms, 600);
    assert!(!c.setting.allow_click_restore);
    assert!(!c.setting.corner_fast_only && c.setting.allow_move_restore);
    assert!(c.setting.mouse.side1.enabled, "启用工作区 B 跟随全局");
    assert!(
        !c.effective_scope("a").mouse_enabled,
        "A 关掉的通道照旧关着"
    );

    let saved: serde_json::Value = serde_json::from_str(&c.to_json().unwrap()).unwrap();
    for key in SCOPE_GESTURE_KEYS {
        assert!(
            saved["global_scope"].get(key).is_some(),
            "{key} 写进全局配置"
        );
    }
    for key in ["multi_click_ms", "allow_click_restore"] {
        assert!(
            saved["setting"].get(key).is_some(),
            "{key} 写在 setting 顶层"
        );
        assert!(
            saved["setting"]["mouse"].get(key).is_none(),
            "{key} 不再写在 mouse 里"
        );
        assert!(saved["global_scope"]["mouse"].get(key).is_none());
    }
    let again = Config::from_value(saved).unwrap();
    assert_eq!(again, c, "再读一遍不变");
}

/// 全局配置里已有的手势不被 `setting` 覆盖；`setting` 顶层已有的连击窗口也不被旧位置覆盖。
#[test]
fn existing_global_gestures_and_top_level_mechanics_win() {
    let c = Config::from_json(
        r#"{
            "setting": {
                "mouse": {"side1": {"enabled": true}, "multi_click_ms": 900},
                "multi_click_ms": 200,
                "top_right_hide": true
            },
            "decks": [{"id": "a"}],
            "global_scope": {"mouse": {"right": {"enabled": true}}, "top_right_hide": false}
        }"#,
    )
    .unwrap();
    assert!(c.global_scope.mouse.right.enabled && !c.global_scope.mouse.side1.enabled);
    assert!(!c.global_scope.top_right_hide);
    assert_eq!(c.setting.multi_click_ms, 200);
}

/// 有工作区、`setting` 与 `global_scope` 都没写鼠标按键：同缺这一节的 `setting`，全关，
/// 不回落成全局配置默认的中键双击。全新安装（没有文件）仍是中键双击。
#[test]
fn a_missing_mouse_section_with_decks_means_all_off() {
    for json in [
        r#"{"setting": {"top_right_hide": true}, "decks": [{"id": "a"}]}"#,
        r#"{"decks": [{"id": "a"}], "global_scope": {"mute_after_hide": false}}"#,
    ] {
        let c = Config::from_json(json).unwrap();
        assert_eq!(c.global_scope.mouse, MouseSetting::all_off(), "{json}");
        assert_eq!(c.setting.mouse, MouseSetting::all_off(), "{json}");
        assert!(!c.effective_scope("a").mouse.middle.enabled, "{json}");
        let again = Config::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(again, c, "再读一遍不变");
    }
    let dir = tempfile::tempdir().unwrap();
    let fresh = Config::load(&dir.path().join("config.json")).unwrap();
    assert!(fresh.setting.mouse.middle.enabled && fresh.setting.mouse.middle.clicks == 2);
    assert_eq!(fresh.global_scope.mouse, fresh.setting.mouse);
}

/// 工作区覆盖的鼠标绑定算进顶层生效配置；切到别的工作区取各自的值。
#[test]
fn a_deck_mouse_override_resolves_into_the_top_level_setting() {
    let c = Config::from_json(
        r#"{
            "decks": [
                {"id": "a", "overrides": {
                    "mouse": {"side2": {"enabled": true, "clicks": 9}},
                    "bottom_left_hide": true
                }},
                {"id": "b"}
            ],
            "active_deck": "a",
            "global_scope": {"mouse": {"middle": {"enabled": true, "clicks": 2}}}
        }"#,
    )
    .unwrap();
    assert!(c.setting.mouse.side2.enabled && !c.setting.mouse.middle.enabled);
    assert_eq!(c.setting.mouse.side2.clicks, MAX_CLICKS, "覆盖值归一后生效");
    assert_eq!(
        c.decks[0].overrides.mouse.as_ref().unwrap().side2.clicks,
        MAX_CLICKS,
        "覆盖项本身也归一"
    );
    assert!(c.setting.bottom_left_hide);
    let b = c.effective_scope("b");
    assert!(b.mouse.middle.enabled && !b.mouse.side2.enabled && !b.bottom_left_hide);
}

/// 窗口组的手势一律写成显式值：缺的按「关」补上，从不跟随全局配置。
#[test]
fn group_gestures_are_explicit_and_default_off() {
    let c = Config::from_json(
        r#"{
            "decks": [{"id": "a"}],
            "sets": [
                {"id": "s1"},
                {"id": "s2", "overrides": {
                    "mouse_enabled": true,
                    "mouse": {"left": {"enabled": true, "clicks": 3}},
                    "corners_enabled": true,
                    "top_left_hide": true,
                    "auto_hide_enabled": true,
                    "auto_hide_time": 500
                }}
            ],
            "global_scope": {
                "mouse": {"middle": {"enabled": true, "clicks": 2}},
                "top_right_hide": true,
                "auto_hide_enabled": true,
                "auto_hide_time": 30
            }
        }"#,
    )
    .unwrap();
    let o = &c.sets[0].overrides;
    assert_eq!(o.mouse_enabled, Some(false));
    assert_eq!(o.mouse, Some(MouseSetting::all_off()));
    assert_eq!(o.corners_enabled, Some(false));
    for corner in [
        o.top_left_hide,
        o.top_right_hide,
        o.bottom_left_hide,
        o.bottom_right_hide,
    ] {
        assert_eq!(corner, Some(false));
    }
    assert_eq!(o.auto_hide_enabled, Some(false));
    assert_eq!(o.auto_hide_time, Some(30), "空闲时长取全局值");
    let s1 = c.effective_scope("s1");
    assert!(!s1.mouse.any_enabled() && !s1.top_right_hide && !s1.auto_hide_enabled);

    let s2 = c.effective_scope("s2");
    assert!(s2.mouse_enabled && s2.mouse.left.enabled && !s2.mouse.middle.enabled);
    assert!(s2.corners_enabled && s2.top_left_hide && !s2.top_right_hide);
    assert!(s2.auto_hide_enabled);
    assert_eq!(s2.auto_hide_time, MAX_AUTO_HIDE_TIME, "覆盖项夹到范围内");

    let mut again = c.clone();
    again.normalize();
    assert_eq!(again, c, "归一幂等");
}

/// main 分支格式（v3.0.0.0，没有工作区）：手势进入全局配置。
#[test]
fn v3_0_config_keeps_hotkeys_and_tray_options() {
    let (c, note) = load_reporting_json(
        r#"{
            "version": "v3.0.0.0",
            "hotkey": {"hide_hotkey": "Ctrl+Alt+Z", "hide_intercept": true},
            "setting": {
                "hide_icon_after_hide": true, "hide_config_after_hide": false,
                "mouse": {"side1": {"enabled": true}, "allow_click_restore": false},
                "bottom_right_hide": true
            }
        }"#,
    );
    assert_eq!(note, None);
    assert_eq!(c.hotkey.hide_hotkey, "Ctrl+Alt+Z");
    assert!(c.hotkey.hide_intercept && c.hotkey.hide_hook);
    assert!(c.setting.hide_icon_after_hide);
    assert!(!c.setting.hide_config_after_hide);
    assert!(
        c.global_scope.hide_icon_after_hide && !c.global_scope.hide_config_after_hide,
        "「隐藏时」两项进入全局配置"
    );
    assert!(!c.setting.allow_click_restore, "按键恢复提到顶层");
    assert!(
        c.setting.mouse.side1.enabled && c.setting.bottom_right_hide,
        "手势照旧生效"
    );
    assert!(
        c.global_scope.mouse.side1.enabled && c.global_scope.bottom_right_hide,
        "手势成为全局配置"
    );
    let scope = c.effective_scope(DEFAULT_DECK_ID);
    assert!(
        scope.mouse_enabled && scope.corners_enabled,
        "两个通道都开着"
    );
}

/// v3.2.0 的扁平鼠标开关与四角：并进全局配置；旧绑定收成的窗口组自己的手势全关，
/// 它跟着主隐藏走。
#[test]
fn v320_gestures_become_the_global_scope_and_the_legacy_set_has_none() {
    let c = Config::from_json(
        r#"{
            "version": "v3.0.0.0",
            "app_version": "3.2.0",
            "setting": {
                "middle_button_hide": true, "top_left_hide": true,
                "auto_hide_enabled": true, "auto_hide_time": 15
            },
            "window_rules": [{"title": "微信", "hwnd": 11, "process": "WeChat.exe"}]
        }"#,
    )
    .unwrap();
    let g = &c.global_scope;
    assert!(
        g.mouse.middle.enabled && g.mouse.middle.clicks == 1,
        "旧开关是单击"
    );
    assert!(!g.mouse.side1.enabled);
    assert!(g.top_left_hide && !g.top_right_hide);
    assert!(g.auto_hide_enabled && g.auto_hide_time == 15);
    assert!(c.setting.mouse.middle.enabled && c.setting.top_left_hide);

    let set = &c.sets[0];
    assert_eq!(set.id, LEGACY_SET_ID);
    let scope = c.effective_scope(LEGACY_SET_ID);
    assert!(!scope.mouse_enabled && !scope.mouse.any_enabled());
    assert!(!scope.corners_enabled && !scope.top_left_hide);
    assert!(!scope.auto_hide_enabled, "空闲隐藏由主隐藏带着它");
    assert!(set.follow_main_hide);
}

/// 更老的扁平鼠标开关（没有工作区）仍按 `Setting::normalize` 迁移，不被补成中键双击。
#[test]
fn legacy_flat_mouse_flags_still_migrate() {
    let (c, note) =
        load_reporting_json(r#"{"version": "v3.0.0.0", "setting": {"side_button1_hide": true}}"#);
    assert_eq!(note, None);
    assert!(c.setting.mouse.side1.enabled && c.setting.mouse.side1.clicks == 1);
    assert!(!c.setting.mouse.middle.enabled, "不该被补成默认的中键双击");
    assert!(c.effective_scope(DEFAULT_DECK_ID).mouse_enabled);
}

#[test]
fn deck_scope_only_holds_setting_fields() {
    let scope = serde_json::to_value(DeckScope::default()).unwrap();
    let setting = serde_json::to_value(Setting::default()).unwrap();
    let keys: Vec<&String> = scope.as_object().unwrap().keys().collect();
    assert_eq!(keys.len(), 23, "{keys:?}");
    for key in keys {
        assert!(setting.get(key).is_some(), "{key} 不是 Setting 的字段");
    }
}

#[test]
fn auto_hide_time_is_clamped() {
    assert_eq!((MIN_AUTO_HIDE_TIME, MAX_AUTO_HIDE_TIME), (1, 120));
    for (raw, want) in [(0, 1), (500, 120), (30, 30)] {
        let mut s = Setting {
            auto_hide_time: raw,
            ..Setting::default()
        };
        s.normalize();
        assert_eq!(s.auto_hide_time, want, "{raw}");
    }

    let c = Config::from_json(
        r#"{
            "decks": [{"id": "a", "overrides": {"auto_hide_time": 500}}, {"id": "b"}],
            "active_deck": "a",
            "global_scope": {"auto_hide_time": 0}
        }"#,
    )
    .unwrap();
    assert_eq!(c.global_scope.auto_hide_time, 1);
    assert_eq!(c.setting.auto_hide_time, 120, "覆盖值归一后生效");
}

#[test]
fn scope_migration_scan_tolerates_malformed_input() {
    // 类型不对的值跳过、回落到全局；缺 overrides 不影响扫描，非对象的 overrides 仍按损坏处理。
    let (c, note) = load_reporting_json(
        r#"{
            "version": "v3.3.0.0",
            "hotkey": {"hide_hotkey": "F12"},
            "decks": [
                {"id": "a", "overrides": {"hide_hotkey": 5, "hide_hook": "yes"}},
                {"id": "b"},
                {"id": "c", "overrides": {"show_float_window": null}}
            ],
            "active_deck": "a",
            "global_scope": {"hide_hotkey": "F12", "hide_intercept": []}
        }"#,
    );
    assert_eq!(c.hotkey.hide_hotkey, "F12");
    assert_eq!(note, None, "无效值一律跳过，各工作区都与全局一致");

    for json in [
        r#"{"version": "v3.3.0.0", "decks": []}"#,
        r#"{"version": "v3.3.0.0", "decks": [{"id": "a", "overrides": {}}], "global_scope": {}}"#,
    ] {
        assert_eq!(load_reporting_json(json).1, None, "{json}");
    }

    // 没有名称和 id 的工作区按文件中的次序称呼。
    let msg = migration_message(
        load_reporting_json(
            r#"{"version": "v3.3.0.0", "hotkey": {"hide_hotkey": "F12"}, "decks": [{"name": ""}]}"#,
        )
        .1,
    );
    assert!(
        msg.contains("「#1」hotkey.hide_hotkey：Ctrl+Q → F12"),
        "{msg}"
    );

    let (_, note) = load_reporting_json(r#"{"decks": [{"id": "a", "overrides": 5}]}"#);
    assert!(matches!(note, Some(LoadNote::Corrupt(_))), "{note:?}");
}

#[test]
fn a_newer_schema_note_wins_over_the_migration_note() {
    let json = pre_migration_json().replace("v3.3.0.0", "v9.9.9.9");
    let (_, note) = load_reporting_json(&json);
    assert!(matches!(note, Some(LoadNote::NewerSchema(_))), "{note:?}");
}

/// 旧配置没有 `on_deck_switch`：切换通知跟随原来的 `on_show`。
#[test]
fn deck_switch_notification_inherits_on_show_when_missing() {
    for on_show in [true, false] {
        let c = Config::from_json(&format!(r#"{{"notifications": {{"on_show": {on_show}}}}}"#))
            .unwrap();
        assert_eq!(c.notifications.on_deck_switch, Some(on_show));
        assert_eq!(c.notifications.deck_switch(), on_show);
    }
}

#[test]
fn deck_switch_notification_is_independent_of_on_show_once_set() {
    let c = Config::from_json(r#"{"notifications": {"on_show": false, "on_deck_switch": true}}"#)
        .unwrap();
    assert!(!c.notifications.on_show);
    assert!(c.notifications.deck_switch());
}

/// 补上的值随保存写出；之后再改 `on_show` 不再牵动它。
#[test]
fn deck_switch_notification_normalizes_idempotently() {
    let mut c = Config::from_json(r#"{"notifications": {"on_show": true}}"#).unwrap();
    let first = c.clone();
    c.normalize();
    assert_eq!(c, first);

    let mut value: serde_json::Value = serde_json::from_str(&c.to_json().unwrap()).unwrap();
    assert_eq!(value["notifications"]["on_deck_switch"], true);
    value["notifications"]["on_show"] = false.into();
    let reloaded = Config::from_value(value).unwrap();
    assert!(reloaded.notifications.deck_switch());
    assert_eq!(Notifications::default().on_deck_switch, Some(false));
}

/// 切换工作区的屏幕提示默认关闭：新装与缺这个键的旧配置都一样。
#[test]
fn deck_switch_osd_is_off_by_default_and_for_old_configs() {
    assert!(!Notifications::default().deck_switch_osd);
    assert!(!Config::default().notifications.deck_switch_osd);
    // 旧配置：整节缺失、只缺这个键、开着切换通知——都不能因此打开屏幕提示。
    for json in [
        "{}",
        r#"{"notifications": {}}"#,
        r#"{"notifications": {"on_show": true}}"#,
        r#"{"notifications": {"on_show": true, "on_deck_switch": true}}"#,
        r#"{"notifications": {"deck_switch_osd": null}}"#,
        sample_json(),
    ] {
        let c = Config::from_json(json).unwrap();
        assert!(!c.notifications.deck_switch_osd, "{json}");
    }
}

/// 打开后随保存写出、原样读回，且与系统通知开关互不牵连；归一化不改它。
#[test]
fn deck_switch_osd_round_trips_and_is_independent_of_notifications() {
    let mut c = Config::from_json(
        r#"{"notifications": {"on_show": false, "on_deck_switch": false, "deck_switch_osd": true}}"#,
    )
    .unwrap();
    assert!(c.notifications.deck_switch_osd);
    assert!(!c.notifications.deck_switch(), "系统通知仍然关着");

    let before = c.clone();
    c.normalize();
    c.normalize();
    assert_eq!(c, before, "归一化幂等，不碰这个开关");

    let value: serde_json::Value = serde_json::from_str(&c.to_json().unwrap()).unwrap();
    assert_eq!(
        value["notifications"]["deck_switch_osd"], true,
        "写出时带上这个键"
    );
    let reloaded = Config::from_value(value).unwrap();
    assert!(reloaded.notifications.deck_switch_osd);
    assert_eq!(reloaded, c);
}

/// 非布尔值与其他字段一样按配置损坏处理，不会被当成「开」。
#[test]
fn deck_switch_osd_rejects_a_non_boolean_value() {
    assert!(Config::from_json(r#"{"notifications": {"deck_switch_osd": "yes"}}"#).is_err());
}

/// 已是新格式的配置里残留的移出字段只会被忽略，不产生迁移说明。
#[test]
fn a_current_schema_config_gets_no_migration_note() {
    let (c, note) = load_reporting_json(
        r#"{
            "version": "v3.3.2.0",
            "hotkey": {"hide_hotkey": "F12"},
            "decks": [{"id": "a"}, {"id": "b", "overrides": {"hide_hotkey": "Ctrl+W"}}],
            "active_deck": "b"
        }"#,
    );
    assert_eq!(note, None);
    assert_eq!(c.hotkey.hide_hotkey, "F12");
}

/// v3.2.0 写出的配置：没有工作区，规则在顶层，schema 版本 v3.0.0.0。
fn v320_json() -> &'static str {
    r#"{
        "version": "v3.0.0.0",
        "app_version": "3.2.0",
        "hotkey": {"hide_hotkey": "Ctrl+Q"},
        "setting": {"mute_after_hide": false, "hide_current": true},
        "window_rules": [{"title": "微信", "hwnd": 11, "process": "WeChat.exe"}],
        "process_rules": [{"process": "Spotify.exe", "path": "C:\\Spotify.exe"}],
        "whitelist": []
    }"#
}

#[test]
fn v320_rules_become_an_app_set_that_follows_the_main_hide() {
    let c = Config::from_json(v320_json()).unwrap();
    assert_eq!(c.decks.len(), 1, "只有一个默认工作区");
    let deck = &c.decks[0];
    assert_eq!(deck.id, DEFAULT_DECK_ID);
    assert!(
        deck.window_rules.is_empty() && deck.process_rules.is_empty(),
        "默认工作区留空"
    );
    assert!(!deck.adopt_new_windows, "升级来的默认工作区不收新窗口");
    assert!(
        c.window_rules.is_empty(),
        "顶层规则是启用工作区的镜像，也空了"
    );

    assert_eq!(c.sets.len(), 1, "旧绑定收进一个窗口组");
    let set = &c.sets[0];
    assert_eq!(set.id, LEGACY_SET_ID);
    assert_eq!(set.window_rules[0].title, "微信");
    assert_eq!(set.process_rules[0].process, "Spotify.exe");
    assert!(set.follow_main_hide, "隐藏热键与自动隐藏照旧作用于它");
    let gestures_off = DeckOverrides {
        mouse_enabled: Some(false),
        mouse: Some(MouseSetting::all_off()),
        corners_enabled: Some(false),
        top_left_hide: Some(false),
        top_right_hide: Some(false),
        bottom_left_hide: Some(false),
        bottom_right_hide: Some(false),
        auto_hide_enabled: Some(false),
        auto_hide_time: Some(c.global_scope.auto_hide_time),
        ..DeckOverrides::default()
    };
    assert_eq!(
        set.overrides, gestures_off,
        "旧设置成为全局配置，窗口组只带自己（全关）的手势"
    );
    assert!(!c.global_scope.mute_after_hide);
    assert_eq!(c.hotkey.hide_hotkey, "Ctrl+Q", "隐藏热键原样保留");

    let again = Config::from_json(&c.to_json().unwrap()).unwrap();
    assert_eq!(c, again, "迁移后再读一遍结果不变");
}

#[test]
fn a_fresh_config_wants_the_full_onboarding() {
    let c = Config::default();
    assert_eq!(c.onboarding.pending, ONBOARDING_FRESH);
    assert_eq!(c.onboarding.version, 0);
    let c = Config::from_json("{}").unwrap();
    assert_eq!(
        c.onboarding.pending, ONBOARDING_FRESH,
        "空文件按全新安装处理"
    );
}

#[test]
fn a_v320_config_wants_the_upgrade_onboarding_and_keeps_it() {
    let c = Config::from_json(v320_json()).unwrap();
    assert_eq!(c.onboarding.pending, ONBOARDING_UPGRADE);
    let again = Config::from_json(&c.to_json().unwrap()).unwrap();
    assert_eq!(
        again.onboarding.pending, ONBOARDING_UPGRADE,
        "写出再读，待办仍在"
    );
    let bare = Config::from_json(r#"{"version": "v3.0.0.0", "app_version": "3.2.0"}"#).unwrap();
    assert_eq!(
        bare.onboarding.pending, ONBOARDING_FRESH,
        "没有旧绑定的走全新流程"
    );
}

#[test]
fn a_config_with_workspaces_but_no_onboarding_key_is_done() {
    let c = Config::from_json(r#"{"decks": [{"id": "default"}]}"#).unwrap();
    assert_eq!(c.onboarding.pending, "", "3.2 之后的老配置不再弹引导");
    assert_eq!(c.onboarding.version, 0);
}

#[test]
fn onboarding_round_trips_and_drops_unknown_pending() {
    let c = Config::from_json(
        r#"{"decks": [{"id": "default"}], "onboarding": {"pending": "", "version": 1}}"#,
    )
    .unwrap();
    assert_eq!(c.onboarding.pending, "");
    assert_eq!(c.onboarding.version, ONBOARDING_VERSION);
    let back = Config::from_json(&c.to_json().unwrap()).unwrap();
    assert_eq!(c, back);
    let odd =
        Config::from_json(r#"{"decks": [{"id": "default"}], "onboarding": {"pending": "later"}}"#)
            .unwrap();
    assert_eq!(odd.onboarding.pending, "", "未知取值归为空");
}

#[test]
fn a_v320_config_without_rules_gets_no_empty_set() {
    let c = Config::from_json(r#"{"version": "v3.0.0.0", "app_version": "3.2.0"}"#).unwrap();
    assert!(c.sets.is_empty());
    assert!(!c.decks[0].adopt_new_windows);
}

#[test]
fn new_workspaces_take_new_windows_and_only_sets_follow_the_main_hide() {
    let json = r#"{
        "decks": [{"id": "default"}, {"id": "b", "follow_main_hide": true}],
        "sets": [{"id": "s", "adopt_new_windows": true, "follow_main_hide": true}],
        "pinned_windows": [{"title": "音乐", "process": "music.exe"}]
    }"#;
    let c = Config::from_json(json).unwrap();
    assert!(
        c.decks.iter().all(|d| d.adopt_new_windows),
        "工作区缺省收新窗口"
    );
    assert!(
        c.decks.iter().all(|d| !d.follow_main_hide),
        "跟随主隐藏只对窗口组有意义"
    );
    assert!(!c.sets[0].adopt_new_windows, "窗口组收不了新窗口");
    assert!(c.sets[0].follow_main_hide);
    assert_eq!(c.pinned_windows[0].title, "音乐");
    assert!(
        Config::default().decks[0].adopt_new_windows,
        "全新安装的默认工作区收新窗口"
    );
}

#[test]
fn sets_round_trip_and_stay_out_of_the_workspace_list() {
    let json = r#"{
        "decks": [{"id": "default"}],
        "sets": [
            {"id": "chat", "name": "聊天", "hotkey": "Alt+C", "order": 3,
             "process_rules": [{"process": "WeChat.exe"}]},
            {"id": "music", "name": "音乐", "order": 1}
        ],
        "active_deck": "chat"
    }"#;
    let c = Config::from_json(json).unwrap();
    assert_eq!(c.active_deck, "default", "窗口组不能是当前工作区");
    let names: Vec<_> = c.sets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["音乐", "聊天"], "窗口组按自己的 order 排");
    assert_eq!(c.sets[0].order, 0);
    assert_eq!(c.sets[1].order, 1);
    assert_eq!(c.sets[1].hotkey, "Alt+C");
    let again = Config::from_json(&c.to_json().unwrap()).unwrap();
    assert_eq!(c, again);
}

#[test]
fn set_ids_never_collide_with_workspace_ids() {
    let json = r#"{
        "decks": [{"id": "default"}, {"id": "a"}],
        "sets": [{"id": "a"}, {"id": ""}, {"id": "default"}]
    }"#;
    let c = Config::from_json(json).unwrap();
    let mut ids: Vec<_> = c
        .decks
        .iter()
        .chain(&c.sets)
        .map(|d| d.id.clone())
        .collect();
    assert_eq!(c.decks[1].id, "a", "工作区的 id 优先保留");
    let n = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), n, "两种组的 id 共用一个命名空间: {ids:?}");
    assert!(c.sets.iter().all(|s| s.id.starts_with("set-")));
}

#[test]
fn a_set_never_carries_the_hide_foreground_override() {
    let json =
        r#"{"sets": [{"id": "s", "overrides": {"hide_current": true, "mute_after_hide": false}}]}"#;
    let c = Config::from_json(json).unwrap();
    assert_eq!(c.sets[0].overrides.hide_current, None);
    assert_eq!(
        c.sets[0].overrides.mute_after_hide,
        Some(false),
        "其余覆盖项保留"
    );
    assert!(
        !c.effective_scope("s").mute_after_hide,
        "窗口组也能取到生效配置"
    );
}

#[test]
fn a_set_never_carries_the_tray_icon_or_config_window_overrides() {
    let json = r#"{"sets": [{"id": "s", "overrides": {
        "hide_icon_after_hide": true, "hide_config_after_hide": true, "mute_after_hide": false
    }}]}"#;
    let c = Config::from_json(json).unwrap();
    let o = &c.sets[0].overrides;
    assert_eq!(o.hide_icon_after_hide, None);
    assert_eq!(o.hide_config_after_hide, None);
    assert_eq!(o.mute_after_hide, Some(false), "其余覆盖项保留");
    let saved: serde_json::Value = serde_json::from_str(&c.to_json().unwrap()).unwrap();
    let overrides = &saved["sets"][0]["overrides"];
    assert!(
        overrides.get("hide_icon_after_hide").is_none()
            && overrides.get("hide_config_after_hide").is_none()
    );
}

/// 「隐藏时」两项随工作区：启用工作区的覆盖落到顶层，切走后换成另一个工作区的生效值。
#[test]
fn a_deck_hiding_override_resolves_into_the_top_level_setting() {
    let json = r#"{
        "decks": [
            {"id": "a", "overrides": {"hide_config_after_hide": true}},
            {"id": "b", "overrides": {"hide_icon_after_hide": true}}
        ],
        "active_deck": "a",
        "global_scope": {"hide_icon_after_hide": false, "hide_config_after_hide": false}
    }"#;
    let c = Config::from_json(json).unwrap();
    assert!(c.setting.hide_config_after_hide, "A 的覆盖生效");
    assert!(!c.setting.hide_icon_after_hide, "A 没覆盖的跟随全局");
    let b = c.effective_scope("b");
    assert!(b.hide_icon_after_hide && !b.hide_config_after_hide);

    let mut switched = c.clone();
    switched.active_deck = "b".to_string();
    switched.normalize();
    assert!(switched.setting.hide_icon_after_hide && !switched.setting.hide_config_after_hide);

    let again = Config::from_json(&c.to_json().unwrap()).unwrap();
    assert_eq!(again, c, "再读一遍不变");
}

/// v3.3.1 起的开发版把「隐藏时」两项写在 `setting` 里、`global_scope` 没有：读进来时补进
/// 全局配置；`setting` 里也没有时按缺键的读法（配置窗口跟着藏）补。
#[test]
fn a_dev_config_seeds_the_global_hiding_options_from_setting() {
    let (c, note) = load_reporting_json(
        r#"{
            "version": "v3.3.2.0",
            "setting": {"hide_icon_after_hide": true, "hide_config_after_hide": false},
            "decks": [{"id": "a"}, {"id": "b"}],
            "active_deck": "a",
            "global_scope": {"mute_after_hide": false}
        }"#,
    );
    assert_eq!(note, None);
    assert!(c.global_scope.hide_icon_after_hide);
    assert!(!c.global_scope.hide_config_after_hide);
    assert!(c.setting.hide_icon_after_hide && !c.setting.hide_config_after_hide);
    assert!(!c.global_scope.mute_after_hide, "原有的全局配置不受影响");

    let missing = Config::from_json(r#"{"decks": [{"id": "a"}], "global_scope": {}}"#).unwrap();
    assert!(!missing.global_scope.hide_icon_after_hide);
    assert!(
        missing.global_scope.hide_config_after_hide,
        "缺键按旧文件的读法"
    );

    let kept = Config::from_json(
        r#"{"setting": {"hide_icon_after_hide": true}, "decks": [{"id": "a"}],
            "global_scope": {"hide_icon_after_hide": false, "hide_config_after_hide": false}}"#,
    )
    .unwrap();
    assert!(
        !kept.global_scope.hide_icon_after_hide,
        "全局配置里已有的不被覆盖"
    );

    let saved: serde_json::Value = serde_json::from_str(&c.to_json().unwrap()).unwrap();
    assert_eq!(saved["global_scope"]["hide_icon_after_hide"], true);
    assert_eq!(Config::from_value(saved).unwrap(), c, "再读一遍不变");
}
