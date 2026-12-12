import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { applyBackdrop, effectiveBackdrop, loadMica, saveMica, setBackdropClass } from "./backdrop.js";

function fakeRoot() {
  const set = new Set();
  return {
    set,
    classList: {
      toggle: (name, on) => (on ? set.add(name) : set.delete(name)),
    },
  };
}

describe("effectiveBackdrop", () => {
  it("系统支持且偏好开启时用 Mica", () => {
    expect(effectiveBackdrop("mica", true)).toBe("mica");
  });

  it("偏好关闭或系统不支持时用纯色", () => {
    expect(effectiveBackdrop("mica", false)).toBe("solid");
    expect(effectiveBackdrop("solid", true)).toBe("solid");
    expect(effectiveBackdrop(null, true)).toBe("solid");
  });
});

describe("setBackdropClass", () => {
  it("只保留一种材质 class", () => {
    const root = fakeRoot();
    setBackdropClass("mica", root);
    expect([...root.set]).toEqual(["backdrop-mica"]);
    setBackdropClass("solid", root);
    expect([...root.set]).toEqual(["backdrop-solid"]);
    setBackdropClass("mica", root);
    expect([...root.set]).toEqual(["backdrop-mica"]);
  });
});

describe("applyBackdrop", () => {
  let root;

  beforeEach(() => {
    root = fakeRoot();
    vi.stubGlobal("document", { documentElement: root });
  });

  afterEach(() => vi.unstubAllGlobals());

  it("非 Tauri 环境只切 class", async () => {
    await applyBackdrop("mica");
    expect([...root.set]).toEqual(["backdrop-mica"]);
    await applyBackdrop("solid");
    expect([...root.set]).toEqual(["backdrop-solid"]);
  });
});

describe("云母效果偏好读写", () => {
  let store;

  beforeEach(() => {
    store = new Map();
    vi.stubGlobal("localStorage", {
      getItem: (key) => store.get(key) ?? null,
      setItem: (key, value) => store.set(key, String(value)),
    });
  });

  afterEach(() => vi.unstubAllGlobals());

  it("默认开启", () => {
    expect(loadMica()).toBe(true);
  });

  it("写入的偏好能原样读回", () => {
    saveMica(false);
    expect(loadMica()).toBe(false);
    expect(store.get("zonedeck-mica")).toBe("off");
    saveMica(true);
    expect(loadMica()).toBe(true);
  });

  it("存储不可用时读取回落开启，写入不抛错", () => {
    const denied = () => {
      throw new Error("denied");
    };
    vi.stubGlobal("localStorage", { getItem: denied, setItem: denied });
    expect(loadMica()).toBe(true);
    expect(() => saveMica(false)).not.toThrow();
  });
});
