<script>
    // 工作区层的页头：面包屑「工作区 › 名称 ▾ › 页名」，后接启用状态。
    // 编辑窗口组时面包屑换成「窗口组 › …」，状态换成显示 / 隐藏开关。
    import {tick} from "svelte";
    import IconArrowLeft from "~icons/lucide/arrow-left";
    import IconCheck from "~icons/lucide/check";
    import IconChevronDown from "~icons/lucide/chevron-down";
    import IconChevronRight from "~icons/lucide/chevron-right";
    import IconLock from "~icons/lucide/lock";
    import ListboxFlyout from "../fluent/ListboxFlyout.svelte";
    import GuardMark from "../widgets/GuardMark.svelte";
    import ToggleSwitch from "../fluent/ToggleSwitch.svelte";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {exitDeck} from "../../lib/stores/app.svelte.js";
    import {activeDeckId, deckName, groupsOf, isSetHidden, switchDeck, toggleSet} from "../../lib/stores/decks.svelte.js";
    import {editingDeck, editingKind, setEditingDeck} from "../../lib/stores/editing.svelte.js";
    import {app} from "../../lib/stores/app.svelte.js";
    import {listTabOf} from "../../lib/ui/nav.js";

    /** 当前页名。 */
    let {page} = $props();

    const deck = $derived(editingDeck());
    const kind = $derived(editingKind());
    const isSet = $derived(kind === "set");
    const name = $derived(deckName(deck));
    const isActive = $derived(!isSet && !!deck && deck.id === activeDeckId());
    const options = $derived(
        groupsOf(kind).map((d) => ({
            value: d.id,
            label: deckName(d),
            icon: d.guard ? IconLock : null,
            iconLabel: t("guard.mark"),
            hint: isSet
                ? (isSetHidden(d.id) ? t("sets.hidden") : "")
                : (d.id === activeDeckId() ? t("home.active") : ""),
        })),
    );
    const back = () => exitDeck(listTabOf(kind));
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

    /** 启用后「启用」按钮随即卸载，焦点移到名称上；在等访问密码时还没切换，焦点不动。 */
    async function activate() {
        if (!switchDeck(deck.id)) return;
        await tick();
        trigger?.focus();
    }
</script>

<div class="bar">
    <!-- 面包屑第一段也能返回，但导航折叠成窄条后不显眼，另给一个明确的返回键 -->
    <button class="btn ghost icon back" title={t(isSet ? "sets.back" : "deck.back")}
            aria-label={t(isSet ? "sets.back" : "deck.back")} onclick={back}>
        <IconArrowLeft height="16" width="16"/>
    </button>
    <h1 class="type-subtitle crumbs" tabindex="-1">
        <button class="crumb" onclick={back}>{t(isSet ? "tab.sets" : "tab.home")}</button>
        <span class="sep" aria-hidden="true"><IconChevronRight height="14" width="14"/></span>
        <button
                bind:this={trigger}
                class="crumb deck"
                class:open
                role="combobox"
                aria-labelledby={deck?.guard
                    ? "deck-picker-label deck-picker-name deck-picker-guard"
                    : "deck-picker-label deck-picker-name"}
                aria-controls="deck-picker-list"
                aria-haspopup="listbox"
                aria-expanded={open}
                aria-activedescendant={open && active >= 0 ? `deck-picker-${active}` : null}
                onclick={() => listbox.toggle()}
                onkeydown={(e) => listbox.onkey(e)}
        >
            <span class="name" id="deck-picker-name" title={name}>{name}</span>
            {#if deck?.guard}
                <span class="guard" id="deck-picker-guard"><GuardMark group={deck} size={13}/></span>
            {/if}
            <span class="caret" aria-hidden="true"><IconChevronDown height="14" width="14"/></span>
        </button>
        <span class="sep" aria-hidden="true"><IconChevronRight height="14" width="14"/></span>
        <span class="page">{page}</span>
    </h1>

    {#if isSet && deck}
        {#if (deck.window_rules?.length ?? 0) + (deck.process_rules?.length ?? 0) > 0}
        <!-- 开关的文字就是此刻的状态：显示着 / 已隐藏；没绑定窗口时没什么可切换的 -->
        <span class="set-state">
            <ToggleSwitch
                    checked={!isSetHidden(deck.id)}
                    disabled={!app.status.running}
                    onLabel={t("sets.visible")}
                    offLabel={t("sets.hidden")}
                    ariaLabel={t("sets.toggleAria", {name})}
                    onchange={() => toggleSet(deck.id)}
            />
        </span>
        {/if}
    {:else if isActive}
        <span class="state"><IconCheck height="14" width="14"/>{t("home.active")}</span>
    {:else if deck}
        <button class="mini" onclick={activate}>{t("deck.activate")}</button>
    {/if}
</div>

<span id="deck-picker-label" hidden>{t(isSet ? "sets.pickerAria" : "deck.pickerAria")}</span>

<ListboxFlyout
        bind:this={listbox}
        bind:open
        bind:active
        anchor={trigger}
        {options}
        {selected}
        id="deck-picker"
        ariaLabel={t(isSet ? "sets.pickerAria" : "deck.pickerAria")}
        minWidth={200}
        onpick={pick}
/>

<style>
    /* 页头恒为一行；放不下时只截断工作区名 */
    .bar {
        display: flex;
        flex-wrap: nowrap;
        align-items: center;
        column-gap: 10px;
    }

    .back {
        flex: none;
        margin-right: -4px;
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
        min-width: 4em;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .page {
        flex: none;
        white-space: nowrap;
    }

    .guard {
        flex: none;
        display: inline-flex;
        margin-left: 4px;
    }

    .sep,
    .caret {
        flex: none;
        display: inline-flex;
        color: var(--text-2);
    }

    .state,
    .mini,
    .set-state {
        flex: none;
    }

    .state {
        display: inline-flex;
        align-items: center;
        gap: 4px;
        font-size: 12px;
        line-height: 16px;
        color: var(--accent);
        white-space: nowrap;
    }
</style>
