//! IPC 命令的执行，以及与配置程序、开机自启相关的进程操作。

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
use zonedeck_common::Config;
use zonedeck_common::ipc::{Command, PipeClient, Response};

use zonedeck_common::{log_error, log_warn};
use zonedeck_platform::i18n::{self, Msg};
use zonedeck_platform::logging;

use super::guard::{Gate, GuardedAction};
use super::{AgentState, SUSPEND_GUARD_TIMER_ID, Trigger, log_load_note};

/// 经 IPC 退出时写进会话结束标记的原因。
pub(super) const QUIT_BY_IPC: &str = "配置程序发来退出命令";

impl AgentState {
    pub(super) fn execute(&mut self, hwnd: HWND, cmd: Command) -> (Response, bool) {
        match cmd {
            Command::ReloadConfig => match Config::load_reporting(&self.config_path) {
                Ok((mut config, note)) => {
                    log_load_note(&self.config_path, note.as_ref(), "重载");
                    let locked = self.hold_guarded_switch(&mut config);
                    self.hotkeys
                        .sync(false, hwnd, &self.config, self.input_hooks.as_ref());
                    // 配置界面切换了工作区时，须在换配置之前按旧规则收起上一个工作区。
                    let switched_to = (config.active_deck != self.config.active_deck)
                        .then(|| config.active_deck.clone());
                    if let Some(id) = &switched_to {
                        // 目标工作区按新配置里的规则算，它也绑着的窗口不收。
                        let to = config
                            .decks
                            .iter()
                            .find(|d| &d.id == id)
                            .cloned()
                            .unwrap_or_default();
                        let from = self.stash_current_deck(&to);
                        logging::info(&format!(
                            "配置程序切换工作区：{from} → {}",
                            config.active_deck
                        ));
                        self.cancel_auth("配置程序切换了工作区");
                    }
                    self.config = config;
                    self.usage
                        .set_enabled(super::usage::consented(&self.config));
                    if let Some(id) = switched_to {
                        if matches!(locked, Some(GuardedAction::ShowMain)) {
                            self.take_drawer_hidden(&id);
                        } else {
                            self.restore_deck(&id);
                        }
                    }
                    if matches!(locked, Some(GuardedAction::SwitchDeck { .. })) {
                        self.persist_config("重载时暂不切换到设了访问密码的工作区");
                    }
                    self.release_orphan_decks();
                    self.release_orphan_sets();
                    // 规则与常驻优先：新认领的临时成员解除归属，常驻窗口不再随切换藏在抽屉里。
                    self.drop_claimed_temporaries();
                    self.release_pinned_from_drawers();
                    self.persist_recovery();
                    i18n::set_from_pref(&self.config.setting.language);
                    logging::set_level(logging::Level::from_config(&self.config.setting.log_level));
                    self.sync_monitoring(hwnd);
                    self.sync_tray();
                    logging::debug("配置已重新加载，热键、鼠标监控与日志等级均已对齐");
                    let gate = match locked {
                        // 目标工作区本来就没藏着东西，没什么要放出来的。
                        Some(GuardedAction::ShowMain) if !self.controller.is_hidden() => Gate::Done,
                        Some(action) => self.request(vec![action], Trigger::Ipc),
                        // 别的请求还在等密码不干这次重载的事，照常算成功。
                        None => {
                            self.recheck_auth();
                            Gate::Done
                        }
                    };
                    (gate.respond(|| Response::Ok), false)
                }
                Err(e) => {
                    log_error!(
                        "重新加载配置失败，本次改动未生效，核心仍在用上一次加载的配置: {} — {e}",
                        self.config_path.display()
                    );
                    (
                        Response::Error {
                            message: i18n::tf(Msg::ErrReloadConfig, &[("err", &e.to_string())]),
                        },
                        false,
                    )
                }
            },
            Command::GetState => (
                Response::State {
                    hidden: self.main_hidden(),
                },
                false,
            ),
            Command::GetElevation => (
                Response::Elevated {
                    elevated: zonedeck_platform::process::elevation::is_elevated(),
                },
                false,
            ),
            Command::GetStatus => (
                Response::Status {
                    hidden: self.main_hidden(),
                    elevated: zonedeck_platform::process::elevation::is_elevated(),
                    monitoring: self.monitoring,
                    auto_hide_enabled: self.config.setting.auto_hide_enabled,
                    active_deck: self.config.active_deck.clone(),
                    config_rev: self.config_rev,
                    hidden_sets: self.hidden_set_ids(),
                    auth_pending: self.auth_pending(),
                },
                false,
            ),
            Command::Hide => {
                self.apply_hide(Trigger::Ipc);
                (Response::Ok, false)
            }
            Command::Show => {
                let gate = self.apply_show(Trigger::Ipc);
                (gate.respond(|| Response::Ok), false)
            }
            Command::Toggle => {
                let gate = self.apply_toggle(Trigger::Ipc);
                (gate.respond(|| Response::Ok), false)
            }
            Command::ToggleSet { id } => {
                let gate = self.toggle_set(&id, Trigger::Ipc);
                let response = gate.respond(|| Response::HiddenSets {
                    ids: self.hidden_set_ids(),
                });
                (response, false)
            }
            Command::GetTemporaryWindows => (
                Response::TemporaryWindows {
                    groups: self.temporary_groups(),
                },
                false,
            ),
            Command::SetAutostart { enabled, admin } => (set_autostart(enabled, admin), false),
            // 停用有状态，期间的 ReloadConfig 不会复活它；由看门狗定时器超时恢复。
            Command::SetHotkeys { enabled } => {
                let changed = self.monitoring != enabled;
                self.monitoring = enabled;
                self.sync_monitoring(hwnd);
                unsafe {
                    let _ = KillTimer(Some(hwnd), SUSPEND_GUARD_TIMER_ID);
                    if !enabled {
                        SetTimer(
                            Some(hwnd),
                            SUSPEND_GUARD_TIMER_ID,
                            zonedeck_common::ipc::SUSPEND_TIMEOUT_MS,
                            None,
                        );
                    }
                }
                if changed {
                    logging::debug(if enabled {
                        "已恢复热键与鼠标监控"
                    } else {
                        "配置中：已临时停用热键与鼠标监控"
                    });
                }
                (Response::Ok, false)
            }
            Command::ReleaseWindows { hwnds } => {
                let gate =
                    self.request(vec![GuardedAction::ReleaseWindows { hwnds }], Trigger::Ipc);
                (gate.respond(|| Response::Ok), false)
            }
            Command::AdoptWindows { hwnds } => {
                self.cancel_auth("窗口恢复工具隐藏窗口");
                let targets: Vec<zonedeck_domain::hide::Target> = hwnds
                    .iter()
                    .map(|&h| zonedeck_domain::hide::Target::bare(h, 0))
                    .collect();
                // 恢复工具的手动隐藏不施加副作用，仅隐藏并纳入记录。
                let mut setting = self.config.setting.clone();
                setting.mute_after_hide = false;
                setting.freeze_after_hide = false;
                setting.send_before_hide = false;
                setting.minimize_before_hide = false;
                let plan = self.hide_with_plan_using(&setting, &targets, &[], &[], &[], &[]);
                if !plan.fresh.is_empty() {
                    logging::debug(&format!("窗口恢复工具隐藏 {} 个窗口", plan.fresh.len()));
                }
                (Response::Ok, false)
            }
            Command::SwitchDeck { id } => {
                let gate = self.switch_deck(&id, Trigger::Ipc);
                (gate.respond(|| Response::Ok), false)
            }
            Command::CycleDeck => {
                let gate = self.cycle_deck(Trigger::Ipc);
                (gate.respond(|| Response::Ok), false)
            }
            Command::OpenSettings => {
                launch_settings(self, None);
                (Response::Ok, false)
            }
            Command::ResetPowerStats => {
                self.power_stats.reset();
                logging::debug("能效统计已清零");
                (Response::Ok, false)
            }
            Command::Quit => {
                let actions = vec![GuardedAction::Quit {
                    reason: QUIT_BY_IPC,
                }];
                // 不用验证时由调用方先发出应答再退出。
                if self.locked_groups(&actions).is_empty() {
                    return (Response::Ok, true);
                }
                let gate = self.request(actions, Trigger::Ipc);
                (gate.respond(|| Response::Ok), false)
            }
            Command::YieldToElevated => {
                let accepted = !zonedeck_platform::process::elevation::is_elevated()
                    && !self.hiding_anything();
                logging::info(if accepted {
                    "管理员实例已就绪，本实例退出，由它接管"
                } else {
                    "管理员实例请求接管，但本实例还藏着窗口或已是管理员，不退出"
                });
                (Response::Yielding { accepted }, accepted)
            }
        }
    }

    /// 任何一处还藏着东西：当前工作区、其他工作区或窗口组。
    fn hiding_anything(&self) -> bool {
        self.controller.is_hidden()
            || self
                .deck_stash
                .values()
                .chain(self.set_stash.values())
                .any(|s| s.is_hiding())
    }

    /// 新配置要切去设了访问密码的工作区：先按住，返回等验证通过再做的动作。
    ///
    /// 通常让原工作区继续生效（`config` 改回它），通过后再切。原工作区已在新配置里删掉时
    /// 没有可以留下的，只能让目标成为当前工作区，但保持隐藏状态，通过后才显示它的窗口。
    fn hold_guarded_switch(&self, config: &mut Config) -> Option<GuardedAction> {
        let wanted = config.active_deck.clone();
        let guarded = config
            .decks
            .iter()
            .any(|d| d.id == wanted && d.guard.is_some());
        if wanted == self.config.active_deck || !guarded {
            return None;
        }
        if !config.decks.iter().any(|d| d.id == self.config.active_deck) {
            return Some(GuardedAction::ShowMain);
        }
        config.active_deck = self.config.active_deck.clone();
        // 顶层规则与设置是启用工作区的生效副本，须跟着换回来。
        config.normalize();
        Some(GuardedAction::SwitchDeck { id: wanted })
    }

    /// 窗口恢复工具点名放出的窗口。
    pub(super) fn release_windows_now(&mut self, hwnds: &[i64]) {
        // 寄存在工作区或窗口组抽屉里的同样整进程释放，不能只 ShowWindow 了事：
        // 进程会一直静音 / 冻着，抽屉也还留着记录。v3.2.0 迁移来的绑定都在窗口组里。
        let (stashed, rest): (Vec<i64>, Vec<i64>) = hwnds
            .iter()
            .partition(|h| !self.controller.tracks_window(**h) && self.tracked_anywhere(**h));
        let released = self.release_from_stashes(&stashed) + self.controller.release_windows(&rest);
        if released > 0 {
            logging::debug(&format!("窗口恢复工具释放 {released} 个窗口"));
            self.persist_recovery();
            self.sync_tray();
        }
    }
}

/// 开机自启注册方式的日志写法。
pub(super) fn autostart_method_name(method: zonedeck_platform::autostart::Method) -> &'static str {
    match method {
        zonedeck_platform::autostart::Method::TaskScheduler => "计划任务",
        zonedeck_platform::autostart::Method::Registry => "注册表启动项",
    }
}

pub(super) fn set_autostart(enabled: bool, admin: bool) -> Response {
    let auto = match zonedeck_platform::autostart::Autostart::standard() {
        Ok(a) => a,
        Err(e) => {
            log_warn!("设置开机自启失败，无法确定核心程序路径，自启状态未改变: {e}");
            return Response::Error {
                message: e.to_string(),
            };
        }
    };
    if enabled {
        match auto.enable(admin) {
            Ok(method) => {
                logging::debug(&format!(
                    "已开启开机自启，方式为{}（管理员权限={admin}）",
                    autostart_method_name(method)
                ));
                Response::Ok
            }
            Err(e) => {
                log_warn!(
                    "开启开机自启失败，开机后核心不会自动运行（管理员权限={admin}，任务名 {}）: {e}",
                    zonedeck_platform::autostart::TASK_NAME
                );
                Response::Error {
                    message: e.to_string(),
                }
            }
        }
    } else if auto.disable() {
        logging::debug("已关闭开机自启");
        Response::Ok
    } else {
        let e = zonedeck_platform::autostart::AutostartError::NeedsAdmin;
        log_warn!("关闭开机自启失败，登录时仍会自动启动: {e}");
        Response::Error {
            message: e.to_string(),
        }
    }
}

/// 两个路径是否指向同一个可执行文件（Windows 路径大小写不敏感）。
fn same_exe(path: &str, exe: &Path) -> bool {
    exe.to_str()
        .is_some_and(|e| !path.is_empty() && path.eq_ignore_ascii_case(e))
}

/// 把配置程序自己的窗口从「被隐藏」状态里放出来，再拉起设置。
fn release_config_windows(state: &mut AgentState, exe: &Path) {
    let windows = state.controller.enumerate();
    let mut pids: Vec<u32> = windows
        .iter()
        .filter(|w| same_exe(&w.path, exe))
        .map(|w| w.pid)
        .filter(|pid| *pid != 0)
        .collect();
    pids.sort_unstable();
    pids.dedup();

    let mut released = state.controller.release_pids(&pids);
    // 抽屉里也可能扣着配置窗口：切走工作区时，那一份记录跟着工作区一起被收起来了。
    // 不扫这一遍的话，配置窗口会一直藏着（甚至冻着），托盘里的「设置」就成了死路。
    released += release_config_from_stashes(state, &pids);
    if released > 0 {
        logging::debug(&format!(
            "配置窗口此前被 ZoneDeck 隐藏，已先释放 {released} 个窗口再拉起设置"
        ));
        state.persist_recovery();
        state.sync_tray();
    }
}

/// 从各工作区收起来的记录里放掉配置窗口，其余记录原样留在抽屉里。
///
/// 借控制器执行：先把当前记录挪开，逐份装上、放掉、再收回抽屉，最后复位。
fn release_config_from_stashes(state: &mut AgentState, pids: &[u32]) -> usize {
    if pids.is_empty() || state.deck_stash.is_empty() {
        return 0;
    }
    let ids: Vec<String> = state.deck_stash.keys().cloned().collect();
    let current = state.controller.detach();
    let mut released = 0;
    for id in ids {
        let Some(dormant) = state.deck_stash.remove(&id) else {
            continue;
        };
        state.controller.reattach(dormant);
        released += state.controller.release_pids(pids);
        state.deck_stash.insert(id, state.controller.detach());
    }
    state.controller.reattach(current);
    released
}

/// 定位同目录下的配置程序：生产名 config.exe，开发名 zonedeck-config.exe。
pub(super) fn find_config_exe() -> Option<PathBuf> {
    let dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))?;
    ["config.exe", "zonedeck-config.exe"]
        .into_iter()
        .map(|name| dir.join(name))
        .find(|p| p.exists())
}

/// 把「打开配置界面」转交给已在运行的核心，转交不成就自己拉起配置程序。
/// 返回两条路是否有一条走通。
pub fn forward_open_settings() -> bool {
    if matches!(
        PipeClient::connect_default()
            .fast()
            .send(&Command::OpenSettings),
        Ok(Response::Ok)
    ) {
        return true;
    }
    // 管道不通或对方是不认识该命令的旧版核心；配置程序自带单实例。
    find_config_exe()
        .map(|path| std::process::Command::new(&path).spawn().is_ok())
        .unwrap_or(false)
}

/// 拉起配置程序；`action` 作为命令行参数传入。
pub(super) fn launch_settings(state: &mut AgentState, action: Option<&str>) {
    let Some(path) = find_config_exe() else {
        log_warn!(
            "核心所在目录下找不到配置程序（config.exe / zonedeck-config.exe），无法打开设置界面"
        );
        state.notify(Msg::ConfigExeMissingTitle, Msg::ConfigExeMissingBody);
        return;
    };

    release_config_windows(state, &path);

    let mut cmd = std::process::Command::new(&path);
    if let Some(arg) = action {
        cmd.arg(arg);
    }
    if let Err(e) = cmd.spawn() {
        log_warn!(
            "启动配置程序失败，设置界面未打开（可能被安全软件拦截）: {} — {e}",
            path.display()
        );
    }
}
