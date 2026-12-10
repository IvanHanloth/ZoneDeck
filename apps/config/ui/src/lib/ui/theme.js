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

/** 交给窗口（DWM / WebView2）的主题：auto 传 null，让窗口自己跟随系统。
    不能传解析后的值 —— 那会把窗口钉死在该配色上，WebView2 的
    prefers-color-scheme 随之冻结，「跟随系统」从此收不到系统切换，
    从深色改回 auto 也回不去；Mica 的明暗还会和界面配色错位。 */
export function windowTheme(preference) {
  return preference === "light" || preference === "dark" ? preference : null;
}

/** 将解析后的主题写到根元素，CSS 据此切换变量。 */
export function applyTheme(preference) {
  const systemDark =
    typeof matchMedia !== "undefined" &&
    matchMedia("(prefers-color-scheme: dark)").matches;
  const theme = resolveTheme(preference, systemDark);
  document.documentElement.dataset.theme = theme;
  syncWindowTheme(windowTheme(preference));
}

/** 把主题同步给 DWM；非 Tauri 环境跳过。
    解除钉住（null）后系统配色若与当前不同，窗口会发 ThemeChanged，
    matchMedia 的 change 监听（App.svelte）再把 data-theme 纠正过来。 */
function syncWindowTheme(theme) {
  if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) return;
  import("@tauri-apps/api/window")
    .then(({ getCurrentWindow }) => getCurrentWindow().setTheme(theme))
    .catch(() => {
      /* 权限未放行或窗口已销毁时忽略 */
    });
}
