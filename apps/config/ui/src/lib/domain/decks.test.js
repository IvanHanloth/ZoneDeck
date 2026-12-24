import { afterEach, describe, expect, it } from "vitest";
import { mainHideUnbound,
    capturable,
  cascadeStyle,
  deckName,
  fallbackName,
  groupsSharing,
  itemLabel,
  newDeckId,
  nextDeckName,
  previewItems,
  replaceSummary,
  ruleKey,
  settleDeckName,
  sharedRuleCount,
  successorOf,
} from "./decks.js";
import { setLangPref, t as translate } from "../stores/i18n.svelte.js";

/** 取文案的替身：返回键，带序号时附在 # 后，断言里看得出回退到了哪个键。 */
const t = (key, params) => (params?.n == null ? key : `${key}#${params.n}`);

describe("fallbackName", () => {
  it("默认工作区回退到专名", () => {
    expect(fallbackName({ id: "default", order: 0 }, t)).toBe("home.defaultDeck");
  });

  it("其余工作区按序号回退到「工作区 {n}」", () => {
    expect(fallbackName({ id: "deck-abc", order: 2 }, t)).toBe("home.unnamed#3");
  });

  it("缺失的工作区按第 1 个处理", () => {
    expect(fallbackName(null, t)).toBe("home.unnamed#1");
  });
});

describe("deckName", () => {
  it("有名字就用名字", () => {
    expect(deckName({ id: "default", name: "摸鱼" }, t)).toBe("摸鱼");
  });

  it("空名字回退到默认名称", () => {
    expect(deckName({ id: "default", name: "" }, t)).toBe("home.defaultDeck");
    expect(deckName({ id: "deck-1", name: "", order: 1 }, t)).toBe("home.unnamed#2");
  });
});

describe("nextDeckName", () => {
  afterEach(() => setLangPref("zh-CN"));

  /** 同 mock：未命名的默认工作区与另外两个。 */
  const mockDecks = [
    { id: "default", name: "", order: 0 },
    { id: "deck-work", name: "摸鱼专用", order: 1 },
    { id: "deck-empty", name: "会议模式", order: 2 },
  ];

  it("从现有数量加 1 起", () => {
    expect(nextDeckName(mockDecks, t)).toBe("home.unnamed#4");
    expect(nextDeckName([], t)).toBe("home.unnamed#1");
  });

  it("名称已被占用就继续递增", () => {
    const decks = [
      { id: "a", name: "工作区 3", order: 0 },
      { id: "b", name: "工作区 4", order: 1 },
    ];
    expect(nextDeckName(decks, translate)).toBe("工作区 5");
  });

  it.each([
    ["zh-CN", "工作区 4"],
    ["en", "Workspace 4"],
    ["zh-TW", "工作區 4"],
  ])("%s 下已有 3 个工作区时得到「%s」", (lang, name) => {
    setLangPref(lang);
    expect(nextDeckName(mockDecks, translate)).toBe(name);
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
    for (const h of [0, 112, 400]) {
      for (const n of [2, 3, 4, 5]) {
        for (let i = 0; i < n; i++) {
          const s = cascadeStyle(i, n, h);
          expect(pct(s, "left")).toBeGreaterThanOrEqual(0);
          expect(pct(s, "left") + 46).toBeLessThanOrEqual(100);
          expect(pct(s, "top")).toBeGreaterThanOrEqual(0);
          expect(pct(s, "top") + 55).toBeLessThanOrEqual(100);
        }
      }
    }
  });

  it("后面的窗口盖在前面的上方", () => {
    expect(cascadeStyle(0, 3)).toContain("z-index: 1");
    expect(cascadeStyle(2, 3)).toContain("z-index: 3");
  });

  it("矮的预览区加大纵向错位，露出下层的标题栏；够高时不变", () => {
    const stepPx = (n, h) =>
      ((pct(cascadeStyle(1, n, h), "top") - pct(cascadeStyle(0, n, h), "top")) / 100) * h;
    expect(stepPx(2, 112)).toBeCloseTo(25);
    expect(stepPx(3, 112)).toBeGreaterThan(20);
    expect(cascadeStyle(1, 3, 400)).toBe(cascadeStyle(1, 3));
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

describe("replaceSummary", () => {
  it("计出将移除的窗口规则与进程规则", () => {
    const deck = { window_rules: [{ title: "a" }], process_rules: [{ process: "b" }, { process: "c" }] };
    expect(replaceSummary(deck)).toEqual({ windows: 1, processes: 2 });
  });

  it("没有规则或没有工作区时都为 0", () => {
    expect(replaceSummary({})).toEqual({ windows: 0, processes: 0 });
    expect(replaceSummary(null)).toEqual({ windows: 0, processes: 0 });
  });
});

describe("successorOf", () => {
  const decks = (...ids) => ids.map((id) => (id.endsWith("*") ? {id: id[0], guard: {}} : {id}));

  it("取后面一个，到末尾就从头找", () => {
    expect(successorOf(decks("a", "b", "c"), "a").id).toBe("b");
    expect(successorOf(decks("a", "b", "c"), "c").id).toBe("a");
  });

  it("跳过设了访问密码的，全都设了就没有", () => {
    expect(successorOf(decks("a", "b*", "c"), "a").id).toBe("c");
    expect(successorOf(decks("a*", "b", "c*"), "b")).toBe(null);
  });

  it("被删的那个自己不算", () => {
    expect(successorOf(decks("a"), "a")).toBe(null);
  });
});

describe("capturable", () => {
    const w = (over) => ({
        title: "窗口",
        hwnd: 1,
        process: "app.exe",
        visible: true,
        ...over,
    });

    it("只收可见且有标题的窗口", () => {
        const got = capturable([
            w({hwnd: 1}),
            w({hwnd: 2, visible: false}),
            w({hwnd: 3, title: ""}),
            w({hwnd: 4, title: "无标题窗口"}),
        ]);
        expect(got.map((x) => x.hwnd)).toEqual([1]);
    });

    it("跳过 ZoneDeck 自己的窗口", () => {
        // 绑上核心等于自断热键。
        const got = capturable([
            w({hwnd: 1, process: "ZoneDeck.exe"}),
            w({hwnd: 2, process: "config.exe"}),
            w({hwnd: 3, process: "notepad.exe"}),
        ]);
        expect(got.map((x) => x.process)).toEqual(["notepad.exe"]);
    });

    it("跳过白名单里跳过隐藏的程序，只跳过冻结或静音的照收", () => {
        const live = [
            w({hwnd: 1, process: "explorer.exe", path: "C:\\Windows\\explorer.exe"}),
            w({hwnd: 2, process: "music.exe", path: "D:\\Music\\music.exe"}),
            w({hwnd: 3, process: "steam_game.exe", path: "D:\\Games\\steam_game.exe"}),
            w({hwnd: 4, process: "notepad.exe", path: "C:\\Windows\\notepad.exe"}),
        ];
        const rule = (over) => ({
            process: "",
            path: "",
            by_name: true,
            ignore_hide: true,
            ignore_freeze: false,
            ignore_mute: false,
            ...over,
        });
        const left = (...rules) => capturable(live, rules).map((x) => x.hwnd);
        expect(left(rule({process: "Explorer.EXE"}))).toEqual([2, 3, 4]);
        expect(left(rule({path: "d:\\music\\music.exe", by_name: false}))).toEqual([1, 3, 4]);
        expect(left(rule({regex: "^steam_"}))).toEqual([1, 2, 4]);
        const muteOnly = rule({process: "music.exe", ignore_hide: false, ignore_mute: true});
        expect(left(muteOnly)).toEqual([1, 2, 3, 4]);
    });

    it("按句柄去重", () => {
        expect(capturable([w({hwnd: 7}), w({hwnd: 7})])).toHaveLength(1);
    });

    it("visible 缺省视为可见", () => {
        const item = w({hwnd: 1});
        delete item.visible;
        expect(capturable([item])).toHaveLength(1);
    });
});

describe("settleDeckName", () => {
  const decks = [
    { id: "default", name: "", order: 0 },
    { id: "deck-work", name: "摸鱼专用", order: 1 },
    { id: "deck-meet", name: "会议模式", order: 2 },
  ];

  it("改了名字就用新名字，前后空白去掉", () => {
    expect(settleDeckName(decks[2], "  摸鱼 ", decks, t)).toBe("摸鱼");
  });

  it("清空名称时写入「工作区 {n}」，不再按位置显示", () => {
    expect(settleDeckName(decks[2], "   ", decks, translate)).toBe("工作区 3");
    expect(settleDeckName(decks[2], "", decks, translate)).toBe("工作区 3");
  });

  it("默认工作区清空后仍留空，它有专名", () => {
    expect(settleDeckName(decks[0], "", decks, translate)).toBe("");
  });

  it("重名判定不算它自己", () => {
    const list = [
      { id: "a", name: "工作区 2", order: 0 },
      { id: "b", name: "工作区 3", order: 1 },
    ];
    expect(settleDeckName(list[0], "", list, translate)).toBe("工作区 2");
  });
});

describe("ruleKey / groupsSharing", () => {
  const chatWin = {title: "微信", process: "WeChat.exe"};
  const sameWin = {title: "微信", process: "wechat.exe", hwnd: 999};
  const byName = {process: "Spotify.exe", path: "C:\\Spotify.exe", by_name: true};
  const byPath = {process: "Spotify.exe", path: "C:\\Spotify.exe", by_name: false};

  it("treats the same window as the same thing whatever its handle", () => {
    expect(ruleKey("window", chatWin)).toBe(ruleKey("window", sameWin));
    expect(ruleKey("window", {regex: "微信"})).not.toBe(ruleKey("window", chatWin));
    expect(ruleKey("process", byName)).not.toBe(ruleKey("process", byPath));
  });

  it("lists the other groups that bind the rule, never itself", () => {
    const w1 = {id: "w1", window_rules: [chatWin], process_rules: []};
    const w2 = {id: "w2", window_rules: [], process_rules: [byName]};
    const chat = {id: "chat", window_rules: [sameWin], process_rules: []};
    const groups = [
      {group: w1, kind: "workspace"},
      {group: w2, kind: "workspace"},
      {group: chat, kind: "set"},
    ];
    expect(groupsSharing("window", chatWin, groups, "w1").map((g) => g.group.id)).toEqual(["chat"]);
    expect(groupsSharing("process", byName, groups, "chat")).toEqual([groups[1]]);
    expect(sharedRuleCount(w1, [chat])).toBe(1);
    // 一边整个程序、一边单个窗口，也算重叠
    const wholeChat = {id: "w3", window_rules: [], process_rules: [{process: "wechat.exe", by_name: true}]};
    expect(groupsSharing("process", wholeChat.process_rules[0], [...groups], "w3").map((g) => g.group.id))
      .toEqual(["w1", "chat"]);
    expect(sharedRuleCount(w2, [chat])).toBe(0);
  });
});

describe("legacy window group name", () => {
  it("names the set migrated from v3.2.0 so its old bindings are recognisable", () => {
    expect(fallbackName({id: "set-legacy", order: 0}, t, "set")).toBe("sets.legacyName");
    expect(fallbackName({id: "set-legacy", order: 0}, t, "workspace")).toBe("home.unnamed#1");
    expect(deckName({id: "set-legacy", name: "聊天"}, t, "set")).toBe("聊天");
  });
});

describe("mainHideUnbound", () => {
  const empty = { window_rules: [], process_rules: [] };
  const bound = { window_rules: [{ title: "x" }], process_rules: [] };

  it("没有绑定、不藏前台窗口、没有跟随的窗口组时为真", () => {
    expect(mainHideUnbound(empty, { hide_current: false }, [])).toBe(true);
    expect(mainHideUnbound(empty, {}, [{ ...bound, follow_main_hide: false }])).toBe(true);
    expect(mainHideUnbound(empty, {}, [{ ...empty, follow_main_hide: true }])).toBe(true);
  });

  it("有任何一样能藏的就为假", () => {
    expect(mainHideUnbound(bound, {}, [])).toBe(false);
    expect(mainHideUnbound(empty, { hide_current: true }, [])).toBe(false);
    expect(mainHideUnbound(empty, {}, [{ ...bound, follow_main_hide: true }])).toBe(false);
    expect(mainHideUnbound(null, {}, [])).toBe(false);
  });
});
