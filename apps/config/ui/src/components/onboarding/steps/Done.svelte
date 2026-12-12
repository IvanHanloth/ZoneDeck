<script>
  // 引导最后一步「一切就绪」：按实际配置汇总热键与鼠标触发（没设置的不列），
  // 托盘右键菜单示意用真实的工作区与窗口组名，开机自启是真开关。
  // 「开始使用」结束引导回到工作区列表；匿名统计的征询在引导关掉后才弹。
  import StepFrame from "../StepFrame.svelte";
  import ToggleSwitch from "../../fluent/ToggleSwitch.svelte";
  import IconMouse from "~icons/lucide/mouse";
  import IconCheck from "~icons/lucide/check";
  import IconChevronUp from "~icons/lucide/chevron-up";
  import { back, finishOnboarding } from "../../../lib/stores/onboarding.svelte.js";
  import { t } from "../../../lib/stores/i18n.svelte.js";
  import { app } from "../../../lib/stores/app.svelte.js";
  import { setAutostart } from "../../../lib/stores/core.svelte.js";
  import { comboParts, comboText, keyLabel } from "../../../lib/stores/keylabels.svelte.js";
  import {
    activeDeckId,
    deckById,
    deckName,
    effectiveScope,
    hiddenSets,
  } from "../../../lib/stores/decks.svelte.js";
  import { MOUSE_PARTS, describeTrigger } from "../../../lib/ui/pointer.js";
  import {
    doneHotkeys,
    mouseGestures,
    trayPreview,
  } from "../../../lib/domain/onboardingDone.js";

  const rows = $derived(doneHotkeys(app.config));
  const activeScope = $derived(effectiveScope(deckById(activeDeckId())));
  const gestures = $derived(
    mouseGestures(activeScope.mouse ?? app.config?.setting?.mouse, activeScope.mouse_enabled),
  );
  const tray = $derived(trayPreview(app.config, hiddenSets()));

  const partLabel = (key) => t(MOUSE_PARTS.find((p) => p.key === key)?.labelKey ?? "mouse.middle");

  function rowText(row) {
    switch (row.kind) {
      case "hide":
        return t("onboarding.done.hkHide");
      case "deck":
        return t("onboarding.done.hkDeck", { name: deckName(row.group) });
      case "set":
        return t("onboarding.done.hkSet", { name: deckName(row.group) });
      default:
        return t("onboarding.done.hkClose");
    }
  }

  // 示意任务栏上的时钟：进页时的本地时间，只为看着像。
  const clock = new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });

  function onAutostart(e) {
    setAutostart(e.target.checked, app.config?.setting?.autostart_admin ?? false);
  }
</script>

<div class="done">
  <StepFrame
    title={t("onboarding.done.title")}
    lead={`${t("onboarding.done.leadTray")}\n${t("onboarding.done.leadTrayHint")}`}
    center
  >
    <section class="ob-card summary">
      <div class="top">
        <div class="hotkeys">
          <h2 class="ob-section-title list-title">{t("onboarding.done.hotkeysTitle")}</h2>
          {#if rows.length === 0 && gestures.length === 0}
            <p class="empty">{t("onboarding.done.noHotkeys")}</p>
          {:else}
            <ul class="rows">
              {#each rows as row, i (i)}
                <li class="row">
                  <span class="keys" title={comboText(row.hotkey)}>
                    {#each comboParts(row.hotkey) as k, j (j)}
                      {#if j > 0}<span class="plus" aria-hidden="true">+</span>{/if}
                      <kbd class="ob-kbd">{keyLabel(k)}</kbd>
                    {/each}
                  </span>
                  <span class="what">{rowText(row)}</span>
                </li>
              {/each}
              {#each gestures as g (g.key)}
                <li class="row">
                  <span class="keys">
                    <kbd class="ob-kbd gesture">
                      <IconMouse width="14" height="14" aria-hidden="true" />
                      {describeTrigger(g.button)}
                    </kbd>
                  </span>
                  <span class="what">{t("onboarding.done.mouseDesc", { button: partLabel(g.key) })}</span>
                </li>
              {/each}
            </ul>
          {/if}
        </div>

        <div class="tray-stage" role="img" aria-label={t("onboarding.done.trayAria")}>
          <div class="menu" aria-hidden="true">
            <div class="item">{t("onboarding.done.trayHide")}</div>
            {#if tray.decks.length}
              <div class="sep"></div>
              {#each tray.decks as d (d.group.id)}
                <div class="item" class:current={d.active}>
                  {#if d.active}<span class="dot"></span>{/if}
                  <span class="label">{deckName(d.group)}</span>
                </div>
              {/each}
            {/if}
            {#if tray.sets.length}
              <div class="sep"></div>
              {#each tray.sets as s (s.group.id)}
                <div class="item">
                  {#if s.visible}<span class="check"><IconCheck width="11" height="11" /></span>{/if}
                  <span class="label">{t("onboarding.done.traySet", { name: deckName(s.group) })}</span>
                </div>
              {/each}
            {/if}
            <div class="sep"></div>
            <div class="item">{t("onboarding.done.traySettings")}</div>
            <div class="item">{t("onboarding.done.trayQuit")}</div>
          </div>
          <div class="taskbar" aria-hidden="true">
            <IconChevronUp width="12" height="12" />
            <span class="tray-icon"><img src="/logo.svg" alt="" width="14" height="14" /></span>
            <span class="ghost"></span>
            <span class="ghost"></span>
            <span class="clock">{clock}</span>
          </div>
        </div>
      </div>

      <div class="bottom">
        <ToggleSwitch
          bind:checked={app.autostart}
          label={t("onboarding.done.autostart")}
          onchange={onAutostart}
        />
        <span class="ob-spacer"></span>
        <span class="ob-foot">{t("onboarding.done.reopen")}</span>
      </div>
    </section>

    {#snippet footer()}
      <button type="button" class="ob-btn secondary" onclick={back}>{t("onboarding.common.back")}</button>
      <span class="ob-spacer"></span>
      <button type="button" class="ob-btn primary" onclick={finishOnboarding}>
        {t("onboarding.done.start")}
      </button>
    {/snippet}
  </StepFrame>
</div>

<style>
  .done {
    height: 100%;
    /* 托盘示意的配色，深色主题下另给一套。 */
    --tray-stage: radial-gradient(120% 140% at 85% 0%, #f4faf7 0%, #e2eee8 55%, #d5e5dd 100%);
    --tray-bar: rgba(255, 255, 255, 0.82);
    --tray-ghost: rgba(0, 0, 0, 0.14);
  }
  :global(:root[data-theme="dark"]) .done {
    --tray-stage: radial-gradient(120% 140% at 85% 0%, #1f2a25 0%, #18211d 55%, #131a17 100%);
    --tray-bar: rgba(32, 32, 32, 0.86);
    --tray-ghost: rgba(255, 255, 255, 0.18);
  }
  /* 导语分两行，与设计一致。 */
  .done :global(.ob-lead) {
    white-space: pre-line;
  }

  .top {
    display: flex;
    gap: 22px;
  }
  .hotkeys {
    flex: 1;
    min-width: 0;
    padding: 4px 2px 0;
  }
  .list-title {
    margin: 0 0 6px;
    font-size: 13px;
  }
  .empty {
    margin: 8px 0 0;
    font-size: 13px;
    line-height: 20px;
    color: var(--text-2);
  }
  .rows {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 46px;
    padding: 6px 0;
    box-sizing: border-box;
    border-bottom: 1px solid var(--divider);
  }
  .row:last-child {
    border-bottom: 0;
  }
  .keys {
    min-width: 150px;
    flex: none;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 5px;
  }
  .plus {
    font-size: 12px;
    color: var(--text-3);
  }
  .gesture {
    gap: 5px;
    font-weight: 600;
    white-space: nowrap;
  }
  .what {
    min-width: 0;
    font-size: 13px;
    line-height: 20px;
    overflow-wrap: anywhere;
  }

  .tray-stage {
    position: relative;
    width: 270px;
    min-height: 228px;
    flex: none;
    align-self: flex-start;
    box-sizing: border-box;
    padding: 14px 26px 36px;
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    border-radius: 12px;
    overflow: hidden;
    background: var(--tray-stage);
    box-shadow: inset 0 0 0 1px var(--stroke);
  }
  .menu {
    width: 176px;
    margin-left: auto;
    box-sizing: border-box;
    padding: 4px;
    border-radius: 8px;
    background: var(--flyout-solid);
    color: var(--text);
    box-shadow:
      0 0 0 1px var(--stroke-strong),
      var(--shadow-flyout);
    font-size: 12px;
  }
  .item {
    height: 22px;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 8px 0 24px;
    border-radius: 4px;
    position: relative;
  }
  .item.current {
    background: var(--ob-tint);
  }
  .label {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .dot {
    position: absolute;
    left: 10px;
    top: 8px;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
  }
  .check {
    position: absolute;
    left: 8px;
    top: 5px;
    display: inline-flex;
    color: var(--accent);
  }
  .sep {
    height: 1px;
    margin: 4px 6px;
    background: var(--divider);
  }
  .taskbar {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 28px;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 10px;
    padding: 0 10px;
    background: var(--tray-bar);
    border-top: 1px solid var(--stroke);
    color: var(--text-2);
  }
  .tray-icon {
    width: 22px;
    height: 22px;
    border-radius: 5px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--ob-tint);
    box-shadow: 0 0 0 1.5px var(--accent);
  }
  .ghost {
    width: 12px;
    height: 12px;
    border-radius: 3px;
    background: var(--tray-ghost);
  }
  .clock {
    font-size: 11px;
    color: var(--text-2);
  }

  .bottom {
    margin-top: 14px;
    padding-top: 14px;
    border-top: 1px solid var(--divider);
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
    font-size: 13px;
    font-weight: 600;
  }
  .bottom .ob-foot {
    font-weight: 400;
  }

  /* 窄窗口：托盘示意挪到热键列表下方。 */
  @media (max-width: 860px) {
    .top {
      flex-direction: column;
    }
    .tray-stage {
      width: 100%;
    }
  }
</style>
