// 工作区（Deck）状态助手：读取与维护 config.decks，切换时同步顶层规则。
//
// 约定（与后端 Config::normalize 一致）：顶层 window_rules / process_rules 是
// 「当前启用工作区」规则的权威副本，核心与既有编辑页继续读写顶层；
// 非启用工作区的规则存在各自条目里，切换时两边互换。

import { app, scheduleSave, toast } from "./state.svelte.js";
import { t } from "./i18n.svelte.js";
import * as pure from "./decks.js";

export function decks() {
  return app.config?.decks ?? [];
}

export function activeDeckId() {
  return app.config?.active_deck ?? "";
}

/** 显示名：名称留空时按当前语言回退。 */
export function deckName(deck) {
  return pure.deckName(deck, t);
}

/** 工作区的规则；启用中的以顶层为准。返回 { windows, processes }。 */
export function deckRules(deck) {
  return pure.rulesOf(app.config, deck);
}

/** 工作区级配置（隐藏行为、能效、热键鼠标）；启用中的以顶层为准。 */
export function deckScope(deck) {
  return pure.scopeOf(app.config, deck);
}

/** 把一份工作区级配置装载到顶层，通用设置原样不动。 */
function applyScope(cfg, scope) {
  for (const [key, value] of Object.entries(scope ?? {})) {
    const target = pure.scopeTargetOf(cfg, key);
    if (target) target[key] = structuredClone($state.snapshot(value));
  }
}

/** 兜底：预览 mock 或异常配置缺 decks 时就地播种默认工作区。真实环境由后端归一。 */
export function ensureDecks() {
  const cfg = app.config;
  if (!cfg) return;
  if (!Array.isArray(cfg.decks)) cfg.decks = [];
  if (cfg.decks.length === 0) {
    cfg.decks.push({
      id: pure.DEFAULT_DECK_ID,
      name: "",
      hotkey: "",
      window_rules: structuredClone($state.snapshot(cfg.window_rules ?? [])),
      process_rules: structuredClone($state.snapshot(cfg.process_rules ?? [])),
      scope: {},
    });
    cfg.active_deck = pure.DEFAULT_DECK_ID;
  }
  if (!cfg.decks.some((d) => d.id === cfg.active_deck)) {
    cfg.active_deck = cfg.decks[0].id;
  }
}

/** 顶层规则回灌当前工作区条目；已一致时不动，避免触发无谓的自动保存。 */
function syncActiveDeck() {
  const cfg = app.config;
  const active = cfg?.decks?.find((d) => d.id === cfg.active_deck);
  if (!active) return;
  const windows = $state.snapshot(cfg.window_rules ?? []);
  const processes = $state.snapshot(cfg.process_rules ?? []);
  if (JSON.stringify($state.snapshot(active.window_rules)) !== JSON.stringify(windows)) {
    active.window_rules = windows;
  }
  if (JSON.stringify($state.snapshot(active.process_rules)) !== JSON.stringify(processes)) {
    active.process_rules = processes;
  }
  const scope = pure.captureScope(cfg, active.scope);
  if (JSON.stringify($state.snapshot(active.scope)) !== JSON.stringify(scope)) {
    active.scope = scope;
  }
}

/** 启用指定工作区：现状先存回原工作区，再把目标规则装载到顶层。 */
export function switchDeck(id) {
  const cfg = app.config;
  if (!cfg || id === cfg.active_deck) return false;
  const target = cfg.decks?.find((d) => d.id === id);
  if (!target) return false;
  syncActiveDeck();
  cfg.window_rules = structuredClone($state.snapshot(target.window_rules ?? []));
  cfg.process_rules = structuredClone($state.snapshot(target.process_rules ?? []));
  applyScope(cfg, target.scope);
  cfg.active_deck = id;
  // 立刻落盘：核心据此重载配置并真正交换窗口，等防抖就慢半拍了。
  scheduleSave(0);
  toast(t("home.switched", { name: deckName(target) }));
  return true;
}

/** 新建空工作区，返回其 id。 */
export function addDeck(name = "") {
  const cfg = app.config;
  if (!cfg) return null;
  const id = pure.newDeckId();
  // 新工作区从当前生效的设置起步，比一上来就是出厂默认值更符合预期。
  const active = cfg.decks?.find((d) => d.id === cfg.active_deck);
  const scope = structuredClone($state.snapshot(pure.captureScope(cfg, active?.scope ?? {})));
  cfg.decks.push({ id, name, hotkey: "", window_rules: [], process_rules: [], scope });
  return id;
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
  return true;
}
