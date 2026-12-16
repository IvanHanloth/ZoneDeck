import { describe, expect, it } from "vitest";
import { countKinds, filterKinds, formatEntry, highlight, kindOf, searchLog } from "./logview.js";

const entry = (tag, message, time = "09:00:00") => ({ date: "2026-12-14", time, tag, message });
const LOG = [
  entry("START", "核心启动 4.0.0"),
  entry("WARN", "热键注册失败 Ctrl+Q", "09:00:05"),
  entry("ERROR", "程序发生崩溃 (panic)"),
  entry("EXIT", "核心正常退出"),
];

describe("日志筛选", () => {
  it("启动与退出归为同一类，未知标签不丢", () => {
    expect(countKinds(LOG)).toEqual({ error: 1, warn: 1, info: 0, debug: 0, session: 2 });
    expect(kindOf(entry("TRACE", ""))).toBe("info");
  });

  it("不选类别等于不限", () => {
    expect(filterKinds(LOG, [])).toHaveLength(4);
    expect(filterKinds(LOG, ["warn", "error"]).map((e) => e.tag)).toEqual(["WARN", "ERROR"]);
  });

  it("多个关键字须同时命中，不分大小写，时间也可搜", () => {
    expect(searchLog(LOG, "  ")).toBe(LOG);
    expect(searchLog(LOG, "ctrl+q 失败")).toEqual([LOG[1]]);
    expect(searchLog(LOG, "ctrl+q 崩溃")).toEqual([]);
    expect(searchLog(LOG, "09:00:05")).toEqual([LOG[1]]);
  });
});

describe("排版", () => {
  it("还原成文件里的写法", () => {
    expect(formatEntry(LOG[1])).toBe("2026-12-14 09:00:05 [WARN] 热键注册失败 Ctrl+Q");
  });

  it("高亮按字面匹配，拼回去与原文一致", () => {
    const parts = highlight("崩溃 (panic) PANIC", "(panic) panic");
    expect(parts.filter((p) => p.hit).map((p) => p.text)).toEqual(["(panic)", "PANIC"]);
    expect(parts.map((p) => p.text).join("")).toBe("崩溃 (panic) PANIC");
    expect(highlight("原文", "")).toEqual([{ text: "原文", hit: false }]);
  });
});
