// 三态主题：auto（跟随系统）/ light / dark，偏好存本机 localStorage。

import { t } from "../stores/i18n.svelte.js";

export const THEMES = ["auto", "light", "dark"];
const STORAGE_KEY = "zonedeck-theme";

// 文案键须为字面量，供 scripts/i18n-check.ps1 静态检查。
const LABELS = { auto: "theme.auto", light: "theme.light", dark: "theme.dark" };

/** 外观下拉的选项，文案取当前语言。 */
export function themeOptions() {
  return THEMES.map((value) => ({ value, label: t(LABELS[value]) }));
}

/** 把偏好解析为实际配色；auto 时跟随系统。 */
export function resolveTheme(preference, systemDark) {
  if (preference === "light" || preference === "dark") return preference;
  return systemDark ? "dark" : "light";
}

export function loadPreference() {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    return THEMES.includes(saved) ? saved : "auto";
  } catch {
    return "auto";
  }
}

export function savePreference(preference) {
  try {
    localStorage.setItem(STORAGE_KEY, preference);
  } catch {
    /* 忽略 */
  }
}

/** 将解析后的主题写到根元素，CSS 据此切换变量。 */
export function applyTheme(preference) {
  const systemDark =
    typeof matchMedia !== "undefined" &&
    matchMedia("(prefers-color-scheme: dark)").matches;
  const theme = resolveTheme(preference, systemDark);
  document.documentElement.dataset.theme = theme;
  syncWindowTheme(theme);
}

/** 把主题同步给 DWM，否则 Mica 底色跟随系统而与应用配色不符；非 Tauri 环境跳过。 */
function syncWindowTheme(theme) {
  if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) return;
  import("@tauri-apps/api/window")
    .then(({ getCurrentWindow }) => getCurrentWindow().setTheme(theme))
    .catch(() => {
      /* 权限未放行或窗口已销毁时忽略 */
    });
}
