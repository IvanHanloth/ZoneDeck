// 界面配置副本与磁盘的往来：改动即存（带 debounce，关窗前由 flushSave 兜底）；
// 核心自行写过配置时整份重读，保存前发现会盖掉核心的写入就改为重读并提示。
// 写盘前顺带做一次「正则是否过宽」的检查，只决定提不提醒、标不标红，不拦保存。

import {invoke} from "../ipc/index.js";
import {t} from "./i18n.svelte.js";
import {sanitizeConfig} from "../ui/sanitize.js";
import {createAutosave} from "../domain/autosave.js";
import {coreRestarted, needsReload, saveWouldOverwrite} from "../domain/coreSync.js";
import {sameValue} from "../domain/scope.js";
import {AUTH_REQUIRED, ERR_GUARD_LOCKED} from "../domain/guard.js";
import {normalizeGestures} from "../domain/gestures.js";
import {createBreadthGuard} from "../domain/regexcheck.js";
import * as analytics from "../services/analytics.js";
import {app, reportError} from "./app.svelte.js";
import {toast} from "./toast.svelte.js";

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

/** 界面副本对应的核心配置版本（`config_rev`）；null 表示尚未与核心对齐。 */
let syncedRev = null;

/**
 * 核心按住了这次切换、会把启用工作区改回去的那个 id；没有为 null。
 * 重读时据此认出「只是改了回去」，不当成核心自行切换。
 */
let revertsTo = null;

/** 最近一次保存里的工作区切换是否被核心按住：没执行，或在等密码。 */
export function switchHeld() {
  return revertsTo !== null;
}

/** 换上从磁盘读回的配置并记下它对应的核心配置版本；内容没变时不替换副本。 */
function adoptLoaded(config, rev) {
  syncedRev = rev;
  trackedConfig = sanitizeConfig(structuredClone(config));
  normalizeGestures(config);
  if (!sameValue(config, $state.snapshot(app.config))) app.config = config;
}

/** 磁盘上的配置是不是仍是界面副本的基线，即这之后没人再写过盘。 */
function matchesTracked(config) {
  return sameValue(sanitizeConfig(structuredClone(config)), trackedConfig);
}

/** 后端拒绝了这次保存（动了没输对密码的访问密码）：换回磁盘上的那份，界面与它一致，也就不会再重试。 */
async function rejectedByGuard(status) {
  const loaded = await invoke("load_config").catch(() => null);
  if (!loaded?.config) return reportError(t("state.saveFailed"));
  adoptLoaded(loaded.config, status?.running ? status.config_rev : syncedRev);
  toast(t("guard.saveRejected"), true);
}

const autosave = createAutosave(async () => {
  if (!app.config) return true;
  const config = sanitizeConfig($state.snapshot(app.config));
  // 与最近一次读回或写入的内容相同：没有要落盘的改动，重读引出的回写到此为止。
  if (sameValue(config, trackedConfig)) return true;
  await warnOnBroadRegex(config);
  // 核对紧挨着写盘：弹窗期间核心也可能写过配置。
  const status = await invoke("core_status").catch(() => null);
  // 核心换了实例，版本从头数起：先重读磁盘对齐，新实例写过盘就按被盖掉处理。
  if (coreRestarted(status, syncedRev)) {
    const loaded = await invoke("load_config").catch(() => null);
    if (!loaded?.config) {
      reportError(t("state.saveFailed"));
      return false;
    }
    if (!matchesTracked(loaded.config)) {
      adoptLoaded(loaded.config, status.config_rev);
      toast(t("state.coreChangedConfig"), true);
      return false;
    }
    syncedRev = status.config_rev;
  }
  if (saveWouldOverwrite(status, syncedRev)) {
    const loaded = await invoke("load_config").catch(() => null);
    if (loaded?.config) adoptLoaded(loaded.config, status.config_rev);
    toast(t("state.coreChangedConfig"), true);
    return false;
  }
  app.saving = true;
  try {
    const result = await invoke("save_config", { config });
    if (status?.running) syncedRev = status.config_rev;
    const active = (status?.running && status.active_deck) || trackedConfig?.active_deck;
    trackedConfig = analytics.trackConfigChanges(trackedConfig, config);
    // 已落盘，但核心要先验证密码才换工作区，或要不了密码而回绝；它会把启用工作区改回去，由状态轮询跟上。
    const pending = result?.outcome === AUTH_REQUIRED;
    revertsTo = (pending || result?.message) && active !== config.active_deck ? active : null;
    if (pending) toast(t("guard.pending"), { long: true });
    else if (result?.message) toast(result.message, true);
    return true;
  } catch (err) {
    if (String(err) === ERR_GUARD_LOCKED) {
      await rejectedByGuard(status);
      return false;
    }
    reportError(t("state.saveFailed"), err);
    return false;
  } finally {
    app.saving = false;
  }
});

/**
 * 核心侧写过配置（切换工作区、托盘开关、收录窗口）时整份重读；有未保存的改动时以界面为准，
 * 由保存前的检查兜底。返回核心是否自行换了启用工作区；只是把没切成的改回去不算。
 */
export async function syncConfigFromCore(status) {
  // 核心离线期间可能换了实例，重新上线后先对齐一次。
  if (status?.running === false) syncedRev = null;
  if (!needsReload(status, app.config, autosave.dirty, syncedRev)) return false;
  const loaded = await invoke("load_config").catch(() => null);
  if (!loaded?.config || autosave.dirty) return false;
  // 等待期间另一次重读可能已经换上了，比的是此刻的。
  const before = app.config.active_deck;
  adoptLoaded(loaded.config, status.config_rev);
  const { active_deck: now } = loaded.config;
  if (now === before) return false;
  const reverted = now === revertsTo;
  revertsTo = null;
  return !reverted;
}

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
