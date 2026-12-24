// 对话框与弹出层的层栈，以及对话框的焦点工具。

import { createSubscriber } from "svelte/reactivity";

const FOCUSABLE = "a[href], button, input, select, textarea, summary, [tabindex]";

/** 已打开的层（对话框与弹出层），后打开的在末尾。 */
const layers = [];

/** 层栈有变化时通知读过 {@link anyLayerOpen} 的 effect；没人在读时是空操作。 */
let notify = () => {};
const subscribe = createSubscriber((update) => {
  notify = update;
  return () => (notify = () => {});
});

/** 有没有打开着的对话框或弹出层；在 effect 里读会随开合重新执行。 */
export function anyLayerOpen() {
  subscribe();
  return layers.length > 0;
}

/**
 * 登记一层：`top()` 判断它是否在最上层（Esc 只归最上层），`close()` 出栈（可重复调用）。
 * 弹出层（`popup`，如下拉）也入栈；`topModal()` 不计弹出层，供对话框判断焦点循环。
 */
export function openLayer({ popup = false } = {}) {
  const layer = { popup };
  layers.push(layer);
  notify();
  return {
    top: () => layers.at(-1) === layer,
    topModal: () => layers.findLast((l) => !l.popup) === layer,
    close() {
      const i = layers.indexOf(layer);
      if (i < 0) return;
      layers.splice(i, 1);
      notify();
    },
  };
}

/**
 * 焦点离开容器就收起：装在容器的 `onfocusout` 上，`close` 收起它自带的弹出层。
 * 焦点移到容器内（含层内）或移出窗口时不收。
 */
export function closeOnFocusOut(close) {
  return (e) => {
    if (e.relatedTarget && !e.currentTarget.contains(e.relatedTarget)) close();
  };
}

/** root 内可由 Tab 到达的元素，按文档顺序。 */
export function focusables(root) {
  return [...root.querySelectorAll(FOCUSABLE)].filter(
    (el) => el.tabIndex >= 0 && !el.matches(":disabled") && el.getClientRects().length > 0,
  );
}

/**
 * Tab 在 items 内首尾相接：返回要接管焦点的目标，落在中间时返回 null 交给浏览器。
 * 焦点不在 items 里（框外或容器本身）时，按方向落到首项或末项。
 */
export function tabTarget(items, active, backwards) {
  if (items.length === 0) return null;
  const i = items.indexOf(active);
  if (i === -1) return backwards ? items.at(-1) : items[0];
  if (backwards) return i === 0 ? items.at(-1) : null;
  return i === items.length - 1 ? items[0] : null;
}
