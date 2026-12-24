// 工作区（Deck）与窗口组状态助手：读取与维护 config.decks 与 config.sets。
//
// 两种组结构相同、id 共用一个命名空间：
//   工作区 —— 同一时刻只有一个当前工作区，切换时收起上一个的窗口。
//   窗口组 —— 各自显示或隐藏一组窗口，不随工作区切换，也没有「当前」。
//
// 两条约定，与后端 `Config::normalize` 一致：
//   规则   —— 各工作区存自己的一份；顶层 window_rules / process_rules 是
//              「当前启用工作区」那份的计算结果，核心只读顶层。
//   设置   —— 各工作区只存对全局配置的覆盖项，没覆盖的实时跟着全局走。
// 因此编辑任何一个工作区都不必先启用它：改的是它自己那份，与顶层无关。

import {tick} from "svelte";
import {app} from "./app.svelte.js";
import {flushSave, scheduleSave, switchHeld} from "./save.svelte.js";
import {awaitAuth, refreshStatus} from "./core.svelte.js";
import {toast} from "./toast.svelte.js";
import { t } from "./i18n.svelte.js";
import {invoke} from "../ipc/index.js";
import * as pure from "../domain/decks.js";
import {AUTH_REQUIRED} from "../domain/guard.js";
import {resolveScope} from "../domain/scope.js";
import {normalizeGestures, setGestureDefaults} from "../domain/gestures.js";
import {windowRuleFromWindow} from "../domain/grouping.js";
import {refreshTemporary} from "./temporary.svelte.js";

export function decks() {
  return app.config?.decks ?? [];
}

export function activeDeckId() {
  return app.config?.active_deck ?? "";
}

export function sets() {
  return app.config?.sets ?? [];
}

/** 某种组的列表。 */
export function groupsOf(kind) {
  return kind === pure.SET ? sets() : decks();
}

/** 按 id 取工作区或窗口组；找不到时返回 null。 */
export function deckById(id) {
  return decks().find((d) => d.id === id) ?? sets().find((d) => d.id === id) ?? null;
}

/** 这一组是工作区还是窗口组。 */
export function kindOf(group) {
  return group && sets().some((s) => s.id === group.id) ? pure.SET : pure.WORKSPACE;
}

/** 显示名：名称留空时按当前语言与种类回退。 */
export function deckName(deck) {
  return pure.deckName(deck, t, kindOf(deck));
}

/** 核心报告的、此刻处于隐藏状态的窗口组 id。 */
export function hiddenSets() {
  return app.status?.hidden_sets ?? [];
}

export function isSetHidden(id) {
  return hiddenSets().includes(id);
}

/**
 * 没切换成的说明。核心在运行却回绝了受保护的组（如不支持它的验证方式），
 * 原因由核心给出，已是当前语言；其余一律请用户确认后台服务在运行。
 */
function refusal(err, group) {
  if (group?.guard && app.status?.running) return String(err);
  return t("sets.toggleFailed", {name: deckName(group)});
}

/**
 * 显示或隐藏一个窗口组。这是运行时状态，不写进配置；
 * 先就地翻转让开关立即响应，核心回报后以它为准。显示设了访问密码的组要先过核心那一关，
 * 开关随即弹回，等核心回报再动。
 */
export async function toggleSet(id) {
  const was = isSetHidden(id);
  const set = deckById(id);
  const restore = () => {
    const others = hiddenSets().filter((x) => x !== id);
    app.status.hidden_sets = was ? [...others, id] : others;
  };
  app.status.hidden_sets = was ? hiddenSets().filter((x) => x !== id) : [...hiddenSets(), id];
  if (was && set?.guard) {
    // 开关自己已经拨过去了，要等它同步到翻转后的值，改回来才会跟着弹回。
    await tick();
    restore();
  }
  try {
    const result = await invoke("toggle_set", {id});
    if (result?.outcome === AUTH_REQUIRED) {
      restore();
      awaitAuth();
      return;
    }
    if (Array.isArray(result?.hidden_sets)) app.status.hidden_sets = result.hidden_sets;
    toast(t(was ? "sets.shown" : "sets.hid", {name: deckName(set)}));
  } catch (e) {
    restore();
    toast(refusal(e, set), true);
  }
}

/** 全局配置：所有工作区的基准。 */
export function globalScope() {
  return app.config?.global_scope ?? {};
}

/** 写一项全局配置；顶层 setting 是当前工作区生效配置的映像，后台服务只读它，一并对齐。 */
export function setGlobalField(field, value) {
  const cfg = app.config;
  if (!cfg) return;
  cfg.global_scope ??= {};
  cfg.global_scope[field] = value;
  const active = deckById(activeDeckId());
  if (cfg.setting && active) {
    Object.assign(cfg.setting, structuredClone($state.snapshot(effectiveScope(active))));
  }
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

/** 兜底：预览 mock 或异常配置缺 decks 时就地播种。真实环境由后端归一。 */
export function ensureDecks() {
  const cfg = app.config;
  if (!cfg) return;
  cfg.global_scope ??= {};
  if (!Array.isArray(cfg.decks)) cfg.decks = [];
  if (!Array.isArray(cfg.sets)) cfg.sets = [];
  if (cfg.decks.length === 0) {
    cfg.decks.push({
        id: pure.DEFAULT_DECK_ID,
        name: "",
        hotkey: "",
        order: 0,
        window_rules: structuredClone($state.snapshot(cfg.window_rules ?? [])),
        process_rules: structuredClone($state.snapshot(cfg.process_rules ?? [])),
        overrides: {},
        adopt_new_windows: true,
        follow_main_hide: false,
    });
    cfg.active_deck = pure.DEFAULT_DECK_ID;
  }
  for (const list of [cfg.decks, cfg.sets]) {
    for (const [i, deck] of list.entries()) {
      deck.overrides ??= {};
      if (typeof deck.order !== "number") deck.order = i;
    }
  }
  if (!cfg.decks.some((d) => d.id === cfg.active_deck)) {
    cfg.active_deck = cfg.decks[0].id;
  }
  normalizeGestures(cfg);
}

/**
 * 启用指定工作区：把它的规则与生效配置装载到顶层，核心据此换窗口。返回是否已切换。
 * 目标设了访问密码时不先改配置，改由核心验证并切换，此时返回 false。
 */
export function switchDeck(id) {
  const cfg = app.config;
  if (!cfg || id === cfg.active_deck) return false;
  const target = cfg.decks?.find((d) => d.id === id);
  if (!target) return false;
  if (target.guard && app.status?.running !== false) {
    switchThroughCore(target);
    return false;
  }
  cfg.window_rules = structuredClone($state.snapshot(target.window_rules ?? []));
  cfg.process_rules = structuredClone($state.snapshot(target.process_rules ?? []));
  // 工作区级字段都在 config.setting 下。
  Object.assign(cfg.setting, structuredClone($state.snapshot(effectiveScope(target))));
  cfg.active_deck = id;
  // 立即落盘，核心据此重载并交换窗口。
  scheduleSave(0);
  // 核心交换完窗口后，临时窗口的显示状态也跟着变了。
  setTimeout(refreshTemporary, 800);
  if (target.guard) announceGuardedSwitch(deckName(target));
  else toast(t("home.switched", { name: deckName(target) }));
  return true;
}

/**
 * 以为核心没在运行而直接改了配置，目标却设了访问密码：存好、确认核心没按住这次切换才说已切换。
 * 按住时原因已由保存那边提示，这里只让界面马上跟着核心改回去。
 */
async function announceGuardedSwitch(name) {
  if (!(await flushSave())) return;
  if (switchHeld()) await refreshStatus();
  else toast(t("home.switched", { name }));
}

/**
 * 让核心切到设了访问密码的工作区。通过验证后核心自己写回 active_deck，
 * 界面随状态轮询重读配置；没通过就什么都不变。
 */
async function switchThroughCore(target) {
  const {id} = target;
  const name = deckName(target);
  // 核心手里的配置要先与界面一致。
  if (!(await flushSave())) return;
  try {
    if ((await invoke("switch_deck", {id})) === AUTH_REQUIRED) return awaitAuth();
    await refreshStatus();
    if (activeDeckId() === id) toast(t("home.switched", {name}));
  } catch (e) {
    toast(refusal(e, target), true);
  }
}

/** 新建工作区，返回其 id；名称留空时写入「工作区 {n}」。新工作区不带覆盖项，从全局配置起步。 */
export function addDeck(name = "", hotkey = "") {
  return addGroup(pure.WORKSPACE, name, hotkey);
}

/** 新建窗口组，返回其 id；名称留空时写入「窗口组 {n}」。 */
export function addSet(name = "", hotkey = "") {
  return addGroup(pure.SET, name, hotkey);
}

function addGroup(kind, name, hotkey) {
  const cfg = app.config;
  if (!cfg) return null;
  ensureDecks();
  const list = kind === pure.SET ? cfg.sets : cfg.decks;
  const id = pure.newDeckId(Math.random, kind === pure.SET ? "set" : "deck");
  list.push({
      id,
      name: name || pure.nextDeckName(list, t, kind),
      hotkey,
      order: list.length,
      window_rules: [],
      process_rules: [],
      // 工作区从全局配置起步；窗口组的手势绑定是它自己的，一律显式写全、默认全关。
      overrides: kind === pure.SET ? setGestureDefaults(globalScope()) : {},
      // 新工作区默认收下启用期间新开的窗口；窗口组不参与工作区切换，不收。
      adopt_new_windows: kind !== pure.SET,
      follow_main_hide: false,
  });
  return id;
}

/** 用一组窗口替换某个工作区的全部绑定。 */
export function setDeckWindows(deck, windows) {
  if (!deck) return;
  deck.window_rules = windows.map(windowRuleFromWindow);
  deck.process_rules = [];
}

/** 按一组窗口新建工作区，返回其 id。 */
export function addDeckFromWindows(windows) {
  const cfg = app.config;
  if (!cfg || windows.length === 0) return null;
  const id = addDeck();
  if (!id) return null;
  setDeckWindows(deckById(id), windows);
  return id;
}

/** 改工作区自身的字段，如名称与直达热键。 */
export function updateDeck(deck, fields) {
  if (deck) Object.assign(deck, fields);
}

/**
 * 删除工作区或窗口组；工作区最后一个不可删，删的是启用中的则先切到相邻一个没设访问密码的，
 * 一个都没有就不删并提示。设了访问密码的组由调用方先行验证，否则后端会拒绝保存。
 */
export function removeDeck(id) {
  const cfg = app.config;
  if (!cfg) return false;
  const setIndex = cfg.sets?.findIndex((d) => d.id === id) ?? -1;
  if (setIndex >= 0) {
    cfg.sets.splice(setIndex, 1);
    renumber(cfg.sets);
    return true;
  }
  if ((cfg.decks?.length ?? 0) <= 1) return false;
  const index = cfg.decks.findIndex((d) => d.id === id);
  if (index < 0) return false;
  // 删的是启用中的那个，先把相邻工作区装载到顶层，顶层才不会悬空。
  if (id === cfg.active_deck) {
    const next = pure.successorOf(cfg.decks, id);
    if (!next) {
      toast(t("guard.deleteActive"), true);
      return false;
    }
    switchDeck(next.id);
  }
  cfg.decks.splice(index, 1);
  renumber(cfg.decks);
  return true;
}

/** 把某个工作区或窗口组挪到同类中的指定位置（0 起）；越界就不动。返回是否真的挪了。 */
export function moveDeckTo(id, to) {
  const list = groupsOf(kindOf(deckById(id)));
  const from = list.findIndex((d) => d.id === id);
  if (from < 0 || to < 0 || to >= list.length || to === from) return false;
  const [deck] = list.splice(from, 1);
  list.splice(to, 0, deck);
  renumber(list);
  return true;
}

/** order 重排成 0,1,2…，与后端归一的做法一致。两种组各排各的。 */
function renumber(list) {
  for (const [i, deck] of list.entries()) {
    deck.order = i;
  }
}

/** 两种组合在一起的清单，供「这条规则还在哪些组里」查询。 */
function allGroups() {
  return [
    ...decks().map((group) => ({group, kind: pure.WORKSPACE})),
    ...sets().map((group) => ({group, kind: pure.SET})),
  ];
}

/**
 * 除 `selfId` 之外也绑着这条规则的组：`[{id, name, kind, hidden}]`。
 * `ruleKind` 为 "window" 或 "process"。
 */
export function alsoBoundIn(ruleKind, rule, selfId) {
  return pure.groupsSharing(ruleKind, rule, allGroups(), selfId).map(({group, kind}) => ({
    id: group.id,
    name: deckName(group),
    kind,
    hidden: kind === pure.SET && isSetHidden(group.id),
  }));
}

/** 这个工作区有几条绑定也在隐藏着的窗口组里——那些窗口此刻不会出现。 */
export function rulesCoveredByHiddenSets(deck) {
  return pure.sharedRuleCount(deck, sets().filter((s) => isSetHidden(s.id)));
}

