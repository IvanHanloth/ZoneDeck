<script>
    // 热键页：全局生效的键盘热键。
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
    import {hotkeyOwner} from "../../lib/domain/hotkey.js";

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
    <SettingsGroup title={t("globalHotkeys.hideCard")}>
        <HotkeyRecorder
                bind:hook={app.config.hotkey.hide_hook}
                bind:intercept={app.config.hotkey.hide_intercept}
                bind:value={app.config.hotkey.hide_hotkey}
                icon={IconRepeat}
                label={t("hotkeys.hideShow")}
                owner={hotkeyOwner("hide")}
        />
        <HotkeyRecorder
                bind:hook={app.config.hotkey.hide_only_hook}
                bind:intercept={app.config.hotkey.hide_only_intercept}
                bind:value={app.config.hotkey.hide_only_hotkey}
                icon={IconEyeOff}
                label={t("hotkeys.hideOnly")}
                owner={hotkeyOwner("hide_only")}
        />
        <HotkeyRecorder
                bind:hook={app.config.hotkey.show_only_hook}
                bind:intercept={app.config.hotkey.show_only_intercept}
                bind:value={app.config.hotkey.show_only_hotkey}
                icon={IconEye}
                label={t("hotkeys.showOnly")}
                owner={hotkeyOwner("show_only")}
        />
        <HotkeyRecorder
                bind:hook={app.config.hotkey.hide_foreground_hook}
                bind:intercept={app.config.hotkey.hide_foreground_intercept}
                bind:value={app.config.hotkey.hide_foreground_hotkey}
                description={t("hotkeys.hideForegroundDesc")}
                icon={IconAppWindow}
                label={t("hotkeys.hideForeground")}
                owner={hotkeyOwner("hide_foreground")}
        />
    </SettingsGroup>

    <SettingsGroup title={t("globalHotkeys.deckCard")}>
        <HotkeyRecorder
                bind:hook={app.config.hotkey.deck_cycle_hook}
                bind:intercept={app.config.hotkey.deck_cycle_intercept}
                bind:value={app.config.hotkey.deck_cycle_hotkey}
                description={t("hotkeys.deckCycleDesc")}
                icon={IconLayers}
                label={t("hotkeys.deckCycle")}
                owner={hotkeyOwner("deck_cycle")}
        />
        <HotkeyRecorder
                bind:hook={app.config.hotkey.capture_windows_hook}
                bind:intercept={app.config.hotkey.capture_windows_intercept}
                bind:value={app.config.hotkey.capture_windows_hotkey}
                description={t("hotkeys.captureWindowsDesc")}
                icon={IconCrosshair}
                label={t("hotkeys.captureWindows")}
                owner={hotkeyOwner("capture_windows")}
        />
        <HotkeyRecorder
                bind:hook={app.config.hotkey.capture_deck_hook}
                bind:intercept={app.config.hotkey.capture_deck_intercept}
                bind:value={app.config.hotkey.capture_deck_hotkey}
                description={t("hotkeys.captureDeckDesc")}
                icon={IconLayers}
                label={t("hotkeys.captureDeck")}
                owner={hotkeyOwner("capture_deck")}
        />
    </SettingsGroup>

    <SettingsGroup title={t("globalHotkeys.appCard")}>
        <HotkeyRecorder
                bind:hook={app.config.hotkey.close_hook}
                bind:intercept={app.config.hotkey.close_intercept}
                bind:value={app.config.hotkey.close_hotkey}
                icon={IconPower}
                label={t("hotkeys.closeApp")}
                owner={hotkeyOwner("close")}
        />
    </SettingsGroup>
</div>

<style>
    .stack {
        display: flex;
        flex-direction: column;
        gap: 24px;
    }
</style>
