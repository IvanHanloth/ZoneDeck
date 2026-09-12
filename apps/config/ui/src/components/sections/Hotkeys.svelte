<script>
  import { t } from "../../lib/stores/i18n.svelte.js";
  import { onDestroy, onMount } from "svelte";
  import SettingsGroup from "../fluent/SettingsGroup.svelte";
  import SettingsCard from "../fluent/SettingsCard.svelte";
  import SettingsExpander from "../fluent/SettingsExpander.svelte";
  import ToggleSwitch from "../fluent/ToggleSwitch.svelte";
  import TextBox from "../fluent/TextBox.svelte";
  import CornerPicker from "../widgets/CornerPicker.svelte";
  import MousePicker from "../widgets/MousePicker.svelte";
  import IconUndo from "~icons/lucide/undo-2";
  import IconTimer from "~icons/lucide/timer";
  import IconZap from "~icons/lucide/zap";
  import IconCornerUpLeft from "~icons/lucide/corner-up-left";
  import IconHourglass from "~icons/lucide/hourglass";
  import IconClock from "~icons/lucide/clock";
  import IconMouse from "~icons/lucide/mouse";
  import IconSquareDashed from "~icons/lucide/square-dashed";
  import IconSlidersHorizontal from "~icons/lucide/sliders-horizontal";
  import { MAX_MULTI_CLICK_MS, MIN_MULTI_CLICK_MS } from "../../lib/ui/pointer.js";
  import {
    clampInt,
    DEFAULT_AUTO_HIDE_TIME,
    DEFAULT_MULTI_CLICK_MS,
    MAX_AUTO_HIDE_TIME,
    MIN_AUTO_HIDE_TIME,
  } from "../../lib/ui/sanitize.js";
  import {goTab} from "../../lib/stores/app.svelte.js";
  import {resumeMonitoring, suspendMonitoring} from "../../lib/stores/core.svelte.js";

  /**
   * `setting` 为工作区级字段所在的对象：全局配置页传 global_scope，工作区页传摊开的生效配置。
   * `level` 为 "global" 时还要传 `gestures`（顶层 setting），手势定义只在那一层设置。
   */
  let {setting: s, gestures = $bindable(null), level = "deck"} = $props();
  const isGlobal = $derived(level === "global");
  // 全局配置页的开关只是各工作区的默认值，子项不随它置灰，同手势那两组。
  const idleTimeOff = $derived(!isGlobal && !s.auto_hide_enabled);

  // 数字输入框清空或越界时失焦归位。
  function fixMultiClickMs() {
    gestures.mouse.multi_click_ms = clampInt(
      gestures.mouse.multi_click_ms,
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

  // 鼠标进入手势设置区时暂停核心监控，离开时恢复。
  const REASON = { area: "hotkeys-panel" };
  const suspend = () => isGlobal && suspendMonitoring(REASON);
  const resume = () => resumeMonitoring(REASON);

  // 窗口失焦时恢复监控，此时不会触发 pointerleave。
  onMount(() => {
    window.addEventListener("blur", resume);
    return () => window.removeEventListener("blur", resume);
  });
  onDestroy(resume);

  // 展开态由 SettingsExpander 的 autoExpand 负责联动，这里只存状态。
  // 手势定义是全局配置页的主要内容，进来就摊开。
  let mouseOpen = $state(true);
  let cornerOpen = $state(true);
  let idleOpen = $state(false);
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="stack" onpointerenter={suspend} onpointerleave={resume}>
  <SettingsGroup>
    {#if isGlobal}
      <SettingsExpander
        field="mouse_enabled"
        bind:open={mouseOpen}
        autoExpand={s.mouse_enabled}
        icon={IconMouse}
        label={t("hotkeys.mouseEnabled")}
      >
        {#snippet control()}<ToggleSwitch bind:checked={s.mouse_enabled} />{/snippet}

        <div class="surface pad"><MousePicker bind:mouse={gestures.mouse} /></div>
        <SettingsCard
          variant="sub"
          icon={IconUndo}
          label={t("hotkeys.clickRestore")}
          description={t("hotkeys.clickRestoreDesc")}
        >
          {#snippet control()}
            <ToggleSwitch bind:checked={gestures.mouse.allow_click_restore} />
          {/snippet}
        </SettingsCard>
        <SettingsCard
          variant="sub"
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
              bind:value={gestures.mouse.multi_click_ms}
              onblur={fixMultiClickMs}
            />
          {/snippet}
        </SettingsCard>
      </SettingsExpander>

      <SettingsExpander
        field="corners_enabled"
        bind:open={cornerOpen}
        autoExpand={s.corners_enabled}
        icon={IconSquareDashed}
        label={t("hotkeys.cornersEnabled")}
      >
        {#snippet control()}<ToggleSwitch bind:checked={s.corners_enabled} />{/snippet}

        <div class="surface pad">
          <CornerPicker setting={gestures} ontoggle={(key) => (gestures[key] = !gestures[key])} />
        </div>
        <SettingsCard
          variant="sub"
          icon={IconZap}
          label={t("hotkeys.fastOnly")}
          description={t("hotkeys.fastOnlyDesc")}
        >
          {#snippet control()}<ToggleSwitch bind:checked={gestures.corner_fast_only} />{/snippet}
        </SettingsCard>
        <SettingsCard
          variant="sub"
          icon={IconCornerUpLeft}
          label={t("hotkeys.cornerRestore")}
          description={t("hotkeys.cornerRestoreDesc")}
        >
          {#snippet control()}<ToggleSwitch bind:checked={gestures.allow_move_restore} />{/snippet}
        </SettingsCard>
      </SettingsExpander>
    {:else}
      <SettingsCard field="mouse_enabled" icon={IconMouse} label={t("hotkeys.mouseEnabled")}>
        {#snippet control()}<ToggleSwitch bind:checked={s.mouse_enabled} />{/snippet}
      </SettingsCard>
      <SettingsCard field="corners_enabled" icon={IconSquareDashed} label={t("hotkeys.cornersEnabled")}>
        {#snippet control()}<ToggleSwitch bind:checked={s.corners_enabled} />{/snippet}
      </SettingsCard>
    {/if}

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
        disabled={idleTimeOff}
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
            disabled={idleTimeOff}
          />
        {/snippet}
      </SettingsCard>
    </SettingsExpander>
  </SettingsGroup>

  {#if !isGlobal}
    <button class="link" type="button" onclick={() => goTab("globalScope", {section: "hotkeys"})}>
      <IconSlidersHorizontal width="16" height="16" />
      <span class="label">{t("hotkeys.gesturesInGlobal")}</span>
    </button>
  {/if}
</div>

<style>
  .stack {
    display: flex;
    flex-direction: column;
    gap: 24px;
  }

  /* 左缘对齐设置行 */
  .link {
    align-self: flex-start;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 0 1px;
    color: var(--accent);
  }
  .link:hover .label {
    text-decoration: underline;
  }
  .link:active {
    color: var(--accent-pressed);
  }
</style>
