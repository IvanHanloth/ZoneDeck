//! VerHub：更新检查、公告、反馈、日志上报与快速调查。
//!
//! 具体协议在 [`crate::verhub`] 与 [`crate::surveys`]，这里只是把它接到界面能调的命令上。

use zonedeck_common::i18n::Lang;
use zonedeck_platform::i18n;

use crate::{surveys, verhub};
use zonedeck_platform::i18n::Msg;

use crate::commands::system::os_description;
use crate::paths::data_dir;

/// 服务端下发内容（版本说明 / 公告 / 项目信息）要用的语言标签：
/// 界面传什么用什么，缺省或无法识别时回落到当前生效语言。
pub(crate) fn content_locale(locale: Option<String>) -> String {
    locale
        .as_deref()
        .and_then(Lang::from_tag)
        .unwrap_or_else(i18n::lang)
        .tag()
        .to_string()
}

/// 项目公开链接（主页 / 仓库 / 文档等），带内存 + 磁盘缓存，有效期一天。
#[tauri::command]
pub async fn verhub_project_links(locale: Option<String>) -> Result<verhub::ProjectLinks, String> {
    let locale = content_locale(locale);
    verhub::project_links(&data_dir().join("verhub_cache.json"), Some(&locale))
        .await
        .map_err(|e| e.to_string())
}

/// 检查更新；`required=true` 即强制更新，界面须阻断使用。
#[tauri::command]
pub async fn verhub_check_update(
    include_preview: bool,
    locale: Option<String>,
) -> Result<verhub::CheckUpdate, String> {
    let locale = content_locale(locale);
    verhub::check_update(env!("CARGO_PKG_VERSION"), include_preview, Some(&locale))
        .await
        .map_err(|e| e.to_string())
}

/// 版本列表（从新到旧），「关于」页的更新日志用。
#[tauri::command]
pub async fn verhub_versions(
    limit: u32,
    locale: Option<String>,
) -> Result<Vec<verhub::Version>, String> {
    let locale = content_locale(locale);
    verhub::versions(limit.clamp(1, 100), Some(&locale))
        .await
        .map_err(|e| e.to_string())
}

/// 公告列表（本平台、本版本可见的，从新到旧）。
#[tauri::command]
pub async fn verhub_announcements(
    limit: u32,
    locale: Option<String>,
) -> Result<Vec<verhub::Announcement>, String> {
    let locale = content_locale(locale);
    verhub::announcements(limit.clamp(1, 50), env!("CARGO_PKG_VERSION"), Some(&locale))
        .await
        .map_err(|e| e.to_string())
}

/// 反馈提交选项，供前端决定是否显示「转换为 Issue」。
#[tauri::command]
pub async fn verhub_feedback_options() -> Result<verhub::FeedbackOptions, String> {
    verhub::feedback_options().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn verhub_submit_feedback(
    content: String,
    rating: Option<u8>,
    contact: String,
    forward_to_github: bool,
) -> Result<(), String> {
    if content.trim().is_empty() {
        return Err(i18n::t(Msg::ErrFeedbackEmpty).to_string());
    }
    let contact = verhub::normalize_contact(&contact);
    if forward_to_github && contact.is_none() {
        return Err(i18n::t(Msg::ErrFeedbackContactRequired).to_string());
    }
    let custom_data = serde_json::json!({
        "app_version": env!("CARGO_PKG_VERSION"),
        "os": os_description(),
    });
    verhub::submit_feedback(
        content,
        rating.map(|r| r.clamp(1, 5)),
        contact,
        forward_to_github,
        custom_data,
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn verhub_upload_log(content: String) -> Result<(), String> {
    let device_info = serde_json::json!({
        "app_version": env!("CARGO_PKG_VERSION"),
        "os": os_description(),
    });
    verhub::upload_log(&content, device_info)
        .await
        .map_err(|e| e.to_string())
}

/// 开始接收快速调查；界面加载完与切换语言后各调一次。须为异步命令：
/// SDK 要在 tokio 运行时里登记回调。
#[tauri::command]
pub async fn verhub_listen_surveys(app: tauri::AppHandle, locale: Option<String>) {
    surveys::listen(app, content_locale(locale));
}

/// 提交一条调查的答案，键为题目 key。
#[tauri::command]
pub async fn verhub_submit_survey(
    id: String,
    answers: serde_json::Map<String, serde_json::Value>,
) -> Result<(), surveys::SubmitError> {
    surveys::submit(&id, answers).await
}

/// 用户没作答就关掉了调查。
#[tauri::command]
pub async fn verhub_dismiss_survey(id: String) {
    surveys::dismiss(&id);
}
