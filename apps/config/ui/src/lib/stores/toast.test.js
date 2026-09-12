import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { hideToast, runToastAction, toast, toastState } from "./toast.svelte.js";

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  hideToast();
  vi.useRealTimers();
});

describe("toast", () => {
  it("旧签名：第二个参数为 true 时按报错样式显示，留够 6 秒再收起", () => {
    toast("保存失败", true);
    expect(toastState).toMatchObject({ message: "保存失败", error: true, visible: true, action: null });
    vi.advanceTimersByTime(2600);
    expect(toastState.visible).toBe(true);
    vi.advanceTimersByTime(3400);
    expect(toastState.visible).toBe(false);
  });

  it("只传文案时是普通提示", () => {
    toast("已保存");
    expect(toastState.error).toBe(false);
    expect(toastState.action).toBe(null);
  });

  it("带动作时保留动作，6 秒内有效，超时后清空", () => {
    const run = vi.fn();
    toast("已改回全局", { action: { label: "撤销", run } });
    vi.advanceTimersByTime(5900);
    expect(toastState.visible).toBe(true);
    expect(toastState.action.label).toBe("撤销");
    vi.advanceTimersByTime(100);
    expect(toastState.visible).toBe(false);
    expect(toastState.action).toBe(null);
    expect(run).not.toHaveBeenCalled();
  });

  it("执行动作后收起，动作只执行一次", () => {
    const run = vi.fn();
    toast("已改回全局", { action: { label: "撤销", run } });
    runToastAction();
    runToastAction();
    expect(run).toHaveBeenCalledTimes(1);
    expect(toastState.visible).toBe(false);
  });

  it("新提示顶掉旧提示的动作，并重新计时", () => {
    toast("已改回全局", { action: { label: "撤销", run: () => {} } });
    vi.advanceTimersByTime(5000);
    toast("已保存");
    expect(toastState.action).toBe(null);
    vi.advanceTimersByTime(2500);
    expect(toastState.visible).toBe(true);
    vi.advanceTimersByTime(100);
    expect(toastState.visible).toBe(false);
  });

  it("要焦点只对带动作的提示生效", () => {
    toast("已保存", { focus: true });
    expect(toastState.focus).toBe(false);
    toast("已改回全局", { action: { label: "撤销", run: () => {} }, focus: true });
    expect(toastState.focus).toBe(true);
  });
});
