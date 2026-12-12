import {describe, expect, it} from "vitest";
import {
  addSelection,
  boundTree,
  programKey,
  promotableKeys,
  promoteProgram,
  promotePrograms,
  removeRules,
  unboundWindows,
  windowsOutsideWhitelist,
} from "./bindings.js";
import {windowRuleFromWindow} from "./grouping.js";

const win = (title, hwnd, process, path = `C:\\${process}`) => ({
  title,
  hwnd,
  process,
  path,
  PID: hwnd,
  visible: true,
});

const chrome1 = win("工作 - Gmail", 1, "chrome.exe");
const chrome2 = win("知乎", 2, "chrome.exe");
const wechat = win("微信", 3, "WeChat.exe");

describe("programKey", () => {
  it("groups by image name regardless of case, falling back to the path", () => {
    expect(programKey({process: "WeChat.exe"})).toBe(programKey({process: "wechat.EXE"}));
    expect(programKey({process: "", path: "D:\\Apps\\Foo.exe"})).toBe("foo.exe");
    expect(programKey({})).toBe("");
  });
});

describe("boundTree", () => {
  it("puts window rules under their program and keeps patterns apart", () => {
    const tree = boundTree(
      [windowRuleFromWindow(chrome1), {title: "x", regex: ".*x.*"}],
      [{process: "WeChat.exe", path: "", by_name: true}, {process: "", regex: ".*qq.*"}],
    );
    expect(tree.programs.map((p) => p.key)).toEqual(["chrome.exe", "wechat.exe"]);
    expect(tree.programs[0].processRules).toEqual([]);
    expect(tree.programs[0].windows.map((w) => w.index)).toEqual([0]);
    expect(tree.programs[1].processRules.map((r) => r.index)).toEqual([0]);
    expect(tree.patterns.map((p) => [p.kind, p.index])).toEqual([
      ["window", 1],
      ["process", 1],
    ]);
  });
});

describe("addSelection", () => {
  const empty = {window_rules: [], process_rules: []};

  it("binds a whole program by name and single windows as window rules", () => {
    const out = addSelection(empty, {programs: [wechat], windows: [chrome1]});
    expect(out.process_rules).toEqual([
      expect.objectContaining({process: "WeChat.exe", by_name: true}),
    ]);
    expect(out.window_rules.map((r) => r.hwnd)).toEqual([1]);
  });

  it("drops window rules a whole program now covers", () => {
    const start = addSelection(empty, {windows: [chrome1, chrome2, wechat]});
    const out = addSelection(start, {programs: [chrome1], windows: [chrome2]});
    expect(out.window_rules.map((r) => r.hwnd)).toEqual([3]);
    expect(out.process_rules).toHaveLength(1);
  });

  it("does not bind a program twice", () => {
    const once = addSelection(empty, {programs: [wechat]});
    expect(addSelection(once, {programs: [wechat]}).process_rules).toHaveLength(1);
  });

  it("counts programs it could not identify", () => {
    const anon = win("游戏", 9, "", "");
    const out = addSelection(empty, {programs: [anon]});
    expect(out.skipped).toBe(1);
    expect(out.process_rules).toHaveLength(0);
  });
});

describe("coverage", () => {
  const empty = {window_rules: [], process_rules: []};

  it("lists every whole-program rule of the same program", () => {
    const tree = boundTree([], [
      {process: "chrome.exe", path: "C:\\A\\chrome.exe", by_name: false},
      {process: "chrome.exe", path: "D:\\B\\chrome.exe", by_name: false},
    ]);
    expect(tree.programs[0].processRules.map((r) => r.index)).toEqual([0, 1]);
  });

  it("keeps window rules an older by-path rule does not match", () => {
    const other = win("另一份", 7, "chrome.exe", "D:\\B\\chrome.exe");
    const start = {
      window_rules: [windowRuleFromWindow(other)],
      process_rules: [{process: "chrome.exe", path: "C:\\A\\chrome.exe", by_name: false}],
    };
    const out = addSelection(start, {windows: [wechat]});
    expect(out.window_rules.map((r) => r.hwnd)).toEqual([7, 3]);
  });

  it("leaves untitled and background windows to their own rules", () => {
    const untitled = {...windowRuleFromWindow(win("无标题窗口", 5, "chrome.exe")), title: "无标题窗口"};
    const hidden = windowRuleFromWindow(win("后台", 6, "chrome.exe"));
    const live = [{...win("后台", 6, "chrome.exe"), visible: false}];
    const out = addSelection(
      {window_rules: [untitled, hidden, windowRuleFromWindow(chrome1)], process_rules: []},
      {programs: [chrome1], live},
    );
    expect(out.window_rules.map((r) => r.hwnd)).toEqual([5, 6]);
  });

  it("still binds a program whole when an older rule only covers another install", () => {
    const start = {
      ...empty,
      process_rules: [{process: "chrome.exe", path: "D:\\B\\chrome.exe", by_name: false}],
    };
    expect(addSelection(start, {programs: [chrome1]}).process_rules).toHaveLength(2);
  });
});

describe("promoteProgram / removeRules", () => {
  it("turns some windows of a program into the whole program", () => {
    const start = addSelection({window_rules: [], process_rules: []}, {windows: [chrome1, wechat]});
    const out = promoteProgram(start, "chrome.exe");
    expect(out.window_rules.map((r) => r.hwnd)).toEqual([3]);
    expect(out.process_rules[0]).toMatchObject({process: "chrome.exe", by_name: true});
  });

  it("removes by id from both tables", () => {
    const rules = {window_rules: [1, 2, 3], process_rules: ["a", "b"]};
    expect(removeRules(rules, ["w:1", "p:0"])).toEqual({
      window_rules: [1, 3],
      process_rules: ["b"],
    });
  });
});

describe("unboundWindows", () => {
  const empty = {window_rules: [], process_rules: []};
  const live = [chrome1, chrome2, wechat];
  const left = (rules, windows = live) => unboundWindows(rules, windows).map((w) => w.hwnd);

  it("leaves out windows bound one by one, and brings them back once removed", () => {
    const rules = addSelection(empty, {windows: [chrome1], live});
    expect(left(rules)).toEqual([2, 3]);
    expect(left(removeRules(rules, ["w:0"]))).toEqual([1, 2, 3]);
  });

  it("leaves out every window of a whole program, but not what its scope skips", () => {
    const untitled = win("无标题窗口", 8, "chrome.exe");
    const rules = addSelection(empty, {programs: [chrome1], live});
    expect(left(rules, [...live, untitled])).toEqual([3, 8]);
  });

  it("leaves out a window found again after its handle changed", () => {
    const rules = addSelection(empty, {windows: [{...chrome1, hwnd: 99}]});
    expect(left(rules)).toEqual([2, 3]);
  });

  it("leaves out windows matched by name, and ignores patterns that do not compile", () => {
    const by = (regex) => ({regex, include_untitled: false, include_background: false});
    expect(left({window_rules: [by(".*Gmail.*")], process_rules: []})).toEqual([2, 3]);
    expect(left({window_rules: [], process_rules: [{...by("(?i)^wechat"), by_name: true}]})).toEqual([1, 2]);
    expect(left({window_rules: [by("("), by("")], process_rules: []})).toEqual([1, 2, 3]);
  });

  it("lets two windows with the same title be bound separately", () => {
    const a = win("未命名", 11, "notepad.exe");
    const b = win("未命名", 12, "notepad.exe");
    const first = addSelection(empty, {windows: [a], live: [a, b]});
    expect(left(first, [a, b])).toEqual([12]);
    const both = addSelection(first, {windows: [b], live: [a, b]});
    expect(both.window_rules.map((r) => r.hwnd)).toEqual([11, 12]);
    expect(left(both, [a, b])).toEqual([]);
  });
});

describe("batch promote", () => {
  it("offers only identifiable programs that are not bound whole yet", () => {
    const anon = win("游戏", 9, "", "");
    const rules = {
      window_rules: [chrome1, chrome2, wechat, anon].map(windowRuleFromWindow),
      process_rules: [{process: "WeChat.exe", path: "", by_name: true}],
    };
    expect(promotableKeys(rules, ["w:0", "w:1", "w:2", "w:3", "p:0"])).toEqual(["chrome.exe"]);
    expect(promotableKeys(rules, ["w:2"])).toEqual([]);
  });

  it("turns several programs whole at once and reports their new ids", () => {
    const rules = {window_rules: [chrome1, chrome2, wechat].map(windowRuleFromWindow), process_rules: []};
    const out = promotePrograms(rules, ["chrome.exe", "wechat.exe"]);
    expect(out.window_rules).toEqual([]);
    expect(out.process_rules.map((r) => r.process)).toEqual(["chrome.exe", "WeChat.exe"]);
    expect(out.ids).toEqual(["p:0", "p:1"]);
  });
});

describe("windowsOutsideWhitelist", () => {
  const live = [chrome1, chrome2, wechat, {...wechat, hwnd: 4, title: "", visible: false}];
  const left = (rules) => windowsOutsideWhitelist(rules, live).map((w) => w.hwnd);

  it("leaves out every window of a listed program, hidden and untitled ones included", () => {
    expect(left([])).toEqual([1, 2, 3, 4]);
    expect(left([{process: "wechat.exe", path: "", by_name: true}])).toEqual([1, 2]);
  });

  it("follows the entry's own way of matching", () => {
    expect(left([{process: "chrome.exe", path: "D:\\B\\chrome.exe", by_name: false}])).toEqual([1, 2, 3, 4]);
    expect(left([{regex: "^chrome", by_name: true}])).toEqual([3, 4]);
    expect(left([{regex: "(", by_name: true}, {regex: "", by_name: true}])).toEqual([1, 2, 3, 4]);
  });
});
