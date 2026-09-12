import { describe, expect, it } from "vitest";
import { closeOnFocusOut, openLayer, tabTarget } from "./modal.js";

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

  it("框内的下拉展开时 Esc 先归下拉，焦点循环仍归对话框", () => {
    const dialog = openLayer();
    const popup = openLayer({ popup: true });
    expect(popup.top()).toBe(true);
    expect(dialog.top()).toBe(false);
    expect(dialog.topModal()).toBe(true);
    popup.close();
    expect(dialog.top()).toBe(true);
    dialog.close();
  });

  it("先于对话框展开的下拉不在最上层", () => {
    const popup = openLayer({ popup: true });
    const dialog = openLayer();
    expect(popup.top()).toBe(false);
    expect(dialog.top()).toBe(true);
    dialog.close();
    expect(popup.top()).toBe(true);
    popup.close();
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

describe("closeOnFocusOut", () => {
  /** 容器只认自己的后代。 */
  const container = (inside) => ({contains: (el) => inside.includes(el)});
  const fire = (inside, relatedTarget) => {
    let closed = false;
    closeOnFocusOut(() => (closed = true))({currentTarget: container(inside), relatedTarget});
    return closed;
  };

  it("焦点移到容器外就收起", () => {
    expect(fire(["btn"], "elsewhere")).toBe(true);
  });

  it("焦点还在容器里不收起", () => {
    expect(fire(["btn", "item"], "item")).toBe(false);
  });

  it("焦点移出窗口（没有去处）不收起", () => {
    expect(fire(["btn"], null)).toBe(false);
  });
});
