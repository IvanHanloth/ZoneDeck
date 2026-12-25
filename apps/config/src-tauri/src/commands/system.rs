//! 系统集成：开机自启、目录与外链、运行环境信息。

use serde::Serialize;

use crate::blocking;
use crate::paths::{CORE_EXE, exe_dir, log_dir};
use crate::verhub;
use std::sync::OnceLock;

use zonedeck_common::ipc::{Command, Response};
use zonedeck_platform::i18n::{self, Msg};

use crate::core_proc::notify_core;

/// 改动开机自启。先交给核心办；核心权限不够时（注册管理员自启，或改动管理员注册的任务）
/// 再经 UAC 由核心的一次性模式完成。返回 `false` 表示用户拒绝了 UAC。
#[tauri::command]
pub async fn set_autostart(enabled: bool, admin: bool) -> Result<bool, String> {
    blocking(move || {
        use zonedeck_platform::autostart::{
            ADMIN_EXIT_OTHER_ACCOUNT, Autostart, admin_autostart_args,
        };
        use zonedeck_platform::process::elevation::run_as_admin_wait;
        let exe = exe_dir().join(CORE_EXE);
        let auto = Autostart::for_exe(exe.clone());
        let failure = match notify_core(&Command::SetAutostart { enabled, admin })? {
            Response::Error { message } => Some(message),
            _ if auto.is_set_to(enabled, admin) => return Ok(true),
            _ => None,
        };
        // 开普通自启却没成，原先也不是管理员自启：不是权限问题，提权也没用。
        if enabled
            && !admin
            && auto.runs_as_admin() != Some(true)
            && let Some(message) = failure
        {
            return Err(message);
        }
        match run_as_admin_wait(&exe, &admin_autostart_args(enabled, admin)) {
            None => Ok(false),
            Some(0) if auto.is_set_to(enabled, admin) => Ok(true),
            Some(ADMIN_EXIT_OTHER_ACCOUNT) => {
                Err(i18n::t(Msg::ErrAutostartOtherAccount).to_string())
            }
            Some(code) => Err(i18n::tf(
                Msg::ErrElevatedTaskRejected,
                &[("code", &code.to_string())],
            )),
        }
    })
    .await
}

/// 开机自启当前状态：是否已注册，以及注册方式（计划任务 / 注册表）。
#[derive(Serialize, Clone, Copy)]
pub(crate) struct AutostartStatus {
    enabled: bool,
    /// `"task"` = 计划任务，`"registry"` = 注册表，`None` = 未注册。
    method: Option<&'static str>,
    /// 登录时是否以管理员身份启动；未注册或读不出来时为 `None`。
    admin: Option<bool>,
}

#[tauri::command]
pub async fn autostart_status() -> AutostartStatus {
    blocking(|| {
        use zonedeck_platform::autostart::Method;
        // 用核心 exe 路径查询。
        let auto = zonedeck_platform::autostart::Autostart::for_exe(exe_dir().join(CORE_EXE));
        let status = auto.status();
        let method = match status {
            Some(Method::TaskScheduler) => Some("task"),
            Some(Method::Registry) => Some("registry"),
            None => None,
        };
        AutostartStatus {
            enabled: status.is_some(),
            method,
            admin: auto.runs_as_admin(),
        }
    })
    .await
}

/// 免确认提权任务的状态：`"ready"` 可用，`"stale"` 指向的不是当前程序（挪过位置），
/// `"missing"` 没注册。
#[tauri::command]
pub async fn always_admin_status() -> &'static str {
    blocking(|| {
        use zonedeck_platform::autostart::{ElevatedTask, ElevatedTaskStatus};
        match ElevatedTask::for_exe(exe_dir().join(CORE_EXE)).status() {
            ElevatedTaskStatus::Ready => "ready",
            ElevatedTaskStatus::Stale => "stale",
            ElevatedTaskStatus::Missing => "missing",
        }
    })
    .await
}

/// 注册或删除免确认提权任务。注册要管理员权限，由核心的一次性模式经 UAC 完成；
/// 删除先以当前权限试，删不掉再走 UAC。返回 `false` 表示用户拒绝了 UAC。
#[tauri::command]
pub async fn set_always_admin(enabled: bool) -> Result<bool, String> {
    blocking(move || {
        use zonedeck_platform::autostart::{
            ADMIN_TASK_ARG, ADMIN_TASK_REGISTER, ADMIN_TASK_UNREGISTER, ElevatedTask,
        };
        use zonedeck_platform::process::elevation::run_as_admin_wait;
        let exe = exe_dir().join(CORE_EXE);
        let action = if enabled {
            ADMIN_TASK_REGISTER
        } else {
            if ElevatedTask::for_exe(exe.clone()).unregister() {
                return Ok(true);
            }
            ADMIN_TASK_UNREGISTER
        };
        match run_as_admin_wait(&exe, &format!("{ADMIN_TASK_ARG} {action}")) {
            None => Ok(false),
            Some(0) => Ok(true),
            // 管理员身份下 schtasks 仍失败，实测多为安全软件拦截了最高权限任务
            // （schtasks 只报 Unspecified error），提示用户去放行。
            Some(code) => Err(i18n::tf(
                Msg::ErrElevatedTaskRejected,
                &[("code", &code.to_string())],
            )),
        }
    })
    .await
}

/// 启动参数里请求的动作（如 `restore`/`about`），只在启动时读一次。
#[tauri::command]
pub fn startup_action() -> Option<String> {
    std::env::args()
        .skip(1)
        .find(|a| a == zonedeck_common::ARG_RESTORE || a == zonedeck_common::ARG_ABOUT)
}

/// 打开日志目录（`<数据目录>/logs`）；目录不存在时先创建。
#[tauri::command]
pub async fn open_log_dir() -> Result<(), String> {
    blocking(|| {
        let dir = log_dir();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        zonedeck_platform::shell::open(&dir.to_string_lossy())
    })
    .await
}

/// 日志阅读器一次最多读取的字节数，超出时只取最新的部分。
const LOG_VIEW_MAX: u64 = 4 * 1024 * 1024;

/// 有日志的日期（`YYYY-MM-DD`），从新到旧。
#[tauri::command]
pub async fn log_dates() -> Vec<String> {
    blocking(|| zonedeck_platform::logging::log_dates(&log_dir())).await
}

/// 某一天的日志；`date` 省略时取全部日期。
#[tauri::command]
pub async fn read_log(date: Option<String>) -> zonedeck_platform::logging::LogPage {
    blocking(move || {
        zonedeck_platform::logging::read_entries(&log_dir(), date.as_deref(), LOG_VIEW_MAX)
    })
    .await
}

/// 打开程序所在目录；pssuspend64.exe 需放在这里，增强冻结才可用。
#[tauri::command]
pub async fn open_program_dir() -> Result<(), String> {
    blocking(|| zonedeck_platform::shell::open(&exe_dir().to_string_lossy())).await
}

/// 数据目录的位置与由来，供界面在便携版回退时提示用户。
#[derive(Serialize)]
pub(crate) struct DataLocation {
    dir: String,
    program_dir: String,
    /// `installed` / `portable` / `portable_fallback`。
    kind: &'static str,
}

/// 数据目录及其由来；界面据 `kind` 判断是否要提示写不进程序目录。
#[tauri::command]
pub fn data_location() -> DataLocation {
    use zonedeck_common::paths::DataDirKind;
    let located = zonedeck_common::paths::locate();
    DataLocation {
        dir: located.dir.display().to_string(),
        program_dir: located.program_dir.display().to_string(),
        kind: match located.kind {
            DataDirKind::Installed => "installed",
            DataDirKind::Portable => "portable",
            DataDirKind::PortableFallback => "portable_fallback",
        },
    }
}

#[derive(Serialize)]
pub(crate) struct AppInfo {
    name: &'static str,
    version: &'static str,
    website: &'static str,
    author: &'static str,
    email: &'static str,
    blog: &'static str,
    license: &'static str,
}

#[tauri::command]
pub fn app_info() -> AppInfo {
    AppInfo {
        name: zonedeck_common::APP_NAME,
        // 程序版本，非配置 schema 版本。
        version: env!("CARGO_PKG_VERSION"),
        website: "https://github.com/IvanHanloth/ZoneDeck",
        author: "Ivan Hanloth",
        email: "ivan@hanloth.com",
        blog: "https://blog.ivan-hanloth.cn/",
        license: "GPL-3.0-only",
    }
}

/// 系统版本描述，形如 `Microsoft Windows [版本 10.0.26200.1234]`。
pub(crate) fn os_description() -> String {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let version = std::process::Command::new("cmd")
        .args(["/C", "ver"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    if version.is_empty() {
        "Windows".to_string()
    } else {
        version
    }
}

/// 从 `cmd /C ver` 的横幅里取内部版本号；取不到按 0 处理。
/// `10.0.` 这一段不随系统语言变化，据它定位后面的 build 号。
pub(crate) fn parse_build(desc: &str) -> u32 {
    desc.split_once("10.0.")
        .and_then(|(_, rest)| {
            rest.split(|c: char| !c.is_ascii_digit())
                .next()
                .and_then(|n| n.parse().ok())
        })
        .unwrap_or(0)
}

/// 窗口背景材质。Mica 由 DWM 绘制，只有 Win11 22000+ 有；
/// 自行判断系统版本，不依赖 Tauri 的 `apply_effects`（它会吞掉失败）。
/// 界面据此决定 body 留透明（让 Mica 透上来）还是自己铺一层不透明底色。
#[tauri::command]
pub fn backdrop_kind() -> &'static str {
    static KIND: OnceLock<&'static str> = OnceLock::new();
    KIND.get_or_init(|| {
        // 排障开关：ZONEDECK_BACKDROP=solid 强制不透明底色，用来判断显示问题
        // 是否出在半透明界面与 Mica 的合成上。
        let forced_solid = std::env::var("ZONEDECK_BACKDROP").is_ok_and(|v| v == "solid");
        if !forced_solid && parse_build(&os_description()) >= 22000 {
            "mica"
        } else {
            "solid"
        }
    })
}

/// 可交给系统默认程序打开的 URL 前缀。
pub(crate) const ALLOWED_URL_PREFIXES: [&str; 3] = ["https://", "mailto:", "ms-settings:"];

/// 用系统默认程序打开外部链接；仅放行 [`ALLOWED_URL_PREFIXES`] 中的协议。
#[tauri::command]
pub async fn open_external(url: String) -> Result<(), String> {
    if !ALLOWED_URL_PREFIXES.iter().any(|p| url.starts_with(p)) {
        return Err(i18n::t(Msg::ErrUrlSchemeNotAllowed).to_string());
    }
    blocking(move || zonedeck_platform::shell::open(&url)).await
}

/// 核心最近一次运行的日志，压到上报预算以内。
#[tauri::command]
pub async fn current_session_log() -> String {
    blocking(move || {
        zonedeck_platform::logging::latest_session(&log_dir(), verhub::LOG_EXCERPT_MAX)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_number_comes_from_the_ver_banner() {
        assert_eq!(
            parse_build("Microsoft Windows [版本 10.0.26200.1234]"),
            26200
        );
        assert_eq!(
            parse_build("Microsoft Windows [Version 10.0.22000.1]"),
            22000
        );
        // 少了 revision 段也要取得到
        assert_eq!(parse_build("Microsoft Windows [Version 10.0.19045]"), 19045);
    }

    #[test]
    fn unparsable_banner_falls_back_to_no_mica() {
        assert_eq!(parse_build("Windows"), 0);
        assert_eq!(parse_build(""), 0);
        assert_eq!(parse_build("Microsoft Windows [Version 10.0.]"), 0);
    }
}
