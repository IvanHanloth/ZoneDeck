// 页签清单：导航栏与搜索结果共用一份，图标即页面的身份标识。
//
// 界面分两层，各有一套导航：
//   根层（level "root"）——管工作区本身，以及全实例共享的东西。
//   工作区层（level "deck"）——只管当前这一个工作区的配置，由首页的
//   「编辑配置」进入，可随时返回根层。
// 两层的页签 id 不重叠，`navItem` 因而能只凭 id 认出它属于哪一层。

import IconLayers from "~icons/lucide/layers";
import IconHouse from "~icons/lucide/house";
import IconAppWindow from "~icons/lucide/app-window";
import IconShieldCheck from "~icons/lucide/shield-check";
import IconKeyboard from "~icons/lucide/keyboard";
import IconEyeOff from "~icons/lucide/eye-off";
import IconZap from "~icons/lucide/zap";
import IconChartColumn from "~icons/lucide/chart-column";
import IconSlidersHorizontal from "~icons/lucide/sliders-horizontal";
import IconSettings from "~icons/lucide/settings";
import IconInfo from "~icons/lucide/info";

/** 根层页签：工作区管理与全实例共享的设置。footer 项排在导航栏底部。 */
export const ROOT_NAV = [
  { id: "home", labelKey: "tab.home", icon: IconLayers },
    {id: "globalHotkeys", labelKey: "tab.globalHotkeys", icon: IconKeyboard},
    {id: "globalScope", labelKey: "tab.globalScope", icon: IconSlidersHorizontal},
  { id: "whitelist", labelKey: "tab.whitelist", icon: IconShieldCheck },
    {id: "stats", labelKey: "tab.stats", icon: IconChartColumn},
    {id: "about", labelKey: "tab.about", icon: IconInfo, footer: true},
    {id: "options", labelKey: "tab.options", icon: IconSettings, footer: true},
];

/** 工作区层页签：只作用于当前工作区，因而没有「关于」「通用设置」。 */
export const DECK_NAV = [
    {id: "deckHome", labelKey: "tab.deckHome", icon: IconHouse},
    {id: "binding", labelKey: "tab.binding", icon: IconAppWindow},
  { id: "hotkeys", labelKey: "tab.hotkeys", icon: IconKeyboard },
  { id: "hide", labelKey: "tab.hide", icon: IconEyeOff },
  { id: "power", labelKey: "tab.power", icon: IconZap },
];

/** 进入某一层时默认停在哪一页。 */
export const ROOT_HOME = "home";
export const DECK_HOME = "deckHome";

/** 两层合并的清单，供按 id 查找与搜索索引使用。 */
export const NAV = [...ROOT_NAV, ...DECK_NAV];

/** 页签所属的层；未知 id 归到根层。 */
export function levelOf(id) {
    return DECK_NAV.some((n) => n.id === id) ? "deck" : "root";
}

/** 某一层的页签清单。 */
export function navOf(level) {
    return level === "deck" ? DECK_NAV : ROOT_NAV;
}

/** 页签定义，未知 id 回落到根层首页。 */
export function navItem(id) {
    return NAV.find((n) => n.id === id) ?? ROOT_NAV[0];
}
