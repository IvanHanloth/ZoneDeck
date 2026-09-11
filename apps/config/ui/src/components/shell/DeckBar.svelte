<script>
    // 工作区二级页的页头：返回按钮 + 当前正在编辑哪个工作区。
    // 二级页里所有设置只作用于这一个工作区，得让人一眼看清改的是谁。
    import IconArrowLeft from "~icons/lucide/arrow-left";
    import IconLayers from "~icons/lucide/layers";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {exitDeck} from "../../lib/stores/app.svelte.js";
    import {activeDeckId, deckName} from "../../lib/stores/decks.svelte.js";
    import {editingDeck} from "../../lib/stores/editing.svelte.js";

    // 显示的是「正在编辑」的那个，不是「当前启用」的——两者可以不同。
    const deck = $derived(editingDeck());
    const name = $derived(deckName(deck));
    const isActive = $derived(!!deck && deck.id === activeDeckId());
</script>

<div class="bar">
    <button aria-label={t("deck.back")} class="back" onclick={() => exitDeck()} title={t("deck.back")}>
        <IconArrowLeft height="16" width="16"/>
    </button>
    <span class="who type-caption">
    <IconLayers height="13" width="13"/>
        {t("deck.editing", {name})}
  </span>
    {#if !isActive}
        <!-- 编辑的不是当前启用的那个，说清楚免得以为改动会立刻生效。 -->
        <span class="chip type-caption">{t("deck.notActive")}</span>
    {/if}
</div>

<style>
    .bar {
        display: flex;
        align-items: center;
        gap: 10px;
        margin-bottom: 4px;
    }

    .back {
        flex: none;
        display: inline-flex;
        align-items: center;
        justify-content: center;
        width: 32px;
        height: 32px;
        border-radius: var(--r-control);
        color: var(--text);
        transition: background var(--dur-fast) var(--ease-standard);
    }

    .back:hover {
        background: var(--subtle-hover);
    }

    .back:active {
        background: var(--subtle-pressed);
        color: var(--text-2);
    }

    .chip {
        flex: none;
        padding: 2px 8px;
        border-radius: 999px;
        border: 1px solid var(--stroke);
        color: var(--text-2);
        white-space: nowrap;
    }

    .who {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        color: var(--text-2);
    }
</style>
