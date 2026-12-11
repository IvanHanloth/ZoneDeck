// 临时窗口与常驻窗口的纯逻辑。
//
// 临时窗口：工作区启用期间新打开、没被任何规则认领的窗口，由核心记在内存里，
// 随工作区切换收起与恢复，窗口关闭即解除。界面只读它、把它转成规则。
// 常驻窗口：config.pinned_windows，在所有工作区都显示，不被工作区切换收起。

import {addWindowRules} from "./grouping.js";

/** 核心回报的分组 → { deck_id: [窗口] }；没有窗口的组与缺 id 的组略去。 */
export function groupByDeck(groups) {
  const map = {};
  for (const g of Array.isArray(groups) ? groups : []) {
    if (!g?.deck_id || !Array.isArray(g.windows) || g.windows.length === 0) continue;
    (map[g.deck_id] ??= []).push(...g.windows);
  }
  return map;
}

/** 从分组里拿掉某个工作区的某个窗口，返回新的分组；那组空了就整组去掉。 */
export function withoutWindow(map, deckId, hwnd) {
  const rest = (map?.[deckId] ?? []).filter((w) => w.hwnd !== hwnd);
  const next = {...map};
  if (rest.length) next[deckId] = rest;
  else delete next[deckId];
  return next;
}

/**
 * 挡掉刚处理过的窗口：`settled` 为 句柄 → 处理时刻，配置落盘、核心重载之前核心仍会回报它们。
 * 核心已不再回报或已超过 `ttl` 毫秒的记录就地释放。返回新的分组。
 */
export function withoutSettled(map, settled, now, ttl) {
  const reported = new Set(Object.values(map).flat().map((w) => w.hwnd));
  for (const [hwnd, at] of settled) {
    if (!reported.has(hwnd) || now - at > ttl) settled.delete(hwnd);
  }
  let next = map;
  for (const [deckId, list] of Object.entries(map)) {
    for (const w of list) {
      if (settled.has(w.hwnd)) next = withoutWindow(next, deckId, w.hwnd);
    }
  }
  return next;
}

/**
 * 临时窗口补成规则需要的窗口形状：核心不回报 PID，规则里记 0；
 * 精确规则按句柄、路径与标题认窗口，PID 只是辅助。
 */
function asWindow(w) {
  return {title: w.title, hwnd: w.hwnd, process: w.process, PID: 0, path: w.path ?? ""};
}

/** 把临时窗口追加为精确窗口规则，跳过已覆盖的同一窗口，返回新数组。 */
export function addTemporaryRules(existing, windows) {
  return addWindowRules(existing ?? [], windows.map(asWindow));
}

/** 按下标删掉若干条常驻窗口，返回新数组。 */
export function removeAt(list, indices) {
  const drop = new Set(indices);
  return (list ?? []).filter((_, i) => !drop.has(i));
}
