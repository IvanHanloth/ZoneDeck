// 扩展主键（小键盘 / OEM 符号键）在当前键盘布局下的显示字符。
// 配置里存的一律是位置名（OEM_1、NumpadAdd…），只有界面显示走这张表。

import { invoke } from "../ipc/index.js";
import { comboParts as partsOf, sidedModifier } from "../domain/hotkey.js";
import { app } from "./app.svelte.js";
import { t } from "./i18n.svelte.js";

const labels = $state({ map: {} });

invoke("key_labels")
  .then((m) => {
    labels.map = m || {};
  })
  .catch(() => {});

/** 「区分左右修饰键」是否开着。 */
export function sidesOn() {
  return app.config?.setting?.distinguish_modifier_sides === true;
}

/** 键名 → 显示文字：扩展主键取当前布局下的字符，`LCtrl` 显示为「左 Ctrl」，其余原样返回。 */
export function keyLabel(name) {
  const sided = sidedModifier(name);
  if (sided) return t(sided.side === "L" ? "keys.left" : "keys.right", { key: sided.key });
  return labels.map[name] || name;
}

/** 组合拆成实际起作用的各键；没开「区分左右修饰键」时不分左右。 */
export function comboParts(combo) {
  return partsOf(combo, sidesOn());
}

/** 组合的显示文字，如「左 Ctrl+Q」。 */
export function comboText(combo) {
  return comboParts(combo).map(keyLabel).join("+");
}
