//! 端到端：设了访问密码的工作区与窗口组，凡是会放出它窗口的动作都先问密码；
//! 问的时候窗口一直藏着，取消、隐藏、换了别的操作都作废，重载配置也绕不过去。
//!
//! 输入框由核心弹出、测试代填，不抢焦点；按键序列直接投递监听会报的消息，
//! 测试用核心不装监听的键盘钩子，不碰跑测试的人的键盘。

mod support;

use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use zonedeck_common::config::guard::{GUARD_METHOD_KEYS, GUARD_METHOD_TEXT, Guard};
use zonedeck_common::ipc::{Command, Response};
use zonedeck_common::{Config, Deck, WindowRule};
use zonedeck_domain::usage::{USAGE_FILE_NAME, UsageLog};
use zonedeck_platform::input::listen::{self, WM_GUARD_KEY};
use zonedeck_platform::input::mouse::{MouseTrigger, WM_MOUSE_TRIGGER};
use zonedeck_platform::secret;

use windows::Win32::UI::WindowsAndMessaging::WM_CANCELMODE;
use zonedeck_platform::ui::float_window::{FLOAT_MENU, WM_APP_FLOAT};

use support::{Agent, TestWindow, quiet_config, wait_until};

const PASSWORD: &str = "开门 Pa55";
const OTHER: &str = "另一个密码";

/// 监听状态是进程级的，用到按键序列的用例须逐个跑。
static LISTENING: Mutex<()> = Mutex::new(());

fn lock_listening() -> MutexGuard<'static, ()> {
    LISTENING.lock().unwrap_or_else(|e| e.into_inner())
}

fn rule(title: &str) -> WindowRule {
    WindowRule::from_regex(format!("^{title}$"))
}

fn text(password: &str) -> Option<Guard> {
    Some(secret::create(GUARD_METHOD_TEXT, &[password.to_string()]).unwrap())
}

fn group(id: &str, title: &str, guard: Option<Guard>) -> Deck {
    Deck {
        id: id.to_string(),
        window_rules: vec![rule(title)],
        adopt_new_windows: false,
        guard,
        ..Deck::default()
    }
}

/// 工作区 vault 绑着一个窗口并设了密码，open 什么都不绑；从 vault 起步。
fn vault_config(title: &str) -> Config {
    let mut config = quiet_config();
    config.decks = vec![
        group("vault", title, text(PASSWORD)),
        Deck {
            order: 1,
            ..group("open", "ZoneDeckGuardNothing", None)
        },
    ];
    config.active_deck = "vault".to_string();
    config
}

fn start(config: Config, case: &str) -> (tempfile::TempDir, Agent) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    config.save(&path).unwrap();
    let agent = Agent::start(&path, &format!(r"\\.\pipe\zonedeck_test_guard_{case}"));
    (dir, agent)
}

fn switch(id: &str) -> Command {
    Command::SwitchDeck { id: id.to_string() }
}

fn toggle_set(id: &str) -> Command {
    Command::ToggleSet { id: id.to_string() }
}

/// 开一个窗口、起核心，再离开 vault，让窗口收进它的抽屉。
fn parked(case: &str) -> (TestWindow, tempfile::TempDir, Agent) {
    let title = format!("ZoneDeckGuard_{case}");
    let window = TestWindow::open(&title);
    let (dir, agent) = start(vault_config(&title), case);
    agent.send(switch("open"));
    wait_until("离开 vault 不问密码，窗口收进抽屉", || {
        !window.is_visible()
    });
    (window, dir, agent)
}

/// 答对第一处，等核心换上问下一处的输入框。
fn unlock_first(agent: &Agent, password: &str) {
    let first = agent.prompt();
    agent.enter_password(password);
    wait_until("第一处通过后应接着问下一处", || {
        agent.prompt().is_some_and(|p| Some(p) != first)
    });
}

/// 该藏着的窗口过一会儿仍藏着。
fn stays_hidden(window: &TestWindow, why: &str) {
    std::thread::sleep(Duration::from_millis(200));
    assert!(!window.is_visible(), "{why}");
}

/// 该露着的窗口过一会儿仍露着。
fn stays_visible(window: &TestWindow, why: &str) {
    std::thread::sleep(Duration::from_millis(200));
    assert!(window.is_visible(), "{why}");
}

#[test]
fn switching_to_a_guarded_deck_waits_for_the_password() {
    let (window, _dir, agent) = parked("switch");

    agent.ask(switch("vault"));
    stays_hidden(&window, "没验证之前窗口不露面");
    assert_eq!(agent.status().active_deck, "open");

    agent.enter_wrong_password("开门 pa55");
    stays_hidden(&window, "密码不对，窗口不露面");

    agent.enter_password(PASSWORD);
    wait_until("密码正确后切过去", || window.is_visible());
    let status = agent.status();
    assert_eq!(status.active_deck, "vault");
    assert!(!status.auth_pending);
    assert!(agent.prompt().is_none(), "输入框随即关掉");
    agent.quit();
    window.close();
}

#[test]
fn cancelling_or_doing_something_else_drops_the_request() {
    let (window, _dir, agent) = parked("cancel");

    agent.ask(switch("vault"));
    agent.cancel_prompt();
    wait_until("取消之后不再等密码", || {
        !agent.status().auth_pending
    });
    assert!(agent.prompt().is_none());

    agent.ask(switch("vault"));
    agent.send(Command::Hide);
    assert!(!agent.status().auth_pending, "任何隐藏动作都取消");
    assert!(agent.prompt().is_none());

    agent.ask(switch("vault"));
    agent.send(switch("open"));
    assert!(!agent.status().auth_pending, "换了目标，旧请求作废");

    stays_hidden(&window, "从头到尾没输过密码");
    assert_eq!(agent.status().active_deck, "open");
    agent.quit_with_password(PASSWORD);
    window.close();
}

/// 同一个请求再来一次不重开输入框，已经敲进去的还在。
#[test]
fn repeating_the_request_keeps_the_prompt() {
    let (window, _dir, agent) = parked("repeat");
    agent.ask(switch("vault"));
    let prompt = agent.prompt();
    agent.ask(switch("vault"));
    assert_eq!(agent.prompt(), prompt);
    agent.quit_with_password(PASSWORD);
    window.close();
}

/// 没有密码的人也能用循环键越过受保护的工作区。
#[test]
fn cycling_steps_over_a_guarded_deck() {
    let title = "ZoneDeckGuard_cycle";
    let window = TestWindow::open(title);
    let mut config = vault_config(title);
    config.decks.push(Deck {
        order: 2,
        ..group("last", "ZoneDeckGuardNothing", None)
    });
    config.active_deck = "last".to_string();
    let (_dir, agent) = start(config, "cycle");

    agent.ask(Command::CycleDeck);
    assert_eq!(agent.status().active_deck, "last");
    agent.send(Command::CycleDeck);
    let status = agent.status();
    assert_eq!(status.active_deck, "open", "从等着密码的 vault 往后走");
    assert!(!status.auth_pending);
    agent.quit();
    window.close();
}

#[test]
fn showing_a_guarded_set_asks_but_hiding_it_does_not() {
    let title = "ZoneDeckGuard_set";
    let window = TestWindow::open(title);
    let mut config = quiet_config();
    config.sets = vec![group("bank", title, text(PASSWORD))];
    let (_dir, agent) = start(config, "set");

    assert_eq!(agent.toggle_set("bank"), ["bank"]);
    wait_until("隐藏不问密码", || !window.is_visible());

    agent.ask(toggle_set("bank"));
    stays_hidden(&window, "没验证之前不显示");
    assert_eq!(agent.status().hidden_sets, ["bank"]);
    agent.enter_password(PASSWORD);
    wait_until("验证通过后显示", || window.is_visible());
    assert!(agent.status().hidden_sets.is_empty());
    agent.quit();
    window.close();
}

/// 主显示要放出当前工作区与跟随主隐藏的窗口组；两处密码相同就只问一次，不同就挨个问。
#[test]
fn the_main_show_asks_for_every_guarded_group_it_brings_back() {
    for (case, second) in [("main_same", PASSWORD), ("main_both", OTHER)] {
        let (a, b) = (
            format!("ZoneDeckGuardA_{case}"),
            format!("ZoneDeckGuardB_{case}"),
        );
        let (own, followed) = (TestWindow::open(&a), TestWindow::open(&b));
        let mut config = vault_config(&a);
        config.sets = vec![Deck {
            follow_main_hide: true,
            ..group("bank", &b, text(second))
        }];
        let (_dir, agent) = start(config, case);

        agent.send(Command::Toggle);
        wait_until("主隐藏不问密码", || {
            !own.is_visible() && !followed.is_visible()
        });
        agent.ask(Command::Show);
        agent.ask(Command::Toggle);
        if second == PASSWORD {
            agent.enter_password(PASSWORD);
        } else {
            unlock_first(&agent, PASSWORD);
            assert!(
                !own.is_visible() && !followed.is_visible(),
                "{case}: 全部通过之前一个都不放"
            );
            assert!(agent.status().auth_pending, "{case}: 接着问第二处");
            agent.enter_password(second);
        }
        wait_until("全部通过后一起放出", || {
            own.is_visible() && followed.is_visible()
        });
        assert!(!agent.status().auth_pending);
        agent.quit();
        own.close();
        followed.close();
    }
}

#[test]
fn the_recovery_tool_cannot_take_windows_out_of_a_guarded_drawer() {
    let (window, _dir, agent) = parked("release");
    agent.ask(Command::ReleaseWindows {
        hwnds: vec![window.id()],
    });
    stays_hidden(&window, "没验证之前不放");
    agent.enter_password(PASSWORD);
    wait_until("验证通过后放出", || window.is_visible());
    assert_eq!(agent.status().active_deck, "open", "只放窗口，不切工作区");
    agent.quit();
    window.close();
}

#[test]
fn quitting_waits_while_guarded_windows_are_hidden() {
    let (window, _dir, agent) = parked("quit");
    agent.ask(Command::Quit);
    stays_hidden(&window, "没验证之前不退出，窗口也不放回");
    agent.cancel_prompt();
    wait_until("取消之后核心照常运行", || {
        !agent.status().auth_pending
    });
    agent.quit_with_password(PASSWORD);
    assert!(window.is_visible(), "验证通过后退出，窗口还回来");
    window.close();
}

/// 配置界面改启用工作区走重载：先留在原工作区并把文件改回来，通过之后才切。
#[test]
fn a_reload_cannot_switch_to_a_guarded_deck_by_itself() {
    let (window, dir, agent) = parked("reload");
    let path = dir.path().join("config.json");
    let rev = agent.status().config_rev;

    let response = agent.reload(|c| c.active_deck = "vault".to_string());
    assert_eq!(response, Response::AuthRequired, "界面须知道还没切过去");
    let status = agent.status();
    assert_eq!(status.active_deck, "open");
    assert!(status.auth_pending);
    assert_eq!(status.config_rev, rev + 1, "界面须知道手里的副本过期了");
    assert_eq!(Config::load(&path).unwrap().active_deck, "open");
    stays_hidden(&window, "没验证之前窗口不露面");
    agent.reload_with(|c| c.notifications.on_hide = !c.notifications.on_hide);
    assert!(agent.status().auth_pending, "无关的重载照常成功，请求还在");

    agent.enter_password(PASSWORD);
    wait_until("通过之后切过去", || window.is_visible());
    assert_eq!(agent.status().active_deck, "vault");
    assert_eq!(Config::load(&path).unwrap().active_deck, "vault");
    agent.quit();
    window.close();
}

/// 原工作区在新配置里已经删掉，没有可以留下的：目标成为当前工作区，但窗口仍藏着。
#[test]
fn deleting_the_active_deck_lands_on_a_guarded_one_still_hidden() {
    let (window, _dir, agent) = parked("orphan");
    let response = agent.reload(|c| {
        c.decks.retain(|d| d.id == "vault");
        c.active_deck = "vault".to_string();
    });
    assert_eq!(response, Response::AuthRequired);
    let status = agent.status();
    assert_eq!(status.active_deck, "vault");
    assert!(status.hidden && status.auth_pending);
    stays_hidden(&window, "没验证之前窗口不露面");
    agent.cancel_prompt();
    wait_until("可以取消", || !agent.status().auth_pending);

    agent.ask(Command::Show);
    agent.enter_password(PASSWORD);
    wait_until("通过之后显示", || window.is_visible());
    agent.quit();
    window.close();
}

/// 等着密码时换了密码：旧密码作废，按新的问。
#[test]
fn a_password_changed_while_waiting_takes_over() {
    let (window, _dir, agent) = parked("changed");
    agent.ask(switch("vault"));
    agent.reload_with(|c| c.decks[0].guard = text(OTHER));
    assert!(agent.status().auth_pending, "请求还在");
    agent.enter_wrong_password(PASSWORD);
    stays_hidden(&window, "旧密码不再管用");
    agent.enter_password(OTHER);
    wait_until("新密码通过", || window.is_visible());

    // 问的已经是新密码，不必先答一遍旧的。
    agent.send(switch("open"));
    wait_until("离开 vault", || !window.is_visible());
    agent.ask(switch("vault"));
    agent.reload_with(|c| c.decks[0].guard = text(PASSWORD));
    agent.enter_password(PASSWORD);
    wait_until("换回来的密码一次就过", || window.is_visible());
    agent.quit();
    window.close();
}

/// 让核心问密码，再取消。
fn ask_and_cancel(agent: &Agent, command: Command) {
    agent.ask(command);
    agent.cancel_prompt();
    wait_until("取消之后不再等密码", || {
        !agent.status().auth_pending
    });
}

/// 没设密码的窗口组 `thief`，绑着标题为 `title` 的窗口。
fn add_thief(config: &mut Config, title: &str) {
    config.sets.push(group("thief", title, None));
}

/// 旁人新建一个没密码的窗口组，把 vault 抽屉里的窗口接管过去：恢复工具、退出照样要 vault 的
/// 密码，显示或删除这个窗口组也带不出来，哪怕先把窗口设为常驻、或让当前工作区也绑着它。
#[test]
fn an_unguarded_set_cannot_carry_windows_out_of_a_guarded_drawer() {
    let (window, _dir, agent) = parked("thief");
    let title = "ZoneDeckGuard_thief";
    agent.reload_with(|c| add_thief(c, title));
    assert_eq!(agent.toggle_set("thief"), ["thief"]);

    ask_and_cancel(
        &agent,
        Command::ReleaseWindows {
            hwnds: vec![window.id()],
        },
    );
    ask_and_cancel(&agent, Command::Quit);

    agent.reload_with(|c| c.pinned_windows = vec![rule(title)]);
    assert!(agent.toggle_set("thief").is_empty());
    stays_hidden(&window, "显示窗口组：常驻了也回 vault 的抽屉");

    agent.reload_with(|c| c.decks[1].window_rules = vec![rule(title)]);
    assert_eq!(agent.toggle_set("thief"), ["thief"]);
    assert!(agent.toggle_set("thief").is_empty());
    stays_hidden(&window, "显示窗口组：当前工作区也绑着它也一样");

    assert_eq!(agent.toggle_set("thief"), ["thief"]);
    agent.reload_with(|c| c.sets.clear());
    stays_hidden(&window, "删除窗口组：同样回 vault 的抽屉");

    agent.ask(switch("vault"));
    agent.enter_password(PASSWORD);
    wait_until("解锁 vault 才回来", || window.is_visible());
    agent.quit();
    window.close();
}

/// 窗口组藏着的是 vault 离开之前就露着、没进过它抽屉的窗口：离开之后一样守着。
#[test]
fn leaving_a_guarded_deck_locks_what_a_set_is_hiding_for_it() {
    let title = "ZoneDeckGuard_left";
    let window = TestWindow::open(title);
    let mut config = vault_config(title);
    add_thief(&mut config, title);
    let (_dir, agent) = start(config, "left");
    agent.toggle_set("thief");
    wait_until("窗口组藏起它", || !window.is_visible());
    agent.send(switch("open"));

    agent.reload_with(|c| c.decks[1].window_rules = vec![rule(title)]);
    assert!(agent.toggle_set("thief").is_empty());
    stays_hidden(&window, "归 vault 的不因当前工作区新绑了它就露面");

    agent.toggle_set("thief");
    agent.ask(switch("vault"));
    agent.enter_password(PASSWORD);
    wait_until("切回 vault", || agent.status().active_deck == "vault");
    stays_hidden(&window, "窗口组还藏着它");
    assert!(
        agent.toggle_set("thief").is_empty(),
        "vault 已经解锁，不再多问"
    );
    wait_until("随窗口组回来", || window.is_visible());
    agent.quit();
    window.close();
}

/// 窗口归 vault 管、又在常驻列表里：加进常驻列表不用密码，所以窗口组显示时它仍回 vault 的抽屉。
#[test]
fn a_pinned_window_of_a_guarded_deck_is_not_shown_with_a_set() {
    let title = "ZoneDeckGuard_pinnedset";
    let window = TestWindow::open(title);
    let mut config = vault_config(title);
    add_thief(&mut config, title);
    config.active_deck = "open".to_string();
    config.pinned_windows = vec![rule(title)];
    let (_dir, agent) = start(config, "pinnedset");
    agent.toggle_set("thief");
    wait_until("窗口组藏起它", || !window.is_visible());
    assert!(agent.toggle_set("thief").is_empty());
    stays_hidden(&window, "回 vault 的抽屉");
    agent.quit_with_password(PASSWORD);
    window.close();
}

/// 主人在 vault 里单独藏、显露着的窗口不用密码；从主隐藏的记录里接管来的才要。
#[test]
fn a_set_asks_only_for_windows_taken_from_the_hidden_current_deck() {
    let title = "ZoneDeckGuard_current";
    let window = TestWindow::open(title);
    let mut config = vault_config(title);
    add_thief(&mut config, title);
    let (_dir, agent) = start(config, "current");

    for _ in 0..2 {
        assert_eq!(agent.toggle_set("thief"), ["thief"]);
        wait_until("单独藏起", || !window.is_visible());
        assert!(agent.toggle_set("thief").is_empty(), "不问密码");
        wait_until("单独显示", || window.is_visible());
    }

    agent.send(Command::Hide);
    wait_until("主隐藏", || !window.is_visible());
    assert_eq!(agent.toggle_set("thief"), ["thief"]);
    ask_and_cancel(&agent, toggle_set("thief"));
    ask_and_cancel(
        &agent,
        Command::ReleaseWindows {
            hwnds: vec![window.id()],
        },
    );
    ask_and_cancel(&agent, Command::Quit);
    // 当前工作区的记录已经空了，主显示没有可放的；窗口组的来源不能就此作废。
    agent.send(Command::Show);
    agent.ask(toggle_set("thief"));
    agent.enter_password(PASSWORD);
    wait_until("vault 的密码放出它", || window.is_visible());

    agent.send(Command::Hide);
    agent.toggle_set("thief");
    agent.reload_with(|c| c.sets.clear());
    stays_hidden(&window, "删除窗口组：还给 vault 继续藏着");
    assert!(agent.hidden());
    agent.ask(Command::Show);
    agent.enter_password(PASSWORD);
    wait_until("主显示", || window.is_visible());
    agent.quit();
    window.close();
}

/// 另有一个没密码的工作区也绑着那个窗口，vault 自己的规则又被删掉：
/// 删除借道的窗口组之后，切到那个工作区也看不到它。
#[test]
fn deleting_a_set_does_not_hand_a_guarded_window_to_another_deck() {
    let title = "ZoneDeckGuard_detour";
    let window = TestWindow::open(title);
    let mut config = vault_config(title);
    add_thief(&mut config, title);
    config.decks[1].window_rules = vec![rule(title)];
    let (_dir, agent) = start(config, "detour");

    agent.send(Command::Hide);
    wait_until("主隐藏", || !window.is_visible());
    agent.reload_with(|c| {
        for deck in c.decks.iter_mut().filter(|d| d.id == "vault") {
            deck.window_rules.clear();
        }
        c.window_rules.clear();
    });
    assert_eq!(agent.toggle_set("thief"), ["thief"]);
    agent.reload_with(|c| c.sets.clear());
    stays_hidden(&window, "删除窗口组：还给 vault 继续藏着");
    agent.send(switch("open"));
    stays_hidden(&window, "切到也绑着它的工作区");

    agent.ask(switch("vault"));
    agent.enter_password(PASSWORD);
    wait_until("vault 的密码放出它", || window.is_visible());
    agent.quit();
    window.close();
}

/// 窗口先被没密码的窗口组藏起，之后才主隐藏 vault：显示、删除那个窗口组都绕不过密码。
#[test]
fn a_set_that_hid_first_still_asks_once_the_deck_is_hidden() {
    let (a, b) = ("ZoneDeckGuardA_first", "ZoneDeckGuardB_first");
    let (shared, own) = (TestWindow::open(a), TestWindow::open(b));
    let mut config = vault_config(a);
    config.decks[0].window_rules.push(rule(b));
    add_thief(&mut config, a);
    let (_dir, agent) = start(config, "first");

    assert_eq!(agent.toggle_set("thief"), ["thief"]);
    agent.send(Command::Hide);
    wait_until("主隐藏", || !own.is_visible() && !shared.is_visible());
    ask_and_cancel(&agent, toggle_set("thief"));
    stays_hidden(&shared, "显示窗口组要 vault 的密码");

    agent.ask(Command::Show);
    agent.enter_password(PASSWORD);
    wait_until("主显示", || own.is_visible());
    assert!(agent.toggle_set("thief").is_empty(), "vault 已解锁，不再问");
    wait_until("窗口组显示", || shared.is_visible());

    assert_eq!(agent.toggle_set("thief"), ["thief"]);
    agent.send(Command::Hide);
    wait_until("再次主隐藏", || !own.is_visible());
    agent.reload_with(|c| c.sets.clear());
    stays_hidden(&shared, "删除窗口组：还给 vault 继续藏着");
    agent.ask(Command::Show);
    agent.enter_password(PASSWORD);
    wait_until("两个窗口都回来", || {
        own.is_visible() && shared.is_visible()
    });
    agent.quit();
    shared.close();
    own.close();
}

/// 没密码的窗口组跟着主隐藏，把 vault 唯一的窗口接管走了：主显示仍要 vault 的密码。
#[test]
fn a_follower_holding_the_only_window_does_not_unlock_the_main_show() {
    let title = "ZoneDeckGuard_follower";
    let window = TestWindow::open(title);
    let mut config = vault_config(title);
    add_thief(&mut config, title);
    config.sets[0].follow_main_hide = true;
    let (_dir, agent) = start(config, "follower");

    agent.send(Command::Toggle);
    wait_until("主隐藏", || !window.is_visible());
    agent.ask(Command::Toggle);
    stays_hidden(&window, "没验证之前不露面");
    agent.enter_password(PASSWORD);
    wait_until("验证之后主显示", || window.is_visible());
    agent.quit();
    window.close();
}

/// 两个窗口组都绑着的窗口先被没密码的那组藏起：设了密码的那组也隐藏之后，
/// 恢复工具放它、删掉没密码的那组都绕不过密码。
#[test]
fn a_guarded_set_keeps_windows_another_set_hid_first() {
    let (a, b) = ("ZoneDeckGuardA_shared", "ZoneDeckGuardB_shared");
    let (shared, own) = (TestWindow::open(a), TestWindow::open(b));
    let mut config = quiet_config();
    add_thief(&mut config, a);
    config.sets.push(Deck {
        window_rules: vec![rule(a), rule(b)],
        ..group("bank", b, text(PASSWORD))
    });
    let (_dir, agent) = start(config, "shared");
    agent.toggle_set("thief");
    agent.toggle_set("bank");
    wait_until("两组都藏起", || {
        !shared.is_visible() && !own.is_visible()
    });

    ask_and_cancel(
        &agent,
        Command::ReleaseWindows {
            hwnds: vec![shared.id()],
        },
    );
    agent.reload_with(|c| c.sets.retain(|s| s.id == "bank"));
    stays_hidden(&shared, "bank 仍隐藏着，接着藏");
    agent.ask(toggle_set("bank"));
    agent.enter_password(PASSWORD);
    wait_until("bank 的密码放出两个", || {
        shared.is_visible() && own.is_visible()
    });
    agent.quit();
    shared.close();
    own.close();
}

/// 主隐藏着 vault 时切去一个也绑着它窗口的、没密码的工作区：藏着的不交出去，露着的照旧留下。
#[test]
fn leaving_a_hidden_guarded_deck_hands_nothing_over() {
    let title = "ZoneDeckGuard_handover";
    let window = TestWindow::open(title);
    let mut config = vault_config(title);
    config.decks[1].window_rules = vec![rule(title)];
    let (_dir, agent) = start(config, "handover");

    agent.send(switch("open"));
    stays_visible(&window, "露着的两边都绑着，留在桌面上");
    agent.ask(switch("vault"));
    agent.enter_password(PASSWORD);
    wait_until("切回 vault", || agent.status().active_deck == "vault");

    agent.send(Command::Hide);
    wait_until("主隐藏", || !window.is_visible());
    agent.send(switch("open"));
    stays_hidden(&window, "藏着的留在 vault 的抽屉里");
    assert!(!agent.hidden());
    agent.ask(switch("vault"));
    agent.enter_password(PASSWORD);
    wait_until("解锁之后回来", || window.is_visible());
    agent.quit();
    window.close();
}

/// 没法要密码的工作区不会停在验证上：循环键越过它，全走不通时才报错，而且不会卡住。
#[test]
fn cycling_skips_decks_that_cannot_be_unlocked() {
    let mut config = vault_config("ZoneDeckGuardNothing");
    config.decks[0].guard.as_mut().unwrap().method = "hello".to_string();
    config.decks.push(Deck {
        order: 2,
        ..group("last", "ZoneDeckGuardNothing", None)
    });
    config.active_deck = "last".to_string();
    let (_dir, agent) = start(config, "skip");
    agent.send(Command::CycleDeck);
    assert_eq!(agent.status().active_deck, "open", "越过 vault");

    agent.reload_with(|c| c.decks.retain(|d| d.id != "last"));
    for _ in 0..2 {
        let response = agent.client.send(&Command::CycleDeck).unwrap();
        assert!(matches!(response, Response::Error { .. }), "{response:?}");
        let status = agent.status();
        assert_eq!(status.active_deck, "open");
        assert!(!status.auth_pending);
    }
    let response = agent.reload(|c| c.active_deck = "vault".to_string());
    assert!(matches!(response, Response::Error { .. }), "{response:?}");
    assert_eq!(agent.status().active_deck, "open");
    agent.quit();
}

#[test]
fn an_unknown_method_stays_locked() {
    let title = "ZoneDeckGuard_unknown";
    let window = TestWindow::open(title);
    let mut config = quiet_config();
    let mut guard = text(PASSWORD);
    guard.as_mut().unwrap().method = "hello".to_string();
    config.sets = vec![group("bank", title, guard)];
    let (_dir, agent) = start(config, "unknown");

    agent.toggle_set("bank");
    wait_until("隐藏照常", || !window.is_visible());
    let response = agent.client.send(&toggle_set("bank")).unwrap();
    assert!(matches!(response, Response::Error { .. }), "{response:?}");
    assert!(!agent.status().auth_pending);
    stays_hidden(&window, "不认得的方式不能放行");
    // 解不开就退不了；放下 agent 时走兜底退出。
    drop(agent);
    wait_until("兜底退出不问密码", || window.is_visible());
    window.close();
}

/// 一颗键绑了两个受保护的窗口组：合成一次请求，不能后一个把前一个顶掉。
#[test]
fn a_gesture_hitting_two_guarded_sets_unlocks_both() {
    let (a, b) = ("ZoneDeckGuardA_gesture", "ZoneDeckGuardB_gesture");
    let (first, second) = (TestWindow::open(a), TestWindow::open(b));
    let mut config = quiet_config();
    config.setting.allow_move_restore = true;
    config.sets = vec![
        group("bank", a, text(PASSWORD)),
        group("mail", b, text(OTHER)),
    ];
    for set in &mut config.sets {
        set.overrides.corners_enabled = Some(true);
        set.overrides.bottom_right_hide = Some(true);
    }
    let (_dir, agent) = start(config, "gesture");
    let corner = || {
        let (wparam, lparam) = MouseTrigger::Corner { corner: 3 }.encode();
        agent.post(WM_MOUSE_TRIGGER, wparam, lparam);
    };

    corner();
    wait_until("角落藏起两组", || {
        !first.is_visible() && !second.is_visible()
    });
    corner();
    wait_until("再到角落先问密码", || agent.status().auth_pending);
    unlock_first(&agent, PASSWORD);
    assert!(agent.status().auth_pending, "还差第二组");
    assert!(!first.is_visible() && !second.is_visible());
    agent.enter_password(OTHER);
    wait_until("两组一起放出", || {
        first.is_visible() && second.is_visible()
    });
    agent.quit();
    first.close();
    second.close();
}

/// 设了密码的工作区，抽屉里的窗口不因被设为常驻就放出来。
#[test]
fn pinning_a_window_does_not_take_it_out_of_a_guarded_drawer() {
    let (window, _dir, agent) = parked("pinned");
    agent.reload_with(|c| c.pinned_windows = vec![rule("ZoneDeckGuard_pinned")]);
    stays_hidden(&window, "仍在 vault 的抽屉里");
    agent.ask(switch("vault"));
    agent.enter_password(PASSWORD);
    wait_until("解锁之后回来", || window.is_visible());

    // 主隐藏着它离开 vault：同样不因常驻就交给下一个工作区。
    agent.send(Command::Hide);
    wait_until("主隐藏", || !window.is_visible());
    agent.send(switch("open"));
    stays_hidden(&window, "离开受保护的工作区不放出已藏着的常驻窗口");
    agent.quit_with_password(PASSWORD);
    window.close();
}

/// 按键序列不弹任何窗口；按错一个键或按 Esc 即取消，要重新触发才能再输。
#[test]
fn a_key_sequence_unlocks_without_any_window() {
    const A: usize = 0x41;
    const B: usize = 0x42;
    const C: usize = 0x43;
    const ESC: usize = 0x1B;
    let _serial = lock_listening();
    let title = "ZoneDeckGuard_keys";
    let window = TestWindow::open(title);
    let keys: Vec<String> = ["A", "B", "C"].map(String::from).to_vec();
    let mut config = quiet_config();
    config.sets = vec![group(
        "bank",
        title,
        secret::create(GUARD_METHOD_KEYS, &keys),
    )];
    config.verhub.analytics = Some(true);
    let (dir, agent) = start(config, "keys");
    let press = |session: isize, list: &[usize]| {
        for vk in list {
            agent.post(WM_GUARD_KEY, *vk, session);
        }
    };

    agent.toggle_set("bank");
    wait_until("隐藏", || !window.is_visible());
    agent.ask(toggle_set("bank"));
    assert!(agent.prompt().is_none(), "不能给旁人任何提示");
    let stale = listen::session();
    press(stale, &[A, B, ESC]);
    assert!(!agent.status().auth_pending, "Esc 取消");

    agent.ask(toggle_set("bank"));
    let session = listen::session();
    assert_ne!(session, stale);
    press(stale, &[A, B, C]);
    assert!(agent.status().auth_pending, "上一轮留下的按键不算");
    press(session, &[A]);
    assert!(agent.status().auth_pending, "目前都对，接着等");
    press(session, &[C]);
    assert!(!agent.status().auth_pending, "按错一个键就退出");
    press(session, &[A, B, C]);
    stays_hidden(&window, "退出之后的按键不算");

    agent.ask(toggle_set("bank"));
    press(listen::session(), &[A, B, C]);
    wait_until("整串按对了", || window.is_visible());
    assert!(!agent.status().auth_pending);
    agent.quit();

    let log = std::fs::read_to_string(dir.path().join(USAGE_FILE_NAME)).unwrap();
    let log: UsageLog = serde_json::from_str(&log).unwrap();
    let total = |key: &str| log.days.values().filter_map(|d| d.get(key)).sum::<u64>();
    assert_eq!(total("guard_asked"), 3);
    assert_eq!(total("guard_cancelled"), 1, "只有按 Esc 那次算取消");
    assert_eq!(total("guard_wrong"), 1);
    assert_eq!(total("guard_passed_keys"), 1);
    window.close();
}

/// 菜单开着时代理收不到按键：正在监听就取消，免得键盘白白被吞；输入框不受影响。
#[test]
fn opening_a_menu_stops_listening_but_leaves_the_prompt_alone() {
    let _serial = lock_listening();
    let (a, b) = ("ZoneDeckGuardA_menu", "ZoneDeckGuardB_menu");
    let (first, second) = (TestWindow::open(a), TestWindow::open(b));
    let keys: Vec<String> = ["A", "B", "C"].map(String::from).to_vec();
    let mut config = quiet_config();
    config.sets = vec![
        group("bank", a, secret::create(GUARD_METHOD_KEYS, &keys)),
        group("mail", b, text(PASSWORD)),
    ];
    let (_dir, agent) = start(config, "menu");
    agent.toggle_set("bank");
    agent.toggle_set("mail");
    // 菜单一弹出就被随后的取消消息关掉。
    let flash_menu = || {
        agent.post(WM_APP_FLOAT, FLOAT_MENU, 0);
        agent.post(WM_CANCELMODE, 0, 0);
    };

    agent.ask(toggle_set("bank"));
    flash_menu();
    assert!(!agent.status().auth_pending, "监听取消");

    agent.ask(toggle_set("mail"));
    flash_menu();
    assert!(agent.status().auth_pending, "输入框还在等");
    assert!(agent.prompt().is_some());
    drop(agent);
    first.close();
    second.close();
}

/// 监听后长时间没有按键就自动取消；按对了开头则一直等下去。
#[test]
fn listening_gives_up_after_a_while() {
    let _serial = lock_listening();
    let title = "ZoneDeckGuard_timeout";
    let window = TestWindow::open(title);
    let keys: Vec<String> = ["A", "B", "C"].map(String::from).to_vec();
    let mut config = quiet_config();
    config.sets = vec![group(
        "bank",
        title,
        secret::create(GUARD_METHOD_KEYS, &keys),
    )];
    let (_dir, agent) = start(config, "timeout");
    agent.toggle_set("bank");
    wait_until("隐藏", || !window.is_visible());
    agent.ask(toggle_set("bank"));
    std::thread::sleep(Duration::from_secs(3));
    assert!(agent.status().auth_pending, "还没到时间");
    wait_until("5 秒没有按键即取消", || {
        !agent.status().auth_pending
    });
    stays_hidden(&window, "取消不等于放行");

    agent.ask(toggle_set("bank"));
    let session = listen::session();
    agent.post(WM_GUARD_KEY, 0x41, session);
    std::thread::sleep(Duration::from_secs(7));
    assert!(agent.status().auth_pending, "按对了开头就不限时");
    agent.post(WM_GUARD_KEY, 0x42, session);
    agent.post(WM_GUARD_KEY, 0x43, session);
    wait_until("接着按完照样解锁", || window.is_visible());
    drop(agent);
    window.close();
}
