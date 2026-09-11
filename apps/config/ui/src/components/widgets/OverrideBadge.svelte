<script>
    // 一项设置走的是工作区级还是全局配置。
    //
    // 走全局时不显示任何东西——绝大多数项都是这个状态，逐行标注只会变成噪声。
    // 只有被改成工作区级的那些才亮出来，并给一个还原入口。
    import IconUndo from "~icons/lucide/undo-2";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {useOverrides} from "../../lib/stores/override.svelte.js";

    let {field = ""} = $props();

    const api = useOverrides();
    const on = $derived(!!field && !!api && api.isOverridden(field));
</script>

{#if on}
    <button
            class="badge"
            title={t("override.revertTitle")}
            aria-label={t("override.revertTitle")}
            onclick={(e) => {
      e.stopPropagation();
      api.revert(field);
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
