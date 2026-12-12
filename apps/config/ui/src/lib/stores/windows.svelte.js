// 窗口相关：枚举现有窗口、补图标、屏幕捕获入规则，以及 pssuspend 检测。

import {invoke} from "../ipc/index.js";
import {t} from "./i18n.svelte.js";
import {addProcessRules, addWindowRules, hasProcessIdentity, iconPathsToFetch} from "../domain/grouping.js";
import {coveredByProgram} from "../domain/bindings.js";
import {app} from "./app.svelte.js";
import {toast} from "./toast.svelte.js";

export async function refreshWindows() {
  app.available = await invoke("list_windows");
  // 图标异步补充，失败不影响列表；各工作区的规则也要图标（首页预览用）。
  const rules = [
    ...(app.config?.window_rules || []),
    ...(app.config?.process_rules || []),
    ...(app.config?.decks || []).flatMap((d) => [
      ...(d.window_rules || []),
      ...(d.process_rules || []),
    ]),
  ];
  loadIcons([...app.available, ...rules]).catch(() => {});
}

/** 补齐这些窗口或规则的程序图标；已缓存的路径跳过。 */
export async function loadIcons(windows) {
  const paths = iconPathsToFetch(windows, app.icons);
  if (paths.length === 0) return;
  const fetched = await invoke("window_icons", { paths });
  for (const p of paths) {
    app.icons[p] = fetched[p] || null;
  }
}

/** 重新检测 pssuspend64.exe。 */
export async function refreshPssuspend() {
  try {
    app.pssuspend = !!(await invoke("pssuspend_available"));
    toast(t(app.pssuspend ? "state.pssuspendFound" : "state.pssuspendMissing"), !app.pssuspend);
  } catch (err) {
    toast(t("state.detectFailed", { err }), true);
  }
}

/** 打开程序目录，即 pssuspend64.exe 该放的位置。 */
export async function openProgramDir() {
  try {
    await invoke("open_program_dir");
  } catch (err) {
    toast(t("state.openDirFailed", { err }), true);
  }
}

/**
 * 窗口捕获：让用户在屏幕上指一个窗口，把它加进当前工作区的规则。
 *
 * `kind` 为 `"window"` 时绑这一个窗口，为 `"process"` 时绑它所属的进程——
 * 同一次捕获，落到哪张表由调用方决定。取消或已绑过时不改动配置。
 */
export async function captureIntoRules(kind = "window", target = null) {
  let picked = null;
  try {
    picked = await invoke("pick_window");
  } catch (err) {
    toast(t("state.pickFailed", { err }), true);
    return false;
  }
  if (!picked || !app.config) return false;

    // 规则落到指定工作区；不指定则写顶层（当前启用工作区的映像）。
    const rules = target ?? app.config;
  const name = picked.title || picked.process || "";
  if (kind === "process") {
    if (!hasProcessIdentity(picked)) {
      toast(t("state.pickNoProcess", { title: name }), true);
      return false;
    }
      const before = rules.process_rules.length;
      rules.process_rules = addProcessRules(rules.process_rules, [picked]);
      return reportCapture("process", rules.process_rules.length > before, picked.process || name);
  }

    // 所属程序已整个绑上，这个窗口本来就管着，不再多记一条
    if (coveredByProgram(rules.process_rules, picked, app.available)) {
        return reportCapture("window", false, name);
    }
    const before = rules.window_rules.length;
    rules.window_rules = addWindowRules(rules.window_rules, [picked], app.available);
    return reportCapture("window", rules.window_rules.length > before, name);
}

/** 捕获结果的统一提示；顺带把新绑目标的图标取回来。 */
function reportCapture(kind, added, name) {
  const key = added
    ? kind === "process"
      ? "state.pickAddedProcess"
      : "state.pickAdded"
    : "state.pickDuplicate";
  toast(t(key, { title: name }), !added);
  refreshWindows().catch(() => {});
  return added;
}

/** 打开调试用的窗口检查器；它自带交互，这里只等它结束。 */
export async function openInspector() {
  try {
    await invoke("inspect_window");
  } catch (err) {
    toast(t("state.pickFailed", { err }), true);
  }
}
