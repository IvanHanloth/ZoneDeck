<script>
    // 全局配置：所有工作区的基准。工作区没单独覆盖的项都用它，
    // 因而改这里会即时影响所有「使用全局配置」的工作区。
    //
    // 复用工作区二级页那三块面板，只是把它们指向 config.global_scope。
    // 那个对象把工作区级的热键与设置摊平在一起，字段名与 config.hotkey /
    // config.setting 一一对应，所以同一套控件不必改就能用。
    import InfoBar from "../fluent/InfoBar.svelte";
    import HotkeysPanel from "../sections/Hotkeys.svelte";
    import HidePanel from "../sections/Hide.svelte";
    import PowerPanel from "../sections/Power.svelte";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {app} from "../../lib/stores/app.svelte.js";

    const scope = $derived(app.config.global_scope);
</script>

<div class="stack">
    <InfoBar>{t("globalScope.notice")}</InfoBar>

    {#if scope}
        <section>
            <h2 class="type-body-strong section-title">{t("tab.hotkeys")}</h2>
            <HotkeysPanel setting={scope} hotkey={scope}/>
        </section>

        <section>
            <h2 class="type-body-strong section-title">{t("tab.hide")}</h2>
            <HidePanel setting={scope}/>
        </section>

        <section>
            <h2 class="type-body-strong section-title">{t("tab.power")}</h2>
            <PowerPanel setting={scope}/>
        </section>
    {/if}
</div>

<style>
    .stack {
        display: flex;
        flex-direction: column;
        gap: 28px;
    }

    section {
        display: flex;
        flex-direction: column;
        gap: 12px;
    }

    .section-title {
        color: var(--text-2);
    }
</style>
