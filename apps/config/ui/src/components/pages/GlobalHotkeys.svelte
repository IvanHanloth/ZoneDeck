<script>
    // 全局热键：不随工作区切换的那几个。
    // 隐藏/显示、鼠标触发、四角、空闲自动隐藏都是工作区级的，在工作区二级页里。
    import {onDestroy, onMount} from "svelte";
    import SettingsGroup from "../fluent/SettingsGroup.svelte";
    import HotkeyRecorder from "../widgets/HotkeyRecorder.svelte";
    import IconLayers from "~icons/lucide/layers";
    import IconCrosshair from "~icons/lucide/crosshair";
    import IconPower from "~icons/lucide/power";
    import IconAppWindow from "~icons/lucide/app-window";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {app} from "../../lib/stores/app.svelte.js";
import {resumeMonitoring, suspendMonitoring} from "../../lib/stores/core.svelte.js";

    // 录制期间暂停核心监控，与工作区热键页同一套做法。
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
    <SettingsGroup title={t("globalHotkeys.deckCard")}>
        <HotkeyRecorder
                bind:hook={app.config.hotkey.deck_cycle_hook}
                bind:intercept={app.config.hotkey.deck_cycle_intercept}
                bind:value={app.config.hotkey.deck_cycle_hotkey}
                description={t("hotkeys.deckCycleDesc")}
                icon={IconLayers}
                label={t("hotkeys.deckCycle")}
        />
        <HotkeyRecorder
                bind:hook={app.config.hotkey.capture_windows_hook}
                bind:intercept={app.config.hotkey.capture_windows_intercept}
                bind:value={app.config.hotkey.capture_windows_hotkey}
                description={t("hotkeys.captureWindowsDesc")}
                icon={IconCrosshair}
                label={t("hotkeys.captureWindows")}
        />
        <HotkeyRecorder
                bind:hook={app.config.hotkey.capture_deck_hook}
                bind:intercept={app.config.hotkey.capture_deck_intercept}
                bind:value={app.config.hotkey.capture_deck_hotkey}
                description={t("hotkeys.captureDeckDesc")}
                icon={IconLayers}
                label={t("hotkeys.captureDeck")}
        />
    </SettingsGroup>

    <SettingsGroup title={t("globalHotkeys.windowCard")}>
        <HotkeyRecorder
                bind:hook={app.config.hotkey.hide_foreground_hook}
                bind:intercept={app.config.hotkey.hide_foreground_intercept}
                bind:value={app.config.hotkey.hide_foreground_hotkey}
                description={t("hotkeys.hideForegroundDesc")}
                icon={IconAppWindow}
                label={t("hotkeys.hideForeground")}
        />
    </SettingsGroup>

    <SettingsGroup title={t("globalHotkeys.appCard")}>
        <HotkeyRecorder
                bind:hook={app.config.hotkey.close_hook}
                bind:intercept={app.config.hotkey.close_intercept}
                bind:value={app.config.hotkey.close_hotkey}
                description={t("globalHotkeys.appCardDesc")}
                icon={IconPower}
                label={t("hotkeys.closeApp")}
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
