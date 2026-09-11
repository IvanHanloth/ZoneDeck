// 工作区（Deck）的纯逻辑：命名、规则取用、预览排布与结构修复；有状态的操作见 decks.svelte.js。

import {NO_TITLE} from "./grouping.js";

/** 旧配置迁移出的默认工作区 id，与后端 `DEFAULT_DECK_ID` 一致。 */
export const DEFAULT_DECK_ID = "default";

/** ZoneDeck 自己的映像名：一键收录时必须跳过，绑上核心等于自断热键。 */
const OWN_IMAGES = ["zonedeck.exe", "core.exe", "config.exe", "zonedeck-config.exe"];

/** 线框预览最多画几个窗口。 */
export const PREVIEW_MAX = 5;

/** 线框窗口占预览区的比例（%），与 .mini-win 的宽高一致。 */
const WIN_W = 46;
const WIN_H = 55;

/** 线框窗口标题栏的高度（px），与 .mw-bar 一致。 */
const BAR_H = 25;

/** 名称留空时的显示名：默认工作区有专名，其余为「工作区 {n}」，n 为序号，与核心一致。 */
export function fallbackName(deck, t) {
  if (deck?.id === DEFAULT_DECK_ID) return t("home.defaultDeck");
  return t("home.unnamed", { n: (deck?.order ?? 0) + 1 });
}

/** 工作区的显示名；`t` 为取文案的函数。 */
export function deckName(deck, t) {
  return deck?.name || fallbackName(deck, t);
}

/** 新建时名称留空写入的「工作区 {n}」：n 从现有数量加 1 起，与已有名称重复就继续递增。 */
export function nextDeckName(decks, t) {
  const taken = new Set(decks.map((d) => deckName(d, t)));
  for (let n = decks.length + 1; ; n++) {
    const name = t("home.unnamed", { n });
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

/** 新工作区的 id；`rand` 可注入以便测试。 */
export function newDeckId(rand = Math.random) {
  return `deck-${Date.now().toString(36)}${rand().toString(36).slice(2, 6)}`;
}

/** 用当前窗口替换绑定时将移除的窗口规则数与进程规则数。 */
export function replaceSummary(deck) {
  return {
    windows: deck?.window_rules?.length ?? 0,
    processes: deck?.process_rules?.length ?? 0,
  };
}

/**
 * 工作区级配置（DeckScope）的字段落在 config.hotkey 还是 config.setting。
 * 字段清单不在前端重复维护：后端归一后每个工作区的 scope 都是完整的，
 * 按键名去两个对象里认领即可。两边键名无重叠。
 */
export function scopeTargetOf(config, key) {
  if (config?.hotkey && key in config.hotkey) return config.hotkey;
  if (config?.setting && key in config.setting) return config.setting;
  return null;
}

/**
 * 一键收录的候选窗口：只留可见且有标题的，剔掉 ZoneDeck 自己与重复项。
 * 与后端 `capturable_windows` 同一套取舍；白名单过滤在后端做。
 */
export function capturable(windows) {
    const seen = new Set();
    return windows.filter((w) => {
        if (w.visible === false) return false;
        if (!w.title || w.title === NO_TITLE) return false;
        if (OWN_IMAGES.includes((w.process || "").toLowerCase())) return false;
        if (seen.has(w.hwnd)) return false;
        seen.add(w.hwnd);
        return true;
    });
}
