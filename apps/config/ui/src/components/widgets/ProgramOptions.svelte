<script>
    // 整个程序绑上时的匹配细节：同名程序在别的目录也算不算、无标题 / 后台窗口算不算。
    // 大多数人用不着，收在行尾一个小按钮里；放宽了匹配范围时按钮点亮。
    // 按路径还是按文件名不算：旧版本建的规则都按路径，不该个个亮着。
    import IconSliders from "~icons/lucide/sliders-horizontal";
    import CheckBox from "../fluent/CheckBox.svelte";
    import Flyout from "../fluent/Flyout.svelte";
    import {t} from "../../lib/stores/i18n.svelte.js";

    let {rule} = $props();

    let open = $state(false);
    let trigger = $state(null);
    // 没记下路径的规则只能按文件名认
    const pathless = $derived(!rule.path);
    const changed = $derived(rule.include_untitled || rule.include_background);
</script>

<button
        aria-expanded={open}
        aria-haspopup="true"
        aria-label={t("binding.programOptions")}
        bind:this={trigger}
        class="mini icon"
        class:active={changed}
        onclick={(e) => {
        e.preventDefault();
        open = !open;
    }}
        title={t("binding.programOptions")}
>
    <IconSliders height="13" width="13"/>
</button>

<Flyout align="end" anchor={trigger} ariaLabel={t("binding.programOptions")} bind:open minWidth={260}>
    <div class="opts">
        <div class="opt">
            <CheckBox block bind:checked={rule.by_name} disabled={pathless} label={t("binding.anyDirectory")}/>
        </div>
        {#if !rule.by_name}
            <p class="path" title={rule.path}>{rule.path}</p>
        {/if}
        <div class="opt">
            <CheckBox block bind:checked={rule.include_untitled} label={t("scope.matchUntitled")}/>
        </div>
        <div class="opt">
            <CheckBox block bind:checked={rule.include_background} label={t("scope.matchBackground")}/>
        </div>
    </div>
</Flyout>

<style>
    .opts {
        display: flex;
        flex-direction: column;
        gap: 2px;
    }

    .opt {
        display: flex;
        padding: 7px 10px;
        border-radius: var(--r-control);
        font-size: 12px;
    }

    .opt:hover {
        background: var(--subtle-hover);
    }

    .path {
        margin: -2px 10px 4px 36px;
        color: var(--text-2);
        font-size: 11px;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        direction: rtl;
        text-align: left;
    }
</style>
