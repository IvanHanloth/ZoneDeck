<script>
    // 把一行改回全局：所在行悬停或有焦点时显出，隐去时仍在 Tab 序列里。
    // 只显示图标，读屏名带上行名；全局配置页改用 OverriddenBy。
    import IconRotateCcw from "~icons/lucide/rotate-ccw";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {rowFocusTarget, useOverrides} from "../../lib/stores/override.svelte.js";

    let {fields = [], label = ""} = $props();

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
            class="revert icon"
            aria-label={label ? t("override.revertRow", {name: label}) : t("override.revertTitle")}
            title={t("override.globalValue", {value: api.globalValue(fields)})}
            onclick={revert}
    >
        <IconRotateCcw height="14" width="14"/>
    </button>
{/if}
