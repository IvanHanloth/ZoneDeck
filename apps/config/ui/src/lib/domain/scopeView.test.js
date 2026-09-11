import {describe, expect, it} from "vitest";
import zhCN from "../../locales/zh-CN.js";
import {CORNER_FIELDS, overriddenCount, rowFields, scopeSections} from "./scopeView.js";

/** 缺键时不静默回落，测试才能发现拼错的文案键。 */
const MISSING = "<<missing>>";
const t = (key, params) => {
    const raw = zhCN[key];
    if (raw === undefined) return MISSING;
    return params
        ? raw.replace(/\{(\w+)\}/g, (_, k) => (k in params ? String(params[k]) : `{${k}}`))
        : raw;
};

/** 一份完整的生效配置，字段与后端 `DeckScope` 一致。 */
function fullScope(over = {}) {
    return {
        mute_after_hide: true,
        send_before_hide: false,
        resume_media_after_show: false,
        minimize_before_hide: false,
        hide_current: false,
        freeze_after_hide: true,
        enhanced_freeze: false,
        power_scope: "tree",
        efficiency_after_hide: false,
        efficiency_scope: "self",
        trim_memory_after_freeze: false,
        mouse: {
            left: {enabled: false, clicks: 1, modifiers: ""},
            middle: {enabled: true, clicks: 2, modifiers: ""},
            right: {enabled: false, clicks: 1, modifiers: ""},
            side1: {enabled: false, clicks: 1, modifiers: ""},
            side2: {enabled: false, clicks: 1, modifiers: ""},
            multi_click_ms: 400,
            allow_click_restore: true,
        },
        auto_hide_enabled: false,
        auto_hide_time: 10,
        top_left_hide: false,
        top_right_hide: false,
        bottom_left_hide: false,
        bottom_right_hide: false,
        allow_move_restore: true,
        corner_fast_only: false,
        ...over,
    };
}

/** 摊平成 行 id → 行，方便逐项断言。 */
function rowsByField(sections) {
    return Object.fromEntries(sections.flatMap((s) => s.rows).map((r) => [r.field, r]));
}

describe("rowFields", () => {
    it("恰好覆盖全部 20 个工作区级字段，没有重复", () => {
        const flat = rowFields.flat();
        expect(flat).toHaveLength(20);
        expect(new Set(flat).size).toBe(flat.length);
        expect(flat.slice().sort()).toEqual(Object.keys(fullScope()).sort());
    });

    it("四个角合为一行", () => {
        const rows = rowFields.filter((r) => r.some((f) => CORNER_FIELDS.includes(f)));
        expect(rows).toEqual([
            ["top_left_hide", "top_right_hide", "bottom_left_hide", "bottom_right_hide"],
        ]);
    });

    it("不再有热键行", () => {
        expect(rowFields.flat().filter((f) => /_(hotkey|hook|intercept)$/.test(f))).toEqual([]);
    });
});

describe("scopeSections", () => {
    it("文案键都能取到，不留占位", () => {
        const sections = scopeSections(fullScope(), {}, t);
        for (const section of sections) {
            expect(section.title).not.toBe(MISSING);
            for (const row of section.rows) {
                expect(row.label, row.field).not.toBe(MISSING);
                expect(row.value, row.field).not.toContain(MISSING);
            }
        }
    });

    it("按页面分组，顺序同工作区层导航", () => {
        const sections = scopeSections(fullScope(), {}, t);
        expect(sections.map((s) => s.tab)).toEqual(["hotkeys", "hide", "power"]);
    });

    it("布尔项显示开 / 关", () => {
        const rows = rowsByField(scopeSections(fullScope(), {}, t));
        expect(rows.mute_after_hide.value).toBe(zhCN["common.on"]);
        expect(rows.send_before_hide.value).toBe(zhCN["common.off"]);
    });

    it("枚举与分钟数取各自的文案", () => {
        const rows = rowsByField(scopeSections(fullScope(), {}, t));
        expect(rows.power_scope.value).toBe(zhCN["power.scopeTree"]);
        expect(rows.efficiency_scope.value).toBe(zhCN["power.scopeSelf"]);
        expect(rows.auto_hide_time.value).toBe(`10 ${zhCN["hotkeys.minutes"]}`);
    });

    it("鼠标只列启用了的按键，都没启用时显示未启用", () => {
        const rows = rowsByField(scopeSections(fullScope(), {}, t));
        expect(rows.mouse.value).toBe(`${zhCN["mouse.middle"]} ${zhCN["mouse.doubleClick"]}`);

        const none = fullScope({mouse: {middle: {enabled: false, clicks: 2}}});
        expect(rowsByField(scopeSections(none, {}, t)).mouse.value).toBe(zhCN["mouse.notEnabled"]);
    });

    it("四角列出已启用的角，都没启用时显示未启用", () => {
        const on = fullScope({top_left_hide: true, bottom_right_hide: true});
        expect(rowsByField(scopeSections(on, {}, t)).top_left_hide.value).toBe(
            `${zhCN["corner.topLeft"]}、${zhCN["corner.bottomRight"]}`,
        );
        expect(rowsByField(scopeSections(fullScope(), {}, t)).top_left_hide.value).toBe(
            zhCN["mouse.notEnabled"],
        );
    });

    it("覆盖了四角里任意一个，整行都算单独设置", () => {
        const rows = rowsByField(scopeSections(fullScope(), {bottom_left_hide: true}, t));
        expect(rows.top_left_hide.overridden).toBe(true);
        expect(rows.top_left_hide.fields).toEqual(CORNER_FIELDS);
        expect(rows.corner_fast_only.overridden).toBe(false);
    });

    it("没有任何覆盖时每行都跟随全局", () => {
        const sections = scopeSections(fullScope(), {}, t);
        expect(sections.flatMap((s) => s.rows).every((r) => !r.overridden)).toBe(true);
    });

    it("只看单独设置的：留下覆盖行，整组没有的分组去掉", () => {
        const overrides = {freeze_after_hide: false, power_scope: "image"};
        const sections = scopeSections(fullScope(overrides), overrides, t, true);
        expect(sections.map((s) => s.tab)).toEqual(["power"]);
        expect(sections[0].rows.map((r) => r.field)).toEqual(["power_scope", "freeze_after_hide"]);
    });

    it("没登记的字段落进「其他」，不静默丢掉", () => {
        const sections = scopeSections(fullScope({some_new_knob: true}), {}, t);
        const other = sections.at(-1);
        expect(other.title).toBe(zhCN["home.otherFields"]);
        expect(other.rows.map((r) => [r.label, r.value])).toEqual([["some_new_knob", zhCN["common.on"]]]);
    });
});

describe("overriddenCount", () => {
    it("数的是行不是字段：四个角算一行", () => {
        const overrides = {top_left_hide: true, bottom_right_hide: true};
        expect(overriddenCount(fullScope(overrides), overrides, t)).toBe(1);
    });

    it("没有覆盖时为零", () => {
        expect(overriddenCount(fullScope(), {}, t)).toBe(0);
    });
});
