// 工作区（Deck）的纯逻辑：命名回退、规则取用、预览排布与结构修复。
// 与 Svelte 状态无关的部分都放这里，便于单测；有状态的操作见 decks.svelte.js。

/** 旧配置迁移出的默认工作区 id，与后端 `DEFAULT_DECK_ID` 一致。 */
export const DEFAULT_DECK_ID = "default";

/** 线框预览最多画几个窗口。 */
export const PREVIEW_MAX = 5;

/** 线框窗口占预览区的比例（%），与 .mini-win 的宽高一致。 */
const WIN_W = 46;
const WIN_H = 55;

/** 名称留空时的回退文案键：迁移出的默认工作区与新建工作区各有一个。 */
export function deckNameKey(deck) {
  return deck?.id === DEFAULT_DECK_ID ? "home.defaultDeck" : "home.unnamed";
}

/** 工作区的显示名；`t` 为取文案的函数。 */
export function deckName(deck, t) {
  return deck?.name || t(deckNameKey(deck));
}

/**
 * 工作区的规则。启用中的以顶层为准——顶层是它的权威副本，
 * 核心与既有编辑页读写的都是顶层。
 */
export function rulesOf(config, deck) {
  if (deck && config && deck.id === config.active_deck) {
    return {
      windows: config.window_rules ?? [],
      processes: config.process_rules ?? [],
    };
  }
  return {
    windows: deck?.window_rules ?? [],
    processes: deck?.process_rules ?? [],
  };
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

/** 级联摆位：沿对角线错落体现堆叠与相对位置，整块在预览区内居中。 */
export function cascadeStyle(i, n) {
  const stepX = n > 1 ? Math.min(12, (94 - WIN_W) / (n - 1)) : 0;
  const stepY = n > 1 ? Math.min(10, (92 - WIN_H) / (n - 1)) : 0;
  const left = (100 - (WIN_W + stepX * (n - 1))) / 2 + i * stepX;
  const top = (100 - (WIN_H + stepY * (n - 1))) / 2 + i * stepY;
  return `left: ${left}%; top: ${top}%; z-index: ${i + 1};`;
}

/** 新工作区的 id；`rand` 可注入以便测试。 */
export function newDeckId(rand = Math.random) {
  return `deck-${Date.now().toString(36)}${rand().toString(36).slice(2, 6)}`;
}

/** 任一鼠标键触发是否启用。 */
export function mouseEnabled(setting) {
  const m = setting?.mouse;
  return ["left", "middle", "right", "side1", "side2"].some((k) => m?.[k]?.enabled);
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
 * 工作区当前生效的配置。启用中的以顶层为准（顶层是它的权威副本），
 * 其余读各自存下的 scope。
 */
export function scopeOf(config, deck) {
  if (deck && config && deck.id === config.active_deck) {
    return captureScope(config, deck.scope);
  }
  return deck?.scope ?? {};
}

/** 按 `shape` 的键从生效配置里取一份工作区级配置快照。 */
export function captureScope(config, shape) {
  const out = {};
  for (const key of Object.keys(shape ?? {})) {
    const target = scopeTargetOf(config, key);
    if (target) out[key] = target[key];
  }
  return out;
}
