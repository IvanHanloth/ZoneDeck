import { describe, expect, it } from "vitest";
import { SCOPE_FIELDS, cellState, scopeColumns, toggleCell } from "./onboardingScope.js";

describe("scopeColumns", () => {
  const decks = [
    { id: "a", order: 0 },
    { id: "b", order: 1 },
    { id: "c", order: 2 },
  ];

  it("当前工作区排第一，最多两列", () => {
    expect(scopeColumns(decks, "c").map((d) => d.id)).toEqual(["c", "a"]);
  });

  it("只有一个工作区时只有一列", () => {
    expect(scopeColumns([{ id: "a" }], "a").map((d) => d.id)).toEqual(["a"]);
  });

  it("当前工作区找不到时按 order 取", () => {
    expect(scopeColumns(decks, "zz").map((d) => d.id)).toEqual(["a", "b"]);
    expect(scopeColumns(undefined, "a")).toEqual([]);
  });
});

describe("cellState", () => {
  it("没有覆盖时跟随全局", () => {
    expect(cellState({}, { mute_after_hide: true }, "mute_after_hide")).toEqual({ on: true, own: false });
  });

  it("覆盖为 null 视为跟随全局", () => {
    expect(cellState({ mute_after_hide: null }, { mute_after_hide: true }, "mute_after_hide")).toEqual({
      on: true,
      own: false,
    });
  });

  it("有覆盖时取覆盖值", () => {
    expect(cellState({ send_before_hide: true }, { send_before_hide: false }, "send_before_hide")).toEqual({
      on: true,
      own: true,
    });
  });
});

describe("toggleCell", () => {
  it("与全局不同就记为单独设置", () => {
    const ov = {};
    expect(toggleCell(ov, { auto_hide_enabled: false }, "auto_hide_enabled")).toBe(true);
    expect(ov).toEqual({ auto_hide_enabled: true });
  });

  it("翻回与全局相同也仍是单独设置", () => {
    const ov = { auto_hide_enabled: true };
    expect(toggleCell(ov, { auto_hide_enabled: false }, "auto_hide_enabled")).toBe(false);
    expect(ov).toEqual({ auto_hide_enabled: false });
  });

  it("不碰其他字段", () => {
    const ov = { mute_after_hide: false, hide_hotkey: "Ctrl+Q" };
    toggleCell(ov, { send_before_hide: false }, "send_before_hide");
    expect(ov).toEqual({ mute_after_hide: false, hide_hotkey: "Ctrl+Q", send_before_hide: true });
  });

  it("三个字段都是可单独设置的开关", () => {
    expect(SCOPE_FIELDS).toEqual(["mute_after_hide", "send_before_hide", "auto_hide_enabled"]);
  });
});
