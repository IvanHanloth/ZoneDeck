import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn(async () => null));
vi.mock("../ipc/index.js", () => ({ IN_TAURI: false, invoke }));
vi.mock("../services/analytics.js", () => ({ track: vi.fn() }));

const { autostartNeedsApproval, remindAutostartApproval, setAutostart } = await import(
  "./core.svelte.js"
);
const { app } = await import("./app.svelte.js");
const { hideToast, runToastAction, toastState } = await import("./toast.svelte.js");
const { t } = await import("./i18n.svelte.js");

/** 改动自启返回 accepted；登录时实际的权限为 admin。 */
function reply({ accepted = true, admin = false, elevatedTask = "missing" } = {}) {
  invoke.mockImplementation(async (cmd) => {
    if (cmd === "set_autostart") return accepted;
    if (cmd === "autostart_status") return { enabled: true, method: "task", admin };
    if (cmd === "always_admin_status") return elevatedTask;
    return null;
  });
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.clearAllMocks();
  app.config = { setting: { autostart_admin: true, always_admin: false } };
  app.autostart = true;
  app.autostartElevated = false;
  app.alwaysAdmin = null;
});

afterEach(() => {
  hideToast();
  vi.useRealTimers();
});

describe("setAutostart", () => {
  it("用户拒绝 UAC：返回 false，提示已取消，原来的自启仍显示开着", async () => {
    reply({ accepted: false });
    expect(await setAutostart(true, true)).toBe(false);
    expect(toastState).toMatchObject({ message: t("state.elevationCancelled"), error: true });
    expect(app.autostart).toBe(true);
  });

  it("授权成功：回读到管理员权限，不再需要授权", async () => {
    reply({ admin: true });
    expect(await setAutostart(true, true)).toBe(true);
    expect(app.autostartElevated).toBe(true);
    expect(autostartNeedsApproval()).toBe(false);
  });
});

describe("remindAutostartApproval", () => {
  it("开关开着却是普通权限：提示，点重新授权即以管理员重新注册", async () => {
    reply({ admin: true });
    await remindAutostartApproval();
    expect(toastState).toMatchObject({ message: t("options.autostartAdminStale"), visible: true });
    runToastAction();
    expect(invoke).toHaveBeenCalledWith("set_autostart", { enabled: true, admin: true });
  });

  it("权限读不出来、没开自启或没要求管理员时不打扰", async () => {
    app.autostartElevated = null;
    await remindAutostartApproval();
    app.autostartElevated = false;
    app.autostart = false;
    await remindAutostartApproval();
    app.autostart = true;
    app.config.setting.autostart_admin = false;
    await remindAutostartApproval();
    expect(toastState.visible).toBe(false);
  });

  it("「始终以管理员身份运行」可用时不提示，授权失效时照样提示", async () => {
    app.config.setting.always_admin = true;
    reply({ elevatedTask: "ready" });
    await remindAutostartApproval();
    expect(toastState.visible).toBe(false);
    reply({ elevatedTask: "stale" });
    await remindAutostartApproval();
    expect(toastState.visible).toBe(true);
  });
});
