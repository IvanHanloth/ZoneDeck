// release 下以窗口子系统编译（无控制台），debug 保留控制台。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::time::{Duration, Instant};

use zonedeck_agent::{AgentOptions, StartupConfig, forward_open_settings, run};
use zonedeck_common::ipc::{CORE_MUTEX_NAME, Command, PipeClient, Response};
use zonedeck_common::paths;
use zonedeck_platform::i18n::{self, Msg};
use zonedeck_platform::logging;
use zonedeck_platform::single_instance::SingleInstance;

/// 改名前的互斥体名，用于探测仍在运行的旧版核心。
const LEGACY_MUTEX_NAME: &str = "BossKey_SingleInstance_Mutex";
/// 提权重启时等待前一个实例退出的上限。须长过核心退出的最坏情形：
/// 解冻与通知两条队列各有排空时限，加起来近 20 秒。
const ELEVATED_HANDOVER_WAIT: Duration = Duration::from_secs(25);

/// 旧版核心仍在运行时弹窗提醒。此时日志尚不可用，语言跟随系统。
fn warn_legacy_core_running() {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MB_OK, MessageBoxW};
    use windows::core::PCWSTR;
    i18n::set_from_pref("");
    let to_wide = |s: &str| {
        s.encode_utf16()
            .chain(std::iter::once(0))
            .collect::<Vec<u16>>()
    };
    let title = to_wide(i18n::t(Msg::LegacyCoreRunningTitle));
    let body = to_wide(i18n::t(Msg::LegacyCoreRunningBody));
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(body.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OK | MB_ICONWARNING,
        );
    }
}

/// 一次性模式 `admin-task <动作>`：配置程序经 UAC 提权调用，
/// 注册或删除免确认提权任务，或改动需要管理员权限的开机自启。返回进程退出码；不是这个模式时返回 `None`。
fn run_admin_task_mode(args: &[String]) -> Option<i32> {
    use zonedeck_platform::autostart::{
        ADMIN_TASK_ARG, ADMIN_TASK_REGISTER, ADMIN_TASK_UNREGISTER, Autostart, ElevatedTask,
        run_admin_autostart,
    };
    let at = args.iter().position(|a| a == ADMIN_TASK_ARG)?;
    let action = args.get(at + 1)?;
    let requester = args.get(at + 2).map_or("", String::as_str);
    if let Ok(auto) = Autostart::standard()
        && let Some(code) = run_admin_autostart(&auto, action, requester)
    {
        return Some(code as i32);
    }
    let Ok(task) = ElevatedTask::standard() else {
        return Some(1);
    };
    let ok = match action.as_str() {
        ADMIN_TASK_REGISTER => task.register(),
        ADMIN_TASK_UNREGISTER => task.unregister(),
        _ => false,
    };
    Some(if ok { 0 } else { 1 })
}

/// 「始终以管理员身份运行」开着而本实例是普通权限：触发提权任务，让管理员实例来接管。
/// 返回是否已交接（调用方随即退出）。管理员实例没起来、任务没注册或已过期时留在普通权限继续运行。
fn hand_over_to_elevated() -> bool {
    use zonedeck_platform::autostart::{ElevatedTask, ElevatedTaskStatus};
    let Ok(task) = ElevatedTask::standard() else {
        return false;
    };
    match task.status() {
        ElevatedTaskStatus::Ready => {
            if task.run() {
                logging::info(
                    "已开启「始终以管理员身份运行」，交由提权任务拉起管理员实例，本实例退出",
                );
                true
            } else {
                logging::warn(
                    "已开启「始终以管理员身份运行」，但提权任务没能拉起管理员实例（可能被安全软件拦截），本次以普通权限运行",
                );
                false
            }
        }
        ElevatedTaskStatus::Stale => {
            logging::warn(
                "已开启「始终以管理员身份运行」，但提权任务指向的不是当前程序（程序挪过位置），本次以普通权限运行；请在配置界面重新授权",
            );
            false
        }
        ElevatedTaskStatus::Missing => {
            logging::warn(
                "已开启「始终以管理员身份运行」，但提权任务不存在，本次以普通权限运行；请在配置界面重新授权",
            );
            false
        }
    }
}

/// 正占着单实例的核心对让位请求的答复。
enum YieldReply {
    Accepted,
    Declined,
    /// 没问到：它可能还在启动、管道没建好，也可能正在退出。
    NoAnswer,
}

/// 管理员实例来晚了：触发任务的普通权限核心已等不及、自己跑了起来。请它让位再接管。
///
/// 它不答应就放弃，返回 `None`：继续排队的话，用户过一会儿退出核心，本实例反而顶上去，
/// 核心就关不掉了。
fn take_over_late<T>(
    mut acquire: impl FnMut() -> Option<T>,
    mut ask: impl FnMut() -> YieldReply,
    mut keep_waiting: impl FnMut() -> bool,
) -> Option<T> {
    let mut accepted = false;
    loop {
        if let Some(instance) = acquire() {
            return Some(instance);
        }
        if !accepted {
            match ask() {
                YieldReply::Accepted => accepted = true,
                YieldReply::Declined => return None,
                YieldReply::NoAnswer => {}
            }
        }
        if !keep_waiting() {
            return None;
        }
    }
}

fn ask_core_to_yield() -> YieldReply {
    match PipeClient::connect_default()
        .fast()
        .send(&Command::YieldToElevated)
    {
        Ok(Response::Yielding { accepted: true }) => YieldReply::Accepted,
        Ok(Response::Yielding { accepted: false }) => YieldReply::Declined,
        _ => YieldReply::NoAnswer,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(code) = run_admin_task_mode(&args) {
        std::process::exit(code);
    }

    // 旧品牌核心还在运行时不得继续：两个核心会抢热键，迁移还会搬走它的数据目录。
    // 探测必须先于 paths::locate()，后者一执行就触发迁移。
    let legacy_probe = SingleInstance::acquire(LEGACY_MUTEX_NAME);
    let legacy_running = legacy_probe.already_running();
    drop(legacy_probe);
    if legacy_running {
        warn_legacy_core_running();
        return;
    }

    let elevated_restart = args
        .iter()
        .any(|a| a == zonedeck_platform::autostart::ELEVATED_ARG);
    // 触发提权任务的一方正限时等着这一声，听到了才放心退出，所以赶在读配置之前。
    let arrived_late = elevated_restart
        && zonedeck_platform::process::elevation::is_elevated()
        && !zonedeck_platform::autostart::announce_elevated_arrival();

    // 数据目录只定位一次，配置、日志、恢复文件共用。
    let located = paths::locate();
    let data_dir = located.dir.clone();
    let config_path = data_dir.join(paths::CONFIG_FILE_NAME);

    // 配置只解析一次：这里取日志参数，随后原样交给 agent::run。
    let mut startup = StartupConfig::load(&config_path);
    let retention_days = startup.config.setting.log_retention_days;
    let log_level = logging::Level::from_config(&startup.config.setting.log_level);
    logging::init(
        data_dir.join(logging::LOG_DIR_NAME),
        retention_days,
        log_level,
    );
    logging::install_panic_hook();
    // 会话起始标记：不受输出等级过滤。
    logging::session_start(&format!(
        "核心启动 {}（配置 schema {}，日志等级 {}）｜数据目录: {}（{}）",
        zonedeck_common::APP_VERSION,
        zonedeck_common::APP_CONFIG_VERSION,
        log_level.as_config_str(),
        data_dir.display(),
        match located.kind {
            paths::DataDirKind::Installed => "安装版",
            paths::DataDirKind::Portable => "便携版",
            paths::DataDirKind::PortableFallback => "便携版，程序目录不可写，已回退",
        }
    ));
    if located.kind == paths::DataDirKind::PortableFallback {
        logging::warn(&format!(
            "程序目录 {} 无写入权限，设置改存到 {}。要让设置随程序目录携带，请把程序移到有写入权限的位置",
            located.program_dir.display(),
            data_dir.display()
        ));
    }

    let at_login = zonedeck_platform::autostart::launched_at_login(&args);

    // 提权重启时等待旧实例释放互斥后再接管。
    let instance = if arrived_late && startup.config.setting.always_admin {
        let deadline = Instant::now() + ELEVATED_HANDOVER_WAIT;
        let taken = take_over_late(
            || Some(SingleInstance::acquire(CORE_MUTEX_NAME)).filter(|i| !i.already_running()),
            ask_core_to_yield,
            || {
                std::thread::sleep(Duration::from_millis(100));
                Instant::now() < deadline
            },
        );
        let Some(instance) = taken else {
            logging::warn("管理员实例启动较晚，已有核心在运行且没有让位，本次启动退出");
            return;
        };
        instance
    } else if elevated_restart {
        logging::debug("以管理员身份重启，等待前一个实例释放单实例互斥体");
        SingleInstance::acquire_waiting(CORE_MUTEX_NAME, ELEVATED_HANDOVER_WAIT)
    } else {
        SingleInstance::acquire(CORE_MUTEX_NAME)
    };
    if instance.already_running() {
        if elevated_restart {
            logging::warn(&format!(
                "以管理员身份重启失败：等待 {ELEVATED_HANDOVER_WAIT:?} 后前一个实例仍在运行，本次启动退出，核心仍以原权限运行"
            ));
        } else if args.iter().any(|a| a == "smoke") {
            logging::warn("已有核心实例在运行，本次启动退出");
        } else if at_login {
            // 登录时被启动了两遍（比如既开了自启又在「启动」文件夹放了快捷方式），
            // 不是用户在找界面，不弹出来。
            logging::info("登录时重复启动，已有核心实例在运行，本次启动退出");
        } else {
            // 重复双击本该毫无反馈，转为打开配置界面，让用户看见核心确实在跑。
            logging::info("已有核心实例在运行，转为打开配置界面");
            if !forward_open_settings() {
                logging::warn(
                    "已有核心实例在运行，但打开配置界面失败：核心未应答且同目录下拉起配置程序未成功（可能缺失或被安全软件拦截）",
                );
            }
        }
        return;
    }

    // 带着 elevated 参数来的就是任务拉起的那个实例，不再触发，免得来回倒手。
    // 互斥体握到退出为止，管理员实例等它释放后接管。
    let smoke = args.iter().any(|a| a == "smoke");
    if startup.config.setting.always_admin
        && !elevated_restart
        && !smoke
        && !zonedeck_platform::process::elevation::is_elevated()
    {
        // 提权任务的参数是固定的，接管的实例无从得知这是登录时启动；
        // 先把更新后的版本记下，它就不会弹出配置界面。
        if at_login {
            startup.record_version(&config_path);
        }
        if hand_over_to_elevated() {
            return;
        }
    }

    let mut options = AgentOptions::standard(config_path);
    options.preloaded = Some(startup);
    options.at_login = at_login;
    if args.iter().any(|a| a == "smoke") {
        let ms = args
            .iter()
            .position(|a| a == "smoke")
            .and_then(|i| args.get(i + 1))
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(3000);
        options.auto_quit_ms = Some(ms);
        options.persist_migration = false;
        println!("冒烟模式: {ms} 毫秒后自动退出");
    }
    run(options);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 第 `free_at` 次尝试时互斥体才空出来；返回 `(是否接管, 问了几次)`。
    fn late(free_at: u32, replies: Vec<YieldReply>) -> (bool, u32) {
        let (mut tries, mut asked, mut rounds) = (0, 0, 0);
        let mut replies = replies.into_iter();
        let taken = take_over_late(
            || {
                tries += 1;
                (tries >= free_at).then_some(())
            },
            || {
                asked += 1;
                replies.next().unwrap_or(YieldReply::NoAnswer)
            },
            || {
                rounds += 1;
                rounds < 20
            },
        );
        (taken.is_some(), asked)
    }

    #[test]
    fn a_late_elevated_instance_asks_until_it_gets_an_answer() {
        use YieldReply::*;
        assert_eq!(late(1, vec![]), (true, 0), "没人占着就直接接管");
        assert_eq!(late(6, vec![NoAnswer, NoAnswer, Accepted]), (true, 3));
        assert_eq!(late(u32::MAX, vec![]), (false, 20), "一直没答复，到时放弃");
    }

    /// 对方不让位就走人，不在后面排队等着顶上去。
    #[test]
    fn a_refusal_ends_the_takeover_at_once() {
        use YieldReply::*;
        assert_eq!(late(3, vec![NoAnswer, Declined]), (false, 2));
    }
}
