// 新手引导的界面状态与导航：开着时整块盖住主界面，每步的动作直接改 app.config，
// 由 App.svelte 的自动保存落盘。路线与进度的规则在 domain/onboarding.js。

import {
  ONBOARDING_VERSION,
  firstStep,
  hasStep,
  nextStep,
  pendingVariant,
  prevStep,
} from "../domain/onboarding.js";
import {HIDDEN, RESTORED} from "../domain/onboardingTry.js";
import {tick} from "svelte";
import {app, goTab} from "./app.svelte.js";
import {scheduleSave} from "./save.svelte.js";
import {activeDeckId, deckById, deckRules} from "./decks.svelte.js";
import {reportOnboarding} from "./telemetry.svelte.js";

/** 本次引导打开的时刻，与是不是用户从「关于」页重新打开的；只用于统计。 */
let openedAt = 0;
let reopened = false;
/** 试按热键到过的最远阶段：none 没按 / hidden 藏起过 / restored 又恢复了；只用于统计。 */
let tried = "none";

/** 「试一试」每推进一个阶段记一次；只进不退，回头再按不会把成功抹掉。 */
export function markTried(phase) {
  if (phase === RESTORED || (phase === HIDDEN && tried === "none")) tried = phase;
}

export const onboarding = $state({
  /** 引导是否开着；开着时 App 用引导外壳替换主界面。 */
  open: false,
  /** 路线："fresh" 全新安装，"upgrade" 从 v3.2.0 升级。 */
  variant: "fresh",
  /** 当前步骤，取值见 STEPS。 */
  step: "welcome",
  /** 最近一次换步的方向：1 前进、-1 后退，决定进场动画朝哪边。 */
  dir: 1,
  /** 走过的步骤，「上一步」按它原路返回（跳过的步骤不再经过）。 */
  history: [],
});

/** 打开引导，从路线的第一步开始。关于页「重新打开新手引导」也走这里。 */
export function openOnboarding(variant = "fresh") {
  onboarding.variant = variant === "upgrade" ? "upgrade" : "fresh";
  onboarding.step = firstStep(onboarding.variant);
  onboarding.dir = 1;
  onboarding.history = [];
  onboarding.open = true;
  openedAt = Date.now();
  reopened = !pendingVariant(app.config);
  tried = "none";
}

/** 配置里有待走的引导就打开它；loadAll 之后调用一次。 */
export function maybeOpenOnboarding() {
  const variant = pendingVariant(app.config);
  if (variant) openOnboarding(variant);
}

/** 跳到本路线的某一步（向前）；不在路线里的步骤忽略。 */
export function go(step) {
  if (!hasStep(onboarding.variant, step) || step === onboarding.step) return;
  onboarding.history.push(onboarding.step);
  onboarding.dir = 1;
  onboarding.step = step;
}

/** 下一步；已在最后一步时等同于 finishOnboarding()。 */
export function next() {
  const step = nextStep(onboarding.variant, onboarding.step);
  if (step) go(step);
  else finishOnboarding();
}

/** 上一步：沿走过的路返回；没有记录时退回路线上的前一步。 */
export function back() {
  const step = onboarding.history.pop() ?? prevStep(onboarding.variant, onboarding.step);
  if (!step) return;
  onboarding.dir = -1;
  onboarding.step = step;
}

/** 引导结束时当前工作区绑没绑东西。 */
function activeDeckBound() {
  const rules = deckRules(deckById(activeDeckId()));
  return rules.windows.length + rules.processes.length > 0;
}

/**
 * 走完或跳过引导：记下已完成并立即保存，关掉引导回到工作区列表。
 * 匿名统计的征询此后才会弹出（它在引导开着时不显示）。
 */
export function finishOnboarding() {
  if (onboarding.open) {
    reportOnboarding({
      variant: onboarding.variant,
      outcome: onboarding.step === "done" ? "finished" : "skipped",
      last_step: onboarding.step,
      steps: onboarding.history.length + 1,
      seconds: Math.round((Date.now() - openedAt) / 1000),
      reopened,
      bound: activeDeckBound(),
      tried,
      hide_config_window: !!app.config?.setting?.hide_config_after_hide,
    });
  }
  if (app.config) {
    app.config.onboarding = {pending: "", version: ONBOARDING_VERSION};
    scheduleSave(0);
  }
  onboarding.open = false;
  goTab("home");
  // 按下的「开始使用 / 跳过引导」随引导卸下，焦点交给主界面的页面标题。
  if (typeof document !== "undefined") {
    tick().then(() => document.querySelector(".page-title, h1")?.focus({preventScroll: true}));
  }
}
