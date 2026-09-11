// 自动保存：改动即存（带 debounce），关窗前由 flushSave 兜底。
//
// 写盘前顺带做一次「正则是否过宽」的检查 —— 判定在后端，这里只决定
// 提不提醒、标不标红，不拦保存。

import {invoke} from "../ipc/index.js";
import {t} from "./i18n.svelte.js";
import {sanitizeConfig} from "../ui/sanitize.js";
import {createAutosave} from "../domain/autosave.js";
import {createBreadthGuard} from "../domain/regexcheck.js";
import * as analytics from "../services/analytics.js";
import {app, reportError} from "./app.svelte.js";

// 自动保存：改动即存，带 debounce；关窗前由 flushSave 兜底。

/** 正则过宽检查器；判定在后端。 */
const breadthGuard = createBreadthGuard((patterns) =>
  invoke("regex_breadth", { patterns }),
);

/** 弹窗关闭后要 resolve 的回调。 */
let broadRegexResolve = null;

function closeBroadRegex() {
  app.broadRegex = null;
  broadRegexResolve?.();
  broadRegexResolve = null;
}

/** 「仍然保存」：此后不再提醒、不再标红。 */
export function acknowledgeBroadRegex() {
  const patterns = (app.broadRegex ?? []).map((i) => i.pattern);
  breadthGuard.acknowledge(patterns);
  app.broadPatterns = new Set([...app.broadPatterns].filter((p) => !patterns.includes(p)));
  closeBroadRegex();
}

/** 「我知道了」：不再打断保存，但保留标红。 */
export function dismissBroadRegex() {
  breadthGuard.dismiss((app.broadRegex ?? []).map((i) => i.pattern));
  closeBroadRegex();
}

/** 写盘前的过宽正则检查；不拦保存，只决定此后提不提醒、标不标红。 */
async function warnOnBroadRegex(config) {
  const { broad, toWarn } = await breadthGuard.inspect(config);
  const patterns = new Set(broad.map((i) => i.pattern));
  // 用户改好、删掉或确认无误的正则，红框跟着消失。
  if (patterns.size > 0 || app.broadPatterns.size > 0) app.broadPatterns = patterns;
  if (toWarn.length === 0) return;
  app.broadRegex = toWarn;
  await new Promise((resolve) => {
    broadRegexResolve = resolve;
  });
}

/** 上一次落盘的配置，用来算出这次改了哪些功能项。 */
let trackedConfig = null;

const autosave = createAutosave(async () => {
  if (!app.config) return true;
  const config = sanitizeConfig($state.snapshot(app.config));
  await warnOnBroadRegex(config);
  app.saving = true;
  try {
    await invoke("save_config", { config });
    trackedConfig = analytics.trackConfigChanges(trackedConfig, config);
    return true;
  } catch (err) {
    reportError(t("state.saveFailed"), err);
    return false;
  } finally {
    app.saving = false;
  }
});

/** 安排一次自动保存；连续改动只在停顿后写一次盘。 */
export function scheduleSave(delayMs) {
  autosave.schedule(delayMs);
}

/** 立即写盘全部未落盘的改动；返回是否成功。关窗前调用。 */
export function flushSave() {
  return autosave.flush();
}

/** 是否还有未落盘的改动；状态回读不得覆盖它们。 */
export function hasUnsavedChanges() {
  return autosave.dirty;
}

/** 埋点的比较基线：启动时读到的配置不算「刚改过」。 */
export function resetTrackingBaseline(config) {
    trackedConfig = config;
}

/** 供状态轮询判断「用户还有没有没存的改动」。 */
export function isDirty() {
    return autosave.dirty;
}
