<script>
    // 行的「单独设置」标记：本行任一字段被覆盖时显示；`inside` 为收起的展开器里单独设置的子行数。
    // 全局配置页换成 OverriddenBy，列出单独设置了本行的工作区；改回全局的按钮见 OverrideRevert。
    import OverriddenBy from "./OverriddenBy.svelte";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {useOverrides} from "../../lib/stores/override.svelte.js";

    let {fields = [], inside = 0} = $props();

    const api = useOverrides();
    const on = $derived(!!api && fields.length > 0 && api.isOverridden(fields));
    const summary = $derived(t(on ? "override.insideMore" : "override.inside", {n: inside}));
</script>

{#if api?.overriddenBy}
    <OverriddenBy {api} {fields}/>
{:else if on}
    <span class="override-pill">{t("override.custom")}</span>
{/if}
{#if inside}<span class="inside">{summary}</span>{/if}

<style>
    .inside {
        color: var(--accent);
        font-size: 12px;
        font-weight: 400;
        line-height: 16px;
        white-space: nowrap;
    }
</style>
