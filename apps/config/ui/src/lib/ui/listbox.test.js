import { describe, expect, it } from "vitest";
import { moveActive } from "./listbox.js";

describe("moveActive", () => {
  it("↑↓ 逐项移动", () => {
    expect(moveActive("ArrowDown", 1, 4)).toBe(2);
    expect(moveActive("ArrowUp", 1, 4)).toBe(0);
  });

  it("到头即停，不循环", () => {
    expect(moveActive("ArrowDown", 3, 4)).toBe(3);
    expect(moveActive("ArrowUp", 0, 4)).toBe(0);
  });

  it("Home / End 跳到首尾", () => {
    expect(moveActive("Home", 2, 4)).toBe(0);
    expect(moveActive("End", 1, 4)).toBe(3);
  });

  it("其他键不处理", () => {
    for (const key of ["Enter", " ", "Escape", "Tab", "a"]) {
      expect(moveActive(key, 1, 4), key).toBeNull();
    }
  });
});
