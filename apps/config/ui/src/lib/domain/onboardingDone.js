// 新手引导「完成」页：按配置里的实际值汇总热键、鼠标触发与托盘菜单示意，
// 没设置的不列出。纯函数，文案与显示名由组件负责。

/** 鼠标按键字段，顺序同 setting.mouse 与 MousePicker。 */
const MOUSE_KEYS = ["left", "middle", "right", "side1", "side2"];

/** 托盘示意里最多列几个工作区 / 程序集，再多就省略，免得示意图比卡片还高。 */
export const TRAY_MAX_DECKS = 4;
export const TRAY_MAX_SETS = 2;

const byOrder = (list) =>
  [...(list ?? [])]
    .map((g, i) => ({g, i}))
    .sort((a, b) => (a.g?.order ?? a.i) - (b.g?.order ?? b.i) || a.i - b.i)
    .map((x) => x.g);

/** 热键字符串拆成键帽；空串为空数组。 */
export function hotkeyKeys(hotkey) {
  return String(hotkey ?? "")
    .split("+")
    .map((k) => k.trim())
    .filter(Boolean);
}

/**
 * 「热键列表」的行：隐藏 / 显示、各工作区直达、各程序集开关、退出后台服务，
 * 只收已设置的。每行 `{kind, hotkey, group?}`，kind 为 hide | deck | set | close。
 */
export function doneHotkeys(config) {
  const rows = [];
  const hk = config?.hotkey ?? {};
  if (hotkeyKeys(hk.hide_hotkey).length) rows.push({kind: "hide", hotkey: hk.hide_hotkey});
  for (const group of byOrder(config?.decks)) {
    if (hotkeyKeys(group?.hotkey).length) rows.push({kind: "deck", hotkey: group.hotkey, group});
  }
  for (const group of byOrder(config?.sets)) {
    if (hotkeyKeys(group?.hotkey).length) rows.push({kind: "set", hotkey: group.hotkey, group});
  }
  if (hotkeyKeys(hk.close_hotkey).length) rows.push({kind: "close", hotkey: hk.close_hotkey});
  return rows;
}

/**
 * 启用了的鼠标触发：`mouseEnabled` 为当前工作区生效的「鼠标按键隐藏」总开关，
 * `mouse` 为 setting.mouse。返回 `[{key, button}]`，key 同 MOUSE_PARTS。
 */
export function mouseGestures(mouse, mouseEnabled) {
  if (!mouseEnabled || !mouse) return [];
  return MOUSE_KEYS.filter((key) => mouse[key]?.enabled).map((key) => ({key, button: mouse[key]}));
}

/**
 * 托盘右键菜单示意的数据：前几个工作区（标出当前那个）与前几个程序集（标出显示着的），
 * 顺序同配置里的 order。`hiddenSets` 为核心报告的已隐藏程序集 id。
 */
export function trayPreview(config, hiddenSets = []) {
  const hidden = new Set(hiddenSets);
  const active = config?.active_deck ?? "";
  return {
    decks: byOrder(config?.decks)
      .slice(0, TRAY_MAX_DECKS)
      .map((group) => ({group, active: group.id === active})),
    sets: byOrder(config?.sets)
      .slice(0, TRAY_MAX_SETS)
      .map((group) => ({group, visible: !hidden.has(group.id)})),
  };
}
