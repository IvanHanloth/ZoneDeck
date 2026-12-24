// Verhub（版本 / 公告 / 反馈 / 日志 / 调查）的前端封装；HTTP 在 Rust 侧完成。

import { invoke } from "../ipc/index.js";
import { lang, t } from "../stores/i18n.svelte.js";
import { toast } from "../stores/toast.svelte.js";

// 服务端下发的文本按界面语言取译文；没有对应译文时服务端回落默认内容。

/** 项目公开链接；后端带缓存。 */
export function projectLinks() {
  return invoke("verhub_project_links", { locale: lang() });
}

/** 检查更新。返回 { should_update, required, target_version, latest_version, … }。 */
export function checkUpdate(includePreview = false) {
  return invoke("verhub_check_update", { includePreview, locale: lang() });
}

/** 版本列表（从新到旧），更新日志用。 */
export function versions(limit = 50) {
  return invoke("verhub_versions", { limit, locale: lang() });
}

/**
 * 更新日志要展示的版本：当前版本及更早的；比当前新的归更新提示管。
 * 预览版只在当前就是它、或用户选择接收预览版时保留。列表里找不到当前版本时原样返回。
 */
export function changelogOf(list, current, includePreview = false) {
  const all = Array.isArray(list) ? list : [];
  const at = all.findIndex((v) => v.version === current);
  return (at < 0 ? all : all.slice(at)).filter(
    (v) => !v.is_preview || includePreview || v.version === current,
  );
}

/** 公告列表（从新到旧，已滤掉隐藏公告）。 */
export function announcements(limit = 20) {
  return invoke("verhub_announcements", { limit, locale: lang() });
}

/** 反馈提交选项。返回 { github_forward_available, contact_required_for_forward }。 */
export function feedbackOptions() {
  return invoke("verhub_feedback_options");
}

/** 提交反馈；rating 为 1..5 或 null，forwardToGithub 为 true 时 contact 必填。 */
export function submitFeedback({ content, rating = null, contact = "", forwardToGithub = false }) {
  return invoke("verhub_submit_feedback", { content, rating, contact, forwardToGithub });
}

/** 上报日志。 */
export function uploadLog(content) {
  return invoke("verhub_upload_log", { content });
}

/** 开始接收快速调查；该弹出时后端发来 `survey` 事件。 */
export function listenSurveys() {
  return invoke("verhub_listen_surveys", { locale: lang() });
}

/** 提交调查答案，键为题目 key；失败时抛出 { message, retryable }。 */
export function submitSurvey(id, answers) {
  return invoke("verhub_submit_survey", { id, answers });
}

/** 没作答就关掉了调查。 */
export function dismissSurvey(id) {
  return invoke("verhub_dismiss_survey", { id });
}

/** 核心最近一次运行的日志，后端已压到上报预算内。 */
export function currentSessionLog() {
  return invoke("current_session_log");
}

/** 用系统浏览器打开外链。 */
export function openExternal(url) {
  return invoke("open_external", { url });
}

/** 用系统浏览器打开外链，失败时弹出提示。 */
export async function openExternalOrToast(url) {
  try {
    await openExternal(url);
  } catch (err) {
    toast(t("options.openLinkFailed", { err }), true);
  }
}

/**
 * 版本的下载地址：优先 Windows 链接，其次首个链接，最后回退 download_url。
 * 只接受 https；全部不合格时返回空串。
 */
export function downloadUrl(version) {
  if (!version) return "";
  const isHttps = (u) => typeof u === "string" && /^https:\/\//i.test(u.trim());
  const links = (version.download_links || []).filter((l) => isHttps(l?.url));
  const win = links.find((l) => l.platform === "windows");
  const picked = (win || links[0])?.url;
  if (picked) return picked;
  return isHttps(version.download_url) ? version.download_url : "";
}

/** 格式化时间戳（秒或毫秒）为当前界面语言下的日期。 */
export function formatTime(ts) {
  if (!ts) return "";
  const ms = ts < 1e12 ? ts * 1000 : ts;
  return new Date(ms).toLocaleDateString(lang(), {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
  });
}
