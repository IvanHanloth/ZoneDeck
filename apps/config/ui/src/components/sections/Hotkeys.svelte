<script>
  import { t } from "../../lib/stores/i18n.svelte.js";
  import { onDestroy, onMount } from "svelte";
  import SettingsGroup from "../fluent/SettingsGroup.svelte";
  import SettingsCard from "../fluent/SettingsCard.svelte";
  import SettingsExpander from "../fluent/SettingsExpander.svelte";
  import ToggleSwitch from "../fluent/ToggleSwitch.svelte";
  import TextBox from "../fluent/TextBox.svelte";
  import CornerPicker from "../widgets/CornerPicker.svelte";
  import HotkeyRecorder from "../widgets/HotkeyRecorder.svelte";
  import MousePicker from "../widgets/MousePicker.svelte";
  import IconRepeat from "~icons/lucide/repeat";
  import IconLayers from "~icons/lucide/layers";
  import IconEyeOff from "~icons/lucide/eye-off";
  import IconEye from "~icons/lucide/eye";
  import IconUndo from "~icons/lucide/undo-2";
  import IconTimer from "~icons/lucide/timer";
  import IconZap from "~icons/lucide/zap";
  import IconCornerUpLeft from "~icons/lucide/corner-up-left";
  import IconHourglass from "~icons/lucide/hourglass";
  import IconClock from "~icons/lucide/clock";
  import { MAX_MULTI_CLICK_MS, MIN_MULTI_CLICK_MS } from "../../lib/ui/pointer.js";
  import {
    clampInt,
    DEFAULT_AUTO_HIDE_TIME,
    DEFAULT_MULTI_CLICK_MS,
    MAX_AUTO_HIDE_TIME,
    MIN_AUTO_HIDE_TIME,
  } from "../../lib/ui/sanitize.js";
  import {app} from "../../lib/stores/app.svelte.js";
import {resumeMonitoring, suspendMonitoring} from "../../lib/stores/core.svelte.js";

  // 默认值为空时编辑当前生效的配置；「默认配置」页会传入 config.default_scope，
  // 那是个把热键与设置摊平在一起的对象，同一套控件因而能直接复用。
  // deck 只有工作区二级页会传，用来编辑它自己的直达热键（不是工作区级配置）。
  let {setting = null, hotkey = null, deck = null} = $props();

  const s = $derived(setting ?? app.config.setting);
  const hk = $derived(hotkey ?? app.config.hotkey);

  // 数字输入框清空或越界时失焦归位。
  function fixMultiClickMs() {
    s.mouse.multi_click_ms = clampInt(
      s.mouse.multi_click_ms,
      MIN_MULTI_CLICK_MS,
      MAX_MULTI_CLICK_MS,
      DEFAULT_MULTI_CLICK_MS,
    );
  }
  function fixAutoHideTime() {
    s.auto_hide_time = clampInt(
      s.auto_hide_time,
      MIN_AUTO_HIDE_TIME,
      MAX_AUTO_HIDE_TIME,
      DEFAULT_AUTO_HIDE_TIME,
    );
  }

  // 鼠标进入本页设置区时暂停核心监控，离开时恢复。
  const REASON = { area: "hotkeys-panel" };

  // 窗口失焦时恢复监控，此时不会触发 pointerleave。
  onMount(() => {
    const onBlur = () => resumeMonitoring(REASON);
    window.addEventListener("blur", onBlur);
    return () => window.removeEventListener("blur", onBlur);
  });
  onDestroy(() => resumeMonitoring(REASON));

  // 展开态由 SettingsExpander 的 autoExpand 负责联动，这里只存状态。
  let idleOpen = $state(false);
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="stack"
  onpointerenter={() => suspendMonitoring(REASON)}
  onpointerleave={() => resumeMonitoring(REASON)}
>
  {#if deck}
    <SettingsGroup title={t("hotkeys.deckCard")}>
      <HotkeyRecorder
        icon={IconLayers}
        label={t("home.deckHotkey")}
        description={t("home.deckHotkeyDesc")}
        bind:value={deck.hotkey}
        switches={false}
      />
    </SettingsGroup>
  {/if}

  <SettingsGroup title={t("hotkeys.keyboardCard")}>
    <HotkeyRecorder
            bind:hook={hk.hide_hook}
      icon={IconRepeat}
      label={t("hotkeys.hideShow")}
            bind:intercept={hk.hide_intercept}
            bind:value={hk.hide_hotkey}
            field="hide_hotkey"
    />
    <HotkeyRecorder
            bind:hook={hk.hide_only_hook}
      icon={IconEyeOff}
      label={t("hotkeys.hideOnly")}
            bind:intercept={hk.hide_only_intercept}
            bind:value={hk.hide_only_hotkey}
            field="hide_only_hotkey"
    />
    <HotkeyRecorder
            bind:hook={hk.show_only_hook}
      icon={IconEye}
      label={t("hotkeys.showOnly")}
            bind:intercept={hk.show_only_intercept}
            bind:value={hk.show_only_hotkey}
            field="show_only_hotkey"
    />
  </SettingsGroup>

  <SettingsGroup title={t("hotkeys.mouseCard")}>
    <div class="surface pad"><MousePicker bind:mouse={s.mouse} /></div>
      <SettingsCard
              description={t("hotkeys.clickRestoreDesc")}
              field="mouse"
              icon={IconUndo}
              label={t("hotkeys.clickRestore")}
      >
      {#snippet control()}<ToggleSwitch bind:checked={s.mouse.allow_click_restore} />{/snippet}
    </SettingsCard>
    <SettingsCard
            field="mouse"
      icon={IconTimer}
      label={t("hotkeys.multiClickWindow")}
      description={t("hotkeys.multiClickWindowDesc")}
    >
      {#snippet control()}
        <TextBox
          type="number"
          width="130px"
          min={MIN_MULTI_CLICK_MS}
          max={MAX_MULTI_CLICK_MS}
          step={50}
          suffix={t("hotkeys.milliseconds")}
          ariaLabel={t("hotkeys.multiClickWindowAria")}
          bind:value={s.mouse.multi_click_ms}
          onblur={fixMultiClickMs}
        />
      {/snippet}
    </SettingsCard>
  </SettingsGroup>

  <SettingsGroup title={t("hotkeys.cornerCard")}>
    <div class="surface pad"><CornerPicker setting={s} ontoggle={(key) => (s[key] = !s[key])} /></div>
      <SettingsCard
              description={t("hotkeys.fastOnlyDesc")}
              field="corner_fast_only"
              icon={IconZap}
              label={t("hotkeys.fastOnly")}
      >
      {#snippet control()}<ToggleSwitch bind:checked={s.corner_fast_only} />{/snippet}
    </SettingsCard>
    <SettingsCard
            field="allow_move_restore"
      icon={IconCornerUpLeft}
      label={t("hotkeys.cornerRestore")}
      description={t("hotkeys.cornerRestoreDesc")}
    >
      {#snippet control()}<ToggleSwitch bind:checked={s.allow_move_restore} />{/snippet}
    </SettingsCard>
  </SettingsGroup>

  <SettingsGroup title={t("hotkeys.idleCard")}>
    <SettingsExpander
            field="auto_hide_enabled"
      bind:open={idleOpen}
      autoExpand={s.auto_hide_enabled}
      icon={IconHourglass}
      label={t("hotkeys.autoHide")}
      description={t("hotkeys.autoHideDesc")}
    >
      {#snippet control()}<ToggleSwitch bind:checked={s.auto_hide_enabled} />{/snippet}

      <SettingsCard
              field="auto_hide_time"
        variant="sub"
        icon={IconClock}
        label={t("hotkeys.idleTime")}
        description={t("hotkeys.idleTimeDesc")}
        disabled={!s.auto_hide_enabled}
      >
        {#snippet control()}
          <TextBox
            type="number"
            width="120px"
            min={MIN_AUTO_HIDE_TIME}
            max={MAX_AUTO_HIDE_TIME}
            suffix={t("hotkeys.minutes")}
            ariaLabel={t("hotkeys.idleTime")}
            bind:value={s.auto_hide_time}
            onblur={fixAutoHideTime}
            disabled={!s.auto_hide_enabled}
          />
        {/snippet}
      </SettingsCard>
    </SettingsExpander>
  </SettingsGroup>
</div>

<style>
  .stack {
    display: flex;
    flex-direction: column;
    gap: 24px;
  }
</style>
