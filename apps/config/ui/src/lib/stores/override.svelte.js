// 设置行的「单独设置」状态，由工作区页通过 context 提供；其他页面不提供，行上不显示标记。

import {getContext, setContext} from "svelte";
import {SvelteSet} from "svelte/reactivity";

const KEY = Symbol("deck-override");
const ROWS = Symbol("override-rows");

/**
 * 声明本子树里的设置行归某个工作区管。
 * `api` 形如 `{ isOverridden(fields), revert(fields) }`，按行判定与改回。
 */
export function provideOverrides(api) {
    setContext(KEY, api);
}

/** 取当前子树的覆盖状态接口；没有就返回 null（不显示标记）。 */
export function useOverrides() {
    return getContext(KEY) ?? null;
}

/** 展开器收集子行的字段，供头部汇总。 */
export function collectRows() {
    const rows = new SvelteSet();
    setContext(ROWS, rows);
    return rows;
}

/** 设置行向所在的展开器登记字段；`getFields` 返回本行字段。 */
export function registerRow(getFields) {
    const rows = getContext(ROWS);
    if (!rows) return;
    $effect(() => {
        const fields = getFields();
        if (!fields.length) return;
        rows.add(fields);
        return () => rows.delete(fields);
    });
}
