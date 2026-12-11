import { describe, expect, it } from "vitest";
import { STAGE_MAX, boundCount, stageSlots, stashedDeck } from "./onboardingWorkspaces.js";

describe("stageSlots", () => {
  it("按窗口数给出同样多的摆位", () => {
    for (let n = 1; n <= STAGE_MAX; n++) expect(stageSlots(n)).toHaveLength(n);
  });

  it("超出上限按上限摆，0 或异常值给空表", () => {
    expect(stageSlots(9)).toHaveLength(STAGE_MAX);
    expect(stageSlots(0)).toEqual([]);
    expect(stageSlots(-2)).toEqual([]);
    expect(stageSlots(undefined)).toEqual([]);
  });

  it("每个摆位都落在可用区之内", () => {
    for (let n = 1; n <= STAGE_MAX; n++) {
      for (const s of stageSlots(n)) {
        expect(s.x).toBeGreaterThanOrEqual(0);
        expect(s.y).toBeGreaterThanOrEqual(0);
        expect(s.x + s.w).toBeLessThanOrEqual(100);
        expect(s.y + s.h).toBeLessThanOrEqual(100);
      }
    }
  });
});

describe("stashedDeck", () => {
  const decks = [{ id: "a" }, { id: "b" }, { id: "c" }];

  it("刚切走的那个优先", () => {
    expect(stashedDeck(decks, "a", "c")).toBe(decks[2]);
  });

  it("没有记录、记录失效或就是当前的，取第一个非当前的", () => {
    expect(stashedDeck(decks, "a")).toBe(decks[1]);
    expect(stashedDeck(decks, "b", "gone")).toBe(decks[0]);
    expect(stashedDeck(decks, "b", "b")).toBe(decks[0]);
  });

  it("只有一个工作区时没有可说的", () => {
    expect(stashedDeck([{ id: "a" }], "a")).toBeNull();
    expect(stashedDeck(null, "a")).toBeNull();
  });
});

describe("boundCount", () => {
  it("窗口规则与进程规则合计", () => {
    expect(boundCount({ window_rules: [{}, {}], process_rules: [{}] })).toBe(3);
    expect(boundCount({})).toBe(0);
    expect(boundCount(null)).toBe(0);
  });
});
