// 窗口材质：系统支持 Mica 且用户没关时透出 DWM 的 Mica，否则页面自己铺不透明底色。
// 偏好与主题一样存本机 localStorage，不写入配置。

const STORAGE_KEY = "zonedeck-mica";
const KINDS = ["mica", "solid"];

/** 云母效果偏好，默认开。 */
export function loadMica() {
  try {
    return localStorage.getItem(STORAGE_KEY) !== "off";
  } catch {
    return true;
  }
}

export function saveMica(on) {
  try {
    localStorage.setItem(STORAGE_KEY, on ? "on" : "off");
  } catch {
    /* 忽略 */
  }
}

/** 由系统能力（后端 backdrop_kind 的结果）与偏好得出实际材质。 */
export function effectiveBackdrop(support, micaOn) {
  return support === "mica" && micaOn ? "mica" : "solid";
}

/** 把材质写到 <html> 的 class 上，并摘掉另一种，CSS 据此决定 body 透明与否。 */
export function setBackdropClass(kind, root = document.documentElement) {
  for (const k of KINDS) root.classList.toggle(`backdrop-${k}`, k === kind);
}

/** 按材质设置窗口效果；非 Tauri 环境（浏览器预览、mock）只改 class。
    关闭时先换不透明底色再清效果，开启时先挂上 Mica 再让页面透明，
    两个方向都不会露出一帧没有底色的透明窗口。 */
export function applyBackdrop(kind) {
  if (kind === "solid") setBackdropClass("solid");
  if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) {
    setBackdropClass(kind);
    return Promise.resolve();
  }
  return import("@tauri-apps/api/window")
    .then(({ getCurrentWindow, Effect }) => {
      const win = getCurrentWindow();
      return kind === "mica" ? win.setEffects({ effects: [Effect.Mica] }) : win.clearEffects();
    })
    .catch(() => {
      /* 权限未放行或窗口已销毁时忽略 */
    })
    .then(() => setBackdropClass(kind));
}
