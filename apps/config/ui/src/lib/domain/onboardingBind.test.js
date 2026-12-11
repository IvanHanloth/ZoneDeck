import { describe, expect, it } from "vitest";
import { boundCount, pickedSelection, selectionCount } from "./onboardingBind.js";

const live = [
  { hwnd: 1, title: "微信", process: "WeChat.exe", path: "C:\\WeChat\\WeChat.exe" },
  { hwnd: 2, title: "文件传输助手", process: "WeChat.exe", path: "C:\\WeChat\\WeChat.exe" },
  { hwnd: 3, title: "Steam", process: "steam.exe", path: "C:\\Steam\\steam.exe" },
  { hwnd: 4, title: "季度报表.xlsx", process: "wps.exe", path: "C:\\WPS\\wps.exe" },
];

describe("pickedSelection", () => {
  it("窗口按 hwnd 取，程序取一个窗口做样本", () => {
    const got = pickedSelection(live, [4], ["wechat.exe"]);
    expect(got.windows.map((w) => w.hwnd)).toEqual([4]);
    expect(got.programs.map((w) => w.hwnd)).toEqual([1]);
  });

  it("已不在列表里的勾选丢掉", () => {
    const got = pickedSelection(live, [99], ["gone.exe"]);
    expect(got.windows).toEqual([]);
    expect(got.programs).toEqual([]);
  });
});

describe("selectionCount", () => {
  it("什么都没勾时为 0", () => {
    expect(selectionCount(live, [], [])).toBe(0);
  });

  it("整个程序算一项，单独的窗口各算一项", () => {
    expect(selectionCount(live, [3, 4], ["wechat.exe"])).toBe(3);
  });

  it("已被整个程序包含的窗口不重复计数", () => {
    expect(selectionCount(live, [1, 2], ["wechat.exe"])).toBe(1);
  });

  it("失效的勾选不计数", () => {
    expect(selectionCount(live, [42], ["gone.exe"])).toBe(0);
  });
});

describe("boundCount", () => {
  it("窗口规则与进程规则相加；缺省按 0", () => {
    expect(boundCount({ window_rules: [{}, {}], process_rules: [{}] })).toBe(3);
    expect(boundCount(null)).toBe(0);
    expect(boundCount({})).toBe(0);
  });
});
