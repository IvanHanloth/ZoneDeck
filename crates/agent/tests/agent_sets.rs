//! 端到端：程序集各自显示或隐藏，与工作区切换互不干扰，并守住显示规则——
//! 窗口显示 =（属于当前工作区，或不属于任何工作区）且 不在任何隐藏着的程序集里。

mod support;

use windows::Win32::UI::WindowsAndMessaging::WM_HOTKEY;
use zonedeck_common::ipc::Command;
use zonedeck_common::{Config, Deck, WhitelistRule, WindowInfo, WindowRule};

use support::{Agent, TestWindow, quiet_config, wait_until};

/// 隐藏热键的 ID，与核心 `HK_HIDE` 一致。
const HK_HIDE: usize = 1;

/// 测试并行跑在同一个进程里，各用各的窗口标题，免得一个核心藏掉别的测试的窗口。
struct Titles {
    chat: String,
    work: String,
    free: String,
}

fn titles(case: &str) -> Titles {
    Titles {
        chat: format!("ZoneDeckSetsChat_{case}"),
        work: format!("ZoneDeckSetsWork_{case}"),
        free: format!("ZoneDeckSetsFree_{case}"),
    }
}

fn rule(title: &str) -> WindowRule {
    WindowRule::from_regex(format!("^{title}$"))
}

/// 工作区 a 绑着 chat 与 work，工作区 b 什么都不绑；程序集 chat 只绑 chat。
fn sets_config(t: &Titles) -> Config {
    let mut config = quiet_config();
    config.decks = vec![
        Deck {
            id: "a".to_string(),
            window_rules: vec![rule(&t.chat), rule(&t.work)],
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
    config.sets = vec![Deck {
        id: "chat".to_string(),
        name: "聊天".to_string(),
        window_rules: vec![rule(&t.chat)],
        ..Deck::default()
    }];
    config.active_deck = "a".to_string();
    config
}

fn start(pipe: &str, t: &Titles) -> (tempfile::TempDir, Agent) {
    start_with(sets_config(t), pipe)
}

fn start_with(config: Config, pipe: &str) -> (tempfile::TempDir, Agent) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    config.save(&path).unwrap();
    let agent = Agent::start(&path, pipe);
    (dir, agent)
}

#[test]
fn a_set_hides_and_shows_only_its_own_windows() {
    let t = titles("basic");
    let chat = TestWindow::open(&t.chat);
    let work = TestWindow::open(&t.work);
    let free = TestWindow::open(&t.free);
    let (_dir, agent) = start(r"\\.\pipe\zonedeck_test_sets_basic", &t);

    assert_eq!(agent.toggle_set("chat"), ["chat"]);
    wait_until("隐藏程序集后它的窗口应被藏起", || {
        !chat.is_visible()
    });
    assert!(work.is_visible() && free.is_visible(), "别的窗口不受影响");
    assert_eq!(agent.status().hidden_sets, ["chat"]);
    assert!(!agent.hidden(), "程序集不占用隐藏热键的状态");

    assert!(agent.toggle_set("chat").is_empty());
    wait_until("再切一次窗口应回来", || chat.is_visible());
    assert!(agent.status().hidden_sets.is_empty());
    agent.quit();
}

#[test]
fn a_hidden_set_survives_workspace_switches() {
    let t = titles("switch");
    let chat = TestWindow::open(&t.chat);
    let work = TestWindow::open(&t.work);
    let (_dir, agent) = start(r"\\.\pipe\zonedeck_test_sets_switch", &t);

    agent.toggle_set("chat");
    wait_until("聊天被藏起", || !chat.is_visible());

    agent.send(Command::SwitchDeck {
        id: "b".to_string(),
    });
    wait_until("切到 b，a 的 WORK 收起", || !work.is_visible());
    agent.send(Command::SwitchDeck {
        id: "a".to_string(),
    });
    wait_until("切回 a，WORK 回来", || work.is_visible());
    assert!(
        !chat.is_visible(),
        "聊天也属于 a，但程序集还隐藏着，切回 a 也不该露出来"
    );

    agent.toggle_set("chat");
    wait_until("在 a 里显示程序集，聊天回来", || {
        chat.is_visible()
    });
    agent.quit();
}

#[test]
fn showing_a_set_leaves_windows_of_another_workspace_in_its_drawer() {
    let t = titles("drawer");
    let chat = TestWindow::open(&t.chat);
    let (_dir, agent) = start(r"\\.\pipe\zonedeck_test_sets_drawer", &t);

    agent.toggle_set("chat");
    wait_until("聊天被藏起", || !chat.is_visible());
    agent.send(Command::SwitchDeck {
        id: "b".to_string(),
    });

    assert!(agent.toggle_set("chat").is_empty(), "程序集显示着了");
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(
        !chat.is_visible(),
        "聊天只属于 a，当前是 b，显示程序集也不该把它放出来"
    );
    agent.send(Command::SwitchDeck {
        id: "a".to_string(),
    });
    wait_until("切回 a 聊天回来", || chat.is_visible());
    agent.quit();
}

#[test]
fn hiding_a_set_takes_over_windows_already_in_a_drawer() {
    let t = titles("claim");
    let chat = TestWindow::open(&t.chat);
    let (_dir, agent) = start(r"\\.\pipe\zonedeck_test_sets_claim", &t);

    agent.send(Command::SwitchDeck {
        id: "b".to_string(),
    });
    wait_until("切到 b，聊天收进 a 的抽屉", || !chat.is_visible());
    assert_eq!(
        agent.toggle_set("chat"),
        ["chat"],
        "窗口已被工作区藏着，程序集照样算隐藏"
    );
    agent.send(Command::SwitchDeck {
        id: "a".to_string(),
    });
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(!chat.is_visible(), "程序集隐藏着，切回 a 聊天也不出来");

    agent.toggle_set("chat");
    wait_until("显示程序集后聊天回来", || chat.is_visible());
    agent.quit();
}

#[test]
fn quitting_brings_back_every_hidden_set() {
    let t = titles("quit");
    let chat = TestWindow::open(&t.chat);
    let (_dir, agent) = start(r"\\.\pipe\zonedeck_test_sets_quit", &t);

    agent.toggle_set("chat");
    wait_until("聊天被藏起", || !chat.is_visible());
    agent.quit();
    assert!(chat.is_visible(), "退出时程序集藏着的窗口也要还回来");
}

/// 默认工作区什么都不绑；程序集 chat 跟随主隐藏，程序集 work 不跟随。
fn follower_config(t: &Titles) -> Config {
    let mut config = quiet_config();
    config.sets = vec![
        Deck {
            id: "chat".to_string(),
            window_rules: vec![rule(&t.chat)],
            follow_main_hide: true,
            ..Deck::default()
        },
        Deck {
            id: "work".to_string(),
            window_rules: vec![rule(&t.work)],
            order: 1,
            ..Deck::default()
        },
    ];
    config
}

#[test]
fn a_set_that_follows_the_main_hide_goes_and_comes_with_it() {
    let t = titles("follow");
    let chat = TestWindow::open(&t.chat);
    let work = TestWindow::open(&t.work);
    let free = TestWindow::open(&t.free);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    follower_config(&t).save(&path).unwrap();
    let agent = Agent::start(&path, r"\\.\pipe\zonedeck_test_sets_follow");

    // 切换键：藏起来，再按一下回来。
    agent.send(Command::Toggle);
    wait_until("主隐藏应把跟随的程序集一并藏起", || {
        !chat.is_visible()
    });
    assert!(
        work.is_visible() && free.is_visible(),
        "不跟随的程序集与别的窗口不动"
    );
    let status = agent.status();
    assert!(status.hidden, "主隐藏状态算上跟随的程序集");
    assert_eq!(status.hidden_sets, ["chat"]);
    assert!(agent.hidden());
    agent.send(Command::Toggle);
    wait_until("再按一下应放出来", || chat.is_visible());
    assert!(!agent.status().hidden);
    assert!(agent.status().hidden_sets.is_empty());

    // 只隐藏 / 只显示同样带上它。
    agent.send(Command::Hide);
    wait_until("只隐藏也带上它", || !chat.is_visible());
    agent.send(Command::Show);
    wait_until("只显示也放出它", || chat.is_visible());

    // 手动隐藏着的不跟随程序集，主显示不放出。
    assert_eq!(agent.toggle_set("work"), ["work"]);
    wait_until("work 被手动藏起", || !work.is_visible());
    agent.send(Command::Toggle);
    wait_until("主隐藏藏起 chat", || !chat.is_visible());
    agent.send(Command::Toggle);
    wait_until("主显示放出 chat", || chat.is_visible());
    assert!(!work.is_visible(), "手动藏起的程序集不归主显示管");
    assert_eq!(agent.status().hidden_sets, ["work"]);
    assert!(!agent.status().hidden, "手动藏着的程序集不算主隐藏");

    // 主隐藏之后手动显示跟随的程序集：它就不再算进主隐藏，切换键随之回到「隐藏」。
    agent.send(Command::Toggle);
    wait_until("主隐藏藏起 chat", || !chat.is_visible());
    assert_eq!(
        agent.toggle_set("chat"),
        ["work"],
        "手动显示 chat，work 仍藏着"
    );
    wait_until("手动显示 chat", || chat.is_visible());
    assert!(!agent.status().hidden, "手动放出之后不再处于主隐藏");
    agent.send(Command::Toggle);
    wait_until("切换键再次隐藏", || !chat.is_visible());
    agent.send(Command::Toggle);
    wait_until("再按一下放出", || chat.is_visible());

    agent.quit();
    chat.close();
    work.close();
    free.close();
}

/// v3.2.0 写出的配置文件：没有工作区，绑定在顶层，带隐藏热键。
/// 升级之后按隐藏热键的行为照旧：藏起旧绑定的窗口，再按一下回来。
#[test]
fn an_upgraded_v320_config_keeps_the_hide_hotkey_working() {
    let t = titles("v320");
    let legacy = TestWindow::open(&t.chat);
    let free = TestWindow::open(&t.free);

    let mut value = serde_json::to_value(quiet_config()).unwrap();
    let obj = value.as_object_mut().unwrap();
    for key in [
        "decks",
        "sets",
        "pinned_windows",
        "active_deck",
        "global_scope",
    ] {
        obj.remove(key);
    }
    obj.insert("version".into(), "v3.0.0.0".into());
    obj.insert("app_version".into(), "3.2.0".into());
    obj.insert(
        "window_rules".into(),
        serde_json::to_value(vec![rule(&t.chat)]).unwrap(),
    );
    value["hotkey"]["hide_hotkey"] = "Ctrl+Alt+Shift+F21".into();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    std::fs::write(&path, value.to_string()).unwrap();
    let agent = Agent::start(&path, r"\\.\pipe\zonedeck_test_sets_v320");
    assert_eq!(agent.status().active_deck, "default");

    agent.send(Command::Toggle);
    wait_until("隐藏热键应藏起旧绑定的窗口", || {
        !legacy.is_visible()
    });
    assert!(free.is_visible(), "没绑定的窗口不动");
    assert!(agent.hidden());
    agent.send(Command::Toggle);
    wait_until("再按一下应回来", || legacy.is_visible());
    assert!(!agent.hidden());

    // 真正的热键消息走同一条路。
    agent.post(WM_HOTKEY, HK_HIDE, 0);
    wait_until("热键隐藏", || !legacy.is_visible());
    agent.post(WM_HOTKEY, HK_HIDE, 0);
    wait_until("热键恢复", || legacy.is_visible());

    agent.send(Command::Hide);
    wait_until("只隐藏", || !legacy.is_visible());
    agent.send(Command::Show);
    wait_until("只显示", || legacy.is_visible());

    // 默认工作区留空且不收新窗口：升级后新开的窗口不会被切换牵连，主隐藏也不碰它。
    let late = TestWindow::open(&t.work);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(agent.temporary_windows().is_empty());
    agent.send(Command::Toggle);
    wait_until("隐藏热键照旧", || !legacy.is_visible());
    assert!(late.is_visible());
    agent.send(Command::Toggle);
    wait_until("恢复照旧", || legacy.is_visible());

    agent.quit();
    legacy.close();
    free.close();
    late.close();
}

#[test]
fn showing_a_set_keeps_its_pinned_windows_out_of_other_workspaces_drawers() {
    let t = titles("pinned");
    let chat = TestWindow::open(&t.chat);
    let mut config = sets_config(&t);
    // chat 绑在 a 上，又常驻：常驻优先，在 b 里显示程序集也该回到桌面上。
    config.pinned_windows = vec![rule(&t.chat)];
    let (_dir, agent) = start_with(config, r"\\.\pipe\zonedeck_test_sets_pinned");

    agent.toggle_set("chat");
    wait_until("聊天被藏起", || !chat.is_visible());
    agent.send(Command::SwitchDeck {
        id: "b".to_string(),
    });
    assert!(agent.toggle_set("chat").is_empty());
    wait_until(
        "常驻窗口不进 a 的抽屉，显示程序集就回来",
        || chat.is_visible(),
    );
    agent.send(Command::SwitchDeck {
        id: "a".to_string(),
    });
    agent.send(Command::SwitchDeck {
        id: "b".to_string(),
    });
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(chat.is_visible(), "之后来回切换也不藏它");
    agent.quit();
    chat.close();
}

#[test]
fn a_set_whose_windows_are_all_ignored_does_not_count_as_hidden() {
    let t = titles("skip");
    let chat = TestWindow::open(&t.chat);
    let exe = std::env::current_exe().unwrap();
    let name = exe.file_name().unwrap().to_string_lossy().into_owned();
    let mut ignore =
        WhitelistRule::from_window(&WindowInfo::new("", 0, name, 0, exe.to_string_lossy()));
    ignore.ignore_hide = true;
    let mut config = follower_config(&t);
    config.whitelist = Some(vec![ignore]);
    let (_dir, agent) = start_with(config, r"\\.\pipe\zonedeck_test_sets_skip");

    assert!(
        agent.toggle_set("chat").is_empty(),
        "白名单声明忽略隐藏，程序集什么都没藏，不算隐藏"
    );
    assert!(chat.is_visible());
    agent.send(Command::Toggle);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(chat.is_visible());
    let status = agent.status();
    assert!(
        !status.hidden,
        "主隐藏状态不因只有 Skip 记录的程序集变成隐藏"
    );
    assert!(status.hidden_sets.is_empty());
    agent.quit();
    chat.close();
}
