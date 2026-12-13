// 底部提示条：一次显示一条，超时自动消失。
//
// 不依赖任何别的 store —— 各处报错都要用它，它再反过来依赖谁就会绕成环。

export const toastState = $state({
  message: "",
  error: false,
  visible: false,
  /** 可选的一个动作 `{label, run}`，如「撤销」。 */
  action: null,
  /** 为真时把焦点移到动作按钮上。 */
  focus: false,
});
let toastTimer = null;

const DURATION_MS = 2600;
/** 报错与带动作的提示要留出读完与反应的时间。 */
const LONG_DURATION_MS = 6000;

/**
 * 弹一条提示。第二个参数为 `true` 时按报错样式显示；也可以传
 * `{error, action: {label, run}, focus, long}`。报错、带动作与 `long` 的提示停留 6 秒，其余 2.6 秒。
 */
export function toast(message, options = false) {
  const { error = false, action = null, focus = false, long = false } =
    typeof options === "object" && options ? options : { error: !!options };
  toastState.message = message;
  toastState.error = error;
  toastState.action = action;
  toastState.focus = !!action && focus;
  toastState.visible = true;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(hideToast, action || error || long ? LONG_DURATION_MS : DURATION_MS);
}

/** 收起提示，连同它的动作。 */
export function hideToast() {
  clearTimeout(toastTimer);
  toastState.visible = false;
  toastState.action = null;
  toastState.focus = false;
}

/** 执行提示上的动作并收起提示；动作只会执行一次。 */
export function runToastAction() {
  const action = toastState.action;
  hideToast();
  action?.run();
}
