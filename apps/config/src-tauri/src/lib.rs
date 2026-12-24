//! 配置程序的后端：把界面能调的命令注册到 Tauri，并管好本进程自己的设施。
//!
//! 命令按主题分在 [`commands`] 下，每个模块一类事。跨类共用的零件另立两处：
//! [`paths`] 管本程序的目录与文件位置，[`core_proc`] 管与核心进程的往来。

mod analytics;
mod commands;
mod core_proc;
mod paths;
mod report;
mod surveys;
mod verhub;

use tauri::{Emitter, Manager};
use zonedeck_common::Config;

use paths::{config_path, log_dir};

/// 把阻塞工作丢到专用线程，避免阻塞 Tauri 异步运行时。
pub(crate) async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .expect("阻塞任务执行失败")
}

/// 与核心共用日志目录与等级设置。日志器每条记录单独开关文件追加，
/// 两个进程同时写同一份日志是安全的。
fn init_logging() {
    let config = Config::load(&config_path()).unwrap_or_default();
    zonedeck_platform::logging::init(
        log_dir(),
        config.setting.log_retention_days,
        zonedeck_platform::logging::Level::from_config(&config.setting.log_level),
    );
    zonedeck_platform::logging::install_panic_hook();
}

pub fn run() {
    init_logging();
    // 无窗口上报：不建窗口、不碰单实例，报完即退。须排在 Tauri 启动之前。
    if std::env::args()
        .skip(1)
        .any(|a| a == zonedeck_common::ARG_REPORT)
    {
        report::run_headless();
        return;
    }
    // 界面启动时顺手把核心攒下的用量报掉，不等它。
    report::start_from_ui();
    tauri::Builder::default()
        // 单实例：重复启动时激活已有窗口。必须是注册的第一个插件。
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
            if argv.iter().any(|a| a == zonedeck_common::ARG_RESTORE) {
                let _ = app.emit("open-restore", ());
            }
            if argv.iter().any(|a| a == zonedeck_common::ARG_ABOUT) {
                let _ = app.emit("open-about", ());
            }
        }))
        .manage(commands::hotkeys::CaptureState::default())
        // 失焦时结束录制：钩子本身已在非前台时放行按键，这里只是让界面同步复位。
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Focused(false) = event {
                let app = window.app_handle();
                if let Some(state) = app.try_state::<commands::hotkeys::CaptureState>()
                    && commands::hotkeys::stop_key_capture(state)
                {
                    let _ = app.emit("key-capture-stopped", ());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::windows::inspect_window,
            commands::config::load_config,
            commands::windows::pick_window,
            commands::config::save_config,
            commands::guard::guard_create,
            commands::guard::guard_verify,
            commands::windows::list_windows,
            commands::windows::window_icons,
            commands::windows::show_all_windows,
            commands::windows::show_windows,
            commands::windows::hide_windows,
            commands::power::freeze_pids,
            commands::power::resume_pids,
            commands::system::set_autostart,
            commands::system::autostart_status,
            commands::system::always_admin_status,
            commands::system::set_always_admin,
            core_proc::core_status,
            core_proc::switch_deck,
            core_proc::toggle_set,
            core_proc::temporary_windows,
            core_proc::start_core,
            core_proc::restart_core,
            core_proc::quit_core,
            commands::system::open_log_dir,
            commands::system::log_dates,
            commands::system::read_log,
            commands::system::open_program_dir,
            core_proc::set_hotkeys_enabled,
            commands::hotkeys::start_key_capture,
            commands::hotkeys::stop_key_capture,
            commands::hotkeys::key_labels,
            commands::hotkeys::hotkey_taken,
            commands::power::pssuspend_available,
            commands::power::power_stats,
            commands::power::reset_power_stats,
            commands::config::regex_breadth,
            commands::config::whitelist_builtins,
            commands::system::startup_action,
            commands::system::app_info,
            commands::system::backdrop_kind,
            commands::system::data_location,
            commands::system::open_external,
            commands::verhub::verhub_project_links,
            commands::verhub::verhub_check_update,
            commands::verhub::verhub_versions,
            commands::verhub::verhub_announcements,
            commands::verhub::verhub_feedback_options,
            commands::verhub::verhub_submit_feedback,
            commands::verhub::verhub_upload_log,
            commands::verhub::verhub_listen_surveys,
            commands::verhub::verhub_submit_survey,
            commands::verhub::verhub_dismiss_survey,
            commands::system::current_session_log,
            commands::analytics::analytics_track,
            commands::analytics::analytics_set_consent,
            commands::analytics::analytics_flush,
        ])
        .run(tauri::generate_context!())
        .expect("运行 ZoneDeck 配置程序时出错");
}
