import { describe, expect, it, vi } from "vitest";

import { invoke } from "../ipc/index.js";
import { setLangPref } from "../stores/i18n.svelte.js";
import { toastState } from "../stores/toast.svelte.js";
import { changelogOf, downloadUrl, formatTime, openExternalOrToast } from "./verhub.js";

vi.mock("../ipc/index.js", () => ({ invoke: vi.fn() }));

describe("downloadUrl", () => {
  it("优先取 windows 平台的链接", () => {
    const version = {
      download_links: [
        { platform: "linux", url: "https://example.com/a.tar.gz" },
        { platform: "windows", url: "https://example.com/a.exe" },
      ],
    };
    expect(downloadUrl(version)).toBe("https://example.com/a.exe");
  });

  it("没有 windows 链接时取第一条", () => {
    const version = {
      download_links: [{ platform: "linux", url: "https://example.com/a.tar.gz" }],
    };
    expect(downloadUrl(version)).toBe("https://example.com/a.tar.gz");
  });

  it("没有 download_links 时回退 download_url", () => {
    expect(downloadUrl({ download_url: "https://example.com/a.exe" })).toBe(
      "https://example.com/a.exe",
    );
  });

  it("明文 http 链接一律不采用", () => {
    expect(downloadUrl({ download_links: [{ platform: "windows", url: "http://evil/a.exe" }] })).toBe(
      "",
    );
    expect(downloadUrl({ download_url: "http://evil/a.exe" })).toBe("");
  });

  it("http 的 windows 链接不会挡住可用的 https 链接", () => {
    const version = {
      download_links: [
        { platform: "windows", url: "http://evil/a.exe" },
        { platform: "linux", url: "https://example.com/a.tar.gz" },
      ],
    };
    expect(downloadUrl(version)).toBe("https://example.com/a.tar.gz");
  });

  it("非 http 协议同样被拒", () => {
    expect(downloadUrl({ download_url: "javascript:alert(1)" })).toBe("");
    expect(downloadUrl({ download_url: "file:///C:/evil.exe" })).toBe("");
  });

  it("缺参数或字段畸形时返回空串", () => {
    expect(downloadUrl(null)).toBe("");
    expect(downloadUrl(undefined)).toBe("");
    expect(downloadUrl({})).toBe("");
    expect(downloadUrl({ download_links: [{ platform: "windows" }] })).toBe("");
    expect(downloadUrl({ download_links: [null] })).toBe("");
  });
});

describe("formatTime", () => {
  const ts = Date.UTC(2026, 7, 26) / 1000;

  it("日期格式跟随界面语言", () => {
    setLangPref("zh-CN");
    const zh = formatTime(ts);
    setLangPref("en");
    const en = formatTime(ts);
    expect(zh).toContain("2026");
    expect(en).toContain("2026");
    expect(zh).not.toBe(en);
  });

  it("没有时间戳时返回空串", () => {
    expect(formatTime(0)).toBe("");
    expect(formatTime(null)).toBe("");
    expect(formatTime(undefined)).toBe("");
  });
});

describe("openExternalOrToast", () => {
  it("打开成功时不提示", async () => {
    toastState.visible = false;
    invoke.mockResolvedValueOnce(null);
    await openExternalOrToast("https://example.com");
    expect(invoke).toHaveBeenCalledWith("open_external", { url: "https://example.com" });
    expect(toastState.visible).toBe(false);
  });

  it("打不开时弹出错误提示", async () => {
    invoke.mockRejectedValueOnce("没有默认浏览器");
    await openExternalOrToast("https://example.com");
    expect(toastState).toMatchObject({ visible: true, error: true });
    expect(toastState.message).toContain("没有默认浏览器");
  });
});

describe("changelogOf", () => {
  const list = [
    { version: "3.1.0", is_preview: true },
    { version: "3.0.0", is_preview: false },
    { version: "2.9.0", is_preview: true },
    { version: "2.1.0", is_preview: false },
  ];
  const names = (l) => l.map((v) => v.version);

  it("只留当前版本及更早的正式版", () => {
    expect(names(changelogOf(list, "3.0.0"))).toEqual(["3.0.0", "2.1.0"]);
  });

  it("接收预览版时保留更早的预览版", () => {
    expect(names(changelogOf(list, "3.0.0", true))).toEqual(["3.0.0", "2.9.0", "2.1.0"]);
  });

  it("当前就是预览版时保留它", () => {
    expect(names(changelogOf(list, "3.1.0"))).toEqual(["3.1.0", "3.0.0", "2.1.0"]);
  });

  it("找不到当前版本时不截断", () => {
    expect(names(changelogOf(list, "9.9.9"))).toEqual(["3.0.0", "2.1.0"]);
    expect(changelogOf(null, "1.0.0")).toEqual([]);
  });
});
