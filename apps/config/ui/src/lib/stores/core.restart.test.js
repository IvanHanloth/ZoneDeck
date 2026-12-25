import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

// 有模块在加载时就会调用 invoke，默认须返回 promise。
const invoke = vi.hoisted(() => vi.fn(async () => null));
vi.mock("../ipc/index.js", () => ({ IN_TAURI: false, invoke }));
vi.mock("../services/analytics.js", () => ({ track: vi.fn() }));

const { restartCore } = await import("./core.svelte.js");
const { hideToast, toastState } = await import("./toast.svelte.js");
const { t } = await import("./i18n.svelte.js");
const analytics = await import("../services/analytics.js");

/** 重启返回 accepted，状态查询照常应答。 */
function reply(accepted) {
  invoke.mockImplementation(async (cmd) => {
    if (cmd === "restart_core") return accepted;
    if (cmd === "core_status") return { running: true, elevated: accepted, monitoring: true };
    return null;
  });
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.clearAllMocks();
});

afterEach(() => {
  hideToast();
  vi.useRealTimers();
});

describe("restartCore", () => {
  it("提权被拒：说明已改以普通权限重启，并回读状态", async () => {
    reply(false);
    await restartCore(true);
    expect(toastState).toMatchObject({
      message: t("state.elevationCancelledRestarted"),
      error: true,
    });
    expect(analytics.track).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1500);
    expect(invoke.mock.calls.filter(([cmd]) => cmd === "core_status")).toHaveLength(1);
  });

  it("提权成功：照常提示正在以管理员身份重启", async () => {
    reply(true);
    await restartCore(true);
    expect(toastState).toMatchObject({ message: t("state.coreRestartingAdmin"), error: false });
    expect(analytics.track).toHaveBeenCalledWith("core_action", { action: "restart", elevated: true });
  });
});
