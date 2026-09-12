<script>
    // 把一行改回全局：所在行悬停或有焦点时显出，隐去时仍在 Tab 序列里。
    // 设置行里只放得下图标，读屏名与提示写全。全局配置页不显示它，那里在 OverriddenBy 里逐个工作区改回。
    import IconRotateCcw from "~icons/lucide/rotate-ccw";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {rowFocusTarget, useOverrides} from "../../lib/stores/override.svelte.js";

    let {fields = []} = $props();

    const api = useOverrides();
    const on = $derived(!!api?.revert && fields.length > 0 && api.isOverridden(fields));

    let root = $state(null);

    function revert(e) {
        // 按钮随即消失，焦点先交给行里的控件；键盘触发时再移到提示的「撤销」上。
        rowFocusTarget(root)?.focus();
        api.revert(fields, {focus: e.detail === 0});
    }
</script>

{#if on}
    <button
            bind:this={root}
            class="revert"
            aria-label={t("override.revertTitle")}
            title={t("override.revertTo", {value: api.globalValue(fields)})}
            onclick={revert}
    >
        <IconRotateCcw height="14" width="14"/>
    </button>
{/if}

<style>
    .revert {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        width: 28px;
        height: 28px;
        padding: 0;
    }
</style>
