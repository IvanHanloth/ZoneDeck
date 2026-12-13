// 工作区与窗口组的访问密码：有哪些验证方式、按键序列怎么录。
//
// 哈希与校验都在后端；这里只认得「方式」，以及把键盘快照攒成一串按键。
// 新增方式：在 GUARD_METHODS 里加一项，再给设置与验证对话框各补一块输入区。

import IconKeyRound from "~icons/lucide/key-round";
import IconKeyboard from "~icons/lucide/keyboard";
import {findDuplicate, joinCombo, sidedModifier} from "./hotkey.js";

/** 弹窗输入密码。 */
export const GUARD_TEXT = "text";
/** 不弹窗，依次按对一串按键。 */
export const GUARD_KEYS = "keys";

/** 按键序列的长度，与后端 `GUARD_MIN_KEYS` / `GUARD_MAX_KEYS` 一致。 */
export const MIN_KEYS = 3;
export const MAX_KEYS = 32;

/** 本版本支持的验证方式，次序即界面上的次序。 */
export const GUARD_METHODS = [
  { value: GUARD_TEXT, icon: IconKeyRound, labelKey: "guard.method.text", descKey: "guard.method.textDesc" },
  { value: GUARD_KEYS, icon: IconKeyboard, labelKey: "guard.method.keys", descKey: "guard.method.keysDesc" },
];

/** 动作指令的结果：核心在等用户输入密码，通过后自行执行。 */
export const AUTH_REQUIRED = "auth_required";
/** 后端拒绝保存：动了没输对密码的访问密码。 */
export const ERR_GUARD_LOCKED = "guard_locked";
/** 后端报告：用户没通过验证，核心没有退出。 */
export const ERR_AUTH_CANCELLED = "auth_cancelled";

/** 这份密码的验证方式；本版本不认得（更高版本写下的）时为 null。 */
export function methodOf(guard) {
  return GUARD_METHODS.find((m) => m.value === guard?.method) ?? null;
}

/** 按键序列的初始录制状态。 */
export function initSequence() {
  return {
    /** 已录下的按键名，按先后排列。 */
    keys: [],
    /** 此刻按住的主键，用来认出哪些是新按下的。 */
    held: [],
    /** 按了 Esc，录制到此为止。 */
    ended: false,
    /**
     * 刚按的键没被收下的原因，没有为 null：`{reason: "key"}` 键本身不能用，
     * `"combo"` 按着 Ctrl / Alt / Win，`"hotkey"` 已是名为 `name` 的热键。
     */
    refused: null,
  };
}

/** 按着的修饰键里有没有 Ctrl / Alt / Win；`modifiers` 形如 `LCtrl+Shift`。 */
function hasComboModifier(modifiers) {
  return (modifiers || "").split("+").some((m) => ["Ctrl", "Alt", "Win"].includes(sidedModifier(m)?.key ?? m));
}

/**
 * 录制新序列时的限制，交给 {@link stepSequence}。核心监听时会放行、不计入的键不能录进去：
 * NumLock，以及不带 Ctrl / Alt / Win 的热键。多个主键的热键不算，它们的单个键核心照常计入。
 * `hotkeys` 为全部热键，`sided` 为是否区分左右修饰键。
 */
export function recordingCheck(hotkeys, sided = false) {
  return (key, modifiers) => {
    if (key === "NumLock") return { reason: "key" };
    const used = findDuplicate(joinCombo(modifiers, key), hotkeys, null, sided);
    return used && { reason: "hotkey", name: used.name };
  };
}

/**
 * 吃进一条录制快照，返回新的状态。纯函数。
 *
 * 快照里的 `keys` 是此刻按住的主键：比上一条多出来的才是新按下的，长按的重复因此不算。
 * 修饰键不在 `keys` 里，自然忽略；但按着 Ctrl / Alt / Win 按下的主键核心会当成组合键放行，
 * 这里同样不计入。Esc 归核心用来取消，不能当作一步。
 * `check` 为 {@link recordingCheck} 给的限制，校验已有序列时不传：旧序列里可能就有这些键。
 */
export function stepSequence(state, snapshot, check = null) {
  if (state.ended) return state;
  const held = snapshot?.keys ?? [];
  const pressed = snapshot?.down ? held.filter((k) => !state.held.includes(k)) : [];
  const next = { ...state, held: [...held] };
  if (snapshot?.unsupported) return { ...next, refused: { reason: "key" } };
  if (pressed.length === 0) return next;
  if (hasComboModifier(snapshot.modifiers)) return { ...next, refused: { reason: "combo" } };
  const esc = pressed.indexOf("Esc");
  const fresh = esc < 0 ? pressed : pressed.slice(0, esc);
  const verdicts = fresh.map((k) => check?.(k, snapshot.modifiers) ?? null);
  return {
    ...next,
    keys: [...state.keys, ...fresh.filter((_, i) => !verdicts[i])].slice(0, MAX_KEYS),
    ended: esc >= 0,
    refused: verdicts.find(Boolean) ?? null,
  };
}

/** 序列里有没有随 Num Lock 状态变成别的键的小键盘按键。 */
export function dependsOnNumLock(keys) {
  return keys.some((k) => /^Numpad([0-9]|Decimal)$/.test(k));
}

/** 两串按键是否完全一样。 */
export function sameSequence(a, b) {
  return a.length === b.length && a.every((k, i) => k === b[i]);
}
