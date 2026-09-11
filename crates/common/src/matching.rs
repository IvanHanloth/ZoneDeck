//! 窗口 / 进程规则匹配引擎。
//!
//! 窗口规则（细）按句柄 + 标题锁定单个窗口，句柄失效时按「标题 + 进程路径」追溯；
//! 进程规则（粗）按可执行文件路径隐藏该程序的所有窗口；白名单反向声明某个程序在
//! 哪些模式下应被跳过。除内部的正则编译缓存外均为纯函数。

use std::collections::HashMap;
use std::sync::{LazyLock, RwLock};

use regex::Regex;

use crate::NO_TITLE;
use crate::model::{ProcessRule, WhitelistRule, WindowInfo, WindowRule};

/// 已编译正则的缓存，避免每次匹配都重新编译。
static REGEX_CACHE: LazyLock<RwLock<HashMap<String, Regex>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

/// 缓存条目上限，超过即整体清空重建。
const REGEX_CACHE_LIMIT: usize = 512;

/// 编译并缓存一条正则；编译失败返回 `None` 且不占用缓存位。
fn cached_regex(pattern: &str) -> Option<Regex> {
    if let Ok(cache) = REGEX_CACHE.read()
        && let Some(re) = cache.get(pattern)
    {
        return Some(re.clone());
    }
    let re = Regex::new(pattern).ok()?;
    if let Ok(mut cache) = REGEX_CACHE.write() {
        if cache.len() >= REGEX_CACHE_LIMIT {
            cache.clear();
        }
        cache.insert(pattern.to_string(), re.clone());
    }
    Some(re)
}

/// 比较路径 / 映像名；Windows 上两者都大小写不敏感。
fn path_eq(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// 一条窗口规则针对当前存活窗口的解析结果。
#[derive(Debug, PartialEq, Eq)]
pub enum WindowResolution<'a> {
    /// 句柄仍命中原窗口（无需回填）。
    Live(&'a WindowInfo),
    /// 句柄失效，但按「标题 + 进程路径」追溯到新窗口，需回填 hwnd/title。
    Reacquired(&'a WindowInfo),
    /// 精确规则：句柄失效且追溯失败（窗口已关闭 / 进程已重启且标题不符）。
    Missing,
    /// 高级正则规则：标题匹配到的所有窗口（可能为空）。
    Regex(Vec<&'a WindowInfo>),
}

/// 校验正则是否可编译，并把编译结果预热进缓存。
pub fn regex_is_valid(pattern: &str) -> bool {
    cached_regex(pattern).is_some()
}

/// 标题是否可用于追溯（非空且非「无标题窗口」占位符）。
fn usable_title(title: &str) -> bool {
    !title.is_empty() && title != NO_TITLE
}

/// 窗口是否落在规则声明的「匹配范围」内。默认只看可见且有标题的窗口。
pub fn in_scope(w: &WindowInfo, include_untitled: bool, include_background: bool) -> bool {
    if !include_background && !w.visible {
        return false;
    }
    if !include_untitled && !usable_title(&w.title) {
        return false;
    }
    true
}

/// 规则的「位置」是否与窗口一致：优先按路径，路径为空时退回进程名。
fn location_matches(rule: &WindowRule, w: &WindowInfo) -> bool {
    if !rule.path.is_empty() {
        path_eq(&w.path, &rule.path)
    } else {
        !rule.process.is_empty() && path_eq(&w.process, &rule.process)
    }
}

/// 解析一条窗口规则命中的存活窗口。见 [`WindowResolution`]。
pub fn resolve_window_rule<'a>(
    rule: &WindowRule,
    windows: &'a [WindowInfo],
) -> WindowResolution<'a> {
    if let Some(pattern) = &rule.regex {
        let Some(re) = cached_regex(pattern) else {
            return WindowResolution::Regex(Vec::new());
        };
        return WindowResolution::Regex(
            windows
                .iter()
                .filter(|w| in_scope(w, rule.include_untitled, rule.include_background))
                .filter(|w| re.is_match(&w.title))
                .collect(),
        );
    }

    // 精确规则：先按句柄命中，并校验位置一致。
    if rule.hwnd != 0
        && let Some(w) = windows.iter().find(|w| w.hwnd == rule.hwnd)
        && (rule.path.is_empty() || path_eq(&w.path, &rule.path))
    {
        return WindowResolution::Live(w);
    }

    // 追溯：按「标题 + 进程路径」找回同一逻辑窗口。
    if usable_title(&rule.title)
        && let Some(w) = windows
            .iter()
            .find(|w| w.title == rule.title && location_matches(rule, w))
    {
        return WindowResolution::Reacquired(w);
    }

    WindowResolution::Missing
}

/// 一条进程规则命中的所有存活窗口。`by_name` 为 true 时按文件名匹配，否则按完整路径。
pub fn match_process_rule<'a>(
    rule: &ProcessRule,
    windows: &'a [WindowInfo],
) -> Vec<&'a WindowInfo> {
    let subject = |w: &WindowInfo| -> String {
        if rule.by_name {
            w.process.clone()
        } else {
            w.path.clone()
        }
    };

    let candidates = windows
        .iter()
        .filter(|w| in_scope(w, rule.include_untitled, rule.include_background));

    match &rule.regex {
        Some(pattern) => match cached_regex(pattern) {
            Some(re) => candidates.filter(|w| re.is_match(&subject(w))).collect(),
            None => Vec::new(),
        },
        None => {
            let want = if rule.by_name {
                &rule.process
            } else {
                &rule.path
            };
            if want.is_empty() {
                return Vec::new();
            }
            candidates.filter(|w| path_eq(&subject(w), want)).collect()
        }
    }
}

/// 白名单声明的忽略模式，与配置界面「白名单」页的三个开关一一对应。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IgnoreMode {
    /// 隐藏时跳过该程序的窗口。
    Hide,
    /// 隐藏后不冻结该程序的进程。
    Freeze,
    /// 隐藏后不静音该程序的进程。
    Mute,
}

/// 一条内置的强制忽略冻结项：ZoneDeck 自身的一个角色及其全部映像名。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuiltinGuard {
    /// 稳定标识，供界面查对应的本地化角色名。
    pub key: &'static str,
    /// 该角色可能的映像名：生产名与开发构建名各一条。
    pub names: &'static [&'static str],
}

/// 永不冻结的自有进程；不可由用户关闭，由 [`is_ignored`] 内部兜底。
/// 配置程序不在其列：它被藏起来之后照常可冻结。
pub const BUILTIN_FREEZE_GUARDS: [BuiltinGuard; 1] = [BuiltinGuard {
    key: "core",
    names: &["ZoneDeck.exe", "core.exe"],
}];

/// 配置程序的映像名：生产名与开发构建名各一条。
pub const CONFIG_IMAGE_NAMES: [&str; 2] = ["config.exe", "zonedeck-config.exe"];

/// 映像名是否属于 ZoneDeck 配置程序；不区分大小写。
pub fn is_config_image(process: &str) -> bool {
    CONFIG_IMAGE_NAMES
        .iter()
        .any(|n| n.eq_ignore_ascii_case(process))
}

/// 映像名是否属于内置强制忽略冻结项；不区分大小写。
pub fn is_builtin_freeze_guarded(process: &str) -> bool {
    BUILTIN_FREEZE_GUARDS
        .iter()
        .flat_map(|g| g.names)
        .any(|n| n.eq_ignore_ascii_case(process))
}

/// 一条白名单条目是否命中该进程；`path` 为空时按路径匹配的条目一律不命中。
fn whitelist_rule_matches(rule: &WhitelistRule, path: &str, process: &str) -> bool {
    let subject = if rule.by_name { process } else { path };
    if subject.is_empty() {
        return false;
    }
    match &rule.regex {
        Some(pattern) => cached_regex(pattern).is_some_and(|re| re.is_match(subject)),
        None => {
            let want = if rule.by_name {
                &rule.process
            } else {
                &rule.path
            };
            !want.is_empty() && path_eq(want, subject)
        }
    }
}

/// 进程（由完整路径 + 映像名标识）是否被声明忽略该模式。
/// [`IgnoreMode::Freeze`] 先过 [`BUILTIN_FREEZE_GUARDS`]。
pub fn is_ignored(rules: &[WhitelistRule], path: &str, process: &str, mode: IgnoreMode) -> bool {
    if mode == IgnoreMode::Freeze && is_builtin_freeze_guarded(process) {
        return true;
    }
    rules
        .iter()
        .filter(|r| match mode {
            IgnoreMode::Hide => r.ignore_hide,
            IgnoreMode::Freeze => r.ignore_freeze,
            IgnoreMode::Mute => r.ignore_mute,
        })
        .any(|r| whitelist_rule_matches(r, path, process))
}

/// 白名单里是否存在按路径（含路径正则）声明忽略该模式的条目。
/// 调用方据此决定要不要逐 PID 查完整路径。
pub fn whitelist_needs_paths(rules: &[WhitelistRule], mode: IgnoreMode) -> bool {
    rules.iter().any(|r| {
        !r.by_name
            && match mode {
                IgnoreMode::Hide => r.ignore_hide,
                IgnoreMode::Freeze => r.ignore_freeze,
                IgnoreMode::Mute => r.ignore_mute,
            }
    })
}

/// 过宽判定用的样本条数。
pub const BREADTH_SAMPLES: usize = 200;
/// 命中数超过它即判定「可能过宽」。
pub const BREADTH_LIMIT: usize = BREADTH_SAMPLES / 2;

/// [`breadth_samples`] 的随机种子；定种保证同一条正则每次都得到同一结论。
const BREADTH_SEED: u64 = 0x5A17_C0DE_1234_9E77;

/// 样本用字符集：ASCII 字母数字、空格、常见标点与中日文字符混排。
const SAMPLE_ALPHABET: &[char] = &[
    'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's',
    't', 'u', 'v', 'w', 'x', 'y', 'z', 'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L',
    'M', 'N', 'O', 'P', 'Q', 'R', 'S', 'T', 'U', 'V', 'W', 'X', 'Y', 'Z', '0', '1', '2', '3', '4',
    '5', '6', '7', '8', '9', ' ', '-', '_', '.', ',', '(', ')', '[', ']', '—', '·', '文', '档',
    '窗', '口', '设', '置', '浏', '览', '器', '音', '乐', '视', '频', '聊', '天',
];

/// 路径形样本的目录段，凑出 `C:\Program Files\…\xxx.exe` 的形状。
const SAMPLE_DIRS: &[&str] = &[
    "C:\\Program Files",
    "C:\\Program Files (x86)",
    "C:\\Windows\\System32",
    "D:\\Games",
    "E:\\我的程序",
    "C:\\Users\\Public\\AppData\\Local",
];

/// xorshift64*，避免为生成样本引入 rand 依赖。
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// `[0, n)` 内的伪随机数；`n` 为 0 时返回 0。
    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }

    /// 由 [`SAMPLE_ALPHABET`] 拼出的 `len` 字符随机串。
    fn word(&mut self, len: usize) -> String {
        (0..len)
            .map(|_| SAMPLE_ALPHABET[self.below(SAMPLE_ALPHABET.len())])
            .collect()
    }
}

/// [`BREADTH_SAMPLES`] 条伪随机样本串：约三成为 Windows 路径形状，其余是
/// 长度 1–40 的自由文本。种子固定，只生成一次。
static BREADTH_SAMPLES_CACHE: LazyLock<Vec<String>> = LazyLock::new(|| {
    let mut rng = Rng(BREADTH_SEED);
    (0..BREADTH_SAMPLES)
        .map(|i| {
            if i % 10 < 3 {
                let dir = SAMPLE_DIRS[rng.below(SAMPLE_DIRS.len())];
                let len = 3 + rng.below(9);
                format!("{dir}\\{}.exe", rng.word(len))
            } else {
                let len = 1 + rng.below(40);
                rng.word(len)
            }
        })
        .collect()
});

/// 见 [`BREADTH_SAMPLES_CACHE`]。
pub fn breadth_samples() -> &'static [String] {
    &BREADTH_SAMPLES_CACHE
}

/// 一条正则命中 [`breadth_samples`] 的条数；正则编译失败时返回 `None`。
pub fn regex_breadth(pattern: &str) -> Option<usize> {
    let re = cached_regex(pattern)?;
    Some(breadth_samples().iter().filter(|s| re.is_match(s)).count())
}

/// 正则是否「可能过宽」：命中随机样本超过 [`BREADTH_LIMIT`] 条。
pub fn regex_is_broad(pattern: &str) -> bool {
    regex_breadth(pattern).is_some_and(|n| n > BREADTH_LIMIT)
}

/// 从当前存活的窗口里挑出「值得一键绑定」的那些。
///
/// 一键保存不该把用户没在看的东西一并收进来，故只留可见且有标题的窗口，
/// 再剔掉三类：白名单里声明忽略隐藏的、ZoneDeck 自己的核心与配置窗口
/// （绑上核心等于自断热键）、以及同一窗口的重复项。
pub fn capturable_windows(windows: &[WindowInfo], whitelist: &[WhitelistRule]) -> Vec<WindowInfo> {
    let mut seen = std::collections::HashSet::new();
    windows
        .iter()
        .filter(|w| w.visible && usable_title(&w.title))
        .filter(|w| !is_own_window(&w.process))
        .filter(|w| !is_ignored(whitelist, &w.path, &w.process, IgnoreMode::Hide))
        .filter(|w| seen.insert(w.hwnd))
        .cloned()
        .collect()
}

/// 一条精确窗口规则是否已经指向这个窗口，用于一键收录时去重。
///
/// 光比句柄不够：程序重启后句柄会变，只认句柄会给同一个窗口反复建规则。
/// 故句柄对不上时退一步看「同一路径 + 同一标题」。正则规则命中面是动态的，
/// 不参与去重。与界面侧 `grouping.js::windowRuleCoversWindow` 同一套判据。
pub fn window_rule_covers(rule: &WindowRule, w: &WindowInfo) -> bool {
    if rule.is_regex() {
        return false;
    }
    if rule.hwnd != 0 && rule.hwnd == w.hwnd {
        return true;
    }
    !rule.path.is_empty() && rule.path == w.path && rule.title == w.title
}

/// 映像名是否属于 ZoneDeck 自身（核心或配置程序）。
fn is_own_window(process: &str) -> bool {
    is_config_image(process) || is_builtin_freeze_guarded(process)
}
