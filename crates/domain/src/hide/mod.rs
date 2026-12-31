use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use zonedeck_common::matching::{
    IgnoreMode, WindowResolution, is_config_image, is_ignored, match_process_rule,
    resolve_window_rule,
};
use zonedeck_common::{Config, NO_TITLE, Setting, WhitelistRule, WindowInfo, WindowRule};

use crate::ports::{Effects, PauseTarget};
use crate::ports::{Placement, Restore, WindowManager};
use crate::recovery::{MuteRecord, ProcRecord, Snapshot};

/// 一条隐藏记录。`title` 仅供日志，进程路径与映像名还用于白名单判定。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub hwnd: i64,
    pub pid: u32,
    #[serde(default)]
    pub process_path: String,
    /// 映像名。路径查得到时可由它推出，查不到时（反作弊进程）只有这一项可用。
    #[serde(default)]
    pub process: String,
    #[serde(default)]
    pub title: String,
    /// 恢复时该怎么对待这个窗口，见 [`Restore`]。
    #[serde(default)]
    pub restore: Restore,
    /// 隐藏前的位置；藏着期间被挪动过的，恢复时照它摆回去。
    /// `None` 表示没取到（或是旧版恢复文件），此时只恢复显示形态、不动位置。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<Placement>,
}

impl Target {
    /// 只有句柄与 PID 的记录。
    pub fn bare(hwnd: i64, pid: u32) -> Self {
        Self {
            hwnd,
            pid,
            process_path: String::new(),
            process: String::new(),
            title: String::new(),
            restore: Restore::default(),
            placement: None,
        }
    }

    pub fn from_window(w: &WindowInfo) -> Self {
        Self {
            hwnd: w.hwnd,
            pid: w.pid,
            process_path: w.path.clone(),
            process: w.process.clone(),
            title: w.title.clone(),
            restore: Restore::default(),
            placement: None,
        }
    }

    /// 可执行文件名（如 `WeChat.exe`）；路径与映像名都为空时返回空串。
    pub fn process_name(&self) -> &str {
        if !self.process.is_empty() {
            return &self.process;
        }
        std::path::Path::new(&self.process_path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
    }

    /// 日志用的一行摘要：`进程名(hwnd=…, pid=…)`，不含窗口标题。
    pub fn describe(&self) -> String {
        let process = match self.process_name() {
            "" => "未知进程",
            name => name,
        };
        format!("{process}(hwnd={}, pid={})", self.hwnd, self.pid)
    }
}

/// 一条窗口规则的解析结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleOutcome {
    Live,
    Reacquired,
    Missing,
    Regex(usize),
}

/// 隐藏目标的解析范围。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetMode {
    /// 规则命中的窗口，并按设置捎带前台窗口与配置窗口。
    Trigger,
    /// 只取规则命中的窗口，供切换工作区时收起当前工作区。
    RulesOnly,
}

/// 按 [`TargetMode::Trigger`] 解析隐藏目标，见 [`resolve_targets_with`]。
pub fn resolve_targets(
    config: &mut Config,
    windows: &[WindowInfo],
    foreground: i64,
) -> (Vec<Target>, Vec<RuleOutcome>) {
    resolve_targets_with(config, windows, foreground, TargetMode::Trigger)
}

/// 依据窗口/进程规则解析出要隐藏的目标句柄集合，并对精确规则做追溯回填。
/// 返回值 `outcomes` 与 `config.window_rules` 一一对应。
pub fn resolve_targets_with(
    config: &mut Config,
    windows: &[WindowInfo],
    foreground: i64,
    mode: TargetMode,
) -> (Vec<Target>, Vec<RuleOutcome>) {
    let mut result: Vec<Target> = Vec::new();
    let mut outcomes: Vec<RuleOutcome> = Vec::with_capacity(config.window_rules.len());

    for rule in &mut config.window_rules {
        let outcome = match resolve_window_rule(rule, windows) {
            WindowResolution::Live(w) => {
                rule.title = w.title.clone();
                result.push(Target::from_window(w));
                RuleOutcome::Live
            }
            WindowResolution::Reacquired(w) => {
                rule.hwnd = w.hwnd;
                rule.pid = w.pid;
                rule.title = w.title.clone();
                result.push(Target::from_window(w));
                RuleOutcome::Reacquired
            }
            WindowResolution::Missing => RuleOutcome::Missing,
            WindowResolution::Regex(hits) => {
                for w in &hits {
                    result.push(Target::from_window(w));
                }
                RuleOutcome::Regex(hits.len())
            }
        };
        outcomes.push(outcome);
    }

    for rule in &config.process_rules {
        for w in match_process_rule(rule, windows) {
            result.push(Target::from_window(w));
        }
    }

    if mode == TargetMode::Trigger && config.setting.hide_current && foreground != 0 {
        // 枚举不到的前台窗口（如附属窗口）只带句柄，PID 由 plan_hide 补查。
        match windows.iter().find(|w| w.hwnd == foreground) {
            Some(w) => result.push(Target::from_window(w)),
            None => result.push(Target::bare(foreground, 0)),
        }
    }

    // 配置窗口是否随隐藏由 `hide_config_after_hide` 决定，规则与前台捎带到的一律剔除。
    result.retain(|t| !is_config_target(t, windows));

    // 只纳入此刻可见的配置窗口。
    if mode == TargetMode::Trigger && config.setting.hide_config_after_hide {
        for w in windows
            .iter()
            .filter(|w| w.visible && is_config_image(&w.process))
        {
            result.push(Target::from_window(w));
        }
    }

    let mut seen = HashSet::new();
    result.retain(|t| seen.insert(t.hwnd));
    // 「忽略隐藏」只打 Skip 标记、不移除。只带句柄的目标身份未知，
    // 由 `plan_hide` 补查路径后再判一次。
    for t in &mut result {
        if is_ignored(
            config.whitelist(),
            &t.process_path,
            t.process_name(),
            IgnoreMode::Hide,
        ) {
            t.restore = Restore::Skip;
        }
    }
    (result, outcomes)
}

/// 前台窗口对应的隐藏目标；只接受出现在枚举结果里且当前可见的顶层窗口。
pub fn foreground_target(windows: &[WindowInfo], foreground: i64) -> Option<Target> {
    if foreground == 0 {
        return None;
    }
    windows
        .iter()
        .find(|w| w.hwnd == foreground && w.visible)
        .map(Target::from_window)
}

/// 隐藏这一轮之后不会再有窗口留在桌面上的进程 PID 集合，冻结与静音共用这道门槛。
/// 仅当某进程的全部可见窗口都会被本程序藏起来（或它压根没有可见窗口）时才纳入。
pub fn dormant_pids(targets: &[Target], windows: &[WindowInfo]) -> Vec<u32> {
    // 只算会被本程序藏起来的窗口。
    let hidden: HashSet<i64> = targets
        .iter()
        .filter(|t| t.restore != Restore::Skip)
        .map(|t| t.hwnd)
        .collect();
    let mut pids: Vec<u32> = targets
        .iter()
        .map(|t| t.pid)
        .filter(|pid| *pid != 0)
        .collect();
    pids.sort_unstable();
    pids.dedup();

    pids.retain(|pid| {
        // all() 对空集恒为真，可见窗口一个不剩的进程同样纳入。
        windows
            .iter()
            .filter(|w| w.pid == *pid && w.visible)
            .all(|w| hidden.contains(&w.hwnd))
    });
    pids
}

/// 把一组根 PID 展开为「根 ∪ 全部后代」；`edges` 为 `(pid, 父 pid)`。
/// 可处理环与自指。返回排序去重后的列表。
pub fn expand_descendants(roots: &[u32], edges: &[(u32, u32)]) -> Vec<u32> {
    use std::collections::VecDeque;

    let mut children: std::collections::HashMap<u32, Vec<u32>> = std::collections::HashMap::new();
    for &(pid, ppid) in edges {
        if pid != ppid {
            children.entry(ppid).or_default().push(pid);
        }
    }

    let mut visited: HashSet<u32> = HashSet::new();
    let mut queue: VecDeque<u32> = VecDeque::new();
    for &r in roots {
        if r != 0 && visited.insert(r) {
            queue.push_back(r);
        }
    }
    while let Some(pid) = queue.pop_front() {
        if let Some(kids) = children.get(&pid) {
            for &kid in kids {
                if kid != 0 && visited.insert(kid) {
                    queue.push_back(kid);
                }
            }
        }
    }

    let mut out: Vec<u32> = visited.into_iter().collect();
    out.sort_unstable();
    out
}

/// 把一组根 PID 扩展为「与它们映像名相同的全部进程」，不看亲缘关系。
/// `names` 为 `pid → 映像名`，按小写比对；查不到名字的根 PID 保留。
/// 返回排序去重后的列表。
pub fn expand_same_image(
    roots: &[u32],
    names: &std::collections::HashMap<u32, String>,
) -> Vec<u32> {
    let wanted: HashSet<String> = roots
        .iter()
        .filter_map(|pid| names.get(pid))
        .map(|name| name.to_ascii_lowercase())
        .collect();

    let mut out: Vec<u32> = names
        .iter()
        .filter(|(_, name)| wanted.contains(&name.to_ascii_lowercase()))
        .map(|(pid, _)| *pid)
        .collect();
    out.extend(roots.iter().copied());
    out.retain(|pid| *pid != 0);
    out.sort_unstable();
    out.dedup();
    out
}

/// 按白名单剔除不该冻结的 PID。
///
/// `names` 为 `pid → 映像名`，`paths` 为 `pid → 完整路径`（调用方按需填）。
/// 查不到名字的 PID 一律保留。须在范围展开
/// （[`expand_descendants`] / [`expand_same_image`]）之后调用。
pub fn filter_freeze_whitelist(
    pids: Vec<u32>,
    names: &std::collections::HashMap<u32, String>,
    paths: &std::collections::HashMap<u32, String>,
    whitelist: &[WhitelistRule],
) -> Vec<u32> {
    let mut pids = pids;
    pids.retain(|pid| {
        let name = names.get(pid).map(String::as_str).unwrap_or_default();
        let path = paths.get(pid).map(String::as_str).unwrap_or_default();
        !is_ignored(whitelist, path, name, IgnoreMode::Freeze)
    });
    pids
}

/// 一次隐藏的执行计划：由 [`HideController::plan_hide`] 算出、
/// [`HideController::commit_hide`] 原样执行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HidePlan {
    /// 本次新增的隐藏目标；带 [`Restore::Skip`] 的不改动可见性，但副作用照常施加。
    pub fresh: Vec<Target>,
    /// 本次新增的静音进程。
    pub mute: Vec<MuteRecord>,
    /// 本次新增的冻结进程。
    pub freeze: Vec<ProcRecord>,
    /// 本次新增的效率模式进程。与冻结相互独立，两份名单可以不重合。
    pub efficiency: Vec<ProcRecord>,
    /// 本次要暂停媒体播放的目标；空表示不暂停。
    pub pause: Vec<PauseTarget>,
    /// 恢复时要不要把这些目标的媒体续播。隐藏那一刻就定下，
    /// 中途改设置不影响这一轮——恢复须还原隐藏时的意图。
    pub resume_media: bool,
    /// 本轮冻结方式；首轮跟随设置，之后沿用。
    pub enhanced: bool,
    /// 冻结后是否清空这些进程的工作集。
    pub trim: bool,
}

impl HidePlan {
    /// 真正从桌面上藏起来的窗口数。带 [`Restore::Skip`] 的本来就看不见（或被白名单
    /// 声明忽略隐藏），只为记账留着，不算；整个程序的规则会带上一大批这样的窗口。
    pub fn hidden_count(&self) -> usize {
        self.fresh
            .iter()
            .filter(|t| t.restore != Restore::Skip)
            .count()
    }

    /// 这次隐藏有没有实际效果，口径同 [`DormantState::is_hiding`]。
    pub fn has_effect(&self) -> bool {
        self.hidden_count() > 0
            || !self.mute.is_empty()
            || !self.freeze.is_empty()
            || !self.efficiency.is_empty()
    }
}

/// 收集一个暂停目标；PID 已经在列表里就跳过。
fn push_pause(list: &mut Vec<PauseTarget>, pid: u32, path: &str) {
    if pid == 0 || list.iter().any(|t| t.pid == pid) {
        return;
    }
    list.push(PauseTarget {
        pid,
        path: path.to_string(),
    });
}

/// [`HideController::show`] 的执行结果。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ShowOutcome {
    /// 实际恢复显示的窗口数。
    pub shown: usize,
    /// 因句柄失效或已被其他窗口复用而跳过的记录数。
    pub stale: usize,
    /// 句柄失效后按「进程路径 + 标题」重新找回并显示的窗口数。
    pub refound: usize,
    /// 带 [`Restore::Skip`]、因而不予显示的记录数。
    pub skipped: usize,
    /// 隐藏期间被别的东西改回可见、因而不再由本程序摆布的窗口数。
    pub foreign: usize,
}

/// 目标是不是 ZoneDeck 的配置窗口。
///
/// 只带句柄的目标（枚举不到的前台窗口）身份未知，回窗口表里按句柄补查一次。
fn is_config_target(t: &Target, windows: &[WindowInfo]) -> bool {
    if is_config_image(t.process_name()) {
        return true;
    }
    windows
        .iter()
        .find(|w| w.hwnd == t.hwnd)
        .is_some_and(|w| is_config_image(&w.process))
}

/// 窗口是不是还停在我们放下它时的样子。
///
/// 判据是「屏幕上仍看不见」：正常隐藏的窗口不可见；被压成最小化继续跟踪的
/// （`parked`）虽然 `IsWindowVisible` 为真，但屏幕上同样看不见，也算数。
/// 反之即隐藏期间被别的东西改动过——用户手动恢复、程序自我显示、别的工具插手。
fn still_where_we_left_it<W: WindowManager>(wm: &W, parked: &HashSet<i64>, t: &Target) -> bool {
    !wm.is_visible(t.hwnd)
        || (parked.contains(&t.hwnd) && wm.restore_mode(t.hwnd) == Restore::Minimized)
}

/// 藏着期间被挪动过的窗口摆回记录的位置；须在显示之前调用，否则会看到窗口跳一下。
///
/// 没挪动过的一律不碰：贴靠与最大化的窗口实际不在普通形态的位置上，照记录重摆一次
/// 反而会把它们搬走，副屏上的可能就此跑到主屏。
fn put_back_if_moved<W: WindowManager>(wm: &W, t: &Target) {
    let Some(recorded) = t.placement else {
        return;
    };
    if wm
        .placement(t.hwnd)
        .is_some_and(|now| now.same_spot(&recorded))
    {
        return;
    }
    wm.set_placement(t.hwnd, recorded);
}

/// [`HideController::adopt_from`] 的执行结果。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AdoptOutcome {
    /// 核对无误、继续藏着的窗口数。
    pub kept: usize,
    /// 与记录对不上的窗口数：窗口没了、句柄被复用、换了进程，或已经被显示出来。
    pub mismatched: usize,
    /// 一个窗口都没接管成功时，顺带解除的进程副作用项数。
    pub released: usize,
}

/// 把标题变化同步进句柄匹配的精确窗口规则（仅内存，随下次配置保存落盘）。
/// `NO_TITLE` 不参与同步。返回是否有规则被更新。
pub fn sync_rule_titles(rules: &mut [WindowRule], hwnd: i64, title: &str) -> bool {
    if title == NO_TITLE {
        return false;
    }
    let mut changed = false;
    for rule in rules
        .iter_mut()
        .filter(|r| r.regex.is_none() && r.hwnd == hwnd && r.title != title)
    {
        rule.title = title.to_string();
        changed = true;
    }
    changed
}

/// 隐藏后允许升级压制自我显示窗口的宽限期；超过它的外部显示视为真恢复。
const REHIDE_GRACE: Duration = Duration::from_secs(3);

/// [`HideController::on_external_show`] 的处理结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalShow {
    /// 不在隐藏记录里，与我们无关。
    NotTracked,
    /// 窗口以最小化形态现身，屏幕上仍不可见；继续跟踪。
    KeptMinimized,
    /// 显示过一下，处理时又看不见了；继续跟踪。
    StillHidden,
    /// 宽限期内被自我显示，已升级为「最小化 + 隐藏」再压一次。
    Rehidden,
    /// 视为被外部真恢复，已放弃跟踪。
    Released,
}

/// 两个映像路径是否同一个程序；有一边查不到就不算。
fn same_image(a: &str, b: &str) -> bool {
    !a.is_empty() && a.to_lowercase() == b.to_lowercase()
}

/// 记录里有这个窗口，且它不是本来就不可见或声明忽略隐藏的。
fn took_off_desktop(hidden: &[Target], hwnd: i64) -> bool {
    hidden
        .iter()
        .any(|t| t.hwnd == hwnd && t.restore != Restore::Skip)
}

/// 一个工作区休眠期间寄存的全部记录：隐藏 / 冻结 / 静音 / 效率模式，
/// 外加本轮暂停过的媒体。切回该工作区时原样装回，见 [`HideController::detach`]。
///
/// 宽限期计时与「压成最小化」标记也随记录一起寄存：工作区刚被切走时程序自我显示，
/// 照样按 [`HideController::on_external_show`] 的规矩压回去。
#[derive(Debug, Default)]
pub struct DormantState {
    snapshot: Snapshot,
    paused: Vec<PauseTarget>,
    resume_media: bool,
    recent_hides: HashMap<i64, Instant>,
    parked: HashSet<i64>,
}

impl DormantState {
    /// 没有任何需要恢复的内容。
    pub fn is_empty(&self) -> bool {
        self.snapshot.is_empty() && self.paused.is_empty()
    }

    /// 这份记录是否真藏着东西：口径同 [`HideController::is_hidden`]——
    /// 至少藏起了一个窗口，或有进程被冻结 / 静音 / 降到效率模式。
    /// 只剩 [`Restore::Skip`] 记录（本来就不可见、或白名单声明忽略隐藏的窗口）的不算。
    pub fn is_hiding(&self) -> bool {
        self.snapshot
            .hidden
            .iter()
            .any(|t| t.restore != Restore::Skip)
            || !self.snapshot.frozen.is_empty()
            || !self.snapshot.muted.is_empty()
            || !self.snapshot.efficiency.is_empty()
    }

    /// 这份寄存记录里有没有这个窗口。
    pub fn tracks_window(&self, hwnd: i64) -> bool {
        self.snapshot.hidden.iter().any(|t| t.hwnd == hwnd)
    }

    /// 这个窗口是否真由隐藏从桌面上拿走，口径同 [`HidePlan::hidden_count`]。
    pub fn took_off_desktop(&self, hwnd: i64) -> bool {
        took_off_desktop(&self.snapshot.hidden, hwnd)
    }

    /// 寄存着的隐藏、冻结、静音与效率模式记录。
    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    /// 这份记录里藏着的窗口句柄。
    pub fn hidden_hwnds(&self) -> Vec<i64> {
        self.snapshot.hidden.iter().map(|t| t.hwnd).collect()
    }

    /// 同 [`Self::hidden_hwnds`]，但只列真被本程序藏起来的（不含 [`Restore::Skip`]）。
    pub fn hiding_hwnds(&self) -> Vec<i64> {
        hiding_hwnds(&self.snapshot.hidden)
    }

    /// 把另一份寄存记录并进来，窗口与进程都不动。
    /// 供窗口组用：恢复某一组时，也属于另一个仍隐藏着的窗口组的窗口转交给它继续藏着。
    pub fn absorb(&mut self, other: DormantState) {
        self.snapshot.merge(other.snapshot);
        self.paused.extend(other.paused);
        self.resume_media |= other.resume_media;
        self.recent_hides.extend(other.recent_hides);
        self.parked.extend(other.parked);
    }

    /// 摘出指定窗口，连同只剩这些窗口在用的进程的冻结、静音、效率模式与暂停记录，
    /// 作为一份新的寄存记录返回；窗口与进程都不动。
    /// 同一进程还有别的窗口留在本记录里时，进程记录留下，随本记录一起恢复。
    pub fn split_off(&mut self, hwnds: &[i64]) -> DormantState {
        let (taken, kept): (Vec<Target>, Vec<Target>) = std::mem::take(&mut self.snapshot.hidden)
            .into_iter()
            .partition(|t| hwnds.contains(&t.hwnd));
        self.snapshot.hidden = kept;
        let still_used: HashSet<u32> = self.snapshot.hidden.iter().map(|t| t.pid).collect();
        let moving: HashSet<u32> = taken
            .iter()
            .map(|t| t.pid)
            .filter(|pid| *pid != 0 && !still_used.contains(pid))
            .collect();
        let take_procs = |records: &mut Vec<ProcRecord>| {
            let (out, keep): (Vec<_>, Vec<_>) = std::mem::take(records)
                .into_iter()
                .partition(|r| moving.contains(&r.pid));
            *records = keep;
            out
        };
        let frozen = take_procs(&mut self.snapshot.frozen);
        let efficiency = take_procs(&mut self.snapshot.efficiency);
        let (muted, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.snapshot.muted)
            .into_iter()
            .partition(|r| moving.contains(&r.pid));
        self.snapshot.muted = keep;
        let (paused, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.paused)
            .into_iter()
            .partition(|p| moving.contains(&p.pid));
        self.paused = keep;
        let recent_hides = taken
            .iter()
            .filter_map(|t| self.recent_hides.remove(&t.hwnd).map(|at| (t.hwnd, at)))
            .collect();
        let parked = taken
            .iter()
            .filter(|t| self.parked.remove(&t.hwnd))
            .map(|t| t.hwnd)
            .collect();
        DormantState {
            snapshot: Snapshot {
                hidden: taken,
                frozen,
                muted,
                efficiency,
                enhanced: self.snapshot.enhanced,
            },
            paused,
            resume_media: self.resume_media,
            recent_hides,
            parked,
        }
    }
}

/// 记录里真被本程序藏起来的窗口。
fn hiding_hwnds(hidden: &[Target]) -> Vec<i64> {
    hidden
        .iter()
        .filter(|t| t.restore != Restore::Skip)
        .map(|t| t.hwnd)
        .collect()
}

pub struct HideController<W: WindowManager, E: Effects> {
    wm: W,
    effects: E,
    hidden: Vec<Target>,
    frozen: Vec<ProcRecord>,
    muted: Vec<MuteRecord>,
    /// 本轮暂停过媒体的目标，连同当时定下的续播意图。
    paused: Vec<PauseTarget>,
    resume_media: bool,
    efficiency: Vec<ProcRecord>,
    used_enhanced: bool,
    /// 各窗口最近一次被本程序隐藏的时刻，界定升级压制的宽限期。运行期状态，不落盘。
    recent_hides: HashMap<i64, Instant>,
    /// 已压成（或自行停在）最小化、继续跟踪的窗口。带此标记的窗口即使可见也不算被外部恢复。
    parked: HashSet<i64>,
}

impl<W: WindowManager, E: Effects> HideController<W, E> {
    pub fn new(wm: W, effects: E) -> Self {
        Self {
            wm,
            effects,
            hidden: Vec::new(),
            frozen: Vec::new(),
            muted: Vec::new(),
            paused: Vec::new(),
            resume_media: false,
            efficiency: Vec::new(),
            used_enhanced: false,
            recent_hides: HashMap::new(),
            parked: HashSet::new(),
        }
    }

    /// 是否处于隐藏状态：至少藏起了一个窗口，或有进程被冻结 / 静音 / 降到效率模式。
    /// 带 [`Restore::Skip`] 的记录本程序没动过它的可见性，只为记账留着，不算数。
    pub fn is_hidden(&self) -> bool {
        self.hidden.iter().any(|t| t.restore != Restore::Skip)
            || !self.frozen.is_empty()
            || !self.muted.is_empty()
            || !self.efficiency.is_empty()
    }

    /// 是否还留着隐藏记录（含 [`Restore::Skip`]）。判断这一轮隐藏跑过没有用它，
    /// 而非 [`Self::is_hidden`]。
    pub fn tracks_any(&self) -> bool {
        !self.hidden.is_empty()
    }

    pub fn hidden_count(&self) -> usize {
        self.hidden.len()
    }

    pub fn enumerate(&self) -> Vec<WindowInfo> {
        self.wm.enumerate()
    }

    pub fn foreground(&self) -> i64 {
        self.wm.foreground()
    }

    pub fn window_title(&self, hwnd: i64) -> String {
        self.wm.window_title(hwnd)
    }

    pub fn tracks_window(&self, hwnd: i64) -> bool {
        self.hidden.iter().any(|t| t.hwnd == hwnd)
    }

    /// 这个窗口是否真由隐藏从桌面上拿走，口径同 [`HidePlan::hidden_count`]。
    pub fn took_off_desktop(&self, hwnd: i64) -> bool {
        took_off_desktop(&self.hidden, hwnd)
    }

    /// 移除句柄对应的隐藏记录，返回是否有记录被移除。
    fn forget_window(&mut self, hwnd: i64) -> bool {
        let before = self.hidden.len();
        self.hidden.retain(|t| t.hwnd != hwnd);
        self.recent_hides.remove(&hwnd);
        self.parked.remove(&hwnd);
        self.hidden.len() != before
    }

    /// 处理隐藏记录里的窗口被外部重新显示。
    ///
    /// 部分悬浮窗（桌面歌词等）被 `SW_HIDE` 后会在毫秒级自我显示。宽限期内升级为
    /// 「最小化 + 隐藏」再压一次：这类窗口通常只 `SW_SHOW` 不还原，最小化后便在
    /// 屏幕上保持不可见。升级后仍被还原、或超出宽限期的，视为真被外部恢复，放弃跟踪，
    /// 它的进程随之解冻、取消静音，见 [`Self::lift_effects`]。
    ///
    /// `muted_elsewhere` 是其他隐藏记录（别的工作区、窗口组）里静音着的映像路径
    /// （见 [`Self::live_muted_paths`]），
    /// 不得因为这个窗口回来就让它们出声。
    pub fn on_external_show(&mut self, hwnd: i64, muted_elsewhere: &[String]) -> ExternalShow {
        if !self.tracks_window(hwnd) {
            return ExternalShow::NotTracked;
        }
        if self.wm.restore_mode(hwnd) == Restore::Minimized {
            // 最小化形态的「显示」屏幕上看不见；SW_RESTORE 可回到最小化前的形态。
            if let Some(t) = self.hidden.iter_mut().find(|t| t.hwnd == hwnd)
                && t.restore == Restore::Show
            {
                t.restore = Restore::Normal;
            }
            self.parked.insert(hwnd);
            return ExternalShow::KeptMinimized;
        }
        if !self.parked.contains(&hwnd)
            && self
                .recent_hides
                .get(&hwnd)
                .is_some_and(|at| at.elapsed() < REHIDE_GRACE)
        {
            // 此刻窗口可见且非最小化，形态可信，记下供恢复。
            let shape = self.wm.restore_mode(hwnd);
            if let Some(t) = self.hidden.iter_mut().find(|t| t.hwnd == hwnd)
                && t.restore != Restore::Skip
            {
                t.restore = shape;
            }
            self.parked.insert(hwnd);
            self.wm.minimize(hwnd);
            self.wm.hide(hwnd);
            return ExternalShow::Rehidden;
        }
        // 事件是异步送达的：显示一下又藏了回去的，此刻并没有回来，记录留着。
        if !self.wm.is_visible(hwnd) {
            return ExternalShow::StillHidden;
        }
        let back = self.hidden.iter().find(|t| t.hwnd == hwnd).cloned();
        self.forget_window(hwnd);
        if let Some(t) = back {
            self.lift_effects(t.pid, &t.process_path, muted_elsewhere);
        }
        ExternalShow::Released
    }

    /// 隐藏记录里的窗口已销毁：移出记录，返回是否有记录被移除。
    ///
    /// 它可能是这个程序最后一个藏着的窗口，而程序另有窗口早已回到桌面、只因它还藏着才没恢复
    /// 声音；这时一并撤销。桌面上没有窗口的（退到托盘了）照旧。`muted_elsewhere` 见
    /// [`Self::on_external_show`]。
    pub fn on_window_destroyed(&mut self, hwnd: i64, muted_elsewhere: &[String]) -> bool {
        let Some(gone) = self.hidden.iter().find(|t| t.hwnd == hwnd).cloned() else {
            return false;
        };
        self.forget_window(hwnd);
        if self.frozen.is_empty() && self.muted.is_empty() && self.efficiency.is_empty() {
            return true;
        }
        let on_desktop = self.wm.enumerate().iter().any(|w| {
            w.visible
                && !self.tracks_window(w.hwnd)
                && (w.pid == gone.pid || same_image(&w.path, &gone.process_path))
        });
        if on_desktop {
            self.lift_effects(gone.pid, &gone.process_path, muted_elsewhere);
        }
        true
    }

    /// 进程 `pid`（映像 `image`）的窗口回到桌面、已移出记录之后，撤销它身上的冻结、静音与
    /// 效率模式。不撤的话窗口回来了却仍没有声音，而且 [`Self::is_hidden`] 一直为真，
    /// 用户下一次按切换键只会得到一次空显示。
    ///
    /// 它还有别的窗口藏着时不撤。同一程序里没有窗口藏着的其他进程随它一起撤。
    /// 作用范围展开带上的子进程没有窗口记录，分不清归谁，等记录里再没有别的程序
    /// 需要保持隐藏时一并撤掉。
    fn lift_effects(&mut self, pid: u32, image: &str, muted_elsewhere: &[String]) {
        let hiding: HashSet<u32> = self
            .hidden
            .iter()
            .filter(|t| t.restore != Restore::Skip)
            .map(|t| t.pid)
            .collect();
        if pid == 0 || hiding.contains(&pid) {
            return;
        }
        let kin: HashSet<u32> = self
            .hidden
            .iter()
            .map(|t| (t.pid, &t.process_path))
            .chain(self.muted.iter().map(|r| (r.pid, &r.path)))
            .filter(|(p, path)| !hiding.contains(p) && same_image(path, image))
            .map(|(p, _)| p)
            .chain([pid])
            .collect();
        let affected: HashSet<u32> = self
            .frozen
            .iter()
            .chain(&self.efficiency)
            .map(|r| r.pid)
            .chain(self.muted.iter().map(|r| r.pid))
            .collect();
        // 静音从不展开作用范围，每条都知道归谁：别的程序的一律留着，进程已退出的除外。
        let kept_muted: HashSet<u32> = self
            .muted
            .iter()
            .filter(|r| !kin.contains(&r.pid) && self.same_process(r.pid, r.created_at))
            .map(|r| r.pid)
            .collect();
        // 只剩不可见窗口、或窗口已全关掉只留托盘的程序（播放器等）同样在藏着。
        let others_remain = !kept_muted.is_empty()
            || self.hidden.iter().any(|t| {
                !kin.contains(&t.pid) && (hiding.contains(&t.pid) || affected.contains(&t.pid))
            });
        let lifts = |p: u32| kin.contains(&p) || !others_remain;

        let (thaw, keep): (Vec<ProcRecord>, Vec<ProcRecord>) = std::mem::take(&mut self.frozen)
            .into_iter()
            .partition(|r| lifts(r.pid));
        self.frozen = keep;
        for r in &thaw {
            if self.proc_alive(r) {
                self.effects.resume(r.pid, self.used_enhanced);
            }
        }
        let (unmute, keep): (Vec<MuteRecord>, Vec<MuteRecord>) = std::mem::take(&mut self.muted)
            .into_iter()
            .partition(|r| !kept_muted.contains(&r.pid));
        self.muted = keep;
        for r in &unmute {
            // 静音按映像生效：同一程序还有别的实例藏着时，取消一个就全都出声了。
            // 只销掉这条记录，等那个实例恢复时一并取消。
            let shared = self
                .muted
                .iter()
                .map(|m| &m.path)
                .chain(muted_elsewhere)
                .any(|path| same_image(path, &r.path));
            if !shared {
                self.effects.unmute(r.pid, &r.path);
            }
        }
        // 排在解冻之后：先让进程跑起来，再把它的调度待遇还回去。
        let (restore_eco, keep): (Vec<ProcRecord>, Vec<ProcRecord>) =
            std::mem::take(&mut self.efficiency)
                .into_iter()
                .partition(|r| lifts(r.pid));
        self.efficiency = keep;
        for r in &restore_eco {
            if self.proc_alive(r) {
                self.effects.clear_efficiency(r.pid);
            }
        }
        // 用户已经自己接手了这个窗口，日后恢复别的窗口时不该再替它按播放。
        self.paused.retain(|p| !lifts(p.pid));
    }

    /// 同步隐藏记录里的窗口标题；`NO_TITLE` 不参与。返回是否有记录被更新。
    pub fn update_title(&mut self, hwnd: i64, title: &str) -> bool {
        if title == NO_TITLE {
            return false;
        }
        let mut changed = false;
        for t in self
            .hidden
            .iter_mut()
            .filter(|t| t.hwnd == hwnd && t.title != title)
        {
            t.title = title.to_string();
            changed = true;
        }
        changed
    }

    /// 把一个目标加工成可执行的隐藏记录：已在记录里 / 本轮重复 / 句柄失效的返回
    /// `None`，其余补齐身份，定下白名单判定与 [`Restore`]。
    fn prepare_target(
        &self,
        t: &Target,
        known: &HashSet<i64>,
        fresh: &[Target],
        setting: &Setting,
        whitelist: &[WhitelistRule],
    ) -> Option<Target> {
        if known.contains(&t.hwnd)
            || fresh.iter().any(|f| f.hwnd == t.hwnd)
            || !self.wm.is_window(t.hwnd)
        {
            return None;
        }
        let mut t = t.clone();
        if t.pid == 0 {
            t.pid = self.wm.window_pid(t.hwnd);
            if t.pid == 0 {
                return None;
            }
        }
        // 枚举不到的窗口只带句柄，白名单判定前须先补上身份。
        if t.process_path.is_empty() && !whitelist.is_empty() {
            t.process_path = self.wm.process_path(t.pid);
        }
        if t.process.is_empty() && t.process_path.is_empty() {
            t.process = self.wm.process_name(t.pid);
        }
        if is_ignored(
            whitelist,
            &t.process_path,
            t.process_name(),
            IgnoreMode::Hide,
        ) {
            t.restore = Restore::Skip;
        }
        // 已判定为 Skip 的不再改写。
        if t.restore != Restore::Skip {
            t.restore = if !self.wm.is_visible(t.hwnd) {
                Restore::Skip
            } else if setting.minimize_before_hide {
                self.wm.restore_mode(t.hwnd)
            } else {
                Restore::Show
            };
            // 位置要在动它之前取，最小化之后就取不到实际外框了。
            if t.restore != Restore::Skip && t.placement.is_none() {
                t.placement = self.wm.placement(t.hwnd);
            }
        }
        Some(t)
    }

    /// 计算一次隐藏的执行计划，不做任何窗口 / 副作用动作；顺带剪枝与 PID 补查。
    ///
    /// `freeze_pids` 须由调用方按作用范围展开并过好白名单（见
    /// [`filter_freeze_whitelist`]）；`mute_pids` 是未经展开的 [`dormant_pids`] 结果。
    /// 隐藏与静音的白名单过滤在此处完成，每个目标的 [`Restore`] 也在这里定下。
    ///
    /// 隐藏是累加的，`show` 时一并恢复。已在隐藏 / 静音 / 冻结集内的目标会被跳过。
    pub fn plan_hide(
        &mut self,
        setting: &Setting,
        targets: &[Target],
        freeze_pids: &[u32],
        efficiency_pids: &[u32],
        mute_pids: &[u32],
        whitelist: &[WhitelistRule],
    ) -> HidePlan {
        self.prune_stale();
        let known: HashSet<i64> = self.hidden.iter().map(|t| t.hwnd).collect();

        let mut fresh: Vec<Target> = Vec::new();
        for t in targets {
            if let Some(t) = self.prepare_target(t, &known, &fresh, setting, whitelist) {
                fresh.push(t);
            }
        }

        // 附属窗口（浮动工具栏、对话框等）不随宿主的 SW_HIDE 一起消失，会独自留在
        // 屏幕上，得跟着宿主一并藏起来。它们多半没有标题，指望规则匹配是够不着的。
        let hosts: Vec<i64> = fresh
            .iter()
            .filter(|t| t.restore != Restore::Skip)
            .map(|t| t.hwnd)
            .collect();
        for hwnd in self.wm.owned_windows(&hosts) {
            let owned = Target::bare(hwnd, 0);
            if let Some(t) = self.prepare_target(&owned, &known, &fresh, setting, whitelist) {
                fresh.push(t);
            }
        }

        let mut mute: Vec<MuteRecord> = Vec::new();
        if setting.mute_after_hide {
            for t in fresh.iter().filter(|t| mute_pids.contains(&t.pid)) {
                if !self.muted.iter().any(|r| r.pid == t.pid)
                    && !mute.iter().any(|r| r.pid == t.pid)
                    && !is_ignored(
                        whitelist,
                        &t.process_path,
                        t.process_name(),
                        IgnoreMode::Mute,
                    )
                {
                    mute.push(self.mute_record(t));
                }
            }
        }

        let mut freeze: Vec<ProcRecord> = Vec::new();
        if setting.freeze_after_hide {
            for pid in freeze_pids {
                if *pid != 0
                    && !self.frozen.iter().any(|r| r.pid == *pid)
                    && !freeze.iter().any(|r| r.pid == *pid)
                {
                    freeze.push(self.proc_record(*pid));
                }
            }
        }

        let mut efficiency: Vec<ProcRecord> = Vec::new();
        if setting.efficiency_after_hide {
            for pid in efficiency_pids {
                if *pid != 0
                    && !self.efficiency.iter().any(|r| r.pid == *pid)
                    && !efficiency.iter().any(|r| r.pid == *pid)
                {
                    efficiency.push(self.proc_record(*pid));
                }
            }
        }

        let mut pause: Vec<PauseTarget> = Vec::new();
        if setting.send_before_hide {
            for t in fresh.iter().filter(|t| t.restore != Restore::Skip) {
                let path = self.target_path(t);
                push_pause(&mut pause, t.pid, &path);
            }
            // 窗口原本就不可见、这一轮只做冻结的目标同样要停：进程一挂起，
            // 声音就卡在最后一帧了。
            for r in &freeze {
                let path = self.wm.process_path(r.pid);
                push_pause(&mut pause, r.pid, &path);
            }
        }

        HidePlan {
            resume_media: setting.send_before_hide && setting.resume_media_after_show,
            pause,
            // 解冻方式必须与冻结时一致。
            enhanced: if self.frozen.is_empty() {
                setting.enhanced_freeze
            } else {
                self.used_enhanced
            },
            trim: setting.trim_memory_after_freeze,
            fresh,
            mute,
            freeze,
            efficiency,
        }
    }

    /// 执行计划：同步隐藏窗口（必要时先 `SW_SHOWMINNOACTIVE` 再 `SW_HIDE`），
    /// 副作用经 [`Effects`] 施加。生产实现为异步队列，入队顺序即执行顺序。
    pub fn commit_hide(&mut self, plan: HidePlan) {
        // 暂停须排在冻结之前：进程一旦挂起，就再也处理不了暂停命令。
        if !plan.pause.is_empty() {
            self.effects.pause_media(&plan.pause);
            self.resume_media = plan.resume_media;
            for t in &plan.pause {
                if !self.paused.iter().any(|p| p.pid == t.pid) {
                    self.paused.push(t.clone());
                }
            }
        }

        // 须赶在隐藏第一个窗口之前：藏掉一个，前台与焦点就可能变了。
        let foreground = self.wm.foreground();
        if plan
            .fresh
            .iter()
            .any(|t| t.hwnd == foreground && t.restore != Restore::Skip)
        {
            self.wm.release_held_keys(foreground);
        }

        for t in &plan.fresh {
            // 本程序没改过它的可见性，恢复时也不改。
            if t.restore == Restore::Skip {
                continue;
            }
            if t.restore.wants_minimize() {
                self.wm.minimize(t.hwnd);
            }
            self.wm.hide(t.hwnd);
            self.recent_hides.insert(t.hwnd, Instant::now());
            self.parked.remove(&t.hwnd);
        }

        for r in &plan.mute {
            self.effects.mute(r.pid, &r.path);
            self.muted.push(r.clone());
        }
        self.muted.sort_unstable_by_key(|r| r.pid);

        // 效率模式须排在冻结之前。
        for r in &plan.efficiency {
            self.effects.set_efficiency(r.pid);
            self.efficiency.push(*r);
        }
        self.efficiency.sort_unstable_by_key(|r| r.pid);

        self.used_enhanced = plan.enhanced;
        // 冻结前须等屏幕画完，整批只等一次。
        if !plan.freeze.is_empty() {
            self.effects.settle_before_freeze();
        }
        for r in &plan.freeze {
            self.effects.suspend(r.pid, plan.enhanced);
            // 清空工作集须排在挂起之后。
            if plan.trim {
                self.effects.trim_working_set(r.pid);
            }
            self.frozen.push(*r);
        }
        self.frozen.sort_unstable_by_key(|r| r.pid);

        self.hidden.extend(plan.fresh);
    }

    /// plan + commit 的便捷封装，不带白名单；供测试与不需要白名单的调用方使用。
    /// 静音门槛退化为「目标自己的 PID」，`power_pids` 同时用作冻结与效率模式的
    /// 候选集，实际施加哪一种由 `setting` 的两个开关决定。
    pub fn apply_hide(&mut self, setting: &Setting, targets: &[Target], power_pids: &[u32]) {
        let mute_pids: Vec<u32> = targets.iter().map(|t| t.pid).collect();
        let plan = self.plan_hide(setting, targets, power_pids, power_pids, &mute_pids, &[]);
        self.commit_hide(plan);
    }

    /// 剔除已不成立的隐藏记录：句柄失效、句柄被别的进程复用（PID 不符）、
    /// 或窗口已重新可见（被外部恢复显示或句柄复用）。
    /// 停在最小化的窗口（[`Self::parked`]）可见但屏幕上不可见，不算恢复。
    fn prune_stale(&mut self) {
        let wm = &self.wm;
        let parked = &self.parked;
        self.hidden.retain(|t| {
            wm.is_window(t.hwnd)
                && wm.window_pid(t.hwnd) == t.pid
                && still_where_we_left_it(wm, parked, t)
        });
        let alive: HashSet<i64> = self.hidden.iter().map(|t| t.hwnd).collect();
        self.recent_hides.retain(|hwnd, _| alive.contains(hwnd));
        self.parked.retain(|hwnd| alive.contains(hwnd));
    }

    /// 把最近隐藏时刻整体拨早，供测试模拟宽限期已过。
    #[cfg(test)]
    fn backdate_recent_hides(&mut self, by: Duration) {
        for at in self.recent_hides.values_mut() {
            *at = at.checked_sub(by).unwrap_or(*at);
        }
    }

    /// 记录进程身份；创建时刻查不到时记 0，恢复侧对 0 不做校验。
    fn proc_record(&self, pid: u32) -> ProcRecord {
        ProcRecord {
            pid,
            created_at: self.wm.process_start_time(pid),
        }
    }

    /// 目标的映像路径；记录里没带就现查一次。
    fn target_path(&self, t: &Target) -> String {
        if t.process_path.is_empty() {
            self.wm.process_path(t.pid)
        } else {
            t.process_path.clone()
        }
    }

    /// 记录静音目标的身份与映像路径；路径查不到时留空，那时只能按 PID 解除。
    fn mute_record(&self, t: &Target) -> MuteRecord {
        MuteRecord {
            pid: t.pid,
            created_at: self.wm.process_start_time(t.pid),
            path: self.target_path(t),
        }
    }

    /// 进程记录是否仍指向当初那个进程（PID 会被系统回收复用，须比对创建时刻）。
    fn proc_alive(&self, r: &ProcRecord) -> bool {
        self.same_process(r.pid, r.created_at)
    }

    fn same_process(&self, pid: u32, created_at: i64) -> bool {
        let now = self.wm.process_start_time(pid);
        now != 0 && (created_at == 0 || now == created_at)
    }

    /// 这些静音记录里，进程仍在运行的那些的映像路径。
    pub fn live_muted_paths(&self, muted: &[MuteRecord]) -> Vec<String> {
        muted
            .iter()
            .filter(|r| self.same_process(r.pid, r.created_at))
            .map(|r| r.path.clone())
            .collect()
    }

    /// 恢复全部隐藏窗口并撤销副作用；失效记录与 [`Restore::Skip`] 记录跳过，
    /// 分别计入 [`ShowOutcome`] 的 `stale` 与 `skipped`。
    pub fn show(&mut self) -> ShowOutcome {
        let mut outcome = ShowOutcome::default();

        let frozen = std::mem::take(&mut self.frozen);
        for r in &frozen {
            if self.proc_alive(r) {
                self.effects.resume(r.pid, self.used_enhanced);
            }
        }

        let hidden = std::mem::take(&mut self.hidden);
        self.recent_hides.clear();
        // 先取走再清：下面要靠它认出「压成最小化继续跟踪」的窗口，
        // 那些窗口可见但屏幕上看不见，不能算作被外部改动过。
        let parked = std::mem::take(&mut self.parked);
        let mut stale: Vec<&Target> = Vec::new();
        // 逆序恢复：隐藏记录按枚举顺序（Z 序由上到下）攒下，倒着显示等于自下而上
        // 逐个压上去，这一组窗口彼此的前后关系就回到了隐藏前的样子。
        for t in hidden.iter().rev() {
            // 本程序没动过它的可见性，恢复时也不得把它弹出来。
            if t.restore == Restore::Skip {
                outcome.skipped += 1;
                continue;
            }
            // 句柄仍存活且仍属于当初的进程才恢复，避免弹出复用同一句柄的无关窗口。
            if self.wm.is_window(t.hwnd) && (t.pid == 0 || self.wm.window_pid(t.hwnd) == t.pid) {
                // 藏着的这段时间里被别的东西改回可见了，说明这个窗口已经不归我们
                // 摆布——位置与形态都不再动它，免得跟用户或程序自己抢。
                if !still_where_we_left_it(&self.wm, &parked, t) {
                    outcome.foreign += 1;
                    continue;
                }
                put_back_if_moved(&self.wm, t);
                self.wm.restore(t.hwnd, t.restore);
                outcome.shown += 1;
            } else {
                outcome.stale += 1;
                stale.push(t);
            }
        }
        outcome.refound = self.refind_stale(&hidden, &stale);

        // 不做存活校验：静音波及的是同映像的全部会话，目标进程即使已经退出，
        // 同 exe 的其他会话仍得解除。误伤由会话级记账挡着，见 [`Effects::unmute`]。
        let muted = std::mem::take(&mut self.muted);
        for r in &muted {
            self.effects.unmute(r.pid, &r.path);
        }

        // 排在解冻之后：先让进程跑起来，再把它的调度待遇还回去。
        let efficiency = std::mem::take(&mut self.efficiency);
        for r in &efficiency {
            if self.proc_alive(r) {
                self.effects.clear_efficiency(r.pid);
            }
        }

        // 续播排在最末：挂起的进程收不到播放命令，得等它先跑起来。
        // 要不要续播看隐藏那一刻定下的意图，不看当前设置。
        let paused = std::mem::take(&mut self.paused);
        let resume = std::mem::replace(&mut self.resume_media, false);
        if !paused.is_empty() {
            if resume {
                self.effects.resume_media(&paused);
            } else {
                // 不续播就把记账丢掉，免得留到下一轮被误播。
                self.effects.forget_paused_media();
            }
        }
        outcome
    }

    /// 按「进程路径 + 标题」为失效记录找回窗口：只匹配当前不可见、且不在
    /// 本次隐藏集内的窗口，找到即恢复显示。返回找回数。
    fn refind_stale(&self, hidden: &[Target], stale: &[&Target]) -> usize {
        if stale
            .iter()
            .all(|t| t.process_path.is_empty() || t.title.is_empty() || t.title == NO_TITLE)
        {
            return 0;
        }
        let windows = self.wm.enumerate();
        let mut used: HashSet<i64> = hidden.iter().map(|t| t.hwnd).collect();
        let mut refound = 0;
        for t in stale {
            if t.process_path.is_empty() || t.title.is_empty() || t.title == NO_TITLE {
                continue;
            }
            if let Some(w) = windows.iter().find(|w| {
                !w.visible
                    && !used.contains(&w.hwnd)
                    && w.path == t.process_path
                    && w.title == t.title
            }) {
                used.insert(w.hwnd);
                self.wm.show(w.hwnd);
                refound += 1;
            }
        }
        refound
    }

    /// 释放指定进程的隐藏状态：显示窗口、解冻、取消静音，并从隐藏集移除。返回被释放的窗口数。
    pub fn release_pids(&mut self, pids: &[u32]) -> usize {
        if pids.is_empty() {
            return 0;
        }

        // 显示窗口前须先解冻。
        let (thaw, keep): (Vec<ProcRecord>, Vec<ProcRecord>) = self
            .frozen
            .iter()
            .copied()
            .partition(|r| pids.contains(&r.pid));
        for r in &thaw {
            if self.proc_alive(r) {
                self.effects.resume(r.pid, self.used_enhanced);
            }
        }
        self.frozen = keep;

        let (show, keep): (Vec<Target>, Vec<Target>) = self
            .hidden
            .iter()
            .cloned()
            .partition(|t| pids.contains(&t.pid));
        for t in &show {
            if t.restore != Restore::Skip && self.wm.is_window(t.hwnd) {
                self.wm.restore(t.hwnd, t.restore);
            }
            self.recent_hides.remove(&t.hwnd);
            self.parked.remove(&t.hwnd);
        }
        self.hidden = keep;

        let (unmute, keep): (Vec<MuteRecord>, Vec<MuteRecord>) = self
            .muted
            .iter()
            .cloned()
            .partition(|r| pids.contains(&r.pid));
        for r in &unmute {
            self.effects.unmute(r.pid, &r.path);
        }
        self.muted = keep;

        let (restore_eco, keep): (Vec<ProcRecord>, Vec<ProcRecord>) = self
            .efficiency
            .iter()
            .copied()
            .partition(|r| pids.contains(&r.pid));
        for r in &restore_eco {
            if self.proc_alive(r) {
                self.effects.clear_efficiency(r.pid);
            }
        }
        self.efficiency = keep;

        show.len()
    }

    /// 恢复显示指定句柄（窗口恢复工具经 IPC 调用）。在隐藏记录里的窗口按
    /// 整进程释放（连同解冻 / 取消静音）；不在记录里的句柄直接恢复显示。
    /// 返回从记录中释放的窗口数。
    pub fn release_windows(&mut self, hwnds: &[i64]) -> usize {
        let known: HashSet<i64> = self.hidden.iter().map(|t| t.hwnd).collect();
        let mut pids: Vec<u32> = self
            .hidden
            .iter()
            .filter(|t| hwnds.contains(&t.hwnd))
            .map(|t| t.pid)
            .collect();
        pids.sort_unstable();
        pids.dedup();
        let released = self.release_pids(&pids);
        for &hwnd in hwnds {
            if !known.contains(&hwnd) && self.wm.is_window(hwnd) {
                self.wm.show(hwnd);
            }
        }
        released
    }

    /// 摘下当前全部记录并清空控制器，屏幕上的窗口保持原样不动。
    ///
    /// 供切换工作区用：上一个工作区藏起来的东西整体挪进它自己的抽屉，
    /// 控制器随即腾空给下一个工作区用。与 [`Self::show`] 的区别是这里
    /// 一个窗口都不恢复、一个进程都不解冻。
    pub fn detach(&mut self) -> DormantState {
        let state = DormantState {
            snapshot: self.snapshot(),
            paused: std::mem::take(&mut self.paused),
            resume_media: self.resume_media,
            recent_hides: std::mem::take(&mut self.recent_hides),
            parked: std::mem::take(&mut self.parked),
        };
        self.hidden.clear();
        self.frozen.clear();
        self.muted.clear();
        self.efficiency.clear();
        self.used_enhanced = false;
        self.resume_media = false;
        state
    }

    /// 把 [`Self::detach`] 收起来的记录原样装回控制器，一个窗口都不恢复。
    /// 控制器此时应当是空的（刚 detach 过），否则当前记录会被顶掉。
    pub fn reattach(&mut self, state: DormantState) {
        self.paused = state.paused;
        self.resume_media = state.resume_media;
        self.hidden = state.snapshot.hidden;
        self.frozen = state.snapshot.frozen;
        self.muted = state.snapshot.muted;
        self.efficiency = state.snapshot.efficiency;
        self.used_enhanced = state.snapshot.enhanced;
        self.recent_hides = state.recent_hides;
        self.parked = state.parked;
    }

    /// 借控制器处理一份寄存记录：先把当前记录挪开，装上 `state` 跑 `f`，
    /// 再把结果收回 `state`、把当前记录复位。全程不动任何窗口与进程，`f` 动的除外。
    fn with_dormant<R>(&mut self, state: &mut DormantState, f: impl FnOnce(&mut Self) -> R) -> R {
        let current = self.detach();
        self.reattach(std::mem::take(state));
        let result = f(self);
        *state = self.detach();
        self.reattach(current);
        result
    }

    /// 寄存记录里的窗口被外部重新显示：规则与 [`Self::on_external_show`] 相同——
    /// 以最小化现身的继续跟踪，宽限期内自我显示的压回去，其余视为被真恢复、移出寄存记录。
    pub fn on_dormant_show(
        &mut self,
        state: &mut DormantState,
        hwnd: i64,
        muted_elsewhere: &[String],
    ) -> ExternalShow {
        if !state.tracks_window(hwnd) {
            return ExternalShow::NotTracked;
        }
        self.with_dormant(state, |c| c.on_external_show(hwnd, muted_elsewhere))
    }

    /// 寄存记录里的窗口已销毁，规则与 [`Self::on_window_destroyed`] 相同。
    pub fn on_dormant_destroyed(
        &mut self,
        state: &mut DormantState,
        hwnd: i64,
        muted_elsewhere: &[String],
    ) -> bool {
        if !state.tracks_window(hwnd) {
            return false;
        }
        self.with_dormant(state, |c| c.on_window_destroyed(hwnd, muted_elsewhere))
    }

    /// 被本程序藏起来的窗口（不含 [`Restore::Skip`]）。它们隐藏前是可见的，
    /// 判断「别的工作区是不是也绑着它」时须按可见算。
    pub fn hidden_hwnds(&self) -> Vec<i64> {
        hiding_hwnds(&self.hidden)
    }

    /// 把指定窗口与进程从记录里交出去，供切换工作区时让给目标工作区：
    /// 窗口按 [`Self::show`] 的规矩摆回原位显示（期间被别人改动过的不碰），
    /// 进程解冻、取消静音、清除效率模式并不再续播。返回实际显示的窗口数。
    ///
    /// 与 [`Self::release_pids`] 的区别：窗口按句柄交，同一进程里没点名的窗口继续藏着。
    pub fn hand_over(&mut self, hwnds: &[i64], pids: &[u32]) -> usize {
        // 显示窗口前须先解冻。
        let (thaw, keep): (Vec<ProcRecord>, Vec<ProcRecord>) = self
            .frozen
            .iter()
            .copied()
            .partition(|r| pids.contains(&r.pid));
        for r in &thaw {
            if self.proc_alive(r) {
                self.effects.resume(r.pid, self.used_enhanced);
            }
        }
        self.frozen = keep;

        let (give, keep): (Vec<Target>, Vec<Target>) = self
            .hidden
            .iter()
            .cloned()
            .partition(|t| hwnds.contains(&t.hwnd));
        self.hidden = keep;
        let mut shown = 0;
        for t in give.iter().rev() {
            let ours = t.restore != Restore::Skip
                && self.wm.is_window(t.hwnd)
                && (t.pid == 0 || self.wm.window_pid(t.hwnd) == t.pid)
                && still_where_we_left_it(&self.wm, &self.parked, t);
            self.parked.remove(&t.hwnd);
            self.recent_hides.remove(&t.hwnd);
            if !ours {
                continue;
            }
            put_back_if_moved(&self.wm, t);
            self.wm.restore(t.hwnd, t.restore);
            shown += 1;
        }

        let (unmute, keep): (Vec<MuteRecord>, Vec<MuteRecord>) = self
            .muted
            .iter()
            .cloned()
            .partition(|r| pids.contains(&r.pid));
        for r in &unmute {
            self.effects.unmute(r.pid, &r.path);
        }
        self.muted = keep;

        let (restore_eco, keep): (Vec<ProcRecord>, Vec<ProcRecord>) = self
            .efficiency
            .iter()
            .copied()
            .partition(|r| pids.contains(&r.pid));
        for r in &restore_eco {
            if self.proc_alive(r) {
                self.effects.clear_efficiency(r.pid);
            }
        }
        self.efficiency = keep;

        // 交出去的进程归目标工作区，旧工作区日后恢复时不该再给它发播放命令。
        self.paused.retain(|p| !pids.contains(&p.pid));
        shown
    }

    /// 同 [`Self::reattach`]，装回之后立刻全部恢复。切回某个工作区走这条。
    pub fn attach(&mut self, state: DormantState) -> ShowOutcome {
        self.reattach(state);
        self.show()
    }

    /// 当前隐藏状态的快照，用于崩溃恢复落盘。
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            hidden: self.hidden.clone(),
            frozen: self.frozen.clone(),
            muted: self.muted.clone(),
            efficiency: self.efficiency.clone(),
            enhanced: self.used_enhanced,
        }
    }

    /// 在当前状态上叠加执行计划后的快照，供意图先行落盘。
    pub fn planned_snapshot(&self, plan: &HidePlan) -> Snapshot {
        let mut snapshot = self.snapshot();
        snapshot.hidden.extend(plan.fresh.iter().cloned());
        snapshot.frozen.extend(plan.freeze.iter().copied());
        snapshot.muted.extend(plan.mute.iter().cloned());
        snapshot.efficiency.extend(plan.efficiency.iter().copied());
        snapshot.enhanced = plan.enhanced;
        snapshot
    }

    /// 从崩溃前的快照恢复；逐条身份校验由 [`Self::show`] 完成。
    pub fn restore_from(&mut self, snapshot: Snapshot) -> ShowOutcome {
        self.recent_hides.clear();
        self.parked.clear();
        self.hidden = snapshot.hidden;
        self.frozen = snapshot.frozen;
        self.muted = snapshot.muted;
        self.efficiency = snapshot.efficiency;
        self.used_enhanced = snapshot.enhanced;
        self.show()
    }

    /// 接管上次异常退出留下的快照：逐条核对窗口还是不是当初那个、是不是仍藏着。
    /// 对得上的原样接着藏，**不把窗口弹出来**——上一轮核心是被外部干掉的，
    /// 用户的隐藏意图并没有变。对不上的只丢弃记录，绝不去动那个句柄现在指向的窗口。
    ///
    /// 一个窗口都没接管成功时，这轮隐藏已经失效，把还活着的进程解冻、取消静音、
    /// 清除效率模式，免得它们一直挂在那儿。
    pub fn adopt_from(&mut self, snapshot: Snapshot) -> AdoptOutcome {
        self.recent_hides.clear();
        self.parked.clear();
        let mut outcome = AdoptOutcome::default();
        let mut kept = Vec::with_capacity(snapshot.hidden.len());
        for t in snapshot.hidden {
            if self.still_hidden_as_recorded(&t) {
                kept.push(t);
            } else {
                outcome.mismatched += 1;
            }
        }
        outcome.kept = kept.len();
        self.hidden = kept;
        self.used_enhanced = snapshot.enhanced;

        if outcome.kept > 0 {
            self.frozen = snapshot.frozen;
            self.muted = snapshot.muted;
            self.efficiency = snapshot.efficiency;
            return outcome;
        }

        for r in &snapshot.frozen {
            if self.proc_alive(r) {
                self.effects.resume(r.pid, snapshot.enhanced);
                outcome.released += 1;
            }
        }
        for r in &snapshot.muted {
            self.effects.unmute(r.pid, &r.path);
            outcome.released += 1;
        }
        // 排在解冻之后：先让进程跑起来，再把调度待遇还回去。
        for r in &snapshot.efficiency {
            if self.proc_alive(r) {
                self.effects.clear_efficiency(r.pid);
                outcome.released += 1;
            }
        }
        outcome
    }

    /// 这条记录指的还是当初那个窗口，而且仍然藏着吗。
    ///
    /// 标题不参与判定：游戏、聊天软件的标题随时在变，拿它比对会把正常情况误判成失配。
    fn still_hidden_as_recorded(&self, t: &Target) -> bool {
        if !self.wm.is_window(t.hwnd) {
            return false;
        }
        // 句柄会被系统回收复用，PID 对得上才算同一个窗口。
        if t.pid != 0 && self.wm.window_pid(t.hwnd) != t.pid {
            return false;
        }
        // PID 也会被回收，再比一次映像名。查不到映像名的（反作弊进程拒绝查询）
        // 不当作失配，否则每次重启都要误报一轮。
        if t.pid != 0 && !t.process.is_empty() {
            let now = self.wm.process_name(t.pid);
            if !now.is_empty() && !now.eq_ignore_ascii_case(&t.process) {
                return false;
            }
        }
        // 隐藏前就不可见的窗口本程序没动过它的可见性，这一条不作数。
        t.restore == Restore::Skip || !self.wm.is_visible(t.hwnd)
    }
}

/// 用例见 `hide/tests.rs`。放子模块而非 crate 的 `tests/`：这些用例要够得着
/// 本模块的私有项（重压宽限期、把隐藏时刻拨早的测试钩子），是单元测试而非集成测试。
#[cfg(test)]
mod tests;
