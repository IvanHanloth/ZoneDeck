// 工作区级配置一览：把一份生效配置摊成按页面分组的可读行。
//
// 一行对应页面上的一个「单独设置」标记：任一字段被覆盖即算单独设置，改回时整行一起改回。
// 后端新增字段而这里没登记时，落进「其他」分组按原始键名显示。

import {deckName} from "./decks.js";
import {isRowOverridden, resolveScope} from "./scope.js";

/** 屏幕四角：页面上是一个选择器，合为一行。 */
export const CORNER_FIELDS = ["top_left_hide", "top_right_hide", "bottom_left_hide", "bottom_right_hide"];

/** 各页的行，顺序与页面一致；`tab` 为页面 id。 */
const PAGES = [
    {
        tab: "hotkeys",
        titleKey: "tab.hotkeys",
        rows: [
            {fields: ["mouse"], labelKey: "hotkeys.mouseCard", kind: "mouse"},
            {fields: CORNER_FIELDS, labelKey: "hotkeys.cornerCard", kind: "corners"},
            {fields: ["corner_fast_only"], labelKey: "hotkeys.fastOnly"},
            {fields: ["allow_move_restore"], labelKey: "hotkeys.cornerRestore"},
            {fields: ["auto_hide_enabled"], labelKey: "hotkeys.autoHide"},
            {fields: ["auto_hide_time"], labelKey: "hotkeys.idleTime", kind: "minutes"},
        ],
    },
    {
        tab: "hide",
        titleKey: "tab.hide",
        rows: [
            {fields: ["mute_after_hide"], labelKey: "hide.muteAfterHide"},
            {fields: ["hide_current"], labelKey: "hide.hideCurrent"},
            {fields: ["send_before_hide"], labelKey: "hide.sendPause"},
            {fields: ["resume_media_after_show"], labelKey: "hide.resumeMedia"},
            {fields: ["minimize_before_hide"], labelKey: "hide.minimizeBeforeHide"},
        ],
    },
    {
        tab: "power",
        titleKey: "tab.power",
        rows: [
            {fields: ["efficiency_after_hide"], labelKey: "power.efficiencyAfterHide"},
            {fields: ["power_scope"], labelKey: "power.scopeFreeze", kind: "scope"},
            {fields: ["efficiency_scope"], labelKey: "power.scopeEfficiency", kind: "scope"},
            {fields: ["freeze_after_hide"], labelKey: "power.freezeAfterHide"},
            {fields: ["enhanced_freeze"], labelKey: "power.enhancedFreeze"},
            {fields: ["trim_memory_after_freeze"], labelKey: "power.trimMemory"},
        ],
    },
];

const ROWS = PAGES.flatMap((p) => p.rows);

/** 每一行由哪些字段组成；合起来即全部工作区级字段。 */
export const rowFields = ROWS.map((r) => r.fields);

/** power_scope / efficiency_scope 的取值 → 文案键。 */
const SCOPE_LABELS = {
    self: "power.scopeSelf",
    tree: "power.scopeTree",
    image: "power.scopeImage",
};

const MOUSE_BUTTONS = ["left", "middle", "right", "side1", "side2"];
const CLICK_LABELS = ["mouse.singleClick", "mouse.doubleClick", "mouse.tripleClick"];

const CORNER_LABELS = {
    top_left_hide: "corner.topLeft",
    top_right_hide: "corner.topRight",
    bottom_left_hide: "corner.bottomLeft",
    bottom_right_hide: "corner.bottomRight",
};

/** 一行的值文案；`t` 为取文案的函数。 */
function formatValue(row, scope, t) {
    const v = scope?.[row.fields[0]];
    switch (row.kind) {
        case "scope":
            return SCOPE_LABELS[v] ? t(SCOPE_LABELS[v]) : String(v ?? "");
        case "minutes":
            return `${v ?? 0} ${t("hotkeys.minutes")}`;
        case "mouse":
            return formatMouse(v, t);
        case "corners":
            return formatCorners(scope, t);
        default:
            if (typeof v === "boolean") return t(v ? "common.on" : "common.off");
            return v == null || v === "" ? t("common.empty") : String(v);
    }
}

/** 鼠标：逐个列出启用了的按键与它的连击次数，都没启用就是「未启用」。 */
function formatMouse(mouse, t) {
    const on = MOUSE_BUTTONS.filter((k) => mouse?.[k]?.enabled).map((k) => {
        const btn = mouse[k];
        const clicks = t(CLICK_LABELS[Math.min(btn.clicks ?? 1, CLICK_LABELS.length) - 1]);
        const mods = btn.modifiers ? `${btn.modifiers}+` : "";
        return `${mods}${t(`mouse.${k}`)} ${clicks}`;
    });
    return on.length ? on.join("、") : t("mouse.notEnabled");
}

/** 四角：列出已启用的角，都没启用就是「未启用」。 */
function formatCorners(scope, t) {
    const on = CORNER_FIELDS.filter((f) => scope?.[f]).map((f) => t(CORNER_LABELS[f]));
    return on.length ? on.join("、") : t("mouse.notEnabled");
}

/** `field` 所在那一行的值文案；`field` 可以是行内任一字段，没登记的字段按原始值显示。 */
export function formatField(field, scope, t) {
    const row = ROWS.find((r) => r.fields.includes(field)) ?? {fields: [field]};
    return formatValue(row, scope, t);
}

/** 单独设置了这一行的工作区，以及它们各自的值。 */
export function overriddenBy(decks, global, fields, t) {
    return decks
        .filter((deck) => isRowOverridden(deck.overrides, fields))
        .map((deck) => ({
            deck,
            name: deckName(deck, t),
            value: formatField(fields[0], resolveScope(deck.overrides, global), t),
        }));
}

/** 一行的最终形态：文案、取值，以及它是不是单独设置。`field` 为行内首个字段，兼作行 id。 */
function buildRow(row, scope, overrides, t) {
    return {
        field: row.fields[0],
        fields: row.fields,
        label: row.label ?? t(row.labelKey),
        value: formatValue(row, scope, t),
        overridden: isRowOverridden(overrides, row.fields),
    };
}

/**
 * 一个工作区的配置一览，按页面分组。
 * `scope` 为它实际生效的配置，`overrides` 为它自己那份覆盖项。
 * `onlyOverridden` 为真时只留单独设置的行，整组都没有的分组一并去掉。
 */
export function scopeSections(scope, overrides, t, onlyOverridden = false) {
    const sections = PAGES.map((p) => ({
        tab: p.tab,
        title: t(p.titleKey),
        rows: p.rows.map((r) => buildRow(r, scope, overrides, t)),
    }));

    const claimed = new Set(rowFields.flat());
    const extra = Object.keys(scope ?? {})
        .filter((f) => !claimed.has(f))
        .map((f) => buildRow({fields: [f], label: f}, scope, overrides, t));
    if (extra.length) sections.push({title: t("home.otherFields"), rows: extra});

    if (!onlyOverridden) return sections;
    return sections
        .map((s) => ({...s, rows: s.rows.filter((r) => r.overridden)}))
        .filter((s) => s.rows.length > 0);
}

/** 单独设置的行数。 */
export function overriddenCount(scope, overrides, t) {
    return scopeSections(scope, overrides, t, true).reduce((n, s) => n + s.rows.length, 0);
}
