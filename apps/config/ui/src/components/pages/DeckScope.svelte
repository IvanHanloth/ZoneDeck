<script>
    // 工作区层三页的外壳：把「全局 + 覆盖」摊开供控件绑定，改动后只把变了的项记回覆盖项。
    import HotkeysPanel from "../sections/Hotkeys.svelte";
    import HidePanel from "../sections/Hide.svelte";
    import PowerPanel from "../sections/Power.svelte";
    import {applyScopeEdits, effectiveScope, globalScope} from "../../lib/stores/decks.svelte.js";
    import {editingDeck} from "../../lib/stores/editing.svelte.js";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {provideOverrides, revertWithUndo} from "../../lib/stores/override.svelte.js";
    import {changedKeys, isRowOverridden, needsReseed, settleChanges} from "../../lib/domain/scope.js";
    import {formatField} from "../../lib/domain/scopeView.js";

    /** 渲染哪一块："hotkeys" | "hide" | "power"。 */
    let {which} = $props();

    /** 供控件绑定的完整配置。 */
    let editing = $state(null);
    /** 上一次与覆盖项对齐时的值，用来判断这次哪些项是控件改的。 */
    let baseline = null;
    /** 上一次对齐后的覆盖项；与之不同说明别处改过（改回全局、撤销）。 */
    let synced = null;
    /** 进入本页时的覆盖项与生效值，点错又点回时据此撤掉覆盖。 */
    let entry = null;
    /** 这份 editing 是为哪个工作区对象摊开的。 */
    let loadedFor = null;

    provideOverrides({
        isOverridden: (fields) => isRowOverridden(editingDeck()?.overrides, fields),
        revert: (fields, options) => revertWithUndo(editingDeck(), fields, options),
        globalValue: (fields) => formatField(fields[0], globalScope(), t),
    });

    $effect(() => {
        const deck = editingDeck();
        const snap = $state.snapshot(editing);
        const overrides = $state.snapshot(deck?.overrides ?? {});
        if (!deck) return;

        if (needsReseed(loadedFor, deck)) {
            loadedFor = deck;
            const effective = $state.snapshot(effectiveScope(deck));
            entry = {overrides, effective};
            synced = overrides;
            baseline = effective;
            editing = structuredClone(effective);
            return;
        }
        if (!snap) return;

        // 别处改了覆盖项：控件跟过去，不当成这次的改动。
        const moved = changedKeys(synced, overrides);
        if (moved.length) {
            const effective = effectiveScope(deck);
            for (const key of moved) {
                editing[key] = $state.snapshot(effective[key]);
                baseline[key] = $state.snapshot(effective[key]);
            }
            synced = overrides;
            return;
        }

        if (!applyScopeEdits(deck, snap, baseline)) return;
        settleChanges(deck.overrides, entry.overrides, snap, entry.effective);
        baseline = snap;
        synced = $state.snapshot(deck.overrides);
    });
</script>

{#if editing}
    {#if which === "hotkeys"}
        <HotkeysPanel setting={editing}/>
    {:else if which === "hide"}
        <HidePanel setting={editing}/>
    {:else}
        <PowerPanel setting={editing}/>
    {/if}
{/if}
