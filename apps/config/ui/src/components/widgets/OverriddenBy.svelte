<script>
    // 全局配置页的行标记：「N 个工作区单独设置」，点开列出各工作区的值，可逐个改回全局。
    // 排在控件列里，标题不受它的宽度影响。其他页面没有 overriddenBy，不显示。
    import IconChevronDown from "~icons/lucide/chevron-down";
    import Flyout from "../fluent/Flyout.svelte";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {revertWithUndo, rowFocusTarget, useOverrides} from "../../lib/stores/override.svelte.js";
    import {closeOnFocusOut} from "../../lib/ui/modal.js";

    let {fields = []} = $props();

    const api = useOverrides();
    const list = $derived(api?.overriddenBy && fields.length > 0 ? api.overriddenBy(fields) : []);
    // 标记要挤进控件列，显示用短写法，读屏名与弹层标题仍是完整那句。
    const label = $derived(t("override.byDecks", {n: list.length}));
    const short = $derived(t("override.byDecksShort", {n: list.length}));
    const globalValue = $derived(api?.globalValue ? t("override.globalValue", {value: api.globalValue(fields)}) : null);

    let root = $state(null);
    let trigger = $state(null);
    let open = $state(false);

    function revert(item, e) {
        // 焦点先挪到改回后还在的元素上：还剩别的工作区就回到按钮，否则交给行里的控件。
        (list.length > 1 ? trigger : rowFocusTarget(root))?.focus();
        revertWithUndo(item.deck, fields, {focus: e.detail === 0});
    }
</script>

{#if list.length}
    <span bind:this={root} class="by" onfocusout={closeOnFocusOut(() => (open = false))}>
        <button
                bind:this={trigger}
                class="override-pill pill"
                aria-haspopup="dialog"
                aria-expanded={open}
                aria-label={label}
                onclick={() => (open = !open)}
        >
            {short}
            <IconChevronDown height="10" width="10"/>
        </button>
        <Flyout bind:open anchor={trigger} minWidth={220} role="dialog" ariaLabel={label}>
            <ul class="list">
                {#each list as item (item.deck.id)}
                    <li class="override-row item">
                        <span class="name">{item.name}</span>
                        <span class="value" title={item.value}>{item.value}</span>
                        <button
                                class="revert"
                                aria-label={t("override.revertRow", {name: item.name})}
                                title={globalValue}
                                onclick={(e) => revert(item, e)}
                        >
                            {t("override.revertTitle")}
                        </button>
                    </li>
                {/each}
            </ul>
        </Flyout>
    </span>
{/if}

<style>
    .by {
        flex: none;
        display: inline-flex;
        font-weight: 400;
        pointer-events: auto;
    }

    .pill {
        display: inline-flex;
        align-items: center;
        gap: 4px;
        padding-inline-end: 6px;
        transition: background var(--dur-fast) var(--ease-standard);
    }

    .pill:hover,
    .pill[aria-expanded="true"] {
        background: var(--subtle-hover);
    }

    .pill:active {
        background: var(--subtle-pressed);
    }

    /* 弹层里的「改回全局」一直显示 */
    .list {
        display: flex;
        flex-direction: column;
        gap: 2px;
        margin: 0;
        padding: 0;
        list-style: none;
        color: var(--text);
        font-size: 13px;
        line-height: 18px;
        --override-reveal: 1;
    }

    .item {
        padding: 2px 2px 2px 8px;
    }
</style>
