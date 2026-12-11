// 页签清单：导航栏与搜索结果共用一份，图标即页面的身份标识。
//
// 界面分两层，各有一套导航：
//   根层（level "root"）——工作区列表、程序集列表，以及全实例共享的设置。
//   工作区层（level "deck"）——只管正在编辑的那一个工作区或程序集。
// 两层的页签 id 不重叠，`navItem` 因而能只凭 id 认出它属于哪一层。

import IconLayers from "~icons/lucide/layers";
import IconBlocks from "~icons/lucide/blocks";
import IconHouse from "~icons/lucide/house";
import IconAppWindow from "~icons/lucide/app-window";
import IconShieldCheck from "~icons/lucide/shield-check";
import IconKeyboard from "~icons/lucide/keyboard";
import IconMouse from "~icons/lucide/mouse";
import IconEyeOff from "~icons/lucide/eye-off";
import IconZap from "~icons/lucide/zap";
import IconChartColumn from "~icons/lucide/chart-column";
import IconSlidersHorizontal from "~icons/lucide/sliders-horizontal";
import IconSettings from "~icons/lucide/settings";
import IconInfo from "~icons/lucide/info";

/** 根层页签：工作区管理与全实例共享的设置。footer 项排在导航栏底部。 */
export const ROOT_NAV = [
  { id: "home", labelKey: "tab.home", icon: IconLayers },
    {id: "sets", labelKey: "tab.sets", icon: IconBlocks},
    {id: "globalHotkeys", labelKey: "tab.globalHotkeys", icon: IconKeyboard},
    {id: "globalScope", labelKey: "tab.globalScope", icon: IconSlidersHorizontal},
  { id: "whitelist", labelKey: "tab.whitelist", icon: IconShieldCheck },
    {id: "stats", labelKey: "tab.stats", icon: IconChartColumn},
    {id: "about", labelKey: "tab.about", icon: IconInfo, footer: true},
    {id: "options", labelKey: "tab.options", icon: IconSettings, footer: true},
];

/** 工作区层页签：只作用于正在编辑的工作区或程序集。`workspaceOnly` 的页程序集没有。 */
export const DECK_NAV = [
    {id: "deckHome", labelKey: "tab.deckHome", icon: IconHouse},
    {id: "binding", labelKey: "tab.binding", icon: IconAppWindow},
  { id: "hotkeys", labelKey: "tab.hotkeys", icon: IconMouse, workspaceOnly: true },
  { id: "hide", labelKey: "tab.hide", icon: IconEyeOff },
  { id: "power", labelKey: "tab.power", icon: IconZap },
];

/** 进入某一层时默认停在哪一页。 */
export const ROOT_HOME = "home";
export const DECK_HOME = "deckHome";

/** 「全局配置」的分段，与工作区层的三页一一对应、共用 id。 */
export const GLOBAL_SECTIONS = ["hotkeys", "hide", "power"];

/** 两层合并的清单，供按 id 查找与搜索索引使用。 */
export const NAV = [...ROOT_NAV, ...DECK_NAV];

/** 页签所属的层；未知 id 归到根层。 */
export function levelOf(id) {
    return DECK_NAV.some((n) => n.id === id) ? "deck" : "root";
}

/** 某一层的页签清单；工作区层按正在编辑的种类（"workspace" | "set"）取舍。 */
export function navOf(level, kind = "workspace") {
    if (level !== "deck") return ROOT_NAV;
    return kind === "set" ? DECK_NAV.filter((n) => !n.workspaceOnly) : DECK_NAV;
}

/** 某种组的列表页：返回根层时回到这里。 */
export function listTabOf(kind) {
    return kind === "set" ? "sets" : ROOT_HOME;
}

/** 页签定义，未知 id 回落到根层首页。 */
export function navItem(id) {
    return NAV.find((n) => n.id === id) ?? ROOT_NAV[0];
}
