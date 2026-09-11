<script>
    // 工作区层的页头：面包屑「工作区 › 名称 ▾ › 页名」，后接启用状态。
    import {tick} from "svelte";
    import IconCheck from "~icons/lucide/check";
    import IconChevronDown from "~icons/lucide/chevron-down";
    import IconChevronRight from "~icons/lucide/chevron-right";
    import ListboxFlyout from "../fluent/ListboxFlyout.svelte";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {exitDeck} from "../../lib/stores/app.svelte.js";
    import {activeDeckId, deckName, decks, switchDeck} from "../../lib/stores/decks.svelte.js";
    import {editingDeck, setEditingDeck} from "../../lib/stores/editing.svelte.js";

    /** 当前页名。 */
    let {page} = $props();

    const deck = $derived(editingDeck());
    const name = $derived(deckName(deck));
    const isActive = $derived(!!deck && deck.id === activeDeckId());
    const options = $derived(
        decks().map((d) => ({
            value: d.id,
            label: deckName(d),
            hint: d.id === activeDeckId() ? t("home.active") : "",
        })),
    );
    const selected = $derived(options.findIndex((o) => o.value === deck?.id));

    let trigger = $state(null);
    let listbox = $state(null);
    let open = $state(false);
    let active = $state(-1);

    /** 换成编辑另一个工作区，停在同一页。 */
    function pick(i) {
        const opt = options[i];
        if (!opt) return;
        open = false;
        setEditingDeck(opt.value);
        trigger?.focus();
    }

    /** 启用后「启用」按钮随即卸载，焦点移到名称上。 */
    async function activate() {
        switchDeck(deck.id);
        await tick();
        trigger?.focus();
    }
</script>

<div class="bar">
    <h1 class="type-subtitle crumbs">
        <button class="crumb" onclick={() => exitDeck()}>{t("tab.home")}</button>
        <span class="sep" aria-hidden="true"><IconChevronRight height="14" width="14"/></span>
        <button
                bind:this={trigger}
                class="crumb deck"
                class:open
                role="combobox"
                title={name}
                aria-labelledby="deck-picker-label deck-picker-name"
                aria-controls="deck-picker-list"
                aria-haspopup="listbox"
                aria-expanded={open}
                aria-activedescendant={open && active >= 0 ? `deck-picker-${active}` : null}
                onclick={() => listbox.toggle()}
                onkeydown={(e) => listbox.onkey(e)}
        >
            <span class="name" id="deck-picker-name">{name}</span>
            <span class="caret" aria-hidden="true"><IconChevronDown height="14" width="14"/></span>
        </button>
        <span class="sep" aria-hidden="true"><IconChevronRight height="14" width="14"/></span>
        <span class="page">{page}</span>
    </h1>

    {#if isActive}
        <span class="state on"><IconCheck height="14" width="14"/>{t("home.active")}</span>
    {:else if deck}
        <span class="state">
            {t("deck.notActive")}
            <button class="mini" onclick={activate}>{t("deck.activate")}</button>
        </span>
    {/if}
</div>

<span id="deck-picker-label" hidden>{t("deck.pickerAria")}</span>

<ListboxFlyout
        bind:this={listbox}
        bind:open
        bind:active
        anchor={trigger}
        {options}
        {selected}
        id="deck-picker"
        ariaLabel={t("deck.pickerAria")}
        minWidth={200}
        onpick={pick}
/>

<style>
    /* 一行放不下时，启用状态整段换到第二行 */
    .bar {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        column-gap: 10px;
        row-gap: 4px;
    }

    .crumbs {
        display: flex;
        align-items: center;
        gap: 2px;
        min-width: 0;
    }

    .crumb {
        flex: none;
        color: var(--text-2);
        transition:
            color var(--dur-fast) var(--ease-standard),
            background var(--dur-fast) var(--ease-standard);
    }

    .crumb:hover {
        color: var(--text);
    }

    .crumb:active {
        color: var(--text-3);
    }

    /* 独占一行仍放不下时只截断工作区名，页名保持完整 */
    .crumb.deck {
        flex: 0 1 auto;
        display: inline-flex;
        align-items: center;
        gap: 2px;
        min-width: 0;
        padding: 0 2px 0 4px;
        border-radius: var(--r-control);
        color: var(--text);
    }

    .crumb.deck:hover,
    .crumb.deck.open {
        background: var(--subtle-hover);
    }

    .crumb.deck:active {
        background: var(--subtle-pressed);
        color: var(--text-2);
    }

    .name {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .page {
        flex: none;
        white-space: nowrap;
    }

    .sep,
    .caret {
        flex: none;
        display: inline-flex;
        color: var(--text-2);
    }

    .state {
        flex: none;
        display: inline-flex;
        align-items: center;
        gap: 6px;
        font-size: 12px;
        line-height: 16px;
        color: var(--text-2);
        white-space: nowrap;
    }

    .state.on {
        gap: 4px;
        color: var(--accent);
    }
</style>
