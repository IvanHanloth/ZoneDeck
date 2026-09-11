<script>
    // 工作区层的页头：面包屑「工作区 › 名称 ▾ › 页名」，后接启用状态。
    import IconCheck from "~icons/lucide/check";
    import IconChevronDown from "~icons/lucide/chevron-down";
    import IconChevronRight from "~icons/lucide/chevron-right";
    import Flyout from "../fluent/Flyout.svelte";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {exitDeck} from "../../lib/stores/app.svelte.js";
    import {activeDeckId, deckName, decks, switchDeck} from "../../lib/stores/decks.svelte.js";
    import {editingDeck, setEditingDeck} from "../../lib/stores/editing.svelte.js";

    /** 当前页名。 */
    let {page} = $props();

    const deck = $derived(editingDeck());
    const name = $derived(deckName(deck));
    const isActive = $derived(!!deck && deck.id === activeDeckId());

    let trigger = $state(null);
    let open = $state(false);
    /** 键盘高亮的选项下标。 */
    let active = $state(0);

    function toggle() {
        open = !open;
        if (open) active = Math.max(0, decks().findIndex((d) => d.id === deck?.id));
    }

    /** 换成编辑另一个工作区，停在同一页。 */
    function pick(target) {
        open = false;
        setEditingDeck(target.id);
        trigger?.focus();
    }

    function onKey(e) {
        const n = decks().length;
        if (e.key === "ArrowDown" || e.key === "ArrowUp") {
            e.preventDefault();
            if (!open) return toggle();
            active = (active + (e.key === "ArrowDown" ? 1 : n - 1)) % n;
        } else if (open && (e.key === "Enter" || e.key === " ")) {
            e.preventDefault();
            pick(decks()[active]);
        } else if (e.key === "Tab") {
            open = false;
        }
    }
</script>

<div class="deck-bar">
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
                    aria-label={t("tab.home")}
                    aria-controls="deck-menu"
                    aria-haspopup="listbox"
                    aria-expanded={open}
                    aria-activedescendant={open ? `deck-opt-${active}` : null}
                    onclick={toggle}
                    onkeydown={onKey}
            >
                <span class="name">{name}</span>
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
                <button class="mini" onclick={() => switchDeck(deck.id)}>{t("deck.activate")}</button>
            </span>
        {/if}
    </div>
</div>

<Flyout bind:open anchor={trigger} minWidth={200} role="presentation">
    <div class="list" id="deck-menu" role="listbox" aria-label={t("tab.home")}>
        {#each decks() as d, i (d.id)}
            <!-- 键盘选择在触发器上处理，选项本身只接鼠标 -->
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <div
                    id="deck-opt-{i}"
                    class="opt"
                    class:sel={d.id === deck?.id}
                    class:active={i === active}
                    role="option"
                    tabindex="-1"
                    aria-selected={d.id === deck?.id}
                    onclick={() => pick(d)}
                    onpointerenter={() => (active = i)}
            >
                <span class="ind" aria-hidden="true"></span>
                <span class="opt-name">{deckName(d)}</span>
                {#if d.id === activeDeckId()}<span class="hint">{t("home.active")}</span>{/if}
            </div>
        {/each}
    </div>
</Flyout>

<style>
    /* 按页头自身的宽度决定折不折行，导航展开与否都算得准 */
    .deck-bar {
        container-type: inline-size;
    }

    /* 默认一行：放不下时先截断工作区名 */
    .bar {
        display: flex;
        align-items: center;
        column-gap: 10px;
        row-gap: 4px;
    }

    /* 窄到截断也放不下时，启用状态换到下一行 */
    @container (max-width: 480px) {
        .bar {
            flex-wrap: wrap;
        }
    }

    .crumbs {
        display: flex;
        align-items: center;
        gap: 2px;
        min-width: 0;
    }

    /* 上级面包屑用次要色，指上去转为主色，同 Win11 设置 */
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

    /* 工作区名是这一层最要紧的上下文，平时就用主色 */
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

    /* 空间不够时只截断工作区名，页名保持完整 */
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

    .list {
        display: flex;
        flex-direction: column;
        gap: 2px;
    }

    .opt {
        display: flex;
        align-items: center;
        gap: 10px;
        min-height: 32px;
        padding: 6px 11px 6px 8px;
        border-radius: var(--r-control);
    }

    .opt.active {
        background: var(--subtle-hover);
    }

    .opt:active {
        background: var(--subtle-pressed);
        color: var(--text-2);
    }

    /* 正在编辑的那一个：左侧 accent 竖条，同 ComboBox */
    .ind {
        flex: none;
        width: 3px;
        height: 16px;
        border-radius: 2px;
    }

    .opt.sel .ind {
        background: var(--accent);
    }

    .opt.sel {
        background: var(--subtle-hover);
    }

    .opt.sel.active {
        background: var(--subtle-selected-hover);
    }

    .opt-name {
        flex: 1;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }
</style>
