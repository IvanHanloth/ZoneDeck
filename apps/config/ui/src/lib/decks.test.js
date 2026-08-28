import { describe, expect, it } from "vitest";
import {
  captureScope,
  cascadeStyle,
  deckName,
  deckNameKey,
  itemLabel,
  mouseEnabled,
  newDeckId,
  previewItems,
  rulesOf,
  scopeOf,
  scopeTargetOf,
} from "./decks.js";

/** 取文案的替身：直接返回键，断言里看得出回退到了哪个键。 */
const t = (key) => key;

describe("deckNameKey", () => {
  it("默认工作区与新建工作区回退到不同的文案", () => {
    expect(deckNameKey({ id: "default" })).toBe("home.defaultDeck");
    expect(deckNameKey({ id: "deck-abc" })).toBe("home.unnamed");
  });

  it("缺失的工作区按新建处理", () => {
    expect(deckNameKey(null)).toBe("home.unnamed");
    expect(deckNameKey(undefined)).toBe("home.unnamed");
  });
});

describe("deckName", () => {
  it("有名字就用名字", () => {
    expect(deckName({ id: "default", name: "摸鱼" }, t)).toBe("摸鱼");
  });

  it("空名字回退到文案", () => {
    expect(deckName({ id: "default", name: "" }, t)).toBe("home.defaultDeck");
    expect(deckName({ id: "deck-1", name: "" }, t)).toBe("home.unnamed");
  });
});

describe("rulesOf", () => {
  const config = {
    active_deck: "default",
    window_rules: [{ title: "顶层窗口" }],
    process_rules: [{ process: "顶层.exe" }],
  };

  it("启用中的工作区以顶层规则为准", () => {
    const deck = { id: "default", window_rules: [{ title: "陈旧副本" }], process_rules: [] };
    const r = rulesOf(config, deck);
    expect(r.windows).toEqual([{ title: "顶层窗口" }]);
    expect(r.processes).toEqual([{ process: "顶层.exe" }]);
  });

  it("未启用的工作区读自己的规则", () => {
    const deck = { id: "other", window_rules: [{ title: "自己的" }], process_rules: [] };
    expect(rulesOf(config, deck).windows).toEqual([{ title: "自己的" }]);
  });

  it("规则字段缺失时回落空表", () => {
    expect(rulesOf(config, { id: "other" })).toEqual({ windows: [], processes: [] });
    expect(rulesOf(null, null)).toEqual({ windows: [], processes: [] });
  });
});

describe("previewItems", () => {
  const rules = (nw, np) => ({
    windows: Array.from({ length: nw }, (_, i) => ({ title: `w${i}` })),
    processes: Array.from({ length: np }, (_, i) => ({ process: `p${i}.exe` })),
  });

  it("窗口规则排在进程规则前", () => {
    const { shown } = previewItems(rules(1, 1));
    expect(shown.map((i) => i.kind)).toEqual(["window", "process"]);
  });

  it("超出上限的部分只记数量", () => {
    const { shown, extra } = previewItems(rules(4, 4), 5);
    expect(shown).toHaveLength(5);
    expect(extra).toBe(3);
  });

  it("条目不足上限时 extra 为 0，不出现负数", () => {
    expect(previewItems(rules(1, 0), 5).extra).toBe(0);
    expect(previewItems(rules(0, 0), 5)).toEqual({ shown: [], extra: 0 });
  });
});

describe("itemLabel", () => {
  it("正则规则显示模式串", () => {
    expect(itemLabel({ kind: "window", rule: { regex: "^微信", title: "微信" } })).toBe("^微信");
  });

  it("窗口规则优先显示标题，无标题时退到进程名", () => {
    expect(itemLabel({ kind: "window", rule: { title: "微信", process: "WeChat.exe" } })).toBe("微信");
    expect(itemLabel({ kind: "window", rule: { title: "", process: "WeChat.exe" } })).toBe("WeChat.exe");
  });

  it("进程规则查不到映像名时退到路径的文件名", () => {
    expect(itemLabel({ kind: "process", rule: { process: "a.exe" } })).toBe("a.exe");
    expect(itemLabel({ kind: "process", rule: { process: "", path: "D:\\Games\\TiMi.exe" } })).toBe(
      "TiMi.exe",
    );
  });

  it("什么都查不到时返回空串而不是 undefined", () => {
    expect(itemLabel({ kind: "window", rule: {} })).toBe("");
    expect(itemLabel({ kind: "process", rule: {} })).toBe("");
  });
});

describe("cascadeStyle", () => {
  const pct = (style, prop) => Number(new RegExp(`${prop}: ([\\d.]+)%`).exec(style)[1]);

  it("单个窗口在预览区内居中", () => {
    const s = cascadeStyle(0, 1);
    expect(pct(s, "left")).toBeCloseTo((100 - 46) / 2);
    expect(pct(s, "top")).toBeCloseTo((100 - 55) / 2);
  });

  it("多个窗口沿对角线递增，整块保持居中", () => {
    const n = 3;
    const lefts = [0, 1, 2].map((i) => pct(cascadeStyle(i, n), "left"));
    const tops = [0, 1, 2].map((i) => pct(cascadeStyle(i, n), "top"));
    expect(lefts[0]).toBeLessThan(lefts[1]);
    expect(lefts[1]).toBeLessThan(lefts[2]);
    expect(tops[0]).toBeLessThan(tops[1]);
    // 首尾留白相等即整块居中。
    expect(lefts[0]).toBeCloseTo(100 - (lefts[2] + 46));
    expect(tops[0]).toBeCloseTo(100 - (tops[2] + 55));
  });

  it("窗口再多也不越出预览区", () => {
    for (const n of [2, 3, 4, 5]) {
      for (let i = 0; i < n; i++) {
        const s = cascadeStyle(i, n);
        expect(pct(s, "left")).toBeGreaterThanOrEqual(0);
        expect(pct(s, "left") + 46).toBeLessThanOrEqual(100);
        expect(pct(s, "top")).toBeGreaterThanOrEqual(0);
        expect(pct(s, "top") + 55).toBeLessThanOrEqual(100);
      }
    }
  });

  it("后面的窗口盖在前面的上方", () => {
    expect(cascadeStyle(0, 3)).toContain("z-index: 1");
    expect(cascadeStyle(2, 3)).toContain("z-index: 3");
  });
});

describe("newDeckId", () => {
  it("带 deck- 前缀，且随机源不同则 id 不同", () => {
    const a = newDeckId(() => 0.1111);
    const b = newDeckId(() => 0.9999);
    expect(a).toMatch(/^deck-/);
    expect(a).not.toBe(b);
  });
});

describe("mouseEnabled", () => {
  const withMouse = (m) => ({ mouse: m });

  it("任一按键启用即为真", () => {
    expect(mouseEnabled(withMouse({ middle: { enabled: true } }))).toBe(true);
    expect(mouseEnabled(withMouse({ side2: { enabled: true } }))).toBe(true);
  });

  it("全部关闭或字段缺失时为假", () => {
    expect(mouseEnabled(withMouse({ middle: { enabled: false } }))).toBe(false);
    expect(mouseEnabled(withMouse({}))).toBe(false);
    expect(mouseEnabled(null)).toBe(false);
  });
});

describe("工作区级配置的字段归属", () => {
  const config = {
    active_deck: "default",
    hotkey: { hide_hotkey: "Ctrl+Q", close_hotkey: "Win+Esc" },
    setting: { freeze_after_hide: true, language: "en" },
  };

  it("按键名认领到 hotkey 或 setting", () => {
    expect(scopeTargetOf(config, "hide_hotkey")).toBe(config.hotkey);
    expect(scopeTargetOf(config, "freeze_after_hide")).toBe(config.setting);
  });

  it("两边都没有的键不认领，不会误建字段", () => {
    expect(scopeTargetOf(config, "不存在的键")).toBeNull();
    expect(scopeTargetOf(null, "hide_hotkey")).toBeNull();
  });

  it("captureScope 只取 shape 列出的键", () => {
    const shape = { hide_hotkey: "", freeze_after_hide: false };
    expect(captureScope(config, shape)).toEqual({
      hide_hotkey: "Ctrl+Q",
      freeze_after_hide: true,
    });
  });

  it("captureScope 跳过认领不到的键，而不是写进 undefined", () => {
    const out = captureScope(config, { hide_hotkey: "", 野字段: 1 });
    expect(Object.hasOwn(out, "野字段")).toBe(false);
  });

  it("通用设置不属于工作区级，不会被 captureScope 带走", () => {
    // language 不在 shape 里，即便它确实存在于 setting 上。
    expect(captureScope(config, { freeze_after_hide: false })).toEqual({
      freeze_after_hide: true,
    });
  });
});

describe("scopeOf", () => {
  const config = {
    active_deck: "default",
    hotkey: { hide_hotkey: "Ctrl+Q" },
    setting: { freeze_after_hide: true },
  };

  it("启用中的工作区以顶层为准，忽略陈旧副本", () => {
    const deck = { id: "default", scope: { hide_hotkey: "旧值", freeze_after_hide: false } };
    expect(scopeOf(config, deck)).toEqual({ hide_hotkey: "Ctrl+Q", freeze_after_hide: true });
  });

  it("未启用的工作区读自己存下的那份", () => {
    const deck = { id: "other", scope: { hide_hotkey: "Ctrl+2", freeze_after_hide: false } };
    expect(scopeOf(config, deck)).toEqual({ hide_hotkey: "Ctrl+2", freeze_after_hide: false });
  });

  it("缺 scope 时回落空对象", () => {
    expect(scopeOf(config, { id: "other" })).toEqual({});
    expect(scopeOf(null, null)).toEqual({});
  });
});
