import { describe, expect, it } from "vitest";
import { openLayer, tabTarget } from "./modal.js";

describe("openLayer", () => {
  it("后打开的在最上层，关掉后下一层回到顶上", () => {
    const a = openLayer();
    const b = openLayer();
    expect(a.top()).toBe(false);
    expect(b.top()).toBe(true);
    b.close();
    expect(a.top()).toBe(true);
    a.close();
  });

  it("先关下层不影响上层，重复关闭无副作用", () => {
    const a = openLayer();
    const b = openLayer();
    a.close();
    a.close();
    expect(b.top()).toBe(true);
    b.close();
    expect(b.top()).toBe(false);
  });
});

describe("tabTarget", () => {
  const items = ["a", "b", "c"];

  it("末项 Tab 回到首项，首项 Shift+Tab 跳到末项", () => {
    expect(tabTarget(items, "c", false)).toBe("a");
    expect(tabTarget(items, "a", true)).toBe("c");
  });

  it("中间项交给浏览器", () => {
    expect(tabTarget(items, "a", false)).toBeNull();
    expect(tabTarget(items, "b", false)).toBeNull();
    expect(tabTarget(items, "b", true)).toBeNull();
    expect(tabTarget(items, "c", true)).toBeNull();
  });

  it("焦点不在框内时按方向落到首项或末项", () => {
    expect(tabTarget(items, "outside", false)).toBe("a");
    expect(tabTarget(items, "outside", true)).toBe("c");
  });

  it("只有一项时两个方向都停在它身上", () => {
    expect(tabTarget(["a"], "a", false)).toBe("a");
    expect(tabTarget(["a"], "a", true)).toBe("a");
  });

  it("没有可聚焦元素时返回 null", () => {
    expect(tabTarget([], "a", false)).toBeNull();
  });
});
