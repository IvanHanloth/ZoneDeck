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

/** 若干行里有几行单独设置；`isOverridden(fields)` 判定一行，数的是行不是字段。 */
export function countOverriddenRows(rows, isOverridden) {
    let n = 0;
    for (const fields of rows) {
        if (fields.length > 0 && isOverridden(fields)) n++;
    }
    return n;
}

/**
 * 把一套值并进覆盖项：与当前生效值不同的记为覆盖，相同的保持原状。
 * 就地改 `overrides` 并返回是否改动；新值恰好等于全局也记为覆盖。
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

/**
 * 同一次进入页面内点错又点回：进入时没有覆盖、现在又回到进入时的值的字段，删掉它的覆盖。
 * `entryOverrides` / `entryEffective` 为进入页面时的覆盖项与生效值，`snapshot` 为当前的值。
 * 就地改 `overrides`，返回删掉的字段。
 */
export function settleChanges(overrides, entryOverrides, snapshot, entryEffective) {
    const settled = [];
    for (const key of Object.keys(overrides ?? {})) {
        if (!isOverridden(overrides, key) || isOverridden(entryOverrides, key)) continue;
        if (!same(snapshot?.[key], entryEffective?.[key])) continue;
        delete overrides[key];
        settled.push(key);
    }
    return settled;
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

/** 两份覆盖项里取值不同的字段。 */
export function changedKeys(before, after) {
    const keys = new Set([...Object.keys(before ?? {}), ...Object.keys(after ?? {})]);
    return [...keys].filter((k) => !same(before?.[k], after?.[k]));
}

/** 工作区页的摊开副本要不要重新摊开：换了工作区，或整份重读配置后工作区成了新对象。 */
export function needsReseed(loadedFor, deck) {
    return !!deck && loadedFor !== deck;
}

/** 深比较；配置里只有原始值、数组与朴素对象，JSON 足够且键序稳定。 */
function same(a, b) {
    if (a === b) return true;
    if (a === null || b === null || typeof a !== "object" || typeof b !== "object") {
        return false;
    }
    return JSON.stringify(a) === JSON.stringify(b);
}
