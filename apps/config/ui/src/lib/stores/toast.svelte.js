// 底部提示条：一次显示一条，超时自动消失。
//
// 不依赖任何别的 store —— 各处报错都要用它，它再反过来依赖谁就会绕成环。

export const toastState = $state({ message: "", error: false, visible: false });
let toastTimer = null;

export function toast(message, error = false) {
  toastState.message = message;
  toastState.error = error;
  toastState.visible = true;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (toastState.visible = false), 2600);
}
