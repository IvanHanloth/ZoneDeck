// 手势（鼠标按键、屏幕四角、空闲自动隐藏）的绑定与机制，纯逻辑。
//
// 绑定是工作区级字段：工作区未单独设置时跟随全局配置；窗口组各存自己的一份，
// 一律写在覆盖项里，默认全关、从不跟随全局。
// 机制（连击判定窗口、按键恢复、仅快速移动触发、角落恢复）只在顶层 setting 里设置一次。

import {comboText} from "../stores/keylabels.svelte.js";

/** 五颗键，对应 mouse 的同名字段。 */
export const MOUSE_PARTS = [
    {key: "left", labelKey: "mouse.left"},
    {key: "middle", labelKey: "mouse.middle"},
    {key: "right", labelKey: "mouse.right"},
    {key: "side1", labelKey: "mouse.side1"},
    {key: "side2", labelKey: "mouse.side2"},
];

export const MOUSE_KEYS = MOUSE_PARTS.map((p) => p.key);

export const MAX_CLICKS = 3;

/** 四个角的字段与文案键，顺序同 CornerPicker。 */
export const CORNER_PARTS = [
    {key: "top_left_hide", labelKey: "corner.topLeft"},
    {key: "top_right_hide", labelKey: "corner.topRight"},
    {key: "bottom_left_hide", labelKey: "corner.bottomLeft"},
    {key: "bottom_right_hide", labelKey: "corner.bottomRight"},
];

export const CORNER_KEYS = CORNER_PARTS.map((c) => c.key);

/** 手势绑定的全部字段；窗口组把它们都显式写进覆盖项。 */
export const GESTURE_FIELDS = [
    "mouse_enabled",
    "mouse",
    "corners_enabled",
    ...CORNER_KEYS,
    "auto_hide_enabled",
    "auto_hide_time",
];

const GESTURE_SET = new Set(GESTURE_FIELDS);

/** 一行是否全由手势绑定字段组成；窗口组的这类行不显示「单独设置」。 */
export function isGestureRow(fields) {
    return fields.length > 0 && fields.every((f) => GESTURE_SET.has(f));
}

/** 只留按键绑定，去掉旧版混在 mouse 里的机制字段。 */
function buttonsOf(mouse) {
    const out = {};
    for (const key of MOUSE_KEYS) {
        const b = mouse?.[key];
        out[key] = {enabled: !!b?.enabled, clicks: b?.clicks ?? 1, modifiers: b?.modifiers ?? ""};
    }
    return out;
}

/** 五颗键全关。 */
export function mouseAllOff() {
    return buttonsOf(null);
}

/** 新窗口组的手势绑定：全关；空闲时长取全局的值，开启空闲隐藏时有个合理起点。 */
export function setGestureDefaults(global) {
    return {
        mouse_enabled: false,
        mouse: mouseAllOff(),
        corners_enabled: false,
        ...Object.fromEntries(CORNER_KEYS.map((k) => [k, false])),
        auto_hide_enabled: false,
        auto_hide_time: global?.auto_hide_time ?? 5,
    };
}

/**
 * 窗口组缺的手势绑定补成关；就地改 `overrides`，返回是否补过。
 * 默认 null 视同缺（读盘、保存前的修补）；`keepNull` 时只补 undefined，
 * 供编辑页的 effect 用：输入框清空时 `bind:value` 得到 null，此时回填会把值塞回正在输入的框，
 * null 留给失焦归位与保存前的 sanitize 处理。
 */
export function fillSetGestures(overrides, global, {keepNull = false} = {}) {
    let changed = false;
    for (const [key, value] of Object.entries(setGestureDefaults(global))) {
        const v = overrides[key];
        if (v !== undefined && (keepNull || v !== null)) continue;
        overrides[key] = value;
        changed = true;
    }
    return changed;
}

/**
 * 把配置补成当前的手势形状，与后端读盘时的修补一致；后端已写全时什么都不做。
 * - 连击判定窗口与按键恢复从 setting.mouse 提到 setting 顶层；
 * - 全局配置缺按键或四角绑定时取自顶层 setting；
 * - 各窗口组的手势绑定显式写全。
 * 就地修改并返回同一对象。
 */
export function normalizeGestures(config) {
    const s = config?.setting;
    // 只搬旧位置上确有的值，不凭空补默认值：缺了由后端按默认值读入。
    if (s?.mouse) {
        for (const key of ["multi_click_ms", "allow_click_restore"]) {
            if (s[key] === undefined && s.mouse[key] !== undefined) s[key] = s.mouse[key];
        }
    }
    const g = config?.global_scope;
    if (g && s) {
        if (!g.mouse && s.mouse) g.mouse = buttonsOf(s.mouse);
        for (const key of CORNER_KEYS) {
            if (g[key] === undefined && typeof s[key] === "boolean") g[key] = s[key];
        }
    }
    for (const set of config?.sets ?? []) {
        set.overrides ??= {};
        fillSetGestures(set.overrides, g);
    }
    return config;
}

/** 一颗键的触发条件，如「Ctrl + 三击」；`t` 为取文案的函数。 */
export function describeTrigger(button, t) {
    if (!button?.enabled) return t("mouse.notEnabled");
    const clicks = t(
        ["mouse.singleClick", "mouse.doubleClick", "mouse.tripleClick"][
            Math.min(Math.max(button.clicks ?? 1, 1), MAX_CLICKS) - 1
        ],
    );
    return button.modifiers ? `${comboText(button.modifiers)} + ${clicks}` : clicks;
}

/** 鼠标那一行的值：总开关关着为「关」，否则列出绑定了的键，一颗都没有为「未启用」。 */
export function describeMouse(enabled, mouse, t) {
    if (!enabled) return t("common.off");
    const parts = MOUSE_PARTS.filter((p) => mouse?.[p.key]?.enabled).map(
        (p) => `${t(p.labelKey)} ${describeTrigger(mouse[p.key], t)}`,
    );
    return parts.length ? parts.join(t("common.listSep")) : t("mouse.notEnabled");
}

/** 四角那一行的值：总开关关着为「关」，否则列出选中的角，一个都没有为「未启用」。 */
export function describeCorners(enabled, scope, t) {
    if (!enabled) return t("common.off");
    const parts = CORNER_PARTS.filter((c) => scope?.[c.key]).map((c) => t(c.labelKey));
    return parts.length ? parts.join(t("common.listSep")) : t("mouse.notEnabled");
}
