<script>
    // 全局配置：各工作区的默认值，分段与工作区层的三页一一对应。
    import InfoBar from "../fluent/InfoBar.svelte";
    import SegmentedControl from "../fluent/SegmentedControl.svelte";
    import HotkeysPanel from "../sections/Hotkeys.svelte";
    import HidePanel from "../sections/Hide.svelte";
    import PowerPanel from "../sections/Power.svelte";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {app} from "../../lib/stores/app.svelte.js";
    import {decks, globalScope} from "../../lib/stores/decks.svelte.js";
    import {provideOverrides} from "../../lib/stores/override.svelte.js";
    import {isRowOverridden} from "../../lib/domain/scope.js";
    import {formatField, overriddenBy} from "../../lib/domain/scopeView.js";
    import {GLOBAL_SECTIONS} from "../../lib/ui/nav.js";

    const scope = $derived(app.config.global_scope);
    const sections = $derived(GLOBAL_SECTIONS.map((id) => ({value: id, label: t(`tab.${id}`)})));

    // 每一行标出哪些工作区单独设置了它。
    provideOverrides({
        isOverridden: (fields) => decks().some((d) => isRowOverridden(d.overrides, fields)),
        overriddenBy: (fields) => overriddenBy(decks(), globalScope(), fields, t),
        globalValue: (fields) => formatField(fields[0], globalScope(), t),
    });
</script>

<div class="stack">
    <SegmentedControl
            ariaLabel={t("tab.globalScope")}
            bind:value={app.globalSection}
            controls="global-section"
            options={sections}
    />
    <InfoBar>{t("globalScope.notice")}</InfoBar>

    {#if scope}
        <div id="global-section" role="tabpanel" aria-label={t(`tab.${app.globalSection}`)}>
            {#if app.globalSection === "hide"}
                <HidePanel setting={scope}/>
            {:else if app.globalSection === "power"}
                <PowerPanel setting={scope}/>
            {:else}
                <HotkeysPanel setting={scope} bind:gestures={app.config.setting} level="global"/>
            {/if}
        </div>
    {/if}
</div>

<style>
    .stack {
        display: flex;
        flex-direction: column;
        gap: 16px;
    }
</style>
