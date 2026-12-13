//! 窗口：枚举、捕获、图标、以及经核心隐藏 / 恢复。

use zonedeck_common::ipc::Command;
use zonedeck_common::model::WindowInfo;

use crate::blocking;
use crate::core_proc::{CoreReply, Outcome, ask_core};
use tauri::{AppHandle, Manager};

#[tauri::command]
pub async fn list_windows() -> Vec<WindowInfo> {
    blocking(|| {
        use zonedeck_domain::ports::WindowManager;

        zonedeck_platform::manager()
            .enumerate()
            .into_iter()
            // 配置窗口不归属任何工作区，核心也不会按规则动它；
            // 列出来只会让用户建出一条永不生效的规则。
            .filter(|w| !zonedeck_common::is_config_image(&w.process))
            .collect()
    })
    .await
}

/// 窗口捕获：用户在屏幕上指一个窗口，返回它的完整信息；取消时返回 `None`。
///
/// 捕获过程自带消息循环并占住整条线程，故走 `blocking`。配置窗口先收起来——
/// 挡在前面就没法去指别的窗口了——捕获结束再弹回来。返回的是枚举列表里的那一条，
/// 字段与「现有窗口」列表完全一致，建规则的路径照常共用。
#[tauri::command]
pub async fn pick_window(app: AppHandle) -> Option<WindowInfo> {
    let window = app.get_webview_window("main");
    if let Some(w) = &window {
        let _ = w.minimize();
    }
    let picked = pick_window_blocking().await;
    if let Some(w) = &window {
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    picked
}

/// 调试用的窗口检查器：信息铺开显示，点击锁定，按 C 复制，ESC 退出。
/// 全程不返回选中结果，纯粹给开发与反馈取数据用。
#[tauri::command]
pub async fn inspect_window(app: AppHandle) -> Result<(), String> {
    let window = app.get_webview_window("main");
    if let Some(w) = &window {
        let _ = w.minimize();
    }
    blocking(|| {
        zonedeck_picker::pick_window(zonedeck_picker::PickMode::Inspect);
    })
    .await;
    if let Some(w) = &window {
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    Ok(())
}

pub(crate) async fn pick_window_blocking() -> Option<WindowInfo> {
    blocking(|| {
        use zonedeck_domain::ports::WindowManager;
        let hwnd = zonedeck_picker::pick_window(zonedeck_picker::PickMode::Bind)?;
        let mgr = zonedeck_platform::manager();
        // 捕获到的窗口可能没被枚举收录（无标题、后台等），那就现场补一条。
        mgr.enumerate()
            .into_iter()
            .find(|w| w.hwnd == hwnd)
            .or_else(|| {
                let pid = mgr.window_pid(hwnd);
                Some(WindowInfo::new(
                    mgr.window_title(hwnd),
                    hwnd,
                    file_name_of(&mgr.process_path(pid)),
                    pid,
                    mgr.process_path(pid),
                ))
            })
    })
    .await
}

/// 路径的文件名部分，即映像名；路径为空时返回空串。
pub(crate) fn file_name_of(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// 批量提取可执行文件图标，返回 `路径 → PNG data URI`。
/// 没有图标或文件不存在的路径不出现在结果里。
#[tauri::command]
pub async fn window_icons(paths: Vec<String>) -> std::collections::HashMap<String, String> {
    blocking(move || {
        let mut icons = std::collections::HashMap::new();
        for path in paths {
            if path.is_empty() || icons.contains_key(&path) {
                continue;
            }
            if let Some(uri) = zonedeck_platform::ui::icon::icon_data_uri(&path) {
                icons.insert(path, uri);
            }
        }
        icons
    })
    .await
}

/// 全部显示。核心没在运行时报错：没有核心就没有被藏起来的窗口可恢复。
#[tauri::command]
pub async fn show_all_windows() -> Result<Outcome, String> {
    blocking(|| match ask_core(&Command::Show) {
        CoreReply::Handled(outcome) => Ok(outcome),
        CoreReply::Failed(message) | CoreReply::Offline(message) => Err(message),
    })
    .await
}

/// 恢复显示指定窗口（窗口恢复工具）；核心不在运行才直接对句柄 ShowWindow。
#[tauri::command]
pub async fn show_windows(hwnds: Vec<i64>) -> Result<Outcome, String> {
    blocking(move || {
        use zonedeck_domain::ports::WindowManager;
        window_op(
            &Command::ReleaseWindows {
                hwnds: hwnds.clone(),
            },
            || {
                let mgr = zonedeck_platform::manager();
                for h in hwnds {
                    mgr.show(h);
                }
            },
        )
    })
    .await
}

/// 隐藏指定窗口（窗口恢复工具），不施加静音 / 冻结；核心不在运行才直接隐藏。
#[tauri::command]
pub async fn hide_windows(hwnds: Vec<i64>) -> Result<Outcome, String> {
    blocking(move || {
        use zonedeck_domain::ports::WindowManager;
        window_op(
            &Command::AdoptWindows {
                hwnds: hwnds.clone(),
            },
            || {
                let mgr = zonedeck_platform::manager();
                for h in hwnds {
                    mgr.hide(h);
                }
            },
        )
    })
    .await
}

/// 把恢复工具的窗口操作交给核心；只有核心确实没在运行才用 `directly` 直接操作。
/// 核心在等密码或报了错都不能退回，否则受保护的窗口会绕过密码露出来。
fn window_op(command: &Command, directly: impl FnOnce()) -> Result<Outcome, String> {
    settle_window_op(ask_core(command), directly)
}

fn settle_window_op(reply: CoreReply, directly: impl FnOnce()) -> Result<Outcome, String> {
    match reply {
        CoreReply::Handled(outcome) => Ok(outcome),
        CoreReply::Failed(message) => Err(message),
        CoreReply::Offline(_) => {
            directly();
            Ok(Outcome::Done)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_absent_core_lets_windows_be_touched_directly() {
        let run = |reply| {
            let mut direct = false;
            let result = settle_window_op(reply, || direct = true);
            (result, direct)
        };
        assert_eq!(
            run(CoreReply::Handled(Outcome::AuthRequired)),
            (Ok(Outcome::AuthRequired), false)
        );
        assert_eq!(
            run(CoreReply::Failed("忙".into())),
            (Err("忙".into()), false)
        );
        assert_eq!(
            run(CoreReply::Offline("没有管道".into())),
            (Ok(Outcome::Done), true)
        );
    }
}
