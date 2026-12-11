// 新手引导「工作区」一步的纯逻辑：迷你桌面里窗口的摆位，以及底栏里该说哪个工作区收起了。

/** 迷你桌面里每个工作区最多画几扇窗口。 */
export const STAGE_MAX = 3;

/**
 * 按窗口数给出摆位，单位都是迷你桌面可用区（底栏以上）的百分比：
 * `{x, y, w, h}`。错落摆开、互不遮住标题栏，与设计稿的疏密一致。
 */
const SLOTS = {
  1: [{x: 30, y: 12, w: 40, h: 76}],
  2: [
    {x: 8, y: 10, w: 42, h: 74},
    {x: 54, y: 22, w: 38, h: 64},
  ],
  3: [
    {x: 3, y: 10, w: 29, h: 70},
    {x: 35, y: 20, w: 26, h: 62},
    {x: 64, y: 6, w: 33, h: 78},
  ],
};

/** `n` 扇窗口的摆位；超过 STAGE_MAX 按 STAGE_MAX 摆，0 扇返回空表。 */
export function stageSlots(n) {
  const k = Math.min(Math.max(0, Math.floor(n) || 0), STAGE_MAX);
  return k === 0 ? [] : SLOTS[k];
}

/**
 * 底栏里说「已收起」的那个工作区：刚切走的那个优先，否则取第一个非当前的；
 * 只有一个工作区时返回 null。
 */
export function stashedDeck(decks, activeId, prevId = "") {
  const list = Array.isArray(decks) ? decks : [];
  if (prevId && prevId !== activeId) {
    const prev = list.find((d) => d.id === prevId);
    if (prev) return prev;
  }
  return list.find((d) => d.id !== activeId) ?? null;
}

/** 工作区绑了几样东西：窗口规则与进程规则合计。 */
export function boundCount(deck) {
  return (deck?.window_rules?.length ?? 0) + (deck?.process_rules?.length ?? 0);
}
