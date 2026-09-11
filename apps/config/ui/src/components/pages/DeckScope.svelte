<script>
    // 工作区二级页里那三块设置页的外壳。
    //
    // 面板里的控件绑的是一套「摊开的完整配置」，而工作区实际只存对全局的覆盖项，
    // 所以这里做一次中转：进来时把「全局 + 本工作区覆盖」摊成完整的一份供绑定，
    // 改动之后再把真正变了的项记回覆盖项。没动过的项不会被钉成覆盖，因而全局
    // 日后调整时它们照样跟着变。
    import HotkeysPanel from "../sections/Hotkeys.svelte";
    import HidePanel from "../sections/Hide.svelte";
    import PowerPanel from "../sections/Power.svelte";
    import {applyScopeEdits, effectiveScope, globalScope} from "../../lib/stores/decks.svelte.js";
    import {editingDeck} from "../../lib/stores/editing.svelte.js";
    import {provideOverrides} from "../../lib/stores/override.svelte.js";
    import {isOverridden, revertField} from "../../lib/domain/scope.js";

    /** 渲染哪一块："hotkeys" | "hide" | "power"。 */
    let {which} = $props();

    /** 供控件绑定的完整配置。 */
    let editing = $state(null);
    /** 上一次落到覆盖项里的那份，用来判断这次哪些项真的变了。 */
    let baseline = null;
    /** 这份 editing 是为哪个工作区摊开的；换了工作区就重新摊一次。 */
    let loadedFor = null;

    // 每一行据此标出「工作区级」并提供还原入口。
    provideOverrides({
        isOverridden: (field) => isOverridden(editingDeck()?.overrides, field),
        revert: (field) => {
            const deck = editingDeck();
            if (!deck || !revertField(deck.overrides, field)) return;
            // 摊开的那份要立刻回到全局值，界面才会当场变过来；
            // 基线一并更新，否则下一轮 effect 会把它当成新改动再记一次。
            const value = structuredClone($state.snapshot(globalScope()[field]));
            editing[field] = value;
            if (baseline) baseline[field] = structuredClone(value);
        },
    });

    $effect(() => {
        const deck = editingDeck();
        // 读一下才能建立依赖：改动 editing 之后要回到这里把它写进覆盖项。
        const snap = $state.snapshot(editing);
        if (!deck) return;

        if (loadedFor !== deck.id) {
            loadedFor = deck.id;
            baseline = structuredClone($state.snapshot(effectiveScope(deck)));
            editing = structuredClone(baseline);
            return;
        }
        if (!snap) return;
        // 只记真正变了的项；写回后更新基线，下一轮才不会重复记。
        if (applyScopeEdits(deck, snap, baseline)) baseline = structuredClone(snap);
    });
</script>

{#if editing}
    {#if which === "hotkeys"}
        <HotkeysPanel setting={editing} hotkey={editing} deck={editingDeck()}/>
    {:else if which === "hide"}
        <HidePanel setting={editing}/>
    {:else}
        <PowerPanel setting={editing}/>
    {/if}
{/if}
