//! [`super`] 的用例：目标解析、隐藏计划、恢复、领养与工作区寄存。
//!
//! 副作用一律走 `MockEffects`，窗口一律走 `MockWm`，因而不需要真实窗口会话。

use super::*;
use std::cell::RefCell;
use std::collections::HashMap;

use crate::ports::Frame;
use zonedeck_common::{ProcessRule, WindowRule};

fn win(title: &str, hwnd: i64, process: &str, path: &str) -> WindowInfo {
    WindowInfo::new(title, hwnd, process, hwnd as u32, path)
}

/// 与 `win` 相同，但可指定 PID。
fn win_pid(title: &str, hwnd: i64, process: &str, pid: u32, path: &str) -> WindowInfo {
    WindowInfo::new(title, hwnd, process, pid, path)
}

fn wrule(title: &str, hwnd: i64, process: &str, path: &str) -> WindowRule {
    WindowRule::from_window(&win(title, hwnd, process, path))
}

/// 断言用：目标列表压缩为 (hwnd, pid) 序列。
fn ids(targets: &[Target]) -> Vec<(i64, u32)> {
    targets.iter().map(|t| (t.hwnd, t.pid)).collect()
}

/// Mock 里进程创建时刻的默认值：`1000 + pid`。
fn start_of(pid: u32) -> i64 {
    1000 + pid as i64
}

/// 复刻 agent 的隐藏编排。
fn do_hide<W: WindowManager, E: Effects>(
    controller: &mut HideController<W, E>,
    config: &mut Config,
) {
    let windows = controller.enumerate();
    let foreground = controller.foreground();
    let (targets, _) = resolve_targets(config, &windows, foreground);
    let dormant = dormant_pids(&targets, &windows);
    let plan = controller.plan_hide(
        &config.setting,
        &targets,
        &dormant,
        &dormant,
        &dormant,
        config.whitelist(),
    );
    controller.commit_hide(plan);
}

/// 工作区切换的基石：detach 把记录整体摘走，屏幕上的窗口一动不动。
#[test]
fn detach_takes_the_records_without_restoring_any_window() {
    let mut config = Config {
        window_rules: vec![wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe")],
        ..Default::default()
    };
    config.setting.freeze_after_hide = true;
    let wm = MockWm::new(
        vec![win_pid("微信", 10, "WeChat.exe", 500, "C:\\WeChat.exe")],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    do_hide(&mut controller, &mut config);
    assert!(!controller.wm.is_visible(10), "前提：窗口已被藏起来");
    assert!(controller.is_hidden());

    let dormant = controller.detach();

    assert!(!dormant.is_empty(), "记录应当被摘进抽屉");
    assert!(
        !controller.is_hidden(),
        "控制器已腾空，不再认为自己藏着东西"
    );
    assert!(
        !controller.wm.is_visible(10),
        "窗口必须保持隐藏：detach 只搬记录，不恢复窗口"
    );
    assert!(
        controller.effects.resumes.borrow().is_empty(),
        "detach 不得解冻任何进程"
    );
}

/// attach 把抽屉里的记录装回来并恢复，等价于「切回那个工作区」。
#[test]
fn attach_restores_exactly_what_was_detached() {
    let mut config = Config {
        window_rules: vec![wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe")],
        ..Default::default()
    };
    let wm = MockWm::new(
        vec![win_pid("微信", 10, "WeChat.exe", 500, "C:\\WeChat.exe")],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    do_hide(&mut controller, &mut config);
    let dormant = controller.detach();

    let outcome = controller.attach(dormant);

    assert_eq!(outcome.shown, 1);
    assert!(controller.wm.is_visible(10), "切回来窗口应重新出现");
    assert!(!controller.is_hidden(), "恢复完记录即清空");
}

/// 两个工作区各自的记录互不串台：切走 A、藏起 B、再切回 A，
/// 只有 A 的窗口被恢复，B 的仍藏着。
#[test]
fn two_decks_keep_their_hidden_windows_apart() {
    let wm = MockWm::new(
        vec![
            win_pid("微信", 10, "WeChat.exe", 500, "C:\\WeChat.exe"),
            win_pid("Steam", 20, "steam.exe", 600, "C:\\steam.exe"),
        ],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());

    // 工作区 A 藏起微信，随即被切走。
    let mut deck_a = Config {
        window_rules: vec![wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe")],
        ..Default::default()
    };
    do_hide(&mut controller, &mut deck_a);
    let stash_a = controller.detach();

    // 工作区 B 藏起 Steam。
    let mut deck_b = Config {
        window_rules: vec![wrule("Steam", 20, "steam.exe", "C:\\steam.exe")],
        ..Default::default()
    };
    do_hide(&mut controller, &mut deck_b);
    assert!(!controller.wm.is_visible(10), "A 的窗口仍该藏着");
    assert!(!controller.wm.is_visible(20));

    // 切回 A：收起 B，装回 A。
    let stash_b = controller.detach();
    controller.attach(stash_a);

    assert!(controller.wm.is_visible(10), "A 的窗口回来了");
    assert!(
        !controller.wm.is_visible(20),
        "B 的窗口不该被 A 的恢复顺带弹出来"
    );
    assert!(!stash_b.is_empty(), "B 的记录仍在它自己的抽屉里");
}

/// 配置窗口不归属任何工作区：规则明明命中了，也不该被当作目标。
/// 否则切到那个工作区就可能再也打不开设置界面。
#[test]
fn the_config_window_is_never_a_rule_target() {
    let mut config = Config {
        window_rules: vec![wrule("ZoneDeck 设置", 10, "config.exe", "C:\\config.exe")],
        process_rules: vec![ProcessRule::from_regex(".*config\\\\.exe")],
        ..Default::default()
    };
    config.setting.hide_config_after_hide = false;
    config.setting.hide_current = false;
    let windows = vec![win_pid(
        "ZoneDeck 设置",
        10,
        "config.exe",
        500,
        "C:\\config.exe",
    )];

    let (targets, _) = resolve_targets(&mut config, &windows, 0);
    assert!(targets.is_empty(), "配置窗口不该被规则卷进来: {targets:?}");
}

/// 「隐藏当前窗口」也不该把配置窗口捎带上。
#[test]
fn the_config_window_is_not_hidden_as_the_foreground_window() {
    let mut config = Config::default();
    config.setting.hide_config_after_hide = false;
    config.setting.hide_current = true;
    let windows = vec![win_pid(
        "ZoneDeck 设置",
        10,
        "config.exe",
        500,
        "C:\\config.exe",
    )];

    let (targets, _) = resolve_targets(&mut config, &windows, 10);
    assert!(
        targets.is_empty(),
        "前台是配置窗口时也不该动它: {targets:?}"
    );
}

/// 排除只针对工作区；那个专门的全局开关照常把配置窗口藏起来。
#[test]
fn the_dedicated_switch_still_hides_the_config_window() {
    let mut config = Config::default();
    config.setting.hide_config_after_hide = true;
    config.setting.hide_current = false;
    let windows = vec![win_pid(
        "ZoneDeck 设置",
        10,
        "config.exe",
        500,
        "C:\\config.exe",
    )];

    let (targets, _) = resolve_targets(&mut config, &windows, 0);
    assert_eq!(ids(&targets), vec![(10, 500)], "该开关是配置窗口唯一的入口");
}

/// 托盘「设置」要能把抽屉里扣着的配置窗口放出来：
/// 定向释放某个 PID，同一份记录里的其他窗口原样留着。
#[test]
fn a_stashed_record_can_release_just_one_process() {
    let mut config = Config {
        window_rules: vec![
            wrule("设置", 10, "config.exe", "C:\\config.exe"),
            wrule("Steam", 20, "steam.exe", "C:\\steam.exe"),
        ],
        ..Default::default()
    };
    config.setting.hide_config_after_hide = false;
    let wm = MockWm::new(
        vec![
            win_pid("设置", 10, "config.exe", 500, "C:\\config.exe"),
            win_pid("Steam", 20, "steam.exe", 600, "C:\\steam.exe"),
        ],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    // 直接建记录，绕开「配置窗口不进规则」那道过滤——这里要验的是释放。
    let targets = vec![
        Target::from_window(&win_pid("设置", 10, "config.exe", 500, "C:\\config.exe")),
        Target::from_window(&win_pid("Steam", 20, "steam.exe", 600, "C:\\steam.exe")),
    ];
    let plan = controller.plan_hide(&config.setting, &targets, &[], &[], &[], &[]);
    controller.commit_hide(plan);

    // 切走工作区：记录进抽屉。
    let stashed = controller.detach();

    // 托盘「设置」：装上、只放配置窗口、再收回抽屉。
    controller.reattach(stashed);
    let released = controller.release_pids(&[500]);
    let back = controller.detach();

    assert_eq!(released, 1);
    assert!(controller.wm.is_visible(10), "配置窗口应被放出来");
    assert!(
        !controller.wm.is_visible(20),
        "同一份记录里的其他窗口照旧藏着"
    );
    assert_eq!(back.snapshot.hidden.len(), 1, "抽屉里只该剩 Steam");
    assert_eq!(back.snapshot.hidden[0].hwnd, 20);
}

/// 藏着的时候被别的东西改回可见了，恢复时就不该再动它——
/// 位置、形态都不碰，免得跟用户或程序自己抢。
#[test]
fn a_window_shown_by_someone_else_is_left_alone_on_restore() {
    let mut config = Config {
        window_rules: vec![
            wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe"),
            wrule("Steam", 20, "steam.exe", "C:\\steam.exe"),
        ],
        ..Default::default()
    };
    let wm = MockWm::new(
        vec![
            win_pid("微信", 10, "WeChat.exe", 500, "C:\\WeChat.exe"),
            win_pid("Steam", 20, "steam.exe", 600, "C:\\steam.exe"),
        ],
        0,
    );
    let moved = Placement {
        left: 5,
        top: 5,
        right: 405,
        bottom: 305,
        ..Placement::default()
    };
    wm.set_placement(
        10,
        Placement {
            left: 100,
            top: 100,
            right: 900,
            bottom: 700,
            ..Placement::default()
        },
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    do_hide(&mut controller, &mut config);

    // 别的东西把微信显示出来并挪了位置。
    controller.wm.show(10);
    controller.wm.set_placement(10, moved);
    controller.wm.moves.borrow_mut().clear();

    let outcome = controller.show();

    assert_eq!(outcome.foreign, 1, "微信应被认定为已不归我们摆布");
    assert_eq!(outcome.shown, 1, "Steam 照常恢复");
    assert_eq!(
        controller.wm.placement(10),
        Some(moved),
        "不得把它摆回旧位置"
    );
    assert!(
        !controller
            .wm
            .moves
            .borrow()
            .iter()
            .any(|m| m.ends_with(":10")),
        "不该对它下达任何显示指令: {:?}",
        controller.wm.moves.borrow()
    );
}

/// 压成最小化继续跟踪的窗口可见但屏幕上看不见，不算被外部改动。
#[test]
fn a_parked_window_is_not_mistaken_for_an_external_change() {
    let mut config = Config::default();
    config.setting.hide_current = false;
    config.window_rules = vec![wrule(
        "桌面歌词",
        10,
        "cloudmusic.exe",
        "C:\\cloudmusic.exe",
    )];
    let wm = MockWm::new(
        vec![win("桌面歌词", 10, "cloudmusic.exe", "C:\\cloudmusic.exe")],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    do_hide(&mut controller, &mut config);

    // 程序自我显示 → 升级压制为最小化，此后它可见但屏幕上看不见。
    controller.wm.show(10);
    assert_eq!(controller.on_external_show(10, &[]), ExternalShow::Rehidden);
    controller.wm.show(10);
    assert_eq!(
        controller.on_external_show(10, &[]),
        ExternalShow::KeptMinimized
    );

    let outcome = controller.show();
    assert_eq!(outcome.foreign, 0, "停在最小化不等于被外部恢复");
    assert_eq!(outcome.shown, 1, "它仍该被恢复出来");
}

/// 隐藏时记下位置，恢复时照着摆回去——这是「切回来就像没离开过」的地基。
#[test]
fn a_window_is_put_back_where_it_was() {
    let mut config = Config {
        window_rules: vec![wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe")],
        ..Default::default()
    };
    let wm = MockWm::new(
        vec![win_pid("微信", 10, "WeChat.exe", 500, "C:\\WeChat.exe")],
        0,
    );
    let original = Placement {
        left: 100,
        top: 50,
        right: 900,
        bottom: 650,
        ..Placement::default()
    };
    wm.set_placement(10, original);
    let mut controller = HideController::new(wm, MockEffects::default());

    do_hide(&mut controller, &mut config);
    // 藏着的时候被别的东西挪走了。
    controller.wm.set_placement(
        10,
        Placement {
            left: 0,
            top: 0,
            right: 300,
            bottom: 200,
            ..Placement::default()
        },
    );
    controller.show();

    assert_eq!(
        controller.wm.placement(10),
        Some(original),
        "恢复时应摆回隐藏前的位置"
    );
}

/// 贴靠在副屏右半边的窗口：普通形态的矩形还停在主屏。
fn snapped_on_second_screen() -> Placement {
    Placement {
        left: 100,
        top: 100,
        right: 900,
        bottom: 700,
        frame: Some(Frame {
            left: 2880,
            top: 0,
            right: 3840,
            bottom: 1040,
        }),
        work: Some(SECOND_SCREEN),
    }
}

/// 副屏的工作区。
const SECOND_SCREEN: Frame = Frame {
    left: 1920,
    top: 0,
    right: 3840,
    bottom: 1040,
};

/// 窗口没动，但那块屏幕的分辨率或任务栏变了：旧外框已不合适，须重新摆放。
#[test]
fn a_changed_screen_counts_as_moved() {
    let mut controller = hiding_a_snapped_window();
    let mut now = snapped_on_second_screen();
    now.work = Some(Frame {
        right: 3200,
        ..SECOND_SCREEN
    });
    controller.wm.placements.borrow_mut().insert(10, now);
    controller.show();
    assert_eq!(*controller.wm.placed.borrow(), [10]);
}

/// 藏着一个贴靠窗口的控制器，隐藏之前的摆放动作已清零。
fn hiding_a_snapped_window() -> HideController<MockWm, MockEffects> {
    let mut config = Config {
        window_rules: vec![wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe")],
        ..Default::default()
    };
    let wm = MockWm::new(
        vec![win_pid("微信", 10, "WeChat.exe", 500, "C:\\WeChat.exe")],
        0,
    );
    wm.set_placement(10, snapped_on_second_screen());
    let mut controller = HideController::new(wm, MockEffects::default());
    do_hide(&mut controller, &mut config);
    controller.wm.placed.borrow_mut().clear();
    controller
}

/// 没被挪动过的窗口不去摆它：重摆一次就会让副屏上贴靠的窗口跳到主屏。
#[test]
fn an_unmoved_window_is_never_repositioned() {
    let mut controller = hiding_a_snapped_window();
    assert_eq!(controller.show().shown, 1);
    assert!(controller.wm.placed.borrow().is_empty(), "热键恢复");

    let mut controller = hiding_a_snapped_window();
    let stash = controller.detach();
    assert_eq!(controller.attach(stash).shown, 1);
    assert!(controller.wm.placed.borrow().is_empty(), "切回工作区");

    let mut controller = hiding_a_snapped_window();
    assert_eq!(controller.hand_over(&[10], &[500]), 1);
    assert!(
        controller.wm.placed.borrow().is_empty(),
        "交给目标工作区放出来"
    );
}

/// 藏着期间真被挪走的，照记录摆回去。
#[test]
fn a_moved_snapped_window_is_put_back() {
    let mut controller = hiding_a_snapped_window();
    let mut moved = snapped_on_second_screen();
    moved.frame = Some(Frame {
        left: 0,
        top: 0,
        right: 960,
        bottom: 1040,
    });
    controller.wm.placements.borrow_mut().insert(10, moved);
    controller.show();
    assert_eq!(*controller.wm.placed.borrow(), [10]);
    assert_eq!(
        controller.wm.placement(10),
        Some(snapped_on_second_screen())
    );
}

/// 旧版恢复文件没记实际外框、或窗口此刻最小化着：改比普通形态的矩形。
#[test]
fn without_a_frame_the_normal_rect_decides() {
    let recorded: Placement =
        serde_json::from_str(r#"{"left":100,"top":100,"right":900,"bottom":700}"#).unwrap();
    assert_eq!(recorded.frame, None);
    assert!(snapped_on_second_screen().same_spot(&recorded));
    let mut moved = snapped_on_second_screen();
    moved.left = 0;
    assert!(!moved.same_spot(&recorded));
}

/// 取不到位置的窗口照常恢复显示，只是不动它的位置。
#[test]
fn a_window_without_a_recorded_placement_is_still_restored() {
    let mut config = Config {
        window_rules: vec![wrule("游戏", 10, "game.exe", "C:\\game.exe")],
        ..Default::default()
    };
    let wm = MockWm::new(
        vec![win_pid("游戏", 10, "game.exe", 500, "C:\\game.exe")],
        0,
    );
    // 不登记位置：模拟 GetWindowPlacement 取不到的情形。
    let mut controller = HideController::new(wm, MockEffects::default());

    do_hide(&mut controller, &mut config);
    controller.show();

    assert!(controller.wm.is_visible(10), "位置取不到也得把窗口恢复出来");
    assert_eq!(controller.wm.placement(10), None, "没记录就不该凭空摆一个");
}

/// 逆序恢复：先藏的（Z 序靠上的）后显示，这一组窗口的前后关系才回得去。
#[test]
fn windows_are_restored_bottom_up_to_rebuild_their_z_order() {
    let mut config = Config {
        window_rules: vec![
            wrule("上", 10, "a.exe", "C:\\a.exe"),
            wrule("中", 20, "b.exe", "C:\\b.exe"),
            wrule("下", 30, "c.exe", "C:\\c.exe"),
        ],
        ..Default::default()
    };
    let wm = MockWm::new(
        vec![
            win_pid("上", 10, "a.exe", 500, "C:\\a.exe"),
            win_pid("中", 20, "b.exe", 600, "C:\\b.exe"),
            win_pid("下", 30, "c.exe", 700, "C:\\c.exe"),
        ],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());

    do_hide(&mut controller, &mut config);
    controller.wm.moves.borrow_mut().clear();
    controller.show();

    let order: Vec<i64> = controller
        .wm
        .moves
        .borrow()
        .iter()
        .filter_map(|m| m.split(':').nth(1)?.parse().ok())
        .collect();
    assert_eq!(order, vec![30, 20, 10], "自下而上逐个压上去");
}

/// reattach 是 detach 的逆操作：记录回到控制器，窗口保持隐藏。
/// 放掉被删工作区扣着的窗口时，得靠它把当前工作区的记录原样放回去。
#[test]
fn reattach_puts_records_back_without_showing_anything() {
    let mut config = Config {
        window_rules: vec![wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe")],
        ..Default::default()
    };
    let wm = MockWm::new(
        vec![win_pid("微信", 10, "WeChat.exe", 500, "C:\\WeChat.exe")],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    do_hide(&mut controller, &mut config);
    let state = controller.detach();

    controller.reattach(state);

    assert!(controller.is_hidden(), "记录回来了");
    assert!(!controller.wm.is_visible(10), "窗口必须仍然藏着");
}

/// 删掉一个工作区时，把它扣着的窗口放回来，而当前工作区的照旧藏着。
#[test]
fn releasing_one_deck_leaves_the_other_decks_windows_hidden() {
    let wm = MockWm::new(
        vec![
            win_pid("微信", 10, "WeChat.exe", 500, "C:\\WeChat.exe"),
            win_pid("Steam", 20, "steam.exe", 600, "C:\\steam.exe"),
        ],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());

    // 被删的那个工作区藏了微信，随后被切走存进抽屉。
    let mut doomed = Config {
        window_rules: vec![wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe")],
        ..Default::default()
    };
    do_hide(&mut controller, &mut doomed);
    let orphan = controller.detach();

    // 当前工作区藏了 Steam。
    let mut current = Config {
        window_rules: vec![wrule("Steam", 20, "steam.exe", "C:\\steam.exe")],
        ..Default::default()
    };
    do_hide(&mut controller, &mut current);

    // 放掉孤儿：挪开当前记录 → 恢复孤儿 → 把当前记录原样放回。
    let mine = controller.detach();
    controller.attach(orphan);
    controller.reattach(mine);

    assert!(controller.wm.is_visible(10), "被删工作区扣着的窗口应放回来");
    assert!(!controller.wm.is_visible(20), "当前工作区的窗口照旧藏着");
    assert!(controller.is_hidden(), "当前工作区的记录仍在控制器手上");
}

/// 两个窗口各属一个进程，都藏起来并冻结，供工作区交接的用例用。
fn two_frozen_windows() -> HideController<MockWm, MockEffects> {
    let wm = MockWm::new(
        vec![
            win_pid("微信", 10, "WeChat.exe", 500, "C:\\WeChat.exe"),
            win_pid("Steam", 20, "steam.exe", 600, "C:\\steam.exe"),
        ],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    let setting = Setting {
        freeze_after_hide: true,
        ..Default::default()
    };
    let targets = vec![
        Target::from_window(&win_pid("微信", 10, "WeChat.exe", 500, "C:\\WeChat.exe")),
        Target::from_window(&win_pid("Steam", 20, "steam.exe", 600, "C:\\steam.exe")),
    ];
    controller.apply_hide(&setting, &targets, &[500, 600]);
    controller
}

/// 切换工作区时目标工作区也绑着的窗口：只把点名的窗口放出来、解冻它的进程，
/// 同一份记录里的其余照旧藏着冻着。
#[test]
fn hand_over_releases_only_the_named_window_and_process() {
    let mut controller = two_frozen_windows();

    let shown = controller.hand_over(&[10], &[500]);

    assert_eq!(shown, 1);
    assert!(controller.wm.is_visible(10), "交出去的窗口应当显示");
    assert!(!controller.wm.is_visible(20), "没点名的窗口照旧藏着");
    assert_eq!(
        *controller.effects.resumes.borrow(),
        vec![500],
        "只解冻交出去的进程"
    );
    assert!(!controller.tracks_window(10), "交出去的窗口不再留在记录里");
    assert!(controller.tracks_window(20));
    assert_eq!(controller.snapshot().frozen.len(), 1);
}

/// 工作区刚切走，寄存的窗口就被程序自己显示出来：宽限期内照样压回去，记录留在抽屉里。
#[test]
fn a_stashed_window_showing_itself_within_the_grace_period_is_rehidden() {
    let mut controller = two_frozen_windows();
    let mut stash = controller.detach();

    controller.wm.show(10);
    assert_eq!(
        controller.on_dormant_show(&mut stash, 10, &[]),
        ExternalShow::Rehidden
    );

    assert!(!controller.wm.is_visible(10), "应被压回去");
    assert!(stash.tracks_window(10), "记录仍在抽屉里");
    assert!(!controller.is_hidden(), "当前工作区的记录不受影响");
    let outcome = controller.attach(stash);
    assert_eq!(outcome.shown, 2, "切回去时两个窗口都恢复");
    assert!(controller.wm.is_visible(10));
}

/// 宽限期外的显示视为被真恢复：移出抽屉，不再去动它，切回去时也不算它。
#[test]
fn a_stashed_window_shown_after_the_grace_period_leaves_the_stash() {
    let mut controller = two_frozen_windows();
    controller.backdate_recent_hides(REHIDE_GRACE + Duration::from_secs(1));
    let mut stash = controller.detach();

    controller.wm.show(10);
    assert_eq!(
        controller.on_dormant_show(&mut stash, 10, &[]),
        ExternalShow::Released
    );

    assert!(controller.wm.is_visible(10), "不得再去动窗口");
    assert!(!stash.tracks_window(10), "抽屉里的记录须与实际一致");
    assert!(stash.tracks_window(20));
    assert_eq!(
        controller.on_dormant_show(&mut stash, 30, &[]),
        ExternalShow::NotTracked
    );
}

/// 寄存着的窗口被销毁，记录随之从抽屉里清掉。
#[test]
fn a_destroyed_stashed_window_is_forgotten() {
    let mut controller = two_frozen_windows();
    let mut stash = controller.detach();

    assert!(controller.on_dormant_destroyed(&mut stash, 20, &[]));
    assert!(!stash.tracks_window(20));
    assert!(stash.tracks_window(10));
    assert!(!controller.on_dormant_destroyed(&mut stash, 20, &[]));
}

#[test]
fn detaching_an_idle_controller_yields_an_empty_state() {
    let wm = MockWm::new(vec![win_pid("微信", 10, "WeChat.exe", 500, "C:\\a.exe")], 0);
    let mut controller = HideController::new(wm, MockEffects::default());
    assert!(
        controller.detach().is_empty(),
        "什么都没藏时抽屉应当是空的，不必存进去"
    );
}

#[test]
fn resolves_window_rule_to_its_target() {
    let mut config = Config {
        window_rules: vec![wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe")],
        ..Default::default()
    };
    let windows = vec![
        win("微信", 10, "WeChat.exe", "C:\\WeChat.exe"),
        win("记事本", 20, "notepad.exe", "C:\\notepad.exe"),
    ];
    let (targets, outcomes) = resolve_targets(&mut config, &windows, 0);
    assert_eq!(ids(&targets), vec![(10, 10)]);
    assert_eq!(outcomes, vec![RuleOutcome::Live]);
}

#[test]
fn resolved_target_carries_path_and_title() {
    let mut config = Config {
        window_rules: vec![wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe")],
        ..Default::default()
    };
    let windows = vec![win("微信", 10, "WeChat.exe", "C:\\WeChat.exe")];
    let (targets, _) = resolve_targets(&mut config, &windows, 0);
    assert_eq!(targets[0].process_path, "C:\\WeChat.exe");
    assert_eq!(targets[0].title, "微信");
    assert_eq!(
        targets[0].describe(),
        "WeChat.exe(hwnd=10, pid=10)",
        "日志摘要不带窗口标题"
    );
}

#[test]
fn window_rule_syncs_title_on_hide() {
    let mut config = Config {
        window_rules: vec![wrule("旧标题", 10, "app.exe", "C:\\app.exe")],
        ..Default::default()
    };
    let windows = vec![win("新标题", 10, "app.exe", "C:\\app.exe")];
    let (targets, _) = resolve_targets(&mut config, &windows, 0);
    assert_eq!(ids(&targets), vec![(10, 10)]);
    assert_eq!(
        config.window_rules[0].title, "新标题",
        "隐藏时应同步最新标题"
    );
}

#[test]
fn window_rule_reacquires_and_backfills_hwnd() {
    let mut config = Config {
        window_rules: vec![wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe")],
        ..Default::default()
    };
    let windows = vec![win("微信", 99, "WeChat.exe", "C:\\WeChat.exe")];
    let (targets, outcomes) = resolve_targets(&mut config, &windows, 0);
    assert_eq!(ids(&targets), vec![(99, 99)]);
    assert_eq!(outcomes, vec![RuleOutcome::Reacquired]);
    assert_eq!(config.window_rules[0].hwnd, 99, "应回填新句柄");
}

#[test]
fn window_rule_missing_when_window_gone() {
    let mut config = Config {
        window_rules: vec![wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe")],
        ..Default::default()
    };
    let windows = vec![win("记事本", 20, "notepad.exe", "C:\\notepad.exe")];
    let (targets, outcomes) = resolve_targets(&mut config, &windows, 0);
    assert!(targets.is_empty());
    assert_eq!(outcomes, vec![RuleOutcome::Missing]);
}

#[test]
fn process_rule_hides_all_windows_of_same_executable() {
    let mut config = Config {
        process_rules: vec![ProcessRule::from_window(&win(
            "窗口一",
            10,
            "game.exe",
            "C:\\game.exe",
        ))],
        ..Default::default()
    };
    let windows = vec![
        win("窗口一", 10, "game.exe", "C:\\game.exe"),
        win("窗口二", 11, "game.exe", "C:\\game.exe"),
        win("记事本", 20, "notepad.exe", "C:\\notepad.exe"),
    ];
    let (targets, _) = resolve_targets(&mut config, &windows, 0);
    assert_eq!(ids(&targets), vec![(10, 10), (11, 11)]);
}

#[test]
fn freeze_skipped_when_process_still_has_a_visible_window() {
    let windows = vec![
        win_pid("微信", 10, "WeChat.exe", 500, "C:\\WeChat.exe"),
        win_pid("文件传输助手", 11, "WeChat.exe", 500, "C:\\WeChat.exe"),
    ];
    let targets = vec![Target::bare(10, 500)];
    assert!(
        dormant_pids(&targets, &windows).is_empty(),
        "还有窗口开着时不应冻结"
    );
}

#[test]
fn freeze_allowed_when_all_visible_windows_hidden() {
    let windows = vec![
        win_pid("微信", 10, "WeChat.exe", 500, "C:\\WeChat.exe"),
        win_pid("文件传输助手", 11, "WeChat.exe", 500, "C:\\WeChat.exe"),
    ];
    let targets = vec![Target::bare(10, 500), Target::bare(11, 500)];
    assert_eq!(dormant_pids(&targets, &windows), vec![500]);
}

#[test]
fn freeze_ignores_already_invisible_windows() {
    let windows = vec![
        win_pid("微信", 10, "WeChat.exe", 500, "C:\\WeChat.exe"),
        win_pid("后台窗口", 11, "WeChat.exe", 500, "C:\\WeChat.exe").with_visibility(false),
    ];
    let targets = vec![Target::bare(10, 500)];
    assert_eq!(dormant_pids(&targets, &windows), vec![500]);
}

#[test]
fn hiding_one_window_of_a_multi_window_app_does_not_freeze_it() {
    let mut config = Config::default();
    config.setting.hide_current = false;
    config.setting.freeze_after_hide = true;
    config.window_rules = vec![WindowRule::from_window(&win_pid(
        "微信",
        10,
        "WeChat.exe",
        500,
        "C:\\WeChat.exe",
    ))];

    let wm = MockWm::new(
        vec![
            win_pid("微信", 10, "WeChat.exe", 500, "C:\\WeChat.exe"),
            win_pid("文件传输助手", 11, "WeChat.exe", 500, "C:\\WeChat.exe"),
        ],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    do_hide(&mut controller, &mut config);

    assert!(!controller.wm.is_visible(10), "目标窗口应被隐藏");
    assert!(controller.wm.is_visible(11), "同进程的另一个窗口应保持可见");
    assert!(
        controller.effects.suspends.borrow().is_empty(),
        "同进程还有窗口开着，不应冻结"
    );
}

#[test]
fn release_pids_restores_hidden_and_frozen_windows_of_a_process() {
    let mut config = Config::default();
    config.setting.hide_current = false;
    config.setting.freeze_after_hide = true;
    config.setting.mute_after_hide = true;
    config.process_rules = vec![ProcessRule::from_window(&win_pid(
        "ZoneDeck 设置",
        10,
        "ZoneDeck.exe",
        700,
        "C:\\ZoneDeck.exe",
    ))];

    let wm = MockWm::new(
        vec![win_pid(
            "ZoneDeck 设置",
            10,
            "ZoneDeck.exe",
            700,
            "C:\\ZoneDeck.exe",
        )],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    do_hide(&mut controller, &mut config);
    assert!(!controller.wm.is_visible(10), "配置窗口已被隐藏");
    assert_eq!(*controller.effects.suspends.borrow(), vec![700], "已被冻结");

    assert_eq!(controller.release_pids(&[700]), 1);
    assert!(controller.wm.is_visible(10), "配置窗口应被放出来");
    assert_eq!(*controller.effects.resumes.borrow(), vec![700], "应先解冻");
    assert!(!controller.is_hidden(), "释放后已无隐藏内容");
}

#[test]
fn hide_current_appends_foreground_and_dedups() {
    let mut config = Config::default();
    config.setting.hide_current = true;
    config.window_rules = vec![wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe")];
    let windows = vec![
        win("微信", 10, "WeChat.exe", "C:\\WeChat.exe"),
        win("记事本", 20, "notepad.exe", "C:\\notepad.exe"),
    ];
    let (targets, _) = resolve_targets(&mut config.clone(), &windows, 20);
    assert_eq!(ids(&targets), vec![(10, 10), (20, 20)]);

    let (same, _) = resolve_targets(&mut config, &windows, 10);
    assert_eq!(ids(&same), vec![(10, 10)], "前台与已命中窗口相同应去重");
}

#[test]
fn the_config_window_joins_the_hide_only_while_it_is_on_screen() {
    let mut config = Config::default();
    config.setting.hide_current = false;
    config.setting.hide_config_after_hide = true;
    config.window_rules = vec![wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe")];

    let open = vec![
        win("微信", 10, "WeChat.exe", "C:\\WeChat.exe"),
        win("ZoneDeck", 30, "config.exe", "C:\\ZoneDeck\\config.exe"),
    ];
    let (targets, _) = resolve_targets(&mut config.clone(), &open, 0);
    assert_eq!(ids(&targets), vec![(10, 10), (30, 30)], "开着就一起藏");

    let closed: Vec<WindowInfo> = open
        .iter()
        .map(|w| w.clone().with_visibility(w.hwnd == 10))
        .collect();
    let (targets, _) = resolve_targets(&mut config.clone(), &closed, 0);
    assert_eq!(ids(&targets), vec![(10, 10)], "没开着就不去动它");

    config.setting.hide_config_after_hide = false;
    let (targets, _) = resolve_targets(&mut config, &open, 0);
    assert_eq!(ids(&targets), vec![(10, 10)], "关掉开关后不再纳入");
}

/// 收起当前工作区时，未绑定的前台窗口留在桌面上。
#[test]
fn rules_only_leaves_the_foreground_window_alone() {
    let mut config = Config {
        window_rules: vec![wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe")],
        ..Default::default()
    };
    config.setting.hide_current = true;
    let windows = vec![
        win("微信", 10, "WeChat.exe", "C:\\WeChat.exe"),
        win("浏览器", 20, "chrome.exe", "C:\\chrome.exe"),
    ];

    let (targets, _) =
        resolve_targets_with(&mut config.clone(), &windows, 20, TargetMode::RulesOnly);
    assert_eq!(ids(&targets), vec![(10, 10)], "未绑定的前台窗口不该被收走");

    let (targets, _) = resolve_targets_with(&mut config, &windows, 20, TargetMode::Trigger);
    assert_eq!(
        ids(&targets),
        vec![(10, 10), (20, 20)],
        "普通隐藏照旧捎带前台窗口"
    );
}

/// 收起当前工作区时，可见的配置窗口留在桌面上。
#[test]
fn rules_only_leaves_the_config_window_alone() {
    let mut config = Config {
        window_rules: vec![wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe")],
        ..Default::default()
    };
    config.setting.hide_current = true;
    config.setting.hide_config_after_hide = true;
    let windows = vec![
        win("微信", 10, "WeChat.exe", "C:\\WeChat.exe"),
        win("浏览器", 20, "chrome.exe", "C:\\chrome.exe"),
        win("ZoneDeck", 30, "config.exe", "C:\\ZoneDeck\\config.exe"),
    ];

    let (targets, _) =
        resolve_targets_with(&mut config.clone(), &windows, 20, TargetMode::RulesOnly);
    assert_eq!(ids(&targets), vec![(10, 10)], "目标只含规则命中的窗口");

    let (targets, _) = resolve_targets_with(&mut config, &windows, 20, TargetMode::Trigger);
    assert_eq!(
        ids(&targets),
        vec![(10, 10), (20, 20), (30, 30)],
        "普通隐藏照旧按开关带上配置窗口"
    );
}

/// 配置窗口在前台、又被规则命中时，收起当前工作区仍然不动它。
#[test]
fn rules_only_leaves_the_config_window_alone_even_in_the_foreground() {
    let mut config = Config {
        window_rules: vec![
            wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe"),
            wrule("ZoneDeck", 30, "config.exe", "C:\\ZoneDeck\\config.exe"),
        ],
        ..Default::default()
    };
    config.setting.hide_current = true;
    config.setting.hide_config_after_hide = true;
    let windows = vec![
        win("微信", 10, "WeChat.exe", "C:\\WeChat.exe"),
        win("ZoneDeck", 30, "config.exe", "C:\\ZoneDeck\\config.exe"),
    ];

    let (targets, _) =
        resolve_targets_with(&mut config.clone(), &windows, 30, TargetMode::RulesOnly);
    assert_eq!(ids(&targets), vec![(10, 10)], "切换工作区不收配置窗口");

    let (targets, _) = resolve_targets_with(&mut config, &windows, 30, TargetMode::Trigger);
    assert_eq!(
        ids(&targets),
        vec![(10, 10), (30, 30)],
        "普通隐藏按那个专门的开关带上它"
    );
}

struct MockWm {
    windows: Vec<WindowInfo>,
    foreground: i64,
    visible: RefCell<HashSet<i64>>,
    /// 仍然存在的句柄。
    exists: RefCell<HashSet<i64>>,
    /// 覆写某句柄当前所属的 PID（模拟句柄被别的窗口复用）。
    pid_overrides: RefCell<HashMap<i64, u32>>,
    /// 覆写某进程的创建时刻（模拟 PID 被回收复用；0 = 进程已退出）。
    start_overrides: RefCell<HashMap<u32, i64>>,
    /// 枚举不到的进程的映像路径（如任务栏 / 桌面所属的 explorer.exe）。
    paths: RefCell<HashMap<u32, String>>,
    /// 各窗口当前形态，缺省为 [`Restore::Normal`]。
    shape: RefCell<HashMap<i64, Restore>>,
    /// 各窗口普通形态的位置；没有记录即取不到位置。
    placements: RefCell<HashMap<i64, Placement>>,
    /// 被摆过位置的窗口，按调用顺序。
    placed: RefCell<Vec<i64>>,
    /// 按调用顺序记下的 minimize / restore 动作。
    moves: RefCell<Vec<String>>,
    /// 附属窗口的归属：`窗口 -> 它的 owner`。
    owners: RefCell<HashMap<i64, i64>>,
    /// 补发过按键抬起的窗口，连同当时仍可见的窗口数。
    released: RefCell<Vec<(i64, usize)>>,
}

impl MockWm {
    fn new(windows: Vec<WindowInfo>, foreground: i64) -> Self {
        let handles: HashSet<i64> = windows.iter().map(|w| w.hwnd).collect();
        Self {
            windows,
            foreground,
            visible: RefCell::new(handles.clone()),
            exists: RefCell::new(handles),
            pid_overrides: RefCell::new(HashMap::new()),
            start_overrides: RefCell::new(HashMap::new()),
            paths: RefCell::new(HashMap::new()),
            shape: RefCell::new(HashMap::new()),
            placements: RefCell::new(HashMap::new()),
            placed: RefCell::new(Vec::new()),
            moves: RefCell::new(Vec::new()),
            owners: RefCell::new(HashMap::new()),
            released: RefCell::new(Vec::new()),
        }
    }

    /// 登记一个归属于 `owner` 的可见附属窗口（浮动工具栏、对话框等）。
    fn add_owned(&self, hwnd: i64, owner: i64, pid: u32, path: &str) {
        self.exists.borrow_mut().insert(hwnd);
        self.visible.borrow_mut().insert(hwnd);
        self.pid_overrides.borrow_mut().insert(hwnd, pid);
        self.paths.borrow_mut().insert(pid, path.to_string());
        self.owners.borrow_mut().insert(hwnd, owner);
    }

    /// 登记一个枚举不到、但按 PID 能查出身份的窗口。
    fn add_unlisted(&self, hwnd: i64, pid: u32, path: &str) {
        self.exists.borrow_mut().insert(hwnd);
        self.visible.borrow_mut().insert(hwnd);
        self.pid_overrides.borrow_mut().insert(hwnd, pid);
        self.paths.borrow_mut().insert(pid, path.to_string());
    }

    fn destroy(&self, hwnd: i64) {
        self.visible.borrow_mut().remove(&hwnd);
        self.exists.borrow_mut().remove(&hwnd);
    }

    /// 模拟句柄被回收后分配给新窗口。
    fn revive(&self, hwnd: i64) {
        self.exists.borrow_mut().insert(hwnd);
        self.visible.borrow_mut().insert(hwnd);
    }

    /// 预置某窗口的形态（最大化 / 已最小化）。
    fn set_shape(&self, hwnd: i64, shape: Restore) {
        self.shape.borrow_mut().insert(hwnd, shape);
    }

    /// 当前形态，供断言恢复后的结果。
    fn shape_of(&self, hwnd: i64) -> Restore {
        self.restore_mode(hwnd)
    }
}

impl WindowManager for MockWm {
    fn enumerate(&self) -> Vec<WindowInfo> {
        let visible = self.visible.borrow();
        let exists = self.exists.borrow();
        self.windows
            .iter()
            .filter(|w| exists.contains(&w.hwnd))
            .map(|w| w.clone().with_visibility(visible.contains(&w.hwnd)))
            .collect()
    }
    fn hide(&self, hwnd: i64) {
        self.visible.borrow_mut().remove(&hwnd);
    }
    fn show(&self, hwnd: i64) {
        self.visible.borrow_mut().insert(hwnd);
    }
    fn minimize(&self, hwnd: i64) {
        self.moves.borrow_mut().push(format!("min:{hwnd}"));
        self.shape.borrow_mut().insert(hwnd, Restore::Minimized);
    }
    fn placement(&self, hwnd: i64) -> Option<Placement> {
        self.placements.borrow().get(&hwnd).copied()
    }

    fn set_placement(&self, hwnd: i64, placement: Placement) {
        self.placed.borrow_mut().push(hwnd);
        self.placements.borrow_mut().insert(hwnd, placement);
    }

    fn restore_mode(&self, hwnd: i64) -> Restore {
        self.shape
            .borrow()
            .get(&hwnd)
            .copied()
            .unwrap_or(Restore::Normal)
    }
    fn restore(&self, hwnd: i64, how: Restore) {
        if how == Restore::Skip {
            return;
        }
        self.moves.borrow_mut().push(format!("{how:?}:{hwnd}"));
        self.visible.borrow_mut().insert(hwnd);
        let shape = match how {
            Restore::Normal => Restore::Normal,
            Restore::Maximized => Restore::Maximized,
            Restore::Minimized => Restore::Minimized,
            Restore::Show | Restore::Skip => return,
        };
        self.shape.borrow_mut().insert(hwnd, shape);
    }
    fn owned_windows(&self, owners: &[i64]) -> Vec<i64> {
        if owners.is_empty() {
            return Vec::new();
        }
        let map = self.owners.borrow();
        let visible = self.visible.borrow();
        let mut hosts: HashSet<i64> = owners.iter().copied().filter(|h| *h != 0).collect();
        let mut out: Vec<i64> = Vec::new();
        loop {
            let mut grew = false;
            for (hwnd, owner) in map.iter() {
                if visible.contains(hwnd) && hosts.contains(owner) && hosts.insert(*hwnd) {
                    out.push(*hwnd);
                    grew = true;
                }
            }
            if !grew {
                break;
            }
        }
        out.sort_unstable();
        out
    }
    fn is_visible(&self, hwnd: i64) -> bool {
        self.visible.borrow().contains(&hwnd)
    }
    fn foreground(&self) -> i64 {
        self.foreground
    }
    fn release_held_keys(&self, hwnd: i64) {
        let visible = self.visible.borrow().len();
        self.released.borrow_mut().push((hwnd, visible));
    }
    fn is_window(&self, hwnd: i64) -> bool {
        self.exists.borrow().contains(&hwnd)
    }
    fn window_pid(&self, hwnd: i64) -> u32 {
        if !self.is_window(hwnd) {
            return 0;
        }
        if let Some(pid) = self.pid_overrides.borrow().get(&hwnd) {
            return *pid;
        }
        self.windows
            .iter()
            .find(|w| w.hwnd == hwnd)
            .map(|w| w.pid)
            .unwrap_or(0)
    }
    fn window_title(&self, hwnd: i64) -> String {
        self.windows
            .iter()
            .find(|w| w.hwnd == hwnd)
            .map(|w| w.title.clone())
            .unwrap_or_else(|| zonedeck_common::NO_TITLE.to_string())
    }
    fn process_path(&self, pid: u32) -> String {
        self.paths
            .borrow()
            .get(&pid)
            .cloned()
            .or_else(|| {
                self.windows
                    .iter()
                    .find(|w| w.pid == pid)
                    .map(|w| w.path.clone())
            })
            .unwrap_or_default()
    }
    fn process_start_time(&self, pid: u32) -> i64 {
        if pid == 0 {
            return 0;
        }
        self.start_overrides
            .borrow()
            .get(&pid)
            .copied()
            .unwrap_or(start_of(pid))
    }
}

#[derive(Default)]
struct MockEffects {
    mutes: RefCell<Vec<(u32, bool)>>,
    suspends: RefCell<Vec<u32>>,
    resumes: RefCell<Vec<u32>>,
    trims: RefCell<Vec<u32>>,
    eco_on: RefCell<Vec<u32>>,
    eco_off: RefCell<Vec<u32>>,
    pauses: RefCell<u32>,
    /// 最后一次暂停请求的目标。
    pause_targets: RefCell<Vec<PauseTarget>>,
    /// 续播请求的目标；`None` 表示这一轮改为丢弃记账。
    resumed_media: RefCell<Vec<Option<Vec<PauseTarget>>>>,
    settles: RefCell<u32>,
    /// 冻结相关动作的调用顺序。
    order: RefCell<Vec<String>>,
}

impl Effects for MockEffects {
    fn mute(&self, pid: u32, _path: &str) {
        self.mutes.borrow_mut().push((pid, true));
    }
    fn unmute(&self, pid: u32, _path: &str) {
        self.mutes.borrow_mut().push((pid, false));
    }
    fn settle_before_freeze(&self) {
        *self.settles.borrow_mut() += 1;
    }
    fn suspend(&self, pid: u32, _enhanced: bool) {
        self.suspends.borrow_mut().push(pid);
        self.order.borrow_mut().push(format!("suspend:{pid}"));
    }
    fn resume(&self, pid: u32, _enhanced: bool) {
        self.resumes.borrow_mut().push(pid);
        self.order.borrow_mut().push(format!("resume:{pid}"));
    }
    fn trim_working_set(&self, pid: u32) {
        self.trims.borrow_mut().push(pid);
        self.order.borrow_mut().push(format!("trim:{pid}"));
    }
    fn set_efficiency(&self, pid: u32) {
        self.eco_on.borrow_mut().push(pid);
        self.order.borrow_mut().push(format!("eco_on:{pid}"));
    }
    fn clear_efficiency(&self, pid: u32) {
        self.eco_off.borrow_mut().push(pid);
        self.order.borrow_mut().push(format!("eco_off:{pid}"));
    }
    fn pause_media(&self, targets: &[PauseTarget]) {
        *self.pauses.borrow_mut() += 1;
        *self.pause_targets.borrow_mut() = targets.to_vec();
    }
    fn resume_media(&self, targets: &[PauseTarget]) {
        self.resumed_media.borrow_mut().push(Some(targets.to_vec()));
    }
    fn forget_paused_media(&self) {
        self.resumed_media.borrow_mut().push(None);
    }
}

#[test]
fn toggle_applies_mute_and_freeze_then_restores() {
    let mut config = Config::default();
    config.setting.hide_current = false;
    config.setting.mute_after_hide = true;
    config.setting.freeze_after_hide = true;
    config.setting.send_before_hide = true;
    config.window_rules = vec![wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe")];

    let wm = MockWm::new(
        vec![
            win("微信", 10, "WeChat.exe", "C:\\WeChat.exe"),
            win("记事本", 20, "notepad.exe", "C:\\notepad.exe"),
        ],
        10,
    );
    let mut controller = HideController::new(wm, MockEffects::default());

    do_hide(&mut controller, &mut config);
    assert!(controller.is_hidden());
    assert!(!controller.wm.is_visible(10), "微信应被隐藏");
    assert!(controller.wm.is_visible(20), "记事本不在绑定内应保持可见");
    assert_eq!(*controller.effects.mutes.borrow(), vec![(10, true)]);
    assert_eq!(*controller.effects.suspends.borrow(), vec![10]);
    assert_eq!(*controller.effects.pauses.borrow(), 1, "应发送一次暂停键");
    assert_eq!(
        *controller.effects.settles.borrow(),
        1,
        "冻结前须静置一次，等屏幕画完再让进程停摆"
    );

    let outcome = controller.show();
    assert_eq!(
        outcome,
        ShowOutcome {
            shown: 1,
            stale: 0,
            refound: 0,
            skipped: 0,
            ..Default::default()
        }
    );
    assert!(!controller.is_hidden());
    assert!(controller.wm.is_visible(10), "恢复后微信应可见");
    assert_eq!(*controller.effects.resumes.borrow(), vec![10], "应解冻");
    assert_eq!(
        *controller.effects.mutes.borrow(),
        vec![(10, true), (10, false)],
        "恢复后应取消静音"
    );
}

#[test]
fn nothing_to_freeze_means_nothing_to_wait_for() {
    let mut config = Config::default();
    config.setting.hide_current = false;
    config.setting.mute_after_hide = true;
    config.setting.freeze_after_hide = false;
    config.setting.send_before_hide = true;
    config.window_rules = vec![wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe")];

    let wm = MockWm::new(vec![win("微信", 10, "WeChat.exe", "C:\\WeChat.exe")], 10);
    let mut controller = HideController::new(wm, MockEffects::default());

    do_hide(&mut controller, &mut config);

    assert_eq!(
        *controller.effects.settles.borrow(),
        0,
        "没有要冻结的进程就不该空等，静音不必为残影让路"
    );
    assert_eq!(*controller.effects.mutes.borrow(), vec![(10, true)]);
}

#[test]
fn successive_hides_accumulate_and_restore_together() {
    let setting = Setting {
        hide_current: false,
        mute_after_hide: true,
        freeze_after_hide: false,
        ..Setting::default()
    };

    let wm = MockWm::new(
        vec![
            win("微信", 10, "WeChat.exe", "C:\\WeChat.exe"),
            win("记事本", 20, "notepad.exe", "C:\\notepad.exe"),
        ],
        10,
    );
    let mut controller = HideController::new(wm, MockEffects::default());

    controller.apply_hide(&setting, &[Target::bare(10, 10)], &[]);
    controller.apply_hide(&setting, &[Target::bare(20, 20)], &[]);

    assert_eq!(
        controller.hidden_count(),
        2,
        "第二次隐藏不应挤掉第一次的窗口"
    );
    assert!(!controller.wm.is_visible(10) && !controller.wm.is_visible(20));

    controller.show();
    assert!(
        controller.wm.is_visible(10) && controller.wm.is_visible(20),
        "恢复应把累计隐藏的窗口一并放出来"
    );
    assert_eq!(
        *controller.effects.mutes.borrow(),
        vec![(10, true), (20, true), (10, false), (20, false)],
        "两个进程都应取消静音"
    );
}

#[test]
fn re_hiding_the_same_window_does_not_repeat_effects() {
    let setting = Setting {
        hide_current: false,
        mute_after_hide: true,
        freeze_after_hide: true,
        ..Setting::default()
    };

    let wm = MockWm::new(vec![win("微信", 10, "WeChat.exe", "C:\\WeChat.exe")], 10);
    let mut controller = HideController::new(wm, MockEffects::default());

    let targets = [Target::bare(10, 10)];
    controller.apply_hide(&setting, &targets, &[10]);
    controller.apply_hide(&setting, &targets, &[10]);

    assert_eq!(controller.hidden_count(), 1, "同一窗口不应重复入集");
    assert_eq!(
        *controller.effects.suspends.borrow(),
        vec![10],
        "重复挂起会让解冻次数对不上，须跳过"
    );
    assert_eq!(*controller.effects.mutes.borrow(), vec![(10, true)]);

    controller.show();
    assert_eq!(
        *controller.effects.resumes.borrow(),
        vec![10],
        "一次解冻即可"
    );
    assert!(controller.wm.is_visible(10));
}

/// 浮动工具栏一类的附属窗口不随宿主的 `SW_HIDE` 消失，得跟着宿主一并藏起来。
/// 它们没有标题、也不在枚举结果里，指望规则匹配是够不着的。
#[test]
fn owned_windows_are_hidden_and_restored_along_with_their_host() {
    let mut config = Config::default();
    config.setting.hide_current = false;
    config.window_rules = vec![wrule("工作簿1 - Excel", 10, "EXCEL.EXE", "C:\\EXCEL.EXE")];

    let wm = MockWm::new(
        vec![win("工作簿1 - Excel", 10, "EXCEL.EXE", "C:\\EXCEL.EXE")],
        0,
    );
    // 迷你工具栏：归属主窗口，无标题，枚举列表里没有它。
    wm.add_owned(11, 10, 10, "C:\\EXCEL.EXE");
    let mut controller = HideController::new(wm, MockEffects::default());

    do_hide(&mut controller, &mut config);
    assert!(!controller.wm.is_visible(10), "宿主应被隐藏");
    assert!(!controller.wm.is_visible(11), "附属窗口应跟着藏起来");

    let outcome = controller.show();
    assert_eq!(outcome.shown, 2);
    assert!(controller.wm.is_visible(11), "恢复时附属窗口也应回来");
}

/// 附属窗口自己又带附属窗口时逐层展开。
#[test]
fn owned_windows_are_expanded_through_multiple_levels() {
    let mut config = Config::default();
    config.setting.hide_current = false;
    config.window_rules = vec![wrule("主窗口", 10, "app.exe", "C:\\app.exe")];

    let wm = MockWm::new(vec![win("主窗口", 10, "app.exe", "C:\\app.exe")], 0);
    wm.add_owned(11, 10, 10, "C:\\app.exe");
    wm.add_owned(12, 11, 10, "C:\\app.exe");
    let mut controller = HideController::new(wm, MockEffects::default());

    do_hide(&mut controller, &mut config);
    assert!(!controller.wm.is_visible(11), "一级附属窗口应被藏起来");
    assert!(!controller.wm.is_visible(12), "二级附属窗口也应被藏起来");
}

/// 宿主被白名单挡下时，它的附属窗口一并不动。
#[test]
fn a_whitelisted_host_keeps_its_owned_windows() {
    let mut config = Config::default();
    config.setting.hide_current = false;
    config.window_rules = vec![wrule("工作簿1 - Excel", 10, "EXCEL.EXE", "C:\\EXCEL.EXE")];
    config.whitelist = Some(vec![allow("EXCEL.EXE", IgnoreMode::Hide)]);

    let wm = MockWm::new(
        vec![win("工作簿1 - Excel", 10, "EXCEL.EXE", "C:\\EXCEL.EXE")],
        0,
    );
    wm.add_owned(11, 10, 10, "C:\\EXCEL.EXE");
    let mut controller = HideController::new(wm, MockEffects::default());

    do_hide(&mut controller, &mut config);
    assert!(controller.wm.is_visible(10), "白名单宿主不该被隐藏");
    assert!(
        controller.wm.is_visible(11),
        "白名单宿主的附属窗口也不该被动"
    );
}

/// 自我显示型悬浮窗（桌面歌词等）：SW_HIDE 后被程序拉回来，应升级为
/// 最小化压制并继续跟踪，恢复时按真实形态还原。
#[test]
fn self_reshowing_window_is_parked_minimized_and_still_restores() {
    let mut config = Config::default();
    config.setting.hide_current = false;
    config.window_rules = vec![wrule(
        "桌面歌词",
        10,
        "cloudmusic.exe",
        "C:\\cloudmusic.exe",
    )];

    let wm = MockWm::new(
        vec![win("桌面歌词", 10, "cloudmusic.exe", "C:\\cloudmusic.exe")],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    do_hide(&mut controller, &mut config);
    assert!(!controller.wm.is_visible(10));

    // 程序把窗口拉回来（非最小化）→ 升级压制。
    controller.wm.show(10);
    assert_eq!(controller.on_external_show(10, &[]), ExternalShow::Rehidden);
    assert!(!controller.wm.is_visible(10), "应被再次隐藏");
    assert_eq!(controller.wm.shape_of(10), Restore::Minimized, "应先最小化");
    assert!(controller.tracks_window(10), "跟踪不应丢");

    // 程序再 SW_SHOW：窗口以最小化形态现身，屏幕上看不见，继续跟踪。
    controller.wm.show(10);
    assert_eq!(
        controller.on_external_show(10, &[]),
        ExternalShow::KeptMinimized
    );
    assert!(controller.tracks_window(10));

    // 下一轮 plan 的 prune 不得把停在最小化的记录当成已恢复剔掉。
    let plan = controller.plan_hide(&config.setting, &[], &[], &[], &[], &[]);
    controller.commit_hide(plan);
    assert!(controller.tracks_window(10));

    // 恢复：按升级时记下的形态（Normal → SW_RESTORE）回到屏幕。
    let outcome = controller.show();
    assert_eq!(outcome.shown, 1);
    assert!(controller.wm.is_visible(10));
    assert_eq!(controller.wm.shape_of(10), Restore::Normal);
}

/// 升级压制后窗口被真正还原（非最小化现身）→ 视为外部恢复，放弃跟踪。
#[test]
fn parked_window_restored_for_real_is_released() {
    let mut config = Config::default();
    config.setting.hide_current = false;
    config.window_rules = vec![wrule(
        "桌面歌词",
        10,
        "cloudmusic.exe",
        "C:\\cloudmusic.exe",
    )];

    let wm = MockWm::new(
        vec![win("桌面歌词", 10, "cloudmusic.exe", "C:\\cloudmusic.exe")],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    do_hide(&mut controller, &mut config);

    controller.wm.show(10);
    assert_eq!(controller.on_external_show(10, &[]), ExternalShow::Rehidden);

    // 用户 / 程序把它从最小化还原成正常形态。
    controller.wm.restore(10, Restore::Normal);
    assert_eq!(controller.on_external_show(10, &[]), ExternalShow::Released);
    assert!(!controller.tracks_window(10));
}

/// 宽限期外的外部显示维持原语义：放弃跟踪，不与用户抢窗口。
#[test]
fn external_show_after_the_grace_period_releases_the_window() {
    let mut config = Config::default();
    config.setting.hide_current = false;
    config.window_rules = vec![wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe")];

    let wm = MockWm::new(vec![win("微信", 10, "WeChat.exe", "C:\\WeChat.exe")], 0);
    let mut controller = HideController::new(wm, MockEffects::default());
    do_hide(&mut controller, &mut config);

    controller.backdate_recent_hides(REHIDE_GRACE + Duration::from_secs(1));
    controller.wm.show(10);
    assert_eq!(controller.on_external_show(10, &[]), ExternalShow::Released);
    assert!(!controller.tracks_window(10));
    assert!(controller.wm.is_visible(10), "不得再去动窗口");
}

/// 静音、冻结、效率模式全开，藏起给定的窗口；`extra` 是作用范围展开带上的子进程。
fn hide_with_effects(
    windows: Vec<WindowInfo>,
    extra: &[u32],
) -> HideController<MockWm, MockEffects> {
    let mut setting = Config::default().setting;
    setting.mute_after_hide = true;
    setting.freeze_after_hide = true;
    setting.efficiency_after_hide = true;
    setting.send_before_hide = true;
    setting.resume_media_after_show = true;
    let targets: Vec<Target> = windows.iter().map(Target::from_window).collect();
    let mut pids: Vec<u32> = targets.iter().map(|t| t.pid).collect();
    pids.extend(extra);
    let mut controller = HideController::new(MockWm::new(windows, 0), MockEffects::default());
    controller.apply_hide(&setting, &targets, &pids);
    controller.backdate_recent_hides(REHIDE_GRACE + Duration::from_secs(1));
    controller
}

/// 浏览器自己把窗口叫回来：声音与运行状态一并还给它，隐藏状态随之结束，
/// 下一次按切换键是隐藏而不是一次空显示。
#[test]
fn a_released_window_takes_its_process_effects_with_it() {
    let edge = win_pid("Edge", 10, "msedge.exe", 500, "C:\\msedge.exe");
    let mut controller = hide_with_effects(vec![edge], &[501]);
    assert!(controller.is_hidden());

    controller.wm.show(10);
    assert_eq!(controller.on_external_show(10, &[]), ExternalShow::Released);

    assert!(!controller.is_hidden(), "不该再算作隐藏中");
    assert!(controller.snapshot().is_empty());
    assert!(controller.effects.mutes.borrow().contains(&(500, false)));
    assert_eq!(*controller.effects.resumes.borrow(), [500, 501]);
    assert_eq!(*controller.effects.eco_off.borrow(), [500, 501]);
    // 已经放掉的不得在之后的恢复里再来一遍，媒体也不替它续播。
    controller.show();
    assert_eq!(controller.effects.resumes.borrow().len(), 2);
    assert!(controller.effects.resumed_media.borrow().is_empty());
}

/// 同一进程还有窗口藏着：静音等照旧，直到最后一个也回来。
#[test]
fn effects_stay_while_the_process_still_has_a_hidden_window() {
    let mut controller = hide_with_effects(
        vec![
            win_pid("Edge 1", 10, "msedge.exe", 500, "C:\\msedge.exe"),
            win_pid("Edge 2", 11, "msedge.exe", 500, "C:\\msedge.exe"),
        ],
        &[],
    );
    controller.wm.show(10);
    controller.on_external_show(10, &[]);
    assert!(controller.is_hidden());
    assert!(!controller.effects.mutes.borrow().contains(&(500, false)));

    controller.wm.show(11);
    controller.on_external_show(11, &[]);
    assert!(!controller.is_hidden());
    assert!(controller.effects.mutes.borrow().contains(&(500, false)));
}

/// 别的进程仍藏着时只放掉回来的那个；只剩不可见窗口的进程也算仍藏着。
#[test]
fn other_hidden_processes_keep_their_effects() {
    let edge = win_pid("Edge", 10, "msedge.exe", 500, "C:\\msedge.exe");
    let music = win_pid("音乐", 20, "music.exe", 600, "C:\\music.exe");
    let mut controller = hide_with_effects(vec![edge, music], &[]);
    // 音乐退到托盘：它的记录改为「本来就不可见」。
    for t in controller.hidden.iter_mut().filter(|t| t.hwnd == 20) {
        t.restore = Restore::Skip;
    }

    controller.wm.show(10);
    controller.on_external_show(10, &[]);

    assert_eq!(*controller.effects.resumes.borrow(), [500]);
    let muted: Vec<u32> = controller.snapshot().muted.iter().map(|r| r.pid).collect();
    assert_eq!(muted, [600], "托盘里的播放器不得突然出声");
    assert!(controller.is_hidden());
}

/// 静音按映像生效：同一程序的另一个实例还藏着时，不得因为这个回来就让它出声。
#[test]
fn another_hidden_instance_of_the_same_program_stays_muted() {
    let mut controller = hide_with_effects(
        vec![
            win_pid("甲", 10, "player.exe", 500, "C:\\player.exe"),
            win_pid("乙", 20, "player.exe", 600, "C:\\player.exe"),
        ],
        &[],
    );
    controller.wm.show(10);
    controller.on_external_show(10, &[]);
    assert!(controller.effects.mutes.borrow().iter().all(|(_, on)| *on));
    assert_eq!(*controller.effects.resumes.borrow(), [500], "解冻不受影响");

    controller.wm.show(20);
    controller.on_external_show(20, &[]);
    assert!(controller.snapshot().is_empty(), "都回来之后一并取消");
    assert!(controller.effects.mutes.borrow().contains(&(600, false)));
}

/// 事件送达时窗口又看不见了：还没回来，继续跟踪；真正露面的那次再撤销。
#[test]
fn a_window_that_only_flashed_is_still_tracked() {
    let edge = win_pid("Edge", 10, "msedge.exe", 500, "C:\\msedge.exe");
    let mut controller = hide_with_effects(vec![edge], &[]);
    assert_eq!(
        controller.on_external_show(10, &[]),
        ExternalShow::StillHidden
    );
    assert!(controller.tracks_window(10));
    assert!(controller.effects.mutes.borrow().iter().all(|(_, on)| *on));

    controller.wm.show(10);
    assert_eq!(controller.on_external_show(10, &[]), ExternalShow::Released);
    assert!(!controller.is_hidden());
}

/// 只剩不可见窗口的进程，与回来的窗口同属一个程序时随它一起放掉；
/// 同一程序的两个实例先后回来也不得互相挡住。
#[test]
fn idle_processes_of_the_same_program_are_released_together() {
    let player = |title: &str, hwnd, pid| win_pid(title, hwnd, "p.exe", pid, "C:\\p.exe");
    let mut controller = hide_with_effects(
        vec![
            player("甲", 10, 500),
            player("甲的后台窗口", 11, 500),
            player("乙", 20, 600),
            player("乙的后台窗口", 21, 600),
            player("辅助进程", 31, 700),
        ],
        &[],
    );
    for t in controller.hidden.iter_mut().filter(|t| t.hwnd % 10 == 1) {
        t.restore = Restore::Skip;
    }

    controller.wm.show(10);
    controller.on_external_show(10, &[]);
    assert!(controller.is_hidden(), "乙还藏着");
    assert!(controller.effects.mutes.borrow().iter().all(|(_, on)| *on));

    controller.wm.show(20);
    controller.on_external_show(20, &[]);
    assert!(!controller.is_hidden());
    assert!(controller.effects.mutes.borrow().iter().any(|(_, on)| !on));
}

/// 播放器藏着期间关掉了窗口、只留托盘：别的程序回来不得让它突然出声；它退出后不再碍事。
#[test]
fn a_program_left_in_the_tray_stays_muted_until_it_exits() {
    let edge = |hwnd, pid| win_pid("Edge", hwnd, "msedge.exe", pid, "C:\\msedge.exe");
    let music = win_pid("音乐", 20, "music.exe", 600, "C:\\music.exe");
    let mut controller = hide_with_effects(vec![edge(10, 500), music], &[]);
    controller.wm.destroy(20);
    controller.on_window_destroyed(20, &[]);
    assert_eq!(controller.live_muted_paths(&controller.muted).len(), 2);

    controller.wm.show(10);
    controller.on_external_show(10, &[]);
    assert!(controller.effects.mutes.borrow().contains(&(500, false)));
    assert!(!controller.effects.mutes.borrow().contains(&(600, false)));
    assert_eq!(*controller.effects.resumes.borrow(), [500]);

    controller.wm.start_overrides.borrow_mut().insert(600, 0);
    assert!(controller.live_muted_paths(&controller.muted).is_empty());
}

/// 同一程序还寄存在别的工作区里：不得让它跟着出声，但这边不再算隐藏中。
#[test]
fn a_program_muted_in_another_drawer_stays_silent() {
    let edge = win_pid("Edge", 10, "msedge.exe", 500, "C:\\msedge.exe");
    let mut controller = hide_with_effects(vec![edge], &[]);
    controller.wm.show(10);
    controller.on_external_show(10, &["c:\\MSEDGE.exe".to_string()]);
    assert!(controller.effects.mutes.borrow().iter().all(|(_, on)| *on));
    assert!(!controller.is_hidden());
}

/// 一个窗口先回来，另一个藏着的随后被关掉：回来的那个此时恢复声音。
#[test]
fn closing_the_last_hidden_window_gives_the_returned_one_its_sound_back() {
    let edge = |hwnd| win_pid("Edge", hwnd, "msedge.exe", 500, "C:\\msedge.exe");
    let mut controller = hide_with_effects(vec![edge(10), edge(11)], &[]);
    controller.wm.show(10);
    controller.on_external_show(10, &[]);
    controller.wm.destroy(11);
    assert!(controller.on_window_destroyed(11, &[]));
    assert!(!controller.is_hidden());
    assert!(controller.effects.mutes.borrow().contains(&(500, false)));

    // 桌面上没有它的窗口（退到了托盘）：静音照旧。
    let mut controller = hide_with_effects(vec![edge(10)], &[]);
    controller.wm.destroy(10);
    assert!(controller.on_window_destroyed(10, &[]));
    assert!(controller.effects.mutes.borrow().iter().all(|(_, on)| *on));
}

/// 寄存在抽屉里的同样处理。
#[test]
fn a_released_stashed_window_takes_its_process_effects_with_it() {
    let edge = win_pid("Edge", 10, "msedge.exe", 500, "C:\\msedge.exe");
    let mut controller = hide_with_effects(vec![edge], &[]);
    let mut stash = controller.detach();
    controller.wm.show(10);
    controller.on_dormant_show(&mut stash, 10, &[]);
    assert!(!stash.is_hiding());
    assert!(stash.is_empty());
    assert!(controller.effects.mutes.borrow().contains(&(500, false)));
}

/// 升级前窗口是最大化的，恢复时应回到最大化。
#[test]
fn parked_maximized_window_comes_back_maximized() {
    let mut config = Config::default();
    config.setting.hide_current = false;
    config.window_rules = vec![wrule(
        "桌面歌词",
        10,
        "cloudmusic.exe",
        "C:\\cloudmusic.exe",
    )];

    let wm = MockWm::new(
        vec![win("桌面歌词", 10, "cloudmusic.exe", "C:\\cloudmusic.exe")],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    do_hide(&mut controller, &mut config);

    controller.wm.set_shape(10, Restore::Maximized);
    controller.wm.show(10);
    assert_eq!(controller.on_external_show(10, &[]), ExternalShow::Rehidden);

    let outcome = controller.show();
    assert_eq!(outcome.shown, 1);
    assert_eq!(controller.wm.shape_of(10), Restore::Maximized);
}

#[test]
fn foreground_target_takes_the_visible_foreground_window() {
    let windows = vec![
        win_pid("微信", 10, "WeChat.exe", 500, "C:\\WeChat.exe"),
        win_pid("已隐藏", 11, "app.exe", 600, "C:\\app.exe").with_visibility(false),
    ];
    assert_eq!(
        foreground_target(&windows, 10).map(|t| (t.hwnd, t.pid)),
        Some((10, 500))
    );
    assert_eq!(foreground_target(&windows, 0), None, "无前台窗口");
    assert_eq!(
        foreground_target(&windows, 11),
        None,
        "已隐藏的窗口不该再次成为目标"
    );
    assert_eq!(
        foreground_target(&windows, 99),
        None,
        "枚举不到的窗口（如附属窗口）不作为目标"
    );
}

#[test]
fn send_before_hide_fires_once_regardless_of_target_count() {
    let mut config = Config::default();
    config.setting.hide_current = false;
    config.setting.mute_after_hide = false;
    config.setting.freeze_after_hide = false;
    config.setting.send_before_hide = true;
    config.window_rules = vec![
        wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe"),
        wrule("记事本", 20, "notepad.exe", "C:\\notepad.exe"),
    ];

    let wm = MockWm::new(
        vec![
            win("微信", 10, "WeChat.exe", "C:\\WeChat.exe"),
            win("记事本", 20, "notepad.exe", "C:\\notepad.exe"),
        ],
        10,
    );
    let mut controller = HideController::new(wm, MockEffects::default());

    do_hide(&mut controller, &mut config);
    assert!(!controller.wm.is_visible(10) && !controller.wm.is_visible(20));
    assert_eq!(
        *controller.effects.pauses.borrow(),
        1,
        "多个目标也只应发送一次暂停键，否则「播放/暂停」会被切回播放"
    );
}

#[test]
fn snapshot_reflects_hidden_state_and_clears_after_show() {
    let mut config = Config::default();
    config.setting.hide_current = false;
    config.setting.mute_after_hide = true;
    config.setting.freeze_after_hide = true;
    config.window_rules = vec![wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe")];

    let wm = MockWm::new(vec![win("微信", 10, "WeChat.exe", "C:\\WeChat.exe")], 10);
    let mut controller = HideController::new(wm, MockEffects::default());

    assert!(controller.snapshot().is_empty(), "初始快照应为空");

    do_hide(&mut controller, &mut config);
    let snapshot = controller.snapshot();
    assert_eq!(ids(&snapshot.hidden), vec![(10, 10)]);
    assert_eq!(
        snapshot.frozen,
        vec![ProcRecord {
            pid: 10,
            created_at: start_of(10)
        }],
        "冻结记录应带进程创建时刻"
    );
    assert_eq!(
        snapshot.muted,
        vec![MuteRecord {
            pid: 10,
            created_at: start_of(10),
            path: "C:\\WeChat.exe".into(),
        }],
        "静音记录须带映像路径，目标进程退出后才找得回同 exe 的会话"
    );

    controller.show();
    assert!(controller.snapshot().is_empty(), "显示后快照应清空");
}

#[test]
fn planned_snapshot_matches_state_after_commit() {
    let mut config = Config::default();
    config.setting.hide_current = false;
    config.setting.mute_after_hide = true;
    config.setting.freeze_after_hide = true;
    config.window_rules = vec![wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe")];

    let wm = MockWm::new(vec![win("微信", 10, "WeChat.exe", "C:\\WeChat.exe")], 10);
    let mut controller = HideController::new(wm, MockEffects::default());

    let windows = controller.enumerate();
    let (targets, _) = resolve_targets(&mut config, &windows, 0);
    let dormant = dormant_pids(&targets, &windows);

    let plan = controller.plan_hide(&config.setting, &targets, &dormant, &dormant, &dormant, &[]);
    let planned = controller.planned_snapshot(&plan);
    controller.commit_hide(plan);
    let actual = controller.snapshot();

    assert_eq!(planned.hidden, actual.hidden);
    assert_eq!(planned.frozen, actual.frozen);
    assert_eq!(planned.muted, actual.muted);
    assert_eq!(planned.enhanced, actual.enhanced);
}

#[test]
fn restore_from_snapshot_shows_windows_and_reverts_effects() {
    let wm = MockWm::new(vec![win("微信", 10, "WeChat.exe", "C:\\WeChat.exe")], 10);
    wm.hide(10);
    let mut controller = HideController::new(wm, MockEffects::default());

    let outcome = controller.restore_from(Snapshot {
        hidden: vec![Target::bare(10, 10)],
        frozen: vec![ProcRecord {
            pid: 10,
            created_at: start_of(10),
        }],
        muted: vec![MuteRecord {
            pid: 10,
            created_at: start_of(10),
            path: "C:\\WeChat.exe".into(),
        }],
        enhanced: false,
        ..Default::default()
    });

    assert_eq!(
        outcome,
        ShowOutcome {
            shown: 1,
            stale: 0,
            refound: 0,
            skipped: 0,
            ..Default::default()
        }
    );
    assert!(!controller.is_hidden(), "恢复完成后应回到未隐藏状态");
    assert!(controller.wm.is_visible(10), "崩溃前隐藏的窗口应被找回");
    assert_eq!(*controller.effects.resumes.borrow(), vec![10], "应解冻进程");
    assert_eq!(
        *controller.effects.mutes.borrow(),
        vec![(10, false)],
        "应取消静音"
    );
    assert!(controller.snapshot().is_empty());
}

/// 上一轮隐藏了 hwnd=10（WeChat.exe / pid 10），并冻结、静音了它的进程。
fn crash_snapshot() -> Snapshot {
    Snapshot {
        hidden: vec![Target::from_window(&win(
            "微信",
            10,
            "WeChat.exe",
            "C:\\WeChat.exe",
        ))],
        frozen: vec![ProcRecord {
            pid: 10,
            created_at: start_of(10),
        }],
        muted: vec![MuteRecord {
            pid: 10,
            created_at: start_of(10),
            path: "C:\\WeChat.exe".into(),
        }],
        enhanced: false,
        ..Default::default()
    }
}

fn crashed_with(prepare: impl FnOnce(&MockWm)) -> HideController<MockWm, MockEffects> {
    let wm = MockWm::new(vec![win("微信", 10, "WeChat.exe", "C:\\WeChat.exe")], 0);
    // 上一轮核心是在窗口藏着的时候被干掉的。
    wm.hide(10);
    prepare(&wm);
    HideController::new(wm, MockEffects::default())
}

#[test]
fn adopt_keeps_windows_that_are_still_hidden_as_recorded() {
    let mut controller = crashed_with(|_| {});
    let outcome = controller.adopt_from(crash_snapshot());

    assert_eq!(
        outcome,
        AdoptOutcome {
            kept: 1,
            mismatched: 0,
            released: 0
        }
    );
    assert!(!controller.wm.is_visible(10), "接管不得把窗口弹出来");
    assert!(controller.is_hidden(), "接管后仍是隐藏状态");
    assert!(
        controller.effects.resumes.borrow().is_empty(),
        "窗口还藏着，进程就该继续冻着"
    );
    assert!(controller.snapshot().hidden.len() == 1, "记录须留着供恢复");
}

#[test]
fn adopt_drops_a_window_that_someone_already_brought_back() {
    // 解锁后游戏自己把窗口显示了出来：记录已经名不副实。
    let mut controller = crashed_with(|wm| wm.show(10));
    let outcome = controller.adopt_from(crash_snapshot());

    assert_eq!(outcome.kept, 0);
    assert_eq!(outcome.mismatched, 1);
    assert!(outcome.released > 0, "没有窗口要藏了，进程得放开");
    assert_eq!(*controller.effects.resumes.borrow(), vec![10], "应解冻");
    assert!(controller.wm.is_visible(10), "接管不得反过来把它藏回去");
}

#[test]
fn adopt_drops_records_whose_window_is_gone_or_taken_over() {
    for (name, prepare) in [
        (
            "窗口已关闭",
            Box::new(|wm: &MockWm| wm.destroy(10)) as Box<dyn Fn(&MockWm)>,
        ),
        (
            "句柄被别的进程复用",
            Box::new(|wm: &MockWm| {
                wm.pid_overrides.borrow_mut().insert(10, 999);
            }),
        ),
        (
            "PID 被回收给了别的程序",
            Box::new(|wm: &MockWm| {
                wm.paths
                    .borrow_mut()
                    .insert(10, "C:\\Other.exe".to_string());
            }),
        ),
    ] {
        let mut controller = crashed_with(|wm| prepare(wm));
        let outcome = controller.adopt_from(crash_snapshot());
        assert_eq!(outcome.kept, 0, "{name}");
        assert_eq!(outcome.mismatched, 1, "{name}");
    }
}

#[test]
fn adopt_does_not_judge_visibility_of_skip_records() {
    // 隐藏前就不可见的窗口本程序没动过它，可见与否都不算失配。
    let mut controller = crashed_with(|wm| wm.show(10));
    let mut snapshot = crash_snapshot();
    snapshot.hidden[0].restore = Restore::Skip;

    let outcome = controller.adopt_from(snapshot);
    assert_eq!(outcome.kept, 1);
    assert_eq!(outcome.mismatched, 0);
}

#[test]
fn adopt_keeps_effects_as_long_as_one_window_survives() {
    let wm = MockWm::new(
        vec![
            win("微信", 10, "WeChat.exe", "C:\\WeChat.exe"),
            win("记事本", 20, "notepad.exe", "C:\\notepad.exe"),
        ],
        0,
    );
    wm.hide(10);
    wm.hide(20);
    // 其中一个被人显示了出来，另一个还藏着。
    wm.show(20);
    let mut controller = HideController::new(wm, MockEffects::default());

    let mut snapshot = crash_snapshot();
    snapshot.hidden.push(Target::from_window(&win(
        "记事本",
        20,
        "notepad.exe",
        "C:\\notepad.exe",
    )));

    let outcome = controller.adopt_from(snapshot);
    assert_eq!(outcome.kept, 1);
    assert_eq!(outcome.mismatched, 1);
    assert_eq!(outcome.released, 0, "还有窗口藏着，副作用不动");
    assert!(
        controller.effects.resumes.borrow().is_empty(),
        "不得解冻仍在隐藏的进程"
    );
}

#[test]
fn dead_handle_is_pruned_and_reused_handle_can_hide_again() {
    let setting = Setting {
        hide_current: false,
        ..Setting::default()
    };
    let wm = MockWm::new(vec![win("微信", 10, "WeChat.exe", "C:\\WeChat.exe")], 10);
    let mut controller = HideController::new(wm, MockEffects::default());

    controller.apply_hide(&setting, &[Target::bare(10, 10)], &[]);
    assert_eq!(controller.hidden_count(), 1);

    // 旧窗口销毁，句柄随后被新窗口复用。
    controller.wm.destroy(10);
    controller.wm.revive(10);

    controller.apply_hide(&setting, &[Target::bare(10, 10)], &[]);
    assert_eq!(
        controller.hidden_count(),
        1,
        "死记录应被剪掉，复用句柄的新窗口不应被误判为已隐藏"
    );
    assert!(!controller.wm.is_visible(10), "新窗口应真的被隐藏");
}

#[test]
fn show_skips_destroyed_and_reused_handles() {
    let setting = Setting {
        hide_current: false,
        ..Setting::default()
    };
    let wm = MockWm::new(
        vec![
            win("微信", 10, "WeChat.exe", "C:\\WeChat.exe"),
            win("记事本", 20, "notepad.exe", "C:\\notepad.exe"),
            win("画图", 30, "mspaint.exe", "C:\\mspaint.exe"),
        ],
        10,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    controller.apply_hide(
        &setting,
        &[
            Target::bare(10, 10),
            Target::bare(20, 20),
            Target::bare(30, 30),
        ],
        &[],
    );

    controller.wm.destroy(10); // 窗口已退出。
    controller.wm.pid_overrides.borrow_mut().insert(20, 999); // 句柄被别的进程复用。

    let outcome = controller.show();
    assert_eq!(
        outcome,
        ShowOutcome {
            shown: 1,
            stale: 2,
            refound: 0,
            skipped: 0,
            ..Default::default()
        },
        "死句柄与被复用句柄都应跳过"
    );
    assert!(!controller.wm.is_visible(20), "被复用的句柄不得被弹出来");
    assert!(controller.wm.is_visible(30), "正常窗口应恢复");
}

#[test]
fn resume_is_skipped_when_pid_was_recycled_or_process_exited() {
    let setting = Setting {
        hide_current: false,
        mute_after_hide: false,
        freeze_after_hide: true,
        ..Setting::default()
    };
    let wm = MockWm::new(
        vec![
            win_pid("A", 10, "a.exe", 100, "C:\\a.exe"),
            win_pid("B", 20, "b.exe", 200, "C:\\b.exe"),
        ],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    controller.apply_hide(
        &setting,
        &[Target::bare(10, 100), Target::bare(20, 200)],
        &[100, 200],
    );

    // PID 100 被回收给了新进程（创建时刻变了）；PID 200 的进程已退出。
    controller
        .wm
        .start_overrides
        .borrow_mut()
        .insert(100, 9_999);
    controller.wm.start_overrides.borrow_mut().insert(200, 0);

    controller.show();
    assert!(
        controller.effects.resumes.borrow().is_empty(),
        "身份不符或已退出的进程不得解冻，避免干扰无关进程"
    );
}

/// 静音的目标在隐藏期间被关掉，恢复时仍要取消静音。静音波及的是同映像的
/// 全部会话，它们未必随目标进程一起消失；误伤由会话级记账挡着，不靠存活校验。
#[test]
fn unmute_still_runs_after_the_target_process_exits() {
    let setting = Setting {
        hide_current: false,
        mute_after_hide: true,
        ..Setting::default()
    };
    let wm = MockWm::new(
        vec![win_pid("微信", 10, "WeChat.exe", 100, "C:\\WeChat.exe")],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    controller.apply_hide(&setting, &[Target::bare(10, 100)], &[]);
    assert_eq!(*controller.effects.mutes.borrow(), vec![(100, true)]);

    // 进程已退出。
    controller.wm.start_overrides.borrow_mut().insert(100, 0);

    controller.show();
    assert_eq!(
        *controller.effects.mutes.borrow(),
        vec![(100, true), (100, false)],
        "目标进程已退出也要取消静音，同 exe 的其他会话还等着解除"
    );
}

/// 部分释放同样不看存活：道理与 [`unmute_still_runs_after_the_target_process_exits`] 一致。
#[test]
fn release_pids_unmutes_even_if_the_process_is_gone() {
    let setting = Setting {
        hide_current: false,
        mute_after_hide: true,
        ..Setting::default()
    };
    let wm = MockWm::new(
        vec![win_pid("微信", 10, "WeChat.exe", 100, "C:\\WeChat.exe")],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    controller.apply_hide(&setting, &[Target::bare(10, 100)], &[]);
    controller.wm.start_overrides.borrow_mut().insert(100, 0);

    controller.release_pids(&[100]);
    assert_eq!(
        *controller.effects.mutes.borrow(),
        vec![(100, true), (100, false)]
    );
}

/// 暂停目标要带上被隐藏进程的身份，而不是只给一个「发不发」的布尔：
/// 发之前得先确认是这些进程在出声，别把无关的后台播放器一起停了。
#[test]
fn pause_targets_carry_the_hidden_processes() {
    let setting = Setting {
        hide_current: false,
        send_before_hide: true,
        ..Setting::default()
    };
    let wm = MockWm::new(
        vec![win_pid("微信", 10, "WeChat.exe", 100, "C:\\WeChat.exe")],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    let plan = controller.plan_hide(&setting, &[Target::bare(10, 100)], &[], &[], &[], &[]);

    assert_eq!(
        plan.pause,
        vec![PauseTarget {
            pid: 100,
            path: "C:\\WeChat.exe".into()
        }],
        "暂停目标须带映像路径，SMTC 靠它认出是哪个程序的媒体会话"
    );
}

/// 开了续播时，恢复要把暂停过的目标交回去续播。
#[test]
fn resume_media_plays_back_what_this_round_paused() {
    let setting = Setting {
        hide_current: false,
        send_before_hide: true,
        resume_media_after_show: true,
        ..Setting::default()
    };
    let wm = MockWm::new(
        vec![win_pid(
            "网易云",
            10,
            "cloudmusic.exe",
            100,
            "C:\\cloudmusic.exe",
        )],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    controller.apply_hide(&setting, &[Target::bare(10, 100)], &[]);
    assert_eq!(*controller.effects.pauses.borrow(), 1);

    controller.show();
    assert_eq!(
        *controller.effects.resumed_media.borrow(),
        vec![Some(vec![PauseTarget {
            pid: 100,
            path: "C:\\cloudmusic.exe".into()
        }])],
        "开了续播就该把这一轮暂停过的目标交回去"
    );
}

/// 默认不续播：恢复时只丢掉暂停记账，不替用户重新播放。
#[test]
fn without_resume_media_the_bookkeeping_is_dropped_instead() {
    let setting = Setting {
        hide_current: false,
        send_before_hide: true,
        ..Setting::default()
    };
    let wm = MockWm::new(
        vec![win_pid(
            "网易云",
            10,
            "cloudmusic.exe",
            100,
            "C:\\cloudmusic.exe",
        )],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    assert!(
        !setting.resume_media_after_show,
        "续播须默认关闭：替用户擅自恢复播放比不恢复更扰人"
    );
    controller.apply_hide(&setting, &[Target::bare(10, 100)], &[]);

    controller.show();
    assert_eq!(
        *controller.effects.resumed_media.borrow(),
        vec![None],
        "不续播时该丢掉记账，免得留到下一轮被误播"
    );
}

/// 续播与否在隐藏那一刻定下：隐藏期间把设置关掉，这一轮仍按当时的意图续播。
#[test]
fn resume_media_intent_is_fixed_at_hide_time() {
    let mut setting = Setting {
        hide_current: false,
        send_before_hide: true,
        resume_media_after_show: true,
        ..Setting::default()
    };
    let wm = MockWm::new(
        vec![win_pid(
            "网易云",
            10,
            "cloudmusic.exe",
            100,
            "C:\\cloudmusic.exe",
        )],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    controller.apply_hide(&setting, &[Target::bare(10, 100)], &[]);

    // 隐藏期间用户改了设置，本轮恢复不受影响。
    setting.resume_media_after_show = false;

    controller.show();
    assert!(
        matches!(
            controller.effects.resumed_media.borrow().as_slice(),
            [Some(_)]
        ),
        "恢复须还原隐藏时的意图，不看改过的设置"
    );
}

/// 窗口原本就不可见、这一轮只做冻结时照样要暂停：进程一挂起，声音就卡住了。
#[test]
fn freeze_only_round_still_pauses_media() {
    let setting = Setting {
        hide_current: false,
        send_before_hide: true,
        freeze_after_hide: true,
        ..Setting::default()
    };
    let wm = MockWm::new(
        vec![win_pid("微信", 10, "WeChat.exe", 100, "C:\\WeChat.exe")],
        0,
    );
    wm.hide(10); // 隐藏前就不可见，本程序不动它的可见性。
    let mut controller = HideController::new(wm, MockEffects::default());
    let plan = controller.plan_hide(&setting, &[Target::bare(10, 100)], &[100], &[], &[], &[]);

    assert!(
        plan.fresh.iter().all(|t| t.restore == Restore::Skip),
        "窗口本来就不可见，应记为 Skip"
    );
    assert_eq!(
        plan.pause,
        vec![PauseTarget {
            pid: 100,
            path: "C:\\WeChat.exe".into()
        }],
        "只做冻结的一轮同样要暂停"
    );
}

#[test]
fn plan_fills_missing_pid_and_drops_unresolvable_targets() {
    let setting = Setting {
        hide_current: false,
        ..Setting::default()
    };
    let wm = MockWm::new(
        vec![win_pid("画图", 30, "mspaint.exe", 33, "C:\\mspaint.exe")],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());

    // hwnd 40 不存在（is_window=false），hwnd 30 的 pid 现场补查为 33。
    controller.apply_hide(&setting, &[Target::bare(30, 0), Target::bare(40, 0)], &[]);
    assert_eq!(controller.hidden_count(), 1, "查无此窗的目标应被剔除");
    assert_eq!(
        controller.release_pids(&[33]),
        1,
        "补齐 PID 后 release_pids 应能按进程释放该窗口"
    );
}

#[test]
fn forget_window_removes_record_and_update_title_syncs_it() {
    let setting = Setting {
        hide_current: false,
        mute_after_hide: false,
        ..Setting::default()
    };
    let wm = MockWm::new(vec![win("微信", 10, "WeChat.exe", "C:\\WeChat.exe")], 0);
    let mut controller = HideController::new(wm, MockEffects::default());
    controller.apply_hide(
        &setting,
        &[Target::from_window(&win(
            "微信",
            10,
            "WeChat.exe",
            "C:\\WeChat.exe",
        ))],
        &[],
    );

    assert!(controller.tracks_window(10));
    assert!(controller.update_title(10, "微信 - 新会话"));
    assert!(
        !controller.update_title(10, "微信 - 新会话"),
        "标题未变不算更新"
    );
    assert!(
        !controller.update_title(10, zonedeck_common::NO_TITLE),
        "NO_TITLE 不参与同步"
    );
    assert_eq!(controller.snapshot().hidden[0].title, "微信 - 新会话");

    assert!(
        !controller.on_window_destroyed(99, &[]),
        "未记录的句柄无事发生"
    );
    assert!(controller.on_window_destroyed(10, &[]));
    assert!(!controller.is_hidden(), "记录移除后不再处于隐藏态");
}

#[test]
fn sync_rule_titles_updates_exact_rules_only() {
    let mut rules = vec![
        wrule("旧标题", 10, "app.exe", "C:\\app.exe"),
        WindowRule::from_regex("^项目"),
    ];
    assert!(sync_rule_titles(&mut rules, 10, "新标题"));
    assert_eq!(rules[0].title, "新标题");
    assert!(
        !sync_rule_titles(&mut rules, 10, "新标题"),
        "标题未变不算更新"
    );
    assert!(
        !sync_rule_titles(&mut rules, 99, "别的"),
        "句柄不匹配不更新"
    );
    assert!(
        !sync_rule_titles(&mut rules, 10, NO_TITLE),
        "NO_TITLE 不参与同步"
    );
}

#[test]
fn show_refinds_stale_records_by_path_and_title() {
    let setting = Setting {
        hide_current: false,
        ..Setting::default()
    };
    // 99 是同进程同标题的新窗口，当前不可见。
    let wm = MockWm::new(
        vec![
            win_pid("微信", 10, "WeChat.exe", 500, "C:\\WeChat.exe"),
            win_pid("微信", 99, "WeChat.exe", 600, "C:\\WeChat.exe"),
        ],
        0,
    );
    wm.hide(99);
    let mut controller = HideController::new(wm, MockEffects::default());
    controller.apply_hide(
        &setting,
        &[Target::from_window(&win_pid(
            "微信",
            10,
            "WeChat.exe",
            500,
            "C:\\WeChat.exe",
        ))],
        &[],
    );

    controller.wm.destroy(10);
    let outcome = controller.show();
    assert_eq!(
        outcome,
        ShowOutcome {
            shown: 0,
            stale: 1,
            refound: 1,
            skipped: 0,
            ..Default::default()
        }
    );
    assert!(
        controller.wm.is_visible(99),
        "应按进程路径 + 标题找回重建的窗口"
    );
}

#[test]
fn refind_skips_visible_windows_and_records_without_info() {
    let setting = Setting {
        hide_current: false,
        ..Setting::default()
    };
    let wm = MockWm::new(
        vec![
            win_pid("微信", 10, "WeChat.exe", 500, "C:\\WeChat.exe"),
            win_pid("微信", 99, "WeChat.exe", 600, "C:\\WeChat.exe"),
        ],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    // bare 目标没有路径 / 标题信息，失效后无从找回。
    controller.apply_hide(&setting, &[Target::bare(10, 500)], &[]);
    controller.wm.destroy(10);
    let outcome = controller.show();
    assert_eq!(outcome.refound, 0, "无路径 / 标题信息的记录不找回");
    assert!(controller.wm.is_visible(99), "可见窗口不受影响");
}

/// 隐藏前就不可见的窗口：照常施加副作用，但恢复时不予显示。
#[test]
fn already_invisible_windows_get_effects_but_are_not_shown() {
    let setting = Setting {
        hide_current: false,
        mute_after_hide: true,
        ..Setting::default()
    };
    // 10 存在但已不可见（程序自己藏起来的），20 可见；两者都被规则命中。
    let wm = MockWm::new(
        vec![
            win_pid("Steam", 10, "steam.exe", 500, "C:\\steam.exe"),
            win_pid("记事本", 20, "notepad.exe", 600, "C:\\notepad.exe"),
        ],
        0,
    );
    wm.hide(10);
    let mut controller = HideController::new(wm, MockEffects::default());

    controller.apply_hide(
        &setting,
        &[Target::bare(10, 500), Target::bare(20, 600)],
        &[],
    );
    assert_eq!(
        controller.hidden_count(),
        2,
        "已不可见的窗口也要入集，否则恢复时没法撤销施加在它身上的副作用"
    );
    assert_eq!(
        controller.snapshot().hidden[0].restore,
        Restore::Skip,
        "它该被记为不予显示"
    );
    assert_eq!(
        *controller.effects.mutes.borrow(),
        vec![(500, true), (600, true)],
        "两个进程都该被静音——窗口藏着不代表进程没在放声音"
    );

    let outcome = controller.show();
    assert_eq!(
        outcome,
        ShowOutcome {
            shown: 1,
            stale: 0,
            refound: 0,
            skipped: 1,
            ..Default::default()
        },
        "只有记事本被显示，Steam 计入 skipped"
    );
    assert!(controller.wm.is_visible(20), "记事本应恢复");
    assert!(
        !controller.wm.is_visible(10),
        "Steam 自己藏起来的窗口不得被恢复弹出"
    );
    assert_eq!(
        *controller.effects.mutes.borrow(),
        vec![(500, true), (600, true), (500, false), (600, false)],
        "两个进程都该取消静音"
    );
}

/// 一个窗口都没藏成、也没施加副作用：这一轮什么都没发生，不算隐藏状态。
#[test]
fn a_round_that_touched_nothing_is_not_a_hidden_state() {
    let setting = Setting {
        hide_current: false,
        mute_after_hide: false,
        ..Setting::default()
    };
    // 窗口是目标程序自己藏起来的，本程序没动过它。
    let wm = MockWm::new(
        vec![win_pid("音乐", 10, "music.exe", 500, "C:\\music.exe")],
        0,
    );
    wm.hide(10);
    let mut controller = HideController::new(wm, MockEffects::default());

    controller.apply_hide(&setting, &[Target::bare(10, 500)], &[]);
    assert_eq!(
        controller.snapshot().hidden[0].restore,
        Restore::Skip,
        "前提：这条记录不改动可见性"
    );
    assert!(!controller.is_hidden(), "什么都没动就不该显示成隐藏状态");
    assert!(
        controller.tracks_any(),
        "记录照常入集，这一轮不该被自动隐藏再跑一遍"
    );
}

/// 窗口本来就藏着、只施加了副作用：仍算隐藏状态。
#[test]
fn effects_alone_still_count_as_a_hidden_state() {
    let setting = Setting {
        hide_current: false,
        mute_after_hide: true,
        freeze_after_hide: true,
        ..Setting::default()
    };
    let wm = MockWm::new(
        vec![win_pid("音乐", 10, "music.exe", 500, "C:\\music.exe")],
        0,
    );
    wm.hide(10);
    let mut controller = HideController::new(wm, MockEffects::default());

    controller.apply_hide(&setting, &[Target::bare(10, 500)], &[500]);
    assert_eq!(controller.snapshot().hidden[0].restore, Restore::Skip);
    assert_eq!(*controller.effects.suspends.borrow(), vec![500]);
    assert!(controller.is_hidden(), "进程还冻着，就得让用户能恢复");

    controller.show();
    assert!(!controller.is_hidden(), "副作用撤销后回到未隐藏状态");
}

/// 可见窗口一个不剩的进程同样该被冻结。
#[test]
fn process_with_only_invisible_windows_is_still_freezable() {
    let windows = vec![
        win_pid("微信", 10, "WeChat.exe", 500, "C:\\WeChat.exe").with_visibility(false),
        win_pid("文件传输助手", 11, "WeChat.exe", 500, "C:\\WeChat.exe").with_visibility(false),
    ];
    let targets = vec![Target::bare(10, 500)];
    assert_eq!(
        dormant_pids(&targets, &windows),
        vec![500],
        "它本来就藏着，冻结正是用户要的"
    );
}

/// 还剩一个不在隐藏目标里的可见窗口时不冻结。
#[test]
fn one_visible_window_left_open_still_blocks_freezing() {
    let windows = vec![
        win_pid("微信", 10, "WeChat.exe", 500, "C:\\WeChat.exe").with_visibility(false),
        win_pid("聊天窗口", 11, "WeChat.exe", 500, "C:\\WeChat.exe"),
    ];
    let targets = vec![Target::bare(10, 500)];
    assert!(
        dormant_pids(&targets, &windows).is_empty(),
        "还有窗口开着时不应冻结"
    );
}

// ---- 隐藏前先最小化 ----------------------------------------------------

/// 便捷设置：只开「隐藏前先最小化」，其余副作用全关。
fn minimizing_setting() -> Setting {
    Setting {
        hide_current: false,
        mute_after_hide: false,
        minimize_before_hide: true,
        ..Setting::default()
    }
}

#[test]
fn normal_window_is_minimized_then_hidden_and_restored_to_normal() {
    let wm = MockWm::new(vec![win("记事本", 10, "notepad.exe", "C:\\notepad.exe")], 0);
    let mut controller = HideController::new(wm, MockEffects::default());

    controller.apply_hide(&minimizing_setting(), &[Target::bare(10, 10)], &[]);
    assert_eq!(
        controller.snapshot().hidden[0].restore,
        Restore::Normal,
        "普通窗口应记为 Normal"
    );
    assert!(!controller.wm.is_visible(10), "应已隐藏");
    assert_eq!(
        *controller.wm.moves.borrow(),
        vec!["min:10"],
        "隐藏前应先最小化"
    );

    controller.show();
    assert!(controller.wm.is_visible(10));
    assert_eq!(
        controller.wm.shape_of(10),
        Restore::Normal,
        "恢复应还原成普通大小"
    );
}

#[test]
fn maximized_window_is_restored_to_maximized_not_normal() {
    let wm = MockWm::new(vec![win("浏览器", 10, "browser.exe", "C:\\browser.exe")], 0);
    wm.set_shape(10, Restore::Maximized);
    let mut controller = HideController::new(wm, MockEffects::default());

    controller.apply_hide(&minimizing_setting(), &[Target::bare(10, 10)], &[]);
    assert_eq!(controller.snapshot().hidden[0].restore, Restore::Maximized);

    controller.show();
    assert_eq!(
        controller.wm.shape_of(10),
        Restore::Maximized,
        "隐藏前是最大化，恢复就该是最大化，而不是被还原成普通大小"
    );
}

#[test]
fn window_already_minimized_stays_minimized_after_restore() {
    let wm = MockWm::new(vec![win("音乐", 10, "music.exe", "C:\\music.exe")], 0);
    wm.set_shape(10, Restore::Minimized);
    let mut controller = HideController::new(wm, MockEffects::default());

    controller.apply_hide(&minimizing_setting(), &[Target::bare(10, 10)], &[]);
    assert_eq!(controller.snapshot().hidden[0].restore, Restore::Minimized);

    controller.show();
    assert!(controller.wm.is_visible(10), "应重新可见");
    assert_eq!(
        controller.wm.shape_of(10),
        Restore::Minimized,
        "本程序没最小化过它，恢复时也不该替它还原大小"
    );
}

/// 关掉该选项时不最小化，恢复只是显示出来。
#[test]
fn minimize_disabled_leaves_hide_and_show_untouched() {
    let setting = Setting {
        hide_current: false,
        mute_after_hide: false,
        ..Setting::default()
    };
    let wm = MockWm::new(vec![win("浏览器", 10, "browser.exe", "C:\\browser.exe")], 0);
    wm.set_shape(10, Restore::Maximized);
    let mut controller = HideController::new(wm, MockEffects::default());

    controller.apply_hide(&setting, &[Target::bare(10, 10)], &[]);
    assert_eq!(controller.snapshot().hidden[0].restore, Restore::Show);
    assert!(
        controller.wm.moves.borrow().is_empty(),
        "不该最小化任何窗口"
    );

    controller.show();
    assert!(controller.wm.is_visible(10));
    assert_eq!(
        controller.wm.shape_of(10),
        Restore::Maximized,
        "SW_SHOW 只改可见性，形态原样保留"
    );
}

/// 缺 `restore` 字段的恢复文件读进来回落 `Show`。
#[test]
fn legacy_target_without_restore_field_falls_back_to_show() {
    // MockWm 的 win() 约定 pid == hwnd。
    let t: Target =
        serde_json::from_str(r#"{"hwnd":10,"pid":10,"process_path":"","title":""}"#).unwrap();
    assert_eq!(t.restore, Restore::Show);

    let wm = MockWm::new(vec![win("微信", 10, "WeChat.exe", "C:\\WeChat.exe")], 0);
    wm.hide(10);
    let mut controller = HideController::new(wm, MockEffects::default());
    let outcome = controller.restore_from(Snapshot {
        hidden: vec![t],
        ..Default::default()
    });
    assert_eq!(outcome.shown, 1, "旧快照的窗口照常恢复显示");
    assert!(controller.wm.is_visible(10));
}

// ---- 效率模式 ----------------------------------------------------------

/// 效率模式独立于冻结：不开冻结也照样施加，恢复时撤销。
#[test]
fn efficiency_applies_without_freezing_and_is_cleared_on_show() {
    let setting = Setting {
        hide_current: false,
        freeze_after_hide: false,
        efficiency_after_hide: true,
        ..Setting::default()
    };
    let wm = MockWm::new(vec![win_pid("A", 10, "a.exe", 100, "C:\\a.exe")], 0);
    let mut controller = HideController::new(wm, MockEffects::default());
    controller.apply_hide(&setting, &[Target::bare(10, 100)], &[100]);

    assert_eq!(*controller.effects.eco_on.borrow(), vec![100]);
    assert!(
        controller.effects.suspends.borrow().is_empty(),
        "没开冻结就不该冻结"
    );

    controller.show();
    assert_eq!(
        *controller.effects.eco_off.borrow(),
        vec![100],
        "恢复时应撤销效率模式"
    );
}

/// 冻结与效率模式同开时，效率模式排在冻结之前。
#[test]
fn efficiency_is_applied_before_freezing() {
    let setting = Setting {
        hide_current: false,
        freeze_after_hide: true,
        efficiency_after_hide: true,
        ..Setting::default()
    };
    let wm = MockWm::new(vec![win_pid("A", 10, "a.exe", 100, "C:\\a.exe")], 0);
    let mut controller = HideController::new(wm, MockEffects::default());
    controller.apply_hide(&setting, &[Target::bare(10, 100)], &[100]);

    assert_eq!(
        *controller.effects.order.borrow(),
        vec!["eco_on:100", "suspend:100"],
    );

    controller.show();
    assert_eq!(
        *controller.effects.order.borrow(),
        vec!["eco_on:100", "suspend:100", "resume:100", "eco_off:100"],
        "恢复时先解冻再还调度待遇"
    );
}

#[test]
fn efficiency_is_skipped_when_the_option_is_off() {
    let setting = Setting {
        hide_current: false,
        efficiency_after_hide: false,
        ..Setting::default()
    };
    let wm = MockWm::new(vec![win_pid("A", 10, "a.exe", 100, "C:\\a.exe")], 0);
    let mut controller = HideController::new(wm, MockEffects::default());
    controller.apply_hide(&setting, &[Target::bare(10, 100)], &[100]);

    assert!(controller.effects.eco_on.borrow().is_empty());
}

/// 快照要带上效率模式记录。
#[test]
fn efficiency_survives_the_recovery_snapshot() {
    let setting = Setting {
        hide_current: false,
        efficiency_after_hide: true,
        ..Setting::default()
    };
    let wm = MockWm::new(vec![win_pid("A", 10, "a.exe", 100, "C:\\a.exe")], 0);
    let mut controller = HideController::new(wm, MockEffects::default());
    controller.apply_hide(&setting, &[Target::bare(10, 100)], &[100]);

    let snapshot = controller.snapshot();
    assert_eq!(
        snapshot
            .efficiency
            .iter()
            .map(|r| r.pid)
            .collect::<Vec<_>>(),
        vec![100]
    );
    assert!(!snapshot.is_empty(), "带效率模式记录的快照不算空");

    // 换一个控制器从快照恢复，应当把效率模式撤掉。
    let wm = MockWm::new(vec![win_pid("A", 10, "a.exe", 100, "C:\\a.exe")], 0);
    let mut fresh = HideController::new(wm, MockEffects::default());
    fresh.restore_from(snapshot);
    assert_eq!(*fresh.effects.eco_off.borrow(), vec![100]);
}

// ---- 降低内存占用 ------------------------------------------------------

#[test]
fn trimming_runs_once_per_frozen_process_right_after_suspend() {
    let setting = Setting {
        hide_current: false,
        freeze_after_hide: true,
        trim_memory_after_freeze: true,
        ..Setting::default()
    };
    let wm = MockWm::new(
        vec![
            win_pid("A", 10, "a.exe", 100, "C:\\a.exe"),
            win_pid("B", 20, "b.exe", 200, "C:\\b.exe"),
        ],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    controller.apply_hide(
        &setting,
        &[Target::bare(10, 100), Target::bare(20, 200)],
        &[100, 200],
    );

    assert_eq!(*controller.effects.trims.borrow(), vec![100, 200]);
    assert_eq!(
        *controller.effects.order.borrow(),
        vec!["suspend:100", "trim:100", "suspend:200", "trim:200"],
        "清空工作集必须紧跟在挂起之后：还在跑的进程会立刻把页读回来"
    );
}

#[test]
fn trimming_is_skipped_when_the_option_is_off() {
    let setting = Setting {
        hide_current: false,
        freeze_after_hide: true,
        trim_memory_after_freeze: false,
        ..Setting::default()
    };
    let wm = MockWm::new(vec![win_pid("A", 10, "a.exe", 100, "C:\\a.exe")], 0);
    let mut controller = HideController::new(wm, MockEffects::default());
    controller.apply_hide(&setting, &[Target::bare(10, 100)], &[100]);

    assert_eq!(*controller.effects.suspends.borrow(), vec![100], "照常冻结");
    assert!(
        controller.effects.trims.borrow().is_empty(),
        "没开选项就不该清工作集"
    );
}

/// 不冻结就没有可清的对象。
#[test]
fn trimming_needs_something_frozen_to_act_on() {
    let setting = Setting {
        hide_current: false,
        freeze_after_hide: false,
        trim_memory_after_freeze: true,
        ..Setting::default()
    };
    let wm = MockWm::new(vec![win_pid("A", 10, "a.exe", 100, "C:\\a.exe")], 0);
    let mut controller = HideController::new(wm, MockEffects::default());
    controller.apply_hide(&setting, &[Target::bare(10, 100)], &[100]);

    assert!(controller.effects.suspends.borrow().is_empty());
    assert!(
        controller.effects.trims.borrow().is_empty(),
        "总开关没开时不该冻结，自然也没有可清的工作集"
    );
}

#[test]
fn release_windows_frees_whole_process_and_shows_unknown_handles() {
    let setting = Setting {
        hide_current: false,
        mute_after_hide: true,
        freeze_after_hide: true,
        ..Setting::default()
    };
    let wm = MockWm::new(
        vec![
            win_pid("主窗口", 10, "game.exe", 500, "C:\\game.exe"),
            win_pid("子窗口", 11, "game.exe", 500, "C:\\game.exe"),
            win_pid("无关窗口", 30, "other.exe", 700, "C:\\other.exe"),
        ],
        0,
    );
    // 30 被别的途径隐藏，不在隐藏记录里。
    wm.hide(30);
    let mut controller = HideController::new(wm, MockEffects::default());
    controller.apply_hide(
        &setting,
        &[Target::bare(10, 500), Target::bare(11, 500)],
        &[500],
    );

    assert_eq!(controller.release_windows(&[10, 30]), 2);
    assert!(
        controller.wm.is_visible(10) && controller.wm.is_visible(11),
        "同进程的两个窗口应一起释放，避免解冻后仍有窗口藏着"
    );
    assert_eq!(*controller.effects.resumes.borrow(), vec![500], "应解冻");
    assert!(controller.wm.is_visible(30), "记录外的句柄应直接恢复显示");
    assert!(!controller.is_hidden());
}

#[test]
fn expand_descendants_collects_multi_level_tree() {
    // 1 → 2 → 4, 1 → 3；另有无关的 9 → 10。
    let edges = [(2, 1), (3, 1), (4, 2), (10, 9)];
    let got = expand_descendants(&[1], &edges);
    assert_eq!(got, vec![1, 2, 3, 4], "应收集根及全部后代，不含无关分支");
}

#[test]
fn expand_descendants_handles_cycles_and_self_reference() {
    // 自指 (0,0) 与环 1→2→1 都不能导致死循环。
    let edges = [(0, 0), (1, 2), (2, 1)];
    let got = expand_descendants(&[1], &edges);
    assert_eq!(got, vec![1, 2]);
}

#[test]
fn expand_descendants_dedups_overlapping_roots_and_skips_zero() {
    let edges = [(2, 1), (3, 1)];
    // 根含 0（应跳过）与重叠子树。
    let got = expand_descendants(&[1, 2, 0], &edges);
    assert_eq!(got, vec![1, 2, 3]);
}

#[test]
fn expand_descendants_leaf_root_returns_itself() {
    let edges = [(2, 1)];
    assert_eq!(expand_descendants(&[2], &edges), vec![2]);
    assert!(expand_descendants(&[], &edges).is_empty());
}

/// 便捷构造：`pid → 映像名` 映射。
fn names_of(pairs: &[(u32, &str)]) -> std::collections::HashMap<u32, String> {
    pairs
        .iter()
        .map(|(pid, name)| (*pid, name.to_string()))
        .collect()
}

#[test]
fn expand_same_image_collects_every_instance_of_the_exe() {
    let names = names_of(&[
        (100, "chrome.exe"),
        (200, "chrome.exe"),
        (300, "notepad.exe"),
    ]);
    assert_eq!(
        expand_same_image(&[100], &names),
        vec![100, 200],
        "命中一个实例即拿下同名的全部实例，无关进程不受影响"
    );
}

/// Windows 文件名大小写不敏感，多开的实例大小写可能不一致。
#[test]
fn expand_same_image_is_case_insensitive() {
    let names = names_of(&[(100, "WeChat.exe"), (200, "wechat.EXE"), (300, "other.exe")]);
    assert_eq!(expand_same_image(&[100], &names), vec![100, 200]);
}

/// 查不到名字的根 PID 仍要保留。
#[test]
fn expand_same_image_keeps_roots_with_unknown_names() {
    let names = names_of(&[(100, "a.exe")]);
    assert_eq!(expand_same_image(&[100, 999], &names), vec![100, 999]);
    assert!(expand_same_image(&[], &names).is_empty());
    assert!(
        expand_same_image(&[0], &names).is_empty(),
        "PID 0 不是进程，应被剔除"
    );
}

/// 不看亲缘关系：同名实例全收，不同名的子进程不收。
#[test]
fn expand_same_image_ignores_parentage() {
    let names = names_of(&[
        (100, "game.exe"),
        (200, "game.exe"),
        (300, "GameHelper.exe"),
    ]);
    assert_eq!(
        expand_same_image(&[100], &names),
        vec![100, 200],
        "不同名的辅助进程要靠「目标进程及所有子进程」才收得到"
    );
}

#[test]
fn disabled_effects_are_not_applied() {
    let mut config = Config::default();
    config.setting.hide_current = false;
    config.setting.mute_after_hide = false;
    config.setting.freeze_after_hide = false;
    config.setting.send_before_hide = false;
    config.window_rules = vec![wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe")];

    let wm = MockWm::new(vec![win("微信", 10, "WeChat.exe", "C:\\WeChat.exe")], 10);
    let mut controller = HideController::new(wm, MockEffects::default());

    do_hide(&mut controller, &mut config);
    assert!(controller.effects.mutes.borrow().is_empty());
    assert!(controller.effects.suspends.borrow().is_empty());
    assert_eq!(*controller.effects.pauses.borrow(), 0);
}

// ---- 白名单 ------------------------------------------------------------

/// 一条按文件名匹配、只开指定模式的白名单条目。
fn allow(process: &str, mode: IgnoreMode) -> WhitelistRule {
    let mut r = WhitelistRule::from_window(&win("", 0, process, &format!("C:\\{process}")));
    match mode {
        IgnoreMode::Hide => r.ignore_hide = true,
        IgnoreMode::Freeze => r.ignore_freeze = true,
        IgnoreMode::Mute => r.ignore_mute = true,
    }
    r
}

/// 忽略隐藏：命中的窗口留在目标表内，但带上 `Skip` 标记。
#[test]
fn ignored_windows_are_marked_skip_not_dropped() {
    let mut config = Config {
        window_rules: vec![
            wrule(
                "资源管理器",
                10,
                "explorer.exe",
                "C:\\Windows\\explorer.exe",
            ),
            wrule("微信", 20, "WeChat.exe", "C:\\WeChat.exe"),
        ],
        whitelist: Some(vec![allow("explorer.exe", IgnoreMode::Hide)]),
        ..Default::default()
    };
    let windows = vec![
        win(
            "资源管理器",
            10,
            "explorer.exe",
            "C:\\Windows\\explorer.exe",
        ),
        win("微信", 20, "WeChat.exe", "C:\\WeChat.exe"),
    ];
    let (targets, outcomes) = resolve_targets(&mut config, &windows, 0);
    assert_eq!(ids(&targets), vec![(10, 10), (20, 20)], "两个都还在表内");
    assert_eq!(targets[0].restore, Restore::Skip, "资源管理器不该被隐藏");
    assert_eq!(targets[1].restore, Restore::Show, "微信照常隐藏");
    assert_eq!(
        outcomes,
        vec![RuleOutcome::Live, RuleOutcome::Live],
        "规则本身仍然解析成功"
    );
    assert_eq!(
        dormant_pids(&targets, &windows),
        vec![20],
        "资源管理器的窗口还开着，不该被冻结或静音"
    );
}

/// 勾了「忽略隐藏」且窗口还开着：不隐藏、不冻结、也不静音。
#[test]
fn ignore_hide_with_a_visible_window_suppresses_nothing_else_either() {
    let mut config = Config {
        window_rules: vec![
            wrule("音乐", 10, "music.exe", "C:\\music.exe"),
            wrule("微信", 20, "WeChat.exe", "C:\\WeChat.exe"),
        ],
        whitelist: Some(vec![allow("music.exe", IgnoreMode::Hide)]),
        ..Default::default()
    };
    config.setting.hide_current = false;
    config.setting.mute_after_hide = true;
    config.setting.freeze_after_hide = true;

    let wm = MockWm::new(
        vec![
            win("音乐", 10, "music.exe", "C:\\music.exe"),
            win("微信", 20, "WeChat.exe", "C:\\WeChat.exe"),
        ],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    do_hide(&mut controller, &mut config);

    assert!(controller.wm.is_visible(10), "音乐的窗口必须还开着");
    assert!(!controller.wm.is_visible(20), "微信照常隐藏");
    assert_eq!(
        *controller.effects.mutes.borrow(),
        vec![(20, true)],
        "窗口还在桌面上的程序不得被静音"
    );
    assert_eq!(
        *controller.effects.suspends.borrow(),
        vec![20],
        "窗口还在桌面上的程序不得被冻结"
    );
}

/// 勾了「忽略隐藏」但已无可见窗口：冻结与静音照常施加。
#[test]
fn ignore_hide_still_freezes_and_mutes_once_it_has_no_visible_window() {
    let mut config = Config {
        window_rules: vec![wrule("音乐", 10, "music.exe", "C:\\music.exe")],
        whitelist: Some(vec![allow("music.exe", IgnoreMode::Hide)]),
        ..Default::default()
    };
    config.setting.hide_current = false;
    config.setting.mute_after_hide = true;
    config.setting.freeze_after_hide = true;

    let wm = MockWm::new(vec![win("音乐", 10, "music.exe", "C:\\music.exe")], 0);
    wm.hide(10); // 程序自己缩进了托盘
    let mut controller = HideController::new(wm, MockEffects::default());
    do_hide(&mut controller, &mut config);

    assert_eq!(*controller.effects.suspends.borrow(), vec![10], "应被冻结");
    assert_eq!(
        *controller.effects.mutes.borrow(),
        vec![(10, true)],
        "应被静音"
    );

    controller.show();
    assert!(
        !controller.wm.is_visible(10),
        "本程序没藏过它，恢复时也不得把它弹出来"
    );
    assert_eq!(*controller.effects.resumes.borrow(), vec![10], "应解冻");
}

/// 忽略隐藏也拦得住「同时隐藏当前活动窗口」。
#[test]
fn ignored_foreground_window_is_not_hidden() {
    let mut config = Config {
        whitelist: Some(vec![allow("explorer.exe", IgnoreMode::Hide)]),
        ..Default::default()
    };
    config.setting.hide_current = true;
    let windows = vec![win(
        "资源管理器",
        10,
        "explorer.exe",
        "C:\\Windows\\explorer.exe",
    )];
    let (targets, _) = resolve_targets(&mut config, &windows, 10);
    assert_eq!(
        targets.iter().map(|t| t.restore).collect::<Vec<_>>(),
        vec![Restore::Skip],
        "留在表内，但标记为不动它的可见性"
    );
    assert!(
        dormant_pids(&targets, &windows).is_empty(),
        "窗口还开着，冻结与静音都不该沾它"
    );
}

/// 目标全被「忽略隐藏」挡下：跑完一轮桌面纹丝不动，不该显示成隐藏状态。
#[test]
fn a_round_blocked_entirely_by_the_whitelist_is_not_a_hidden_state() {
    let mut config = Config {
        whitelist: Some(vec![allow("explorer.exe", IgnoreMode::Hide)]),
        ..Default::default()
    };
    config.setting.hide_current = true;
    config.setting.mute_after_hide = true;
    config.setting.freeze_after_hide = true;

    let wm = MockWm::new(
        vec![win_pid(
            "资源管理器",
            10,
            "explorer.exe",
            500,
            "C:\\Windows\\explorer.exe",
        )],
        10,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    do_hide(&mut controller, &mut config);

    assert!(controller.wm.is_visible(10), "窗口必须还在桌面上");
    assert!(controller.effects.suspends.borrow().is_empty());
    assert!(controller.effects.mutes.borrow().is_empty());
    assert!(
        !controller.is_hidden(),
        "桌面纹丝不动，托盘不该显示成隐藏状态"
    );
}

/// 任务栏与桌面不在枚举结果里，只有句柄，须由 `plan_hide` 补查路径后再判。
#[test]
fn whitelisted_taskbar_is_not_hidden_even_though_it_is_unlisted() {
    const TASKBAR: i64 = 777;
    const EXPLORER_PID: u32 = 15172;

    let mut config = Config {
        whitelist: Some(vec![allow("explorer.exe", IgnoreMode::Hide)]),
        ..Default::default()
    };
    config.setting.hide_current = true;

    let wm = MockWm::new(
        vec![win("微信", 10, "WeChat.exe", "C:\\WeChat.exe")],
        TASKBAR,
    );
    wm.add_unlisted(TASKBAR, EXPLORER_PID, "C:\\Windows\\explorer.exe");
    let mut controller = HideController::new(wm, MockEffects::default());

    let windows = controller.enumerate();
    assert!(
        !windows.iter().any(|w| w.hwnd == TASKBAR),
        "前提：任务栏不在枚举结果里"
    );
    let (targets, _) = resolve_targets(&mut config, &windows, TASKBAR);
    assert_eq!(
        targets.iter().map(|t| t.hwnd).collect::<Vec<_>>(),
        vec![TASKBAR],
        "此时只有句柄，resolve_targets 判不出它属于 explorer"
    );

    let plan = controller.plan_hide(&config.setting, &targets, &[], &[], &[], config.whitelist());
    assert_eq!(
        plan.fresh.iter().map(|t| t.restore).collect::<Vec<_>>(),
        vec![Restore::Skip],
        "补查路径后应被判为不动它的可见性"
    );
    controller.commit_hide(plan);
    assert!(controller.wm.is_visible(TASKBAR), "任务栏必须还在");
}

/// 没被白名单的枚举外窗口仍然照常隐藏。
#[test]
fn unlisted_foreground_window_is_still_hidden_without_a_whitelist_entry() {
    const TASKBAR: i64 = 777;

    let mut config = Config {
        whitelist: Some(vec![allow("别的.exe", IgnoreMode::Hide)]),
        ..Default::default()
    };
    config.setting.hide_current = true;

    let wm = MockWm::new(Vec::new(), TASKBAR);
    wm.add_unlisted(TASKBAR, 15172, "C:\\Windows\\explorer.exe");
    let mut controller = HideController::new(wm, MockEffects::default());

    let (targets, _) = resolve_targets(&mut config, &controller.enumerate(), TASKBAR);
    let plan = controller.plan_hide(&config.setting, &targets, &[], &[], &[], config.whitelist());
    assert_eq!(plan.fresh.len(), 1);
    assert_eq!(plan.fresh[0].restore, Restore::Show);
    controller.commit_hide(plan);
    assert!(!controller.wm.is_visible(TASKBAR));
}

/// 恢复工具的手动隐藏传空白名单，不受白名单影响。
#[test]
fn manual_hide_bypasses_the_whitelist() {
    const TASKBAR: i64 = 777;

    let setting = Setting {
        hide_current: false,
        ..Setting::default()
    };
    let wm = MockWm::new(Vec::new(), 0);
    wm.add_unlisted(TASKBAR, 15172, "C:\\Windows\\explorer.exe");
    let mut controller = HideController::new(wm, MockEffects::default());

    let plan = controller.plan_hide(&setting, &[Target::bare(TASKBAR, 0)], &[], &[], &[], &[]);
    assert_eq!(plan.fresh.len(), 1, "空白名单不拦任何窗口");
    assert_eq!(plan.fresh[0].restore, Restore::Show);
}

/// 不在 `mute_pids` 里的目标照常隐藏，但不静音。
#[test]
fn mute_is_gated_by_the_same_dormancy_check_as_freezing() {
    let setting = Setting {
        hide_current: false,
        mute_after_hide: true,
        ..Setting::default()
    };
    let wm = MockWm::new(
        vec![
            win_pid("A", 10, "a.exe", 100, "C:\\a.exe"),
            win_pid("B", 20, "b.exe", 200, "C:\\b.exe"),
        ],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());

    // 只有 100 过了门槛。
    let targets = [Target::bare(10, 100), Target::bare(20, 200)];
    let plan = controller.plan_hide(&setting, &targets, &[], &[], &[100], &[]);
    controller.commit_hide(plan);

    assert_eq!(controller.hidden_count(), 2, "两个窗口都照常隐藏");
    assert_eq!(
        *controller.effects.mutes.borrow(),
        vec![(100, true)],
        "没过门槛的进程不得被静音"
    );
}

/// 忽略静音：窗口照常隐藏，只是不静音。
#[test]
fn ignored_process_is_hidden_but_not_muted() {
    let mut config = Config {
        window_rules: vec![
            wrule("音乐", 10, "music.exe", "C:\\music.exe"),
            wrule("微信", 20, "WeChat.exe", "C:\\WeChat.exe"),
        ],
        whitelist: Some(vec![allow("music.exe", IgnoreMode::Mute)]),
        ..Default::default()
    };
    config.setting.mute_after_hide = true;
    config.setting.hide_current = false;

    let wm = MockWm::new(
        vec![
            win("音乐", 10, "music.exe", "C:\\music.exe"),
            win("微信", 20, "WeChat.exe", "C:\\WeChat.exe"),
        ],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    do_hide(&mut controller, &mut config);

    assert!(
        !controller.wm.is_visible(10) && !controller.wm.is_visible(20),
        "忽略静音不影响隐藏本身"
    );
    assert_eq!(
        *controller.effects.mutes.borrow(),
        vec![(20, true)],
        "只有未被白名单命中的进程被静音"
    );
}

/// 冻结白名单按映像名剔除；查不到名字的 PID 保留。
#[test]
fn freeze_whitelist_drops_matching_pids_by_image_name() {
    let names = std::collections::HashMap::from([
        (100, "explorer.exe".to_string()),
        (200, "WeChat.exe".to_string()),
    ]);
    let got = filter_freeze_whitelist(
        vec![100, 200, 300],
        &names,
        &std::collections::HashMap::new(),
        &[allow("Explorer.EXE", IgnoreMode::Freeze)],
    );
    assert_eq!(got, vec![200, 300], "大小写不敏感；未知 PID 保留");
}

/// 展开子进程树后，核心必须被内置保护挡下；白名单为空时同样生效。
/// 配置程序不在保护之列，跟着一起冻。
#[test]
fn freeze_whitelist_protects_the_core_inside_an_expanded_tree() {
    // explorer(100) → 核心(200) → 配置程序(300)，另有普通子进程 400。
    let edges = [(200, 100), (300, 200), (400, 100)];
    let expanded = expand_descendants(&[100], &edges);
    assert_eq!(expanded, vec![100, 200, 300, 400], "先展开整棵树");

    let names = std::collections::HashMap::from([
        (100, "explorer.exe".to_string()),
        (200, "ZoneDeck.exe".to_string()),
        (300, "config.exe".to_string()),
        (400, "helper.exe".to_string()),
    ]);
    let got = filter_freeze_whitelist(expanded, &names, &std::collections::HashMap::new(), &[]);
    assert_eq!(got, vec![100, 300, 400], "只有核心留下");
}

#[test]
fn freeze_whitelist_can_match_by_full_path() {
    let names =
        std::collections::HashMap::from([(100, "a.exe".to_string()), (200, "a.exe".to_string())]);
    let paths = std::collections::HashMap::from([
        (100, "C:\\Games\\a.exe".to_string()),
        (200, "D:\\别处\\a.exe".to_string()),
    ]);
    let mut rule = allow("a.exe", IgnoreMode::Freeze);
    rule.by_name = false;
    rule.path = "C:\\Games\\a.exe".to_string();

    let got = filter_freeze_whitelist(vec![100, 200], &names, &paths, &[rule]);
    assert_eq!(got, vec![200], "按路径匹配只放过指定位置的那一个");
}

#[test]
fn target_process_name_falls_back_to_empty() {
    let t = Target::from_window(&win("微信", 10, "WeChat.exe", "C:\\a\\WeChat.exe"));
    assert_eq!(t.process_name(), "WeChat.exe");
    assert_eq!(Target::bare(1, 2).process_name(), "");
    assert_eq!(
        Target::bare(1, 2).describe(),
        "未知进程(hwnd=1, pid=2)",
        "无路径时日志摘要仍要可读"
    );
}

#[test]
fn target_keeps_the_image_name_when_the_path_is_unavailable() {
    // 反作弊进程拒绝 OpenProcess，只有映像名可查。
    let t = Target::from_window(&win("魔兽世界", 10, "Wow.exe", ""));
    assert_eq!(t.process_path, "");
    assert_eq!(t.process_name(), "Wow.exe");
    assert_eq!(t.describe(), "Wow.exe(hwnd=10, pid=10)");
}

#[test]
fn hide_whitelist_can_skip_a_process_known_only_by_name() {
    let mut config = Config {
        process_rules: vec![ProcessRule::from_window(&win(
            "魔兽世界",
            10,
            "Wow.exe",
            "",
        ))],
        whitelist: Some(vec![allow("Wow.exe", IgnoreMode::Hide)]),
        ..Default::default()
    };
    let windows = vec![win("魔兽世界", 10, "Wow.exe", "")];
    let (targets, _) = resolve_targets(&mut config, &windows, 0);
    assert_eq!(targets.len(), 1);
    assert_eq!(
        targets[0].restore,
        Restore::Skip,
        "查不到路径时白名单仍应按映像名放过它"
    );
}

/// 窗口组：恢复某一组前，把也属于另一个隐藏着的窗口组的窗口摘出来交给它。
#[test]
fn split_off_moves_only_the_named_windows_and_their_lone_processes() {
    let mut config = Config {
        window_rules: vec![
            wrule("微信", 10, "WeChat.exe", "C:\\WeChat.exe"),
            wrule("文件传输助手", 11, "WeChat.exe", "C:\\WeChat.exe"),
            wrule("音乐", 20, "music.exe", "C:\\music.exe"),
        ],
        ..Default::default()
    };
    config.setting.mute_after_hide = true;
    let wm = MockWm::new(
        vec![
            win_pid("微信", 10, "WeChat.exe", 500, "C:\\WeChat.exe"),
            win_pid("文件传输助手", 11, "WeChat.exe", 500, "C:\\WeChat.exe"),
            win_pid("音乐", 20, "music.exe", 600, "C:\\music.exe"),
        ],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    do_hide(&mut controller, &mut config);
    let mut state = controller.detach();

    let mut moved = state.split_off(&[10, 20]);

    assert_eq!(moved.hidden_hwnds(), [10, 20]);
    assert_eq!(state.hidden_hwnds(), [11]);
    assert!(
        moved.snapshot().muted.iter().all(|r| r.pid == 600),
        "微信还有窗口留在原记录里，它的静音跟着原记录走"
    );
    assert!(state.snapshot().muted.iter().any(|r| r.pid == 500));

    // 并回去后一次恢复全部。
    state.absorb(std::mem::take(&mut moved));
    let outcome = controller.attach(state);
    assert_eq!(outcome.shown, 3);
    assert!(
        controller.wm.is_visible(10)
            && controller.wm.is_visible(11)
            && controller.wm.is_visible(20)
    );
}

/// 只剩 Skip 记录的寄存记录不算藏着东西，口径与控制器的 `is_hidden` 一致。
#[test]
fn a_stash_of_skip_records_only_is_not_hiding_anything() {
    let mut config = Config {
        window_rules: vec![
            wrule("资源管理器", 10, "explorer.exe", "C:\\explorer.exe"),
            wrule("微信", 20, "WeChat.exe", "C:\\WeChat.exe"),
        ],
        whitelist: Some(vec![allow("explorer.exe", IgnoreMode::Hide)]),
        ..Default::default()
    };
    let wm = MockWm::new(
        vec![
            win_pid("资源管理器", 10, "explorer.exe", 400, "C:\\explorer.exe"),
            win_pid("微信", 20, "WeChat.exe", 500, "C:\\WeChat.exe"),
        ],
        0,
    );
    let mut controller = HideController::new(wm, MockEffects::default());
    do_hide(&mut controller, &mut config);
    let mut state = controller.detach();
    assert!(state.is_hiding());

    let skipped = state.split_off(&[10]);
    assert!(!skipped.is_empty(), "Skip 记录还在，记录本身不空");
    assert!(!skipped.is_hiding(), "但它什么都没藏");
    assert!(state.is_hiding());
    assert!(!DormantState::default().is_hiding());
}

/// 隐藏 `hidden` 里的窗口，返回补发按键抬起的记录；桌面上共有 1、2 两个窗口。
fn released_when_hiding(hidden: &[i64], foreground: i64) -> Vec<(i64, usize)> {
    let windows = vec![
        win("A", 1, "a.exe", "C:\\a.exe"),
        win("B", 2, "b.exe", "C:\\b.exe"),
    ];
    let targets: Vec<Target> = windows
        .iter()
        .filter(|w| hidden.contains(&w.hwnd))
        .map(Target::from_window)
        .collect();
    let mut controller =
        HideController::new(MockWm::new(windows, foreground), MockEffects::default());
    let plan = controller.plan_hide(&Setting::default(), &targets, &[], &[], &[], &[]);
    controller.commit_hide(plan);
    controller.wm.released.take()
}

#[test]
fn held_keys_are_released_once_before_anything_is_hidden() {
    assert_eq!(released_when_hiding(&[1, 2], 2), [(2, 2)]);
}

#[test]
fn held_keys_are_left_alone_when_the_foreground_stays() {
    assert!(released_when_hiding(&[1], 2).is_empty());
}
