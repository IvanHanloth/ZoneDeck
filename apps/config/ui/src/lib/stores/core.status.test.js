import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn(async () => null));
vi.mock("../ipc/index.js", () => ({ IN_TAURI: false, invoke }));
vi.mock("../services/analytics.js", () => ({ track: vi.fn() }));

const { ensureCoreRunning, refreshStatus } = await import("./core.svelte.js");
const { app } = await import("./app.svelte.js");
const { hideToast } = await import("./toast.svelte.js");

const status = (running, more = {}) => ({
  running, hidden: false, elevated: false, monitoring: true, auto_hide_enabled: false,
  active_deck: "", config_rev: 0, hidden_sets: [], auth_pending: false, ...more,
});
const calls = (name) => invoke.mock.calls.filter(([cmd]) => cmd === name);

/** 依次回报这些状态，用完后重复最后一个；`Error` 表示查询本身失败。 */
function report(...states) {
  let last;
  invoke.mockImplementation(async (cmd) => {
    if (cmd !== "core_status") return null;
    last = states.length ? states.shift() : last;
    if (last instanceof Error) throw last;
    return last;
  });
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.clearAllMocks();
  app.status = status(null);
});

afterEach(async () => {
  await vi.runAllTimersAsync();
  hideToast();
  vi.useRealTimers();
});

describe("refreshStatus", () => {
  it("同时来的多次刷新不并发去问，后来的共用排在后面的一次", async () => {
    let open = 0;
    let most = 0;
    invoke.mockImplementation(async (cmd) => {
      if (cmd !== "core_status") return null;
      most = Math.max(most, ++open);
      await new Promise((r) => setTimeout(r, 50));
      open--;
      return status(true);
    });
    const all = Promise.all([refreshStatus(), refreshStatus(), refreshStatus(), refreshStatus()]);
    await vi.runAllTimersAsync();
    await all;
    expect(most).toBe(1);
    expect(calls("core_status")).toHaveLength(2);
  });

  it("排队的那次读到的是调用之后的状态", async () => {
    report(status(true, { hidden: false }), status(true, { hidden: true }));
    refreshStatus();
    await refreshStatus();
    expect(app.status.hidden).toBe(true);
  });

  it("没问出状态：在运行的仍算在运行，留着上一次的内容，连着三次才标记无响应", async () => {
    report(status(true, { elevated: true }), status(null), new Error("x"), status(null), status(true));
    await refreshStatus();
    for (const unresponsive of [false, false, true]) {
      await refreshStatus();
      expect(app.status).toMatchObject({ running: true, elevated: true, unresponsive });
    }
    await refreshStatus();
    expect(app.status).toMatchObject({ running: true, elevated: false, unresponsive: false });
  });
});

describe("ensureCoreRunning", () => {
  async function open() {
    const done = ensureCoreRunning();
    await vi.advanceTimersByTimeAsync(1000);
    await done;
  }

  it("连续两次确认没在运行才拉起，只拉一次", async () => {
    report(status(false));
    await open();
    expect(calls("start_core")).toEqual([["start_core", { elevated: false }]]);
  });

  it("在运行、随后上线、没有响应或查询失败时都不拉起", async () => {
    for (const states of [
      [status(true)],
      [status(false), status(true)],
      [status(null)],
      [status(false), status(null)],
      [new Error("x")],
    ]) {
      app.status = status(null);
      report(...states);
      await open();
      expect(calls("start_core")).toHaveLength(0);
    }
  });
});
