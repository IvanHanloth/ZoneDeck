import {describe, expect, it} from "vitest";
import {
  STAGE_SET_MAX,
  STAGE_WORKSPACE_MAX,
  pickChips,
  settleSetName,
  stageItems,
  stageSlots,
  stageWorkspaces,
} from "./onboardingSets.js";

/** 取文案的替身：返回键，带序号时附在 # 后。 */
const t = (key, params) => (params?.n == null ? key : `${key}#${params.n}`);

describe("stageSlots", () => {
  it("按需取前几个窗口位，超出上限时截断", () => {
    expect(stageSlots("workspace", 2)).toHaveLength(2);
    expect(stageSlots("workspace", 9)).toHaveLength(STAGE_WORKSPACE_MAX);
    expect(stageSlots("set", 9)).toHaveLength(STAGE_SET_MAX);
    expect(stageSlots("set", 0)).toEqual([]);
    expect(stageSlots("nope", 2)).toEqual([]);
  });

  it("程序集的窗口在工作区窗口的右边，不相互遮挡", () => {
    const rightmost = Math.max(...stageSlots("workspace", 3).map((s) => s.x + s.w));
    const leftmost = Math.min(...stageSlots("set", 2).map((s) => s.x));
    expect(rightmost).toBeLessThanOrEqual(leftmost);
  });
});

describe("stageWorkspaces", () => {
  it("当前工作区在前，再取另一个", () => {
    const decks = [
      {id: "a", name: "工作", order: 0},
      {id: "b", name: "娱乐", order: 1},
      {id: "c", name: "", order: 2},
    ];
    const tabs = stageWorkspaces(decks, "b", t);
    expect(tabs.map((x) => x.id)).toEqual(["b", "a"]);
    expect(tabs[0].deck).toBe(decks[1]);
  });

  it("只有一个工作区时第二个用不重名的占位", () => {
    const decks = [{id: "deck-x", name: "", order: 0}];
    const tabs = stageWorkspaces(decks, "deck-x", t);
    expect(tabs).toHaveLength(2);
    expect(tabs[0].name).toBe("home.unnamed#1");
    expect(tabs[1].deck).toBeNull();
    expect(tabs[1].name).toBe("home.unnamed#2");
  });

  it("当前 id 找不到时以第一个为准；没有工作区也给两个占位", () => {
    expect(stageWorkspaces([{id: "a", name: "A"}], "zz", t)[0].id).toBe("a");
    const empty = stageWorkspaces([], "", t);
    expect(empty.map((x) => x.name)).toEqual(["home.unnamed#1", "home.unnamed#2"]);
    expect(new Set(empty.map((x) => x.id)).size).toBe(2);
  });
});

describe("stageItems", () => {
  it("窗口在前、进程在后，最多取 max 个", () => {
    const group = {
      window_rules: [{title: "文档", process: "word.exe", path: "C:/w.exe"}],
      process_rules: [{process: "qq.exe", path: "C:/qq.exe"}, {process: "x.exe"}],
    };
    expect(stageItems(group, 2)).toEqual([
      {title: "文档", path: "C:/w.exe"},
      {title: "qq.exe", path: "C:/qq.exe"},
    ]);
  });

  it("没有组时为空", () => {
    expect(stageItems(null, 3)).toEqual([]);
  });
});

describe("pickChips", () => {
  const live = [
    {hwnd: 1, title: "聊天窗口", process: "WeChat.exe", path: "C:/wechat.exe"},
    {hwnd: 2, title: "文件传输", process: "WeChat.exe", path: "C:/wechat.exe"},
    {hwnd: 3, title: "QQ", process: "QQ.exe", path: "C:/qq.exe"},
  ];

  it("程序在前，所属程序已整个勾上的窗口略过", () => {
    const chips = pickChips(live, ["wechat.exe"], [1, 3]);
    expect(chips.map((c) => [c.kind, c.label])).toEqual([
      ["program", "WeChat"],
      ["window", "QQ"],
    ]);
  });

  it("已关掉的窗口与程序不出标签", () => {
    expect(pickChips(live, ["gone.exe"], [99])).toEqual([]);
  });
});

describe("settleSetName", () => {
  const sets = [
    {id: "set-legacy", name: "", order: 0},
    {id: "set-a", name: "聊天", order: 1},
  ];

  it("迁移来的程序集可以留空", () => {
    expect(settleSetName(sets[0], "  ", sets, t)).toBe("");
  });

  it("其余留空写入「程序集 {n}」，有字就去掉首尾空白", () => {
    expect(settleSetName(sets[1], "", sets, t)).toBe("sets.unnamed#2");
    expect(settleSetName(sets[1], " 办公 ", sets, t)).toBe("办公");
  });
});
