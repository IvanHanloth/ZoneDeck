//! 访问密码：会放出设了密码的工作区或窗口组的窗口的动作，先通过验证再执行。
//!
//! 所有这类动作都写成 [`GuardedAction`] 交给 [`AgentState::request`]：先算此刻要解锁哪几组
//! （[`groups_to_unlock`]），都不用解锁就当场执行，否则挂起，逐组向用户要密码，
//! 全部通过才执行。挂起期间窗口与配置都可能变，执行前按当时的情况重新算一遍。
//!
//! 同一时刻只有一份挂起：新的请求取代旧的，任何隐藏动作与退出都取消它。
//! 窗口同时属于没设密码的可见组时照常显示，这里只看它记在谁名下；从受保护的工作区转到
//! 窗口组名下的仍算那个工作区的，离开受保护的工作区也不交出已经藏着的窗口，
//! 免得旁人新建一组没密码的把它们借道放出来。
//!
//! 密码与监听到的按键绝不写日志。

use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
use zonedeck_common::config::guard::{GUARD_METHOD_KEYS, GUARD_METHOD_TEXT, Guard};
use zonedeck_common::ipc::Response;
use zonedeck_common::{Config, log_warn};
use zonedeck_domain::hide::DormantState;
use zonedeck_domain::hotkey::vk_to_key;
use zonedeck_domain::recovery::Snapshot;
use zonedeck_platform::i18n::{self, Msg};
use zonedeck_platform::input::listen;
use zonedeck_platform::secret::Progress;
use zonedeck_platform::ui::guard_prompt::{GuardPrompt, PROMPT_CANCEL};
use zonedeck_platform::{logging, secret};

use super::decks::deck_name;
use super::sets::set_label;
use super::{AgentState, GUARD_LISTEN_TIMER_ID, Trigger, quit};

/// 开始监听后，这么久没按对第一个键就当用户放弃了；按对之后不限时，见 [`waits_forever`]。
const LISTEN_TIMEOUT_MS: u32 = 5000;
const VK_ESCAPE: usize = 0x1B;

/// 一个可能放出受保护窗口的动作。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum GuardedAction {
    SwitchDeck {
        id: String,
    },
    /// 显示一个隐藏着的窗口组。
    ShowSet {
        id: String,
    },
    /// 主显示。
    ShowMain,
    /// 退出核心；`reason` 写进会话结束标记。
    Quit {
        reason: &'static str,
    },
    /// 窗口恢复工具点名放出的窗口。
    ReleaseWindows {
        hwnds: Vec<i64>,
    },
}

/// [`AgentState::request`] 的去向。
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Gate {
    /// 不用解锁，已经执行。
    Done,
    /// 正在向用户要密码，尚未执行。
    Pending,
    /// 没法向用户要密码，不执行；附给用户看的原因。
    Refused(String),
}

impl Gate {
    /// 折成 IPC 应答；`done` 给出动作已执行时的应答。
    pub(super) fn respond(self, done: impl FnOnce() -> Response) -> Response {
        match self {
            Gate::Done => done(),
            Gate::Pending => Response::AuthRequired,
            Gate::Refused(message) => Response::Error { message },
        }
    }
}

/// 访问密码的运行期状态。
#[derive(Default)]
pub(super) struct GuardState {
    pending: Option<Pending>,
}

struct Pending {
    actions: Vec<GuardedAction>,
    trigger: Trigger,
    /// 已通过的组，连同通过时的那份密码：重载后密码换了就不算数。
    unlocked: Vec<(String, Guard)>,
    /// 此刻在问哪一组。
    group: String,
    guard: Guard,
    asking: Asking,
}

enum Asking {
    Prompt(GuardPrompt),
    Keys {
        session: isize,
        /// 这一轮按对了的键名，从头算起。
        typed: Vec<String>,
    },
}

/// 一份隐藏记录由谁保管。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// 控制器手上，归当前工作区。
    Current,
    /// 别的工作区的抽屉。
    Drawer,
    /// 隐藏着的窗口组。
    Set,
}

/// 一份隐藏记录里与解锁有关的部分。
#[derive(Debug)]
struct Record {
    group: String,
    place: Place,
    /// 是否真藏着东西，口径同 [`DormantState::is_hiding`]。
    hiding: bool,
    windows: Vec<Held>,
}

/// 记录里的一个窗口。
#[derive(Debug)]
struct Held {
    hwnd: i64,
    pid: u32,
    /// 除了保管它的那一组，放出它还牵涉到哪些组，见 [`AgentState::set_windows_claims`]。
    claims: Vec<String>,
}

impl Record {
    /// 保管这份记录的组，连同其中窗口牵涉到的、`counts` 认可的组。
    fn groups(&self, counts: impl Fn(&Held, &str) -> bool) -> Vec<&str> {
        let mut out = vec![self.group.as_str()];
        for window in &self.windows {
            let claims = window.claims.iter().map(String::as_str);
            out.extend(claims.filter(|g| counts(window, g)));
        }
        out
    }
}

fn guard_of<'a>(config: &'a Config, id: &str) -> Option<&'a Guard> {
    config
        .decks
        .iter()
        .chain(&config.sets)
        .find(|g| g.id == id)
        .and_then(|g| g.guard.as_ref())
}

/// 执行这些动作此刻要先解锁哪几组，不重复。`followers` 是主显示会一并放出的窗口组。
fn groups_to_unlock(
    actions: &[GuardedAction],
    config: &Config,
    records: &[Record],
    followers: &[String],
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    // 归非当前工作区的窗口在显示时会回它的抽屉，不露面；从当前工作区转来的才跟着出来。
    let current = |_: &Held, group: &str| group == config.active_deck;
    for action in actions {
        let touched: Vec<&str> = match action {
            // 切过去即可见，抽屉里有没有东西都要问。
            GuardedAction::SwitchDeck { id } if *id != config.active_deck => vec![id],
            GuardedAction::SwitchDeck { .. } => Vec::new(),
            GuardedAction::ShowSet { id } => records
                .iter()
                .filter(|r| r.place == Place::Set && r.group == *id)
                .flat_map(|r| r.groups(current))
                .collect(),
            GuardedAction::ShowMain => records
                .iter()
                .filter(|r| r.hiding)
                .filter(|r| match r.place {
                    Place::Current => true,
                    Place::Drawer => false,
                    Place::Set => followers.contains(&r.group),
                })
                .flat_map(|r| r.groups(current))
                .collect(),
            GuardedAction::Quit { .. } => records
                .iter()
                .filter(|r| r.hiding)
                .flat_map(|r| r.groups(|_, _| true))
                .collect(),
            GuardedAction::ReleaseWindows { hwnds } => records
                .iter()
                .flat_map(|r| {
                    // 点名一个窗口，同一份记录里它那个进程的窗口全都放出来。
                    let pids: Vec<u32> = r
                        .windows
                        .iter()
                        .filter(|w| hwnds.contains(&w.hwnd))
                        .map(|w| w.pid)
                        .collect();
                    if pids.is_empty() {
                        Vec::new()
                    } else {
                        r.groups(|w, _| pids.contains(&w.pid))
                    }
                })
                .collect(),
        };
        for id in touched {
            if guard_of(config, id).is_some() && !out.iter().any(|o| o == id) {
                out.push(id.to_string());
            }
        }
    }
    out
}

impl AgentState {
    /// 是否正在等用户输入访问密码。
    pub(super) fn auth_pending(&self) -> bool {
        self.guard.pending.is_some()
    }

    /// 挂起着的切换工作区要切去哪里。
    pub(super) fn pending_switch(&self) -> Option<&str> {
        self.guard
            .pending
            .as_ref()?
            .actions
            .iter()
            .find_map(|a| match a {
                GuardedAction::SwitchDeck { id } => Some(id.as_str()),
                _ => None,
            })
    }

    /// 某一组有没有设访问密码。
    pub(super) fn is_guarded(&self, id: &str) -> bool {
        guard_of(&self.config, id).is_some()
    }

    /// 执行这些动作此刻要先解锁哪几组。
    pub(super) fn locked_groups(&self, actions: &[GuardedAction]) -> Vec<String> {
        // 多数用户没设密码，别为它白克隆一遍记录。
        let mut groups = self.config.decks.iter().chain(&self.config.sets);
        if groups.all(|g| g.guard.is_none()) {
            return Vec::new();
        }
        let by_rule = actions.iter().any(|a| {
            matches!(
                a,
                GuardedAction::Quit { .. } | GuardedAction::ReleaseWindows { .. }
            )
        });
        let claims = self.set_windows_claims(by_rule);
        let windows = |s: &Snapshot, place| -> Vec<Held> {
            s.hidden
                .iter()
                .map(|t| Held {
                    hwnd: t.hwnd,
                    pid: t.pid,
                    claims: (place == Place::Set)
                        .then(|| claims.get(&t.hwnd).cloned())
                        .flatten()
                        .unwrap_or_default(),
                })
                .collect()
        };
        let dormant = |(id, state): (&String, &DormantState), place| Record {
            group: id.clone(),
            place,
            hiding: state.is_hiding(),
            windows: windows(state.snapshot(), place),
        };
        let mut records = vec![Record {
            group: self.config.active_deck.clone(),
            place: Place::Current,
            hiding: self.controller.is_hidden(),
            windows: windows(&self.controller.snapshot(), Place::Current),
        }];
        records.extend(self.deck_stash.iter().map(|e| dormant(e, Place::Drawer)));
        records.extend(self.set_stash.iter().map(|e| dormant(e, Place::Set)));
        groups_to_unlock(actions, &self.config, &records, &self.main_followers)
    }

    /// 请求执行一批动作：不用解锁就当场执行，否则整批挂起去要密码，全部通过后一起执行。
    pub(super) fn request(&mut self, actions: Vec<GuardedAction>, trigger: Trigger) -> Gate {
        let gate = self.try_request(actions, trigger);
        self.announce(gate)
    }

    /// 没法向用户要密码时弹一条通知说明原因；其余原样返回。
    pub(super) fn announce(&self, gate: Gate) -> Gate {
        if let Gate::Refused(message) = &gate {
            self.toast.show(i18n::t(Msg::GuardFailedTitle), message);
        }
        gate
    }

    /// 同 [`Self::request`]，但没法要密码时不通知用户，由调用方决定。
    pub(super) fn try_request(&mut self, actions: Vec<GuardedAction>, trigger: Trigger) -> Gate {
        let locked = self.locked_groups(&actions);
        // 同一个请求再来一次（热键又按了一下、界面又存了一次盘）：接着等，别清掉已输入的。
        if !locked.is_empty()
            && let Some(pending) = &self.guard.pending
            && pending.actions == actions
        {
            match &pending.asking {
                Asking::Prompt(prompt) => prompt.focus(),
                Asking::Keys { .. } => self.restart_listen_timer(),
            }
            return Gate::Pending;
        }
        self.cancel_auth("有了新的操作");
        if locked.is_empty() {
            for action in actions {
                self.perform(action, trigger);
            }
            return Gate::Done;
        }
        logging::debug(&format!(
            "{trigger}：{} 设有访问密码，等待验证",
            locked.join("、")
        ));
        self.usage.add("guard_asked", 1);
        self.pursue(actions, trigger, Vec::new())
    }

    /// 取消正在进行的验证，关掉输入框或停止监听；没有时什么都不做。
    pub(super) fn cancel_auth(&mut self, why: &str) {
        self.abandon_auth(why, "guard_cancelled");
    }

    /// 丢掉挂起的请求；`counter` 为记进用量的计数项。
    fn abandon_auth(&mut self, why: &str, counter: &str) {
        if let Some(pending) = self.guard.pending.take() {
            logging::debug(&format!("访问密码验证已取消：{why}"));
            self.usage.add(counter, 1);
            self.stop_asking(pending.asking);
        }
    }

    /// 正在监听按键就取消；弹着输入框的不受影响。
    pub(super) fn stop_listening(&mut self, why: &str) {
        if let Some(Pending {
            asking: Asking::Keys { .. },
            ..
        }) = &self.guard.pending
        {
            self.cancel_auth(why);
        }
    }

    /// 重载配置之后：正在问的那一组密码换了、不必再解锁了，就按新配置重新来过。
    pub(super) fn recheck_auth(&mut self) {
        let Some(pending) = &self.guard.pending else {
            return;
        };
        let still_asked = guard_of(&self.config, &pending.group) == Some(&pending.guard)
            && self
                .locked_groups(&pending.actions)
                .contains(&pending.group);
        if still_asked {
            return;
        }
        if let Some(pending) = self.guard.pending.take() {
            self.stop_asking(pending.asking);
            let gate = self.pursue(pending.actions, pending.trigger, pending.unlocked);
            self.announce(gate);
        }
    }

    /// 还差哪一组就去问哪一组；都通过了就执行。
    fn pursue(
        &mut self,
        actions: Vec<GuardedAction>,
        trigger: Trigger,
        unlocked: Vec<(String, Guard)>,
    ) -> Gate {
        let mut missing: Vec<(String, Guard)> = self
            .locked_groups(&actions)
            .into_iter()
            .filter_map(|id| guard_of(&self.config, &id).cloned().map(|g| (id, g)))
            .filter(|entry| !unlocked.contains(entry))
            .collect();
        sort_for_asking(&mut missing, &self.config);
        // 有一组注定解不开，就别让用户白输前面几组的密码。
        if let Some((id, guard)) = missing.iter().find(|(_, g)| !g.is_supported()) {
            log_warn!(
                "{id} 的访问密码验证方式「{}」本版本不支持，保持锁定",
                guard.method
            );
            return self.refuse(id, Msg::GuardUnsupportedBody);
        }
        let Some((group, guard)) = missing.into_iter().next() else {
            for action in actions {
                if self.still_applies(&action) {
                    self.perform(action, trigger);
                } else {
                    logging::debug(&format!("{trigger}：验证期间情况已变，不再执行 {action:?}"));
                }
            }
            return Gate::Done;
        };
        let asking = if guard.method == GUARD_METHOD_TEXT {
            // 只说是哪一类，不报名字：旁人也看得见这个窗口。
            let title = if self.config.sets.iter().any(|s| s.id == group) {
                Msg::GuardPromptSet
            } else {
                Msg::GuardPromptDeck
            };
            // 冒烟与集成测试不抢跑测试的人的焦点。
            GuardPrompt::open(self.hwnd, i18n::t(title), !self.smoke).map(Asking::Prompt)
        } else {
            self.start_listening()
        };
        let Some(asking) = asking else {
            let body = if guard.method == GUARD_METHOD_TEXT {
                log_warn!("密码输入框创建失败，{group} 保持锁定");
                Msg::GuardPromptFailedBody
            } else {
                log_warn!("键盘钩子安装失败，无法监听按键序列，{group} 保持锁定");
                Msg::GuardListenFailedBody
            };
            return self.refuse(&group, body);
        };
        self.guard.pending = Some(Pending {
            actions,
            trigger,
            unlocked,
            group,
            guard,
            asking,
        });
        Gate::Pending
    }

    /// 没法要密码，不执行；告诉用户由 [`Self::announce`] 管。
    fn refuse(&self, group: &str, body: Msg) -> Gate {
        let name = self.group_name(group);
        Gate::Refused(i18n::tf(body, &[("name", &name)]))
    }

    fn group_name(&self, id: &str) -> String {
        let lang = i18n::lang();
        match self.config.sets.iter().position(|s| s.id == id) {
            Some(i) => set_label(&self.config.sets[i], i, lang),
            None => deck_name(&self.config.decks, id, lang),
        }
    }

    /// 挂起期间目标可能被删了、已经切过去了、或窗口已经被别的途径放出来了。
    fn still_applies(&self, action: &GuardedAction) -> bool {
        match action {
            GuardedAction::SwitchDeck { id } => {
                *id != self.config.active_deck && self.config.decks.iter().any(|d| d.id == *id)
            }
            GuardedAction::ShowSet { id } => self.set_stash.contains_key(id),
            GuardedAction::ShowMain => self.main_hidden(),
            GuardedAction::Quit { .. } => true,
            GuardedAction::ReleaseWindows { hwnds } => {
                hwnds.iter().any(|h| self.tracked_anywhere(*h))
            }
        }
    }

    /// 真正执行，不再过问密码。
    fn perform(&mut self, action: GuardedAction, trigger: Trigger) {
        match action {
            GuardedAction::SwitchDeck { id } => self.switch_deck_now(&id, trigger),
            GuardedAction::ShowSet { id } => self.show_set_now(&id, trigger),
            GuardedAction::ShowMain => self.show_now(trigger),
            GuardedAction::Quit { reason } => quit(self, self.hwnd, reason),
            GuardedAction::ReleaseWindows { hwnds } => self.release_windows_now(&hwnds),
        }
    }

    /// 输入框发来的提交或取消；`window` 认不出来的是已关掉的输入框留下的。
    pub(super) fn on_guard_prompt(&mut self, what: usize, window: isize) {
        let Some(Pending {
            asking: Asking::Prompt(prompt),
            guard,
            ..
        }) = &self.guard.pending
        else {
            return;
        };
        if prompt.hwnd().0 as isize != window {
            return;
        }
        if what == PROMPT_CANCEL {
            self.cancel_auth("用户取消");
            return;
        }
        let Some(text) = prompt.take_text() else {
            prompt.focus();
            return;
        };
        let input = [text];
        if secret::verify(guard, &input) {
            self.accept(|g| g.method == GUARD_METHOD_TEXT && secret::verify(g, &input));
        } else {
            logging::debug("访问密码不正确");
            self.usage.add("guard_wrong", 1);
            prompt.reject();
        }
        input.into_iter().for_each(secret::wipe_text);
    }

    /// 监听到一次按键；`vk` 为 0 表示监听结束后截下的键都松开了。
    pub(super) fn on_guard_key(&mut self, vk: usize, from: isize) {
        let Some(Pending {
            asking: Asking::Keys { session, typed },
            guard,
            ..
        }) = &mut self.guard.pending
        else {
            if vk == 0 {
                self.release_listen_hook();
            }
            return;
        };
        if vk == 0 || *session != from {
            return;
        }
        if vk == VK_ESCAPE {
            self.cancel_auth("用户取消");
            return;
        }
        // 没有名字的键（部分键盘的功能键会冒出来）录制时也进不了序列，不打断输入。
        if let Some(key) = vk_to_key(vk as u16) {
            typed.push(key);
            match secret::progress(guard, typed) {
                Progress::Partial => {}
                Progress::Complete => {
                    let keys = std::mem::take(typed);
                    self.accept(|g| g.method == GUARD_METHOD_KEYS && secret::verify(g, &keys));
                    keys.into_iter().for_each(secret::wipe_text);
                    return;
                }
                // 多半不是在输密码，尽快把键盘还给用户。
                Progress::Wrong => {
                    self.abandon_auth("按键不对", "guard_wrong");
                    return;
                }
            }
        }
        if waits_forever(guard, typed) {
            self.stop_listen_timer();
        } else {
            self.restart_listen_timer();
        }
    }

    pub(super) fn on_listen_timeout(&mut self) {
        // 停掉计时器收不回已经排进队列的那一次。
        if let Some(Pending {
            asking: Asking::Keys { typed, .. },
            guard,
            ..
        }) = &self.guard.pending
            && !waits_forever(guard, typed)
        {
            self.cancel_auth("长时间没有按键");
        }
    }

    /// 正在问的那一组通过了；剩下的组里同一份输入也对得上的一并算通过，不重复问。
    fn accept(&mut self, also: impl Fn(&Guard) -> bool) {
        let Some(mut pending) = self.guard.pending.take() else {
            return;
        };
        self.stop_asking(pending.asking);
        self.usage.add(
            if pending.guard.method == GUARD_METHOD_KEYS {
                "guard_passed_keys"
            } else {
                "guard_passed_text"
            },
            1,
        );
        pending.unlocked.push((pending.group, pending.guard));
        for id in self.locked_groups(&pending.actions) {
            if let Some(guard) = guard_of(&self.config, &id)
                && !pending.unlocked.iter().any(|(u, g)| *u == id && g == guard)
                && also(guard)
            {
                pending.unlocked.push((id, guard.clone()));
            }
        }
        let gate = self.pursue(pending.actions, pending.trigger, pending.unlocked);
        self.announce(gate);
    }

    fn start_listening(&mut self) -> Option<Asking> {
        // 钩子先装上再开始：反过来的话，两步之间按下的键会被当成新输入。
        // 冒烟与集成测试不装：那会把跑测试的人敲的键截走。
        let armed = self.smoke
            || self
                .input_hooks
                .as_ref()
                .is_some_and(|h| h.set_listen(true));
        if !armed {
            self.release_listen_hook();
            return None;
        }
        let session = listen::begin();
        self.restart_listen_timer();
        Some(Asking::Keys {
            session,
            typed: Vec::new(),
        })
    }

    fn restart_listen_timer(&self) {
        unsafe {
            SetTimer(
                Some(self.hwnd),
                GUARD_LISTEN_TIMER_ID,
                LISTEN_TIMEOUT_MS,
                None,
            );
        }
    }

    fn stop_listen_timer(&self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), GUARD_LISTEN_TIMER_ID);
        }
    }

    fn stop_asking(&mut self, asking: Asking) {
        match asking {
            // 丢弃即关闭。
            Asking::Prompt(_) => {}
            Asking::Keys { typed, .. } => {
                typed.into_iter().for_each(secret::wipe_text);
                self.stop_listen_timer();
                self.release_listen_hook();
            }
        }
    }

    /// 停止监听；截下的键都松开了才交还钩子，没松开的等 [`listen::WM_GUARD_KEY`] 再报。
    pub(super) fn release_listen_hook(&self) {
        if !listen::stop()
            && let Some(hooks) = &self.input_hooks
        {
            hooks.set_listen(false);
        }
    }
}

/// 已经按对了开头，就一直等到按完、按错或按 Esc。没有逐键哈希的旧记录
/// 认不出开头对不对，照旧限时，免得一直吞键。
fn waits_forever(guard: &Guard, typed: &[String]) -> bool {
    !typed.is_empty() && guard.prefixes.len() >= typed.len()
}

/// 排定先问哪一组：会弹窗的在前，免得一上来就静默监听、用户不知道在等什么；
/// 同类按配置里的次序。记录来自哈希表，不排的话每次问的先后都不一样。
fn sort_for_asking(groups: &mut [(String, Guard)], config: &Config) {
    let position = |id: &str| {
        config
            .decks
            .iter()
            .chain(&config.sets)
            .position(|g| g.id == id)
    };
    groups.sort_by_key(|(id, guard)| (guard.method != GUARD_METHOD_TEXT, position(id)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use zonedeck_common::Deck;

    fn group(id: &str, guarded: bool) -> Deck {
        Deck {
            id: id.to_string(),
            guard: guarded.then(|| Guard {
                method: GUARD_METHOD_TEXT.to_string(),
                salt: String::new(),
                hash: String::new(),
                rounds: 0,
                length: 0,
                prefixes: Vec::new(),
            }),
            ..Deck::default()
        }
    }

    /// 工作区 open、vault，窗口组 chat、bank、mail；vault、bank 与 mail 有密码。
    fn config(active: &str) -> Config {
        Config {
            decks: vec![group("open", false), group("vault", true)],
            sets: vec![
                group("chat", false),
                group("bank", true),
                group("mail", true),
            ],
            active_deck: active.to_string(),
            ..Config::default()
        }
    }

    fn record(group: &str, place: Place, hwnds: &[i64]) -> Record {
        Record {
            group: group.to_string(),
            place,
            hiding: true,
            windows: hwnds.iter().map(|h| held(*h, *h as u32, &[])).collect(),
        }
    }

    fn held(hwnd: i64, pid: u32, claims: &[&str]) -> Held {
        Held {
            hwnd,
            pid,
            claims: claims.iter().map(|c| c.to_string()).collect(),
        }
    }

    fn unlock(action: GuardedAction, active: &str, records: &[Record]) -> Vec<String> {
        groups_to_unlock(&[action], &config(active), records, &["bank".to_string()])
    }

    fn switch(id: &str) -> GuardedAction {
        GuardedAction::SwitchDeck { id: id.to_string() }
    }

    #[test]
    fn switching_always_asks_for_the_target_and_only_for_it() {
        assert_eq!(unlock(switch("vault"), "open", &[]), ["vault"]);
        assert!(unlock(switch("open"), "vault", &[]).is_empty(), "离开不问");
        assert!(unlock(switch("vault"), "vault", &[]).is_empty(), "已在那里");
        assert!(unlock(switch("gone"), "open", &[]).is_empty());
    }

    #[test]
    fn showing_a_set_asks_only_while_it_is_hidden() {
        let show = |id: &str| GuardedAction::ShowSet { id: id.to_string() };
        let hidden = [
            record("bank", Place::Set, &[1]),
            record("chat", Place::Set, &[2]),
        ];
        assert_eq!(unlock(show("bank"), "open", &hidden), ["bank"]);
        assert!(unlock(show("chat"), "open", &hidden).is_empty());
        assert!(unlock(show("bank"), "open", &[]).is_empty());
    }

    #[test]
    fn the_main_show_asks_for_the_current_deck_and_its_followers() {
        let show = || GuardedAction::ShowMain;
        let records = [
            record("vault", Place::Current, &[1]),
            record("bank", Place::Set, &[2]),
            record("mail", Place::Set, &[3]),
        ];
        assert_eq!(
            unlock(show(), "vault", &records),
            ["vault", "bank"],
            "mail 不是被主隐藏带走的，主显示不放它"
        );
        let idle = [Record {
            hiding: false,
            ..record("vault", Place::Current, &[1])
        }];
        assert!(unlock(show(), "vault", &idle).is_empty(), "没藏着东西");
        let drawer = [record("vault", Place::Drawer, &[1])];
        assert!(unlock(show(), "open", &drawer).is_empty(), "抽屉不归主显示");
    }

    #[test]
    fn quitting_asks_for_every_guarded_group_that_hides_something() {
        let records = [
            record("open", Place::Current, &[1]),
            record("vault", Place::Drawer, &[2]),
            record("mail", Place::Set, &[3]),
            record("chat", Place::Set, &[4]),
        ];
        let quit = || GuardedAction::Quit { reason: "" };
        assert_eq!(unlock(quit(), "open", &records), ["vault", "mail"]);
        assert!(unlock(quit(), "open", &records[..1]).is_empty());
    }

    #[test]
    fn releasing_windows_asks_for_whoever_holds_them() {
        let records = [
            record("open", Place::Current, &[1]),
            record("vault", Place::Drawer, &[2]),
            record("bank", Place::Set, &[3]),
        ];
        let release = |hwnds: &[i64]| GuardedAction::ReleaseWindows {
            hwnds: hwnds.to_vec(),
        };
        assert_eq!(unlock(release(&[1, 3]), "open", &records), ["bank"]);
        assert_eq!(
            unlock(release(&[2, 3]), "open", &records),
            ["vault", "bank"]
        );
        assert!(unlock(release(&[1, 99]), "open", &records).is_empty());
    }

    /// 没密码的窗口组 chat 藏着从别处转来的窗口：露得出来的才问。
    #[test]
    fn windows_a_set_holds_for_others_still_need_their_passwords() {
        let chat = |windows: Vec<Held>| {
            [Record {
                windows,
                ..record("chat", Place::Set, &[])
            }]
        };
        let show = || GuardedAction::ShowSet { id: "chat".into() };
        let quit = || GuardedAction::Quit { reason: "" };
        let taken = chat(vec![held(1, 10, &["vault", "open"])]);
        assert_eq!(unlock(show(), "vault", &taken), ["vault"]);
        assert!(
            unlock(show(), "open", &taken).is_empty(),
            "vault 不是当前工作区：窗口回它的抽屉，不露面"
        );
        assert_eq!(unlock(quit(), "open", &taken), ["vault"]);
        assert_eq!(
            groups_to_unlock(
                &[GuardedAction::ShowMain],
                &config("vault"),
                &taken,
                &["chat".to_string()]
            ),
            ["vault"],
            "跟着主显示出来的也算"
        );

        let mixed = chat(vec![
            held(1, 10, &[]),
            held(2, 10, &["mail"]),
            held(3, 30, &["bank"]),
        ]);
        let release = |hwnd: i64| GuardedAction::ReleaseWindows { hwnds: vec![hwnd] };
        assert_eq!(
            unlock(release(1), "open", &mixed),
            ["mail"],
            "同一个进程的窗口会一起放出来"
        );
        assert_eq!(unlock(release(3), "open", &mixed), ["bank"]);
    }

    #[test]
    fn a_batch_asks_for_each_group_once() {
        let records = [
            record("bank", Place::Set, &[1]),
            record("mail", Place::Set, &[2]),
        ];
        let batch = [
            GuardedAction::ShowMain,
            GuardedAction::ShowSet { id: "bank".into() },
            GuardedAction::ShowSet { id: "mail".into() },
        ];
        assert_eq!(
            groups_to_unlock(&batch, &config("open"), &records, &["bank".to_string()]),
            ["bank", "mail"]
        );
    }

    #[test]
    fn prompts_come_before_silent_listening_then_config_order() {
        let guard = |method: &str| Guard {
            method: method.to_string(),
            salt: String::new(),
            hash: String::new(),
            rounds: 1,
            length: 0,
            prefixes: Vec::new(),
        };
        let group = |id: &str| Deck {
            id: id.to_string(),
            ..Deck::default()
        };
        let config = Config {
            decks: vec![group("silent"), group("a")],
            sets: vec![group("b")],
            ..Config::default()
        };
        let mut groups = vec![
            ("silent".to_string(), guard("keys")),
            ("b".to_string(), guard(GUARD_METHOD_TEXT)),
            ("a".to_string(), guard(GUARD_METHOD_TEXT)),
        ];
        sort_for_asking(&mut groups, &config);
        let order: Vec<&str> = groups.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(order, ["a", "b", "silent"]);
    }

    /// 只有确认按对了开头才不限时；没有逐键哈希的旧记录一直限时。
    #[test]
    fn only_a_confirmed_start_stops_the_clock() {
        let mut guard = group("bank", true).guard.unwrap();
        guard.length = 3;
        let typed = ["A", "B"].map(String::from);
        assert!(!waits_forever(&guard, &[]));
        assert!(!waits_forever(&guard, &typed[..1]));
        guard.prefixes = vec![String::new(); 2];
        assert!(!waits_forever(&guard, &[]), "还没开始输入");
        assert!(waits_forever(&guard, &typed[..1]));
        assert!(waits_forever(&guard, &typed));
    }
}
