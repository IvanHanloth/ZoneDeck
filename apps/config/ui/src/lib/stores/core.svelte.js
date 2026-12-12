// 与核心进程的往来：启动 / 重启 / 退出、监控的挂起与恢复、状态轮询。
//
// 「挂起监控」按理由计数：配置界面上多处会同时要求停用热键，最后一个理由
// 撤销后才真正恢复。停用期间持续心跳续期，核心据此在界面崩溃后自行恢复。

import {invoke} from "../ipc/index.js";
import {t} from "./i18n.svelte.js";
import * as analytics from "../services/analytics.js";
import {app, reportError} from "./app.svelte.js";
import {toast} from "./toast.svelte.js";
import {syncConfigFromCore} from "./save.svelte.js";
import {refreshWindows} from "./windows.svelte.js";
import {refreshTemporaryIfShown} from "./temporary.svelte.js";

// 按「理由」计数暂停核心监控，最后一个理由撤销后才恢复。

const suspenders = new Set();
let heartbeat = null;
/** 请求序号，防止慢应答覆盖后发的结果。 */
let monitorSeq = 0;

/** 最近一次停用请求的应答；探测热键占用要等它落地。 */
let suspended = Promise.resolve();

/**
 * 以 reason 为名义请求停用监控；同名重复请求是幂等的。
 * 返回的 promise 在核心确实撤掉热键后落定。
 */
export function suspendMonitoring(reason) {
  const first = suspenders.size === 0;
  suspenders.add(reason);
  if (first) suspended = applyMonitoring(false);
  return suspended;
}

/** 撤销某个停用理由；所有理由都撤销后才真正恢复监控。 */
export function resumeMonitoring(reason) {
  if (!suspenders.delete(reason) || suspenders.size > 0) return;
  applyMonitoring(true);
}

async function applyMonitoring(enabled) {
  const seq = ++monitorSeq;
  app.monitorPending = true;
  clearInterval(heartbeat);
  heartbeat = null;
  try {
    await invoke("set_hotkeys_enabled", { enabled });
  } catch (err) {
    toast(t("state.suspendFailed", { err }), true);
  }
  if (seq !== monitorSeq) return;
  app.monitorPending = false;
  // 停用期间持续心跳续期。
  if (!enabled) {
    heartbeat = setInterval(() => {
      invoke("set_hotkeys_enabled", { enabled: false }).catch(() => {});
    }, SUSPEND_HEARTBEAT_MS);
  }
  refreshStatus();
}

/** 心跳间隔，须显著小于核心的 SUSPEND_TIMEOUT_MS。 */
const SUSPEND_HEARTBEAT_MS = 4000;

/** 回读开机自启真实状态。 */
export async function refreshAutostart() {
  const v = await invoke("autostart_status");
  app.autostart = !!v?.enabled;
  app.autostartMethod = v?.method ?? null;
}

export async function startCore(elevated) {
  try {
    const accepted = await invoke("start_core", { elevated });
    if (accepted === false) return toast(t("state.elevationCancelled"), true);
    analytics.track("core_action", { action: "start", elevated });
    toast(t(elevated ? "state.coreStartingAdmin" : "state.coreStarting"));
    setTimeout(refreshStatus, 1200);
  } catch (err) {
    reportError(t("state.coreStartFailed"), err);
  }
}

export async function restartCore(elevated) {
  try {
    const accepted = await invoke("restart_core", { elevated });
    if (accepted === false) return toast(t("state.elevationCancelled"), true);
    analytics.track("core_action", { action: "restart", elevated });
    toast(t(elevated ? "state.coreRestartingAdmin" : "state.coreRestarting"));
    setTimeout(refreshStatus, 1500);
  } catch (err) {
    reportError(t("state.coreRestartFailed"), err);
  }
}

export async function quitCore() {
  try {
    await invoke("quit_core");
    analytics.track("core_action", { action: "quit" });
    toast(t("state.coreQuitRequested"));
    setTimeout(refreshStatus, 800);
  } catch (err) {
    toast(t("state.coreQuitFailed", { err }), true);
  }
}

export async function setAutostart(enabled, admin) {
  try {
    await invoke("set_autostart", { enabled, admin });
    app.autostart = enabled;
    // 计划任务可能回退到注册表。
    await refreshAutostart();
    toast(t(enabled ? "state.autostartOn" : "state.autostartOff"));
  } catch (err) {
    app.autostart = !enabled; // 失败回滚
    toast(t("state.autostartFailed", { err }), true);
  }
}

/** 回读免确认提权任务的状态。 */
export async function refreshAlwaysAdmin() {
  try {
    app.alwaysAdmin = await invoke("always_admin_status");
  } catch {
    app.alwaysAdmin = null;
  }
}

/**
 * 开关「始终以管理员身份运行」：注册或删除提权任务（可能弹一次 UAC），成功后才改配置。
 * 刚授权而核心还是普通权限时顺手重启它，这次重启走任务，不再弹窗。
 */
export async function setAlwaysAdmin(enabled) {
  try {
    const accepted = await invoke("set_always_admin", { enabled });
    if (accepted === false) return toast(t("state.elevationCancelled"), true);
    app.config.setting.always_admin = enabled;
    await refreshAlwaysAdmin();
    analytics.track("core_action", { action: "always_admin", enabled });
    toast(t(enabled ? "state.alwaysAdminOn" : "state.alwaysAdminOff"));
    if (enabled && app.status.running && !app.status.elevated) await restartCore(true);
  } catch (err) {
    toast(t("state.alwaysAdminFailed", { err }), true);
  }
}

/** 刷新核心状态；失败时视为核心离线。 */
export async function refreshStatus() {
  try {
    app.status = await invoke("core_status");
  } catch {
    app.status = {
      running: false,
      hidden: false,
      elevated: false,
      monitoring: false,
      auto_hide_enabled: false,
      active_deck: "",
      config_rev: 0,
    };
  }
  if (await syncConfigFromCore(app.status)) {
    toast(t("state.deckSwitchedByCore"));
    refreshWindows().catch(() => {});
  }
  // 临时窗口随核心状态一起回读，只在看得到它们的页面上。
  refreshTemporaryIfShown();
  // 核心在停用期间重启过，重新按下停用。
  if (suspenders.size > 0 && app.status.running && app.status.monitoring) {
    invoke("set_hotkeys_enabled", { enabled: false }).catch(() => {});
  }
  // 回读开机自启真实状态。
  try {
    await refreshAutostart();
  } catch {
    /* 忽略 */
  }
}

/** 启动轮询，返回停止函数；页面不可见时暂停。 */
export function startStatusPolling(intervalMs = 2000) {
  refreshStatus();
  const timer = setInterval(() => {
    if (document.visibilityState === "visible") refreshStatus();
  }, intervalMs);
  const onVisible = () => {
    if (document.visibilityState === "visible") refreshStatus();
  };
  document.addEventListener("visibilitychange", onVisible);
  return () => {
    clearInterval(timer);
    document.removeEventListener("visibilitychange", onVisible);
  };
}
