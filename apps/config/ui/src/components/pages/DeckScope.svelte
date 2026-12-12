<script>
    // 工作区层三页的外壳：把「全局 + 覆盖」摊开供控件绑定，改动后只把变了的项记回覆盖项。
    import HotkeysPanel from "../sections/Hotkeys.svelte";
    import HidePanel from "../sections/Hide.svelte";
    import PowerPanel from "../sections/Power.svelte";
    import {globalScope} from "../../lib/stores/decks.svelte.js";
    import {editingDeck, editingKind} from "../../lib/stores/editing.svelte.js";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {provideOverrides, revertWithUndo} from "../../lib/stores/override.svelte.js";
    import {isRowOverridden, syncScope} from "../../lib/domain/scope.js";
    import {formatField} from "../../lib/domain/scopeView.js";
    import {fillSetGestures, isGestureRow} from "../../lib/domain/gestures.js";

    /** 渲染哪一块："hotkeys" | "hide" | "power"。 */
    let {which} = $props();

    /** 供控件绑定的完整配置。 */
    let editing = $state(null);
    /** 同步判定的状态：进入基线、上次对齐的覆盖项与控件值，见 syncScope。 */
    let sync = null;

    /** 窗口组的手势绑定是它自己的：总写在覆盖项里，但不算「单独设置」，也没有「改回全局」。 */
    const ownRow = (fields) => editingKind() === "set" && isGestureRow(fields);

    provideOverrides({
        isOverridden: (fields) => !ownRow(fields) && isRowOverridden(editingDeck()?.overrides, fields),
        revert: (fields, options) => revertWithUndo(editingDeck(), fields, options),
        globalValue: (fields) => formatField(fields[0], globalScope(), t),
    });

    $effect(() => {
        const deck = editingDeck();
        const snap = $state.snapshot(editing);
        const overrides = $state.snapshot(deck?.overrides ?? {});
        if (!deck) return;
        // 窗口组缺的手势绑定先补成关（后端读盘时已补齐，这里只兜底）；补完会再跑一轮。
        // 只补 undefined：清空输入框得到的 null 不回填，否则会把值推回正在输入的框；
        // null 由失焦归位与保存前的 sanitize 收拾。
        if (
            editingKind() === "set" &&
            fillSetGestures((deck.overrides ??= {}), globalScope(), {keepNull: true})
        ) return;

        const next = syncScope(sync, {
            deckId: deck.id,
            overrides,
            editing: snap,
            global: $state.snapshot(globalScope()),
        });
        if (next.kind === "noop") return;
        sync = next.state;
        if (next.kind === "seed") editing = next.editing;
        else if (next.kind === "moved") Object.assign(editing, next.changes);
        else deck.overrides = next.overrides;
    });
</script>

{#if editing}
    {#if which === "hotkeys"}
        <HotkeysPanel setting={editing} level={editingKind() === "set" ? "set" : "deck"}/>
    {:else if which === "hide"}
        <HidePanel setting={editing} kind={editingKind()}/>
    {:else}
        <PowerPanel setting={editing}/>
    {/if}
{/if}
