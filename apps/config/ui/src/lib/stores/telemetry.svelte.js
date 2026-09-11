// 匿名使用统计：征求同意、功能采用快照。
//
// 未表态前一条都不发；撤回同意之后同样一条都不发，包括「撤回」这件事本身。

import * as analytics from "../services/analytics.js";
import {lang} from "./i18n.svelte.js";
import {app} from "./app.svelte.js";
import {scheduleSave} from "./save.svelte.js";
import {refreshStatus} from "./core.svelte.js";

/**
 * 报一次功能采用快照。「多少人在用某个功能」只能这么算——变更事件算出来的是
 * 改动次数，不是人数。管理员状态要等核心状态回读完才准。
 */
export async function trackFeatures() {
  await refreshStatus();
  analytics.trackFeatures(app.config, {
    locale: lang(),
    install: app.dataLocation?.kind ?? "unknown",
    elevated: !!app.status.elevated,
    autostart: !!app.autostart,
  });
}

/** 用户还没就匿名统计表过态，须先征求同意。 */
export function analyticsUnanswered() {
  return !!app.config && app.config.verhub?.analytics == null;
}

/**
 * 记下用户对匿名统计的选择；`source` 区分首次征询与设置页开关。
 * 先落到 SDK 再埋点：撤回之后的事件本就不该发出去。
 */
export async function setAnalyticsConsent(granted, source) {
  if (!app.config) return;
  const v = (app.config.verhub ??= {});
  v.analytics = granted;
  // 同意只在这台设备上报一次，就在点下同意的那一刻；之后的启动与反复开关都不再报。
  const firstYes = granted && !v.analytics_consent_sent;
  if (firstYes) v.analytics_consent_sent = true;
  scheduleSave(0);
  // 退出是用户不想再被记录，那就一条也不发，包括退出这件事本身。
  await analytics.setConsent(granted);
  if (!granted) return;
  if (firstYes) analytics.track("analytics_consent", { source });
  // 首次征询排在启动埋点之后，同意了就把这次的快照补上。
  if (source === "first_run") trackFeatures();
}
