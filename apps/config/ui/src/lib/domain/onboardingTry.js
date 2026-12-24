// 新手引导「试一试」一步的纯逻辑：按核心回报的隐藏状态推进阶段，
// 把当前工作区的规则排成「以下窗口将被隐藏」的条目，判断要不要提鼠标中键双击。

import {itemLabel} from "./decks.js";

/** 阶段：等你按键 → 已藏起 → 已恢复（成功）。 */
export const WAITING = "waiting";
export const HIDDEN = "hidden";
export const RESTORED = "restored";

/** 等了这么久还没藏起，就提示检查后台服务或换一个热键。 */
export const STUCK_AFTER_MS = 10_000;

/** 轮询核心状态的间隔。 */
export const POLL_MS = 500;

/**
 * 由上一阶段与核心此刻的 `hidden` 推出新阶段。
 * 藏起过一次再变回显示才算恢复成功；成功后再按，照样回到「已藏起」。
 */
export function nextPhase(phase, hidden) {
  if (hidden) return HIDDEN;
  return phase === HIDDEN || phase === RESTORED ? RESTORED : WAITING;
}

/** 条目最多列这么多，其余只记数量。 */
export const CHIP_MAX = 6;

/**
 * 工作区规则 → 条目。进程规则是整个程序，窗口规则是单个窗口，带正则的按名称匹配。
 * 返回 `{shown: [{key, kind, label, path}], extra}`，`kind` 为 "program" | "window" | "pattern"。
 */
export function boundChips(rules, max = CHIP_MAX) {
  const items = [
    ...(rules?.processes ?? []).map((rule, i) => ({kind: "process", rule, i})),
    ...(rules?.windows ?? []).map((rule, i) => ({kind: "window", rule, i})),
  ];
  const chips = items.map(({kind, rule, i}) => ({
    key: `${kind}:${i}`,
    kind: rule.regex != null ? "pattern" : kind === "process" ? "program" : "window",
    label: itemLabel({kind, rule}),
    path: rule.path || "",
  }));
  return {shown: chips.slice(0, max), extra: Math.max(0, chips.length - max)};
}

/** 热键字符串拆成键帽；空串得空数组。 */
export function comboKeys(combo) {
  return String(combo ?? "")
    .split("+")
    .map((k) => k.trim())
    .filter(Boolean);
}

/**
 * 按下热键会连这个引导窗口一起藏时，要提前说明的那句话的文案键；不会一起藏为 null。
 * 托盘图标也跟着消失时另说一句，免得用户去托盘里找。
 */
export function selfHideNotice(setting) {
  if (!setting?.hide_config_after_hide) return null;
  return setting.tray_enabled !== false && setting.hide_icon_after_hide
    ? "onboarding.try.selfHideTray"
    : "onboarding.try.selfHide";
}

/** 是否开着「双击鼠标中键」触发隐藏（不带修饰键），开着才提这一句。 */
export function middleDoubleClick(setting) {
  if (!setting || setting.mouse_enabled === false) return false;
  const middle = setting.mouse?.middle;
  return !!middle?.enabled && Number(middle.clicks) === 2 && !middle.modifiers;
}
