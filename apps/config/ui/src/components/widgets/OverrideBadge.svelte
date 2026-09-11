<script>
    // 行的「单独设置」状态：本行任一字段被覆盖时显示标记，所在行悬停或有焦点时显出「改回全局」；
    // `inside` 为收起的展开器里单独设置的子行数。全局配置页换成 OverriddenBy，列出单独设置了本行的工作区。
    import OverriddenBy from "./OverriddenBy.svelte";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {rowFocusTarget, useOverrides} from "../../lib/stores/override.svelte.js";

    let {fields = [], inside = 0} = $props();

    const api = useOverrides();
    const on = $derived(!!api && fields.length > 0 && api.isOverridden(fields));
    const summary = $derived(t(on ? "override.insideMore" : "override.inside", {n: inside}));

    let root = $state(null);

    function revert(e) {
        // 按钮随即消失，焦点先交给行里的控件；键盘触发时再移到提示的「撤销」上。
        rowFocusTarget(root)?.focus();
        api.revert(fields, {focus: e.detail === 0});
    }
</script>

{#snippet note()}
    {#if inside}<span class="inside">{summary}</span>{/if}
{/snippet}

{#if api?.overriddenBy}
    <OverriddenBy {api} {fields}/>
    {@render note()}
{:else if on}
    <span bind:this={root} class="override">
        <span class="badge">{t("override.custom")}</span>
        {@render note()}
        <button
                class="revert"
                title={t("override.globalValue", {value: api.globalValue(fields)})}
                onclick={revert}
        >
            {t("override.revertTitle")}
        </button>
    </span>
{:else}
    {@render note()}
{/if}

<style>
    /* 「改回全局」始终占位、只切换可见，悬停时整行不跳动；排不下时整组换行 */
    .override {
        flex: 0 1 auto;
        min-width: 0;
        display: inline-flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 4px 6px;
        font-weight: 400;
    }

    .badge {
        padding: 0 7px;
        border: 1px solid var(--accent);
        border-radius: 999px;
        color: var(--accent);
        font-size: 11px;
        line-height: 16px;
        white-space: nowrap;
    }

    .inside {
        color: var(--accent);
        font-size: 12px;
        font-weight: 400;
        line-height: 16px;
        white-space: nowrap;
    }

    /* 所在行把 --override-reveal 设为 1 时显出；隐去时仍在 Tab 序列里 */
    .revert {
        padding: 0 6px;
        border-radius: var(--r-control);
        opacity: var(--override-reveal, 0);
        color: var(--accent);
        font-size: 12px;
        line-height: 18px;
        white-space: nowrap;
        pointer-events: auto;
        transition:
            opacity var(--dur-fast) var(--ease-standard),
            background var(--dur-fast) var(--ease-standard);
    }

    .revert:hover {
        background: var(--subtle-hover);
    }

    .revert:active {
        background: var(--subtle-pressed);
    }
</style>
