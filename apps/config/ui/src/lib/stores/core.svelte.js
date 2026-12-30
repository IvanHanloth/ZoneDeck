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
import {ERR_AUTH_CANCELLED} from "../domain/guard.js";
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
  app.autostartElevated = v?.admin ?? null;
}

/**
 * 「以管理员身份自启」开着，实际注册的却是普通权限（旧版本切换失败时会留下）。
 * 「始终以管理员身份运行」可用时，核心启动后会自己换成管理员，不算问题。
 */
export function autostartNeedsApproval() {
  const s = app.config?.setting;
  return (
    !!s?.autostart_admin &&
    app.autostart &&
    app.autostartElevated === false &&
    !(s.always_admin && app.alwaysAdmin === "ready")
  );
}

/** 打开配置界面时提醒一次权限不符的自启，点「重新授权」当场修好。 */
export async function remindAutostartApproval() {
  if (app.config?.setting?.always_admin) await refreshAlwaysAdmin();
  if (!autostartNeedsApproval()) return;
  toast(t("options.autostartAdminStale"), {
    error: true,
    action: { label: t("options.reauthorize"), run: () => setAutostart(true, true) },
  });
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

/** 核心等密码期间的轮询间隔。 */
const AUTH_POLL_MS = 600;
/** 跟进的上限；密码窗口一直开着没人理时，交回平常的轮询。 */
const AUTH_FOLLOW_MS = 120_000;
let authTimer = null;

/**
 * 核心在等访问密码：提示一声，并加快轮询，通过或取消后界面随即跟上。
 * 按键方式没有弹窗，所以提示不说「在弹出的窗口里输入」。
 */
export function awaitAuth() {
  toast(t("guard.pending"), { long: true });
  clearInterval(authTimer);
  const deadline = Date.now() + AUTH_FOLLOW_MS;
  authTimer = setInterval(async () => {
    const status = await invoke("core_status").catch(() => null);
    if (status?.auth_pending && Date.now() < deadline) return;
    clearInterval(authTimer);
    refreshStatus();
  }, AUTH_POLL_MS);
}

/** 正在等核心退出；期间不再重复请求。 */
let leaving = false;

/**
 * 下达会让核心退出的指令。核心要先验证访问密码时，后端一直等到它真的退出才返回，
 * 所以等待期间另行探问，及时提示用户。返回 `{ok, value}`；没做成时已提示过。
 */
async function leaveCore(cmd, args) {
  if (leaving) return { ok: false };
  leaving = true;
  let noticed = false;
  const probe = setInterval(async () => {
    const status = await invoke("core_status").catch(() => null);
    if (!leaving || noticed || !status?.auth_pending) return;
    noticed = true;
    toast(t("guard.pending"), { long: true });
  }, AUTH_POLL_MS);
  try {
    return { ok: true, value: await invoke(cmd, args) };
  } catch (err) {
    if (String(err) !== ERR_AUTH_CANCELLED) throw err;
    toast(t("guard.stillRunning"), true);
    return { ok: false };
  } finally {
    clearInterval(probe);
    leaving = false;
  }
}

export async function restartCore(elevated) {
  try {
    const { ok, value: accepted } = await leaveCore("restart_core", { elevated });
    if (!ok) return;
    if (accepted === false) {
      // 旧核心已经退出，后端改以普通权限把它拉了回来。
      toast(t("state.elevationCancelledRestarted"), true);
      setTimeout(refreshStatus, 1500);
      return;
    }
    analytics.track("core_action", { action: "restart", elevated });
    toast(t(elevated ? "state.coreRestartingAdmin" : "state.coreRestarting"));
    setTimeout(refreshStatus, 1500);
  } catch (err) {
    reportError(t("state.coreRestartFailed"), err);
  }
}

export async function quitCore() {
  try {
    const { ok } = await leaveCore("quit_core");
    if (!ok) return;
    analytics.track("core_action", { action: "quit" });
    toast(t("state.coreQuitRequested"));
    setTimeout(refreshStatus, 800);
  } catch (err) {
    toast(t("state.coreQuitFailed", { err }), true);
  }
}

export async function setAutostart(enabled, admin) {
  try {
    const accepted = await invoke("set_autostart", { enabled, admin });
    if (accepted === false) {
      toast(t("state.elevationCancelled"), true);
      await refreshAutostart().catch(() => {});
      return false;
    }
    app.autostart = enabled;
    // 计划任务可能回退到注册表。
    await refreshAutostart();
    toast(t(enabled ? "state.autostartOn" : "state.autostartOff"));
    return true;
  } catch (err) {
    toast(t("state.autostartFailed", { err }), true);
    app.autostart = !enabled; // 失败回滚
    // 再以实际状态为准：只改管理员权限失败时，原来的自启仍然开着。
    await refreshAutostart().catch(() => {});
    return false;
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

/** 连着这么多次没问出状态才显示「没有响应」；核心刚启动或忙一下不算。 */
const UNRESPONSIVE_AFTER = 3;
let misses = 0;

/**
 * 换上刚问到的状态。没问出来（running 为 null，或查询本身失败）不等于核心没在运行：
 * 留着上一次的状态，连着几次都这样才标记为无响应。
 */
function adoptStatus(status) {
  if (typeof status?.running === "boolean") {
    misses = 0;
    app.status = { ...status, unresponsive: false };
    return true;
  }
  misses += 1;
  app.status = {
    ...app.status,
    running: app.status?.running ? true : null,
    unresponsive: misses >= UNRESPONSIVE_AFTER,
  };
  return false;
}

/** 正在进行的刷新，以及排在它后面的那一次。 */
let refreshing = null;
let queued = null;

/**
 * 刷新核心状态。核心一次只应答一个连接，同时来的多次请求不并发去问：
 * 正在问的那次之后再问一次，由这些请求共用，读到的总是调用之后的状态。
 */
export function refreshStatus() {
  if (!refreshing) {
    refreshing = readStatus().finally(() => (refreshing = null));
    return refreshing;
  }
  queued ??= refreshing
    .catch(() => {})
    .then(() => {
      queued = null;
      return refreshStatus();
    });
  return queued;
}

/** 第一次发现核心没在运行后，隔这么久再确认一次：它可能正在换成管理员实例。 */
const ABSENT_CONFIRM_MS = 600;

/** 打开界面时调用：核心确实没在运行才拉起它。 */
export async function ensureCoreRunning() {
  await refreshStatus();
  if (app.status.running !== false) return;
  await new Promise((resolve) => setTimeout(resolve, ABSENT_CONFIRM_MS));
  await refreshStatus();
  if (app.status.running === false) await startCore(false);
}

async function readStatus() {
  const answered = adoptStatus(await invoke("core_status").catch(() => null));
  if (answered && (await syncConfigFromCore(app.status))) {
    // 还在等密码：核心只是把启用工作区改了回去，并没有切换。
    if (!app.status.auth_pending) toast(t("state.deckSwitchedByCore"));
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
