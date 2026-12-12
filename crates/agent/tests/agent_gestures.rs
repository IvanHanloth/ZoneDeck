//! 端到端：窗口组自己的鼠标按键与四角绑定只切换它自己；恢复看全局的恢复开关；
//! 同一颗键绑了不同连击数时，短的等连击窗口过去才触发。
//!
//! 钩子的那一半（数连击、判角）另有单元测试；这里直接给代理窗口投递钩子会报的消息。

mod support;

use zonedeck_common::{Config, Deck, MouseSetting, WindowRule};
use zonedeck_domain::hotkey::{MOD_ALT, MOD_CONTROL, MOD_SHIFT};
use zonedeck_platform::input::mouse::{MouseTrigger, WM_MOUSE_TRIGGER};

use support::{Agent, TestWindow, quiet_config, wait_until};

const SIDE2: usize = 4;
const MIDDLE: usize = 1;
const BOTTOM_RIGHT: usize = 3;
/// 冷僻组合：测试期间真按到的可能很小。
const RARE_MODIFIERS: &str = "Ctrl+Alt+Shift";

fn rule(title: &str) -> WindowRule {
    WindowRule::from_regex(format!("^{title}$"))
}

/// 只绑一个窗口、手势全关的窗口组；`edit` 再给它配上手势。
fn group(id: &str, title: &str, edit: impl FnOnce(&mut Deck)) -> Deck {
    let mut set = Deck {
        id: id.to_string(),
        window_rules: vec![rule(title)],
        ..Deck::default()
    };
    edit(&mut set);
    set
}

fn start_with(config: Config, pipe: &str) -> (tempfile::TempDir, Agent) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    config.save(&path).unwrap();
    let agent = Agent::start(&path, pipe);
    (dir, agent)
}

fn post(agent: &Agent, trigger: MouseTrigger) {
    let (wparam, lparam) = trigger.encode();
    agent.post(WM_MOUSE_TRIGGER, wparam, lparam);
}

fn click(button: usize, count: u8, modifiers: u32) -> MouseTrigger {
    MouseTrigger::Button {
        button,
        count,
        modifiers,
    }
}

#[test]
fn a_group_gesture_toggles_only_that_group() {
    let title = "ZoneDeckGestureGroup_toggle";
    let window = TestWindow::open(title);
    let mut config = quiet_config();
    config.setting.allow_move_restore = false;
    config.setting.allow_click_restore = true;
    config.sets = vec![group("g", title, |set| {
        let mut mouse = MouseSetting::all_off();
        mouse.side2.enabled = true;
        mouse.side2.modifiers = RARE_MODIFIERS.to_string();
        set.overrides.mouse_enabled = Some(true);
        set.overrides.mouse = Some(mouse);
        set.overrides.corners_enabled = Some(true);
        set.overrides.bottom_right_hide = Some(true);
    })];
    let (_dir, agent) = start_with(config, r"\\.\pipe\zonedeck_test_gesture_group");

    post(
        &agent,
        MouseTrigger::Corner {
            corner: BOTTOM_RIGHT,
        },
    );
    wait_until("角落应藏起窗口组", || !window.is_visible());
    let status = agent.status();
    assert_eq!(status.hidden_sets, vec!["g".to_string()]);
    assert!(!status.hidden, "主隐藏不受影响");

    post(
        &agent,
        MouseTrigger::Corner {
            corner: BOTTOM_RIGHT,
        },
    );
    assert_eq!(
        agent.status().hidden_sets,
        vec!["g".to_string()],
        "角落恢复关着：再到角落不放出来"
    );

    post(&agent, click(SIDE2, 1, MOD_CONTROL | MOD_SHIFT));
    assert_eq!(agent.status().hidden_sets.len(), 1, "修饰键不完全吻合不算");
    post(&agent, click(SIDE2, 1, MOD_CONTROL | MOD_ALT | MOD_SHIFT));
    wait_until("按键恢复开着：同样的键放出窗口组", || {
        window.is_visible()
    });
    assert!(agent.status().hidden_sets.is_empty());

    post(&agent, MouseTrigger::Corner { corner: 0 });
    assert!(agent.status().hidden_sets.is_empty(), "没绑的角不触发");

    agent.quit();
    window.close();
}

#[test]
fn a_shorter_streak_waits_for_a_longer_one_bound_elsewhere() {
    let (t2, t3) = ("ZoneDeckGestureGroup_double", "ZoneDeckGestureGroup_triple");
    let double = TestWindow::open(t2);
    let triple = TestWindow::open(t3);
    let middle = |clicks: u8| {
        move |set: &mut Deck| {
            let mut mouse = MouseSetting::all_off();
            mouse.middle.enabled = true;
            mouse.middle.clicks = clicks;
            set.overrides.mouse_enabled = Some(true);
            set.overrides.mouse = Some(mouse);
        }
    };
    let mut config = quiet_config();
    config.setting.multi_click_ms = 150;
    config.sets = vec![group("d", t2, middle(2)), group("t", t3, middle(3))];
    let (_dir, agent) = start_with(config, r"\\.\pipe\zonedeck_test_gesture_streak");

    // 第二下先挂起，第三下赶在窗口内到来：只有三连击的那组触发。
    post(&agent, click(MIDDLE, 1, 0));
    post(&agent, click(MIDDLE, 2, 0));
    post(&agent, click(MIDDLE, 3, 0));
    wait_until("三连击藏起它的窗口组", || !triple.is_visible());
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert_eq!(agent.status().hidden_sets, vec!["t".to_string()]);
    assert!(double.is_visible(), "被第三下作废的双击不再触发");

    // 只连到第二下：等窗口过去后双击那组触发。
    post(&agent, click(MIDDLE, 1, 0));
    post(&agent, click(MIDDLE, 2, 0));
    wait_until("窗口过去后双击触发", || !double.is_visible());
    let mut hidden = agent.status().hidden_sets;
    hidden.sort();
    assert_eq!(hidden, vec!["d".to_string(), "t".to_string()]);

    agent.quit();
    double.close();
    triple.close();
}

/// 双击挂起等三连击时，下一下换了修饰键（钩子从 1 重数）：双击没有被连上，照样触发，
/// 不能当成被下一下作废。
#[test]
fn a_new_streak_fires_the_pending_shorter_one_instead_of_dropping_it() {
    let (t2, t3) = (
        "ZoneDeckGestureGroup_newstreak2",
        "ZoneDeckGestureGroup_newstreak3",
    );
    let double = TestWindow::open(t2);
    let triple = TestWindow::open(t3);
    let middle = |clicks: u8| {
        move |set: &mut Deck| {
            let mut mouse = MouseSetting::all_off();
            mouse.middle.enabled = true;
            mouse.middle.clicks = clicks;
            set.overrides.mouse_enabled = Some(true);
            set.overrides.mouse = Some(mouse);
        }
    };
    let mut config = quiet_config();
    // 修复前挂起的双击被第三下的消息连同定时器一起作废，永远不触发。
    config.setting.multi_click_ms = 1000;
    config.sets = vec![group("d", t2, middle(2)), group("t", t3, middle(3))];
    let (_dir, agent) = start_with(config, r"\\.\pipe\zonedeck_test_gesture_newstreak");

    post(&agent, click(MIDDLE, 1, 0));
    post(&agent, click(MIDDLE, 2, 0));
    post(&agent, click(MIDDLE, 1, MOD_CONTROL));
    wait_until("另起一串时挂起的双击立即触发", || {
        !double.is_visible()
    });
    assert_eq!(agent.status().hidden_sets, vec!["d".to_string()]);
    assert!(triple.is_visible());

    agent.quit();
    double.close();
    triple.close();
}
