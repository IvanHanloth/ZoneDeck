<script>
    // 行标题旁的「单独设置」标记：本行任一字段被覆盖时显示；`inside` 为收起的展开器里单独设置的子行数。
    // 全局配置页改用控件列里的 OverriddenBy，一行只挂一个计数，这里只在它没内容时补上子行数。
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {useOverrides} from "../../lib/stores/override.svelte.js";

    let {fields = [], inside = 0} = $props();

    const api = useOverrides();
    const byDecks = $derived(!!api?.overriddenBy && fields.length > 0 && api.overriddenBy(fields).length > 0);
    const on = $derived(!!api && !api.overriddenBy && fields.length > 0 && api.isOverridden(fields));
    const summary = $derived(t(on ? "override.insideMore" : "override.inside", {n: inside}));
</script>

{#if on}<span class="override-pill">{t("override.custom")}</span>{/if}
{#if inside && !byDecks}<span class="inside">{summary}</span>{/if}

<style>
    .inside {
        color: var(--accent);
        font-size: 12px;
        font-weight: 400;
        line-height: 16px;
        white-space: nowrap;
    }
</style>
