import {describe, expect, it} from "vitest";
import {
    fillSetGestures,
    GESTURE_FIELDS,
    isGestureRow,
    mouseAllOff,
    normalizeGestures,
    setGestureDefaults,
} from "./gestures.js";

describe("setGestureDefaults", () => {
    it("窗口组的手势绑定全部显式写出、全关，空闲时长取全局", () => {
        const d = setGestureDefaults({auto_hide_time: 12});
        expect(Object.keys(d).sort()).toEqual([...GESTURE_FIELDS].sort());
        expect(d.mouse_enabled).toBe(false);
        expect(d.corners_enabled).toBe(false);
        expect(d.auto_hide_enabled).toBe(false);
        expect(d.auto_hide_time).toBe(12);
        expect(Object.values(d.mouse).every((b) => !b.enabled)).toBe(true);
        expect(d.top_left_hide || d.top_right_hide || d.bottom_left_hide || d.bottom_right_hide).toBe(false);
    });

    it("全局缺空闲时长时取默认值 5", () => {
        expect(setGestureDefaults(undefined).auto_hide_time).toBe(5);
    });
});

describe("fillSetGestures", () => {
    it("只补缺的，已有的绑定原样保留；null 视同缺", () => {
        const mouse = {...mouseAllOff(), side1: {enabled: true, clicks: 1, modifiers: ""}};
        const o = {mouse_enabled: true, mouse, auto_hide_enabled: null};
        expect(fillSetGestures(o, {auto_hide_time: 5})).toBe(true);
        expect(o.mouse_enabled).toBe(true);
        expect(o.mouse).toBe(mouse);
        expect(o.auto_hide_enabled).toBe(false);
        expect(o.corners_enabled).toBe(false);
        expect(fillSetGestures(o, {})).toBe(false);
    });

    it("keepNull：清空输入框得到的 null 不回填（编辑页 effect 用），缺的照补", () => {
        const o = {...setGestureDefaults({auto_hide_time: 5}), auto_hide_time: null};
        delete o.corners_enabled;
        expect(fillSetGestures(o, {auto_hide_time: 9}, {keepNull: true})).toBe(true);
        expect(o.auto_hide_time).toBeNull();
        expect(o.corners_enabled).toBe(false);
        expect(fillSetGestures(o, {auto_hide_time: 9}, {keepNull: true})).toBe(false);
        expect(o.auto_hide_time).toBeNull();
    });
});

describe("isGestureRow", () => {
    it("整行都是手势绑定才算", () => {
        expect(isGestureRow(["mouse_enabled", "mouse"])).toBe(true);
        expect(isGestureRow(["auto_hide_time"])).toBe(true);
        expect(isGestureRow(["mute_after_hide"])).toBe(false);
        expect(isGestureRow([])).toBe(false);
    });
});

describe("normalizeGestures", () => {
    const buttons = (middle) => ({
        left: {enabled: false, clicks: 1, modifiers: ""},
        middle,
        right: {enabled: false, clicks: 1, modifiers: ""},
        side1: {enabled: false, clicks: 1, modifiers: ""},
        side2: {enabled: false, clicks: 1, modifiers: ""},
    });

    it("旧形状：机制从 setting.mouse 提到顶层，全局配置补上按键与四角绑定", () => {
        const middle = {enabled: true, clicks: 2, modifiers: ""};
        const c = {
            setting: {
                mouse: {...buttons(middle), multi_click_ms: 420, allow_click_restore: false},
                top_left_hide: true,
                top_right_hide: false,
                bottom_left_hide: false,
                bottom_right_hide: false,
            },
            global_scope: {mouse_enabled: true, auto_hide_time: 5},
            sets: [{id: "s", overrides: {}}],
        };
        normalizeGestures(c);
        expect(c.setting.multi_click_ms).toBe(420);
        expect(c.setting.allow_click_restore).toBe(false);
        expect(c.global_scope.mouse).toEqual(buttons(middle));
        expect(c.global_scope.top_left_hide).toBe(true);
        expect(c.sets[0].overrides).toEqual(setGestureDefaults(c.global_scope));
    });

    it("新形状原样保留", () => {
        const c = {
            setting: {multi_click_ms: 300, allow_click_restore: true, mouse: buttons({enabled: true, clicks: 1, modifiers: ""})},
            global_scope: {mouse: buttons({enabled: false, clicks: 3, modifiers: ""}), top_left_hide: false},
            sets: [],
        };
        const before = structuredClone(c);
        normalizeGestures(c);
        expect(c).toEqual(before);
    });

    it("缺字段时不抛错", () => {
        expect(() => normalizeGestures(null)).not.toThrow();
        expect(() => normalizeGestures({})).not.toThrow();
        expect(() => normalizeGestures({sets: [{id: "x"}]})).not.toThrow();
    });
});
