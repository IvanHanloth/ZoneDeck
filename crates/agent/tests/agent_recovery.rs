//! 端到端：核心异常退出后，下一个核心从 recovery.json 接管：窗口回到原来的工作区与窗口组
//! 继续藏着，设了访问密码的仍要密码；过期的文件清除。

mod support;

use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use zonedeck_common::config::guard::GUARD_METHOD_TEXT;
use zonedeck_common::ipc::Command;
use zonedeck_common::{Config, Deck, WindowRule};
use zonedeck_domain::hide::Target;
use zonedeck_domain::recovery::{self, RecoveryFile, Snapshot};
use zonedeck_platform::secret;

use support::{Agent, ChildCore, TestWindow, quiet_config, serve_as_child_core, wait_until};

const KEPT_TITLE: &str = "ZoneDeckRecoveryKeptWindow";
const LEGACY_TITLE: &str = "ZoneDeckRecoveryLegacyWindow";
const CRASH_TITLE: &str = "ZoneDeckDrawerCrashWindow";
const FOLLOWER_TITLE: &str = "ZoneDeckDrawerFollowerWindow";
const STALE_TITLE: &str = "ZoneDeckRecoveryStaleWindow";

const PASSWORD: &str = "开门 Pa55";

/// 用例逐个跑：窗口事件钩子的投递目标是进程级的，同时跑着几个核心时，别的核心积压的
/// 旧「窗口显示」事件会投给刚接手的核心，被当成窗口已经露面而丢掉记录。
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

/// 藏着测试窗口的一份记录。测试窗口属于本进程，pid 须如实填写以通过身份校验。
fn holding(window: &TestWindow) -> Snapshot {
    Snapshot {
        hidden: vec![Target::bare(window.id(), std::process::id())],
        ..Default::default()
    }
}

/// 上一轮异常退出时窗口还藏着：核心接手后应继续藏，不把它弹出来。
#[test]
fn agent_keeps_windows_that_a_crash_left_hidden() {
    let _serial = serial();
    let window = TestWindow::open_hidden(KEPT_TITLE);
    assert!(!window.is_visible(), "测试前提：窗口已隐藏");

    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    quiet_config().save(&config_path).unwrap();

    let recovery_path = dir.path().join(recovery::RECOVERY_FILE_NAME);
    recovery::save(
        &recovery_path,
        &RecoveryFile {
            current: holding(&window),
            ..Default::default()
        },
        zonedeck_platform::clock::boot_time_ms(),
    )
    .unwrap();

    let agent = Agent::start(&config_path, r"\\.\pipe\zonedeck_test_agent_recovery");
    assert!(agent.hidden(), "接管之后核心应处于隐藏状态");
    assert!(
        !window.is_visible(),
        "崩溃前藏着的窗口应继续藏着，核心接手不得把它弹出来"
    );
    assert!(
        recovery_path.exists(),
        "接管后的记录须重新落盘，以防再次异常退出"
    );

    agent.quit();
    assert!(window.is_visible(), "核心正常退出时应把接管的窗口还回来");
    window.close();
}

/// 跨重启的快照里 HWND 与 PID 都已失效，核心不得执行恢复动作，只清除文件。
#[test]
fn agent_discards_snapshot_from_a_previous_boot() {
    let _serial = serial();
    let window = TestWindow::open_hidden(STALE_TITLE);
    assert!(!window.is_visible(), "测试前提：窗口已隐藏");

    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    quiet_config().save(&config_path).unwrap();

    // 手工构造「上一次开机」留下的快照。
    let recovery_path = dir.path().join(recovery::RECOVERY_FILE_NAME);
    let stale = RecoveryFile {
        schema: recovery::SCHEMA_CURRENT,
        boot_time_ms: zonedeck_platform::clock::boot_time_ms() - 86_400_000,
        current: holding(&window),
        ..Default::default()
    };
    std::fs::write(&recovery_path, serde_json::to_string(&stale).unwrap()).unwrap();

    let agent = Agent::start(&config_path, r"\\.\pipe\zonedeck_test_agent_recovery_stale");
    assert!(!agent.hidden(), "过期快照不该被接管");
    assert!(
        !window.is_visible(),
        "跨重启快照中的句柄不可信，不得执行恢复动作"
    );
    assert!(!recovery_path.exists(), "过期快照应被清除，不再反复触发");

    agent.quit();
    window.close();
}

/// 升级前的核心写的恢复文件不分归属：照样接管，全归当前工作区。
#[test]
fn a_file_written_before_owners_were_recorded_is_still_taken_over() {
    let _serial = serial();
    let window = TestWindow::open_hidden(LEGACY_TITLE);
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    quiet_config().save(&config_path).unwrap();
    let mut legacy = serde_json::to_value(holding(&window)).unwrap();
    legacy["schema"] = 1.into();
    legacy["boot_time_ms"] = zonedeck_platform::clock::boot_time_ms().into();
    std::fs::write(
        dir.path().join(recovery::RECOVERY_FILE_NAME),
        legacy.to_string(),
    )
    .unwrap();

    let agent = Agent::start(
        &config_path,
        r"\\.\pipe\zonedeck_test_agent_recovery_legacy",
    );
    assert!(agent.hidden(), "接管之后核心应处于隐藏状态");
    assert!(!window.is_visible(), "接管时不弹出来");
    agent.send(Command::Show);
    wait_until("主显示放出它", || window.is_visible());
    agent.quit();
    window.close();
}

fn rule(title: &str) -> WindowRule {
    WindowRule::from_regex(format!("^{title}$"))
}

/// 绑着标题为 `title` 的窗口的一组，工作区与窗口组通用。
fn group(id: &str, title: &str, password: Option<&str>) -> Deck {
    Deck {
        id: id.to_string(),
        window_rules: vec![rule(title)],
        adopt_new_windows: false,
        guard: password.map(|p| secret::create(GUARD_METHOD_TEXT, &[p.to_string()]).unwrap()),
        ..Deck::default()
    }
}

/// 工作区 vault 绑着标题为 `title` 的窗口并设了密码，open 什么都不绑；从 vault 起步。
fn vault_config(title: &str) -> Config {
    let mut config = quiet_config();
    config.decks = vec![
        group("vault", title, Some(PASSWORD)),
        Deck {
            order: 1,
            ..group("open", "ZoneDeckRecoveryNothing", None)
        },
    ];
    config.active_deck = "vault".to_string();
    config
}

/// vault 绑着 `shared` 与 `own` 两个窗口；没设密码的窗口组 thief 也绑着 `shared`。
fn thief_config(shared: &str, own: &str) -> Config {
    let mut config = vault_config(shared);
    config.decks[0].window_rules.push(rule(own));
    config.sets = vec![group("thief", shared, None)];
    config
}

fn switch(id: &str) -> Command {
    Command::SwitchDeck { id: id.to_string() }
}

fn toggle_set(id: &str) -> Command {
    Command::ToggleSet { id: id.to_string() }
}

/// 让核心问密码，再取消。
fn ask_and_cancel(agent: &Agent, command: Command) {
    agent.ask(command);
    agent.cancel_prompt();
    wait_until("取消之后不再等密码", || {
        !agent.status().auth_pending
    });
}

/// 该藏着的窗口过一会儿仍藏着。
fn stays_hidden(window: &TestWindow, why: &str) {
    std::thread::sleep(Duration::from_millis(200));
    assert!(!window.is_visible(), "{why}");
}

/// [`ChildCore`] 起的子进程从这里进去跑核心；平时什么都不做。
#[test]
fn child_core() {
    serve_as_child_core();
}

/// 让子进程里的核心照 `config` 跑起来、做完 `work` 后被强行结束，再起一个核心接手。
fn crash_and_restart(
    config: Config,
    case: &str,
    work: impl FnOnce(&ChildCore),
) -> (tempfile::TempDir, Agent) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    config.save(&path).unwrap();
    let crashed = ChildCore::spawn(
        &path,
        &format!(r"\\.\pipe\zonedeck_test_recovery_{case}_old"),
    );
    work(&crashed);
    crashed.kill();
    let agent = Agent::start(&path, &format!(r"\\.\pipe\zonedeck_test_recovery_{case}"));
    (dir, agent)
}

#[test]
fn a_guarded_drawer_stays_locked_after_a_crash() {
    let _serial = serial();
    let title = "ZoneDeckRecovery_deck";
    let window = TestWindow::open(title);
    let (_dir, agent) = crash_and_restart(vault_config(title), "deck", |core| {
        core.send(switch("open"));
        wait_until("窗口收进抽屉", || !window.is_visible());
    });

    agent.send(Command::Show);
    stays_hidden(&window, "当前工作区是 open，主显示放不出 vault 的窗口");
    ask_and_cancel(
        &agent,
        Command::ReleaseWindows {
            hwnds: vec![window.id()],
        },
    );
    ask_and_cancel(&agent, Command::Quit);
    stays_hidden(&window, "没验证之前一直藏着");

    agent.ask(switch("vault"));
    agent.enter_password(PASSWORD);
    wait_until("验证之后切过去", || window.is_visible());
    agent.quit();
    window.close();
}

#[test]
fn a_guarded_set_stays_locked_after_a_crash() {
    let _serial = serial();
    let title = "ZoneDeckRecovery_set";
    let window = TestWindow::open(title);
    let mut config = quiet_config();
    config.sets = vec![group("bank", title, Some(PASSWORD))];
    let (_dir, agent) = crash_and_restart(config, "set", |core| {
        core.send(toggle_set("bank"));
        wait_until("窗口组隐藏", || !window.is_visible());
    });

    assert_eq!(agent.status().hidden_sets, ["bank"], "仍算隐藏着");
    agent.send(Command::Show);
    stays_hidden(&window, "主显示放不出窗口组的窗口");
    agent.ask(toggle_set("bank"));
    agent.enter_password(PASSWORD);
    wait_until("验证之后显示", || window.is_visible());
    agent.quit();
    window.close();
}

/// 没密码的窗口组手里的窗口是从 vault 转来的，或 vault 隐藏时本该归它：这层来历也不能丢。
#[test]
fn windows_a_set_holds_for_a_guarded_deck_stay_locked_after_a_crash() {
    let _serial = serial();
    for (case, set_first) in [("taken", false), ("first", true)] {
        let (a, b) = (
            format!("ZoneDeckRecoveryA_{case}"),
            format!("ZoneDeckRecoveryB_{case}"),
        );
        let (shared, own) = (TestWindow::open(&a), TestWindow::open(&b));
        let config = thief_config(&a, &b);
        let (_dir, agent) = crash_and_restart(config, case, |core| {
            let (hide, take) = (Command::Hide, toggle_set("thief"));
            let order = if set_first {
                [take, hide]
            } else {
                [hide, take]
            };
            order.into_iter().for_each(|command| core.send(command));
            wait_until("都藏起来", || !own.is_visible() && !shared.is_visible());
        });

        assert_eq!(agent.status().hidden_sets, ["thief"], "{case}");
        ask_and_cancel(&agent, toggle_set("thief"));
        stays_hidden(&shared, "显示窗口组要 vault 的密码");
        agent.ask(Command::Show);
        agent.enter_password(PASSWORD);
        wait_until("主显示", || own.is_visible());
        stays_hidden(&shared, "窗口组仍隐藏着");
        assert!(agent.toggle_set("thief").is_empty(), "vault 已解锁，不再问");
        wait_until("窗口组显示", || shared.is_visible());
        agent.quit();
        shared.close();
        own.close();
    }
}

/// 核心停着的时候窗口组被删、启用工作区被改：窗口仍归 vault，哪条路都要密码。
#[test]
fn editing_the_config_between_a_crash_and_the_restart_unlocks_nothing() {
    let _serial = serial();
    let (a, b) = ("ZoneDeckRecoveryA_edited", "ZoneDeckRecoveryB_edited");
    let (shared, own) = (TestWindow::open(a), TestWindow::open(b));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    thief_config(a, b).save(&path).unwrap();
    let crashed = ChildCore::spawn(&path, r"\\.\pipe\zonedeck_test_recovery_edited_old");
    crashed.send(Command::Hide);
    crashed.send(toggle_set("thief"));
    wait_until("都藏起来", || !own.is_visible() && !shared.is_visible());
    crashed.kill();

    let mut config = Config::load(&path).unwrap();
    config.sets.clear();
    config.active_deck = "open".to_string();
    config.normalize();
    config.save(&path).unwrap();
    let agent = Agent::start(&path, r"\\.\pipe\zonedeck_test_recovery_edited");
    assert!(!agent.hidden(), "当前工作区 open 没藏着东西");
    agent.send(Command::Show);
    stays_hidden(&own, "vault 自己的窗口");
    stays_hidden(&shared, "被删的窗口组手里的窗口");

    agent.ask(switch("vault"));
    agent.enter_password(PASSWORD);
    wait_until("vault 的密码放出两个窗口", || {
        own.is_visible() && shared.is_visible()
    });
    agent.quit();
    shared.close();
    own.close();
}

/// 两个工作区：a 绑定测试窗口，b 没有规则，a 启用。
fn deck_config(title: &str) -> Config {
    let mut config = quiet_config();
    config.decks = vec![
        Deck {
            id: "a".to_string(),
            window_rules: vec![WindowRule::from_regex(format!("^{title}$"))],
            adopt_new_windows: false,
            ..Deck::default()
        },
        Deck {
            id: "b".to_string(),
            order: 1,
            adopt_new_windows: false,
            ..Deck::default()
        },
    ];
    config.active_deck = "a".to_string();
    config
}

#[test]
fn a_killed_core_leaves_its_parked_windows_to_the_next_one() {
    let _serial = serial();
    let window = TestWindow::open(CRASH_TITLE);
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    deck_config(CRASH_TITLE).save(&config_path).unwrap();
    let recovery_path = dir.path().join(recovery::RECOVERY_FILE_NAME);

    let crashed = ChildCore::spawn(&config_path, r"\\.\pipe\zonedeck_test_drawer_crash");
    crashed.send(Command::SwitchDeck {
        id: "b".to_string(),
    });
    wait_until(
        "切到 b 后，a 绑定的窗口应收进 a 的抽屉",
        || !window.is_visible(),
    );
    let snapshot = recovery::load(&recovery_path).expect("抽屉里藏着窗口时恢复文件应在");
    assert!(
        snapshot.decks["a"]
            .hidden
            .iter()
            .any(|t| t.hwnd == window.id()),
        "恢复文件应把窗口记在 a 名下"
    );

    crashed.kill();
    assert!(!window.is_visible(), "核心被强行结束，窗口应还藏着");
    assert!(recovery_path.exists(), "崩溃后恢复文件应留给下一个核心");

    // 前一个核心已经没了，这一个从同一份配置与恢复文件接手。
    let restarted = Agent::start(&config_path, r"\\.\pipe\zonedeck_test_drawer_restart");
    assert!(
        !restarted.hidden(),
        "窗口回到 a 的抽屉，不算当前工作区 b 的"
    );
    assert!(!window.is_visible(), "接管时不弹出来");
    restarted.send(Command::SwitchDeck {
        id: "a".to_string(),
    });
    wait_until("切回 a，应把窗口找回来", || window.is_visible());

    restarted.quit();
    window.close();
}

/// 主隐藏一并藏起来的窗口组，崩溃之后仍算在主隐藏里，主显示照样放出它。
#[test]
fn a_crash_does_not_detach_a_follower_from_the_main_hide() {
    let _serial = serial();
    let window = TestWindow::open(FOLLOWER_TITLE);
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    let mut config = quiet_config();
    config.sets = vec![Deck {
        id: "s".to_string(),
        window_rules: vec![WindowRule::from_regex(format!("^{FOLLOWER_TITLE}$"))],
        follow_main_hide: true,
        ..Deck::default()
    }];
    config.save(&config_path).unwrap();

    let crashed = ChildCore::spawn(&config_path, r"\\.\pipe\zonedeck_test_follower_crash");
    crashed.send(Command::Toggle);
    wait_until("主隐藏带上窗口组", || !window.is_visible());
    crashed.kill();

    let restarted = Agent::start(&config_path, r"\\.\pipe\zonedeck_test_follower_restart");
    let status = restarted.status();
    assert!(status.hidden, "仍处于主隐藏状态");
    assert_eq!(status.hidden_sets, ["s"]);
    restarted.send(Command::Toggle);
    wait_until("切换键应显示而不是再藏一遍", || {
        window.is_visible()
    });
    restarted.quit();
    window.close();
}
