import {describe, expect, it} from "vitest";
import {addTemporaryRules, groupByDeck, removeAt, withoutSettled, withoutWindow} from "./temporary.js";

const note = {hwnd: 7, title: "记事本", process: "notepad.exe", path: "C:\\notepad.exe", visible: true};
const calc = {hwnd: 8, title: "计算器", process: "calc.exe", path: "", visible: false};

describe("groupByDeck", () => {
  it("按工作区 id 分组，略去空组与缺 id 的组", () => {
    const map = groupByDeck([
      {deck_id: "default", windows: [note]},
      {deck_id: "deck-a", windows: []},
      {deck_id: "", windows: [calc]},
      {deck_id: "deck-b", windows: [calc]},
    ]);
    expect(map).toEqual({default: [note], "deck-b": [calc]});
  });

  it("同一 id 出现两次时合并", () => {
    const map = groupByDeck([
      {deck_id: "default", windows: [note]},
      {deck_id: "default", windows: [calc]},
    ]);
    expect(map.default).toEqual([note, calc]);
  });

  it("非数组输入回空表", () => {
    expect(groupByDeck(null)).toEqual({});
    expect(groupByDeck(undefined)).toEqual({});
  });
});

describe("withoutWindow", () => {
  it("拿掉一个窗口，不改原对象", () => {
    const map = {default: [note, calc]};
    const next = withoutWindow(map, "default", 7);
    expect(next.default).toEqual([calc]);
    expect(map.default).toHaveLength(2);
  });

  it("组空了就去掉整组", () => {
    expect(withoutWindow({default: [note], other: [calc]}, "default", 7)).toEqual({other: [calc]});
  });

  it("找不到时原样返回内容", () => {
    expect(withoutWindow({default: [note]}, "nope", 7)).toEqual({default: [note]});
  });
});

describe("addTemporaryRules", () => {
  it("转成精确窗口规则，PID 记 0", () => {
    const rules = addTemporaryRules([], [note]);
    expect(rules).toEqual([
      {
        title: "记事本",
        hwnd: 7,
        process: "notepad.exe",
        PID: 0,
        path: "C:\\notepad.exe",
        include_untitled: false,
        include_background: false,
      },
    ]);
  });

  it("同一窗口不重复追加", () => {
    const once = addTemporaryRules([], [note]);
    expect(addTemporaryRules(once, [note])).toHaveLength(1);
  });

  it("缺路径时补空串，不改原数组", () => {
    const existing = [];
    const rules = addTemporaryRules(existing, [{...calc, path: undefined}]);
    expect(rules[0].path).toBe("");
    expect(existing).toHaveLength(0);
  });

  it("existing 缺省视为空", () => {
    expect(addTemporaryRules(undefined, [calc])).toHaveLength(1);
  });
});

describe("removeAt", () => {
  it("按下标删除", () => {
    expect(removeAt(["a", "b", "c"], [0, 2])).toEqual(["b"]);
  });

  it("空输入回空数组", () => {
    expect(removeAt(undefined, [0])).toEqual([]);
  });
});

describe("withoutSettled", () => {
  it("挡掉刚处理过、核心仍在回报的窗口", () => {
    const settled = new Map([[7, 1000]]);
    const next = withoutSettled({default: [note, calc]}, settled, 2000, 15000);
    expect(next).toEqual({default: [calc]});
    expect(settled.has(7)).toBe(true);
  });

  it("核心不再回报时释放记录", () => {
    const settled = new Map([[7, 1000]]);
    withoutSettled({default: [calc]}, settled, 2000, 15000);
    expect(settled.size).toBe(0);
  });

  it("超过时限后释放记录，窗口回到列表", () => {
    const settled = new Map([[7, 1000]]);
    const next = withoutSettled({default: [note]}, settled, 20000, 15000);
    expect(next).toEqual({default: [note]});
    expect(settled.size).toBe(0);
  });
});
