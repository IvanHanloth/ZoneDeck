import { describe, expect, it } from "vitest";
import {
  TRAY_MAX_DECKS,
  doneHotkeys,
  hotkeyKeys,
  mouseGestures,
  trayPreview,
} from "./onboardingDone.js";

describe("hotkeyKeys", () => {
  it("按 + 拆成键帽，空值为空数组", () => {
    expect(hotkeyKeys("Ctrl+Alt+C")).toEqual(["Ctrl", "Alt", "C"]);
    expect(hotkeyKeys("")).toEqual([]);
    expect(hotkeyKeys(undefined)).toEqual([]);
  });
});

describe("doneHotkeys", () => {
  const config = {
    hotkey: { hide_hotkey: "Ctrl+Q", close_hotkey: "Win+Esc" },
    decks: [
      { id: "work", order: 1, hotkey: "Alt+2" },
      { id: "default", order: 0, hotkey: "Alt+1" },
      { id: "idle", order: 2, hotkey: "" },
    ],
    sets: [{ id: "chat", order: 0, hotkey: "Ctrl+Alt+C" }, { id: "music", order: 1 }],
  };

  it("只列已设置的，顺序为隐藏、工作区（按 order）、程序集、退出", () => {
    expect(doneHotkeys(config).map((r) => [r.kind, r.hotkey, r.group?.id])).toEqual([
      ["hide", "Ctrl+Q", undefined],
      ["deck", "Alt+1", "default"],
      ["deck", "Alt+2", "work"],
      ["set", "Ctrl+Alt+C", "chat"],
      ["close", "Win+Esc", undefined],
    ]);
  });

  it("什么都没设置时为空", () => {
    expect(doneHotkeys({ hotkey: { hide_hotkey: "", close_hotkey: "" } })).toEqual([]);
    expect(doneHotkeys(null)).toEqual([]);
  });
});

describe("mouseGestures", () => {
  const mouse = {
    left: { enabled: false, clicks: 1 },
    middle: { enabled: true, clicks: 2, modifiers: "" },
    side1: { enabled: true, clicks: 1, modifiers: "Ctrl" },
    multi_click_ms: 350,
  };

  it("总开关开着时列出启用的按键，顺序同鼠标图示", () => {
    expect(mouseGestures(mouse, true).map((g) => g.key)).toEqual(["middle", "side1"]);
  });

  it("总开关关着或缺配置时为空", () => {
    expect(mouseGestures(mouse, false)).toEqual([]);
    expect(mouseGestures(undefined, true)).toEqual([]);
  });
});

describe("trayPreview", () => {
  it("标出当前工作区与显示着的程序集，超出上限的省略", () => {
    const decks = Array.from({ length: TRAY_MAX_DECKS + 2 }, (_, i) => ({ id: `d${i}`, order: i }));
    const got = trayPreview(
      { decks, active_deck: "d1", sets: [{ id: "a", order: 0 }, { id: "b", order: 1 }] },
      ["b"],
    );
    expect(got.decks).toHaveLength(TRAY_MAX_DECKS);
    expect(got.decks.filter((d) => d.active).map((d) => d.group.id)).toEqual(["d1"]);
    expect(got.sets.map((s) => [s.group.id, s.visible])).toEqual([
      ["a", true],
      ["b", false],
    ]);
  });
});
