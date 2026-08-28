// 工作区配置一览：把一份 DeckScope 摊成分组的可读行，供「查看完整配置」列出。
//
// 每行记住自己由哪些字段拼成（`fields`），据此判断它走的是工作区级还是全局配置：
// 只要其中任一字段被覆盖，这一行就算工作区级。热键的组合、钩子、不传递三个字段
// 合成一行显示，与热键页上的一张卡片对应。
//
// 后端新增 DeckScope 字段而这里忘了登记时，会落进「其他」分组按原始键名显示，
// 宁可难看也不静默漏掉。

import {isOverridden} from "./scope.js";

/** 热键行：主组合 + 它的两个开关。 */
const HOTKEY_ROWS = [
    {field: "hide_hotkey", labelKey: "hotkeys.hideShow"},
    {field: "hide_only_hotkey", labelKey: "hotkeys.hideOnly"},
    {field: "show_only_hotkey", labelKey: "hotkeys.showOnly"},
    {field: "hide_foreground_hotkey", labelKey: "hotkeys.hideForeground"},
].map((r) => {
    const stem = r.field.replace(/_hotkey$/, "");
    return {...r, kind: "hotkey", fields: [r.field, `${stem}_hook`, `${stem}_intercept`]};
});

/** 开关与取值行，按界面上的分组排列。 */
const SETTING_GROUPS = [
    {
        titleKey: "hide.generalCard",
        rows: [
            {field: "mute_after_hide", labelKey: "hide.muteAfterHide"},
            {field: "send_before_hide", labelKey: "hide.sendPause"},
            {field: "resume_media_after_show", labelKey: "hide.resumeMedia"},
            {field: "minimize_before_hide", labelKey: "hide.minimizeBeforeHide"},
            {field: "hide_current", labelKey: "hide.hideCurrent"},
            {field: "hide_icon_after_hide", labelKey: "hide.hideIcon"},
            {field: "hide_config_after_hide", labelKey: "hide.hideConfig"},
        ],
    },
    {
        titleKey: "power.freezeCard",
        rows: [
            {field: "freeze_after_hide", labelKey: "power.freezeAfterHide"},
            {field: "enhanced_freeze", labelKey: "power.enhancedFreeze"},
            {field: "power_scope", labelKey: "power.scopeFreeze", kind: "scope"},
            {field: "trim_memory_after_freeze", labelKey: "power.trimMemory"},
        ],
    },
    {
        titleKey: "power.efficiencyCard",
        rows: [
            {field: "efficiency_after_hide", labelKey: "power.efficiencyAfterHide"},
            {field: "efficiency_scope", labelKey: "power.scopeEfficiency", kind: "scope"},
        ],
    },
    {
        titleKey: "hotkeys.mouseCard",
        rows: [{field: "mouse", labelKey: "hotkeys.mouseCard", kind: "mouse"}],
    },
    {
        titleKey: "hotkeys.cornerCard",
        rows: [
            {field: "top_left_hide", labelKey: "corner.topLeftHide"},
            {field: "top_right_hide", labelKey: "corner.topRightHide"},
            {field: "bottom_left_hide", labelKey: "corner.bottomLeftHide"},
            {field: "bottom_right_hide", labelKey: "corner.bottomRightHide"},
            {field: "corner_fast_only", labelKey: "hotkeys.fastOnly"},
            {field: "allow_move_restore", labelKey: "hotkeys.cornerRestore"},
        ],
    },
    {
        titleKey: "hotkeys.idleCard",
        rows: [
            {field: "auto_hide_enabled", labelKey: "hotkeys.autoHide"},
            {field: "auto_hide_time", labelKey: "hotkeys.idleTime", kind: "minutes"},
        ],
    },
];

/** 后端有、界面上还没放出来的字段，不列出。放出来时从这里删掉即可。 */
const NOT_EXPOSED = new Set(["show_float_window"]);

/** power_scope / efficiency_scope 的取值 → 文案键。 */
const SCOPE_LABELS = {
    self: "power.scopeSelf",
    tree: "power.scopeTree",
    image: "power.scopeImage",
};

const MOUSE_BUTTONS = ["left", "middle", "right", "side1", "side2"];
const CLICK_LABELS = ["mouse.singleClick", "mouse.doubleClick", "mouse.tripleClick"];

/** 已登记的字段，用来挑出漏网的。 */
function claimedFields() {
    const set = new Set(NOT_EXPOSED);
    for (const row of HOTKEY_ROWS) for (const f of row.fields) set.add(f);
    for (const g of SETTING_GROUPS) for (const r of g.rows) set.add(r.field);
    return set;
}

/** 一行的值文案；`t` 为取文案的函数。 */
function formatValue(row, scope, t) {
    const v = scope?.[row.field];
    switch (row.kind) {
        case "hotkey":
            return formatHotkey(row, scope, t);
        case "scope":
            return SCOPE_LABELS[v] ? t(SCOPE_LABELS[v]) : String(v ?? "");
        case "minutes":
            return `${v ?? 0} ${t("hotkeys.minutes")}`;
        case "mouse":
            return formatMouse(v, t);
        default:
            if (typeof v === "boolean") return t(v ? "common.on" : "common.off");
            return v == null || v === "" ? t("common.empty") : String(v);
    }
}

/** 热键：组合本身，后面缀上开着的那两个开关。 */
function formatHotkey(row, scope, t) {
    const [combo, hook, intercept] = row.fields;
    const raw = scope?.[combo];
    if (!raw) return t("recorder.disabled");
    const tags = [];
    if (scope?.[hook]) tags.push(t("hotkeys.hookShort"));
    if (scope?.[intercept]) tags.push(t("hotkeys.interceptShort"));
    return tags.length ? `${raw}（${tags.join("、")}）` : raw;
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

/** 一行的最终形态：文案、取值，以及它走的是不是工作区级配置。 */
function buildRow(row, scope, overrides, t) {
    const fields = row.fields ?? [row.field];
    return {
        field: row.field,
        fields,
        label: t(row.labelKey),
        value: formatValue(row, scope, t),
        overridden: fields.some((f) => isOverridden(overrides, f)),
    };
}

/**
 * 一个工作区的配置一览。
 * `scope` 为它实际生效的配置，`overrides` 为它自己那份覆盖项。
 * `onlyOverridden` 为真时只留工作区级的行，整组都没有的分组一并去掉。
 */
export function scopeSections(scope, overrides, t, onlyOverridden = false) {
    const sections = [
        {titleKey: "hotkeys.keyboardCard", rows: HOTKEY_ROWS},
        ...SETTING_GROUPS,
    ].map((g) => ({
        title: t(g.titleKey),
        rows: g.rows.map((r) => buildRow(r, scope, overrides, t)),
    }));

    // 登记表外的字段：后端加了新字段而这里没跟上时，至少让它露个面。
    const claimed = claimedFields();
    const extra = Object.keys(scope ?? {})
        .filter((f) => !claimed.has(f))
        .map((f) => buildRow({field: f, labelKey: f}, scope, overrides, (k) => k));
    if (extra.length) sections.push({title: t("home.otherFields"), rows: extra});

    if (!onlyOverridden) return sections;
    return sections
        .map((s) => ({...s, rows: s.rows.filter((r) => r.overridden)}))
        .filter((s) => s.rows.length > 0);
}

/** 走工作区级配置的行数，用于告诉用户「只看特有的」会剩下多少。 */
export function overriddenCount(scope, overrides, t) {
    return scopeSections(scope, overrides, t, true).reduce((n, s) => n + s.rows.length, 0);
}
