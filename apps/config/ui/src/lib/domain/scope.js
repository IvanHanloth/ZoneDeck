// 工作区配置的继承：全局配置 + 逐项覆盖。
//
// 与后端 `DeckOverrides` 同一套语义：
//   覆盖项里没有的字段 → 使用全局配置，全局改了它跟着变；
//   覆盖项里有的字段   → 单独设置，全局再改也不影响它。
// 「值恰好等于全局」不算改回全局——那是一个明确动作，见 revertFields。

/** 一个工作区实际生效的配置：全局叠上它自己的覆盖项。 */
export function resolveScope(overrides, global) {
    return {...(global ?? {}), ...definedOnly(overrides)};
}

/** 只取真正设过的键；`undefined` / `null` 都表示「用全局」。 */
function definedOnly(overrides) {
    const out = {};
    for (const [k, v] of Object.entries(overrides ?? {})) {
        if (v !== undefined && v !== null) out[k] = v;
    }
    return out;
}

/** 这一项是单独设置的吗。 */
export function isOverridden(overrides, field) {
    const v = overrides?.[field];
    return v !== undefined && v !== null;
}

/** 一行里任一字段被覆盖，这一行就算单独设置。 */
export function isRowOverridden(overrides, fields) {
    return fields.some((f) => isOverridden(overrides, f));
}

/** 单独设置的字段名。 */
export function overriddenFields(overrides) {
    return Object.keys(definedOnly(overrides));
}

/**
 * 把一套值并进覆盖项：与当前生效值不同的记为覆盖，相同的保持原状。
 *
 * 就地改 `overrides` 并返回它改没改过。刻意不按「与全局相同就收回」判定：
 * 用户显式设的值可能恰好等于全局，那样会被静默降级，此后全局一变它就跟着漂。
 */
export function mergeChanges(overrides, scope, effective) {
    let changed = false;
    for (const [key, value] of Object.entries(scope ?? {})) {
        if (same(value, effective?.[key])) continue;
        overrides[key] = value;
        changed = true;
    }
    return changed;
}

/** 把一行改回全局：删掉其中被覆盖的字段，返回删掉的旧值（字段 → 值）。 */
export function revertFields(overrides, fields) {
    const removed = {};
    for (const f of fields) {
        if (!isOverridden(overrides, f)) continue;
        removed[f] = overrides[f];
        delete overrides[f];
    }
    return removed;
}

/** 深比较；配置里只有原始值、数组与朴素对象，JSON 足够且键序稳定。 */
function same(a, b) {
    if (a === b) return true;
    if (a === null || b === null || typeof a !== "object" || typeof b !== "object") {
        return false;
    }
    return JSON.stringify(a) === JSON.stringify(b);
}
