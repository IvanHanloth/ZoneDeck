<script>
  // 引导第 3 步「工作区」：讲清同一时间只有一个工作区生效，并就地操作真实的工作区——
  // 改名、点选窗口加进来、切换（真的收起与放回窗口）、设直达热键、再建一个。
  // 上方的迷你桌面用各工作区真实绑定的窗口演示切换：当前的显示着，其余的收进底栏。
  // 不用 transform / filter / backdrop-filter：卡片里的 HotkeyRecorder 带 position:fixed 的对话框。
  import { onMount, tick } from "svelte";
  import IconAppWindow from "~icons/lucide/app-window";
  import IconBoxes from "~icons/lucide/boxes";
  import IconLayers from "~icons/lucide/layers";
  import IconLayers2 from "~icons/lucide/layers-2";
  import IconPlus from "~icons/lucide/plus";
  import IconRegex from "~icons/lucide/regex";
  import StepFrame from "../StepFrame.svelte";
  import TextBox from "../../fluent/TextBox.svelte";
  import SettingsCard from "../../fluent/SettingsCard.svelte";
  import ToggleSwitch from "../../fluent/ToggleSwitch.svelte";
  import IconMonitor from "~icons/lucide/monitor";
  import HotkeyRecorder from "../../widgets/HotkeyRecorder.svelte";
  import { back, next } from "../../../lib/stores/onboarding.svelte.js";
  import { t } from "../../../lib/stores/i18n.svelte.js";
  import { app } from "../../../lib/stores/app.svelte.js";
  import { toast } from "../../../lib/stores/toast.svelte.js";
  import {
    activeDeckId,
    addDeck,
    deckName,
    deckRules,
    decks,
    ensureDecks,
    switchDeck,
    updateDeck,
  } from "../../../lib/stores/decks.svelte.js";
  import { captureIntoRules, refreshWindows } from "../../../lib/stores/windows.svelte.js";
  import {
    WORKSPACE,
    fallbackName,
    itemLabel,
    previewItems,
    settleDeckName,
  } from "../../../lib/domain/decks.js";
  import {
    STAGE_MAX,
    boundCount,
    stageSlots,
    stashedDeck,
  } from "../../../lib/domain/onboardingWorkspaces.js";

  /** 卡片上最多列几个窗口，其余记成「+n」。 */
  const CHIP_MAX = 4;

  /** 刚被切走的工作区，底栏优先说它收起了。 */
  let prevId = $state("");
  /** 正在点选窗口的工作区 id；期间「+」禁用，避免叠开第二个高亮层。 */
  let picking = $state("");
  /** 「新建工作区」的草稿卡是否展开、名称草稿。 */
  let drafting = $state(false);
  let draftName = $state("");
  let draftBox = $state(null);
  let newBtn = $state(null);

  const list = $derived([...decks()].sort((a, b) => (a.order ?? 0) - (b.order ?? 0)));
  const activeId = $derived(activeDeckId());
  const active = $derived(list.find((d) => d.id === activeId) ?? null);
  const stashed = $derived(stashedDeck(list, activeId, prevId));

  /** 迷你桌面：每个工作区各自一组窗口，当前的显示，其余的收起。 */
  const stage = $derived(
    list.map((deck) => {
      const shown = previewItems(deckRules(deck), STAGE_MAX).shown;
      const slots = stageSlots(shown.length);
      return {
        deck,
        on: deck.id === activeId,
        wins: shown.map((item, i) => ({ item, slot: slots[i] })),
      };
    }),
  );

  const stageLabel = $derived(
    stashed
      ? t("onboarding.workspaces.stageAria", {
          current: deckName(active),
          other: deckName(stashed),
        })
      : t("onboarding.workspaces.stageAriaSolo", { current: deckName(active) }),
  );

  onMount(() => {
    ensureDecks();
    // 取回当前窗口与各工作区规则的图标，迷你桌面和卡片上的窗口才有图标。
    refreshWindows().catch(() => {});
  });

  /** 规则对应的程序图标；没有就按种类给个通用图标。 */
  function iconOf(item) {
    return app.icons[item.rule.path] || null;
  }
  function FallbackIcon(item) {
    if (item.rule.regex != null) return IconRegex;
    return item.kind === "process" ? IconBoxes : IconAppWindow;
  }

  function chipsOf(deck) {
    return previewItems(deckRules(deck), CHIP_MAX);
  }

  /** 改名落定：留空时回到「工作区 {n}」，默认工作区回到它的专名。 */
  function commitName(deck, e) {
    const name = settleDeckName(deck, e.currentTarget.value, list, t, WORKSPACE);
    updateDeck(deck, { name });
    e.currentTarget.value = name;
  }

  function onNameKey(deck, e) {
    if (e.isComposing) return;
    if (e.key === "Enter") {
      e.preventDefault();
      e.currentTarget.blur();
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.currentTarget.value = deck.name ?? "";
      e.currentTarget.blur();
    }
  }

  /** 真实切换：核心收起上一个工作区的窗口，放出这个的。 */
  function activate(deck) {
    const before = activeId;
    if (switchDeck(deck.id)) prevId = before;
  }

  /** 在屏幕上点一个窗口，绑进这个工作区。 */
  async function capture(deck) {
    picking = deck.id;
    try {
      await captureIntoRules("window", deck);
    } finally {
      picking = "";
    }
  }

  async function openDraft() {
    drafting = true;
    draftName = "";
    await tick();
    draftBox?.querySelector("input")?.focus();
  }

  async function cancelDraft() {
    drafting = false;
    draftName = "";
    await tick();
    newBtn?.focus();
  }

  /** 填了名称才新建；留空就当没点过。 */
  function createDraft() {
    const name = draftName.trim();
    if (!name) return false;
    const id = addDeck(name);
    drafting = false;
    draftName = "";
    if (id) toast(t("onboarding.workspaces.created", { name }));
    return !!id;
  }

  function onDraftSubmit(e) {
    e.preventDefault();
    if (createDraft()) tick().then(() => newBtn?.focus());
  }

  /** 草稿卡里填了名称却没点「创建」，下一步时替用户建上。 */
  function proceed() {
    if (drafting) createDraft();
    next();
  }
</script>

<div class="ws-step">
  <StepFrame title={t("onboarding.workspaces.title")} lead={t("onboarding.workspaces.lead")}>
    <div class="panel">
      <div class="stage" role="img" aria-label={stageLabel}>
        <div class="area">
        {#each stage as group (group.deck.id)}
          {#if group.wins.length}
            {#each group.wins as w, i (i)}
              <div
                class="mini"
                class:on={group.on}
                style:left="{w.slot.x}%"
                style:top="calc({w.slot.y}% + {group.on ? 0 : 10}px)"
                style:width="{w.slot.w}%"
                style:height="{w.slot.h}%"
                aria-hidden="true"
              >
                <div class="mini-bar">
                  {#if iconOf(w.item)}
                    <img class="mini-ico" src={iconOf(w.item)} alt="" />
                  {:else}
                    {@const Fallback = FallbackIcon(w.item)}
                    <span class="mini-ico tile"><Fallback width="9" height="9" /></span>
                  {/if}
                  <span class="mini-title">{itemLabel(w.item)}</span>
                </div>
                <div class="mini-body">
                  <span class="sk hero"></span>
                  <span class="sk" style:width="82%"></span>
                  <span class="sk" style:width="56%"></span>
                </div>
              </div>
            {/each}
          {:else if group.on}
            <div class="mini empty on" aria-hidden="true">
              <span>{t("onboarding.workspaces.stageEmpty")}</span>
            </div>
          {/if}
        {/each}
        </div>

        <div class="taskbar" aria-hidden="true">
          <span class="drawer">
            <IconLayers2 width="12" height="12" />
            <span>
              {#if stashed}
                {t("onboarding.workspaces.stageDrawer", {
                  name: deckName(stashed),
                  n: boundCount(stashed),
                })}
              {:else}
                {t("onboarding.workspaces.stageSolo")}
              {/if}
            </span>
          </span>
          <span class="tb-icon strong"></span>
          <span class="tb-icon"></span>
          <span class="tb-icon"></span>
          <span class="tb-icon"></span>
          <img class="tray" src="/logo.svg" alt="" />
        </div>
      </div>

      <div class="cards">
        {#each list as deck (deck.id)}
          {@const current = deck.id === activeId}
          {@const chips = chipsOf(deck)}
          <div class="ws-card" class:current>
            <div class="row head">
              <span class="ws-icon"><IconLayers width="16" height="16" /></span>
              <input
                class="name"
                type="text"
                value={deck.name ?? ""}
                placeholder={fallbackName(deck, t, WORKSPACE)}
                aria-label={t("onboarding.workspaces.nameAria")}
                spellcheck="false"
                onchange={(e) => commitName(deck, e)}
                onkeydown={(e) => onNameKey(deck, e)}
              />
              <span class="ob-spacer"></span>
              {#if current}
                <span class="ob-badge"><span class="dot"></span>{t("onboarding.workspaces.current")}</span>
              {:else}
                <button type="button" class="switch" onclick={() => activate(deck)}>
                  {t("onboarding.workspaces.switchTo")}
                </button>
              {/if}
            </div>

            <div class="row chips">
              {#each chips.shown as item, i (i)}
                <span class="ob-chip" title={itemLabel(item)}>
                  {#if iconOf(item)}
                    <img class="chip-ico" src={iconOf(item)} alt="" />
                  {:else}
                    {@const Fallback = FallbackIcon(item)}
                    <span class="chip-ico tile"><Fallback width="11" height="11" /></span>
                  {/if}
                  <span class="chip-label">{itemLabel(item)}</span>
                </span>
              {/each}
              {#if chips.extra > 0}
                <span class="ob-chip more">+{chips.extra}</span>
              {/if}
              {#if chips.shown.length === 0}
                <span class="none">{t("onboarding.workspaces.noWindows")}</span>
              {/if}
              <button
                type="button"
                class="add"
                title={t("onboarding.workspaces.addWindow")}
                aria-label={t("onboarding.workspaces.addWindowAria", { name: deckName(deck) })}
                disabled={!!picking}
                onclick={() => capture(deck)}
              >
                <IconPlus width="12" height="12" />
              </button>
            </div>

            <div class="hk">
              <HotkeyRecorder
                label={t("onboarding.workspaces.hotkey")}
                bind:value={() => deck.hotkey ?? "", (hotkey) => updateDeck(deck, { hotkey })}
                switches={false}
                owner={"deck:" + deck.id}
              />
            </div>
          </div>
        {/each}

        {#if drafting}
          <form class="ws-card draft" bind:this={draftBox} onsubmit={onDraftSubmit}>
            <div class="row head">
              <span class="ws-icon"><IconLayers width="16" height="16" /></span>
              <span class="draft-title">{t("onboarding.workspaces.newTitle")}</span>
            </div>
            <TextBox
              bind:value={draftName}
              placeholder={t("onboarding.workspaces.newPlaceholder")}
              ariaLabel={t("onboarding.workspaces.newAria")}
              maxlength={40}
            />
            <p class="ob-foot">{t("onboarding.workspaces.newHint")}</p>
            <div class="row actions">
              <span class="ob-spacer"></span>
              <button type="button" class="mini-btn" onclick={cancelDraft}>{t("common.cancel")}</button>
              <button type="submit" class="mini-btn accent" disabled={!draftName.trim()}>
                {t("onboarding.workspaces.create")}
              </button>
            </div>
          </form>
        {/if}
      </div>

      {#if !drafting}
        <div class="row tools">
          <button type="button" class="new" bind:this={newBtn} onclick={openDraft}>
            <IconPlus width="14" height="14" />
            <span>{t("onboarding.workspaces.new")}</span>
          </button>
        </div>
      {/if}
    </div>

    <!-- 切换时在屏幕中央显示工作区名；与「通用设置」里的同一开关，默认关闭。 -->
    <div class="osd">
      <SettingsCard
        icon={IconMonitor}
        label={t("notify.deckSwitchOsd")}
        description={t("notify.deckSwitchOsdDesc")}
      >
        {#snippet control()}
          <ToggleSwitch
            bind:checked={app.config.notifications.deck_switch_osd}
            ariaLabel={t("notify.deckSwitchOsd")}
          />
        {/snippet}
      </SettingsCard>
    </div>

    {#snippet footer()}
      <button type="button" class="ob-btn secondary" onclick={back}>{t("onboarding.common.back")}</button>
      <span class="ob-spacer"></span>
      <button type="button" class="ob-btn primary" onclick={proceed}>{t("onboarding.common.next")}</button>
    {/snippet}
  </StepFrame>
</div>

<style>
  .ws-step {
    height: 100%;
  }
  .osd {
    margin-top: 14px;
  }
  /* 导语按设计稿分两行 */
  .ws-step :global(.ob-lead) {
    white-space: pre-line;
  }

  /* 外框照 .ob-card 的样子，但不带 backdrop-filter：它会让卡片里的热键对话框按外框定位。 */
  .panel {
    box-sizing: border-box;
    padding: 18px;
    border-radius: 20px;
    background: var(--ob-surface);
    box-shadow:
      0 0 0 1px var(--ob-surface-ring),
      var(--ob-surface-shadow);
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  /* ---- 迷你桌面 ---- */
  .stage {
    --stage-bg: radial-gradient(120% 140% at 85% 0%, #f4faf7 0%, #e2eee8 55%, #d5e5dd 100%);
    --stage-ring: rgba(0, 0, 0, 0.06);
    --mini-bg: #ffffff;
    --mini-ring: rgba(0, 0, 0, 0.07);
    --mini-line: rgba(0, 0, 0, 0.06);
    --mini-sk: rgba(0, 0, 0, 0.07);
    --taskbar: rgba(255, 255, 255, 0.78);
    position: relative;
    flex: none;
    height: 168px;
    border-radius: 12px;
    overflow: hidden;
    background: var(--stage-bg);
    box-shadow: inset 0 0 0 1px var(--stage-ring);
  }
  :global(:root[data-theme="dark"]) .stage {
    --stage-bg: radial-gradient(120% 140% at 85% 0%, #24302b 0%, #1a2320 55%, #141b18 100%);
    --stage-ring: rgba(255, 255, 255, 0.08);
    --mini-bg: #262d2a;
    --mini-ring: rgba(255, 255, 255, 0.09);
    --mini-line: rgba(255, 255, 255, 0.07);
    --mini-sk: rgba(255, 255, 255, 0.09);
    --taskbar: rgba(20, 26, 23, 0.82);
  }

  /* 底栏 24px 以上是窗口的可用区；摆位的百分比都相对这一块。 */
  .area {
    position: absolute;
    inset: 0 0 24px;
  }
  .mini {
    position: absolute;
    box-sizing: border-box;
    border-radius: 8px;
    background: var(--mini-bg);
    box-shadow:
      0 0 0 1px var(--mini-ring),
      0 12px 22px -12px rgba(0, 0, 0, 0.4);
    overflow: hidden;
    opacity: 0;
    transition:
      opacity var(--dur-slow) var(--ease-standard),
      top var(--dur-slow) var(--ease-standard);
  }
  .mini.on {
    opacity: 1;
  }
  .mini.empty {
    left: 30%;
    top: 22%;
    width: 40%;
    height: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 8px;
    background: transparent;
    box-shadow: none;
    border: 1px dashed var(--text-3);
    color: var(--text-2);
    font-size: 12px;
    text-align: center;
  }
  .mini-bar {
    height: 22px;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 8px;
    border-bottom: 1px solid var(--mini-line);
  }
  .mini-ico {
    flex: none;
    width: 14px;
    height: 14px;
    border-radius: 4px;
  }
  .mini-ico.tile,
  .chip-ico.tile {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: var(--ob-tint);
    color: var(--accent);
  }
  .mini-title {
    min-width: 0;
    font-size: 10px;
    line-height: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .mini-body {
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .sk {
    display: block;
    height: 5px;
    border-radius: 3px;
    background: var(--mini-sk);
  }
  .sk.hero {
    height: 36px;
    border-radius: 4px;
    background: var(--ob-tint);
  }

  .taskbar {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 24px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    background: var(--taskbar);
    border-top: 1px solid var(--mini-line);
  }
  .drawer {
    position: absolute;
    left: 10px;
    top: 0;
    height: 24px;
    max-width: calc(50% - 50px);
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    color: var(--text-2);
    white-space: nowrap;
  }
  .drawer :global(svg) {
    flex: none;
    color: var(--accent);
  }
  .drawer span {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tb-icon {
    width: 12px;
    height: 12px;
    border-radius: 3px;
    background: var(--mini-sk);
  }
  .tb-icon.strong {
    background: var(--text-3);
    opacity: 0.5;
  }
  .tray {
    position: absolute;
    right: 10px;
    top: 6px;
    width: 12px;
    height: 12px;
  }

  /* ---- 工作区卡片 ---- */
  .cards {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }
  .ws-card {
    min-width: 0;
    border-radius: 14px;
    background: var(--card-2);
    box-shadow: 0 0 0 1px var(--stroke);
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    transition:
      box-shadow var(--dur-fast) var(--ease-standard),
      background var(--dur-fast) var(--ease-standard);
  }
  .ws-card.current {
    background: var(--card);
    box-shadow: 0 0 0 1.5px var(--accent);
  }
  .head {
    height: 28px;
    gap: 8px;
  }
  .ws-icon {
    flex: none;
    display: inline-flex;
    color: var(--text-2);
  }
  .ws-card.current .ws-icon,
  .draft .ws-icon {
    color: var(--accent);
  }
  .name {
    flex: 0 1 170px;
    min-width: 60px;
    height: 28px;
    padding: 0 4px;
    box-sizing: border-box;
    border: 0;
    border-bottom: 1px dashed var(--text-3);
    border-radius: 0;
    background: transparent;
    font: inherit;
    font-size: 15px;
    font-weight: 600;
    color: var(--text);
  }
  .name::placeholder {
    color: var(--text);
    opacity: 1;
  }
  .name:focus {
    outline: none;
    border-bottom: 2px solid var(--accent);
  }
  .name:focus::placeholder {
    color: var(--text-3);
  }
  .dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: currentColor;
  }
  .switch {
    flex: none;
    height: 28px;
    padding: 0 10px;
    border-radius: 8px;
    border: 1px solid color-mix(in srgb, var(--accent) 40%, transparent);
    background: var(--control);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    color: var(--accent);
    white-space: nowrap;
  }
  .switch:hover {
    background: var(--ob-tint);
  }

  .chips {
    flex-wrap: wrap;
    min-height: 26px;
  }
  .ob-chip {
    max-width: 100%;
    min-width: 0;
  }
  .ob-chip.more {
    padding: 0 9px;
    color: var(--text-2);
  }
  .chip-ico {
    flex: none;
    width: 18px;
    height: 18px;
    border-radius: 5px;
  }
  .chip-label {
    min-width: 0;
    max-width: 120px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .none {
    font-size: 12px;
    color: var(--text-2);
  }
  .add {
    flex: none;
    width: 26px;
    height: 26px;
    padding: 0;
    border-radius: 13px;
    border: 1px dashed var(--text-3);
    background: transparent;
    color: var(--text-2);
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
  .add:hover:not(:disabled) {
    color: var(--accent);
    border-color: var(--accent);
  }
  .add:disabled {
    opacity: 0.5;
  }

  /* HotkeyRecorder 自带一张设置卡；放在小卡片里压成一行「直达热键  键帽 ✎」。 */
  .hk :global(.card.card) {
    min-height: 0;
    padding: 0;
    background: transparent;
    border: 0;
    gap: 6px 12px;
  }
  .hk :global(.card .label) {
    font-size: 12px;
    color: var(--text-2);
  }

  /* ---- 新建工作区 ---- */
  .draft {
    background: var(--card);
    box-shadow: 0 0 0 1px var(--stroke);
    border: 0;
    margin: 0;
  }
  .draft-title {
    font-size: 15px;
    font-weight: 600;
  }
  .actions {
    gap: 8px;
  }
  .mini-btn {
    height: 28px;
    padding: 0 12px;
    border-radius: 8px;
    border: 0;
    background: var(--control);
    box-shadow: 0 0 0 1px var(--stroke);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    color: var(--text);
  }
  .mini-btn.accent {
    background: var(--accent);
    color: var(--ob-primary-ink);
    box-shadow: none;
  }
  .mini-btn:disabled {
    background: var(--accent-disabled);
    color: var(--text-disabled);
    cursor: not-allowed;
  }

  .tools {
    margin-top: -2px;
  }
  .new {
    height: 30px;
    padding: 0 8px;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    font: inherit;
    font-size: 13px;
    font-weight: 600;
    color: var(--accent);
  }
  .new:hover {
    background: var(--ob-tint);
  }

  @media (prefers-reduced-motion: reduce) {
    .mini,
    .ws-card {
      transition: none;
    }
  }
</style>
