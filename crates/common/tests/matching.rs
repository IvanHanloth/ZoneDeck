//! 规则匹配的用例：窗口 / 进程规则、白名单、内置冻结守卫、正则宽泛度。
//!
//! 只用公开 API，故放集成测试目录；触及模块内部的用例请留在模块自己的 `tests.rs`。

use zonedeck_common::NO_TITLE;
use zonedeck_common::matching::*;
use zonedeck_common::model::{ProcessRule, WhitelistRule, WindowInfo, WindowRule};

fn win(title: &str, hwnd: i64, process: &str, pid: u32, path: &str) -> WindowInfo {
    WindowInfo::new(title, hwnd, process, pid, path)
}

#[test]
fn window_rule_live_matches_by_hwnd() {
    let rule = WindowRule::from_window(&win("微信", 10, "WeChat.exe", 100, "C:\\WeChat.exe"));
    let windows = vec![
        win("微信", 10, "WeChat.exe", 100, "C:\\WeChat.exe"),
        win("记事本", 20, "notepad.exe", 200, "C:\\notepad.exe"),
    ];
    match resolve_window_rule(&rule, &windows) {
        WindowResolution::Live(w) => assert_eq!(w.hwnd, 10),
        other => panic!("应命中 Live，实际 {other:?}"),
    }
}

#[test]
fn window_rule_hwnd_recycled_to_other_process_is_not_live() {
    let rule = WindowRule::from_window(&win("微信", 10, "WeChat.exe", 100, "C:\\WeChat.exe"));
    let windows = vec![win("别的窗口", 10, "other.exe", 200, "C:\\other.exe")];
    assert_eq!(
        resolve_window_rule(&rule, &windows),
        WindowResolution::Missing
    );
}

#[test]
fn window_rule_reacquires_by_title_and_path_when_hwnd_changed() {
    let rule = WindowRule::from_window(&win("微信", 10, "WeChat.exe", 100, "C:\\WeChat.exe"));
    let windows = vec![win("微信", 99, "WeChat.exe", 300, "C:\\WeChat.exe")];
    match resolve_window_rule(&rule, &windows) {
        WindowResolution::Reacquired(w) => assert_eq!(w.hwnd, 99, "应回填新句柄"),
        other => panic!("应命中 Reacquired，实际 {other:?}"),
    }
}

#[test]
fn window_rule_missing_when_closed() {
    let rule = WindowRule::from_window(&win("微信", 10, "WeChat.exe", 100, "C:\\WeChat.exe"));
    let windows = vec![win("记事本", 20, "notepad.exe", 200, "C:\\notepad.exe")];
    assert_eq!(
        resolve_window_rule(&rule, &windows),
        WindowResolution::Missing
    );
}

#[test]
fn window_rule_no_title_does_not_reacquire_on_title() {
    let rule = WindowRule::from_window(&win(NO_TITLE, 10, "a.exe", 100, "C:\\a.exe"));
    let windows = vec![win(NO_TITLE, 77, "a.exe", 200, "C:\\a.exe")];
    assert_eq!(
        resolve_window_rule(&rule, &windows),
        WindowResolution::Missing
    );
}

#[test]
fn window_regex_matches_multiple_titles() {
    let rule = WindowRule::from_regex("^项目.*");
    let windows = vec![
        win("项目 A - 编辑器", 1, "code.exe", 1, "C:\\code.exe"),
        win("项目 B - 编辑器", 2, "code.exe", 2, "C:\\code.exe"),
        win("音乐", 3, "music.exe", 3, "C:\\music.exe"),
    ];
    match resolve_window_rule(&rule, &windows) {
        WindowResolution::Regex(hits) => {
            assert_eq!(hits.len(), 2, "应命中两个以「项目」开头的窗口");
        }
        other => panic!("应命中 Regex，实际 {other:?}"),
    }
}

#[test]
fn window_regex_invalid_pattern_matches_nothing() {
    let rule = WindowRule::from_regex("(");
    let windows = vec![win("任意", 1, "a.exe", 1, "C:\\a.exe")];
    assert_eq!(
        resolve_window_rule(&rule, &windows),
        WindowResolution::Regex(Vec::new())
    );
}

#[test]
fn process_rule_exact_hides_all_windows_of_path() {
    let rule = ProcessRule::from_window(&win("窗口一", 1, "game.exe", 1, "C:\\game.exe"));
    let windows = vec![
        win("窗口一", 1, "game.exe", 1, "C:\\game.exe"),
        win("窗口二", 2, "game.exe", 2, "C:\\game.exe"),
        win("记事本", 3, "notepad.exe", 3, "C:\\notepad.exe"),
    ];
    let hits = match_process_rule(&rule, &windows);
    assert_eq!(hits.len(), 2, "应命中同一 exe 的两个窗口");
}

#[test]
fn process_rule_falls_back_to_name_when_the_path_is_unavailable() {
    // 反作弊进程拒绝 OpenProcess，枚举只拿得到映像名。
    let rule = ProcessRule::from_window(&win("魔兽世界", 1, "Wow.exe", 100, ""));
    assert!(rule.by_name, "查不到路径时应自动按映像名匹配");
    let windows = vec![
        win("魔兽世界", 1, "Wow.exe", 100, ""),
        win("聊天", 2, "Wow.exe", 100, ""),
        win("记事本", 3, "notepad.exe", 3, "C:\\notepad.exe"),
    ];
    assert_eq!(
        match_process_rule(&rule, &windows).len(),
        2,
        "应命中同一进程的两个窗口"
    );
}

#[test]
fn process_rule_empty_path_matches_nothing() {
    let orphan = win("无路径窗口", 1, "", 1, "");
    let rule = ProcessRule::from_window(&orphan);
    let windows = vec![orphan.clone()];
    assert!(
        match_process_rule(&rule, &windows).is_empty(),
        "空路径规则不应命中任何窗口"
    );
}

#[test]
fn process_rule_exact_match_ignores_case() {
    let rule = ProcessRule::from_window(&win("窗口", 1, "Game.exe", 1, "C:\\Games\\Game.exe"));
    let windows = vec![win("窗口", 1, "GAME.EXE", 1, "c:\\games\\GAME.EXE")];
    assert_eq!(
        match_process_rule(&rule, &windows).len(),
        1,
        "盘符与文件名的大小写差异不应让规则失配"
    );
}

#[test]
fn process_rule_by_name_match_ignores_case() {
    let mut rule = ProcessRule::from_window(&win("窗口", 1, "Game.exe", 1, "C:\\Game.exe"));
    rule.by_name = true;
    let windows = vec![win("窗口", 1, "GAME.EXE", 1, "D:\\别处\\GAME.EXE")];
    assert_eq!(match_process_rule(&rule, &windows).len(), 1);
}

#[test]
fn window_rule_live_check_ignores_path_case() {
    let rule = WindowRule::from_window(&win("微信", 10, "WeChat.exe", 100, "C:\\WeChat.exe"));
    let windows = vec![win("微信", 10, "WECHAT.EXE", 100, "c:\\WECHAT.EXE")];
    match resolve_window_rule(&rule, &windows) {
        WindowResolution::Live(w) => assert_eq!(w.hwnd, 10),
        other => panic!("大小写差异不应让句柄校验失败，实际 {other:?}"),
    }
}

#[test]
fn window_rule_reacquire_ignores_path_case() {
    let rule = WindowRule::from_window(&win("微信", 10, "WeChat.exe", 100, "C:\\WeChat.exe"));
    let windows = vec![win("微信", 99, "WECHAT.EXE", 300, "c:\\WECHAT.EXE")];
    match resolve_window_rule(&rule, &windows) {
        WindowResolution::Reacquired(w) => assert_eq!(w.hwnd, 99),
        other => panic!("大小写差异不应让追溯失败，实际 {other:?}"),
    }
}

#[test]
fn window_rule_reacquire_by_process_name_ignores_case() {
    let mut rule = WindowRule::from_window(&win("微信", 10, "WeChat.exe", 100, "C:\\WeChat.exe"));
    rule.path = String::new();
    let windows = vec![win("微信", 99, "WECHAT.EXE", 300, "C:\\WeChat.exe")];
    assert!(
        matches!(
            resolve_window_rule(&rule, &windows),
            WindowResolution::Reacquired(_)
        ),
        "进程名的大小写差异不应让追溯失败"
    );
}

#[test]
fn regex_results_are_stable_across_repeated_calls() {
    let mut rule = ProcessRule::from_window(&win("窗口", 1, "a.exe", 1, "C:\\a.exe"));
    rule.regex = Some("^C:\\\\a\\.exe$".to_string());
    let windows = vec![
        win("窗口", 1, "a.exe", 1, "C:\\a.exe"),
        win("别的", 2, "b.exe", 2, "C:\\b.exe"),
    ];
    let first = match_process_rule(&rule, &windows).len();
    assert_eq!(first, 1);
    for _ in 0..3 {
        assert_eq!(
            match_process_rule(&rule, &windows).len(),
            first,
            "缓存命中不得改变匹配结果"
        );
    }
}

#[test]
fn invalid_regex_stays_invalid_across_calls() {
    assert!(!regex_is_valid("(unclosed"));
    assert!(!regex_is_valid("(unclosed"));
    assert_eq!(regex_breadth("(unclosed"), None);
}

#[test]
fn scope_excludes_background_and_untitled_by_default() {
    let visible_titled = win("有标题", 1, "a.exe", 1, "C:\\a.exe");
    let untitled = win(NO_TITLE, 2, "a.exe", 1, "C:\\a.exe");
    let background = win("后台", 3, "a.exe", 1, "C:\\a.exe").with_visibility(false);

    assert!(in_scope(&visible_titled, false, false));
    assert!(!in_scope(&untitled, false, false), "默认应排除无标题窗口");
    assert!(!in_scope(&background, false, false), "默认应排除后台窗口");
    assert!(in_scope(&untitled, true, false), "放开后应纳入无标题窗口");
    assert!(in_scope(&background, false, true), "放开后应纳入后台窗口");
}

#[test]
fn window_regex_respects_scope() {
    let windows = vec![
        win("项目 A", 1, "code.exe", 1, "C:\\code.exe"),
        win("项目 B", 2, "code.exe", 2, "C:\\code.exe").with_visibility(false),
    ];
    let mut rule = WindowRule::from_regex("^项目");
    assert_eq!(
        resolve_window_rule(&rule, &windows),
        WindowResolution::Regex(vec![&windows[0]]),
        "默认只匹配可见窗口"
    );

    rule.include_background = true;
    match resolve_window_rule(&rule, &windows) {
        WindowResolution::Regex(hits) => assert_eq!(hits.len(), 2, "放开后台后应命中两个"),
        other => panic!("应为 Regex，实际 {other:?}"),
    }
}

#[test]
fn process_rule_includes_untitled_windows_by_default() {
    let windows = vec![
        win("主窗口", 1, "game.exe", 1, "C:\\game.exe"),
        win(NO_TITLE, 2, "game.exe", 1, "C:\\game.exe"),
    ];
    let rule = ProcessRule::from_window(&windows[0]);
    assert_eq!(match_process_rule(&rule, &windows).len(), 2);
}

#[test]
fn process_rule_excludes_background_windows_by_default() {
    let windows = vec![
        win("主窗口", 1, "game.exe", 1, "C:\\game.exe"),
        win("隐着的", 2, "game.exe", 1, "C:\\game.exe").with_visibility(false),
    ];
    let rule = ProcessRule::from_window(&windows[0]);
    let hits = match_process_rule(&rule, &windows);
    assert_eq!(hits.len(), 1, "默认不纳入后台窗口，避免恢复时误显示");
    assert_eq!(hits[0].hwnd, 1);
}

#[test]
fn process_rule_by_name_ignores_install_path() {
    let windows = vec![
        win(
            "微信 A",
            1,
            "WeChat.exe",
            1,
            "C:\\Program Files\\WeChat.exe",
        ),
        win("微信 B", 2, "WeChat.exe", 2, "D:\\另一个位置\\WeChat.exe"),
        win("记事本", 3, "notepad.exe", 3, "C:\\notepad.exe"),
    ];
    let mut rule = ProcessRule::from_window(&windows[0]);
    assert_eq!(
        match_process_rule(&rule, &windows).len(),
        1,
        "按路径匹配只命中同一路径"
    );

    rule.by_name = true;
    let hits = match_process_rule(&rule, &windows);
    assert_eq!(hits.len(), 2, "按文件名匹配应命中不同目录下的同名程序");
}

#[test]
fn process_regex_by_name_matches_file_name_only() {
    let windows = vec![
        win("微信", 1, "WeChat.exe", 1, "D:\\Program Files\\WeChat.exe"),
        win("记事本", 2, "notepad.exe", 2, "C:\\notepad.exe"),
    ];
    let mut rule = ProcessRule::from_regex("(?i)^wechat");
    rule.by_name = true;
    let hits = match_process_rule(&rule, &windows);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].process, "WeChat.exe");
}

#[test]
fn process_regex_matches_by_path() {
    let rule = ProcessRule::from_regex(r"(?i)\\wechat\.exe$");
    let windows = vec![
        win("微信", 1, "WeChat.exe", 1, "D:\\Program Files\\WeChat.exe"),
        win("记事本", 2, "notepad.exe", 2, "C:\\notepad.exe"),
    ];
    let hits = match_process_rule(&rule, &windows);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].process, "WeChat.exe");
}

#[test]
fn regex_validity_helper() {
    assert!(regex_is_valid("^foo.*$"));
    assert!(!regex_is_valid("("));
}

/// 便捷构造：一条按文件名匹配、只开指定模式的白名单条目。
fn allow(process: &str, mode: IgnoreMode) -> WhitelistRule {
    let w = win("", 0, process, 0, &format!("C:\\{process}"));
    let mut r = WhitelistRule::from_window(&w);
    match mode {
        IgnoreMode::Hide => r.ignore_hide = true,
        IgnoreMode::Freeze => r.ignore_freeze = true,
        IgnoreMode::Mute => r.ignore_mute = true,
    }
    r
}

#[test]
fn ignore_modes_are_independent() {
    let rules = [allow("explorer.exe", IgnoreMode::Hide)];
    let (path, name) = ("C:\\Windows\\explorer.exe", "explorer.exe");
    assert!(is_ignored(&rules, path, name, IgnoreMode::Hide));
    assert!(
        !is_ignored(&rules, path, name, IgnoreMode::Mute),
        "只勾了忽略隐藏，不应连带忽略静音"
    );
    assert!(
        !is_ignored(&rules, path, name, IgnoreMode::Freeze),
        "只勾了忽略隐藏，不应连带忽略冻结"
    );
}

#[test]
fn ignore_by_name_is_case_insensitive_and_path_agnostic() {
    let rules = [allow("Explorer.EXE", IgnoreMode::Hide)];
    assert!(
        is_ignored(
            &rules,
            "D:\\另一个位置\\explorer.exe",
            "explorer.exe",
            IgnoreMode::Hide
        ),
        "Windows 文件名大小写不敏感，且按文件名匹配应忽略安装目录"
    );
}

#[test]
fn ignore_by_path_needs_the_exact_location() {
    let mut rule = allow("explorer.exe", IgnoreMode::Hide);
    rule.by_name = false;
    rule.path = "C:\\Windows\\explorer.exe".to_string();
    let rules = [rule];
    assert!(is_ignored(
        &rules,
        "c:\\windows\\explorer.exe",
        "explorer.exe",
        IgnoreMode::Hide
    ));
    assert!(
        !is_ignored(
            &rules,
            "D:\\别处\\explorer.exe",
            "explorer.exe",
            IgnoreMode::Hide
        ),
        "按路径匹配不应命中别处的同名程序"
    );
    assert!(
        !is_ignored(&rules, "", "explorer.exe", IgnoreMode::Hide),
        "查不到路径时按路径匹配的条目不命中"
    );
}

#[test]
fn ignore_regex_matches_chosen_subject() {
    let mut by_name = WhitelistRule::from_regex("(?i)^wechat");
    by_name.ignore_mute = true;
    assert!(is_ignored(
        &[by_name],
        "D:\\Program Files\\WeChat.exe",
        "WeChat.exe",
        IgnoreMode::Mute
    ));

    let mut by_path = WhitelistRule::from_regex(r"(?i)^c:\\windows\\");
    by_path.by_name = false;
    by_path.ignore_hide = true;
    let rules = [by_path];
    assert!(is_ignored(
        &rules,
        "C:\\Windows\\explorer.exe",
        "explorer.exe",
        IgnoreMode::Hide
    ));
    assert!(!is_ignored(
        &rules,
        "D:\\Games\\a.exe",
        "a.exe",
        IgnoreMode::Hide
    ));
}

#[test]
fn invalid_ignore_regex_matches_nothing() {
    let mut rule = WhitelistRule::from_regex("(");
    rule.ignore_hide = true;
    assert!(
        !is_ignored(&[rule], "C:\\a.exe", "a.exe", IgnoreMode::Hide),
        "写坏的正则不应意外放行一切"
    );
}

/// 这条保护不依赖任何用户配置。
#[test]
fn builtin_guards_block_freezing_the_core_with_empty_whitelist() {
    for name in ["ZoneDeck.exe", "core.exe"] {
        assert!(
            is_ignored(&[], "D:\\安装目录\\", name, IgnoreMode::Freeze),
            "{name} 必须恒被排除在冻结之外"
        );
        assert!(is_builtin_freeze_guarded(&name.to_ascii_uppercase()));
    }
    assert!(!is_builtin_freeze_guarded("explorer.exe"));
}

/// 配置程序可冻结，但仍要认得出它，隐藏与唤醒都靠这个判定。
#[test]
fn the_config_program_is_recognised_but_no_longer_freeze_guarded() {
    for name in CONFIG_IMAGE_NAMES {
        assert!(is_config_image(&name.to_ascii_uppercase()));
        assert!(!is_builtin_freeze_guarded(name), "{name} 不再免疫冻结");
        assert!(!is_ignored(&[], "D:\\安装目录\\", name, IgnoreMode::Freeze));
    }
    assert!(!is_config_image("explorer.exe"));
}

/// 内置保护只挡冻结。
#[test]
fn builtin_guards_do_not_leak_into_other_modes() {
    assert!(!is_ignored(
        &[],
        "C:\\a\\ZoneDeck.exe",
        "ZoneDeck.exe",
        IgnoreMode::Hide
    ));
    assert!(!is_ignored(
        &[],
        "C:\\a\\ZoneDeck.exe",
        "ZoneDeck.exe",
        IgnoreMode::Mute
    ));
}

#[test]
fn needs_paths_only_when_a_relevant_rule_matches_by_path() {
    let by_name = [allow("a.exe", IgnoreMode::Freeze)];
    assert!(!whitelist_needs_paths(&by_name, IgnoreMode::Freeze));

    let mut by_path = allow("a.exe", IgnoreMode::Freeze);
    by_path.by_name = false;
    assert!(whitelist_needs_paths(
        &[by_path.clone()],
        IgnoreMode::Freeze
    ));
    assert!(
        !whitelist_needs_paths(&[by_path], IgnoreMode::Hide),
        "该条目没勾忽略隐藏，隐藏模式无需查路径"
    );
}

#[test]
fn breadth_samples_are_deterministic_and_well_shaped() {
    let a = breadth_samples();
    assert_eq!(a.len(), BREADTH_SAMPLES);
    assert_eq!(a, breadth_samples(), "定种：两次生成必须完全一致");
    assert!(a.iter().all(|s| !s.is_empty()), "样本不得为空串");

    let unique: std::collections::HashSet<&String> = a.iter().collect();
    assert!(
        unique.len() > BREADTH_SAMPLES * 9 / 10,
        "样本应基本互不相同"
    );
    let paths = a.iter().filter(|s| s.contains('\\')).count();
    assert!(
        (40..=80).contains(&paths),
        "约三成样本应为路径形状，实际 {paths}"
    );
}

#[test]
fn broad_patterns_are_flagged_and_specific_ones_are_not() {
    for broad in [".*", "", "^", ".", "(?s).*", "[\\s\\S]*"] {
        assert!(
            regex_is_broad(broad),
            "{broad:?} 能命中几乎一切，应判为过宽"
        );
    }
    for narrow in [
        ".*微信.*",
        "(?i)^wechat",
        r"(?i)\\chrome\.exe$",
        "^项目.*",
        r".*\.exe$",
    ] {
        assert!(
            !regex_is_broad(narrow),
            "{narrow:?} 只命中特定目标，不应判为过宽"
        );
    }
}

#[test]
fn breadth_reports_counts_and_rejects_invalid_patterns() {
    assert_eq!(regex_breadth(".*"), Some(BREADTH_SAMPLES), "命中全部样本");
    assert_eq!(regex_breadth("(").as_ref(), None, "写坏的正则无从判定");
    assert!(!regex_is_broad("("), "无法编译时不判过宽");
    assert_eq!(
        regex_breadth("这段文字不可能出现在样本里"),
        Some(0),
        "命中不到任何样本"
    );
    assert_eq!(BREADTH_LIMIT, 100, "阈值为样本数的一半");
}

/// 一键绑定的候选：只收用户此刻真的在看的窗口。
#[test]
fn capture_keeps_only_visible_titled_windows() {
    let windows = vec![
        win("微信", 10, "WeChat.exe", 100, "C:\\WeChat.exe"),
        win("后台的", 11, "bg.exe", 101, "C:\\bg.exe").with_visibility(false),
        win(NO_TITLE, 12, "x.exe", 102, "C:\\x.exe"),
        win("", 13, "y.exe", 103, "C:\\y.exe"),
    ];
    let got = capturable_windows(&windows, &[]);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].title, "微信");
}

/// 绑上自家核心等于自断热键，绝不能收进来。
#[test]
fn capture_skips_zonedecks_own_windows() {
    let windows = vec![
        win("ZoneDeck", 10, "ZoneDeck.exe", 100, "C:\\ZoneDeck.exe"),
        win("设置", 11, "config.exe", 101, "C:\\config.exe"),
        win("记事本", 12, "notepad.exe", 102, "C:\\notepad.exe"),
    ];
    let got = capturable_windows(&windows, &[]);
    assert_eq!(got.len(), 1, "只该留下记事本: {got:?}");
    assert_eq!(got[0].process, "notepad.exe");
}

#[test]
fn capture_honours_the_hide_whitelist() {
    let windows = vec![
        win("此电脑", 10, "explorer.exe", 100, "C:\\explorer.exe"),
        win("记事本", 11, "notepad.exe", 101, "C:\\notepad.exe"),
    ];
    let whitelist = vec![WhitelistRule {
        process: "explorer.exe".to_string(),
        path: String::new(),
        regex: None,
        by_name: true,
        ignore_hide: true,
        ignore_freeze: false,
        ignore_mute: false,
    }];
    let got = capturable_windows(&windows, &whitelist);
    assert_eq!(got.len(), 1);
    assert_eq!(
        got[0].process, "notepad.exe",
        "声明忽略隐藏的程序不该被收进来"
    );
}

/// 只忽略冻结、没忽略隐藏的白名单项，不影响一键绑定。
#[test]
fn capture_ignores_whitelist_entries_that_only_skip_freezing() {
    let windows = vec![win("游戏", 10, "game.exe", 100, "C:\\game.exe")];
    let whitelist = vec![WhitelistRule {
        process: "game.exe".to_string(),
        path: String::new(),
        regex: None,
        by_name: true,
        ignore_hide: false,
        ignore_freeze: true,
        ignore_mute: false,
    }];
    assert_eq!(capturable_windows(&windows, &whitelist).len(), 1);
}

#[test]
fn a_rule_still_covers_its_window_after_the_app_restarts() {
    // 重启后句柄换了，但路径与标题不变——不该再建一条重复规则。
    let before = win("微信", 10, "WeChat.exe", 100, "C:\\WeChat.exe");
    let rule = WindowRule::from_window(&before);
    let after = win("微信", 999, "WeChat.exe", 777, "C:\\WeChat.exe");
    assert!(window_rule_covers(&rule, &after), "换了句柄仍是同一个窗口");
}

#[test]
fn a_rule_does_not_cover_a_different_window_of_the_same_app() {
    let rule = WindowRule::from_window(&win("微信", 10, "WeChat.exe", 100, "C:\\WeChat.exe"));
    let other = win("文件传输助手", 11, "WeChat.exe", 100, "C:\\WeChat.exe");
    assert!(
        !window_rule_covers(&rule, &other),
        "同程序的另一个窗口是另一条规则"
    );
}

#[test]
fn a_regex_rule_never_counts_as_covering() {
    let rule = WindowRule::from_regex(".*");
    let w = win("微信", 10, "WeChat.exe", 100, "C:\\WeChat.exe");
    assert!(
        !window_rule_covers(&rule, &w),
        "正则命中面是动态的，不参与去重"
    );
}

#[test]
fn a_pathless_rule_falls_back_to_the_handle_alone() {
    // 反作弊进程查不到路径，此时只有句柄可比。
    let mut rule = WindowRule::from_window(&win("游戏", 10, "game.exe", 100, ""));
    rule.path = String::new();
    assert!(window_rule_covers(
        &rule,
        &win("游戏", 10, "game.exe", 100, "")
    ));
    assert!(!window_rule_covers(
        &rule,
        &win("游戏", 11, "game.exe", 100, "")
    ));
}

#[test]
fn capture_deduplicates_by_handle() {
    let w = win("微信", 10, "WeChat.exe", 100, "C:\\WeChat.exe");
    let got = capturable_windows(&[w.clone(), w], &[]);
    assert_eq!(got.len(), 1);
}
