// 新手引导「窗口组」一步的纯逻辑：迷你桌面的排布、已选窗口的小标签、改名落定。
// 迷你桌面只是示意，开关不动真实配置；新建窗口组时才改 app.config（见 steps/Sets.svelte）。

import {programKey} from "./bindings.js";
import {
  LEGACY_SET_ID,
  SET,
  WORKSPACE,
  deckName,
  itemLabel,
  nextDeckName,
  previewItems,
  settleDeckName,
} from "./decks.js";

/** 迷你桌面里每个工作区、窗口组最多画几扇窗口。 */
export const STAGE_WORKSPACE_MAX = 3;
export const STAGE_SET_MAX = 2;

/**
 * 迷你桌面里窗口的位置（占窗口区的百分比）：工作区的窗口摆在左边三分之二，
 * 窗口组的窗口靠右，两边互不遮挡，切换工作区时右边一动不动。
 */
const SLOTS = {
  workspace: [
    {x: 2, y: 8, w: 30, h: 80},
    {x: 24, y: 22, w: 24, h: 70},
    {x: 42, y: 6, w: 25, h: 82},
  ],
  set: [
    {x: 71, y: 8, w: 14, h: 84},
    {x: 84, y: 24, w: 13, h: 68},
  ],
};

/** 某一侧前 `n` 个窗口位；`kind` 为 "workspace" 或 "set"。 */
export function stageSlots(kind, n) {
  const slots = SLOTS[kind] ?? [];
  return slots.slice(0, Math.max(0, Math.min(n, slots.length)));
}

/**
 * 迷你桌面顶上的两个工作区页签：当前工作区在前，再取另一个；
 * 只有一个工作区时，第二个用「工作区 {n}」占位（`deck` 为 null，只作示意）。
 * 返回 `[{id, name, deck}]`，恒为两项。
 */
export function stageWorkspaces(decks, activeId, t) {
  const list = Array.isArray(decks) ? decks : [];
  const active = list.find((d) => d.id === activeId) ?? list[0] ?? null;
  const out = [];
  if (active) out.push({id: active.id, name: deckName(active, t, WORKSPACE), deck: active});
  const other = list.find((d) => d !== active);
  if (other) out.push({id: other.id, name: deckName(other, t, WORKSPACE), deck: other});
  // 占位名不能与现有的撞上
  const taken = [...list];
  while (out.length < 2) {
    const name = nextDeckName(taken, t, WORKSPACE);
    taken.push({name});
    out.push({id: `demo-${out.length}`, name, deck: null});
  }
  return out;
}

/** 一组规则里最多 `max` 个条目，画成迷你窗口：`[{title, path}]`。 */
export function stageItems(group, max) {
  if (!group) return [];
  const rules = {windows: group.window_rules ?? [], processes: group.process_rules ?? []};
  return previewItems(rules, max).shown.map((item) => ({
    title: itemLabel(item),
    path: item.rule.path ?? "",
  }));
}

/** 去掉映像名末尾的 .exe，标签上读着顺。 */
function programLabel(name) {
  return String(name ?? "").replace(/\.exe$/i, "");
}

/**
 * 已选内容的小标签：先整个勾上的程序，再单独勾的窗口（所属程序已整个勾上的略过）。
 * `programs` 为 programKey 列表，`windows` 为 hwnd 列表，`available` 为此刻的窗口。
 * 返回 `[{id, kind: "program"|"window", key, label, path}]`；窗口已关掉的不出现。
 */
export function pickChips(available, programs, windows) {
  const live = Array.isArray(available) ? available : [];
  const chips = [];
  for (const key of programs ?? []) {
    const w = live.find((x) => programKey(x) === key);
    if (!w) continue;
    chips.push({id: `p:${key}`, kind: "program", key, label: programLabel(w.process) || key, path: w.path ?? ""});
  }
  for (const hwnd of windows ?? []) {
    const w = live.find((x) => x.hwnd === hwnd);
    if (!w || (programs ?? []).includes(programKey(w))) continue;
    chips.push({
      id: `w:${hwnd}`,
      kind: "window",
      key: hwnd,
      label: w.title || programLabel(w.process),
      path: w.path ?? "",
    });
  }
  return chips;
}

/**
 * 已有窗口组改名落定后的名称。从 v3.2.0 迁移来的那个留空也行（显示「原隐藏列表」）；
 * 其余留空写入「窗口组 {n}」，与窗口组页一致。
 */
export function settleSetName(set, name, sets, t) {
  const trimmed = (name ?? "").trim();
  if (!trimmed && set?.id === LEGACY_SET_ID) return "";
  return settleDeckName(set, trimmed, sets ?? [], t, SET);
}
