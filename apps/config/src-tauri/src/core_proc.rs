//! 与核心进程打交道：拉起、重启、退出、问状态，以及经命名管道下达指令。
//!
//! 核心可能没在跑，所有查询都得能优雅地报「离线」而不是失败。

use std::path::Path;
use std::time::Duration;

use serde::Serialize;
use zonedeck_common::ipc::{Command, PipeClient, Response, TemporaryGroup};

use crate::blocking;
use crate::paths::core_exe_path;

/// 以脱离进程方式（无控制台、不随本程序退出）启动核心。
pub(crate) fn spawn_core_detached(exe: &Path, arg: Option<&str>) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut cmd = std::process::Command::new(exe);
    if let Some(a) = arg {
        cmd.arg(a);
    }
    cmd.creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub(crate) fn notify_core(command: &Command) -> Result<Response, String> {
    PipeClient::connect_default()
        .send(command)
        .map_err(|e| e.to_string())
}

/// 把恢复工具的窗口操作交给核心执行；核心未应答时返回 false，由调用方退回直接操作。
pub(crate) fn try_core_window_op(command: &Command) -> bool {
    matches!(
        PipeClient::connect_default().fast().send(command),
        Ok(Response::Ok)
    )
}

#[derive(Serialize, Clone)]
pub(crate) struct CoreStatus {
    running: bool,
    hidden: bool,
    elevated: bool,
    /// 核心是否正在监听热键与鼠标。
    monitoring: bool,
    /// 自动隐藏当前是否启用。
    auto_hide_enabled: bool,
    /// 核心当前启用的工作区 id；核心未运行时为空串。
    active_deck: String,
    /// 核心自行写配置的次数；核心未运行时为 0。
    config_rev: u64,
    /// 此刻处于隐藏状态的窗口组 id。
    hidden_sets: Vec<String>,
}

pub(crate) fn core_offline() -> CoreStatus {
    CoreStatus {
        running: false,
        hidden: false,
        elevated: false,
        monitoring: false,
        auto_hide_enabled: false,
        active_deck: String::new(),
        config_rev: 0,
        hidden_sets: Vec::new(),
    }
}

/// 核心状态：单次管道往返 + 快速失败，核心未运行时立即返回。
#[tauri::command]
pub async fn core_status() -> CoreStatus {
    blocking(|| {
        match PipeClient::connect_default()
            .fast()
            .send(&Command::GetStatus)
        {
            Ok(Response::Status {
                hidden,
                elevated,
                monitoring,
                auto_hide_enabled,
                active_deck,
                config_rev,
                hidden_sets,
            }) => CoreStatus {
                running: true,
                hidden,
                elevated,
                monitoring,
                auto_hide_enabled,
                active_deck,
                config_rev,
                hidden_sets,
            },
            _ => core_offline(),
        }
    })
    .await
}

/// 显示或隐藏一个窗口组，返回此刻处于隐藏状态的窗口组 id。核心没在运行时报错。
#[tauri::command]
pub async fn toggle_set(id: String) -> Result<Vec<String>, String> {
    blocking(
        move || match PipeClient::connect_default().send(&Command::ToggleSet { id }) {
            Ok(Response::HiddenSets { ids }) => Ok(ids),
            Ok(Response::Error { message }) => Err(message),
            Ok(other) => Err(format!("unexpected response: {other:?}")),
            Err(e) => Err(e.to_string()),
        },
    )
    .await
}

/// 临时归入各工作区的窗口，按工作区分组。核心没在运行或没应答时回空列表：
/// 临时归属只存在于核心内存里，核心不在就没有。
#[tauri::command]
pub async fn temporary_windows() -> Result<Vec<TemporaryGroup>, String> {
    blocking(|| {
        match PipeClient::connect_default()
            .fast()
            .send(&Command::GetTemporaryWindows)
        {
            Ok(Response::TemporaryWindows { groups }) => Ok(groups),
            // 核心离线，或旧版核心不认这条指令：当作没有临时窗口。
            _ => Ok(Vec::new()),
        }
    })
    .await
}

/// 以管理员身份拉起核心：免确认提权任务可用就触发它（不弹 UAC），否则走 UAC。
/// 返回值表示是否已发起——用户拒绝 UAC 时为 `false`。
fn launch_core_elevated(exe: &Path, args: &str) -> bool {
    use zonedeck_platform::autostart::{ElevatedTask, ElevatedTaskStatus};
    let task = ElevatedTask::for_exe(exe.to_path_buf());
    if task.status() == ElevatedTaskStatus::Ready && task.run() {
        return true;
    }
    zonedeck_platform::process::elevation::relaunch_as_admin(exe, args)
}

/// 启动核心。`elevated=true` 以管理员身份启动，返回值表示用户是否同意。
#[tauri::command]
pub async fn start_core(elevated: bool) -> Result<bool, String> {
    let exe = core_exe_path()?;
    blocking(move || {
        if elevated {
            Ok(launch_core_elevated(&exe, ""))
        } else {
            spawn_core_detached(&exe, None).map(|_| true)
        }
    })
    .await
}

/// 重启核心：先请求旧核心退出释放互斥，再以指定权限重新启动。
#[tauri::command]
pub async fn restart_core(elevated: bool) -> Result<bool, String> {
    let exe = core_exe_path()?;
    blocking(move || {
        let _ = notify_core(&Command::Quit);
        std::thread::sleep(Duration::from_millis(400));
        if elevated {
            Ok(launch_core_elevated(&exe, "elevated"))
        } else {
            spawn_core_detached(&exe, Some("elevated")).map(|_| true)
        }
    })
    .await
}

#[tauri::command]
pub async fn quit_core() -> Result<(), String> {
    blocking(|| {
        let _ = notify_core(&Command::Quit);
        Ok(())
    })
    .await
}

/// 停用 / 恢复核心的热键与鼠标监控；返回核心是否应答。
#[tauri::command]
pub async fn set_hotkeys_enabled(enabled: bool) -> Result<bool, String> {
    blocking(move || {
        match PipeClient::connect_default()
            .fast()
            .send(&Command::SetHotkeys { enabled })
        {
            Ok(Response::Error { message }) => Err(message),
            Ok(_) => Ok(true),
            Err(_) => Ok(false),
        }
    })
    .await
}
