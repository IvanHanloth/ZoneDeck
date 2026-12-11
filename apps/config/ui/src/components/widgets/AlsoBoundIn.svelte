<script>
    // 绑定页每条规则后面的小标签：这条规则还绑在哪些工作区或程序集上。
    // 同一个窗口可以同时属于工作区和程序集，标出来免得用户以为窗口丢了。
    import IconBlocks from "~icons/lucide/blocks";
    import IconEyeOff from "~icons/lucide/eye-off";
    import IconLayers from "~icons/lucide/layers";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {alsoBoundIn} from "../../lib/stores/decks.svelte.js";

    /** `kind` 为 "window" 或 "process"；`selfId` 为正在编辑的组。 */
    let {kind, rule, selfId} = $props();

    const MAX = 2;
    const groups = $derived(selfId ? alsoBoundIn(kind, rule, selfId) : []);

    function label(g) {
        if (g.kind === "set") return t(g.hidden ? "binding.alsoInSetHidden" : "binding.alsoInSet", {name: g.name});
        return t("binding.alsoInWorkspace", {name: g.name});
    }
</script>

{#if groups.length}
    <span class="also" title={groups.map(label).join("\n")}>
        {#each groups.slice(0, MAX) as g (g.id)}
            <span class="tag" class:hidden={g.hidden} aria-label={label(g)}>
                {#if g.hidden}
                    <IconEyeOff height="11" width="11"/>
                {:else if g.kind === "set"}
                    <IconBlocks height="11" width="11"/>
                {:else}
                    <IconLayers height="11" width="11"/>
                {/if}
                <span class="name" aria-hidden="true">{g.name}</span>
            </span>
        {/each}
        {#if groups.length > MAX}
            <span class="tag more">+{groups.length - MAX}</span>
        {/if}
    </span>
{/if}

<style>
    .also {
        flex: 0 1 auto;
        min-width: 0;
        display: inline-flex;
        gap: 4px;
        overflow: hidden;
    }

    .tag {
        flex: 0 1 auto;
        min-width: 0;
        display: inline-flex;
        align-items: center;
        gap: 3px;
        max-width: 9em;
        padding: 0 6px;
        border-radius: 999px;
        border: 1px solid var(--stroke);
        color: var(--text-2);
        font-size: 11px;
        line-height: 16px;
        white-space: nowrap;
    }

    .tag :global(svg) {
        flex: none;
    }

    .name {
        overflow: hidden;
        text-overflow: ellipsis;
    }

    /* 隐藏着的程序集：虚线框，提示这个窗口此刻不会出现 */
    .tag.hidden {
        border-style: dashed;
        border-color: var(--stroke-control-strong);
    }

    .more {
        flex: none;
    }

    /* 列表太窄时让给标题与进程名 */
    @container (max-width: 420px) {
        .also {
            display: none;
        }
    }
</style>
