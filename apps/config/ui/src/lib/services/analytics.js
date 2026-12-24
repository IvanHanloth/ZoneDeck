// 匿名使用统计：记录哪些功能真被用到，用来判断该往哪里投入。
//
// 事件名须在 Rust 侧 analytics::EVENTS 登记，未登记的后端直接丢弃；属性只放开关、
// 计数、固定枚举与热键组合，窗口标题、进程名、文件路径、正则式与反馈正文一概不报。

import { invoke } from "../ipc/index.js";
import { resolveScope } from "../domain/scope.js";
import { mainHideUnbound } from "../domain/decks.js";
import DECK_SCOPE_FIELDS from "../domain/deckScopeFields.json";

/**
 * 记一次事件。未获授权时后端会丢弃，调用方无需自己判断。
 * 不 await：埋点不该拖慢交互，失败也不该冒泡成界面错误。
 */
export function track(event, props) {
  invoke("analytics_track", { event, props: props ?? null }).catch(() => {});
}

/** 应用授权状态：同意或撤回，由首次征询弹窗与设置页开关调用。 */
export function setConsent(granted) {
  return invoke("analytics_set_consent", { granted });
}

/**
 * 把攒着的事件发出去；关窗前调一次，否则最后一批要等下次启动补发。
 * 网络慢时不拖着窗口不放——队列是落盘的，没发完的下次启动会补上。
 */
export function flush(timeoutMs = 800) {
  return Promise.race([
    invoke("analytics_flush").catch(() => {}),
    new Promise((resolve) => setTimeout(resolve, timeoutMs)),
  ]);
}

/** 五个热键动作，各有「组合键 / 走钩子 / 拦截」三项设置。 */
const HOTKEY_ACTIONS = ["hide", "close", "hide_only", "show_only", "hide_foreground"];
/** 工作区相关的三个全局热键，同样各有三项设置。 */
const DECK_HOTKEY_ACTIONS = ["deck_cycle", "capture_windows", "capture_deck"];
const MOUSE_BUTTONS = ["left", "middle", "right"];
const CORNERS = ["top_left", "top_right", "bottom_left", "bottom_right"];

const HOTKEY_WATCHED = [...HOTKEY_ACTIONS, ...DECK_HOTKEY_ACTIONS].flatMap((a) => [
  [`hotkey.${a}_hotkey`, "hotkey", a],
  [`hotkey.${a}_hook`, "hotkey", `${a}_hook`],
  [`hotkey.${a}_intercept`, "hotkey", `${a}_intercept`],
]);

const MOUSE_WATCHED = MOUSE_BUTTONS.flatMap((b) => [
  [`setting.mouse.${b}.enabled`, "mouse", b],
  [`setting.mouse.${b}.clicks`, "mouse", `${b}_clicks`],
  [`setting.mouse.${b}.modifiers`, "mouse", `${b}_modifiers`],
]);

/**
 * 关心的配置项：[路径, 分组, item 标识]。改动时报一条 `setting_changed`。
 * 值原样上报，因此表里只放开关、计数、固定枚举与热键组合——窗口规则、进程规则
 * 与白名单的内容不在表内，它们只在快照里报条数。
 */
export const WATCHED = [
  ["setting.hide_current", "hide", "hide_current"],
  ["setting.minimize_before_hide", "hide", "minimize_before"],
  ["setting.send_before_hide", "hide", "send_before"],
  ["setting.resume_media_after_show", "hide", "resume_media"],
  ["setting.mute_after_hide", "hide", "mute"],
  ["setting.hide_icon_after_hide", "hide", "hide_tray_icon"],
  ["setting.hide_config_after_hide", "hide", "hide_config_window"],
  ["setting.hide_app_tray_icons", "hide", "hide_app_icons"],
  ["setting.auto_hide_enabled", "hide", "auto_hide"],
  ["setting.auto_hide_time", "hide", "auto_hide_time"],
  ["setting.show_float_window", "hide", "float_window"],

  ...HOTKEY_WATCHED,
  ...MOUSE_WATCHED,
  ["setting.middle_button_hide", "mouse", "middle_shortcut"],
  ["setting.allow_click_restore", "mouse", "click_restore"],
  ["setting.mouse_enabled", "mouse", "enabled"],

  ...CORNERS.map((c) => [`setting.${c}_hide`, "corner", c]),
  ["setting.corners_enabled", "corner", "enabled"],
  ["setting.corner_fast_only", "corner", "fast_only"],
  ["setting.allow_move_restore", "corner", "move_restore"],

  ["setting.freeze_after_hide", "power", "freeze"],
  ["setting.enhanced_freeze", "power", "enhanced_freeze"],
  ["setting.freeze_whole_tree", "power", "whole_tree"],
  ["setting.trim_memory_after_freeze", "power", "trim_memory"],
  ["setting.power_scope", "power", "freeze_scope"],
  ["setting.efficiency_after_hide", "power", "efficiency"],
  ["setting.efficiency_scope", "power", "efficiency_scope"],

  ["setting.tray_enabled", "tray", "enabled"],
  ["setting.tray_show_tooltip", "tray", "tooltip"],
  ["setting.tray_clicks.left", "tray", "click_left"],
  ["setting.tray_clicks.double", "tray", "click_double"],
  ["setting.tray_clicks.right", "tray", "click_right"],

  ["setting.distinguish_modifier_sides", "hotkey", "sided_modifiers"],

  ["notifications.on_hide", "notify", "on_hide"],
  ["notifications.on_show", "notify", "on_show"],
  ["notifications.on_deck_switch", "notify", "on_deck_switch"],
  ["notifications.deck_switch_osd", "notify", "deck_switch_osd"],
];

/** 本模块会用到的事件名，供跨语言一致性测试比对。 */
export const CONFIG_EVENTS = ["features", "setting_changed", "list_changed"];

function at(config, path) {
  return path.split(".").reduce((node, key) => (node == null ? undefined : node[key]), config);
}

/** 取配置项的值；工作区级字段取 `deckId` 那个工作区的生效值（全局配置叠上它的覆盖项）。 */
function read(config, path, deckId) {
  const [bucket, field] = path.split(".", 2);
  if (bucket !== "setting" || !config.global_scope || !DECK_SCOPE_FIELDS.includes(field)) {
    return at(config, path);
  }
  const deck = config.decks?.find((d) => d.id === deckId);
  return at({ setting: resolveScope(deck?.overrides, config.global_scope) }, path);
}

/** 组合键留空即未设；报 "none" 比报空串好统计。 */
function combo(value) {
  const text = String(value ?? "").trim();
  return text || "none";
}

function count(list, predicate) {
  return Array.isArray(list) ? list.filter(predicate ?? (() => true)).length : 0;
}

const isRegex = (rule) => !!rule?.regex;

/** 工作区与窗口组合在一起；两者结构相同。 */
function groups(config) {
  return [...(config.decks ?? []), ...(config.sets ?? [])];
}

/** 用了某种验证方式的访问密码有几份。 */
function guards(config, method) {
  return count(groups(config), (g) => g?.guard && (!method || g.guard.method === method));
}

/** 单独设置过至少一项的工作区或窗口组；未设置的项是 null 或干脆不在。 */
const hasOverrides = (group) => Object.values(group?.overrides ?? {}).some((v) => v != null);

/**
 * 各张清单的长短：工作区、窗口组、绑定、白名单、常驻窗口、访问密码。
 * 绑定按所有工作区与窗口组合计，这样切换工作区不会被当成增删；
 * 还没有工作区的旧配置只有顶层那一份。
 */
export function listSizes(config) {
  const all = groups(config);
  const rules = (key) =>
    all.length ? all.reduce((n, g) => n + count(g?.[key]), 0) : count(config[key]);
  return {
    decks: count(config.decks),
    sets: count(config.sets),
    window_rules: rules("window_rules"),
    process_rules: rules("process_rules"),
    whitelist: count(config.whitelist),
    pinned: count(config.pinned_windows),
    guards: guards(config),
  };
}

/** 当前工作区的隐藏热键是否藏不到任何窗口，口径同首页的提醒。 */
function hideUnbound(config) {
  const active = config.decks?.find((d) => d.id === config.active_deck);
  const scope = config.global_scope
    ? resolveScope(active?.overrides, config.global_scope)
    : config.setting;
  return mainHideUnbound(active, scope, config.sets);
}

/** 启动时的功能采用快照：哪些功能开着、规则与白名单各有几条、热键设成了什么。 */
export function trackFeatures(config, env = {}) {
  if (!config) return;
  track("features", featureProps(config, env));
}

/** 快照具体带哪些字段；单独抽出来，便于审阅与测试。 */
export function featureProps(config, env = {}) {
  const s = config.setting ?? {};
  const h = config.hotkey ?? {};
  const mouse = s.mouse ?? {};
  const clicks = s.tray_clicks ?? {};

  return {
    locale: env.locale ?? "unknown",
    install: env.install ?? "unknown",
    elevated: !!env.elevated,
    autostart: !!env.autostart,

    // 隐藏行为：只有开关本身，不含隐藏了什么
    hide_current: !!s.hide_current,
    minimize_before: !!s.minimize_before_hide,
    send_before: !!s.send_before_hide,
    resume_media: !!s.resume_media_after_show,
    mute: !!s.mute_after_hide,
    hide_tray_icon: !!s.hide_icon_after_hide,
    hide_config_window: !!s.hide_config_after_hide,
    hide_app_icons: !!s.hide_app_tray_icons,
    auto_hide: !!s.auto_hide_enabled,
    float_window: !!s.show_float_window,

    // 触发方式的规模
    corners: CORNERS.filter((c) => s[`${c}_hide`]).length,
    mouse_triggers: MOUSE_BUTTONS.filter((b) => mouse[b]?.enabled).length,
    hooks: HOTKEY_ACTIONS.filter((a) => h[`${a}_hook`]).length,
    intercepts: HOTKEY_ACTIONS.filter((a) => h[`${a}_intercept`]).length,

    // 各动作实际设成了什么组合键
    combo_hide: combo(h.hide_hotkey),
    combo_close: combo(h.close_hotkey),
    combo_hide_only: combo(h.hide_only_hotkey),
    combo_show_only: combo(h.show_only_hotkey),
    combo_hide_foreground: combo(h.hide_foreground_hotkey),
    combo_deck_cycle: combo(h.deck_cycle_hotkey),
    combo_capture_windows: combo(h.capture_windows_hotkey),
    combo_capture_deck: combo(h.capture_deck_hotkey),
    sided_modifiers: !!s.distinguish_modifier_sides,

    // 工作区与窗口组：只有个数，没有名称
    decks: count(config.decks),
    sets: count(config.sets),
    deck_hotkeys: count(config.decks, (d) => !!d?.hotkey),
    set_hotkeys: count(config.sets, (d) => !!d?.hotkey),
    decks_customized: count(config.decks, hasOverrides),
    decks_adopting: count(config.decks, (d) => !!d?.adopt_new_windows),
    sets_follow_main: count(config.sets, (d) => !!d?.follow_main_hide),
    hide_unbound: hideUnbound(config),
    pinned: count(config.pinned_windows),
    guards_text: guards(config, "text"),
    guards_keys: guards(config, "keys"),
    deck_osd: !!config.notifications?.deck_switch_osd,
    onboarding: config.onboarding?.pending || "done",

    // 规则与白名单：只有条数，没有标题、进程名与正则式
    window_rules: count(config.window_rules),
    window_regex: count(config.window_rules, isRegex),
    process_rules: count(config.process_rules),
    process_regex: count(config.process_rules, isRegex),
    whitelist: count(config.whitelist),
    whitelist_regex: count(config.whitelist, isRegex),

    freeze: !!s.freeze_after_hide,
    enhanced_freeze: !!s.enhanced_freeze,
    whole_tree: !!s.freeze_whole_tree,
    trim_memory: !!s.trim_memory_after_freeze,
    freeze_scope: s.power_scope ?? "self",
    efficiency: !!s.efficiency_after_hide,
    efficiency_scope: s.efficiency_scope ?? "self",

    tray: !!s.tray_enabled,
    click_left: clicks.left ?? "",
    click_double: clicks.double ?? "",
    click_right: clicks.right ?? "",
  };
}

/**
 * 比较前后两份配置，把关心的改动记成事件：设置项报 `setting_changed`，
 * 清单的增删（新建工作区、加绑定、设访问密码……）报 `list_changed`，只带前后条数。首次调用（`before` 为空）只登记基线，不上报。
 * 工作区级项前后都按 `after` 里启用的那个工作区取值，切换工作区本身不算改动。
 * 返回本次的快照，供下次调用传回。
 */
export function trackConfigChanges(before, after) {
  if (!after) return before;
  if (!before) return after;
  const deckId = after.active_deck;
  for (const [path, group, item] of WATCHED) {
    const now = read(after, path, deckId);
    if (now === read(before, path, deckId)) continue;
    track("setting_changed", { group, item, value: now });
  }
  const sizes = listSizes(after);
  for (const [list, from] of Object.entries(listSizes(before))) {
    if (sizes[list] !== from) track("list_changed", { list, from, to: sizes[list] });
  }
  return after;
}
