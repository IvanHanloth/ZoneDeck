import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../ipc/index.js", () => ({
  IN_TAURI: false,
  invoke: () => Promise.resolve(null),
}));

const { app } = await import("./app.svelte.js");
const { revertWithUndo } = await import("./override.svelte.js");
const { hideToast, runToastAction, toastState } = await import("./toast.svelte.js");

const config = () => ({
  global_scope: { mute_after_hide: true, auto_hide_time: 5, mouse: { middle: { enabled: true, clicks: 2 } } },
  decks: [
    {
      id: "a",
      name: "A",
      overrides: { mute_after_hide: false, auto_hide_time: 15, mouse: { middle: { enabled: false, clicks: 2 } } },
    },
  ],
});

describe("revertWithUndo", () => {
  beforeEach(() => {
    hideToast();
    app.config = config();
  });

  it("改回一行并弹出带「撤销」的提示，返回删掉的旧值", () => {
    const deck = app.config.decks[0];
    expect(revertWithUndo(deck, ["mute_after_hide"])).toEqual({ mute_after_hide: false });
    expect(deck.overrides).not.toHaveProperty("mute_after_hide");
    expect(toastState.visible).toBe(true);
    expect(toastState.action.label).toBe("撤销");
  });

  it("撤销写回旧值，嵌套对象也原样写回", () => {
    const deck = app.config.decks[0];
    revertWithUndo(deck, ["mouse"]);
    expect(deck.overrides).not.toHaveProperty("mouse");
    runToastAction();
    expect(deck.overrides.mouse).toEqual({ middle: { enabled: false, clicks: 2 } });
  });

  it("本来就跟随全局时什么都不做，也不弹提示", () => {
    expect(revertWithUndo(app.config.decks[0], ["hide_current"])).toEqual({});
    expect(toastState.visible).toBe(false);
  });

  it("撤销前整份重读过配置，写回到同一个工作区的新副本", () => {
    revertWithUndo(app.config.decks[0], ["mute_after_hide"]);
    app.config = config();
    delete app.config.decks[0].overrides.mute_after_hide;
    runToastAction();
    expect(app.config.decks[0].overrides.mute_after_hide).toBe(false);
  });

  it("键盘触发时要求把焦点移到「撤销」上", () => {
    revertWithUndo(app.config.decks[0], ["auto_hide_time"], { focus: true });
    expect(toastState.focus).toBe(true);
  });
});
