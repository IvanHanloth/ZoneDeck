// 保存前的配置数字字段修正：输入框被清空时 `bind:value` 会得到 `null`，
// 而后端字段为 u32，故写盘前统一回落默认值并钳制范围。

import { MAX_MULTI_CLICK_MS, MIN_MULTI_CLICK_MS } from "./pointer.js";
import { MAX_CLICKS, MOUSE_KEYS, normalizeGestures } from "../domain/gestures.js";

export const DEFAULT_MULTI_CLICK_MS = 350;
export const MIN_AUTO_HIDE_TIME = 1;
export const MAX_AUTO_HIDE_TIME = 120;
const DEFAULT_LOG_RETENTION_DAYS = 7;
const MAX_LOG_RETENTION_DAYS = 365;

export const DEFAULT_AUTO_HIDE_TIME = 5;

/** 取整并钳到 [min, max]；非有限数字回落 fallback。 */
export function clampInt(value, min, max, fallback) {
  const n =
    typeof value === "number" && Number.isFinite(value) ? Math.round(value) : fallback;
  return Math.min(max, Math.max(min, n));
}

function fixAutoHideTime(s) {
  s.auto_hide_time = clampInt(
    s.auto_hide_time,
    MIN_AUTO_HIDE_TIME,
    MAX_AUTO_HIDE_TIME,
    DEFAULT_AUTO_HIDE_TIME,
  );
}

/** 按键绑定：各键的连击次数钳到 1..3。 */
function fixMouse(m) {
  if (!m) return;
  for (const key of MOUSE_KEYS) {
    const b = m[key];
    if (b) b.clicks = clampInt(b.clicks, 1, MAX_CLICKS, 1);
  }
}

/** 覆盖项：null 即跟随全局，直接删掉；设了值的才修正。 */
function fixOverrides(o) {
  if (!o) return;
  for (const [key, value] of Object.entries(o)) {
    if (value === null) delete o[key];
  }
  if ("auto_hide_time" in o) fixAutoHideTime(o);
  fixMouse(o.mouse);
}

/**
 * 就地修正 config 中的数字字段（顶层设置、全局配置与各工作区、窗口组的覆盖项），
 * 并补齐手势字段的形状（见 normalizeGestures），返回同一对象。
 */
export function sanitizeConfig(config) {
  normalizeGestures(config);
  const s = config?.setting;
  if (s) {
    fixAutoHideTime(s);
    s.log_retention_days = clampInt(
      s.log_retention_days,
      0,
      MAX_LOG_RETENTION_DAYS,
      DEFAULT_LOG_RETENTION_DAYS,
    );
    s.multi_click_ms = clampInt(
      s.multi_click_ms,
      MIN_MULTI_CLICK_MS,
      MAX_MULTI_CLICK_MS,
      DEFAULT_MULTI_CLICK_MS,
    );
    fixMouse(s.mouse);
  }
  if (config?.global_scope) {
    fixAutoHideTime(config.global_scope);
    fixMouse(config.global_scope.mouse);
  }
  for (const deck of [...(config?.decks ?? []), ...(config?.sets ?? [])]) fixOverrides(deck?.overrides);
  return config;
}
