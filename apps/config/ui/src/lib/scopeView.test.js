import {describe, expect, it} from "vitest";
import zhCN from "../locales/zh-CN.js";
import {overriddenCount, scopeSections} from "./scopeView.js";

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
        hide_hotkey: "Ctrl+Q",
        hide_hook: false,
        hide_intercept: false,
        hide_only_hotkey: "",
        hide_only_hook: false,
        hide_only_intercept: false,
        show_only_hotkey: "",
        show_only_hook: false,
        show_only_intercept: false,
        hide_foreground_hotkey: "",
        hide_foreground_hook: false,
        hide_foreground_intercept: false,
        mute_after_hide: true,
        send_before_hide: false,
        resume_media_after_show: false,
        minimize_before_hide: false,
        hide_current: false,
        hide_icon_after_hide: false,
        hide_config_after_hide: false,
        show_float_window: false,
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

/** 摊平成 字段 → 行，方便逐项断言。 */
function rowsByField(sections) {
    return Object.fromEntries(sections.flatMap((s) => s.rows).map((r) => [r.field, r]));
}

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

    it("热键空着显示已关闭，开着的开关缀在组合后面", () => {
        const scope = fullScope({hide_hook: true, hide_intercept: true});
        const rows = rowsByField(scopeSections(scope, {}, t));
        expect(rows.hide_only_hotkey.value).toBe(zhCN["recorder.disabled"]);
        expect(rows.hide_hotkey.value).toBe(
            `Ctrl+Q（${zhCN["hotkeys.hookShort"]}、${zhCN["hotkeys.interceptShort"]}）`,
        );
    });

    it("鼠标只列启用了的按键，都没启用时显示未启用", () => {
        const rows = rowsByField(scopeSections(fullScope(), {}, t));
        expect(rows.mouse.value).toBe(`${zhCN["mouse.middle"]} ${zhCN["mouse.doubleClick"]}`);

        const none = fullScope({mouse: {middle: {enabled: false, clicks: 2}}});
        expect(rowsByField(scopeSections(none, {}, t)).mouse.value).toBe(zhCN["mouse.notEnabled"]);
    });

    it("覆盖了热键三件套里任意一个，整行都算工作区级", () => {
        const rows = rowsByField(scopeSections(fullScope(), {hide_intercept: true}, t));
        expect(rows.hide_hotkey.overridden).toBe(true);
        expect(rows.hide_only_hotkey.overridden).toBe(false);
    });

    it("没有任何覆盖时每行都跟随全局", () => {
        const sections = scopeSections(fullScope(), {}, t);
        expect(sections.flatMap((s) => s.rows).every((r) => !r.overridden)).toBe(true);
    });

    it("只看特有的：留下覆盖行，整组没有的分组去掉", () => {
        const overrides = {freeze_after_hide: false, power_scope: "image"};
        const sections = scopeSections(fullScope(overrides), overrides, t, true);
        expect(sections).toHaveLength(1);
        expect(sections[0].rows.map((r) => r.field)).toEqual(["freeze_after_hide", "power_scope"]);
    });

    it("没登记的字段落进「其他」，不静默丢掉", () => {
        const scope = fullScope({some_new_knob: true});
        const sections = scopeSections(scope, {}, t);
        const other = sections.at(-1);
        expect(other.title).toBe(zhCN["home.otherFields"]);
        expect(other.rows.map((r) => r.field)).toEqual(["some_new_knob"]);
    });

    it("界面上还没放出来的字段不列出", () => {
        const rows = rowsByField(scopeSections(fullScope(), {}, t));
        expect(rows.show_float_window).toBeUndefined();
    });

    it("热键三件套里的开关不单独占一行", () => {
        const rows = rowsByField(scopeSections(fullScope(), {}, t));
        expect(rows.hide_hook).toBeUndefined();
        expect(rows.hide_intercept).toBeUndefined();
    });
});

describe("overriddenCount", () => {
    it("数的是行不是字段：热键三件套算一行", () => {
        const overrides = {hide_hotkey: "Ctrl+1", hide_hook: true, hide_intercept: true};
        expect(overriddenCount(fullScope(overrides), overrides, t)).toBe(1);
    });

    it("没有覆盖时为零", () => {
        expect(overriddenCount(fullScope(), {}, t)).toBe(0);
    });
});
