// 窗口材质的状态：系统能力（启动时向后端探测一次）与本机的云母效果偏好。

import { applyBackdrop, effectiveBackdrop, loadMica, saveMica } from "../ui/backdrop.js";

export const backdropState = $state({
  /** 后端 backdrop_kind 的结果："mica" | "solid"；探测完成前为 null。 */
  support: null,
  /** 用户偏好：是否启用云母效果。 */
  mica: loadMica(),
});

/** 记下探测结果并应用材质。 */
export function setBackdropSupport(kind) {
  backdropState.support = kind === "mica" ? "mica" : "solid";
  return applyBackdrop(effectiveBackdrop(backdropState.support, backdropState.mica));
}

/** 切换云母效果，立即生效。 */
export function setMica(on) {
  backdropState.mica = on;
  saveMica(on);
  // 探测未返回前不动窗口，等 setBackdropSupport 统一处理。
  if (backdropState.support === null) return Promise.resolve();
  return applyBackdrop(effectiveBackdrop(backdropState.support, on));
}
