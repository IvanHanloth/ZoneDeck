// 临时窗口与常驻窗口。
//
// 临时窗口只在核心内存里：工作区启用期间新打开、没被规则认领的窗口跟着这个工作区，
// 窗口关闭即解除，不进配置。界面在工作区列表与概览页可见时随状态轮询一起回读。
// 把临时窗口「绑定到此工作区」或「在所有工作区显示」才会写进配置，走自动保存。

import {invoke} from "../ipc/index.js";
import {addTemporaryRules, groupByDeck, removeAt, withoutSettled, withoutWindow} from "../domain/temporary.js";
import {app} from "./app.svelte.js";
import {t} from "./i18n.svelte.js";
import {toast} from "./toast.svelte.js";
import {loadIcons} from "./windows.svelte.js";

export const temporary = $state({
  /** 工作区 id → 临时窗口列表 [{hwnd, title, process, path, visible}]。 */
  byDeck: {},
});

/** 请求序号：慢应答不覆盖后发的结果。 */
let seq = 0;

/**
 * 刚绑定或设为常驻的窗口句柄 → 处理时刻。配置落盘、核心重载之前它仍会回报这些窗口，
 * 这段时间里不让它们回到列表；核心不再回报或超过时限即释放。
 */
const settled = new Map();
const SETTLE_MS = 15000;

/** 回读核心记着的临时窗口；核心离线时为空。 */
export async function refreshTemporary() {
  const mine = ++seq;
  let groups = [];
  try {
    groups = await invoke("temporary_windows");
  } catch {
    groups = [];
  }
  if (mine !== seq) return;
  temporary.byDeck = withoutSettled(groupByDeck(groups), settled, Date.now(), SETTLE_MS);
  loadIcons(Object.values(temporary.byDeck).flat()).catch(() => {});
}

/** 只在看得到临时窗口的页面上回读：工作区列表与工作区概览。 */
export function refreshTemporaryIfShown() {
  if (app.tab === "home" || app.tab === "deckHome") refreshTemporary();
}

export function temporaryOf(deckId) {
  return temporary.byDeck[deckId] ?? [];
}

/** 先从列表里拿掉；核心重载配置之前的回报里它还在，由 settled 挡住。 */
function dropRow(deckId, hwnd) {
  seq++;
  settled.set(hwnd, Date.now());
  temporary.byDeck = withoutWindow(temporary.byDeck, deckId, hwnd);
}

/** 把临时窗口写成这个工作区的窗口规则。 */
export function bindTemporary(deck, w) {
  if (!deck) return;
  deck.window_rules = addTemporaryRules(deck.window_rules, [w]);
  dropRow(deck.id, w.hwnd);
  toast(t("temporary.bound", {name: w.title || w.process}));
}

/** 把临时窗口记为常驻：在所有工作区都显示。 */
export function pinTemporary(deckId, w) {
  const cfg = app.config;
  if (!cfg) return;
  cfg.pinned_windows = addTemporaryRules(cfg.pinned_windows, [w]);
  dropRow(deckId, w.hwnd);
  toast(t("temporary.pinned", {name: w.title || w.process}));
}

export function pinnedWindows() {
  return app.config?.pinned_windows ?? [];
}

/** 按下标删掉若干条常驻窗口。 */
export function removePinned(indices) {
  const cfg = app.config;
  if (!cfg || indices.length === 0) return;
  cfg.pinned_windows = removeAt(cfg.pinned_windows, indices);
}
