// 核心状态与界面配置副本的同步判定。

import {resolveScope} from "./scope.js";

/**
 * 没有未保存的改动时，核心自行写过配置（`config_rev` 与界面副本对应的 `syncedRev` 不同），
 * 或核心回报的启用工作区、自动隐藏与界面的生效值不同，就要整份重读配置。
 * `syncedRev` 为 null 表示界面副本还没与核心对齐过。
 */
export function needsReload(status, config, dirty, syncedRev) {
    if (dirty || !config || !status?.running) return false;
    if (status.config_rev !== syncedRev) return true;
    if (status.active_deck && status.active_deck !== config.active_deck) return true;
    const deck = config.decks?.find((d) => d.id === config.active_deck);
    const autoHide = resolveScope(deck?.overrides, config.global_scope).auto_hide_enabled;
    return status.auto_hide_enabled !== autoHide;
}

/**
 * 界面副本载入后核心又自行写过配置，这次保存会盖掉它。尚未对齐过时不拦。
 * 版本比记下的还小说明核心重启过，那是个新实例，按重新对齐处理，不拦。
 */
export function saveWouldOverwrite(status, syncedRev) {
    return syncedRev !== null && !!status?.running && status.config_rev > syncedRev;
}

/** 与键序无关的深比较；配置里只有原始值、数组与朴素对象。 */
export function sameConfig(a, b) {
    if (a === b) return true;
    if (a === null || b === null || typeof a !== "object" || typeof b !== "object") return false;
    if (Array.isArray(a) !== Array.isArray(b)) return false;
    if (Array.isArray(a)) return a.length === b.length && a.every((v, i) => sameConfig(v, b[i]));
    const keys = Object.keys(a);
    return (
        keys.length === Object.keys(b).length &&
        keys.every((k) => Object.hasOwn(b, k) && sameConfig(a[k], b[k]))
    );
}
