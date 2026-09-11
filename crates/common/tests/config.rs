//! 配置的用例：默认值、归一化、工作区覆盖项、schema 迁移与损坏隔离。
//!
//! 只用公开 API，故放集成测试目录；文件 IO 的边角另见 `config_file_io.rs`。

use zonedeck_common::config::*;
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
    assert_eq!(c.window_rules.len(), 1);
    assert_eq!(c.window_rules[0].process, "WeChat.exe");
    assert_eq!(c.window_rules[0].pid, 8888);
    assert!(!c.window_rules[0].is_regex(), "迁移出的规则应为精确规则");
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
    assert_eq!(c.setting.mouse.multi_click_ms, MAX_MULTI_CLICK_MS);
}

#[test]
fn fresh_install_enables_middle_button_double_click() {
    let m = Config::default().setting.mouse;
    assert!(m.middle.enabled, "全新安装默认开中键");
    assert_eq!(m.middle.clicks, 2, "全新安装默认中键双击");
    assert!(m.middle.modifiers.is_empty());
    assert!(m.allow_click_restore, "默认允许再按一次恢复");
    assert_eq!(m.multi_click_ms, DEFAULT_MULTI_CLICK_MS);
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
    assert!(c.setting.mouse.allow_click_restore);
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
    assert_eq!(c.setting.mouse.multi_click_ms, DEFAULT_MULTI_CLICK_MS);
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
    let paths: Vec<&str> = c.process_rules.iter().map(|r| r.path.as_str()).collect();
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
        Setting::default().hide_config_after_hide,
        "配置窗口默认跟着一起藏"
    );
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

/// 「什么都没配」的配置文件：除 mouse 全关外，其余同默认值。
fn setting_from_old_file() -> Setting {
    Setting {
        mouse: MouseSetting::all_off(),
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
    assert_eq!(c.window_rules.len(), 1);
    assert_eq!(c.window_rules[0].title, "已存在");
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
    assert_eq!(c.process_rules.len(), 2);
    assert!(!c.process_rules[0].is_regex());
    assert!(c.process_rules[1].is_regex());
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
    assert_eq!(c, Config::default());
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
fn top_level_rules_are_mirrored_into_active_deck() {
    // 旧版界面/手改文件只动顶层规则时，归一后当前工作区跟着顶层走。
    let json = r#"{
        "window_rules": [{"title": "A", "hwnd": 1}],
        "decks": [
            {"id": "default", "window_rules": []},
            {"id": "work", "window_rules": [{"title": "B", "hwnd": 2}]}
        ],
        "active_deck": "default"
    }"#;
    let c = Config::from_json(json).unwrap();
    assert_eq!(
        c.decks[0].window_rules, c.window_rules,
        "启用工作区以顶层为准"
    );
    assert_eq!(
        c.decks[1].window_rules[0].title, "B",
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
    // 用户手上那套设置成为全局配置；默认工作区一项都不覆盖，它就是全局本身。
    let c = Config::from_json(sample_json()).unwrap();
    assert_eq!(c.global_scope, DeckScope::capture(&c.hotkey, &c.setting));
    assert!(
        c.decks[0].overrides.is_empty(),
        "迁移出的工作区不该带覆盖项"
    );
}

#[test]
fn scope_round_trips_through_capture_and_apply() {
    // 取自非默认值的配置，逐字段核对 capture/apply 没有漏项。
    let source = Config::from_json(sample_json()).unwrap();
    let scope = DeckScope::capture(&source.hotkey, &source.setting);
    let mut hotkey = Hotkey::default();
    let mut setting = Setting::default();
    scope.apply(&mut hotkey, &mut setting);
    assert_eq!(DeckScope::capture(&hotkey, &setting), scope);
}

#[test]
fn applying_a_scope_leaves_shared_settings_alone() {
    let mut setting = Setting {
        language: "en".to_string(),
        log_level: LOG_LEVEL_DEBUG.to_string(),
        tray_enabled: false,
        autostart_admin: true,
        ..Setting::default()
    };
    let mut hotkey = Hotkey {
        close_hotkey: "Win+F12".to_string(),
        deck_cycle_hotkey: "Ctrl+Tab".to_string(),
        ..Hotkey::default()
    };
    let scope = DeckScope {
        hide_hotkey: "Ctrl+9".to_string(),
        freeze_after_hide: true,
        ..DeckScope::default()
    };
    scope.apply(&mut hotkey, &mut setting);

    assert_eq!(hotkey.hide_hotkey, "Ctrl+9", "工作区级字段被覆盖");
    assert!(setting.freeze_after_hide);
    assert_eq!(setting.language, "en", "通用设置不受切换影响");
    assert_eq!(setting.log_level, LOG_LEVEL_DEBUG);
    assert!(!setting.tray_enabled);
    assert!(setting.autostart_admin);
    assert_eq!(hotkey.close_hotkey, "Win+F12", "关闭核心是应用级热键");
    assert_eq!(hotkey.deck_cycle_hotkey, "Ctrl+Tab", "循环切换键全局共享");
}

/// 没覆盖的项一律跟着全局走——这正是「使用全局配置」的含义。
#[test]
fn a_deck_without_overrides_follows_the_global_scope() {
    let global = DeckScope {
        hide_hotkey: "Ctrl+G".to_string(),
        freeze_after_hide: true,
        ..DeckScope::default()
    };
    assert_eq!(DeckOverrides::default().resolve(&global), global);
}

#[test]
fn an_override_wins_over_the_global_scope_field_by_field() {
    let global = DeckScope {
        hide_hotkey: "Ctrl+G".to_string(),
        freeze_after_hide: true,
        ..DeckScope::default()
    };
    let overrides = DeckOverrides {
        hide_hotkey: Some("Ctrl+9".to_string()),
        ..DeckOverrides::default()
    };
    let got = overrides.resolve(&global);
    assert_eq!(got.hide_hotkey, "Ctrl+9", "覆盖过的用自己的");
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
    assert_eq!(overrides.hide_hotkey, None, "没动过的项仍旧用全局");
}

/// 没动过的项不该因为一次回写就被钉成覆盖，否则全局从此改不动它。
#[test]
fn merge_changes_leaves_untouched_fields_following_global() {
    let mut global = DeckScope::default();
    let mut overrides = DeckOverrides::default();
    let effective = overrides.resolve(&global);
    overrides.merge_changes(&effective, &effective);
    assert!(overrides.is_empty(), "一项都没变就不该产生覆盖");

    global.hide_hotkey = "Ctrl+G".to_string();
    assert_eq!(overrides.resolve(&global).hide_hotkey, "Ctrl+G");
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
