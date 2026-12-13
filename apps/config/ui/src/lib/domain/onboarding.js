// 新手引导的流程定义：两条路线各走哪几步、进度条怎么画、上一步与下一步是谁。
//
// 纯函数，不碰界面状态；store 与外壳据此导航和绘制进度。

/** 引导版本；走完或跳过时写进 config.onboarding.version。与 Rust 端的 ONBOARDING_VERSION 一致。 */
export const ONBOARDING_VERSION = 1;

/**
 * 两条路线的步骤顺序。首尾两步（欢迎 / 升级欢迎、完成）不占进度条，
 * 中间各步各占一段：全新安装 5 段，升级 3 段。
 */
export const STEPS = Object.freeze({
  fresh: Object.freeze(["welcome", "bind", "try", "workspaces", "sets", "power", "done"]),
  upgrade: Object.freeze(["upgrade", "workspaces", "sets", "power", "done"]),
});

/** 未知路线一律按全新安装处理。 */
function stepsOf(variant) {
  return STEPS[variant] ?? STEPS.fresh;
}

/** 配置里待走的引导路线："fresh"｜"upgrade"；无需引导时为 null。 */
export function pendingVariant(config) {
  const pending = config?.onboarding?.pending;
  return pending === "fresh" || pending === "upgrade" ? pending : null;
}

/** 某条路线的第一步。 */
export function firstStep(variant) {
  return stepsOf(variant)[0];
}

/**
 * 进度条：`total` 段，当前在第 `index` 段（从 1 数）。
 * 开场页 index 为 0（不显示进度条与标题栏的「跳过引导」），完成页为 total + 1（全部走完）。
 * 不在路线里的步骤按开场页处理。
 */
export function progress(variant, step) {
  const steps = stepsOf(variant);
  const total = steps.length - 2;
  const i = steps.indexOf(step);
  return { index: i < 0 ? 0 : i, total };
}

/** 下一步；已是最后一步或不在路线里时为 null。 */
export function nextStep(variant, step) {
  const steps = stepsOf(variant);
  const i = steps.indexOf(step);
  return i < 0 || i >= steps.length - 1 ? null : steps[i + 1];
}

/** 上一步；已是第一步或不在路线里时为 null。 */
export function prevStep(variant, step) {
  const steps = stepsOf(variant);
  const i = steps.indexOf(step);
  return i <= 0 ? null : steps[i - 1];
}

/** 路线里有没有这一步。 */
export function hasStep(variant, step) {
  return stepsOf(variant).includes(step);
}
