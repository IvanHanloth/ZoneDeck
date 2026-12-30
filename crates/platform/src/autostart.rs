use std::path::{Path, PathBuf};
use std::time::Duration;

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::Win32::System::TaskScheduler::{
    IExecAction, ITaskService, TASK_RUNLEVEL_HIGHEST, TaskScheduler,
};
use windows::Win32::System::Threading::{GetStartupInfoW, STARTF_TITLEISLINKNAME, STARTUPINFOW};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::{
    FOLDERID_CommonStartup, FOLDERID_Startup, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
};
use windows::core::{BSTR, Interface, PCWSTR};

use crate::single_instance::ArrivalSignal;
use crate::wide::to_wide_null;

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const REG_VALUE_NAME: &str = "ZoneDeck Application";
pub const TASK_NAME: &str = "ZoneDeckAutostart";
/// 改名前注册的自启名称，仅用于清理旧残留。
pub const LEGACY_REG_VALUE_NAME: &str = "Boss Key Application";
pub const LEGACY_TASK_NAME: &str = "BossKeyAutostart";

/// 自启项拉起核心时带的参数。核心据此得知自己是登录时自动启动的，不该弹出配置界面。
pub const AUTOSTART_ARG: &str = "autostart";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    TaskScheduler,
    Registry,
}

#[derive(Debug, thiserror::Error)]
pub enum AutostartError {
    #[error("无法确定程序路径")]
    NoExePath,
    #[error("计划任务与注册表方式均失败（可能被安全软件拦截或需要管理员权限）")]
    AllMethodsFailed,
    #[error("改动这项自启设置需要管理员权限，原来的设置保持不变。请先以管理员身份重启后台服务再试")]
    NeedsAdmin,
}

pub struct Autostart {
    pub task_name: String,
    pub run_subkey: String,
    pub reg_value_name: String,
    pub exe_path: PathBuf,
}

impl Autostart {
    pub fn standard() -> Result<Self, AutostartError> {
        let exe_path = std::env::current_exe().map_err(|_| AutostartError::NoExePath)?;
        Ok(Self::for_exe(exe_path))
    }

    /// 针对指定 exe 路径构造；查询状态时须传核心 exe 路径。
    pub fn for_exe(exe_path: PathBuf) -> Self {
        Self {
            task_name: TASK_NAME.to_string(),
            run_subkey: RUN_SUBKEY.to_string(),
            reg_value_name: REG_VALUE_NAME.to_string(),
            exe_path,
        }
    }

    /// 自启是否会拉起本程序，以及走的哪种方式。指向别处的任务或启动项不算：
    /// 程序挪了位置之后它们多半已经失效。
    pub fn status(&self) -> Option<Method> {
        match query_task(&self.task_name) {
            TaskQuery::Found(task) if task.launches(&self.exe_path) => {
                return Some(Method::TaskScheduler);
            }
            // 查得到任务、读不出内容：当作有效，免得把好好的自启报成没开。
            TaskQuery::Unreadable => return Some(Method::TaskScheduler),
            TaskQuery::Found(_) | TaskQuery::Missing => {}
        }
        self.registry_entry()
            .filter(|entry| same_path(&entry.exe, &self.exe_path))
            .map(|_| Method::Registry)
    }

    /// 登录时是否以管理员身份拉起本程序。没开自启、或读不出任务内容时为 `None`。
    pub fn runs_as_admin(&self) -> Option<bool> {
        match query_task(&self.task_name) {
            TaskQuery::Found(task) if task.launches(&self.exe_path) => Some(task.highest),
            TaskQuery::Unreadable => None,
            TaskQuery::Found(_) | TaskQuery::Missing => self.status().map(|_| false),
        }
    }

    /// 实际的自启状态是否就是想要的。权限读不出来时只看开没开。
    pub fn is_set_to(&self, enabled: bool, admin: bool) -> bool {
        self.status().is_some() == enabled
            && (!enabled || self.runs_as_admin().is_none_or(|actual| actual == admin))
    }

    fn registry_entry(&self) -> Option<LaunchTarget> {
        registry_read(&self.run_subkey, &self.reg_value_name)
            .and_then(|value| LaunchTarget::parse(&value))
    }

    /// 开启自启：`admin=true` 注册最高权限计划任务，`false` 用普通权限。
    /// 普通权限的计划任务注册失败时回退注册表启动项；启动项给不了管理员权限，
    /// 所以 `admin=true` 不回退，返回 [`AutostartError::NeedsAdmin`]，现有设置不变。
    pub fn enable(&self, admin: bool) -> Result<Method, AutostartError> {
        let exe = self
            .exe_path
            .to_str()
            .ok_or(AutostartError::NoExePath)?
            .to_string();

        let level = if admin {
            RunLevel::Highest
        } else {
            RunLevel::Least
        };
        if task_create(&self.task_name, &exe, level) {
            registry_delete(&self.run_subkey, &self.reg_value_name);
            return Ok(Method::TaskScheduler);
        }

        // 换不掉、但原来的任务还会拉起本程序：不能再添一条启动项，否则每次登录都启动两遍。
        // 典型情形是没有管理员权限时切换「以管理员身份自启」。
        match query_task(&self.task_name) {
            TaskQuery::Found(task) if task.launches(&self.exe_path) => {
                registry_delete(&self.run_subkey, &self.reg_value_name);
                return if task.highest == admin {
                    Ok(Method::TaskScheduler)
                } else {
                    Err(AutostartError::NeedsAdmin)
                };
            }
            TaskQuery::Unreadable => return Err(AutostartError::NeedsAdmin),
            TaskQuery::Found(_) | TaskQuery::Missing => {}
        }

        if admin {
            return Err(AutostartError::NeedsAdmin);
        }

        if registry_write(
            &self.run_subkey,
            &self.reg_value_name,
            &format!("\"{exe}\" {AUTOSTART_ARG}"),
        ) {
            return Ok(Method::Registry);
        }

        Err(AutostartError::AllMethodsFailed)
    }

    /// 同 [`Self::enable`]，但拿不到管理员权限时改用普通权限，保证登录时至少能启动。
    /// 供无法弹 UAC 的场合使用（托盘菜单、启动时的修复与迁移）。
    pub fn enable_or_standard(&self, admin: bool) -> Result<Method, AutostartError> {
        match self.enable(admin) {
            Err(AutostartError::NeedsAdmin) if admin && self.status().is_none() => {
                self.enable(false)
            }
            result => result,
        }
    }

    /// 启动时核对已有的自启项，该修的就地修好；没开自启则什么也不做。
    ///
    /// - 指向的程序已经不在（挪过位置、换了安装目录）：改为指向本程序。
    /// - 旧版本留下的、没带 [`AUTOSTART_ARG`] 的：补上参数。
    /// - 计划任务与启动项同时指向本程序（旧版本切换管理员自启时会留下）：去掉启动项。
    ///
    /// 指向另一份仍然存在的程序时不动它，那是用户装的另一份。
    pub fn repair(&self, admin: bool) -> Repair {
        let entry = self.registry_entry();
        let task = match query_task(&self.task_name) {
            TaskQuery::Found(task) => Some(task),
            TaskQuery::Missing => None,
            TaskQuery::Unreadable => return Repair::NotNeeded,
        };

        if let Some(task) = &task
            && task.launches(&self.exe_path)
        {
            let duplicated = entry
                .as_ref()
                .is_some_and(|e| same_path(&e.exe, &self.exe_path))
                && registry_delete(&self.run_subkey, &self.reg_value_name);
            // 按任务现有的权限重建，不趁机改动它。没有权限重建时照旧能用，不算失败，
            // 因此补没补上要回读才知道。
            let updated = !task.target.has_autostart_arg()
                && self.enable(task.highest).is_ok()
                && matches!(
                    query_task(&self.task_name),
                    TaskQuery::Found(task) if task.target.has_autostart_arg()
                );
            return if duplicated || updated {
                Repair::Done
            } else {
                Repair::NotNeeded
            };
        }
        // 任务指向别处时，能拉起本程序的只剩启动项。
        let stale_task = task.as_ref().is_some_and(|t| t.target.is_gone());
        let needs_entry_fix = entry.as_ref().is_some_and(|e| {
            e.is_gone() || (same_path(&e.exe, &self.exe_path) && !e.has_autostart_arg())
        });
        // 失效的任务删不掉、已改用启动项顶上的，不必每次启动都再试。
        let covered = entry
            .as_ref()
            .is_some_and(|e| same_path(&e.exe, &self.exe_path) && e.has_autostart_arg());
        if task.is_some() && !stale_task || covered || !(stale_task || needs_entry_fix) {
            return Repair::NotNeeded;
        }
        match self.enable_or_standard(admin) {
            Ok(_) => Repair::Done,
            Err(e) => Repair::Failed(e),
        }
    }

    /// 关闭自启；返回是否确实关掉了。管理员注册的任务普通权限删不掉。
    pub fn disable(&self) -> bool {
        let task_gone = !task_exists(&self.task_name) || task_delete(&self.task_name);
        registry_delete(&self.run_subkey, &self.reg_value_name);
        task_gone
    }
}

/// [`Autostart::repair`] 的结果。
#[derive(Debug)]
pub enum Repair {
    /// 没开自启，或已有的自启项没有问题。
    NotNeeded,
    Done,
    Failed(AutostartError),
}

/// 一条自启项会执行什么。
#[derive(Debug, Clone, PartialEq, Eq)]
struct LaunchTarget {
    exe: String,
    args: String,
}

impl LaunchTarget {
    /// 拆开启动项的命令行。旧版写过不带引号的路径，那时没有参数，整串都是路径。
    fn parse(command: &str) -> Option<Self> {
        let command = command.trim();
        let (exe, args) = match command.strip_prefix('"') {
            Some(rest) => rest.split_once('"').unwrap_or((rest, "")),
            None => (command, ""),
        };
        (!exe.is_empty()).then(|| Self {
            exe: exe.to_string(),
            args: args.trim().to_string(),
        })
    }

    fn has_autostart_arg(&self) -> bool {
        self.args.split_whitespace().any(|a| a == AUTOSTART_ARG)
    }

    /// 指向的程序确实已经不在。查不出来（如移动硬盘没插、没有权限）不算。
    fn is_gone(&self) -> bool {
        let path = Path::new(&self.exe);
        let drive_present = path.ancestors().last().is_some_and(Path::exists);
        drive_present && matches!(path.try_exists(), Ok(false))
    }
}

/// 两个路径是否相同，不区分大小写。
fn same_path(stored: &str, exe: &Path) -> bool {
    exe.to_str()
        .is_some_and(|exe| stored.to_lowercase() == exe.to_lowercase())
}

/// 一个已注册的计划任务。
#[derive(Debug, Clone, PartialEq, Eq)]
struct TaskInfo {
    target: LaunchTarget,
    /// 以最高权限运行。
    highest: bool,
}

impl TaskInfo {
    fn launches(&self, exe: &Path) -> bool {
        same_path(&self.target.exe, exe)
    }
}

#[derive(Debug)]
enum TaskQuery {
    Missing,
    Found(TaskInfo),
    /// 任务在，但读不出它执行什么。
    Unreadable,
}

/// 读取计划任务执行什么。走 COM 而不是解析 `schtasks` 的输出：后者按控制台代码页编码，
/// 路径里的中文会变样。
fn query_task(task_name: &str) -> TaskQuery {
    let read = || -> windows::core::Result<TaskInfo> {
        unsafe {
            let service: ITaskService =
                CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
            let none = VARIANT::default();
            service.Connect(&none, &none, &none, &none)?;
            let definition = service
                .GetFolder(&BSTR::from("\\"))?
                .GetTask(&BSTR::from(task_name))?
                .Definition()?;
            let mut level = Default::default();
            definition.Principal()?.RunLevel(&mut level)?;
            let action: IExecAction = definition.Actions()?.get_Item(1)?.cast()?;
            let (mut exe, mut args) = (BSTR::new(), BSTR::new());
            action.Path(&mut exe)?;
            action.Arguments(&mut args)?;
            Ok(TaskInfo {
                target: LaunchTarget {
                    exe: exe.to_string().trim().trim_matches('"').to_string(),
                    args: args.to_string(),
                },
                highest: level == TASK_RUNLEVEL_HIGHEST,
            })
        }
    };
    match crate::com::with_mta(read) {
        Ok(info) => TaskQuery::Found(info),
        Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => TaskQuery::Missing,
        // 任务计划服务不可用等情形，退回只问在不在。
        Err(_) if task_exists(task_name) => TaskQuery::Unreadable,
        Err(_) => TaskQuery::Missing,
    }
}

/// 本进程是不是登录时自动启动的：由自启项拉起，或由「启动」文件夹里的快捷方式拉起。
pub fn launched_at_login(args: &[String]) -> bool {
    args.iter().any(|a| a == AUTOSTART_ARG)
        || launching_shortcut().is_some_and(|link| in_startup_folder(&link, &startup_folders()))
}

/// 拉起本进程的快捷方式；不是从快捷方式启动的为 `None`。
fn launching_shortcut() -> Option<PathBuf> {
    let mut info = STARTUPINFOW::default();
    unsafe {
        GetStartupInfoW(&mut info);
        // 带这个标志时，标题一栏放的是快捷方式的路径。
        if !info.dwFlags.contains(STARTF_TITLEISLINKNAME) || info.lpTitle.is_null() {
            return None;
        }
        info.lpTitle.to_string().ok().map(PathBuf::from)
    }
}

/// 当前用户与所有用户的「启动」文件夹。
fn startup_folders() -> Vec<PathBuf> {
    [FOLDERID_Startup, FOLDERID_CommonStartup]
        .iter()
        .filter_map(|id| unsafe {
            let raw = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
            let path = raw.to_string().ok().map(PathBuf::from);
            CoTaskMemFree(Some(raw.0 as *const _));
            path
        })
        .collect()
}

fn in_startup_folder(link: &Path, folders: &[PathBuf]) -> bool {
    link.parent()
        .and_then(Path::to_str)
        .is_some_and(|dir| folders.iter().any(|f| same_path(dir, f)))
}

/// 登录时上报匿名用量的启动项名称。
pub const REPORT_REG_VALUE_NAME: &str = "ZoneDeck Usage Report";

/// 登录时以普通权限跑一次配置程序的无窗口上报（`"<配置程序>" <arg>`）。
///
/// 走当前用户的 Run 启动项而不是计划任务：Run 项一定是普通权限，也不需要提权注册。
/// 核心不参与——它可能是提权运行的，由它拉起的子进程会继承管理员权限去联网。
/// `enabled` 为 false 时删除该项。已是期望值时不重写，返回是否处于期望状态。
pub fn set_login_report(config_exe: &Path, arg: &str, enabled: bool) -> bool {
    set_login_report_in(RUN_SUBKEY, REPORT_REG_VALUE_NAME, config_exe, arg, enabled)
}

fn set_login_report_in(
    subkey: &str,
    value_name: &str,
    config_exe: &Path,
    arg: &str,
    enabled: bool,
) -> bool {
    let current = registry_read(subkey, value_name);
    if !enabled {
        return current.is_none() || registry_delete(subkey, value_name);
    }
    let Some(exe) = config_exe.to_str() else {
        return false;
    };
    let wanted = format!("\"{exe}\" {arg}");
    current.as_deref() == Some(wanted.as_str()) || registry_write(subkey, value_name, &wanted)
}

/// 免确认提权任务的名称。
pub const ELEVATED_TASK_NAME: &str = "ZoneDeckElevated";
/// 提权任务拉起核心时带的参数：核心据此等前一个实例交出单实例互斥体，
/// 也据此不再二次触发任务。
pub const ELEVATED_ARG: &str = "elevated";
/// 核心的一次性模式：`admin-task register` / `admin-task unregister`，
/// 由配置程序经 UAC 提权调用，注册或删除提权任务后立即退出。
pub const ADMIN_TASK_ARG: &str = "admin-task";
pub const ADMIN_TASK_REGISTER: &str = "register";
pub const ADMIN_TASK_UNREGISTER: &str = "unregister";
/// 同一个一次性模式，改的是开机自启。后面跟发起者的账户名，见 [`run_admin_autostart`]。
pub const ADMIN_AUTOSTART_ON_ADMIN: &str = "autostart-admin";
pub const ADMIN_AUTOSTART_ON: &str = "autostart-standard";
pub const ADMIN_AUTOSTART_OFF: &str = "autostart-off";
/// 退出码：UAC 里换了另一个账户授权。自启任务按账户注册，不能替那个账户开。
pub const ADMIN_EXIT_OTHER_ACCOUNT: u32 = 2;

/// 拼出经 UAC 改动自启时的命令行参数。
pub fn admin_autostart_args(enabled: bool, admin: bool) -> String {
    let action = match (enabled, admin) {
        (true, true) => ADMIN_AUTOSTART_ON_ADMIN,
        (true, false) => ADMIN_AUTOSTART_ON,
        (false, _) => ADMIN_AUTOSTART_OFF,
    };
    let user = current_user().unwrap_or_default();
    format!("{ADMIN_TASK_ARG} {action} \"{user}\"")
}

/// 一次性模式里改动自启的部分，返回退出码；`action` 不是自启动作时返回 `None`。
pub fn run_admin_autostart(auto: &Autostart, action: &str, requester: &str) -> Option<u32> {
    let (enabled, admin) = match action {
        ADMIN_AUTOSTART_ON_ADMIN => (true, true),
        ADMIN_AUTOSTART_ON => (true, false),
        ADMIN_AUTOSTART_OFF => (false, false),
        _ => return None,
    };
    let same_account =
        current_user().is_some_and(|user| user.to_lowercase() == requester.to_lowercase());
    if !same_account {
        return Some(ADMIN_EXIT_OTHER_ACCOUNT);
    }
    let ok = if enabled {
        auto.enable(admin).is_ok()
    } else {
        auto.disable()
    };
    Some(if ok { 0 } else { 1 })
}

/// 记下提权任务指向哪个 exe，供普通权限下判断任务是否已过期（程序挪了位置）。
/// 只是提示：真正被执行的路径写在任务里，改这个值提不了权。
const ELEVATED_MARKER_VALUE: &str = "ElevatedTaskExe";

/// 提权任务的状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElevatedTaskStatus {
    /// 没注册。
    Missing,
    /// 注册过，但指向的不是当前这个 exe（程序挪了位置），得重新授权。
    Stale,
    /// 可用：触发它就能免确认以管理员身份拉起核心。
    Ready,
}

/// 免确认提权：一个不带触发器的最高权限计划任务。注册要管理员权限（一次 UAC），
/// 之后同一用户随时可以触发，任务里的核心直接以管理员身份启动，不再弹窗。
///
/// 只对管理员账户有效：标准用户的「最高权限」仍是普通权限。
pub struct ElevatedTask {
    pub task_name: String,
    pub marker_subkey: String,
    pub exe_path: PathBuf,
}

impl ElevatedTask {
    pub fn standard() -> Result<Self, AutostartError> {
        let exe_path = std::env::current_exe().map_err(|_| AutostartError::NoExePath)?;
        Ok(Self::for_exe(exe_path))
    }

    /// 针对指定的核心 exe 路径构造。
    pub fn for_exe(exe_path: PathBuf) -> Self {
        Self {
            task_name: ELEVATED_TASK_NAME.to_string(),
            marker_subkey: MIGRATION_MARKER_SUBKEY.to_string(),
            exe_path,
        }
    }

    pub fn status(&self) -> ElevatedTaskStatus {
        if !task_exists(&self.task_name) {
            return ElevatedTaskStatus::Missing;
        }
        match registry_read(&self.marker_subkey, ELEVATED_MARKER_VALUE) {
            Some(stored) if same_path(stored.trim(), &self.exe_path) => ElevatedTaskStatus::Ready,
            _ => ElevatedTaskStatus::Stale,
        }
    }

    /// 注册任务；须以管理员身份调用。
    pub fn register(&self) -> bool {
        let (Some(exe), Some(user)) = (self.exe_path.to_str(), current_user()) else {
            return false;
        };
        if !task_create_from_xml(&self.task_name, &elevated_task_xml(exe, &user)) {
            return false;
        }
        registry_write(&self.marker_subkey, ELEVATED_MARKER_VALUE, exe);
        true
    }

    /// 删除任务；返回任务是否确实不在了。管理员注册的任务普通权限多半删不掉。
    pub fn unregister(&self) -> bool {
        if task_exists(&self.task_name) && !task_delete(&self.task_name) {
            return false;
        }
        registry_delete(&self.marker_subkey, ELEVATED_MARKER_VALUE);
        true
    }

    /// 触发任务，以管理员身份拉起核心，等管理员实例报到才算成功；普通权限即可调用。
    /// 任务受理了不等于核心起得来：可能被安全软件拦下，或任务属于另一个没登录的账户。
    pub fn run(&self) -> bool {
        launch_and_confirm(ELEVATED_ARRIVAL_EVENT, ELEVATED_ARRIVAL_WAIT, || {
            schtasks(&["/Run", "/TN", &self.task_name])
        })
    }
}

/// 提权任务拉起的核心用来报到的事件名。
const ELEVATED_ARRIVAL_EVENT: &str = "ZoneDeck_ElevatedArrival";
/// 触发提权任务后等管理员实例报到的上限。
const ELEVATED_ARRIVAL_WAIT: Duration = Duration::from_secs(8);

/// 管理员实例启动后立即调用，告诉触发提权任务的一方自己已经起来了。
/// 返回对方是否还在等；`false` 说明来晚了，或不是由任务拉起的。
pub fn announce_elevated_arrival() -> bool {
    ArrivalSignal::announce(ELEVATED_ARRIVAL_EVENT)
}

/// 拉起另一个进程并等它报到。信号先于拉起建好，对方起得再快也不会错过。
fn launch_and_confirm(event: &str, timeout: Duration, launch: impl FnOnce() -> bool) -> bool {
    let Some(signal) = ArrivalSignal::create(event) else {
        return false;
    };
    launch() && signal.wait(timeout)
}

/// 提权任务的定义：没有触发器，只能按需触发；最高权限；允许并行实例——
/// 核心是常驻进程，任务一直算「在运行」，重启时前一个实例往往还没退干净，
/// `IgnoreNew` 会把这次触发直接丢掉。重复实例由核心自己的单实例互斥体挡。
fn elevated_task_xml(exe: &str, user_id: &str) -> String {
    let exe = xml_escape(exe);
    let user = xml_escape(user_id);
    let level = RunLevel::Highest.as_xml();
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>ZoneDeck 免确认以管理员身份运行</Description>
  </RegistrationInfo>
  <Triggers />
  <Principals>
    <Principal id="Author">
      <UserId>{user}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>{level}</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>Parallel</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{exe}</Command>
      <Arguments>{ELEVATED_ARG}</Arguments>
    </Exec>
  </Actions>
</Task>
"#
    )
}

/// 安装器在清理旧自启前写下的迁移标记（见 ZoneDeck.iss），核心凭此得知用户
/// 此前开着自启。
pub const MIGRATION_MARKER_SUBKEY: &str = r"Software\ZoneDeck";
pub const MIGRATION_MARKER_VALUE: &str = "MigrateAutostart";

/// [`migrate_legacy`] 的结果。
pub enum LegacyMigration {
    /// 未发现旧残留或迁移标记。
    NotNeeded,
    /// 新名称已注册（本次注册或此前已注册），旧残留与标记已清理。
    Done,
    /// 新名称注册失败；保留旧残留与标记，下次启动重试。
    Failed(AutostartError),
}

/// 自启的品牌迁移：发现旧名称残留（[`LEGACY_TASK_NAME`]、[`LEGACY_REG_VALUE_NAME`]）
/// 或安装器迁移标记时，先确保自启已在新名称下注册，成功后再清理旧残留与标记。
/// 注册失败时保留信号下次启动重试。
pub fn migrate_legacy(admin: bool) -> LegacyMigration {
    let legacy = LegacySignals {
        run_subkey: RUN_SUBKEY,
        run_value_name: LEGACY_REG_VALUE_NAME,
        task_name: LEGACY_TASK_NAME,
        marker_subkey: MIGRATION_MARKER_SUBKEY,
    };
    if !legacy.present() {
        return LegacyMigration::NotNeeded;
    }
    let auto = match Autostart::standard() {
        Ok(auto) => auto,
        Err(e) => return LegacyMigration::Failed(e),
    };
    if auto.status().is_none()
        && let Err(e) = auto.enable_or_standard(admin)
    {
        return LegacyMigration::Failed(e);
    }
    legacy.clear();
    LegacyMigration::Done
}

/// 旧名称自启残留与安装器标记的位置，供测试注入。
struct LegacySignals {
    run_subkey: &'static str,
    run_value_name: &'static str,
    task_name: &'static str,
    marker_subkey: &'static str,
}

impl LegacySignals {
    fn present(&self) -> bool {
        registry_read(self.run_subkey, self.run_value_name).is_some()
            || registry_read(self.marker_subkey, MIGRATION_MARKER_VALUE).is_some()
            || task_exists(self.task_name)
    }

    /// 清除残留与标记；无权删除时记 warn 保留，待下次以管理员身份运行时再清。
    fn clear(&self) {
        registry_delete(self.run_subkey, self.run_value_name);
        registry_delete(self.marker_subkey, MIGRATION_MARKER_VALUE);
        if task_exists(self.task_name) && !task_delete(self.task_name) {
            zonedeck_common::log_warn!(
                "旧计划任务 {} 删除失败（可能需要管理员权限），暂予保留",
                self.task_name
            );
        }
    }
}

fn registry_write(subkey: &str, value_name: &str, data: &str) -> bool {
    let subkey = to_wide_null(subkey);
    let name = to_wide_null(value_name);
    let wide_data = to_wide_null(data);
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(name.as_ptr()),
            REG_SZ.0,
            Some(wide_data.as_ptr() as *const _),
            (wide_data.len() * 2) as u32,
        ) == ERROR_SUCCESS
    }
}

fn registry_read(subkey: &str, value_name: &str) -> Option<String> {
    let subkey = to_wide_null(subkey);
    let name = to_wide_null(value_name);
    let mut buf = vec![0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut size),
        )
    };
    if result != ERROR_SUCCESS {
        return None;
    }
    let chars = (size as usize / 2).saturating_sub(1);
    Some(String::from_utf16_lossy(&buf[..chars]))
}

fn registry_delete(subkey: &str, value_name: &str) -> bool {
    let subkey = to_wide_null(subkey);
    let name = to_wide_null(value_name);
    unsafe {
        RegDeleteKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(name.as_ptr()),
        ) == ERROR_SUCCESS
    }
}

fn schtasks(args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("schtasks")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn task_exists(task_name: &str) -> bool {
    schtasks(&["/Query", "/TN", task_name])
}

/// 任务权限级别（XML `<RunLevel>` 取值）。
#[derive(Debug, Clone, Copy)]
enum RunLevel {
    Highest,
    Least,
}

impl RunLevel {
    fn as_xml(self) -> &'static str {
        match self {
            RunLevel::Highest => "HighestAvailable",
            RunLevel::Least => "LeastPrivilege",
        }
    }

    /// 命令行回退时 `schtasks /RL` 的取值。
    fn as_schtasks(self) -> &'static str {
        match self {
            RunLevel::Highest => "HIGHEST",
            RunLevel::Least => "LIMITED",
        }
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// 生成计划任务定义 XML：登录触发 + 失败自动重启（看门狗）。
fn task_xml(exe: &str, user_id: &str, run_level: RunLevel) -> String {
    let exe = xml_escape(exe);
    let user = xml_escape(user_id);
    let level = run_level.as_xml();
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>ZoneDeck 开机自启（崩溃后自动重启）</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{user}</UserId>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{user}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>{level}</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>true</StartWhenAvailable>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <RestartOnFailure>
      <Interval>PT1M</Interval>
      <Count>3</Count>
    </RestartOnFailure>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{exe}</Command>
      <Arguments>{AUTOSTART_ARG}</Arguments>
    </Exec>
  </Actions>
</Task>
"#
    )
}

/// 当前登录用户（DOMAIN\name），用于任务 XML 的 Principal。
fn current_user() -> Option<String> {
    let name = std::env::var("USERNAME").ok()?;
    match std::env::var("USERDOMAIN") {
        Ok(domain) if !domain.is_empty() => Some(format!("{domain}\\{name}")),
        _ => Some(name),
    }
}

/// 将 XML 以 UTF-16LE（带 BOM）写入文件，schtasks /XML 的规范编码。
fn write_task_xml(path: &Path, xml: &str) -> std::io::Result<()> {
    let mut bytes: Vec<u8> = vec![0xFF, 0xFE];
    for unit in xml.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    std::fs::write(path, bytes)
}

fn task_create_from_xml(task_name: &str, xml: &str) -> bool {
    let path = std::env::temp_dir().join(format!("{task_name}.xml"));
    if write_task_xml(&path, xml).is_err() {
        return false;
    }
    let Some(path_str) = path.to_str().map(str::to_string) else {
        return false;
    };
    let created = schtasks(&["/Create", "/F", "/TN", task_name, "/XML", &path_str]);
    let _ = std::fs::remove_file(&path);
    created
}

fn task_create(task_name: &str, exe: &str, level: RunLevel) -> bool {
    // 优先 XML 方式，带失败自动重启。
    if let Some(user) = current_user()
        && task_create_from_xml(task_name, &task_xml(exe, &user, level))
    {
        return true;
    }
    // 回退到老式命令行注册。
    let tr = format!("\"{exe}\" {AUTOSTART_ARG}");
    schtasks(&[
        "/Create",
        "/F",
        "/TN",
        task_name,
        "/TR",
        &tr,
        "/SC",
        "ONLOGON",
        "/RL",
        level.as_schtasks(),
    ])
}

fn task_delete(task_name: &str) -> bool {
    schtasks(&["/Delete", "/F", "/TN", task_name])
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_SUBKEY: &str = r"Software\ZoneDeckTest\Autostart";

    #[test]
    fn a_launch_only_counts_once_the_other_side_reports_in() {
        let event = "ZoneDeck_UnitTest_Launch_c81e";
        let short = Duration::from_millis(50);
        assert!(!launch_and_confirm(event, short, || true), "受理了但没起来");
        assert!(!launch_and_confirm(event, short, || false), "没能触发");
        assert!(launch_and_confirm(event, short, || {
            ArrivalSignal::announce(event);
            true
        }));
    }

    #[test]
    fn legacy_signals_detect_and_clear_registry_and_marker() {
        let signals = LegacySignals {
            run_subkey: TEST_SUBKEY,
            run_value_name: "ZoneDeckTest_LegacyRunValue",
            task_name: "ZoneDeckTest_NoSuchLegacyTask_77",
            marker_subkey: r"Software\ZoneDeckTest\Marker",
        };
        // 同 RegCleanup：上一轮若被中断，残留会让这条断言无端失败。
        signals.clear();
        assert!(!signals.present(), "初始不应报告残留");

        registry_write(
            TEST_SUBKEY,
            signals.run_value_name,
            "\"C:\\test\\legacy.exe\"",
        );
        assert!(signals.present(), "存在旧 Run 值即视为有残留");
        signals.clear();
        assert!(!signals.present(), "清理后不再报告残留");
        assert_eq!(registry_read(TEST_SUBKEY, signals.run_value_name), None);

        registry_write(signals.marker_subkey, MIGRATION_MARKER_VALUE, "1");
        assert!(signals.present(), "安装器迁移标记同样视为有残留");
        signals.clear();
        assert_eq!(
            registry_read(signals.marker_subkey, MIGRATION_MARKER_VALUE),
            None,
            "标记应被清除"
        );
    }

    /// 用例前后各清一次注册表值。
    ///
    /// 只在 Drop 里清不够：上一轮跑到一半被中断（Ctrl+C、超时、别的用例
    /// panic 掉整个进程）时 Drop 不会执行，残留值会让下一轮的「初始应为空」
    /// 断言无端失败，然后又被自己清掉——变成一次查不出原因的偶发红。
    struct RegCleanup(&'static str);
    impl RegCleanup {
        fn new(value_name: &'static str) -> Self {
            registry_delete(TEST_SUBKEY, value_name);
            Self(value_name)
        }
    }
    impl Drop for RegCleanup {
        fn drop(&mut self) {
            registry_delete(TEST_SUBKEY, self.0);
        }
    }

    /// 同 [`RegCleanup`]，作用于计划任务。
    struct TaskCleanup(&'static str);
    impl TaskCleanup {
        fn new(task_name: &'static str) -> Self {
            task_delete(task_name);
            Self(task_name)
        }
    }
    impl Drop for TaskCleanup {
        fn drop(&mut self) {
            task_delete(self.0);
        }
    }

    #[test]
    fn registry_helpers_round_trip_on_neutral_key() {
        let name = "RegRoundTrip";
        let _guard = RegCleanup::new(name);

        assert!(registry_read(TEST_SUBKEY, name).is_none());
        assert!(
            registry_write(TEST_SUBKEY, name, "\"C:\\test\\zonedeck.exe\""),
            "写普通键应成功（不受启动项防护影响）"
        );
        assert_eq!(
            registry_read(TEST_SUBKEY, name).as_deref(),
            Some("\"C:\\test\\zonedeck.exe\"")
        );
        assert!(registry_delete(TEST_SUBKEY, name));
        assert!(registry_read(TEST_SUBKEY, name).is_none());
    }

    #[test]
    fn status_detects_registry_entry_with_and_without_quotes() {
        let name = "StatusQuotes";
        let _guard = RegCleanup::new(name);

        let auto = Autostart {
            task_name: "ZoneDeckTest_NoSuchTask".to_string(),
            run_subkey: TEST_SUBKEY.to_string(),
            reg_value_name: name.to_string(),
            exe_path: PathBuf::from("C:\\test\\zonedeck.exe"),
        };

        assert_eq!(auto.status(), None);

        registry_write(TEST_SUBKEY, name, "\"C:\\test\\zonedeck.exe\"");
        assert_eq!(auto.status(), Some(Method::Registry), "带引号路径应识别");

        registry_write(TEST_SUBKEY, name, "C:\\test\\zonedeck.exe");
        assert_eq!(
            auto.status(),
            Some(Method::Registry),
            "旧版不带引号路径应兼容识别"
        );
    }

    #[test]
    fn enable_then_disable_round_trip() {
        let reg_name = "EnableDisable";
        let task_name = "ZoneDeckTest_EnableDisableTask";
        let _guard1 = RegCleanup::new(reg_name);
        let _guard2 = TaskCleanup::new(task_name);

        let auto = Autostart {
            task_name: task_name.to_string(),
            run_subkey: TEST_SUBKEY.to_string(),
            reg_value_name: reg_name.to_string(),
            exe_path: std::env::current_exe().unwrap(),
        };

        let method = auto
            .enable(false)
            .expect("指向普通键时 enable 应至少通过注册表方式成功");
        assert_eq!(
            auto.status(),
            Some(method),
            "enable 后 status 应报告相同方式"
        );

        assert_eq!(auto.runs_as_admin(), Some(false));
        assert!(auto.is_set_to(true, false));
        assert!(!auto.is_set_to(true, true), "普通权限的自启不算管理员自启");

        assert!(auto.disable());
        assert_eq!(auto.status(), None, "disable 后 status 应为 None");
        assert_eq!(auto.runs_as_admin(), None);
        assert!(auto.is_set_to(false, true));
    }

    /// 只有启动项时打开管理员自启：启动项给不了管理员权限，不能报成功。
    #[test]
    fn admin_autostart_never_settles_for_a_registry_entry() {
        let name = "ZoneDeckTest_AdminNoFallback";
        let reg = "AdminNoFallback";
        let _task = TaskCleanup::new(name);
        let _reg = RegCleanup::new(reg);
        let auto = autostart(name, reg);
        let entry = format!("\"{}\" {AUTOSTART_ARG}", auto.exe_path.display());
        registry_write(TEST_SUBKEY, reg, &entry);
        match auto.enable(true) {
            // 以管理员身份跑测试时注册得成。
            Ok(_) => assert!(auto.is_set_to(true, true)),
            Err(e) => {
                assert!(matches!(e, AutostartError::NeedsAdmin), "{e}");
                assert_eq!(auto.status(), Some(Method::Registry), "原来的自启还在");
                assert!(!auto.is_set_to(true, true));
            }
        }
    }

    #[test]
    fn without_admin_rights_autostart_still_gets_registered() {
        let name = "ZoneDeckTest_OrStandard";
        let _task = TaskCleanup::new(name);
        let _reg = RegCleanup::new("OrStandard");
        let auto = autostart(name, "OrStandard");
        assert!(auto.enable_or_standard(true).is_ok());
        assert!(auto.status().is_some());
    }

    #[test]
    fn admin_mode_refuses_to_act_for_another_account() {
        let name = "ZoneDeckTest_OtherAccount";
        let _task = TaskCleanup::new(name);
        let _reg = RegCleanup::new("OtherAccount");
        let auto = autostart(name, "OtherAccount");
        assert_eq!(
            run_admin_autostart(&auto, ADMIN_AUTOSTART_ON, r"ELSEWHERE\someone"),
            Some(ADMIN_EXIT_OTHER_ACCOUNT)
        );
        assert_eq!(auto.status(), None);
        assert_eq!(run_admin_autostart(&auto, ADMIN_TASK_REGISTER, ""), None);

        let user = current_user().expect("测试环境应能取到当前用户");
        assert_eq!(
            run_admin_autostart(&auto, ADMIN_AUTOSTART_ON, &user),
            Some(0)
        );
        assert!(auto.is_set_to(true, false));
        assert_eq!(
            run_admin_autostart(&auto, ADMIN_AUTOSTART_OFF, &user),
            Some(0)
        );
        assert_eq!(auto.status(), None);
        assert!(admin_autostart_args(true, true).ends_with(&format!("autostart-admin \"{user}\"")));
    }

    /// 注册一个指向 `exe` 的任务；`args` 为空则模拟旧版本留下的任务。
    /// 不带登录触发器：带了就要管理员权限，普通权限下跑测试会注册不上。
    fn register(task_name: &str, exe: &str, args: &str) {
        let user = current_user().expect("测试环境应能取到当前用户");
        let xml = task_xml(exe, &user, RunLevel::Least).replace(
            &format!("<Arguments>{AUTOSTART_ARG}</Arguments>"),
            &format!("<Arguments>{args}</Arguments>"),
        );
        let (head, rest) = xml.split_once("<Triggers>").unwrap();
        let (_, tail) = rest.split_once("</Triggers>").unwrap();
        let xml = format!("{head}<Triggers />{tail}");
        assert!(task_create_from_xml(task_name, &xml), "应能注册测试任务");
    }

    fn found(task_name: &str) -> TaskInfo {
        match query_task(task_name) {
            TaskQuery::Found(task) => task,
            other => panic!("应能读出任务: {other:?}"),
        }
    }

    fn autostart(task_name: &str, reg_name: &str) -> Autostart {
        Autostart {
            task_name: task_name.to_string(),
            run_subkey: TEST_SUBKEY.to_string(),
            reg_value_name: reg_name.to_string(),
            exe_path: std::env::current_exe().unwrap(),
        }
    }

    const GONE: &str = r"C:\ZoneDeckTest 已搬走\ZoneDeck.exe";

    #[test]
    fn a_task_pointing_elsewhere_is_not_our_autostart() {
        let name = "ZoneDeckTest_PointsElsewhere";
        let _task = TaskCleanup::new(name);
        let _reg = RegCleanup::new("PointsElsewhere");
        let auto = autostart(name, "PointsElsewhere");
        register(name, GONE, "");
        assert_eq!(found(name).target.exe, GONE, "中文路径应原样读出");
        assert_eq!(auto.status(), None, "任务在，但拉起的不是本程序");
    }

    #[test]
    fn repair_repoints_a_task_whose_program_is_gone() {
        let name = "ZoneDeckTest_RepairGone";
        let _task = TaskCleanup::new(name);
        let _reg = RegCleanup::new("RepairGone");
        let auto = autostart(name, "RepairGone");
        register(name, GONE, "");
        assert!(matches!(auto.repair(false), Repair::Done));
        // 普通权限换不掉任务时会改用启动项，两种都算修好。
        assert!(auto.status().is_some());
        assert!(
            matches!(auto.repair(false), Repair::NotNeeded),
            "修过一次就够，不能每次启动都重来"
        );
    }

    #[test]
    fn repair_drops_the_duplicate_entry_and_adds_the_missing_argument() {
        let name = "ZoneDeckTest_RepairDuplicate";
        let reg = "RepairDuplicate";
        let _task = TaskCleanup::new(name);
        let _reg = RegCleanup::new(reg);
        let auto = autostart(name, reg);
        let exe = auto.exe_path.to_str().unwrap();
        register(name, exe, "");
        registry_write(TEST_SUBKEY, reg, &format!("\"{exe}\""));

        assert!(matches!(auto.repair(false), Repair::Done));
        assert_eq!(registry_read(TEST_SUBKEY, reg), None, "只该剩计划任务一条");
        assert_eq!(auto.status(), Some(Method::TaskScheduler));
    }

    #[test]
    fn repair_leaves_another_existing_copy_alone() {
        let name = "ZoneDeckTest_RepairOther";
        let _task = TaskCleanup::new(name);
        let _reg = RegCleanup::new("RepairOther");
        let auto = autostart(name, "RepairOther");
        let other = r"C:\Windows\System32\where.exe";
        register(name, other, "");
        assert!(matches!(auto.repair(false), Repair::NotNeeded));
        assert_eq!(found(name).target.exe, other);
    }

    #[test]
    fn repair_fixes_registry_entries_and_ignores_a_disabled_autostart() {
        let name = "ZoneDeckTest_RepairRegistry";
        let reg = "RepairRegistry";
        let _task = TaskCleanup::new(name);
        let _reg = RegCleanup::new(reg);
        let auto = autostart(name, reg);
        assert!(matches!(auto.repair(false), Repair::NotNeeded));
        assert_eq!(auto.status(), None, "没开自启就不该替用户打开");

        registry_write(TEST_SUBKEY, reg, &format!("\"{GONE}\""));
        assert_eq!(auto.status(), None);
        assert!(matches!(auto.repair(false), Repair::Done));
        assert!(auto.status().is_some());
    }

    /// 普通权限换不成最高权限的任务：不得另写一条启动项，否则每次登录都启动两遍。
    #[test]
    fn failing_to_raise_the_task_never_leaves_two_entries() {
        let name = "ZoneDeckTest_NoDuplicate";
        let reg = "NoDuplicate";
        let _task = TaskCleanup::new(name);
        let _reg = RegCleanup::new(reg);
        let auto = autostart(name, reg);
        register(name, auto.exe_path.to_str().unwrap(), AUTOSTART_ARG);
        match auto.enable(true) {
            // 以管理员身份跑测试时换得成。
            Ok(method) => assert_eq!(method, Method::TaskScheduler),
            Err(e) => assert!(matches!(e, AutostartError::NeedsAdmin), "{e}"),
        }
        assert_eq!(registry_read(TEST_SUBKEY, reg), None);
        assert_eq!(auto.status(), Some(Method::TaskScheduler), "原来的自启还在");
    }

    #[test]
    fn launch_targets_are_parsed_from_every_format_we_have_written() {
        let parse = |s: &str| LaunchTarget::parse(s).unwrap();
        let exe = r"C:\Tools & Games\ZoneDeck.exe";
        for old in [format!("\"{exe}\""), exe.to_string()] {
            assert_eq!(parse(&old).exe, exe);
            assert!(!parse(&old).has_autostart_arg());
        }
        let new = parse(&format!("\"{exe}\" {AUTOSTART_ARG}"));
        assert_eq!(new.exe, exe);
        assert!(new.has_autostart_arg());
        assert_eq!(LaunchTarget::parse("  "), None);
    }

    #[test]
    fn a_program_on_an_absent_drive_is_not_gone() {
        let target = |exe: &str| LaunchTarget {
            exe: exe.to_string(),
            args: String::new(),
        };
        assert!(target(GONE).is_gone());
        assert!(!target(std::env::current_exe().unwrap().to_str().unwrap()).is_gone());
        if let Some(drive) = ('D'..='Z')
            .rev()
            .find(|d| !Path::new(&format!("{d}:\\")).exists())
        {
            assert!(
                !target(&format!(r"{drive}:\ZoneDeck\ZoneDeck.exe")).is_gone(),
                "移动硬盘没插上，不能当成程序没了"
            );
        }
    }

    #[test]
    fn only_shortcuts_in_the_startup_folder_count_as_login_launches() {
        let folders = startup_folders();
        assert!(!folders.is_empty(), "应能取到「启动」文件夹");
        assert!(in_startup_folder(
            &folders[0].join("ZoneDeck.lnk"),
            &folders
        ));
        assert!(!in_startup_folder(
            Path::new(r"C:\Users\me\Desktop\ZoneDeck.lnk"),
            &folders
        ));
        assert!(launched_at_login(&["x".into(), AUTOSTART_ARG.into()]));
        assert!(!launched_at_login(&["x".into()]));
    }

    #[test]
    fn nonexistent_task_is_not_reported() {
        assert!(matches!(
            query_task("ZoneDeckTest_DefinitelyNotExists_42"),
            TaskQuery::Missing
        ));
        assert!(!task_exists("ZoneDeckTest_DefinitelyNotExists_42"));
    }

    #[test]
    fn xml_escape_covers_all_special_characters() {
        assert_eq!(
            xml_escape(r#"A&B <"路径'>"#),
            "A&amp;B &lt;&quot;路径&apos;&gt;"
        );
        assert_eq!(xml_escape("C:\\普通路径\\app.exe"), "C:\\普通路径\\app.exe");
    }

    #[test]
    fn task_xml_contains_watchdog_and_run_level_settings() {
        let xml = task_xml(
            "C:\\Tools & Games\\zonedeck-core.exe",
            "DESKTOP\\ivan",
            RunLevel::Highest,
        );
        assert!(xml.contains("<RestartOnFailure>"), "应包含失败自动重启");
        assert!(xml.contains("<Interval>PT1M</Interval>"));
        assert!(xml.contains("<Count>3</Count>"));
        assert!(
            xml.contains("<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>"),
            "应取消默认 3 天运行时长限制"
        );
        assert!(xml.contains("<RunLevel>HighestAvailable</RunLevel>"));
        assert!(
            xml.contains("<Command>C:\\Tools &amp; Games\\zonedeck-core.exe</Command>"),
            "路径中的特殊字符应被转义"
        );
        assert!(xml.contains("<UserId>DESKTOP\\ivan</UserId>"));
        assert!(xml.contains("<MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>"));
    }

    #[test]
    fn task_xml_least_privilege_uses_least_run_level() {
        let xml = task_xml("C:\\app.exe", "DESKTOP\\ivan", RunLevel::Least);
        assert!(
            xml.contains("<RunLevel>LeastPrivilege</RunLevel>"),
            "普通权限应写 LeastPrivilege"
        );
        assert!(
            !xml.contains("HighestAvailable"),
            "普通权限不应出现最高权限标记"
        );
    }

    #[test]
    fn elevated_task_xml_is_on_demand_highest_and_parallel() {
        let xml = elevated_task_xml("C:\\Tools & Games\\zonedeck-core.exe", "DESKTOP\\ivan");
        assert!(xml.contains("<Triggers />"), "不带触发器，只能按需触发");
        assert!(xml.contains("<RunLevel>HighestAvailable</RunLevel>"));
        assert!(
            xml.contains("<MultipleInstancesPolicy>Parallel</MultipleInstancesPolicy>"),
            "重启时前一个实例还没退干净，不能把新的触发丢掉"
        );
        assert!(xml.contains("<Command>C:\\Tools &amp; Games\\zonedeck-core.exe</Command>"));
        assert!(
            xml.contains("<Arguments>elevated</Arguments>"),
            "带上交接参数，核心才会等前一个实例退出"
        );
        assert!(!xml.contains("<RestartOnFailure>"), "不是看门狗");
    }

    #[test]
    fn elevated_task_missing_when_not_registered() {
        let task = ElevatedTask {
            task_name: "ZoneDeckTest_NoSuchElevatedTask".to_string(),
            marker_subkey: TEST_SUBKEY.to_string(),
            exe_path: PathBuf::from("C:\\test\\zonedeck-core.exe"),
        };
        assert_eq!(task.status(), ElevatedTaskStatus::Missing);
        assert!(!task.run(), "任务不存在时触发应失败");
        assert!(task.unregister(), "本来就没有，算已删除");
    }

    /// 任务在、但记下的路径不是当前 exe：视为过期。用普通权限的任务顶替，
    /// 注册最高权限任务需要管理员。
    #[test]
    fn elevated_task_is_stale_until_marker_matches_exe() {
        let task_name = "ZoneDeckTest_ElevatedStale";
        let _guard = TaskCleanup::new(task_name);
        let _reg = RegCleanup::new(ELEVATED_MARKER_VALUE);
        let task = ElevatedTask {
            task_name: task_name.to_string(),
            marker_subkey: TEST_SUBKEY.to_string(),
            exe_path: PathBuf::from("C:\\test\\zonedeck-core.exe"),
        };
        let user = current_user().expect("测试环境应能取到当前用户");
        let xml = elevated_task_xml("C:\\test\\zonedeck-core.exe", &user)
            .replace("HighestAvailable", "LeastPrivilege");
        if !task_create_from_xml(task_name, &xml) {
            // 有的环境普通权限注册不了任务，那就没法测。
            return;
        }
        assert_eq!(task.status(), ElevatedTaskStatus::Stale, "没有记录路径");
        registry_write(
            TEST_SUBKEY,
            ELEVATED_MARKER_VALUE,
            "C:\\elsewhere\\core.exe",
        );
        assert_eq!(task.status(), ElevatedTaskStatus::Stale, "路径对不上");
        registry_write(
            TEST_SUBKEY,
            ELEVATED_MARKER_VALUE,
            "C:\\test\\zonedeck-core.exe",
        );
        assert_eq!(task.status(), ElevatedTaskStatus::Ready);
        assert!(task.unregister());
        assert_eq!(task.status(), ElevatedTaskStatus::Missing);
    }

    #[test]
    fn login_report_entry_is_written_rewritten_and_removed() {
        // 写在测试专用的子键下，不碰真正的启动项。
        let subkey = r"Software\ZoneDeckTest\LoginReport";
        let name = "report";
        let exe = Path::new(r"C:\Tools & Games\zonedeck-config.exe");

        assert!(set_login_report_in(subkey, name, exe, "report", true));
        assert_eq!(
            registry_read(subkey, name).as_deref(),
            Some(r#""C:\Tools & Games\zonedeck-config.exe" report"#)
        );
        // 程序挪了位置：下次对齐时改写成新路径。
        let moved = Path::new(r"D:\zonedeck-config.exe");
        assert!(set_login_report_in(subkey, name, moved, "report", true));
        assert_eq!(
            registry_read(subkey, name).as_deref(),
            Some(r#""D:\zonedeck-config.exe" report"#)
        );

        assert!(set_login_report_in(subkey, name, moved, "report", false));
        assert_eq!(registry_read(subkey, name), None);
        assert!(
            set_login_report_in(subkey, name, moved, "report", false),
            "本就没有也算到位"
        );
    }

    #[test]
    fn run_level_maps_to_schtasks_flags() {
        assert_eq!(RunLevel::Highest.as_schtasks(), "HIGHEST");
        assert_eq!(RunLevel::Least.as_schtasks(), "LIMITED");
    }

    #[test]
    fn task_xml_file_is_utf16le_with_bom() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("task.xml");
        write_task_xml(&path, "<Task>测试</Task>").unwrap();

        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[..2], &[0xFF, 0xFE], "应带 UTF-16LE BOM");
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(u16::from_le_bytes)
            .collect();
        assert_eq!(String::from_utf16(&units).unwrap(), "<Task>测试</Task>");
    }

    #[test]
    #[ignore = "需要管理员权限，非提权环境下会失败"]
    fn xml_task_registers_and_deletes_via_schtasks() {
        // 用 LeastPrivilege 验证 XML 能被 schtasks 接受；HighestAvailable 需要管理员。
        let task_name = "ZoneDeckTest_XmlRegistration";
        let _guard = TaskCleanup::new(task_name);

        let exe = std::env::current_exe().unwrap();
        let user = current_user().expect("测试环境应能取到当前用户");
        let xml = task_xml(exe.to_str().unwrap(), &user, RunLevel::Least);

        assert!(
            task_create_from_xml(task_name, &xml),
            "生成的任务 XML 应能被 schtasks /Create /XML 接受"
        );
        assert!(task_exists(task_name), "注册后应能查询到任务");
    }
}
