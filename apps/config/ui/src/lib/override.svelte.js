// 设置行的「工作区级 / 全局」状态，由外层页面通过 context 提供。
//
// 只有工作区二级页会提供它：那里每一项都可能覆盖全局配置，行上要标出状态并
// 给出还原入口。全局配置页与通用设置页不提供，行上就什么都不显示。

import {getContext, setContext} from "svelte";

const KEY = Symbol("deck-override");

/**
 * 声明本子树里的设置行归某个工作区管。
 * `api` 形如 `{ isOverridden(field), revert(field) }`。
 */
export function provideOverrides(api) {
    setContext(KEY, api);
}

/** 取当前子树的覆盖状态接口；没有就返回 null（不显示徽章）。 */
export function useOverrides() {
    return getContext(KEY) ?? null;
}
