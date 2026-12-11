// 新手引导「添加窗口」一步的纯逻辑：把窗口列表里的勾选换算成 addSelection 的入参与计数。

import { programKey } from "./bindings.js";

/**
 * 勾选 → addSelection 的入参。
 *
 * `selected` 为单独勾的窗口 hwnd，`programs` 为整个勾上的程序（programKey）。
 * 每个整个勾上的程序取它此刻的一个窗口做样本；已不在列表里的勾选丢掉。
 */
export function pickedSelection(available = [], selected = [], programs = []) {
  const windows = available.filter((w) => selected.includes(w.hwnd));
  const samples = programs
    .map((key) => available.find((w) => programKey(w) === key))
    .filter(Boolean);
  return { windows, programs: samples };
}

/**
 * 「已选 N 项」：整个程序算一项，单独勾的窗口各算一项；
 * 已被整个勾上的程序包含的窗口不重复计数。
 */
export function selectionCount(available = [], selected = [], programs = []) {
  const picked = pickedSelection(available, selected, programs);
  const whole = new Set(picked.programs.map(programKey));
  return whole.size + picked.windows.filter((w) => !whole.has(programKey(w))).length;
}

/** 目标工作区里已有的绑定条数（窗口规则 + 进程规则）。 */
export function boundCount(rules) {
  return (rules?.window_rules?.length ?? 0) + (rules?.process_rules?.length ?? 0);
}
