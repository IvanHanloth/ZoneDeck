<script>
  // 新手引导第 2 步「试一试」：真按一次隐藏热键，看刚才选的窗口被收起、再恢复。
  // 在这一步里每 500 ms 回读一次核心状态，按 hidden 的变化推进阶段；
  // 这一步从不挂起监控，热键必须真的生效（录新热键时由录制器自己暂停）。
  import {untrack} from "svelte";
  import IconAppWindow from "~icons/lucide/app-window";
  import IconBoxes from "~icons/lucide/boxes";
  import IconCircleAlert from "~icons/lucide/circle-alert";
  import IconCircleCheck from "~icons/lucide/circle-check";
  import IconKeyboard from "~icons/lucide/keyboard";
  import IconMouse from "~icons/lucide/mouse";
  import IconPlay from "~icons/lucide/play";
  import IconRegex from "~icons/lucide/regex";
  import StepFrame from "../StepFrame.svelte";
  import HotkeyRecorder from "../../widgets/HotkeyRecorder.svelte";
  import {back, markTried, next} from "../../../lib/stores/onboarding.svelte.js";
  import {t} from "../../../lib/stores/i18n.svelte.js";
  import {app} from "../../../lib/stores/app.svelte.js";
  import {refreshStatus, startCore} from "../../../lib/stores/core.svelte.js";
  import {activeDeckId, deckById, deckRules} from "../../../lib/stores/decks.svelte.js";
  import {comboParts, keyLabel} from "../../../lib/stores/keylabels.svelte.js";
  import {loadIcons} from "../../../lib/stores/windows.svelte.js";
  import {hotkeyOwner} from "../../../lib/domain/hotkey.js";
  import {
    HIDDEN,
    POLL_MS,
    RESTORED,
    STUCK_AFTER_MS,
    WAITING,
    boundChips,
    middleDoubleClick,
    nextPhase,
    selfHideNotice,
  } from "../../../lib/domain/onboardingTry.js";

  const hotkey = $derived(app.config?.hotkey ?? {});
  const setting = $derived(app.config?.setting ?? {});
  const keys = $derived(comboParts(hotkey.hide_hotkey));
  const combo = $derived(keys.map(keyLabel).join(" + "));
  const hasHotkey = $derived(keys.length > 0);

  const rules = $derived(deckRules(deckById(activeDeckId())));
  const chips = $derived(boundChips(rules));
  const coreDown = $derived(app.status?.running === false);
  const showMouse = $derived(middleDoubleClick(setting));

  /** 按下热键会连引导窗口一起藏：先说清楚怎么叫回来。 */
  const selfNotice = $derived(selfHideNotice(setting));

  let phase = $state(WAITING);
  let stuck = $state(false);
  let changing = $state(false);

  // 这一步开着就快一点回读核心状态，按下热键后半秒内就能看到变化。
  // 引导窗口默认跟着一起藏，看不见时也得照样回读：漏掉「已藏起」，回来就认不出恢复成功。
  $effect(() => {
    refreshStatus();
    const timer = setInterval(() => {
      refreshStatus();
    }, POLL_MS);
    return () => clearInterval(timer);
  });

  // 核心回报的隐藏状态推进阶段。
  $effect(() => {
    const hidden = !!app.status?.hidden;
    const reached = nextPhase(untrack(() => phase), hidden);
    phase = reached;
    markTried(reached);
  });

  // 换了热键就从头再等。
  $effect(() => {
    void hotkey.hide_hotkey;
    untrack(() => {
      if (phase === RESTORED) phase = WAITING;
    });
  });

  // 等了 10 秒还没藏起，提示换个热键。
  $effect(() => {
    stuck = false;
    if (phase !== WAITING || !hasHotkey || coreDown) return;
    void hotkey.hide_hotkey;
    const timer = setTimeout(() => (stuck = true), STUCK_AFTER_MS);
    return () => clearTimeout(timer);
  });

  // 规则里的程序图标。
  $effect(() => {
    loadIcons([...rules.windows, ...rules.processes]).catch(() => {});
  });

  const chipTitle = (chip) =>
    chip.kind === "program"
      ? t("onboarding.try.chipProgram", {name: chip.label})
      : chip.kind === "pattern"
        ? t("onboarding.try.chipPattern", {name: chip.label})
        : t("onboarding.try.chipWindow", {name: chip.label});
</script>

{#snippet chipTag()}
  {#if phase === HIDDEN}
    <span class="tag">{t("onboarding.try.tagHidden")}</span>
  {:else if phase === RESTORED}
    <span class="tag back">{t("onboarding.try.tagBack")}</span>
  {/if}
{/snippet}

<StepFrame
  title={hasHotkey ? t("onboarding.try.title", {hotkey: combo}) : t("onboarding.try.titleNoHotkey")}
  lead={hasHotkey ? t("onboarding.try.lead", {hotkey: combo}) : t("onboarding.try.leadNoHotkey")}
>
  <section class="ob-card try" class:pressed={phase === HIDDEN} class:done={phase === RESTORED}>
    <div class="main">
      {#if hasHotkey}
        <div class="caps" role="img" aria-label={t("onboarding.try.keysAria", {hotkey: combo})}>
          {#each keys as k, i (i)}
            {#if i > 0}<span class="plus" aria-hidden="true">+</span>{/if}
            <kbd class="cap" class:wide={keyLabel(k).length > 2}>{keyLabel(k)}</kbd>
          {/each}
        </div>
      {/if}

      <p class="status" class:ok={phase === RESTORED} aria-live="polite">
        {#if coreDown}
          <span class="warn" aria-hidden="true"><IconCircleAlert width="18" height="18" /></span>
          <span>{t("onboarding.try.coreStoppedHint")}</span>
        {:else if !hasHotkey}
          <span>{t("recorder.notSet")}</span>
        {:else if phase === WAITING}
          <span class="pulse" aria-hidden="true"></span>
          <span>{t("onboarding.try.waiting", {hotkey: combo})}</span>
        {:else if phase === HIDDEN}
          <span>
            {setting.mute_after_hide
              ? t("onboarding.try.hiddenMuted", {hotkey: combo})
              : t("onboarding.try.hidden", {hotkey: combo})}
          </span>
        {:else}
          <IconCircleCheck width="18" height="18" aria-hidden="true" />
          <span>{t("onboarding.try.restored")}</span>
        {/if}
      </p>

      {#if selfNotice && hasHotkey && !coreDown && phase === WAITING}
        <p class="self-notice">{t(selfNotice, {hotkey: combo})}</p>
      {/if}

      {#if coreDown}
        <button type="button" class="ob-btn secondary start" onclick={() => startCore(false)}>
          <IconPlay width="14" height="14" aria-hidden="true" />
          {t("status.startCore")}
        </button>
      {:else if stuck}
        <p class="stuck">{t("onboarding.try.stuck")}</p>
      {/if}

      <div class="chips">
        {#if chips.shown.length === 0 && !setting.hide_config_after_hide}
          <span class="list-label">{t("onboarding.try.empty")}</span>
        {:else}
          <span class="list-label">{t("onboarding.try.listLabel")}</span>
          {#each chips.shown as chip (chip.key)}
            <span class="chip" title={chipTitle(chip)}>
              <span class="chip-ico" aria-hidden="true">
                {#if app.icons[chip.path]}
                  <img alt="" src={app.icons[chip.path]} />
                {:else if chip.kind === "pattern"}
                  <IconRegex width="13" height="13" />
                {:else if chip.kind === "program"}
                  <IconBoxes width="13" height="13" />
                {:else}
                  <IconAppWindow width="13" height="13" />
                {/if}
              </span>
              <span class="chip-label">{chip.label}</span>
              {@render chipTag()}
            </span>
          {/each}
          {#if setting.hide_config_after_hide}
            <span class="chip" title={t("onboarding.try.chipSelfFull")}>
              <span class="chip-ico self" aria-hidden="true"><IconAppWindow width="13" height="13" /></span>
              <span class="chip-label">{t("onboarding.try.chipSelf")}</span>
              {@render chipTag()}
            </span>
          {/if}
          {#if chips.extra > 0}
            <span class="list-label">{t("onboarding.try.more", {count: chips.extra})}</span>
          {/if}
        {/if}
      </div>
    </div>

    <div class="bar">
      <button
        type="button"
        class="change"
        aria-expanded={changing || !hasHotkey}
        onclick={() => (changing = !changing)}
        disabled={!hasHotkey}
      >
        <IconKeyboard width="14" height="14" aria-hidden="true" />
        {t("onboarding.try.changeHotkey")}
      </button>
      <span class="ob-spacer"></span>
      {#if showMouse}
        <span class="mouse-ico" aria-hidden="true"><IconMouse width="16" height="16" /></span>
        <span class="mouse">{t("onboarding.try.mouseHint")}</span>
      {/if}
    </div>
  </section>

  <!-- 录制器放在卡片外：卡片底下的操作栏已经很满，录制器单独占一行。 -->
  {#if changing || !hasHotkey}
    <div class="recorder">
      <HotkeyRecorder
        icon={IconKeyboard}
        label={t("hotkeys.hideShow")}
        switches={false}
        owner={hotkeyOwner("hide")}
        bind:value={app.config.hotkey.hide_hotkey}
        bind:hook={app.config.hotkey.hide_hook}
        bind:intercept={app.config.hotkey.hide_intercept}
      />
    </div>
  {/if}

  {#snippet footer()}
    <button type="button" class="ob-btn secondary" onclick={back}>{t("onboarding.common.back")}</button>
    <span class="ob-spacer"></span>
    <button type="button" class="ob-btn {phase === RESTORED ? 'primary' : 'secondary'}" onclick={next}>
      {t("onboarding.common.next")}
    </button>
  {/snippet}
</StepFrame>

<style>
  .ob-card.try {
    padding: 0;
    overflow: hidden;
  }
  .main {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 28px 32px 22px;
  }

  /* ---- 大键帽：藏起时按下去，成功后描边点亮 ---- */
  .caps {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    align-items: center;
    max-width: 100%;
    gap: 18px;
    padding: 6px 10px 12px;
  }
  .plus {
    font-size: 26px;
    font-weight: 300;
    color: var(--text-3);
  }
  .cap {
    position: relative;
    top: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    min-width: 84px;
    height: 84px;
    padding: 0 22px;
    box-sizing: border-box;
    border-radius: 14px;
    background: var(--ob-chip);
    box-shadow:
      0 0 0 1px var(--ob-chip-ring),
      0 6px 0 0 var(--ob-chip-ring),
      0 14px 26px -12px rgba(0, 0, 0, 0.3);
    font-family: var(--font-display);
    font-size: 26px;
    font-weight: 600;
    color: var(--text);
    transition:
      top var(--dur-fast) var(--ease-standard),
      box-shadow var(--dur-fast) var(--ease-standard),
      color var(--dur-fast) var(--ease-standard);
  }
  .cap.wide {
    min-width: 132px;
    font-size: 24px;
  }
  .try.pressed .cap {
    top: 4px;
    box-shadow:
      0 0 0 2px var(--accent),
      0 2px 0 0 var(--ob-chip-ring),
      0 8px 18px -12px rgba(0, 0, 0, 0.3);
    color: var(--accent);
  }
  .try.done .cap {
    box-shadow:
      0 0 0 2px var(--accent),
      0 6px 0 0 var(--ob-chip-ring),
      0 14px 26px -12px rgba(0, 0, 0, 0.3);
    color: var(--accent);
  }

  /* ---- 状态行 ---- */
  .status {
    margin: 14px 0 0;
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 15px;
    line-height: 22px;
    font-weight: 600;
    color: var(--text);
    text-align: center;
  }
  .status.ok {
    color: var(--accent);
  }
  .warn {
    display: inline-flex;
    flex: none;
    color: var(--warn);
  }
  .pulse {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--accent);
    animation: pulse 1.6s ease-out infinite;
  }
  @keyframes pulse {
    0% {
      box-shadow: 0 0 0 0 color-mix(in srgb, var(--accent) 45%, transparent);
    }
    70% {
      box-shadow: 0 0 0 9px color-mix(in srgb, var(--accent) 0%, transparent);
    }
    100% {
      box-shadow: 0 0 0 0 color-mix(in srgb, var(--accent) 0%, transparent);
    }
  }
  .start {
    margin-top: 12px;
  }
  .self-notice {
    margin: 12px 0 0;
    max-width: 560px;
    padding: 8px 14px;
    border-radius: 10px;
    background: var(--ob-tint);
    font-size: 13px;
    line-height: 20px;
    color: var(--text);
    text-align: center;
  }
  .stuck {
    margin: 8px 0 0;
    max-width: 520px;
    font-size: 13px;
    line-height: 20px;
    color: var(--text-2);
    text-align: center;
  }

  /* ---- 将被隐藏的窗口 ---- */
  .chips {
    margin-top: 20px;
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    align-items: center;
    gap: 8px;
  }
  .list-label {
    font-size: 13px;
    color: var(--text-2);
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 32px;
    padding: 0 12px 0 6px;
    box-sizing: border-box;
    border-radius: 16px;
    background: var(--ob-chip);
    box-shadow: 0 0 0 1px var(--ob-chip-ring);
    font-size: 13px;
    transition:
      opacity var(--dur-fast) var(--ease-standard),
      box-shadow var(--dur-fast) var(--ease-standard);
  }
  .try.pressed .chip {
    opacity: 0.5;
  }
  .try.done .chip {
    box-shadow: 0 0 0 1px color-mix(in srgb, var(--accent) 35%, transparent);
  }
  .chip-ico {
    width: 22px;
    height: 22px;
    flex: none;
    border-radius: 6px;
    background: var(--ob-tint);
    color: var(--accent);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .chip-ico img {
    width: 16px;
    height: 16px;
  }
  .chip-label {
    max-width: 150px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tag {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-2);
  }
  .tag.back {
    color: var(--accent);
  }

  /* ---- 卡片底栏 ---- */
  .bar {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 18px;
    border-top: 1px solid var(--stroke);
  }
  .change {
    height: 32px;
    padding: 0 12px;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    border-radius: 8px;
    border: 1px solid var(--stroke);
    background: var(--control);
    color: var(--text);
    font: inherit;
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
  }
  .change:hover:not(:disabled) {
    background: var(--control-hover);
  }
  .change:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .change:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .mouse-ico {
    display: inline-flex;
    flex: none;
    color: var(--text-2);
  }
  .mouse {
    font-size: 13px;
    color: var(--text-2);
  }

  /* 窄窗口下键帽缩小，长组合键（Ctrl+Shift+Alt+Space）也能完整显示。 */
  @media (max-width: 860px) {
    .caps {
      gap: 10px;
    }
    .cap {
      min-width: 64px;
      height: 64px;
      padding: 0 16px;
      font-size: 20px;
    }
    .cap.wide {
      min-width: 96px;
      font-size: 19px;
    }
    .plus {
      font-size: 20px;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .pulse {
      animation: none;
    }
    .cap,
    .chip {
      transition: none;
    }
  }
</style>
