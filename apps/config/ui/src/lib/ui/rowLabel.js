// 设置行的标题：SettingsCard / SettingsExpander 登记，行内控件拿它当读屏名，
// 免得每个调用方各写一遍 aria-label。存 getter，换语言后跟着变。

import {getContext, setContext} from "svelte";

const KEY = Symbol("row-label");

/** 登记本行标题；`get` 返回当前标题。 */
export function provideRowLabel(get) {
    setContext(KEY, get);
}

/** 读所在设置行的标题；不在设置行里时为空串。 */
export function rowLabel() {
    const get = getContext(KEY);
    return get ? (get() ?? "") : "";
}
