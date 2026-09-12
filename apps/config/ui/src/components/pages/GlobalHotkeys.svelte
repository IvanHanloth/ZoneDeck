<script>
    // 热键页：全局生效的键盘热键，按 GLOBAL_HOTKEYS 渲染，查重也用同一份清单。
    import {onDestroy, onMount} from "svelte";
    import SettingsGroup from "../fluent/SettingsGroup.svelte";
    import HotkeyRecorder from "../widgets/HotkeyRecorder.svelte";
    import IconRepeat from "~icons/lucide/repeat";
    import IconEyeOff from "~icons/lucide/eye-off";
    import IconEye from "~icons/lucide/eye";
    import IconAppWindow from "~icons/lucide/app-window";
    import IconLayers from "~icons/lucide/layers";
    import IconCrosshair from "~icons/lucide/crosshair";
    import IconPower from "~icons/lucide/power";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {app} from "../../lib/stores/app.svelte.js";
    import {resumeMonitoring, suspendMonitoring} from "../../lib/stores/core.svelte.js";
    import {GLOBAL_HOTKEYS, hotkeyOwner} from "../../lib/domain/hotkey.js";

    /** 各条热键的图标，键为配置字段前缀。 */
    const ICONS = {
        hide: IconRepeat,
        hide_only: IconEyeOff,
        show_only: IconEye,
        hide_foreground: IconAppWindow,
        deck_cycle: IconLayers,
        capture_windows: IconCrosshair,
        capture_deck: IconLayers,
        close: IconPower,
    };

    /** 按分组摊开，组与组内顺序都同 GLOBAL_HOTKEYS。 */
    const GROUPS = [...new Set(GLOBAL_HOTKEYS.map((h) => h.groupKey))].map((key) => ({
        key,
        items: GLOBAL_HOTKEYS.filter((h) => h.groupKey === key),
    }));

    const hotkey = $derived(app.config.hotkey);

    // 鼠标停在本页时暂停核心监控，录制热键时不会误触发。
    const REASON = {area: "global-hotkeys-panel"};

    onMount(() => {
        const onBlur = () => resumeMonitoring(REASON);
        window.addEventListener("blur", onBlur);
        return () => window.removeEventListener("blur", onBlur);
    });
    onDestroy(() => resumeMonitoring(REASON));
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
        class="stack"
        onpointerenter={() => suspendMonitoring(REASON)}
        onpointerleave={() => resumeMonitoring(REASON)}
>
    {#each GROUPS as group (group.key)}
        <SettingsGroup title={t(group.key)}>
            {#each group.items as item (item.field)}
                <HotkeyRecorder
                        bind:hook={
                            () => hotkey[`${item.field}_hook`],
                            (v) => (hotkey[`${item.field}_hook`] = v)
                        }
                        bind:intercept={
                            () => hotkey[`${item.field}_intercept`],
                            (v) => (hotkey[`${item.field}_intercept`] = v)
                        }
                        bind:value={
                            () => hotkey[`${item.field}_hotkey`],
                            (v) => (hotkey[`${item.field}_hotkey`] = v)
                        }
                        description={item.descKey ? t(item.descKey) : ""}
                        icon={ICONS[item.field]}
                        label={t(item.labelKey)}
                        owner={hotkeyOwner(item.field)}
                />
            {/each}
        </SettingsGroup>
    {/each}
</div>

<style>
    .stack {
        display: flex;
        flex-direction: column;
        gap: 24px;
    }
</style>
