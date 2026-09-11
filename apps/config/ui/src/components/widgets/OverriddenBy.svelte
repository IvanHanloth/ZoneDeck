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

    // 按 Esc 收起时焦点还在列表里，交还给按钮。
    $effect.pre(() => {
        if (!open && root?.contains(document.activeElement) && document.activeElement !== trigger) {
            trigger?.focus();
        }
    });
</script>

{#if list.length}
    <span bind:this={root} class="by" onfocusout={onFocusOut}>
        <button
                bind:this={trigger}
                class="pill"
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
                    <li class="item">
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
        padding: 0 6px 0 7px;
        border: 1px solid var(--accent);
        border-radius: 999px;
        color: var(--accent);
        font-size: 11px;
        line-height: 16px;
        white-space: nowrap;
        transition: background var(--dur-fast) var(--ease-standard);
    }

    .pill:hover,
    .pill[aria-expanded="true"] {
        background: var(--subtle-hover);
    }

    .pill:active {
        background: var(--subtle-pressed);
    }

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
    }

    .item {
        display: grid;
        grid-template-columns: minmax(0, 1fr) auto auto;
        align-items: center;
        gap: 12px;
        min-height: 32px;
        padding: 2px 2px 2px 8px;
    }

    .name {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .value {
        max-width: 16em;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        color: var(--text-2);
        font-size: 12px;
    }

    .revert {
        padding: 3px 8px;
        border-radius: var(--r-control);
        color: var(--accent);
        font-size: 12px;
        white-space: nowrap;
        transition: background var(--dur-fast) var(--ease-standard);
    }

    .revert:hover {
        background: var(--subtle-hover);
    }

    .revert:active {
        background: var(--subtle-pressed);
    }
</style>
