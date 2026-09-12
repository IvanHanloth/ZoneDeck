<script>
    // 全局配置页的行标记：「N 个工作区单独设置」，点开列出各工作区的值，可逐个改回全局。
    import IconChevronDown from "~icons/lucide/chevron-down";
    import Flyout from "../fluent/Flyout.svelte";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {revertWithUndo, rowFocusTarget} from "../../lib/stores/override.svelte.js";

    /** `api` 为全局配置页提供的覆盖状态接口（见 provideOverrides）。 */
    let {api, fields = []} = $props();

    const list = $derived(fields.length > 0 ? api.overriddenBy(fields) : []);
    const label = $derived(t("override.byDecks", {n: list.length}));

    let root = $state(null);
    let trigger = $state(null);
    let open = $state(false);

    function revert(item, e) {
        // 焦点先挪到改回后还在的元素上：还剩别的工作区就回到按钮，否则交给行里的控件。
        (list.length > 1 ? trigger : rowFocusTarget(root))?.focus();
        revertWithUndo(item.deck, fields, {focus: e.detail === 0});
    }

    function onFocusOut(e) {
        if (e.relatedTarget && !root.contains(e.relatedTarget)) open = false;
    }
</script>

{#if list.length}
    <span bind:this={root} class="by" onfocusout={onFocusOut}>
        <button
                bind:this={trigger}
                class="override-pill pill"
                aria-haspopup="dialog"
                aria-expanded={open}
                onclick={() => (open = !open)}
        >
            {label}
            <IconChevronDown height="10" width="10"/>
        </button>
        <Flyout bind:open anchor={trigger} minWidth={220} role="dialog" ariaLabel={label}>
            <ul class="list">
                {#each list as item (item.deck.id)}
                    <li class="override-row item">
                        <span class="name">{item.name}</span>
                        <span class="value" title={item.value}>{item.value}</span>
                        <button class="revert" onclick={(e) => revert(item, e)}>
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
