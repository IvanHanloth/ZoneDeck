// 核心状态与界面配置副本的同步判定。

import {resolveScope} from "./scope.js";

/** 没有未保存的改动，且核心回报的启用工作区或自动隐藏与界面的生效值不同时，要整份重读配置。 */
export function needsReload(status, config, dirty) {
    if (dirty || !config || !status?.running) return false;
    if (status.active_deck && status.active_deck !== config.active_deck) return true;
    const deck = config.decks?.find((d) => d.id === config.active_deck);
    const autoHide = resolveScope(deck?.overrides, config.global_scope).auto_hide_enabled;
    return status.auto_hide_enabled !== autoHide;
}
