//! 端到端：切换工作区只收起规则命中的窗口，没被绑定的窗口留在桌面上；
//! 同时绑在新旧两个工作区上的窗口切换后保持显示。
//!
//! 两条切换路径都走一遍：`SwitchDeck`（直达热键、托盘菜单同路）与配置界面改启用工作区后的
//! `ReloadConfig`。「捎带前台窗口」与配置窗口两支由 `zonedeck_domain::hide` 的用例覆盖。

mod support;

use std::path::Path;

use windows::Win32::UI::WindowsAndMessaging::WM_HOTKEY;
use zonedeck_common::ipc::Command;
use zonedeck_common::{Config, Deck, WindowRule};
use zonedeck_domain::recovery;

use support::{Agent, TestWindow, quiet_config, wait_until};

const BOUND_TITLE: &str = "ZoneDeckDeckSwitchBoundWindow";
const FREE_TITLE: &str = "ZoneDeckDeckSwitchFreeWindow";
const SHARED_TITLE: &str = "ZoneDeckDeckSwitchSharedWindow";
const ONLY_A_TITLE: &str = "ZoneDeckDeckSwitchOnlyAWindow";
const CAPTURED_TITLE: &str = "ZoneDeckDeckSwitchCapturedWindow";
/// 「从已打开窗口新建工作区」热键的 ID，与核心 `HK_CAPTURE_DECK` 一致。
const HK_CAPTURE_DECK: usize = 8;

/// 两个工作区：a 绑定测试窗口，b 没有规则。
fn deck_config() -> Config {
    let mut config = quiet_config();
    config.decks = vec![
        Deck {
            id: "a".to_string(),
            window_rules: vec![WindowRule::from_regex(format!("^{BOUND_TITLE}$"))],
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

/// 像配置界面那样改启用工作区：整份经 `Config::from_value` 归一后写盘。
fn set_active_deck(path: &Path, id: &str) {
    let mut value = serde_json::to_value(Config::load(path).unwrap()).unwrap();
    value["active_deck"] = id.into();
    Config::from_value(value).unwrap().save(path).unwrap();
}

#[test]
fn switching_decks_hides_only_the_bound_windows() {
    let bound = TestWindow::open(BOUND_TITLE);
    let free = TestWindow::open(FREE_TITLE);

    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    deck_config().save(&config_path).unwrap();

    let agent = Agent::start(&config_path, r"\\.\pipe\zonedeck_test_deck_switch");
    let rev = agent.status().config_rev;
    assert_eq!(agent.status().active_deck, "a");

    // 直达切换：核心自己换配置并写盘。
    agent.send(Command::SwitchDeck {
        id: "b".to_string(),
    });
    wait_until("切到 b 后，a 绑定的窗口应被收起", || {
        !bound.is_visible()
    });
    assert!(free.is_visible(), "没被绑定的窗口不该被收起");
    let status = agent.status();
    assert_eq!(
        (status.active_deck.as_str(), status.config_rev),
        ("b", rev + 1),
        "切换后核心写盘一次"
    );

    agent.send(Command::SwitchDeck {
        id: "a".to_string(),
    });
    wait_until("切回 a 后，绑定的窗口应恢复", || {
        bound.is_visible()
    });
    assert_eq!(agent.status().config_rev, rev + 2);

    // 配置界面改启用工作区：核心重载时按旧规则收起上一个工作区，不算自己写盘。
    set_active_deck(&config_path, "b");
    agent.send(Command::ReloadConfig);
    wait_until("重载切到 b 后，a 绑定的窗口应被收起", || {
        !bound.is_visible()
    });
    assert!(free.is_visible(), "没被绑定的窗口不该被收起");
    let status = agent.status();
    assert_eq!(
        (status.active_deck.as_str(), status.config_rev),
        ("b", rev + 2),
        "重载不算核心自己写盘"
    );

    set_active_deck(&config_path, "a");
    agent.send(Command::ReloadConfig);
    wait_until("重载切回 a 后，绑定的窗口应恢复", || {
        bound.is_visible()
    });

    agent.quit();
    bound.close();
    free.close();
}

/// 两个工作区都绑着 `SHARED_TITLE`，a 另外绑着 `ONLY_A_TITLE`。
fn overlap_config() -> Config {
    let mut config = quiet_config();
    config.decks = vec![
        Deck {
            id: "a".to_string(),
            window_rules: vec![
                WindowRule::from_regex(format!("^{SHARED_TITLE}$")),
                WindowRule::from_regex(format!("^{ONLY_A_TITLE}$")),
            ],
            adopt_new_windows: false,
            ..Deck::default()
        },
        Deck {
            id: "b".to_string(),
            window_rules: vec![WindowRule::from_regex(format!("^{SHARED_TITLE}$"))],
            order: 1,
            adopt_new_windows: false,
            ..Deck::default()
        },
    ];
    config.active_deck = "a".to_string();
    config
}

/// 新旧工作区都绑着的窗口切换后保持显示；当前工作区先被隐藏热键藏起来时，
/// 它交给目标工作区放出来，而不是跟着旧工作区留在抽屉里。
#[test]
fn a_window_bound_to_both_decks_stays_on_screen() {
    let shared = TestWindow::open(SHARED_TITLE);
    let only_a = TestWindow::open(ONLY_A_TITLE);

    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    overlap_config().save(&config_path).unwrap();
    let agent = Agent::start(&config_path, r"\\.\pipe\zonedeck_test_deck_overlap");

    // 窗口还露着时切换。
    agent.send(Command::SwitchDeck {
        id: "b".to_string(),
    });
    wait_until("切到 b 后，只属于 a 的窗口应被收起", || {
        !only_a.is_visible()
    });
    assert!(shared.is_visible(), "两个工作区都绑着的窗口不该被收起");

    agent.send(Command::SwitchDeck {
        id: "a".to_string(),
    });
    wait_until("切回 a 后，只属于 a 的窗口应恢复", || {
        only_a.is_visible()
    });
    assert!(shared.is_visible());

    // 当前工作区先被藏起来，再切换：共有的窗口交给 b 放出来。
    agent.send(Command::Hide);
    wait_until("隐藏后 a 的窗口都应收起", || {
        !shared.is_visible() && !only_a.is_visible()
    });
    agent.send(Command::SwitchDeck {
        id: "b".to_string(),
    });
    assert!(shared.is_visible(), "b 也绑着它，切过去就该放出来");
    assert!(!only_a.is_visible(), "只属于 a 的窗口继续寄存");
    assert!(!agent.hidden(), "b 没藏任何东西");

    agent.send(Command::SwitchDeck {
        id: "a".to_string(),
    });
    wait_until("切回 a 后，寄存的窗口应恢复", || {
        only_a.is_visible()
    });
    assert!(shared.is_visible());

    // 配置界面改启用工作区走重载，同样按目标工作区的规则留下共有的窗口。
    set_active_deck(&config_path, "b");
    agent.send(Command::ReloadConfig);
    wait_until(
        "重载切到 b 后，只属于 a 的窗口应被收起",
        || !only_a.is_visible(),
    );
    assert!(shared.is_visible(), "重载切换同样不收共有的窗口");

    agent.quit();
    shared.close();
    only_a.close();
}

/// 隐藏热键只藏过一个窗口（「隐藏前台窗口」就是这样）就切走：同工作区还露着的一并收起，
/// 没绑定的仍留在桌面上，切回来全都恢复。
#[test]
fn leaving_a_partly_hidden_deck_collects_the_rest() {
    let titles = [
        "ZoneDeckPartlyOne",
        "ZoneDeckPartlyTwo",
        "ZoneDeckPartlyFree",
    ];
    let [one, two, free] = titles.map(TestWindow::open);
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    let mut config = deck_config();
    config.decks[0].window_rules = titles[..2]
        .iter()
        .map(|t| WindowRule::from_regex(format!("^{t}$")))
        .collect();
    config.save(&config_path).unwrap();
    let agent = Agent::start(&config_path, r"\\.\pipe\zonedeck_test_deck_partly");

    agent.send(Command::AdoptWindows {
        hwnds: vec![one.id()],
    });
    wait_until("先藏起一个", || !one.is_visible());
    assert!(two.is_visible());
    agent.send(Command::SwitchDeck {
        id: "b".to_string(),
    });
    wait_until("切走时其余的也收起", || !two.is_visible());
    assert!(free.is_visible());
    agent.send(Command::SwitchDeck {
        id: "a".to_string(),
    });
    wait_until("切回来都恢复", || {
        one.is_visible() && two.is_visible()
    });
    agent.quit();
    [one, two, free].into_iter().for_each(TestWindow::close);
}

/// 隐藏热键藏过整个工作区之后再切走：记录原样进抽屉，不重复、也不多出什么。
#[test]
fn leaving_a_fully_hidden_deck_records_nothing_new() {
    let (shown, unseen) = ("ZoneDeckFullyShown", "ZoneDeckFullyUnseen");
    let window = TestWindow::open(shown);
    let invisible = TestWindow::open_hidden(unseen);
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    let mut config = deck_config();
    config.decks[0].window_rules = vec![
        WindowRule::from_regex(format!("^{shown}$")),
        WindowRule {
            hwnd: invisible.id(),
            pid: std::process::id(),
            title: unseen.to_string(),
            ..WindowRule::from_regex(String::new())
        },
    ];
    config.decks[0].window_rules[1].regex = None;
    config.save(&config_path).unwrap();
    let agent = Agent::start(&config_path, r"\\.\pipe\zonedeck_test_deck_fully");
    let records = || {
        let snapshot = recovery::load(&dir.path().join(recovery::RECOVERY_FILE_NAME));
        snapshot
            .map(|mut s| {
                s.current.merge(s.decks.remove("a").unwrap_or_default());
                s.current.hidden
            })
            .unwrap_or_default()
    };

    agent.send(Command::Hide);
    wait_until("隐藏", || !window.is_visible());
    let before = records();
    assert_eq!(before.len(), 2, "本来就不可见的只记一条: {before:?}");
    agent.send(Command::SwitchDeck {
        id: "b".to_string(),
    });
    assert_eq!(records(), before);
    agent.send(Command::SwitchDeck {
        id: "a".to_string(),
    });
    wait_until("切回来恢复", || window.is_visible());
    assert!(!invisible.is_visible(), "本来就不可见的不弹出来");
    agent.quit();
    window.close();
    invisible.close();
}

/// 「从已打开窗口新建工作区」把当前工作区露着的窗口一并收进新工作区，
/// 切过去时它们不能被当成旧工作区的窗口藏掉。
#[test]
fn capturing_open_windows_as_a_deck_keeps_them_on_screen() {
    let captured = TestWindow::open(CAPTURED_TITLE);

    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.json");
    let mut config = deck_config();
    config.decks[0].window_rules = vec![WindowRule::from_regex(format!("^{CAPTURED_TITLE}$"))];
    config.save(&config_path).unwrap();
    let agent = Agent::start(&config_path, r"\\.\pipe\zonedeck_test_deck_capture");

    agent.post(WM_HOTKEY, HK_CAPTURE_DECK, 0);
    wait_until("应切到新建的工作区", || {
        agent.status().active_deck != "a"
    });
    let created = agent.status().active_deck;
    assert!(captured.is_visible(), "新工作区也绑着它，不该被藏掉");
    let saved = Config::load(&config_path).unwrap();
    assert!(
        saved
            .decks
            .iter()
            .find(|d| d.id == created)
            .is_some_and(|d| d.window_rules.iter().any(|r| r.title == CAPTURED_TITLE)),
        "新工作区应收录了这个窗口"
    );

    // a 只绑着这一个窗口，它让给了新工作区，a 的抽屉里不该留任何东西。
    // 不切回 a：新工作区收录了桌面上所有窗口，切走会把它们全藏起来。
    assert!(!agent.hidden());
    assert!(
        !dir.path().join(recovery::RECOVERY_FILE_NAME).exists(),
        "没有任何寄存记录"
    );

    agent.quit();
    captured.close();
}
