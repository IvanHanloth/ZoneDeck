// 设置行的「单独设置」状态，由工作区页与全局配置页通过 context 提供；其他页面不提供，行上不显示标记。

import {getContext, setContext} from "svelte";
import {SvelteSet} from "svelte/reactivity";
import {deckById} from "./decks.svelte.js";
import {t} from "./i18n.svelte.js";
import {toast} from "./toast.svelte.js";
import {revertFields} from "../domain/scope.js";
import {focusables} from "../ui/modal.js";

const KEY = Symbol("deck-override");
const ROWS = Symbol("override-rows");

/**
 * 声明本子树里设置行的「单独设置」状态，按行（字段数组）判定。
 * 工作区页：`{ isOverridden(fields), revert(fields, opts), globalValue(fields) }`；
 * 全局配置页：`{ isOverridden(fields), overriddenBy(fields) }`，后者列出单独设置了这一行的工作区。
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

/**
 * 把某个工作区的一行改回全局，并弹出 6 秒内可撤销的提示；返回删掉的旧值。
 * `focus` 为真时焦点移到提示的「撤销」上，键盘触发时用；`onUndo` 在撤销写回之后调用。
 */
export function revertWithUndo(deck, fields, {focus = false, onUndo} = {}) {
    if (!deck?.overrides) return {};
    const removed = $state.snapshot(revertFields(deck.overrides, fields));
    if (Object.keys(removed).length === 0) return removed;
    const id = deck.id;
    toast(t("override.reverted"), {
        action: {
            label: t("override.undo"),
            run: () => {
                restore(id, removed);
                onUndo?.();
            },
        },
        focus,
    });
    return removed;
}

/** 撤销：按 id 找回工作区（期间可能整份重读过配置），写回删掉的旧值。 */
function restore(id, removed) {
    const deck = deckById(id);
    if (deck) Object.assign((deck.overrides ??= {}), structuredClone(removed));
}

/** 所在设置行里 `node` 之外的第一个可聚焦元素；行内按钮消失前把焦点挪过去。 */
export function rowFocusTarget(node) {
    const row = node?.closest("[data-setting], [data-group]");
    return row ? (focusables(row).find((el) => !node.contains(el)) ?? null) : null;
}
