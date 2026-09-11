// Tauri 桥接：真实环境走 invoke / window API；没有 Tauri 时（浏览器预览）
// 动态载入 ./mock.js 顶上。
//
// mock 只在开发构建里存在：生产构建下 import.meta.env.DEV 为假，这一分支
// 连同整个 mock.js 会被打包器摇掉。

import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

export const IN_TAURI =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export async function invoke(cmd, args) {
  if (IN_TAURI) return tauriInvoke(cmd, args);
  if (!import.meta.env.DEV) return null;
  const { mockInvoke } = await import("./mock.js");
  return mockInvoke(cmd, args);
}

/** 订阅后端事件，返回取消订阅函数。 */
export function onAppEvent(name, handler) {
  if (!IN_TAURI) return () => {};
  let off = () => {};
  let cancelled = false;
  listen(name, handler).then((fn) => {
    if (cancelled) fn();
    else off = fn;
  });
  return () => {
    cancelled = true;
    off();
  };
}

/** 窗口控制：浏览器预览时静默降级为 no-op。 */
export const win = {
  minimize: () => IN_TAURI && getCurrentWindow().minimize(),
  toggleMaximize: () => IN_TAURI && getCurrentWindow().toggleMaximize(),
  close: () => IN_TAURI && getCurrentWindow().close(),
  /** 拦截关窗请求；浏览器预览时不拦截。 */
  onCloseRequested: (handler) =>
    IN_TAURI ? getCurrentWindow().onCloseRequested(handler) : Promise.resolve(() => {}),
  isMaximized: async () => (IN_TAURI ? getCurrentWindow().isMaximized() : false),
  startResize: (direction) =>
    IN_TAURI && getCurrentWindow().startResizeDragging(direction),
  onResized: (handler) =>
    IN_TAURI ? getCurrentWindow().onResized(handler) : Promise.resolve(() => {}),
};
