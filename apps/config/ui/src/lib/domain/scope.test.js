import {describe, expect, it} from "vitest";
import {
    isOverridden,
    isRowOverridden,
    mergeChanges,
    overriddenFields,
    resolveScope,
    revertFields,
} from "./scope.js";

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

describe("overriddenFields", () => {
    it("只列真正设过的键", () => {
        expect(overriddenFields({a: 1, b: null, c: false})).toEqual(["a", "c"]);
        expect(overriddenFields(null)).toEqual([]);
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

describe("isRowOverridden", () => {
    const corners = ["top_left_hide", "top_right_hide", "bottom_left_hide", "bottom_right_hide"];

    it("行里任一字段被覆盖即为真", () => {
        expect(isRowOverridden({bottom_left_hide: false}, corners)).toBe(true);
    });

    it("行外的覆盖、null 与空覆盖项都不算", () => {
        expect(isRowOverridden({freeze_after_hide: true}, corners)).toBe(false);
        expect(isRowOverridden({top_left_hide: null}, corners)).toBe(false);
        expect(isRowOverridden(null, corners)).toBe(false);
    });
});

describe("revertFields", () => {
    it("整行删除，并返回被删的旧值", () => {
        const overrides = {top_left_hide: true, bottom_right_hide: false, freeze_after_hide: true};
        const removed = revertFields(overrides, [
            "top_left_hide",
            "top_right_hide",
            "bottom_left_hide",
            "bottom_right_hide",
        ]);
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
