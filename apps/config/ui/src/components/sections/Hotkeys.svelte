<script>
  import { t } from "../../lib/stores/i18n.svelte.js";
  import { onDestroy, onMount } from "svelte";
  import SettingsGroup from "../fluent/SettingsGroup.svelte";
  import SettingsCard from "../fluent/SettingsCard.svelte";
  import SettingsExpander from "../fluent/SettingsExpander.svelte";
  import ToggleSwitch from "../fluent/ToggleSwitch.svelte";
  import TextBox from "../fluent/TextBox.svelte";
  import InfoBar from "../fluent/InfoBar.svelte";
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
  import { MAX_MULTI_CLICK_MS, MIN_MULTI_CLICK_MS } from "../../lib/ui/pointer.js";
  import { CORNER_KEYS } from "../../lib/domain/gestures.js";
  import {
    clampInt,
    DEFAULT_AUTO_HIDE_TIME,
    DEFAULT_MULTI_CLICK_MS,
    MAX_AUTO_HIDE_TIME,
    MIN_AUTO_HIDE_TIME,
  } from "../../lib/ui/sanitize.js";
  import { app } from "../../lib/stores/app.svelte.js";
  import { resumeMonitoring, suspendMonitoring } from "../../lib/stores/core.svelte.js";

  /**
   * `setting` 为手势绑定所在的对象：全局配置页传 global_scope，工作区与窗口组页传摊开的生效配置。
   * `level`："global" | "deck"（工作区）| "set"（窗口组）。
   * 绑定（哪颗键、哪个角、空闲隐藏）三层都能设；机制（连击判定、按键恢复、仅快速移动、角落恢复）
   * 只在全局配置页设置，存在顶层 setting 上。
   */
  let { setting: s, level = "deck" } = $props();
  const isGlobal = $derived(level === "global");
  const isSet = $derived(level === "set");
  /** 全局的手势机制。 */
  const m = $derived(app.config?.setting);

  // 全局配置页的开关只是各工作区的默认值，子项不随它置灰。
  const idleTimeOff = $derived(!isGlobal && !s.auto_hide_enabled);

  /** 两行各由哪些字段组成，与 scopeView 的分行一致：开关与它管着的绑定算一行。 */
  const MOUSE_ROW = ["mouse_enabled", "mouse"];
  const CORNER_ROW = ["corners_enabled", ...CORNER_KEYS];

  /** 四角演示要用到的绑定与全局机制。 */
  const cornerDemo = $derived({
    ...Object.fromEntries(CORNER_KEYS.map((k) => [k, !!s[k]])),
    allow_move_restore: !!m?.allow_move_restore,
    corner_fast_only: m?.corner_fast_only ?? true,
  });

  // 数字输入框清空或越界时失焦归位。
  function fixMultiClickMs() {
    m.multi_click_ms = clampInt(
      m.multi_click_ms,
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

  // 只有指针在鼠标按键选择区里时暂停核心监控，离开即恢复：在那里点选按键不该触发隐藏。
  // 本页其余部分（四角、空闲、开关）不暂停，录制修饰键时由 ModifierRecorder 自己暂停。
  const REASON = { area: "hotkeys-panel" };
  const suspend = () => suspendMonitoring(REASON);
  const resume = () => resumeMonitoring(REASON);

  // 窗口失焦时恢复监控，此时不会触发 pointerleave。
  onMount(() => {
    window.addEventListener("blur", resume);
    return () => window.removeEventListener("blur", resume);
  });
  onDestroy(resume);

  // 折叠时选择区被卸载，收不到 pointerleave，在这里补一次恢复。
  $effect(() => {
    if (!mouseOpen) resume();
  });

  // 展开态由 SettingsExpander 的 autoExpand 负责联动，这里只存状态。
  // 按键与四角的绑定是这一页的主要内容，进来就摊开。
  let mouseOpen = $state(true);
  let cornerOpen = $state(true);
  let idleOpen = $state(false);
</script>

<div class="stack">
  {#if isSet}
    <InfoBar>{t("hotkeys.setNotice")}</InfoBar>
  {/if}

  <SettingsGroup>
    <SettingsExpander
      fields={MOUSE_ROW}
      bind:open={mouseOpen}
      autoExpand={s.mouse_enabled}
      icon={IconMouse}
      label={t("hotkeys.mouseEnabled")}
    >
      {#snippet control()}<ToggleSwitch bind:checked={s.mouse_enabled} />{/snippet}

      {#if s.mouse}
        <!-- 指针在按键选择区里时暂停监控，点选按键不会误触发隐藏；其余区域不暂停。 -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="pane" onpointerenter={suspend} onpointerleave={resume}>
          <MousePicker bind:mouse={s.mouse} />
        </div>
      {/if}
      {#if isGlobal && m}
        <SettingsCard
          variant="sub"
          icon={IconUndo}
          label={t("hotkeys.clickRestore")}
          description={t("hotkeys.clickRestoreDesc")}
        >
          {#snippet control()}
            <ToggleSwitch bind:checked={m.allow_click_restore} />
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
              bind:value={m.multi_click_ms}
              onblur={fixMultiClickMs}
            />
          {/snippet}
        </SettingsCard>
      {/if}
    </SettingsExpander>

    <SettingsExpander
      fields={CORNER_ROW}
      bind:open={cornerOpen}
      autoExpand={s.corners_enabled}
      icon={IconSquareDashed}
      label={t("hotkeys.cornersEnabled")}
    >
      {#snippet control()}<ToggleSwitch bind:checked={s.corners_enabled} />{/snippet}

      <div class="pane">
        <CornerPicker setting={cornerDemo} ontoggle={(key) => (s[key] = !s[key])} />
      </div>
      {#if isGlobal && m}
        <SettingsCard
          variant="sub"
          icon={IconZap}
          label={t("hotkeys.fastOnly")}
          description={t("hotkeys.fastOnlyDesc")}
        >
          {#snippet control()}<ToggleSwitch bind:checked={m.corner_fast_only} />{/snippet}
        </SettingsCard>
        <SettingsCard
          variant="sub"
          icon={IconCornerUpLeft}
          label={t("hotkeys.cornerRestore")}
          description={t("hotkeys.cornerRestoreDesc")}
        >
          {#snippet control()}<ToggleSwitch bind:checked={m.allow_move_restore} />{/snippet}
        </SettingsCard>
      {/if}
    </SettingsExpander>

    <SettingsExpander
      field="auto_hide_enabled"
      bind:open={idleOpen}
      autoExpand={s.auto_hide_enabled}
      icon={IconHourglass}
      label={t("hotkeys.autoHide")}
      description={t(isSet ? "hotkeys.autoHideSetDesc" : "hotkeys.autoHideDesc")}
    >
      {#snippet control()}<ToggleSwitch bind:checked={s.auto_hide_enabled} />{/snippet}

      <SettingsCard
        field="auto_hide_time"
        variant="sub"
        icon={IconClock}
        label={t("hotkeys.idleTime")}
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
</div>

<style>
  .stack {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  /* 示意图与按键列表直接铺在展开区上，同 Win11 设置里展开项的正文：
     左缘对齐标题，与下面的子行之间只靠子行自带的分隔线隔开，不再套卡片。
     叠写 .pane 压过展开区给非卡片内容的默认外边距。 */
  .stack .pane.pane {
    margin: 16px var(--sub-pad-end) 16px var(--sub-pad-start);
  }

  @media (max-width: 560px) {
    .stack .pane.pane {
      margin: 12px 16px;
    }
  }
</style>
