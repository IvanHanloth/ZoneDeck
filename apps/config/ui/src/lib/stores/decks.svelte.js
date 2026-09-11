// 工作区（Deck）状态助手：读取与维护 config.decks。
//
// 两条约定，与后端 `Config::normalize` 一致：
//   规则   —— 各工作区存自己的一份；顶层 window_rules / process_rules 是
//              「当前启用工作区」那份的计算结果，核心只读顶层。
//   设置   —— 各工作区只存对全局配置的覆盖项，没覆盖的实时跟着全局走。
// 因此编辑任何一个工作区都不必先启用它：改的是它自己那份，与顶层无关。

import {app} from "./app.svelte.js";
import {scheduleSave} from "./save.svelte.js";
import {toast} from "./toast.svelte.js";
import { t } from "./i18n.svelte.js";
import * as pure from "../domain/decks.js";
import {mergeChanges, resolveScope} from "../domain/scope.js";
import {windowRuleFromWindow} from "../domain/grouping.js";

export function decks() {
  return app.config?.decks ?? [];
}

export function activeDeckId() {
  return app.config?.active_deck ?? "";
}

/** 按 id 取工作区；找不到时返回 null。 */
export function deckById(id) {
    return decks().find((d) => d.id === id) ?? null;
}

/** 显示名：名称留空时按当前语言回退。 */
export function deckName(deck) {
  return pure.deckName(deck, t);
}

/** 全局配置：所有工作区的基准。 */
export function globalScope() {
    return app.config?.global_scope ?? {};
}

/** 某个工作区实际生效的配置：全局叠上它自己的覆盖项。 */
export function effectiveScope(deck) {
    return resolveScope(deck?.overrides, globalScope());
}

/** 工作区自己的规则。启用与否都读它自己那份，顶层只是当前启用者的映像。 */
export function deckRules(deck) {
    return {
        windows: deck?.window_rules ?? [],
        processes: deck?.process_rules ?? [],
    };
}

/**
 * 把一套改动写回某个工作区的覆盖项。
 * `effective` 须是改动之前的生效配置，据此判断哪些项真的变了。
 */
export function applyScopeEdits(deck, scope, effective) {
    if (!deck) return false;
    deck.overrides ??= {};
    return mergeChanges(deck.overrides, scope, effective);
}

/** 兜底：预览 mock 或异常配置缺 decks 时就地播种。真实环境由后端归一。 */
export function ensureDecks() {
  const cfg = app.config;
  if (!cfg) return;
    cfg.global_scope ??= {};
  if (!Array.isArray(cfg.decks)) cfg.decks = [];
  if (cfg.decks.length === 0) {
    cfg.decks.push({
      id: pure.DEFAULT_DECK_ID,
      name: "",
      hotkey: "",
        order: 0,
      window_rules: structuredClone($state.snapshot(cfg.window_rules ?? [])),
      process_rules: structuredClone($state.snapshot(cfg.process_rules ?? [])),
        overrides: {},
    });
    cfg.active_deck = pure.DEFAULT_DECK_ID;
  }
    for (const [i, deck] of cfg.decks.entries()) {
        deck.overrides ??= {};
        if (typeof deck.order !== "number") deck.order = i;
    }
  if (!cfg.decks.some((d) => d.id === cfg.active_deck)) {
    cfg.active_deck = cfg.decks[0].id;
  }
}

/** 启用指定工作区：把它的规则与生效配置装载到顶层，核心据此换窗口。 */
export function switchDeck(id) {
  const cfg = app.config;
  if (!cfg || id === cfg.active_deck) return false;
  const target = cfg.decks?.find((d) => d.id === id);
  if (!target) return false;
  cfg.window_rules = structuredClone($state.snapshot(target.window_rules ?? []));
  cfg.process_rules = structuredClone($state.snapshot(target.process_rules ?? []));
    const scope = structuredClone($state.snapshot(effectiveScope(target)));
    for (const [key, value] of Object.entries(scope)) {
        const bucket = pure.scopeTargetOf(cfg, key);
        if (bucket) bucket[key] = value;
    }
  cfg.active_deck = id;
  // 立刻落盘：核心据此重载配置并真正交换窗口，等防抖就慢半拍了。
  scheduleSave(0);
  toast(t("home.switched", { name: deckName(target) }));
  return true;
}

/** 新建工作区，返回其 id。一项都不覆盖——新工作区一律从全局配置起步。 */
export function addDeck(name = "", hotkey = "") {
  const cfg = app.config;
  if (!cfg) return null;
  const id = pure.newDeckId();
    cfg.decks.push({
        id,
        name,
        hotkey,
        order: cfg.decks.length,
        window_rules: [],
        process_rules: [],
        overrides: {},
    });
    return id;
}

/** 把一组窗口写成某个工作区的窗口规则，覆盖它原有的绑定。 */
export function setDeckWindows(deck, windows) {
    if (!deck) return 0;
    deck.window_rules = windows.map(windowRuleFromWindow);
    deck.process_rules = [];
    return deck.window_rules.length;
}

/** 按一组窗口新建工作区，返回其 id。 */
export function addDeckFromWindows(windows, name = "") {
    const cfg = app.config;
    if (!cfg || windows.length === 0) return null;
    const id = addDeck(name);
    if (!id) return null;
    setDeckWindows(deckById(id), windows);
  return id;
}

/** 把某个工作区的所有配置改回跟随全局。返回它原本有没有覆盖项。 */
export function clearOverrides(deck) {
    if (!deck || !Object.keys(deck.overrides ?? {}).length) return false;
    deck.overrides = {};
    return true;
}

/** 删除工作区；最后一个不可删。删的是启用中的则先切到相邻一个。 */
export function removeDeck(id) {
  const cfg = app.config;
  if (!cfg || (cfg.decks?.length ?? 0) <= 1) return false;
  const index = cfg.decks.findIndex((d) => d.id === id);
  if (index < 0) return false;
  // 删的是启用中的那个，先把相邻工作区装载到顶层，顶层才不会悬空。
  if (id === cfg.active_deck) {
    switchDeck(cfg.decks[(index + 1) % cfg.decks.length].id);
  }
  cfg.decks.splice(index, 1);
    renumber();
  return true;
}

/** 把某个工作区挪到指定位置（0 起）；越界就不动。返回是否真的挪了。 */
export function moveDeckTo(id, to) {
    const list = app.config?.decks ?? [];
    const from = list.findIndex((d) => d.id === id);
    if (from < 0 || to < 0 || to >= list.length || to === from) return false;
    const [deck] = list.splice(from, 1);
    list.splice(to, 0, deck);
    renumber();
    return true;
}

/** order 重排成 0,1,2…，与后端归一的做法一致。 */
function renumber() {
    for (const [i, deck] of (app.config?.decks ?? []).entries()) {
        deck.order = i;
    }
}
