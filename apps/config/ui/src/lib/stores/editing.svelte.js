// 二级页正在编辑哪一个工作区或窗口组。
//
// 编辑不需要先启用它：改的是那个工作区自己那份规则与覆盖项，与顶层无关。
// 顶层只是「当前启用工作区」的计算结果，由后端归一维护。

import {app} from "./app.svelte.js";
import {deckById, decks, kindOf} from "./decks.svelte.js";

/** 正在编辑的工作区；未指定或已被删时回落到当前启用的那个。 */
export function editingDeck() {
    return deckById(app.editingDeck) ?? deckById(app.config?.active_deck) ?? decks()[0] ?? null;
}

/** 指定接下来编辑哪个工作区。 */
export function setEditingDeck(id) {
    app.editingDeck = id;
}

/** 正在编辑的是工作区还是窗口组。 */
export function editingKind() {
    return kindOf(editingDeck());
}
