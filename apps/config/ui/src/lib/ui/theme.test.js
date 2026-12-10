import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  THEMES,
  loadPreference,
  resolveTheme,
  savePreference,
  themeOptions,
  windowTheme,
} from "./theme.js";

describe("resolveTheme", () => {
  it("显式偏好直接生效", () => {
    expect(resolveTheme("light", true)).toBe("light");
    expect(resolveTheme("dark", false)).toBe("dark");
  });

  it("auto 跟随系统配色", () => {
    expect(resolveTheme("auto", true)).toBe("dark");
    expect(resolveTheme("auto", false)).toBe("light");
  });
});

describe("windowTheme", () => {
  it("显式偏好原样交给窗口", () => {
    expect(windowTheme("light")).toBe("light");
    expect(windowTheme("dark")).toBe("dark");
  });

  it("auto 不钉住窗口主题，交还系统", () => {
    expect(windowTheme("auto")).toBeNull();
  });
});

describe("themeOptions", () => {
  it("依次为跟随系统、浅色、深色", () => {
    expect(themeOptions()).toEqual([
      { value: "auto", label: "跟随系统" },
      { value: "light", label: "浅色" },
      { value: "dark", label: "深色" },
    ]);
  });
});

describe("偏好读写", () => {
  let store;

  beforeEach(() => {
    store = new Map();
    vi.stubGlobal("localStorage", {
      getItem: (key) => store.get(key) ?? null,
      setItem: (key, value) => store.set(key, String(value)),
    });
  });

  afterEach(() => vi.unstubAllGlobals());

  it("写入的偏好能原样读回", () => {
    for (const pref of THEMES) {
      savePreference(pref);
      expect(loadPreference()).toBe(pref);
    }
  });

  it("没有存过或存了未知值时为 auto", () => {
    expect(loadPreference()).toBe("auto");
    store.set("zonedeck-theme", "banana");
    expect(loadPreference()).toBe("auto");
  });

  it("存储不可用时读取回落 auto，写入不抛错", () => {
    const denied = () => {
      throw new Error("denied");
    };
    vi.stubGlobal("localStorage", { getItem: denied, setItem: denied });
    expect(loadPreference()).toBe("auto");
    expect(() => savePreference("dark")).not.toThrow();
  });
});
