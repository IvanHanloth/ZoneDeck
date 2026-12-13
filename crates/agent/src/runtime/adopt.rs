//! 临时归属：ZoneDeck 启动之后才第一次显示、没被任何规则认领的窗口，临时归入当时启用的
//! 工作区，窗口关掉为止。切走时跟着那个工作区藏起来，切回来再出现；不落盘。
//!
//! 启动时已存在的顶层窗口（含不可见的）一律记为「见过」，永不收编。窗口第一次显示时判定一次；
//! 那一刻还没有标题的，在随后一小段时间里的改标题事件中再判。ZoneDeck 自己恢复窗口时同样
//! 会触发显示事件，但那些窗口早已见过，不会被（重新）收编。
//!
//! 临时成员只在切换工作区时起作用；隐藏热键、鼠标、屏幕角落与空闲自动隐藏照旧只认规则。
//! 规则与常驻窗口优先：被任何规则或常驻列表认领的窗口不收编，重载后新认领的也随即解除归属。

use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GWL_EXSTYLE, GWL_STYLE, GetWindow, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowThreadProcessId, IsWindow, IsWindowVisible, WS_CHILD,
    WS_EX_TOOLWINDOW,
};
use windows::core::BOOL;
use zonedeck_common::ipc::{TemporaryGroup, TemporaryWindow};
use zonedeck_common::matching::{is_builtin_freeze_guarded, is_config_image, is_ignored};
use zonedeck_common::{Config, Deck, IgnoreMode, WindowInfo};
use zonedeck_domain::hide::{Target, TargetMode, resolve_targets_with};
use zonedeck_platform::{logging, window};

use super::AgentState;
use super::decks::Spared;

/// 首次显示时还没有标题的窗口，等它改标题的时限。
const TITLE_GRACE: Duration = Duration::from_secs(5);

/// 临时归属的运行期记录。
#[derive(Debug, Default)]
pub(super) struct Adoption {
    /// 临时成员：窗口 → 所属工作区 id。
    members: HashMap<i64, String>,
    /// 见过的顶层窗口：启动时就在的，以及启动后显示过的。只有没见过的才有资格被收编。
    seen: HashSet<i64>,
    /// 首次显示时还没有标题、等改标题再判的窗口，及其截止时刻。
    untitled: HashMap<i64, Instant>,
}

impl Adoption {
    /// 启动时把此刻所有顶层窗口记为见过。
    pub(super) fn seed(&mut self) {
        self.seen.extend(toplevel_hwnds());
    }

    /// 某个工作区的临时成员。
    pub(super) fn members_of(&self, deck_id: &str) -> Vec<i64> {
        self.members
            .iter()
            .filter(|(_, d)| d.as_str() == deck_id)
            .map(|(h, _)| *h)
            .collect()
    }
}

/// 一个新窗口够不够格做临时成员。
enum Probe {
    /// 不是常规应用窗口（子窗口、附属窗口、工具窗口、不可见、ZoneDeck 自己的线程开的）。
    NotApp,
    /// 是常规应用窗口，但还没有标题；稍后改标题时再判。
    Untitled,
    /// 够格，候选判定交给规则与白名单。
    App,
}

fn hwnd_from(raw: i64) -> HWND {
    HWND(raw as isize as *mut c_void)
}

/// 是不是子窗口。子窗口的显示事件与归属无关，连「见过」都不记。
fn is_child(hwnd: i64) -> bool {
    unsafe { GetWindowLongPtrW(hwnd_from(hwnd), GWL_STYLE) as u32 & WS_CHILD.0 != 0 }
}

/// 按窗口枚举的口径判断：可见、无 owner、不是工具窗口、有标题，不是代理线程自己开的
/// （屏幕提示、悬浮窗等），没被 DWM 隐去，也不是系统外壳窗口。
/// 附属的对话框 / 弹窗跟着宿主走，从不单独收编。
fn probe(hwnd: i64) -> Probe {
    unsafe {
        let h = hwnd_from(hwnd);
        if !IsWindow(Some(h)).as_bool() || !IsWindowVisible(h).as_bool() {
            return Probe::NotApp;
        }
        let style = GetWindowLongPtrW(h, GWL_STYLE) as u32;
        let ex_style = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        if style & WS_CHILD.0 != 0 || ex_style & WS_EX_TOOLWINDOW.0 != 0 {
            return Probe::NotApp;
        }
        if GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid()) {
            return Probe::NotApp;
        }
        if GetWindowThreadProcessId(h, None) == GetCurrentThreadId() {
            return Probe::NotApp;
        }
        // 被 DWM 隐去的（输入法宿主等）屏幕上看不见；桌面、任务栏等外壳窗口也不是应用。
        // 收编了它们，切走工作区时就会被 SW_HIDE 掉。
        if window::is_cloaked(hwnd) || window::is_shell_window(hwnd) {
            return Probe::NotApp;
        }
        if GetWindowTextLengthW(h) <= 0 {
            return Probe::Untitled;
        }
    }
    Probe::App
}

unsafe extern "system" fn collect_hwnd(hwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        let sink = &mut *(lparam.0 as *mut Vec<i64>);
        sink.push(hwnd.0 as isize as i64);
    }
    BOOL(1)
}

/// 此刻所有顶层窗口，含不可见与附属窗口。
fn toplevel_hwnds() -> Vec<i64> {
    let mut hwnds: Vec<i64> = Vec::new();
    unsafe {
        let _ = EnumWindows(
            Some(collect_hwnd),
            LPARAM(&mut hwnds as *mut Vec<i64> as isize),
        );
    }
    hwnds
}

/// 映像名是否属于 ZoneDeck 自身（核心或配置程序）。
fn is_own_image(process: &str) -> bool {
    is_config_image(process) || is_builtin_freeze_guarded(process)
}

impl AgentState {
    /// 窗口被显示：没见过的顶层窗口记下，够格的收编进启用的工作区。
    pub(super) fn on_window_shown(&mut self, hwnd: i64) {
        if self.adoption.seen.contains(&hwnd) || is_child(hwnd) {
            return;
        }
        self.adoption.seen.insert(hwnd);
        if self.tracked_anywhere(hwnd) {
            return;
        }
        match probe(hwnd) {
            Probe::NotApp => {}
            Probe::Untitled => {
                self.adoption
                    .untitled
                    .insert(hwnd, Instant::now() + TITLE_GRACE);
            }
            Probe::App => self.adopt_if_unclaimed(hwnd),
        }
    }

    /// 窗口改了标题：首次显示时还没标题的，在时限内再判一次。
    pub(super) fn on_window_renamed(&mut self, hwnd: i64) {
        let Some(deadline) = self.adoption.untitled.get(&hwnd).copied() else {
            return;
        };
        if Instant::now() > deadline || self.tracked_anywhere(hwnd) {
            self.adoption.untitled.remove(&hwnd);
            return;
        }
        match probe(hwnd) {
            Probe::Untitled => {}
            Probe::NotApp => {
                self.adoption.untitled.remove(&hwnd);
            }
            Probe::App => {
                self.adoption.untitled.remove(&hwnd);
                self.adopt_if_unclaimed(hwnd);
            }
        }
    }

    /// 窗口已销毁：忘掉它的一切归属记录。
    pub(super) fn forget_adoption(&mut self, hwnd: i64) {
        self.adoption.seen.remove(&hwnd);
        self.adoption.untitled.remove(&hwnd);
        self.switch_hidden.remove(&hwnd);
        if let Some(deck) = self.adoption.members.remove(&hwnd) {
            logging::debug(&format!(
                "临时归入工作区 {deck} 的窗口(hwnd={hwnd})已关闭，解除归属"
            ));
        }
    }

    /// 窗口在不在任何一份隐藏记录里（当前、各工作区抽屉、各窗口组）。
    pub(super) fn tracked_anywhere(&self, hwnd: i64) -> bool {
        self.controller.tracks_window(hwnd)
            || self
                .deck_stash
                .values()
                .chain(self.set_stash.values())
                .any(|s| s.tracks_window(hwnd))
    }

    /// 够格的新窗口：启用的工作区收新窗口、窗口不是 ZoneDeck 自己的、白名单没声明忽略隐藏、
    /// 任何规则与常驻列表都不认领它，才收编。
    fn adopt_if_unclaimed(&mut self, hwnd: i64) {
        let active = self.config.active_deck.clone();
        let adopts = self
            .config
            .decks
            .iter()
            .find(|d| d.id == active)
            .is_some_and(|d| d.adopt_new_windows);
        if !adopts {
            return;
        }
        let windows = self.controller.enumerate();
        let Some(info) = windows.iter().find(|w| w.hwnd == hwnd) else {
            return;
        };
        if is_own_image(&info.process)
            || is_ignored(
                self.config.whitelist(),
                &info.path,
                &info.process,
                IgnoreMode::Hide,
            )
            || self.claimed_by_rules(info)
        {
            return;
        }
        logging::debug(&format!(
            "新窗口(hwnd={hwnd}，{})临时归入工作区 {active}",
            if info.process.is_empty() {
                "未知进程"
            } else {
                &info.process
            }
        ));
        self.adoption.members.insert(hwnd, active);
        self.usage.add("windows_adopted", 1);
    }

    /// 窗口是否被任何规则认领：各工作区与各窗口组的规则、启用工作区的生效规则，以及常驻列表。
    fn claimed_by_rules(&self, window: &WindowInfo) -> bool {
        let mut probe = Config {
            window_rules: self.config.window_rules.clone(),
            process_rules: self.config.process_rules.clone(),
            ..self.config.clone()
        };
        for group in self.config.decks.iter().chain(&self.config.sets) {
            probe
                .window_rules
                .extend(group.window_rules.iter().cloned());
            probe
                .process_rules
                .extend(group.process_rules.iter().cloned());
        }
        probe
            .window_rules
            .extend(self.config.pinned_windows.iter().cloned());
        let (targets, _) = resolve_targets_with(
            &mut probe,
            std::slice::from_ref(window),
            0,
            TargetMode::RulesOnly,
        );
        !targets.is_empty()
    }

    /// 规则与常驻优先：已被任何规则或常驻列表认领的临时成员解除归属，
    /// 指向已不存在的工作区的也一并解除。重载配置、收录窗口之后调用。
    pub(super) fn drop_claimed_temporaries(&mut self) {
        self.drop_orphan_temporaries();
        if self.adoption.members.is_empty() {
            return;
        }
        let windows = self.controller.enumerate();
        let claimed: Vec<i64> = self
            .adoption
            .members
            .keys()
            .copied()
            .filter(|h| {
                windows.iter().find(|w| w.hwnd == *h).is_some_and(|w| {
                    // 藏在抽屉里的按可见算，它们藏起来之前是可见的。
                    let mut w = w.clone();
                    w.visible = true;
                    self.claimed_by_rules(&w)
                })
            })
            .collect();
        for hwnd in claimed {
            if let Some(deck) = self.adoption.members.remove(&hwnd) {
                logging::debug(&format!(
                    "窗口(hwnd={hwnd})已被规则或常驻列表认领，解除它在工作区 {deck} 的临时归属"
                ));
            }
        }
    }

    /// 解除指向已删除工作区的临时归属。
    pub(super) fn drop_orphan_temporaries(&mut self) {
        let decks: HashSet<&str> = self.config.decks.iter().map(|d| d.id.as_str()).collect();
        self.adoption.members.retain(|hwnd, d| {
            let keep = decks.contains(d.as_str());
            if !keep {
                logging::debug(&format!(
                    "工作区 {d} 已被删除，窗口(hwnd={hwnd})解除临时归属"
                ));
            }
            keep
        });
    }

    /// 切走工作区 `from` 时要一并收起的临时成员：此刻可见、还没被藏着、不在 `spared` 里的。
    pub(super) fn temporary_targets(
        &self,
        from: &str,
        windows: &[WindowInfo],
        spared: &Spared,
    ) -> Vec<Target> {
        let members = self.adoption.members_of(from);
        windows
            .iter()
            .filter(|w| members.contains(&w.hwnd) && w.visible)
            .filter(|w| !spared.hwnds.contains(&w.hwnd) && !self.controller.tracks_window(w.hwnd))
            .map(Target::from_window)
            .collect()
    }

    /// 常驻窗口此刻命中的句柄。`hidden` 里的按可见算。
    pub(super) fn pinned_hwnds(&self, windows: &[WindowInfo], hidden: &[i64]) -> Vec<i64> {
        if self.config.pinned_windows.is_empty() {
            return Vec::new();
        }
        let pinned = Deck {
            window_rules: self.config.pinned_windows.clone(),
            ..Deck::default()
        };
        self.matched_hwnds(&pinned, windows, hidden)
    }

    /// 只因切换工作区才寄存在抽屉里的常驻窗口放出来：它们在所有工作区都该显示。
    /// 隐藏热键与窗口组藏着的不动，设了访问密码的工作区抽屉里的也不动。
    pub(super) fn release_pinned_from_drawers(&mut self) {
        if self.config.pinned_windows.is_empty() || self.switch_hidden.is_empty() {
            return;
        }
        let windows = self.controller.enumerate();
        let ids: Vec<String> = self
            .deck_stash
            .keys()
            .filter(|id| !self.is_guarded(id))
            .cloned()
            .collect();
        let hidden: Vec<i64> = ids
            .iter()
            .flat_map(|id| self.deck_stash[id].hidden_hwnds())
            .collect();
        let pinned: Vec<i64> = self
            .pinned_hwnds(&windows, &hidden)
            .into_iter()
            .filter(|h| self.switch_hidden.contains(h))
            .collect();
        if pinned.is_empty() {
            return;
        }
        for id in ids {
            let Some(stash) = self.deck_stash.get_mut(&id) else {
                continue;
            };
            let mine: Vec<i64> = pinned
                .iter()
                .copied()
                .filter(|h| stash.tracks_window(*h))
                .collect();
            if mine.is_empty() {
                continue;
            }
            let mut part = stash.split_off(&mine);
            for h in &mine {
                self.switch_hidden.remove(h);
            }
            self.withhold_for_hidden_sets(&mut part, None);
            let outcome = self.attach_beside_current(part);
            logging::info(&format!(
                "常驻窗口在所有工作区都显示，从工作区 {id} 的抽屉放出 {} 个",
                outcome.shown
            ));
        }
        self.deck_stash.retain(|_, s| !s.is_empty());
    }

    /// 各工作区的临时成员，按配置里的次序，只列有临时成员的工作区。
    pub(super) fn temporary_groups(&self) -> Vec<TemporaryGroup> {
        if self.adoption.members.is_empty() {
            return Vec::new();
        }
        let windows = self.controller.enumerate();
        self.config
            .decks
            .iter()
            .filter_map(|deck| {
                let members = self.adoption.members_of(&deck.id);
                let list: Vec<TemporaryWindow> = windows
                    .iter()
                    .filter(|w| members.contains(&w.hwnd))
                    .map(|w| TemporaryWindow {
                        hwnd: w.hwnd,
                        title: w.title.clone(),
                        process: w.process.clone(),
                        path: w.path.clone(),
                        visible: w.visible && !self.tracked_anywhere(w.hwnd),
                    })
                    .collect();
                (!list.is_empty()).then(|| TemporaryGroup {
                    deck_id: deck.id.clone(),
                    windows: list,
                })
            })
            .collect()
    }
}
