// 新手引导「全局配置与单独设置」一步的纯逻辑：选哪几个工作区做列、点一格开关怎么写覆盖项。
// 语义与 scope.js 一致：覆盖项里没有的字段跟随全局。

import {isOverridden, resolveScope} from "./scope.js";

/** 表里演示的三行，都是工作区可单独设置的开关项。 */
export const SCOPE_FIELDS = ["mute_after_hide", "send_before_hide", "auto_hide_enabled"];

/** 表里的工作区列：当前工作区在前，其余按 order，最多 `max` 个。 */
export function scopeColumns(decks, activeId, max = 2) {
  const list = [...(decks ?? [])].sort((a, b) => (a.order ?? 0) - (b.order ?? 0));
  const active = list.find((d) => d.id === activeId);
  const rest = list.filter((d) => d !== active);
  return (active ? [active, ...rest] : rest).slice(0, Math.max(0, max));
}

/** 一格的显示状态：生效值与是否单独设置。 */
export function cellState(overrides, global, field) {
  return {
    on: Boolean(resolveScope(overrides, global)[field]),
    own: isOverridden(overrides, field),
  };
}

/**
 * 翻转工作区一格：取生效值的反面，与全局相同就删掉覆盖（回到跟随全局），否则记为单独设置。
 * 就地改 `overrides`，返回新的生效值。
 */
export function toggleCell(overrides, global, field) {
  const value = !resolveScope(overrides, global)[field];
  if (value === Boolean(global?.[field])) delete overrides[field];
  else overrides[field] = value;
  return value;
}
