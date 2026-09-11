//! 匿名使用统计：埋点、同意状态、退出前落盘。

use crate::analytics;

/// 记一次功能使用事件；未获授权、或事件名没在 [`analytics::EVENTS`] 登记时直接丢弃。
#[tauri::command]
pub async fn analytics_track(event: String, props: Option<serde_json::Value>) {
    analytics::track(&event, props).await;
}

/// 应用采集授权：界面首次征求同意、以及设置页开关变动时调用。
#[tauri::command]
pub async fn analytics_set_consent(granted: bool) {
    analytics::apply_consent(Some(granted));
}

/// 把攒着的事件发出去；界面关窗前调一次，否则最后一批要等下次启动补发。
#[tauri::command]
pub async fn analytics_flush() {
    analytics::flush().await;
}
