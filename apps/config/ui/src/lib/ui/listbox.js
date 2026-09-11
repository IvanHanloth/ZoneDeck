// 下拉列表的键盘高亮，ComboBox 与页头的工作区下拉共用。

/** 按键后的高亮下标：↑↓ 逐项移动、到头即停，Home / End 跳到首尾；其他键返回 null。 */
export function moveActive(key, active, count) {
  const last = count - 1;
  switch (key) {
    case "ArrowDown":
    case "ArrowUp":
      return Math.min(last, Math.max(0, active + (key === "ArrowDown" ? 1 : -1)));
    case "Home":
      return 0;
    case "End":
      return last;
    default:
      return null;
  }
}
