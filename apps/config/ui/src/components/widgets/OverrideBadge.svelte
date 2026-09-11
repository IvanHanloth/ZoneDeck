<script>
    // 「单独设置」标记：本行任一字段被覆盖时显示，点击整行改回全局。
    import IconUndo from "~icons/lucide/undo-2";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {useOverrides} from "../../lib/stores/override.svelte.js";

    /** 本行的字段。 */
    let {fields = []} = $props();

    const api = useOverrides();
    const on = $derived(!!api && fields.length > 0 && api.isOverridden(fields));
</script>

{#if on}
    <button
            class="badge"
            title={t("override.revertTitle")}
            aria-label={t("override.revertTitle")}
            onclick={(e) => {
      e.stopPropagation();
      api.revert(fields);
    }}
    >
        {t("override.deckLevel")}
        <IconUndo width="11" height="11"/>
    </button>
{/if}

<style>
    .badge {
        flex: none;
        display: inline-flex;
        align-items: center;
        gap: 4px;
        padding: 1px 7px;
        border-radius: 999px;
        border: 1px solid var(--accent);
        color: var(--accent);
        font-size: 11px;
        font-weight: 400;
        line-height: 16px;
        white-space: nowrap;
        transition: background var(--dur-fast) var(--ease-standard);
    }

    .badge:hover {
        background: var(--subtle-hover);
    }

    .badge:active {
        background: var(--subtle-pressed);
    }
</style>
