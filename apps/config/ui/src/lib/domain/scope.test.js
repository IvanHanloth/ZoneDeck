import {describe, expect, it} from "vitest";
import {
    changedKeys,
    countOverriddenRows,
    isOverridden,
    isRowOverridden,
    mergeChanges,
    needsReseed,
    resolveScope,
    revertFields,
    settleChanges,
} from "./scope.js";

const CORNERS = ["top_left_hide", "top_right_hide", "bottom_left_hide", "bottom_right_hide"];

describe("resolveScope", () => {
    const global = {hide_hotkey: "Ctrl+Q", freeze_after_hide: false, auto_hide_time: 5};

    it("没覆盖的项一律用全局", () => {
        expect(resolveScope({}, global)).toEqual(global);
        expect(resolveScope(null, global)).toEqual(global);
    });

    it("覆盖过的项用自己的，其余仍跟着全局", () => {
        const got = resolveScope({freeze_after_hide: true}, global);
        expect(got.freeze_after_hide).toBe(true);
        expect(got.hide_hotkey).toBe("Ctrl+Q");
    });

    it("null 表示用全局，不该盖掉全局值", () => {
        // 手改配置或后端省略字段时会出现 null。
        expect(resolveScope({hide_hotkey: null}, global).hide_hotkey).toBe("Ctrl+Q");
    });

    it("不改动传入的两个对象", () => {
        const overrides = {freeze_after_hide: true};
        resolveScope(overrides, global);
        expect(overrides).toEqual({freeze_after_hide: true});
        expect(global.freeze_after_hide).toBe(false);
    });
});

describe("isOverridden", () => {
    it("设过就是单独设置，哪怕值与全局相同", () => {
        expect(isOverridden({freeze_after_hide: false}, "freeze_after_hide")).toBe(true);
    });

    it("没设过、或显式为 null，都是用全局", () => {
        expect(isOverridden({}, "freeze_after_hide")).toBe(false);
        expect(isOverridden({freeze_after_hide: null}, "freeze_after_hide")).toBe(false);
        expect(isOverridden(null, "freeze_after_hide")).toBe(false);
    });

    it("值为 false / 0 / 空串同样算设过", () => {
        expect(isOverridden({a: false}, "a")).toBe(true);
        expect(isOverridden({a: 0}, "a")).toBe(true);
        expect(isOverridden({a: ""}, "a")).toBe(true);
    });
});

describe("mergeChanges", () => {
    const global = {hide_hotkey: "Ctrl+Q", freeze_after_hide: false, auto_hide_time: 5};

    it("只记真正变了的项", () => {
        const overrides = {};
        const effective = resolveScope(overrides, global);
        const changed = mergeChanges(overrides, {...effective, freeze_after_hide: true}, effective);
        expect(changed).toBe(true);
        expect(overrides).toEqual({freeze_after_hide: true});
    });

    it("一项都没变时不产生覆盖", () => {
        const overrides = {};
        const effective = resolveScope(overrides, global);
        expect(mergeChanges(overrides, effective, effective)).toBe(false);
        expect(overrides).toEqual({});
    });

    it("没动过的项不因一次回写被钉成覆盖，此后仍跟着全局", () => {
        const overrides = {};
        const effective = resolveScope(overrides, global);
        mergeChanges(overrides, {...effective, freeze_after_hide: true}, effective);
        const moved = {...global, hide_hotkey: "Ctrl+G"};
        expect(resolveScope(overrides, moved).hide_hotkey).toBe("Ctrl+G");
    });

    it("已覆盖的项改成与全局相同的值，仍是单独设置", () => {
        const overrides = {freeze_after_hide: true};
        const effective = resolveScope(overrides, global);
        mergeChanges(overrides, {...effective, freeze_after_hide: false}, effective);
        expect(isOverridden(overrides, "freeze_after_hide")).toBe(true);
        // 全局改了也不该跟着漂。
        expect(resolveScope(overrides, {...global, freeze_after_hide: true}).freeze_after_hide).toBe(
            false,
        );
    });

    it("嵌套对象按内容比较，没改就不记", () => {
        const g = {mouse: {middle: {enabled: true, clicks: 2}}};
        const overrides = {};
        const effective = resolveScope(overrides, g);
        expect(mergeChanges(overrides, structuredClone(effective), effective)).toBe(false);
        expect(overrides).toEqual({});
    });

    it("嵌套对象内容变了要记下来", () => {
        const g = {mouse: {middle: {enabled: true, clicks: 2}}};
        const overrides = {};
        const effective = resolveScope(overrides, g);
        const next = structuredClone(effective);
        next.mouse.middle.clicks = 3;
        expect(mergeChanges(overrides, next, effective)).toBe(true);
        expect(overrides.mouse.middle.clicks).toBe(3);
    });
});

describe("settleChanges", () => {
    const global = {mute_after_hide: true, freeze_after_hide: false};

    it("进入时跟随全局，改了又改回：撤掉这条覆盖", () => {
        const entryEffective = resolveScope({}, global);
        const overrides = {freeze_after_hide: false};
        expect(settleChanges(overrides, {}, {...entryEffective}, entryEffective)).toEqual([
            "freeze_after_hide",
        ]);
        expect(overrides).toEqual({});
    });

    it("进入时跟随全局，改成了别的值：保留覆盖", () => {
        const entryEffective = resolveScope({}, global);
        const overrides = {freeze_after_hide: true};
        settleChanges(overrides, {}, {...entryEffective, freeze_after_hide: true}, entryEffective);
        expect(overrides).toEqual({freeze_after_hide: true});
    });

    it("进入时已单独设置，改回进入时的值：保留覆盖", () => {
        const entryOverrides = {freeze_after_hide: true};
        const entryEffective = resolveScope(entryOverrides, global);
        const overrides = {freeze_after_hide: true};
        settleChanges(overrides, entryOverrides, {...entryEffective}, entryEffective);
        expect(overrides).toEqual({freeze_after_hide: true});
    });

    it("进入时已单独设置，改成与全局相同的值：仍是单独设置", () => {
        const entryOverrides = {freeze_after_hide: true};
        const entryEffective = resolveScope(entryOverrides, global);
        const overrides = {freeze_after_hide: false};
        settleChanges(overrides, entryOverrides, {...entryEffective, freeze_after_hide: false}, entryEffective);
        expect(overrides).toEqual({freeze_after_hide: false});
    });

    it("同一次进入里打开再关回：覆盖项回到进入时的样子", () => {
        const entryOverrides = {mute_after_hide: false};
        const entryEffective = resolveScope(entryOverrides, global);
        const overrides = structuredClone(entryOverrides);
        let baseline = {...entryEffective};

        const on = {...baseline, freeze_after_hide: true};
        mergeChanges(overrides, on, baseline);
        settleChanges(overrides, entryOverrides, on, entryEffective);
        baseline = on;
        expect(overrides).toEqual({mute_after_hide: false, freeze_after_hide: true});

        const off = {...baseline, freeze_after_hide: false};
        mergeChanges(overrides, off, baseline);
        settleChanges(overrides, entryOverrides, off, entryEffective);
        expect(overrides).toEqual(entryOverrides);
    });

    it("一行里只撤掉回到原值的字段", () => {
        const g = {top_left_hide: false, top_right_hide: false, bottom_left_hide: false, bottom_right_hide: false};
        const entryEffective = resolveScope({}, g);
        const overrides = {top_left_hide: true, bottom_right_hide: false};
        const snapshot = {...entryEffective, top_left_hide: true};
        settleChanges(overrides, {}, snapshot, entryEffective);
        expect(overrides).toEqual({top_left_hide: true});
        expect(isRowOverridden(overrides, CORNERS)).toBe(true);
    });
});

describe("isRowOverridden", () => {
    it("行里任一字段被覆盖即为真", () => {
        expect(isRowOverridden({bottom_left_hide: false}, CORNERS)).toBe(true);
    });

    it("行外的覆盖、null 与空覆盖项都不算", () => {
        expect(isRowOverridden({freeze_after_hide: true}, CORNERS)).toBe(false);
        expect(isRowOverridden({top_left_hide: null}, CORNERS)).toBe(false);
        expect(isRowOverridden(null, CORNERS)).toBe(false);
    });
});

describe("countOverriddenRows", () => {
    const overrides = {top_left_hide: true, bottom_right_hide: false, auto_hide_time: 15};
    const byOverrides = (fields) => isRowOverridden(overrides, fields);

    it("数的是行不是字段：四个角算一行", () => {
        expect(countOverriddenRows([CORNERS, ["auto_hide_time"]], byOverrides)).toBe(2);
    });

    it("跟随全局的行与空行不计", () => {
        expect(countOverriddenRows([["auto_hide_enabled"], []], byOverrides)).toBe(0);
    });

    it("判定交给调用方：全局配置页按「有工作区单独设置」来数", () => {
        const decks = [{overrides: {}}, {overrides: {mute_after_hide: false}}];
        const anyDeck = (fields) => decks.some((d) => isRowOverridden(d.overrides, fields));
        expect(countOverriddenRows(new Set([["mute_after_hide"], ["hide_current"]]), anyDeck)).toBe(1);
    });
});

describe("revertFields", () => {
    it("整行删除，并返回被删的旧值", () => {
        const overrides = {top_left_hide: true, bottom_right_hide: false, freeze_after_hide: true};
        const removed = revertFields(overrides, CORNERS);
        expect(removed).toEqual({top_left_hide: true, bottom_right_hide: false});
        expect(overrides).toEqual({freeze_after_hide: true});
    });

    it("改回后这一行跟着全局走", () => {
        const overrides = {mouse: {middle: {enabled: false, clicks: 2}}};
        revertFields(overrides, ["mouse"]);
        const global = {mouse: {middle: {enabled: true, clicks: 2}}};
        expect(resolveScope(overrides, global).mouse).toEqual(global.mouse);
    });

    it("本来就跟随全局时什么都不删", () => {
        const overrides = {freeze_after_hide: true};
        expect(revertFields(overrides, ["enhanced_freeze"])).toEqual({});
        expect(overrides).toEqual({freeze_after_hide: true});
    });
});

describe("changedKeys", () => {
    it("内容相同时为空，嵌套对象按内容比较", () => {
        const a = {mute_after_hide: false, mouse: {middle: {enabled: true}}};
        expect(changedKeys(a, structuredClone(a))).toEqual([]);
    });

    it("改回全局删掉的键、撤销写回的键都算", () => {
        expect(changedKeys({mute_after_hide: false, hide_current: true}, {hide_current: true})).toEqual([
            "mute_after_hide",
        ]);
        expect(changedKeys({}, {mute_after_hide: false})).toEqual(["mute_after_hide"]);
    });

    it("嵌套对象内容变了要列出", () => {
        const before = {mouse: {middle: {enabled: true, clicks: 2}}};
        const after = {mouse: {middle: {enabled: true, clicks: 3}}};
        expect(changedKeys(before, after)).toEqual(["mouse"]);
    });
});

describe("needsReseed", () => {
    const deck = {id: "a", overrides: {}};

    it("第一次摊开，以及换了工作区时要摊开", () => {
        expect(needsReseed(null, deck)).toBe(true);
        expect(needsReseed({id: "b"}, deck)).toBe(true);
    });

    it("整份重读配置后，同一个工作区也是新对象，要重新摊开", () => {
        expect(needsReseed(deck, structuredClone(deck))).toBe(true);
    });

    it("还是同一个对象时不动；没有工作区时不摊", () => {
        expect(needsReseed(deck, deck)).toBe(false);
        expect(needsReseed(deck, null)).toBe(false);
    });
});
