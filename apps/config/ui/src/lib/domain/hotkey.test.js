import { describe, expect, it } from "vitest";
import {
  GLOBAL_HOTKEYS,
  collectHotkeys,
  hotkeyTable,
  comboParts,
  findDuplicate,
  isModifierKey,
  isModifierOnly,
  joinCombo,
  keyName,
  modifiersFromEvent,
  requiresHook,
  splitCombo,
} from "./hotkey.js";

const ev = (key, mods = {}) => ({
  key,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  metaKey: false,
  ...mods,
});

describe("modifiersFromEvent", () => {
  it("没按修饰键时返回空串", () => {
    expect(modifiersFromEvent(ev("Control"))).toBe("");
  });

  it("按固定顺序拼接 Ctrl / Alt / Shift / Win", () => {
    expect(modifiersFromEvent(ev("Control", { ctrlKey: true }))).toBe("Ctrl");
    expect(
      modifiersFromEvent(ev("Shift", { shiftKey: true, ctrlKey: true, metaKey: true })),
    ).toBe("Ctrl+Shift+Win");
    expect(modifiersFromEvent(ev("Alt", { altKey: true, shiftKey: true }))).toBe("Alt+Shift");
  });
});

describe("keyName", () => {
  it("字母数字统一为大写", () => {
    expect(keyName(ev("q"))).toBe("Q");
    expect(keyName(ev("A"))).toBe("A");
    expect(keyName(ev("7"))).toBe("7");
  });

  it("支持功能键 F1–F24", () => {
    expect(keyName(ev("F1"))).toBe("F1");
    expect(keyName(ev("F12"))).toBe("F12");
    expect(keyName(ev("F24"))).toBe("F24");
    expect(keyName(ev("F25"))).toBeNull();
  });

  it("特殊键映射为核心可解析的名称", () => {
    expect(keyName(ev("Escape"))).toBe("Esc");
    expect(keyName(ev(" "))).toBe("Space");
    expect(keyName(ev("ArrowUp"))).toBe("Up");
  });

  it("小键盘按 code 认，不受 NumLock 影响", () => {
    expect(keyName({ ...ev("0"), code: "Numpad0" })).toBe("Numpad0");
    expect(keyName({ ...ev("Insert"), code: "Numpad0" })).toBe("Numpad0");
    expect(keyName({ ...ev("+"), code: "NumpadAdd" })).toBe("NumpadAdd");
    // 主键盘的数字仍走 key。
    expect(keyName({ ...ev("0"), code: "Digit0" })).toBe("0");
  });

  it("OEM 符号键按 code 映射为位置名", () => {
    expect(keyName({ ...ev(";"), code: "Semicolon" })).toBe("OEM_1");
    expect(keyName({ ...ev("="), code: "Equal" })).toBe("OEM_PLUS");
    expect(keyName({ ...ev("`"), code: "Backquote" })).toBe("OEM_3");
    expect(keyName({ ...ev("ContextMenu"), code: "ContextMenu" })).toBe("Apps");
  });

  it("不支持的键返回 null", () => {
    expect(keyName(ev("CapsLock"))).toBeNull();
    expect(keyName(ev("½"))).toBeNull();
  });
});

describe("isModifierKey", () => {
  it("认得四个修饰键", () => {
    for (const k of ["Control", "Alt", "Shift", "Meta"]) {
      expect(isModifierKey(ev(k)), k).toBe(true);
    }
  });

  it("普通键不算修饰键", () => {
    expect(isModifierKey(ev("q"))).toBe(false);
    expect(isModifierKey(ev("CapsLock"))).toBe(false);
  });
});

describe("splitCombo", () => {
  it("把修饰键与主键分开", () => {
    expect(splitCombo("Ctrl+Shift+Q")).toEqual({ modifiers: ["Ctrl", "Shift"], keys: ["Q"] });
    expect(splitCombo("Q+W")).toEqual({ modifiers: [], keys: ["Q", "W"] });
    expect(splitCombo("Ctrl+Shift")).toEqual({ modifiers: ["Ctrl", "Shift"], keys: [] });
  });

  it("空组合两段都为空", () => {
    expect(splitCombo("")).toEqual({ modifiers: [], keys: [] });
    expect(splitCombo(null)).toEqual({ modifiers: [], keys: [] });
  });
});

describe("requiresHook", () => {
  it("修饰键 + 单个主键 RegisterHotKey 就够用", () => {
    expect(requiresHook("Ctrl+Q")).toBe(false);
    expect(requiresHook("F5")).toBe(false);
    expect(requiresHook("Ctrl+Numpad0")).toBe(false);
    expect(requiresHook("Ctrl+OEM_1")).toBe(false);
  });

  it("纯修饰键与多主键只有钩子承载得了", () => {
    expect(requiresHook("Ctrl+Shift")).toBe(true);
    expect(requiresHook("Q+W")).toBe(true);
    expect(requiresHook("")).toBe(true);
  });
});

describe("isModifierOnly", () => {
  it("只有修饰键、没有主键时为真", () => {
    expect(isModifierOnly("Ctrl+Shift")).toBe(true);
    expect(isModifierOnly("Win")).toBe(true);
  });

  it("带主键或整体为空时为假", () => {
    expect(isModifierOnly("Ctrl+Q")).toBe(false);
    expect(isModifierOnly("Q+W")).toBe(false);
    expect(isModifierOnly("")).toBe(false);
  });
});

describe("joinCombo", () => {
  it("两段都在时用加号拼接", () => {
    expect(joinCombo("Ctrl+Shift", ["Q"])).toBe("Ctrl+Shift+Q");
    expect(joinCombo("Ctrl", ["Q", "W"])).toBe("Ctrl+Q+W");
  });

  it("缺主键时只剩修饰键，缺修饰键时只剩主键", () => {
    expect(joinCombo("Ctrl+Shift", [])).toBe("Ctrl+Shift");
    expect(joinCombo("", ["F5"])).toBe("F5");
  });

  it("两段都为空时是空串", () => {
    expect(joinCombo("", [])).toBe("");
    expect(joinCombo("", null)).toBe("");
  });
});

describe("collectHotkeys", () => {
  const t = (key) => `t:${key}`;
  const config = {
    hotkey: { hide_hotkey: "Ctrl+Q", close_hotkey: "Win+Esc", deck_cycle_hotkey: "" },
    decks: [
      { id: "default", name: "", hotkey: "" },
      { id: "work", name: "摸鱼", hotkey: "Ctrl+2" },
    ],
  };

  it("收齐热键页 8 条与每个工作区的直达热键，各带 owner", () => {
    expect(collectHotkeys(config, t).map((e) => e.owner)).toEqual([
      "hotkey:hide",
      "hotkey:hide_only",
      "hotkey:show_only",
      "hotkey:hide_foreground",
      "hotkey:deck_cycle",
      "hotkey:capture_windows",
      "hotkey:capture_deck",
      "hotkey:close",
      "deck:default",
      "deck:work",
    ]);
  });

  it("显示名取热键页的标题与工作区名", () => {
    const entries = collectHotkeys(config, t);
    expect(entries[0]).toEqual({ owner: "hotkey:hide", combo: "Ctrl+Q", name: "t:hotkeys.hideShow" });
    expect(entries.at(-1)).toEqual({ owner: "deck:work", combo: "Ctrl+2", name: "摸鱼" });
    expect(entries.at(-2).name).toBe("t:home.defaultDeck");
  });

  it("缺字段时按未设置处理", () => {
    const entries = collectHotkeys({}, t);
    expect(entries).toHaveLength(8);
    expect(entries.every((e) => e.combo === "")).toBe(true);
  });
});

describe("hotkeyTable", () => {
  const t = (key, vars) => (vars ? `t:${key}:${vars.name}` : `t:${key}`);

  it("只列已设置的热键，顺序为热键页、工作区、窗口组", () => {
    const config = {
      hotkey: { hide_hotkey: "Ctrl+Q", hide_only_hotkey: "", close_hotkey: "  " },
      decks: [
        { id: "a", name: "工作", hotkey: "Alt+1" },
        { id: "b", name: "摸鱼", hotkey: "" },
      ],
      sets: [{ id: "s", name: "音乐", hotkey: "Alt+M" }],
    };
    expect(hotkeyTable(config, t)).toEqual([
      { combo: "Ctrl+Q", action: "t:hotkeys.hideShow" },
      { combo: "Alt+1", action: "t:globalHotkeys.tableDeck:工作" },
      { combo: "Alt+M", action: "t:globalHotkeys.tableSet:音乐" },
    ]);
  });

  it("什么都没设置时为空", () => {
    expect(hotkeyTable({}, t)).toEqual([]);
  });
});

describe("findDuplicate", () => {
  const entries = [
    { owner: "hotkey:hide", combo: "Ctrl+Q", name: "隐藏 / 显示窗口" },
    { owner: "hotkey:close", combo: "", name: "关闭核心" },
    { owner: "deck:work", combo: "Ctrl+Shift+2", name: "摸鱼" },
  ];

  it("与另一条热键组合相同时返回那一条", () => {
    expect(findDuplicate("Ctrl+Q", entries, "deck:game")?.owner).toBe("hotkey:hide");
  });

  it("两个工作区的直达热键相同也算重复", () => {
    expect(findDuplicate("Ctrl+Shift+2", entries, "deck:game")?.name).toBe("摸鱼");
  });

  it("不计修饰键顺序与大小写", () => {
    expect(findDuplicate("shift+ctrl+2", entries, "deck:game")?.owner).toBe("deck:work");
    expect(findDuplicate("Q+Ctrl", entries, "")?.owner).toBe("hotkey:hide");
  });

  it("排除自身：录制器重新录入原来的组合不算重复", () => {
    expect(findDuplicate("Ctrl+Q", entries, "hotkey:hide")).toBeNull();
  });

  it("未设置的组合既不查也不被查到", () => {
    expect(findDuplicate("", entries, "deck:game")).toBeNull();
    expect(findDuplicate("Alt+X", entries, "deck:game")).toBeNull();
  });

  // 手改过的配置里会出现这些写法，核心一律解析成同一条热键。
  it("认得核心接受的修饰键别名", () => {
    for (const combo of ["Control+Q", "CONTROL+q", "Q+ctrl"]) {
      expect(findDuplicate(combo, entries, "deck:game")?.owner, combo).toBe("hotkey:hide");
    }
    const close = [{ owner: "hotkey:close", combo: "Win+Esc", name: "关闭核心" }];
    for (const combo of ["Windows+Escape", "Meta+Esc", "Cmd+Esc", "Super+ESCAPE"]) {
      expect(findDuplicate(combo, close, "deck:game")?.owner, combo).toBe("hotkey:close");
    }
  });

  it("认得核心接受的主键别名与空格下划线写法", () => {
    const list = [
      { owner: "hotkey:hide", combo: "Ctrl+PageUp", name: "隐藏 / 显示窗口" },
      { owner: "hotkey:close", combo: "Ctrl+Delete", name: "关闭核心" },
      { owner: "deck:work", combo: "Ctrl+OEM_1", name: "摸鱼" },
    ];
    expect(findDuplicate("Ctrl+Prior", list, "deck:game")?.owner).toBe("hotkey:hide");
    expect(findDuplicate("Ctrl+Page Up", list, "deck:game")?.owner).toBe("hotkey:hide");
    expect(findDuplicate("Ctrl+Del", list, "deck:game")?.owner).toBe("hotkey:close");
    expect(findDuplicate("Ctrl+OEM1", list, "deck:game")?.owner).toBe("deck:work");
  });

  it("别名不同的按键仍是不同热键", () => {
    expect(findDuplicate("Ctrl+Enter", entries, "deck:game")).toBeNull();
    expect(findDuplicate("Alt+Q", entries, "deck:game")).toBeNull();
  });
});

describe("GLOBAL_HOTKEYS", () => {
  it("8 条热键，字段不重复，都登记了标题、分组与图标", () => {
    expect(GLOBAL_HOTKEYS).toHaveLength(8);
    expect(new Set(GLOBAL_HOTKEYS.map((h) => h.field)).size).toBe(8);
    for (const item of GLOBAL_HOTKEYS) {
      expect(item.labelKey, item.field).toMatch(/^hotkeys\./);
      expect(item.groupKey, item.field).toMatch(/^globalHotkeys\./);
      expect(item.icon, item.field).toBeTruthy();
    }
  });
});

describe("区分左右修饰键", () => {
  it("没开时左右归一且不重复，开着时原样保留", () => {
    expect(comboParts("LCtrl+RCtrl+Q")).toEqual(["Ctrl", "Q"]);
    expect(comboParts("LCtrl+RCtrl+Q", true)).toEqual(["LCtrl", "RCtrl", "Q"]);
    expect(comboParts("")).toEqual([]);
  });

  it("指明左右的组合只有钩子承载得了", () => {
    expect(requiresHook("LCtrl+Q", true)).toBe(true);
    expect(requiresHook("LCtrl+Q")).toBe(false);
    expect(requiresHook("Ctrl+Q", true)).toBe(false);
  });

  it("左右不同不算重复，与不分左右的那条算", () => {
    const entries = [{ owner: "a", combo: "LCtrl+Shift+Q", name: "a" }];
    expect(findDuplicate("RCtrl+Shift+Q", entries, "", true)).toBeNull();
    expect(findDuplicate("Ctrl+RShift+Q", entries, "", true)?.owner).toBe("a");
    expect(findDuplicate("RCtrl+Shift+Q", entries, "")?.owner).toBe("a");
  });

  it("按住的左右写进组合，分不出的仍写种类", () => {
    const e = { ctrlKey: true, shiftKey: true };
    expect(modifiersFromEvent(e)).toBe("Ctrl+Shift");
    expect(modifiersFromEvent(e, new Set(["RCtrl"]))).toBe("RCtrl+Shift");
  });
});
