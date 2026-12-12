// 热键：把键盘事件转换为核心可解析的热键字符串，以及应用内查重。

import IconRepeat from "~icons/lucide/repeat";
import IconEyeOff from "~icons/lucide/eye-off";
import IconEye from "~icons/lucide/eye";
import IconAppWindow from "~icons/lucide/app-window";
import IconArrowLeftRight from "~icons/lucide/arrow-left-right";
import IconLayersPlus from "~icons/lucide/layers-plus";
import IconCrosshair from "~icons/lucide/crosshair";
import IconPower from "~icons/lucide/power";
import {SET, deckName} from "./decks.js";

const MODIFIER_KEYS = new Set(["Control", "Alt", "Shift", "Meta"]);

const MODIFIER_KINDS = ["Ctrl", "Alt", "Shift", "Win"];

/** 热键字符串里的修饰键片段；`LCtrl` / `RCtrl` 之类指明左右，只在「区分左右修饰键」开着时起作用。 */
export const MODIFIER_NAMES = new Set(MODIFIER_KINDS.flatMap((k) => [k, `L${k}`, `R${k}`]));

const SIDED = /^([LR])(Ctrl|Alt|Shift|Win)$/;

/** 指明左右的修饰键拆成 `{side: "L"|"R", key}`；不是则为 null。 */
export function sidedModifier(name) {
  const m = SIDED.exec(name);
  return m ? { side: m[1], key: m[2] } : null;
}

/** 组合实际起作用的各段：没开「区分左右修饰键」时左右归一，重复的只留一个。 */
export function comboParts(combo, sided = false) {
  const parts = (combo || "")
    .split("+")
    .map((p) => p.trim())
    .filter(Boolean);
  return sided ? parts : [...new Set(parts.map((p) => sidedModifier(p)?.key ?? p))];
}

/** 一条热键最多带几个主键；与核心的 hotkey::MAX_KEYS 对齐。 */
export const MAX_KEYS = 4;

/**
 * 「热键」页的 8 条热键：配置字段前缀、标题与说明的文案键、所属分组与图标，顺序同页面。
 * 页面按它渲染，查重也按它收集，新增热键只改这一处。
 */
export const GLOBAL_HOTKEYS = [
  { field: "hide", labelKey: "hotkeys.hideShow", groupKey: "globalHotkeys.hideCard", icon: IconRepeat },
  { field: "hide_only", labelKey: "hotkeys.hideOnly", groupKey: "globalHotkeys.hideCard", icon: IconEyeOff },
  { field: "show_only", labelKey: "hotkeys.showOnly", groupKey: "globalHotkeys.hideCard", icon: IconEye },
  {
    field: "hide_foreground",
    labelKey: "hotkeys.hideForeground",
    descKey: "hotkeys.hideForegroundDesc",
    groupKey: "globalHotkeys.hideCard",
    icon: IconAppWindow,
  },
  {
    field: "deck_cycle",
    labelKey: "hotkeys.deckCycle",
    groupKey: "globalHotkeys.deckCard",
    icon: IconArrowLeftRight,
  },
  {
    field: "capture_windows",
    labelKey: "hotkeys.captureWindows",
    descKey: "hotkeys.captureWindowsDesc",
    groupKey: "globalHotkeys.deckCard",
    icon: IconCrosshair,
  },
  {
    field: "capture_deck",
    labelKey: "hotkeys.captureDeck",
    groupKey: "globalHotkeys.deckCard",
    icon: IconLayersPlus,
  },
  { field: "close", labelKey: "hotkeys.closeApp", groupKey: "globalHotkeys.appCard", icon: IconPower },
];

const KEY_MAP = {
  Escape: "Esc",
  " ": "Space",
  Enter: "Enter",
  Tab: "Tab",
  Backspace: "Backspace",
  Delete: "Delete",
  Insert: "Insert",
  Home: "Home",
  End: "End",
  PageUp: "PageUp",
  PageDown: "PageDown",
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
};

// event.code 与键盘布局无关，恰好和 OEM 虚拟键码的位置命名对得上；
// 小键盘也只有 code 分得清（关掉 NumLock 时 key 会变成方向键）。
const CODE_MAP = {
  Semicolon: "OEM_1",
  Equal: "OEM_PLUS",
  Comma: "OEM_COMMA",
  Minus: "OEM_MINUS",
  Period: "OEM_PERIOD",
  Slash: "OEM_2",
  Backquote: "OEM_3",
  BracketLeft: "OEM_4",
  Backslash: "OEM_5",
  BracketRight: "OEM_6",
  Quote: "OEM_7",
  IntlBackslash: "OEM_102",
  ContextMenu: "Apps",
  NumpadMultiply: "NumpadMultiply",
  NumpadAdd: "NumpadAdd",
  NumpadSubtract: "NumpadSubtract",
  NumpadDecimal: "NumpadDecimal",
  NumpadDivide: "NumpadDivide",
};

/** 事件主键名；不支持的键返回 null。 */
export function keyName(event) {
  const code = event.code;
  if (typeof code === "string") {
    if (CODE_MAP[code]) return CODE_MAP[code];
    if (/^Numpad[0-9]$/.test(code)) return code;
  }
  const k = event.key;
  if (typeof k !== "string") return null;
  if (k.length === 1) {
    const up = k.toUpperCase();
    if (/[A-Z0-9]/.test(up)) return up;
  }
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(k)) return k;
  return KEY_MAP[k] || null;
}

/** 该键盘事件按的是不是修饰键本身。 */
export function isModifierKey(event) {
  return MODIFIER_KEYS.has(event.key);
}

/** 拆开热键字符串；两段都可为空。 */
export function splitCombo(combo) {
  const parts = (combo || "")
    .split("+")
    .map((p) => p.trim())
    .filter(Boolean);
  return {
    modifiers: parts.filter((p) => MODIFIER_NAMES.has(p)),
    keys: parts.filter((p) => !MODIFIER_NAMES.has(p)),
  };
}

/**
 * 该组合是否只有低级键盘钩子能承载。
 * RegisterHotKey 只收「修饰键 + 单个主键」且不分左右，纯修饰键、多主键与指明左右的都表达不了。
 */
export function requiresHook(combo, sided = false) {
  const { modifiers, keys } = splitCombo(combo);
  return keys.length !== 1 || (sided && modifiers.some((m) => sidedModifier(m)));
}

/** 该组合是不是不带主键的纯修饰键热键。 */
export function isModifierOnly(combo) {
  const { modifiers, keys } = splitCombo(combo);
  return keys.length === 0 && modifiers.length > 0;
}

/** 拼接修饰键与主键；`keys` 可为字符串、数组或空。 */
export function joinCombo(modifiers, keys) {
  const list = Array.isArray(keys) ? keys : [keys];
  return [modifiers, ...list].filter(Boolean).join("+");
}

const CODE_KIND = { Control: "Ctrl", Alt: "Alt", Shift: "Shift", Meta: "Win" };

/** 修饰键事件按的是哪一侧，如 `LCtrl`；不是修饰键或分不出左右时返回 null。 */
export function sidedNameFromEvent(event) {
  const m = /^(Control|Alt|Shift|Meta)(Left|Right)$/.exec(event.code ?? "");
  return m ? `${m[2][0]}${CODE_KIND[m[1]]}` : null;
}

/**
 * 事件当下按住的修饰键组合；无修饰键返回空串。
 * `sides` 为此刻按住的左右修饰键名（事件本身只说种类），传了就按它写明左右。
 */
export function modifiersFromEvent(event, sides = null) {
  const parts = [];
  for (const [on, kind] of [
    [event.ctrlKey, "Ctrl"],
    [event.altKey, "Alt"],
    [event.shiftKey, "Shift"],
    [event.metaKey, "Win"],
  ]) {
    if (!on) continue;
    const known = sides ? ["L", "R"].map((s) => s + kind).filter((n) => sides.has(n)) : [];
    parts.push(...(known.length ? known : [kind]));
  }
  return parts.join("+");
}

/** 「热键」页录制器的 `owner`；工作区直达热键的写作 `deck:<工作区 id>`。 */
export function hotkeyOwner(field) {
  return `hotkey:${field}`;
}

/**
 * 同时生效的全部热键：「热键」页 8 条、各工作区的直达热键与各窗口组的切换键，未设置的也在内。
 * 每条为 `{owner, combo, name}`，`owner` 的写法见 {@link hotkeyOwner}。
 */
export function collectHotkeys(config, t) {
  const hotkey = config?.hotkey ?? {};
  return [
    ...GLOBAL_HOTKEYS.map(({ field, labelKey }) => ({
      owner: hotkeyOwner(field),
      combo: hotkey[`${field}_hotkey`] ?? "",
      name: t(labelKey),
    })),
    ...(config?.decks ?? []).map((deck) => ({
      owner: `deck:${deck.id}`,
      combo: deck.hotkey ?? "",
      name: deckName(deck, t),
    })),
    // 窗口组的热键与工作区的同处一张表，录制时一起查冲突。
    ...(config?.sets ?? []).map((set) => ({
      owner: `deck:${set.id}`,
      combo: set.hotkey ?? "",
      name: deckName(set, t, SET),
    })),
  ];
}

/**
 * 「热键表」的行：所有已设置的热键与它们的功能，顺序同 {@link collectHotkeys}
 * （热键页 → 各工作区直达 → 各窗口组切换），未设置的不列。
 */
export function hotkeyTable(config, t) {
  const hotkey = config?.hotkey ?? {};
  const rows = [
    ...GLOBAL_HOTKEYS.map(({ field, labelKey }) => ({
      combo: hotkey[`${field}_hotkey`] ?? "",
      action: t(labelKey),
    })),
    ...(config?.decks ?? []).map((deck) => ({
      combo: deck.hotkey ?? "",
      action: t("globalHotkeys.tableDeck", { name: deckName(deck, t) }),
    })),
    ...(config?.sets ?? []).map((set) => ({
      combo: set.hotkey ?? "",
      action: t("globalHotkeys.tableSet", { name: deckName(set, t, SET) }),
    })),
  ];
  return rows.filter((row) => row.combo.trim() !== "");
}

/** 修饰键的别名，与核心 `modifier_bit` 认的一套一致。 */
const MODIFIER_ALIASES = {
  CTRL: "CTRL",
  CONTROL: "CTRL",
  ALT: "ALT",
  SHIFT: "SHIFT",
  WIN: "WIN",
  WINDOWS: "WIN",
  CMD: "WIN",
  SUPER: "WIN",
  META: "WIN",
};

/** 主键的别名，与核心 `key_to_vk` 认的一套一致。 */
const KEY_ALIASES = {
  ESCAPE: "ESC",
  RETURN: "ENTER",
  BACK: "BACKSPACE",
  DEL: "DELETE",
  INS: "INSERT",
  PRIOR: "PAGEUP",
  NEXT: "PAGEDOWN",
  PRTSC: "PRINTSCREEN",
  SNAPSHOT: "PRINTSCREEN",
};

/**
 * 拆成便于比较的形状：`modifiers` 为种类 → 左右（空串表示不分左右），`keys` 为归一后的主键。
 */
function comboShape(combo, sided) {
  const modifiers = new Map();
  const keys = new Set();
  for (const part of (combo || "").split("+")) {
    const token = part.trim().toUpperCase();
    if (!token) continue;
    const side = /^([LR])(CTRL|ALT|SHIFT|WIN)$/.exec(token);
    const modifier = side ? side[2] : MODIFIER_ALIASES[token];
    if (modifier) {
      const sides = modifiers.get(modifier) ?? "";
      modifiers.set(modifier, side && sided ? [...sides, side[1]].sort().join("") : sides);
      continue;
    }
    // 核心解析主键前会去掉空格与下划线，`OEM_1` 与 `Page Up` 因此同名。
    const key = token.replace(/[\s_]/g, "");
    keys.add(KEY_ALIASES[key] ?? key);
  }
  return { modifiers, keys: [...keys].sort().join("+") };
}

/** 同一次按键会不会同时命中两者；`Ctrl+Q` 与 `LCtrl+Q` 会，`LCtrl+Q` 与 `RCtrl+Q` 不会。 */
function overlaps(a, b) {
  if (a.keys !== b.keys || a.modifiers.size !== b.modifiers.size) return false;
  return [...a.modifiers].every(([kind, sides]) => {
    const other = b.modifiers.get(kind);
    return other !== undefined && (!sides || !other || sides === other);
  });
}

/**
 * 与 `combo` 冲突的那条热键，排除 `owner` 自身；比较时不计大小写与修饰键顺序。没有时返回 null。
 * `sided` 为「区分左右修饰键」是否开着。
 */
export function findDuplicate(combo, entries, owner, sided = false) {
  const shape = comboShape(combo, sided);
  if (!shape.keys && !shape.modifiers.size) return null;
  return entries.find((e) => e.owner !== owner && overlaps(comboShape(e.combo, sided), shape)) ?? null;
}
