import {readFileSync} from "node:fs";
import {fileURLToPath} from "node:url";
import {describe, expect, it} from "vitest";
import zhCN from "../../locales/zh-CN.js";
import {mockInvoke} from "../ipc/mock.js";
import DECK_SCOPE_FIELDS from "./deckScopeFields.json";
import {formatField, overriddenBy, overriddenCount, rowFields, scopeSections} from "./scopeView.js";

/** 缺键时不静默回落，测试才能发现拼错的文案键。 */
const MISSING = "<<missing>>";
const t = (key, params) => {
    const raw = zhCN[key];
    if (raw === undefined) return MISSING;
    return params
        ? raw.replace(/\{(\w+)\}/g, (_, k) => (k in params ? String(params[k]) : `{${k}}`))
        : raw;
};

const DECK_RS = fileURLToPath(new URL("../../../../../../crates/common/src/config/deck.rs", import.meta.url));

/** Rust 侧 `deck_scope! { … }` 声明的字段。 */
function rustDeckScopeFields() {
    const source = readFileSync(DECK_RS, "utf8");
    const block = source.match(/^deck_scope!\s*\{([\s\S]*?)^\}/m);
    return [...block[1].matchAll(/^\s*(\w+)\s*:/gm)].map((m) => m[1]);
}

/** 一份完整的生效配置，字段与后端 `DeckScope` 一致。 */
function fullScope(over = {}) {
    return {
        mute_after_hide: true,
        send_before_hide: false,
        resume_media_after_show: false,
        minimize_before_hide: false,
        hide_current: false,
        hide_icon_after_hide: false,
        hide_config_after_hide: true,
        hide_app_tray_icons: false,
        freeze_after_hide: true,
        enhanced_freeze: false,
        power_scope: "tree",
        efficiency_after_hide: false,
        efficiency_scope: "self",
        trim_memory_after_freeze: false,
        mouse_enabled: true,
        corners_enabled: true,
        auto_hide_enabled: false,
        auto_hide_time: 10,
        mouse: {
            left: {enabled: false, clicks: 1, modifiers: ""},
            middle: {enabled: true, clicks: 2, modifiers: ""},
            right: {enabled: false, clicks: 1, modifiers: ""},
            side1: {enabled: true, clicks: 1, modifiers: "Ctrl"},
            side2: {enabled: false, clicks: 1, modifiers: ""},
        },
        top_left_hide: false,
        top_right_hide: true,
        bottom_left_hide: false,
        bottom_right_hide: true,
        ...over,
    };
}

/** 摊平成 行 id → 行，方便逐项断言。 */
function rowsByField(sections) {
    return Object.fromEntries(sections.flatMap((s) => s.rows).map((r) => [r.field, r]));
}

describe("字段清单对账", () => {
    it("deckScopeFields.json 与 Rust 的 deck_scope! 一致", () => {
        expect(rustDeckScopeFields().sort()).toEqual([...DECK_SCOPE_FIELDS].sort());
    });

    it("rowFields 恰好覆盖 deckScopeFields.json 的全部字段，没有重复", () => {
        const flat = rowFields.flat();
        expect(new Set(flat).size).toBe(flat.length);
        expect(flat.slice().sort()).toEqual([...DECK_SCOPE_FIELDS].sort());
    });

    it("测试用的完整配置也与清单一致", () => {
        expect(Object.keys(fullScope()).sort()).toEqual([...DECK_SCOPE_FIELDS].sort());
    });

    it("预览用 mock 的 global_scope 也与清单一致", async () => {
        const {config} = await mockInvoke("load_config");
        expect(Object.keys(config.global_scope).sort()).toEqual([...DECK_SCOPE_FIELDS].sort());
    });
});

describe("rowFields", () => {
    it("鼠标与四角各成一行：通道开关连同它管着的绑定；机制不在工作区级", () => {
        expect(rowFields.slice(0, 4)).toEqual([
            ["mouse_enabled", "mouse"],
            ["corners_enabled", "top_left_hide", "top_right_hide", "bottom_left_hide", "bottom_right_hide"],
            ["auto_hide_enabled"],
            ["auto_hide_time"],
        ]);
        const mechanics = ["multi_click_ms", "allow_click_restore", "corner_fast_only", "allow_move_restore"];
        expect(rowFields.flat().filter((f) => mechanics.includes(f))).toEqual([]);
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

    it("通道开关显示开 / 关，只有被覆盖的那个算单独设置", () => {
        const overrides = {mouse_enabled: false};
        const rows = rowsByField(scopeSections(fullScope(overrides), overrides, t));
        expect(rows.mouse_enabled.value).toBe(zhCN["common.off"]);
        expect(rows.mouse_enabled.overridden).toBe(true);
        expect(rows.corners_enabled.overridden).toBe(false);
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

    it("改了按键或某个角，整行算单独设置", () => {
        const overrides = {top_left_hide: true, mouse: fullScope().mouse};
        const rows = rowsByField(scopeSections(fullScope(overrides), overrides, t));
        expect(rows.mouse_enabled.overridden).toBe(true);
        expect(rows.corners_enabled.overridden).toBe(true);
    });

    it("窗口组的手势绑定是自己的，不列进单独设置", () => {
        const overrides = {mouse_enabled: false, corners_enabled: false, auto_hide_time: 5, mute_after_hide: false};
        const sections = scopeSections(fullScope(overrides), overrides, t, true, true);
        expect(sections.flatMap((s) => s.rows).map((r) => r.field)).toEqual(["mute_after_hide"]);
        expect(overriddenCount(fullScope(overrides), overrides, t, true)).toBe(1);
        expect(overriddenCount(fullScope(overrides), overrides, t)).toBe(4);
    });

    it("没登记的字段落进「其他」，不静默丢掉", () => {
        const sections = scopeSections(fullScope({some_new_knob: true}), {}, t);
        const other = sections.at(-1);
        expect(other.title).toBe(zhCN["home.otherFields"]);
        expect(other.rows.map((r) => [r.label, r.value])).toEqual([["some_new_knob", zhCN["common.on"]]]);
    });
});

describe("formatField", () => {
    it("按所在行的类型格式化", () => {
        const scope = fullScope({power_scope: "image"});
        expect(formatField("mute_after_hide", scope, t)).toBe(zhCN["common.on"]);
        expect(formatField("power_scope", scope, t)).toBe(zhCN["power.scopeImage"]);
        expect(formatField("auto_hide_time", scope, t)).toBe(`10 ${zhCN["hotkeys.minutes"]}`);
        expect(formatField("corners_enabled", scope, t)).toBe(
            [zhCN["corner.topRight"], zhCN["corner.bottomRight"]].join(zhCN["common.listSep"]),
        );
    });

    it("鼠标行列出绑定了的键与触发方式，不显示 [object Object]", () => {
        const scope = fullScope();
        const want = [
            `${zhCN["mouse.middle"]} ${zhCN["mouse.doubleClick"]}`,
            `${zhCN["mouse.side1"]} Ctrl + ${zhCN["mouse.singleClick"]}`,
        ].join(zhCN["common.listSep"]);
        expect(formatField("mouse_enabled", scope, t)).toBe(want);
        expect(formatField("mouse", scope, t)).toBe(want);
    });

    it("通道关着显示「关」，开着却一个都没选显示「未启用」", () => {
        const none = {top_left_hide: false, top_right_hide: false, bottom_left_hide: false, bottom_right_hide: false};
        expect(formatField("mouse", fullScope({mouse_enabled: false}), t)).toBe(zhCN["common.off"]);
        expect(formatField("top_left_hide", fullScope({corners_enabled: false}), t)).toBe(zhCN["common.off"]);
        expect(formatField("corners_enabled", fullScope(none), t)).toBe(zhCN["mouse.notEnabled"]);
        expect(formatField("mouse", fullScope({mouse: {}}), t)).toBe(zhCN["mouse.notEnabled"]);
    });

    it("没登记的字段按原始值显示", () => {
        expect(formatField("some_new_knob", {some_new_knob: 3}, t)).toBe("3");
        expect(formatField("some_new_knob", {some_new_knob: ""}, t)).toBe(zhCN["common.empty"]);
        expect(formatField("some_new_knob", {}, t)).toBe(zhCN["common.empty"]);
    });
});

describe("overriddenBy", () => {
    const global = fullScope();
    const decks = [
        {id: "default", name: "", overrides: {}},
        {id: "deck-empty", name: "会议模式", overrides: {mute_after_hide: false}},
        {id: "deck-work", name: "摸鱼专用", overrides: {corners_enabled: false, mute_after_hide: null}},
    ];

    it("列出单独设置了这一行的工作区及各自的值", () => {
        expect(overriddenBy(decks, global, ["mute_after_hide"], t)).toEqual([
            {deck: decks[1], name: "会议模式", value: zhCN["common.off"]},
        ]);
    });

    it("多字段的行按整行判定，值取整行的文案", () => {
        const got = overriddenBy(decks, global, ["corners_enabled", "auto_hide_time"], t);
        expect(got.map((r) => [r.name, r.value])).toEqual([["摸鱼专用", zhCN["common.off"]]]);
    });

    it("没有工作区单独设置时为空", () => {
        expect(overriddenBy(decks, global, ["hide_current"], t)).toEqual([]);
    });
});

describe("overriddenCount", () => {
    it("数的是行不是字段", () => {
        const overrides = {mouse_enabled: false, auto_hide_enabled: true, auto_hide_time: 30};
        expect(overriddenCount(fullScope(overrides), overrides, t)).toBe(3);
    });

    it("没有覆盖时为零", () => {
        expect(overriddenCount(fullScope(), {}, t)).toBe(0);
    });
});
