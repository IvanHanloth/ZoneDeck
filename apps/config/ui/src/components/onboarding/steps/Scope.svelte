<script>
  // 引导第 5 步：全局配置与工作区单独设置。
  // 表里每一格都是真开关：全局列写 global_scope，工作区格写该工作区的 overrides；
  // 翻到与全局相同就删掉覆盖，回到跟随全局。当前工作区的生效值同步到顶层 setting。
  import { onDestroy } from "svelte";
  import IconSliders from "~icons/lucide/sliders-horizontal";
  import IconLayers from "~icons/lucide/layers";
  import IconPointer from "~icons/lucide/mouse-pointer-click";
  import IconKeyboard from "~icons/lucide/keyboard";
  import IconLink from "~icons/lucide/link";
  import IconRevert from "~icons/lucide/rotate-ccw";
  import StepFrame from "../StepFrame.svelte";
  import { back, next } from "../../../lib/stores/onboarding.svelte.js";
  import { t } from "../../../lib/stores/i18n.svelte.js";
  import { app } from "../../../lib/stores/app.svelte.js";
  import {
    activeDeckId,
    deckById,
    deckName,
    decks,
    effectiveScope,
    globalScope,
  } from "../../../lib/stores/decks.svelte.js";
  import { SCOPE_FIELDS, cellState, scopeColumns, toggleCell } from "../../../lib/domain/onboardingScope.js";

  const ROWS = $derived(
    SCOPE_FIELDS.map((field) => ({
      field,
      name: {
        mute_after_hide: t("onboarding.scope.mute"),
        send_before_hide: t("onboarding.scope.pause"),
        auto_hide_enabled: t("onboarding.scope.autoHide"),
      }[field],
      desc: {
        mute_after_hide: t("onboarding.scope.muteDesc"),
        send_before_hide: t("onboarding.scope.pauseDesc"),
        auto_hide_enabled: t("onboarding.scope.autoHideDesc"),
      }[field],
    })),
  );

  const columns = $derived(scopeColumns(decks(), activeDeckId()));
  const gScope = $derived(globalScope());

  /** 刚改过全局的那一行：跟随全局的格子短暂高亮，看得出它们跟着变了。 */
  let flash = $state(null);
  let flashTimer = 0;
  onDestroy(() => clearTimeout(flashTimer));

  /** 顶层 setting 是当前工作区生效配置的映像，核心只读它。 */
  function syncActive() {
    const cfg = app.config;
    const active = deckById(activeDeckId());
    if (!cfg?.setting || !active) return;
    Object.assign(cfg.setting, structuredClone($state.snapshot(effectiveScope(active))));
  }

  function toggleGlobal(field) {
    const cfg = app.config;
    if (!cfg) return;
    cfg.global_scope ??= {};
    cfg.global_scope[field] = !cfg.global_scope[field];
    syncActive();
    flash = field;
    clearTimeout(flashTimer);
    flashTimer = setTimeout(() => (flash = null), 700);
  }

  function toggleDeck(deck, field) {
    if (!deck) return;
    deck.overrides ??= {};
    toggleCell(deck.overrides, globalScope(), field);
    syncActive();
  }

  function revert(deck, field) {
    if (!deck?.overrides) return;
    delete deck.overrides[field];
    syncActive();
  }
</script>

<StepFrame title={t("onboarding.scope.title")} lead={t("onboarding.scope.lead")}>
  <div class="ob-card scope-card">
    <p class="hint">
      <span class="hint-icon" aria-hidden="true"><IconPointer width="16" height="16" /></span>
      <span>{t("onboarding.scope.tryHint")}</span>
    </p>

    <div class="table-wrap">
      <table class="matrix" aria-label={t("onboarding.scope.title")}>
        <thead>
          <tr>
            <th scope="col" class="col-setting">{t("onboarding.scope.colSetting")}</th>
            <th scope="col" class="col-global">
              <span class="head">
                <IconSliders width="14" height="14" aria-hidden="true" />
                {t("onboarding.scope.colGlobal")}
              </span>
            </th>
            {#each columns as deck (deck.id)}
              <th scope="col" class="col-deck">
                <span class="head">
                  <IconLayers width="14" height="14" aria-hidden="true" />
                  <span class="deck-name">{deckName(deck)}</span>
                </span>
              </th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each ROWS as row (row.field)}
            {@const gOn = Boolean(gScope[row.field])}
            <tr>
              <th scope="row" class="row-head">
                <div class="row-name">{row.name}</div>
                <div class="row-desc">{row.desc}</div>
              </th>
              <td class="cell-global">
                <div class="cell">
                  <button
                    type="button"
                    role="switch"
                    class="sw"
                    aria-checked={gOn}
                    aria-label={t("onboarding.scope.cellAria", {
                      column: t("onboarding.scope.colGlobal"),
                      setting: row.name,
                    })}
                    onclick={() => toggleGlobal(row.field)}
                  >
                    <span class="knob"></span>
                  </button>
                  <span class="state">{gOn ? t("common.on") : t("common.off")}</span>
                </div>
              </td>
              {#each columns as deck (deck.id)}
                {@const cell = cellState(deck.overrides, gScope, row.field)}
                {@const name = deckName(deck)}
                <td class="cell-deck">
                  <div class="cell" class:flash={!cell.own && flash === row.field}>
                    <button
                      type="button"
                      role="switch"
                      class="sw"
                      aria-checked={cell.on}
                      aria-label={t("onboarding.scope.cellAria", { column: name, setting: row.name })}
                      onclick={() => toggleDeck(deck, row.field)}
                    >
                      <span class="knob"></span>
                    </button>
                    {#if cell.own}
                      <span class="own">{t("onboarding.scope.custom")}</span>
                      <button
                        type="button"
                        class="ob-revert"
                        title={t("onboarding.scope.revert")}
                        aria-label={t("onboarding.scope.revertAria", { name, setting: row.name })}
                        onclick={() => revert(deck, row.field)}
                      >
                        <IconRevert width="14" height="14" stroke-width="2.4" aria-hidden="true" />
                      </button>
                    {:else}
                      <span class="follow">
                        <IconLink width="12" height="12" aria-hidden="true" />
                        {t("onboarding.scope.follow")}
                      </span>
                    {/if}
                  </div>
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>

    <p class="note">
      <span class="hint-icon" aria-hidden="true"><IconKeyboard width="16" height="16" /></span>
      <span>{t("onboarding.scope.note")}</span>
    </p>
  </div>

  {#snippet footer()}
    <button type="button" class="ob-btn secondary" onclick={back}>{t("onboarding.common.back")}</button>
    <span class="ob-spacer"></span>
    <button type="button" class="ob-btn primary" onclick={next}>{t("onboarding.common.next")}</button>
  {/snippet}
</StepFrame>

<style>
  .scope-card {
    padding: 16px 18px 18px;
  }

  .hint,
  .note {
    margin: 0;
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }
  .hint {
    margin-bottom: 12px;
    font-size: 13px;
    line-height: 20px;
    color: var(--text);
  }
  .note {
    margin-top: 14px;
    gap: 10px;
    font-size: 12px;
    line-height: 18px;
    color: var(--text-2);
  }
  .hint-icon {
    flex: none;
    display: inline-flex;
    margin-top: 2px;
    color: var(--accent);
  }
  .note .hint-icon {
    margin-top: 1px;
  }

  .table-wrap {
    overflow-x: auto;
    border-radius: 12px;
  }

  .matrix {
    width: 100%;
    min-width: 560px;
    border-collapse: separate;
    border-spacing: 0;
    overflow: clip;
    border-radius: 12px;
    background: var(--ob-chip);
    box-shadow: inset 0 0 0 1px var(--ob-chip-ring);
    table-layout: fixed;
  }
  .matrix th,
  .matrix td {
    border-bottom: 1px solid var(--ob-chip-ring);
  }
  .matrix tbody tr:last-child th,
  .matrix tbody tr:last-child td {
    border-bottom: 0;
  }

  thead th {
    height: 40px;
    padding: 0 12px;
    text-align: left;
    font-size: 13px;
    font-weight: 600;
    color: var(--text);
  }
  .col-setting {
    width: 32%;
    padding: 0 16px;
    font-size: 12px;
    color: var(--text-2);
  }
  .col-global {
    width: 18%;
  }
  thead .col-global {
    color: var(--accent);
  }
  .col-global,
  .cell-global {
    background: color-mix(in srgb, var(--accent) 7%, transparent);
  }
  .head {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: 100%;
    min-width: 0;
  }
  .head :global(svg) {
    flex: none;
  }
  .deck-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .row-head {
    padding: 9px 16px;
    text-align: left;
    font-weight: 400;
  }
  .row-name {
    font-size: 13px;
    line-height: 20px;
    font-weight: 600;
    color: var(--text);
  }
  .row-desc {
    font-size: 12px;
    line-height: 18px;
    color: var(--text-2);
  }

  .cell-global {
    padding: 0 12px;
  }
  .cell-deck {
    padding: 0 8px;
  }
  .cell {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 40px;
  }
  .cell-deck .cell {
    gap: 6px;
    padding: 0 6px;
    border-radius: 8px;
    transition: background 0.35s var(--ease-standard);
  }
  .cell-deck .cell.flash {
    background: color-mix(in srgb, var(--accent) 18%, transparent);
  }

  .state {
    font-size: 13px;
    color: var(--text);
  }

  /* 紧凑开关：表格格子窄，状态字由列与标记表达。 */
  .sw {
    flex: none;
    position: relative;
    width: 36px;
    height: 18px;
    padding: 0;
    border: 0;
    border-radius: 9px;
    background: var(--control-alt);
    box-shadow: inset 0 0 0 1px var(--stroke-control-strong);
    cursor: pointer;
    transition:
      background var(--dur-fast) var(--ease-standard),
      box-shadow var(--dur-fast) var(--ease-standard);
  }
  .sw:hover {
    background: var(--control-hover);
  }
  .knob {
    position: absolute;
    top: 4px;
    left: 4px;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--text-2);
    transition:
      left var(--dur-normal) var(--ease-out),
      background var(--dur-fast) var(--ease-standard);
  }
  .sw[aria-checked="true"] {
    background: var(--accent);
    box-shadow: none;
  }
  .sw[aria-checked="true"]:hover {
    background: var(--accent-hover);
  }
  .sw[aria-checked="true"] .knob {
    left: 22px;
    background: var(--on-accent);
  }
  .sw:focus-visible,
  .ob-revert:focus-visible {
    outline: 2px solid var(--focus-outer);
    outline-offset: 2px;
  }

  .follow {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
    font-size: 12px;
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .follow :global(svg) {
    flex: none;
  }
  .own {
    height: 20px;
    padding: 0 8px;
    border-radius: 10px;
    background: var(--ob-tint);
    color: var(--accent);
    font-size: 12px;
    line-height: 20px;
    font-weight: 600;
    white-space: nowrap;
  }
  .ob-revert {
    flex: none;
    width: 26px;
    height: 26px;
    padding: 0;
    border: 0;
    border-radius: 13px;
    background: var(--ob-secondary);
    box-shadow: 0 0 0 1px var(--ob-chip-ring);
    color: var(--accent);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .ob-revert:hover {
    background: var(--ob-tint);
    box-shadow: 0 0 0 1px var(--accent);
  }

  @media (prefers-reduced-motion: reduce) {
    .sw,
    .knob,
    .cell-deck .cell {
      transition: none;
    }
  }
</style>
