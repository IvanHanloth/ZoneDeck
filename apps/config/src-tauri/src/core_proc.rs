//! 与核心进程打交道：拉起、重启、退出、问状态，以及经命名管道下达指令。
//!
//! 核心可能没在跑，所有查询都得能优雅地报「离线」而不是失败。

use std::path::Path;
use std::time::Duration;

use serde::Serialize;
use zonedeck_common::ipc::{CORE_MUTEX_NAME, Command, PipeClient, Response, TemporaryGroup};
use zonedeck_platform::single_instance::SingleInstance;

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

/// 核心对一条动作指令的处理结果，原样交给界面。
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Outcome {
    Done,
    /// 动作还没执行：核心已在向用户索要访问密码，通过后自行执行。
    AuthRequired,
}

/// 一条动作指令的去向。
#[derive(Debug, PartialEq)]
pub(crate) enum CoreReply {
    /// 核心已接手。
    Handled(Outcome),
    /// 核心在运行，但报了错或没能应答。
    Failed(String),
    /// 核心没在运行；附连接错误。
    Offline(String),
}

/// 向核心下达一条动作指令。连接带重试：核心在两次连接之间管道会短暂不存在，
/// 不能据此误判它没在运行。
pub(crate) fn ask_core(command: &Command) -> CoreReply {
    classify(PipeClient::connect_default().send(command))
}

/// 管道不存在才算核心没在运行；连上了却出错、或被拒绝访问，都说明核心还在。
fn classify(reply: std::io::Result<Response>) -> CoreReply {
    match reply {
        Ok(Response::AuthRequired) => CoreReply::Handled(Outcome::AuthRequired),
        Ok(Response::Error { message }) => CoreReply::Failed(message),
        Ok(_) => CoreReply::Handled(Outcome::Done),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => CoreReply::Offline(e.to_string()),
        Err(e) => CoreReply::Failed(e.to_string()),
    }
}

#[derive(Serialize, Clone, Debug)]
pub(crate) struct CoreStatus {
    /// 核心是否在运行；`None` 表示它在，但没能给出状态（刚启动、正忙或拒绝访问），
    /// 此时其余字段没有意义。
    running: Option<bool>,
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
    /// 核心正在等用户输入访问密码。
    auth_pending: bool,
}

/// 只知道核心在不在、问不出状态时的回报。
fn without_details(running: Option<bool>) -> CoreStatus {
    CoreStatus {
        running,
        hidden: false,
        elevated: false,
        monitoring: false,
        auto_hide_enabled: false,
        active_deck: String::new(),
        config_rev: 0,
        hidden_sets: Vec::new(),
        auth_pending: false,
    }
}

/// 核心在运行却连不上管道时，最多试这么多次；每次失败后客户端自会歇一小会儿。
const STATUS_ATTEMPTS: u32 = 8;

/// 核心状态。核心未运行时立即返回。
#[tauri::command]
pub async fn core_status() -> CoreStatus {
    blocking(|| {
        read_status(
            || {
                PipeClient::connect_default()
                    .fast()
                    .send(&Command::GetStatus)
            },
            || SingleInstance::is_held(CORE_MUTEX_NAME),
        )
    })
    .await
}

/// 问一次状态。管道连不上、互斥体也没人握着，才算核心没在运行；管道忙、超时都说明
/// 它还在，不能报成离线——界面会据此再启动一个。
///
/// 管道全机共用而互斥体按登录会话隔离：被拒绝访问时管道可能属于另一个登录着的用户，
/// 自己这边有没有核心同样以互斥体为准。
fn read_status(
    mut ask: impl FnMut() -> std::io::Result<Response>,
    core_alive: impl Fn() -> bool,
) -> CoreStatus {
    for _ in 0..STATUS_ATTEMPTS {
        match ask() {
            Ok(Response::Status {
                hidden,
                elevated,
                monitoring,
                auto_hide_enabled,
                active_deck,
                config_rev,
                hidden_sets,
                auth_pending,
            }) => {
                return CoreStatus {
                    running: Some(true),
                    hidden,
                    elevated,
                    monitoring,
                    auto_hide_enabled,
                    active_deck,
                    config_rev,
                    hidden_sets,
                    auth_pending,
                };
            }
            // 核心主线程没在时限内应答，再问也是干等。
            Ok(_) => return without_details(None),
            Err(e) => match e.kind() {
                std::io::ErrorKind::NotFound | std::io::ErrorKind::PermissionDenied
                    if !core_alive() =>
                {
                    return without_details(Some(false));
                }
                std::io::ErrorKind::PermissionDenied => return without_details(None),
                // 管道正忙，或恰好在两次连接之间：再试。
                _ => {}
            },
        }
    }
    without_details(None)
}

/// 切换窗口组的结果。`hidden_sets` 为此刻处于隐藏状态的窗口组 id，
/// 等密码期间动作没执行，为 `None`。
#[derive(Serialize)]
pub(crate) struct SetToggle {
    outcome: Outcome,
    hidden_sets: Option<Vec<String>>,
}

/// 显示或隐藏一个窗口组。核心没在运行时报错。
#[tauri::command]
pub async fn toggle_set(id: String) -> Result<SetToggle, String> {
    blocking(
        move || match PipeClient::connect_default().send(&Command::ToggleSet { id }) {
            Ok(Response::HiddenSets { ids }) => Ok(SetToggle {
                outcome: Outcome::Done,
                hidden_sets: Some(ids),
            }),
            Ok(Response::AuthRequired) => Ok(SetToggle {
                outcome: Outcome::AuthRequired,
                hidden_sets: None,
            }),
            Ok(Response::Error { message }) => Err(message),
            Ok(other) => Err(format!("unexpected response: {other:?}")),
            Err(e) => Err(e.to_string()),
        },
    )
    .await
}

/// 让核心切换到指定工作区，由它换窗口并写回配置。界面用它切到设了访问密码的工作区：
/// 通过验证之前配置不该先改。核心没在运行时报错。
#[tauri::command]
pub async fn switch_deck(id: String) -> Result<Outcome, String> {
    blocking(move || match ask_core(&Command::SwitchDeck { id }) {
        CoreReply::Handled(outcome) => Ok(outcome),
        CoreReply::Failed(message) | CoreReply::Offline(message) => Err(message),
    })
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

/// 以管理员身份拉起核心：免确认提权任务可用就触发它（不弹 UAC），任务不可用或没能把核心
/// 拉起来就走 UAC。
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

/// 用户没有通过访问密码，核心没有退出。界面据这个代号显示对应语言的文案。
const ERR_AUTH_CANCELLED: &str = "auth_cancelled";

/// 等核心退出时的轮询间隔。
const QUIT_POLL: Duration = Duration::from_millis(250);
/// 连续这么多次连不上管道才算核心已退出：两次连接之间管道会短暂不存在。
const QUIT_GONE_POLLS: u32 = 3;
/// 不再等密码、核心却仍在运行，连续这么多次才算用户取消：
/// 密码通过后核心还要先恢复窗口才退出，多组密码之间也会有空档。
const QUIT_IDLE_POLLS: u32 = 12;
/// 不在等密码的询问累计到这么多次（约 5 分钟）就放弃，核心一直看不清状态时不无限占着线程。
/// 等密码期间不计：那时退出请求还挂着，先报取消的话，之后密码输对核心退出就没人重启它。
const QUIT_MAX_POLLS: u32 = 1200;

/// 等核心退出期间，一次询问得到的情况。
#[derive(Debug, Clone, Copy, PartialEq)]
enum QuitProbe {
    /// 管道不存在。
    Gone,
    /// 还在等用户输入密码。
    Pending,
    /// 核心在运行，已不在等密码。
    Idle,
    /// 连上了但没得到状态，看不出在不在等。
    Unclear,
}

/// 由一连串询问判断核心是退出了还是用户取消了。
#[derive(Default)]
struct QuitWatch {
    polls: u32,
    gone: u32,
    idle: u32,
}

impl QuitWatch {
    /// 吃进一次询问；有结论时返回 `Some(核心是否已退出)`。
    fn step(&mut self, probe: QuitProbe) -> Option<bool> {
        if probe != QuitProbe::Pending {
            self.polls += 1;
        }
        self.gone = if probe == QuitProbe::Gone {
            self.gone + 1
        } else {
            0
        };
        match probe {
            QuitProbe::Idle => self.idle += 1,
            QuitProbe::Pending => self.idle = 0,
            QuitProbe::Gone | QuitProbe::Unclear => {}
        }
        if self.gone >= QUIT_GONE_POLLS {
            Some(true)
        } else if self.idle >= QUIT_IDLE_POLLS || self.polls >= QUIT_MAX_POLLS {
            Some(false)
        } else {
            None
        }
    }
}

fn probe_quit() -> QuitProbe {
    match PipeClient::connect_default()
        .fast()
        .send(&Command::GetStatus)
    {
        Ok(Response::Status { auth_pending, .. }) => {
            if auth_pending {
                QuitProbe::Pending
            } else {
                QuitProbe::Idle
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => QuitProbe::Gone,
        _ => QuitProbe::Unclear,
    }
}

/// 核心在运行却没有管道时，退出命令最多发这么多次：它可能刚启动、管道还没建好，
/// 也可能已在退出。每次自带约 1 秒的连接重试，合计略长于核心退出的最坏情形。
const QUIT_SEND_ATTEMPTS: u32 = 25;

/// 发退出命令，直到核心收到或确实不在运行。
fn send_quit(
    mut ask: impl FnMut() -> CoreReply,
    core_alive: impl Fn() -> bool,
    pause: impl Fn(),
) -> CoreReply {
    let mut last = String::new();
    for _ in 0..QUIT_SEND_ATTEMPTS {
        match ask() {
            CoreReply::Offline(message) if core_alive() => last = message,
            reply => return reply,
        }
        pause();
    }
    CoreReply::Failed(last)
}

/// 请核心退出。它要先验证访问密码时，一直等到它真的退出才返回；
/// 用户取消则返回 [`ERR_AUTH_CANCELLED`]。核心本来就没在运行也算成功。
fn request_quit() -> Result<(), String> {
    let reply = send_quit(
        || ask_core(&Command::Quit),
        || SingleInstance::is_held(CORE_MUTEX_NAME),
        || std::thread::sleep(QUIT_POLL),
    );
    match reply {
        CoreReply::Handled(Outcome::AuthRequired) => {
            let mut watch = QuitWatch::default();
            loop {
                std::thread::sleep(QUIT_POLL);
                match watch.step(probe_quit()) {
                    Some(true) => return Ok(()),
                    Some(false) => return Err(ERR_AUTH_CANCELLED.to_string()),
                    None => {}
                }
            }
        }
        CoreReply::Handled(Outcome::Done) | CoreReply::Offline(_) => Ok(()),
        CoreReply::Failed(message) => Err(message),
    }
}

/// 提权启动；没成（多半是用户拒绝或没理会 UAC）就改用普通权限启动。返回是否提权成功。
/// 走到这里时旧核心已经退出，不拉回来的话热键全部失效。
fn elevate_or_fall_back(
    elevate: impl FnOnce() -> bool,
    start_normal: impl FnOnce() -> Result<(), String>,
) -> Result<bool, String> {
    if elevate() {
        return Ok(true);
    }
    start_normal().map(|()| false)
}

/// 重启核心：先请求旧核心退出释放互斥，再以指定权限重新启动。旧核心没退出就不拉起新的。
/// 返回 `false` 表示提权没成，核心已改以普通权限启动。
#[tauri::command]
pub async fn restart_core(elevated: bool) -> Result<bool, String> {
    let exe = core_exe_path()?;
    blocking(move || {
        request_quit()?;
        std::thread::sleep(Duration::from_millis(400));
        // 带 `elevated` 参数的核心会等旧实例释放互斥，也不会再去触发提权任务。
        let start_normal = || spawn_core_detached(&exe, Some("elevated"));
        if elevated {
            elevate_or_fall_back(|| launch_core_elevated(&exe, "elevated"), start_normal)
        } else {
            start_normal().map(|()| true)
        }
    })
    .await
}

#[tauri::command]
pub async fn quit_core() -> Result<(), String> {
    blocking(request_quit).await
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Error, ErrorKind};

    #[test]
    fn waiting_for_a_password_counts_as_handled() {
        assert_eq!(
            classify(Ok(Response::AuthRequired)),
            CoreReply::Handled(Outcome::AuthRequired)
        );
        assert_eq!(
            classify(Ok(Response::Ok)),
            CoreReply::Handled(Outcome::Done)
        );
    }

    #[test]
    fn only_a_missing_pipe_means_the_core_is_offline() {
        assert!(matches!(
            classify(Err(Error::new(ErrorKind::NotFound, "x"))),
            CoreReply::Offline(_)
        ));
        for kind in [
            ErrorKind::PermissionDenied,
            ErrorKind::InvalidData,
            ErrorKind::Other,
        ] {
            assert!(
                matches!(classify(Err(Error::new(kind, "x"))), CoreReply::Failed(_)),
                "{kind:?}"
            );
        }
        assert_eq!(
            classify(Ok(Response::Error {
                message: "忙".into()
            })),
            CoreReply::Failed("忙".into())
        );
    }

    fn status_reply() -> Response {
        Response::Status {
            hidden: true,
            elevated: true,
            monitoring: true,
            auto_hide_enabled: false,
            active_deck: "a".into(),
            config_rev: 3,
            hidden_sets: Vec::new(),
            auth_pending: false,
        }
    }

    /// 依次给出这些应答（用完后重复最后一种错误），返回判断结果与问了几次。
    fn status_after(
        replies: Vec<std::io::Result<Response>>,
        last: ErrorKind,
        core_alive: bool,
    ) -> (CoreStatus, u32) {
        let mut replies = replies.into_iter();
        let mut asked = 0;
        let status = read_status(
            || {
                asked += 1;
                replies.next().unwrap_or_else(|| Err(last.into()))
            },
            || core_alive,
        );
        (status, asked)
    }

    #[test]
    fn the_core_is_offline_only_when_nothing_holds_its_mutex() {
        let (status, asked) = status_after(vec![], ErrorKind::NotFound, false);
        assert_eq!(status.running, Some(false));
        assert_eq!(asked, 1, "确实没在运行时不拖延");

        // 核心在启动、管道还没建好。
        let (status, _) = status_after(vec![], ErrorKind::NotFound, true);
        assert_eq!(status.running, None);
    }

    #[test]
    fn a_pipe_gap_or_a_busy_pipe_is_retried() {
        for kind in [ErrorKind::NotFound, ErrorKind::Other] {
            let gaps = vec![Err(kind.into()), Err(kind.into()), Ok(status_reply())];
            let (status, asked) = status_after(gaps, kind, true);
            assert_eq!(status.running, Some(true), "{kind:?}");
            assert_eq!((status.config_rev, asked), (3, 3));
        }
    }

    #[test]
    fn a_core_that_cannot_answer_is_not_reported_offline() {
        let timed_out = Response::Error {
            message: "超时".into(),
        };
        let (status, asked) = status_after(vec![Ok(timed_out)], ErrorKind::NotFound, true);
        assert_eq!((status.running, asked), (None, 1));
        for kind in [ErrorKind::PermissionDenied, ErrorKind::Other] {
            let (status, _) = status_after(vec![], kind, true);
            assert_eq!(status.running, None, "{kind:?}");
        }
    }

    /// 快速切换用户：管道归另一个用户的核心，自己会话里的核心并没有在运行。
    #[test]
    fn another_users_core_does_not_count_as_ours() {
        let (status, _) = status_after(vec![], ErrorKind::PermissionDenied, false);
        assert_eq!(status.running, Some(false));
    }

    #[test]
    fn a_quit_is_repeated_until_a_starting_core_hears_it() {
        // 核心握着互斥体，管道过一会儿才建好。
        let mut replies = [
            CoreReply::Offline("x".into()),
            CoreReply::Offline("x".into()),
            CoreReply::Handled(Outcome::Done),
        ]
        .into_iter();
        let reply = send_quit(|| replies.next().unwrap(), || true, || {});
        assert_eq!(reply, CoreReply::Handled(Outcome::Done));

        // 等着等着它自己退出了，或本来就没在运行。
        let alive = std::cell::Cell::new(3);
        let still_alive = || alive.replace(alive.get() - 1) > 0;
        let reply = send_quit(|| CoreReply::Offline("x".into()), still_alive, || {});
        assert!(matches!(reply, CoreReply::Offline(_)));

        // 一直不应答：不能谎报已退出。
        let reply = send_quit(|| CoreReply::Offline("x".into()), || true, || {});
        assert_eq!(reply, CoreReply::Failed("x".into()));
    }

    #[test]
    fn a_declined_elevation_brings_the_core_back_unelevated() {
        let mut started = 0;
        let mut start = |result| {
            started += 1;
            result
        };
        assert_eq!(elevate_or_fall_back(|| false, || start(Ok(()))), Ok(false));
        assert_eq!(
            elevate_or_fall_back(|| false, || start(Err("x".into()))),
            Err("x".into())
        );
        assert_eq!(elevate_or_fall_back(|| true, || start(Ok(()))), Ok(true));
        assert_eq!(started, 2, "提权成功时不该再起一个普通权限的核心");
    }

    /// 依次喂进一串询问结果，返回第一个结论。
    fn watch(probes: impl IntoIterator<Item = (QuitProbe, u32)>) -> Option<bool> {
        let mut watch = QuitWatch::default();
        probes
            .into_iter()
            .flat_map(|(p, n)| std::iter::repeat_n(p, n as usize))
            .find_map(|p| watch.step(p))
    }

    #[test]
    fn the_core_is_gone_once_the_pipe_stays_missing() {
        use QuitProbe::*;
        assert_eq!(watch([(Pending, 40), (Idle, 4), (Gone, 3)]), Some(true));
        // 两次连接之间的空档不算退出。
        assert_eq!(
            watch([
                (Pending, 5),
                (Gone, 1),
                (Pending, 5),
                (Gone, 2),
                (Pending, 1)
            ]),
            None
        );
    }

    #[test]
    fn giving_up_on_the_password_is_not_a_quit() {
        use QuitProbe::*;
        assert_eq!(watch([(Pending, 8), (Idle, QUIT_IDLE_POLLS)]), Some(false));
        // 一组通过、轮到下一组时会短暂不在等，不算取消。
        assert_eq!(
            watch([(Pending, 8), (Idle, 5), (Pending, 8), (Idle, 5)]),
            None
        );
    }

    /// 核心还报着在等密码，退出请求就还挂着：这时说取消，之后密码输对核心退出就没人重启它。
    #[test]
    fn waiting_for_the_password_never_times_out() {
        use QuitProbe::*;
        assert_eq!(watch([(Pending, QUIT_MAX_POLLS * 3)]), None);
        assert_eq!(
            watch([(Pending, QUIT_MAX_POLLS * 3), (Idle, 2), (Gone, 3)]),
            Some(true)
        );
        assert_eq!(
            watch([(Pending, QUIT_MAX_POLLS * 3), (Idle, QUIT_IDLE_POLLS)]),
            Some(false)
        );
    }

    /// 其余状态仍有上限，中间夹着等密码也不清零。
    #[test]
    fn an_unreadable_core_still_times_out() {
        use QuitProbe::*;
        assert_eq!(watch([(Unclear, QUIT_MAX_POLLS - 1)]), None);
        assert_eq!(watch([(Unclear, QUIT_MAX_POLLS)]), Some(false));
        assert_eq!(
            watch([(Unclear, QUIT_MAX_POLLS - 1), (Pending, 10), (Unclear, 1)]),
            Some(false)
        );
    }

    #[test]
    fn outcomes_reach_the_ui_in_snake_case() {
        assert_eq!(
            serde_json::to_string(&Outcome::AuthRequired).unwrap(),
            r#""auth_required""#
        );
    }
}
