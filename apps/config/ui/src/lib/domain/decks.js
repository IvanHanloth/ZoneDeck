// 工作区（Deck）与窗口组的纯逻辑：命名、规则取用、预览排布与结构修复；有状态的操作见 decks.svelte.js。

import {windowsOutsideWhitelist} from "./bindings.js";
import {NO_TITLE} from "./grouping.js";

/** 旧配置迁移出的默认工作区 id，与后端 `DEFAULT_DECK_ID` 一致。 */
export const DEFAULT_DECK_ID = "default";

/** ZoneDeck 自己的映像名，收录与替换时跳过。 */
const OWN_IMAGES = ["zonedeck.exe", "core.exe", "config.exe", "zonedeck-config.exe"];

/** 线框预览最多画几个窗口。 */
export const PREVIEW_MAX = 5;

/** 线框窗口占预览区的比例（%），与 .mini-win 的宽高一致。 */
const WIN_W = 46;
const WIN_H = 55;

/** 线框窗口标题栏的高度（px），与 .mw-bar 一致。 */
const BAR_H = 25;

/** 两种组：工作区（同一时刻只有一个当前）与窗口组（各自显示或隐藏）。 */
export const WORKSPACE = "workspace";
export const SET = "set";

/** 名称留空时「{种类} {n}」用的文案键。 */
const UNNAMED_KEY = { [WORKSPACE]: "home.unnamed", [SET]: "sets.unnamed" };

/** 从 v3.2.0 迁移来的窗口组的 id，与核心 `LEGACY_SET_ID` 一致。 */
export const LEGACY_SET_ID = "set-legacy";

/**
 * 名称留空时的显示名：默认工作区有专名，其余为「工作区 {n}」或「窗口组 {n}」，
 * n 为序号，与核心一致。
 */
export function fallbackName(deck, t, kind = WORKSPACE) {
  if (kind === WORKSPACE && deck?.id === DEFAULT_DECK_ID) return t("home.defaultDeck");
  // 从 v3.2.0 迁移来的窗口组：用户的旧绑定都在这里，起个认得出的名字（与核心一致）
  if (kind === SET && deck?.id === LEGACY_SET_ID) return t("sets.legacyName");
  return t(UNNAMED_KEY[kind], { n: (deck?.order ?? 0) + 1 });
}

/** 工作区或窗口组的显示名；`t` 为取文案的函数。 */
export function deckName(deck, t, kind = WORKSPACE) {
  return deck?.name || fallbackName(deck, t, kind);
}

/** 名称留空时写入的「工作区 {n}」：n 从现有数量加 1 起，与已有名称重复就继续递增。 */
export function nextDeckName(decks, t, kind = WORKSPACE) {
  const taken = new Set(decks.map((d) => deckName(d, t, kind)));
  for (let n = decks.length + 1; ; n++) {
    const name = t(UNNAMED_KEY[kind], { n });
    if (!taken.has(name)) return name;
  }
}

/** 两类规则合并为预览条目；超出 `max` 的只记数量。 */
export function previewItems(rules, max = PREVIEW_MAX) {
  const items = [
    ...rules.windows.map((rule) => ({ kind: "window", rule })),
    ...rules.processes.map((rule) => ({ kind: "process", rule })),
  ];
  return { shown: items.slice(0, max), extra: Math.max(0, items.length - max) };
}

/** 预览条目的标题：正则规则显示模式串，精确规则显示标题或进程名。 */
export function itemLabel(item) {
  const r = item.rule;
  if (r.regex != null) return r.regex;
  if (item.kind === "window") return r.title || r.process || "";
  return r.process || r.path?.split(/[\\/]/).pop() || "";
}

/**
 * 级联摆位：沿对角线错落体现堆叠与相对位置，整块在预览区内居中。
 * `height` 为预览区高度（px）；矮的预览区加大纵向错位，尽量露出下层的整条标题栏。
 */
export function cascadeStyle(i, n, height = 0) {
  const minStepY = height > 0 ? (BAR_H / height) * 100 : 0;
  const stepX = n > 1 ? Math.min(12, (94 - WIN_W) / (n - 1)) : 0;
  const stepY = n > 1 ? Math.min(Math.max(10, minStepY), (92 - WIN_H) / (n - 1)) : 0;
  const left = (100 - (WIN_W + stepX * (n - 1))) / 2 + i * stepX;
  const top = (100 - (WIN_H + stepY * (n - 1))) / 2 + i * stepY;
  return `left: ${left}%; top: ${top}%; z-index: ${i + 1};`;
}

/** 新工作区的 id；窗口组换成 `set-` 前缀。`rand` 可注入以便测试。 */
export function newDeckId(rand = Math.random, prefix = "deck") {
  return `${prefix}-${Date.now().toString(36)}${rand().toString(36).slice(2, 6)}`;
}

/**
 * 删除启用中的工作区 `id` 后接着启用哪一个：从它后面一个起轮着找，跳过设了访问密码的，
 * 免得删除顺带要输另一组的密码。没有可用的返回 null。
 */
export function successorOf(decks, id) {
  const i = decks.findIndex((d) => d.id === id);
  return [...decks.slice(i + 1), ...decks.slice(0, Math.max(i, 0))].find((d) => !d.guard) ?? null;
}

/**
 * 隐藏热键是否注定藏不到窗口：当前工作区没有绑定、不捎带前台窗口，也没有跟随隐藏热键且
 * 绑了窗口的窗口组。口径同后端 `Config::main_hide_unbound`；`scope` 为当前工作区的生效配置。
 */
export function mainHideUnbound(active, scope, sets) {
  const bound = (g) => !!(g?.window_rules?.length || g?.process_rules?.length);
  if (!active || bound(active) || scope?.hide_current) return false;
  return !(sets ?? []).some((s) => s.follow_main_hide && bound(s));
}

/** 用当前窗口替换绑定时将移除的窗口规则数与进程规则数。 */
export function replaceSummary(deck) {
  return {
    windows: deck?.window_rules?.length ?? 0,
    processes: deck?.process_rules?.length ?? 0,
  };
}

/**
 * 改名落定后存进配置的名称：留空则写入「工作区 {n}」，默认工作区例外，它有专名。
 * 重名判定不算它自己，改回原名不会被挤到下一个序号。
 */
export function settleDeckName(deck, name, decks, t, kind = WORKSPACE) {
  const trimmed = (name ?? "").trim();
  if (trimmed || (kind === WORKSPACE && deck?.id === DEFAULT_DECK_ID)) return trimmed;
  return nextDeckName(decks.filter((d) => d !== deck), t, kind);
}

/**
 * 可收录的窗口：只留可见且有标题的，剔掉白名单里跳过隐藏的程序、ZoneDeck 自己与重复项。
 * 与后端 `capturable_windows` 同一套取舍，收录热键走的是那边。
 */
export function capturable(windows, whitelist = []) {
    const seen = new Set();
    const skipHide = whitelist.filter((rule) => rule.ignore_hide);
    return windowsOutsideWhitelist(skipHide, windows).filter((w) => {
        if (w.visible === false) return false;
        if (!w.title || w.title === NO_TITLE) return false;
        if (OWN_IMAGES.includes((w.process || "").toLowerCase())) return false;
        if (seen.has(w.hwnd)) return false;
        seen.add(w.hwnd);
        return true;
    });
}

/**
 * 规则的身份：用来判断两个组是不是绑着同一样东西。
 * 正则按模式串；窗口按「标题 + 进程名」；进程按名字（按名匹配时）或完整路径。
 * `kind` 为 "window" 或 "process"。
 */
export function ruleKey(kind, rule) {
  if (rule?.regex != null) return `${kind}:re:${rule.regex}`;
  if (kind === "window") {
    return `window:${rule?.title ?? ""}|${(rule?.process ?? "").toLowerCase()}`;
  }
  const id = rule?.by_name || !rule?.path ? rule?.process : rule.path;
  return `process:${(id ?? "").toLowerCase()}`;
}

/** 一个组绑着的全部规则身份。 */
function groupKeys(group) {
  return new Set([
    ...(group?.window_rules ?? []).map((r) => ruleKey("window", r)),
    ...(group?.process_rules ?? []).map((r) => ruleKey("process", r)),
  ]);
}

/**
 * 除 `selfId` 之外、也绑着这条规则的组。`groups` 为 `{group, kind}` 列表，
 * 返回其中命中的那些，次序不变。
 */
export function groupsSharing(kind, rule, groups, selfId) {
  const key = ruleKey(kind, rule);
  return groups.filter(
    ({group}) => group.id !== selfId && (groupKeys(group).has(key) || sharesProgram(kind, rule, group)),
  );
}

/** 精确规则的程序名（小写），正则规则为空串。 */
function programOf(rule) {
  return rule?.regex == null ? (rule?.process ?? "").toLowerCase() : "";
}

/**
 * 整个程序与它的单个窗口也算重叠：一边绑着微信整个程序，另一边绑着微信的某个窗口，
 * 那个窗口两边都管。
 */
function sharesProgram(kind, rule, group) {
  const name = programOf(rule);
  if (!name) return false;
  if (kind === "process") return (group.window_rules ?? []).some((r) => programOf(r) === name);
  return (group.process_rules ?? []).some((r) => programOf(r) === name);
}

/** `group` 的规则里，有几条也绑在 `others` 任一组上（含整个程序与其窗口的重叠）。 */
export function sharedRuleCount(group, others) {
  const wrapped = others.map((g) => ({group: g}));
  const hits = (kind, rule) => groupsSharing(kind, rule, wrapped, group.id).length > 0;
  return (
    (group.window_rules ?? []).filter((r) => hits("window", r)).length +
    (group.process_rules ?? []).filter((r) => hits("process", r)).length
  );
}
