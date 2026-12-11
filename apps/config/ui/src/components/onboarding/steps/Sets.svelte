<script>
  // 引导第 4 步：程序集。先用两栏讲清工作区与程序集的分别（换频道 vs 电灯开关），
  // 再用一块迷你桌面示意：换工作区时程序集不动，关掉程序集哪个工作区都看不到它。
  // 迷你桌面只是演示，开关不改配置；下方的新建表单才真正写进 app.config。
  // 已经有程序集（从 3.2.0 升级）时先列出来供改名，需要时再展开新建。
  //
  // 注意：卡片不用 backdrop-filter / transform——HotkeyRecorder 与 ContentDialog 是 position:fixed，
  // 祖先一旦成了包含块，弹窗就会被困在卡片里。
  import IconAppWindow from "~icons/lucide/app-window";
  import IconBlocks from "~icons/lucide/blocks";
  import IconKeyboard from "~icons/lucide/keyboard";
  import IconPlus from "~icons/lucide/plus";
  import IconX from "~icons/lucide/x";
  import StepFrame from "../StepFrame.svelte";
  import ContentDialog from "../../fluent/ContentDialog.svelte";
  import SettingsCard from "../../fluent/SettingsCard.svelte";
  import TextBox from "../../fluent/TextBox.svelte";
  import ToggleSwitch from "../../fluent/ToggleSwitch.svelte";
  import HotkeyRecorder from "../../widgets/HotkeyRecorder.svelte";
  import WindowList from "../../widgets/WindowList.svelte";
  import { back, next } from "../../../lib/stores/onboarding.svelte.js";
  import { t } from "../../../lib/stores/i18n.svelte.js";
  import { app } from "../../../lib/stores/app.svelte.js";
  import { toast } from "../../../lib/stores/toast.svelte.js";
  import { refreshWindows } from "../../../lib/stores/windows.svelte.js";
  import {
    activeDeckId,
    addSet,
    deckById,
    deckName,
    deckRules,
    decks,
    sets,
    updateDeck,
  } from "../../../lib/stores/decks.svelte.js";
  import { addSelection, programKey } from "../../../lib/domain/bindings.js";
  import { applyListFilters } from "../../../lib/domain/grouping.js";
  import { SET, nextDeckName } from "../../../lib/domain/decks.js";
  import {
    STAGE_SET_MAX,
    STAGE_WORKSPACE_MAX,
    pickChips,
    settleSetName,
    stageItems,
    stageSlots,
    stageWorkspaces,
  } from "../../../lib/domain/onboardingSets.js";

  // ---- 已有程序集与新建表单 ----
  const existing = $derived(sets());
  /** 已有程序集时，点「再新建一个」才展开表单。 */
  let adding = $state(false);
  const showForm = $derived(existing.length === 0 || adding);

  let name = $state("");
  let hotkey = $state("");
  /** 设计约定：新建的程序集默认跟随隐藏热键与自动隐藏。 */
  let follow = $state(true);
  /** 单独勾的窗口（hwnd）与整个勾上的程序（programKey）。 */
  let pickWindows = $state([]);
  let pickPrograms = $state([]);
  let pickOpen = $state(false);
  /** 没选窗口就点了「创建程序集」：在表单里提示一句。 */
  let nudge = $state(false);

  const placeholderName = $derived(nextDeckName(existing, t, SET));
  const chips = $derived(pickChips(app.available, pickPrograms, pickWindows));
  const hasPicks = $derived(chips.length > 0);

  $effect(() => {
    if (hasPicks) nudge = false;
  });

  // 窗口列表还没取过（例如跳过了添加窗口那一步）就取一次；只在进入本步时取，不跟着列表反复触发。
  if (app.available.length === 0) refreshWindows().catch(() => {});

  const shownAvailable = $derived(
    applyListFilters(app.available, {
      showBackground: app.showBackground,
      showUntitled: app.showUntitled,
      search: app.search,
    }),
  );

  function openPicker() {
    pickOpen = true;
    refreshWindows().catch(() => {});
  }

  async function refreshPicker() {
    await refreshWindows().catch(() => {});
  }

  function removeChip(chip) {
    if (chip.kind === "program") pickPrograms = pickPrograms.filter((k) => k !== chip.key);
    else pickWindows = pickWindows.filter((h) => h !== chip.key);
  }

  /** 建好程序集：名称、切换键、跟随开关与选中的窗口一次写进配置，然后去下一步。 */
  function create() {
    if (!hasPicks) {
      nudge = true;
      return;
    }
    const id = addSet(name.trim(), hotkey);
    const set = id ? deckById(id) : null;
    if (!set) return;
    const windows = app.available.filter((w) => pickWindows.includes(w.hwnd));
    const programs = pickPrograms
      .map((key) => app.available.find((w) => programKey(w) === key))
      .filter(Boolean);
    const rules = addSelection(set, { programs, windows, live: app.available });
    updateDeck(set, {
      window_rules: rules.window_rules,
      process_rules: rules.process_rules,
      follow_main_hide: follow,
    });
    if (rules.skipped) toast(t("onboarding.sets.unidentified", { count: rules.skipped }), true);
    else toast(t("onboarding.sets.created", { name: deckName(set) }));
    next();
  }

  /** 已有程序集改名：失焦时落定，留空按程序集页的规则补名。 */
  function settle(set) {
    updateDeck(set, { name: settleSetName(set, set.name, sets(), t) });
  }

  function ruleSummary(set) {
    const r = deckRules(set);
    if (r.windows.length + r.processes.length === 0) return t("onboarding.sets.noRules");
    const parts = [];
    if (r.windows.length) parts.push(t("onboarding.sets.windowsCount", { n: r.windows.length }));
    if (r.processes.length) parts.push(t("onboarding.sets.processesCount", { n: r.processes.length }));
    return parts.join(" · ");
  }

  // ---- 迷你桌面（只是示意，不改配置） ----
  const tabs = $derived(stageWorkspaces(decks(), activeDeckId(), t));
  let demoTab = $state(0);
  let demoSetOn = $state(true);

  const SKELETON = [
    { title: "", path: "" },
    { title: "", path: "" },
  ];

  /** 每个工作区页签画哪几扇窗口：用它真实绑着的窗口，没有就画空白窗口。 */
  const tabWindows = $derived(
    tabs.map((tab) => {
      const items = stageItems(tab.deck, STAGE_WORKSPACE_MAX);
      const list = items.length ? items : SKELETON;
      return stageSlots("workspace", list.length).map((slot, i) => ({ ...slot, ...list[i] }));
    }),
  );

  /** 程序集那一侧：表单里正在选的窗口，或已有的第一个程序集。 */
  const stageSet = $derived(showForm ? null : existing[0]);
  const stageSetName = $derived(stageSet ? deckName(stageSet) : name.trim() || placeholderName);
  const setWindows = $derived.by(() => {
    const items = stageSet
      ? stageItems(stageSet, STAGE_SET_MAX)
      : chips.slice(0, STAGE_SET_MAX).map((c) => ({ title: c.label, path: c.path }));
    const list = items.length ? items : SKELETON;
    return stageSlots("set", list.length).map((slot, i) => ({ ...slot, ...list[i] }));
  });

  const otherTab = $derived(tabs[demoTab === 0 ? 1 : 0]);
  const taskbar = $derived(
    demoSetOn
      ? t("onboarding.sets.stageCollapsed", { name: otherTab.name })
      : t("onboarding.sets.stageSetHidden", { workspace: otherTab.name, set: stageSetName }),
  );
  const stageAria = $derived(
    t("onboarding.sets.stageAria", {
      workspace: tabs[demoTab].name,
      set: stageSetName,
      state: demoSetOn ? t("onboarding.sets.showing") : t("onboarding.sets.hidden"),
    }),
  );

  /** 页签是一组单选：左右方向键在两个之间换。 */
  function onTabKey(e) {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    demoTab = demoTab === 0 ? 1 : 0;
    e.currentTarget.parentElement?.querySelectorAll("[role=radio]")[demoTab]?.focus();
  }
</script>

{#snippet winIcon(path)}
  {#if path && app.icons[path]}
    <img alt="" src={app.icons[path]} />
  {:else}
    <IconAppWindow width="9" height="9" />
  {/if}
{/snippet}

{#snippet stageWin(w, inSet, on)}
  <div
    class="mw"
    class:set={inSet}
    class:off={!on}
    style:left="{w.x}%"
    style:top="{w.y}%"
    style:width="{w.w}%"
    style:height="{w.h}%"
  >
    <div class="mw-bar">
      <span class="mw-ic">{@render winIcon(w.path)}</span>
      <span class="mw-title">{w.title}</span>
      {#if inSet}<span class="mw-tag">{stageSetName}</span>{/if}
    </div>
    <div class="mw-body">
      <span class="mw-hero"></span>
      <span class="mw-line" style:width="80%"></span>
      <span class="mw-line" style:width="52%"></span>
    </div>
  </div>
{/snippet}

<StepFrame title={t("onboarding.sets.title")}>
  <div class="compare">
    <div class="term">
      <span class="term-ic" aria-hidden="true"><span class="dot on"></span><span class="dot"></span></span>
      <div>
        <p class="ob-section-title">{t("onboarding.sets.workspaceTerm")}</p>
        <p class="term-desc">{t("onboarding.sets.workspaceDesc1")}<br />{t("onboarding.sets.workspaceDesc2")}</p>
      </div>
    </div>
    <div class="term">
      <span class="term-ic" aria-hidden="true"><span class="mini-switch"><span></span></span></span>
      <div>
        <p class="ob-section-title">{t("onboarding.sets.setTerm")}</p>
        <p class="term-desc">{t("onboarding.sets.setDesc1")}<br />{t("onboarding.sets.setDesc2")}</p>
      </div>
    </div>
  </div>

  <div class="card">
    <div class="demo-bar">
      <span class="cap">{t("onboarding.sets.currentWorkspace")}</span>
      <div class="tabs" role="radiogroup" aria-label={t("onboarding.sets.currentWorkspace")}>
        {#each tabs as tab, i (tab.id)}
          <button
            type="button"
            role="radio"
            class="tab"
            class:on={demoTab === i}
            aria-checked={demoTab === i}
            tabindex={demoTab === i ? 0 : -1}
            onclick={() => (demoTab = i)}
            onkeydown={onTabKey}>{tab.name}</button
          >
        {/each}
      </div>
      <span class="ob-spacer"></span>
      <span class="cap">{t("onboarding.sets.setTerm")}</span>
      <button
        type="button"
        role="switch"
        class="demo-switch"
        class:on={demoSetOn}
        aria-checked={demoSetOn}
        aria-label={t("onboarding.sets.demoSwitchAria", { name: stageSetName })}
        onclick={() => (demoSetOn = !demoSetOn)}
      >
        <IconBlocks width="14" height="14" class="accent-ic" />
        <span class="ds-name">{stageSetName}</span>
        <span class="ds-track"><span class="ds-knob"></span></span>
        <span class="ds-state">{demoSetOn ? t("onboarding.sets.showing") : t("onboarding.sets.hidden")}</span>
      </button>
    </div>

    <div class="stage" role="img" aria-label={stageAria}>
      <div class="desk">
        {#each tabWindows as wins, ti (tabs[ti].id)}
          {#each wins as w, wi (wi)}
            {@render stageWin(w, false, demoTab === ti)}
          {/each}
        {/each}
        {#each setWindows as w, wi (wi)}
          {@render stageWin(w, true, demoSetOn)}
        {/each}
      </div>
      <div class="taskbar">
        <span class="tb-text">{taskbar}</span>
        <span class="tb-ic strong"></span><span class="tb-ic"></span><span class="tb-ic"></span>
      </div>
    </div>

    {#if existing.length > 0}
      <div class="section">
        <div class="section-head">
          <p class="ob-section-title">{t("onboarding.sets.existingTitle")}</p>
          <p class="hint">{t("onboarding.sets.existingHint")}</p>
        </div>
        <ul class="existing">
          {#each existing as set (set.id)}
            <li class="ex-row">
              <span class="ob-icon-tile" aria-hidden="true"><IconBlocks width="16" height="16" /></span>
              <TextBox
                bind:value={set.name}
                placeholder={deckName({ ...set, name: "" })}
                ariaLabel={t("onboarding.sets.nameAria")}
                width="200px"
                onblur={() => settle(set)}
              />
              {#if set.follow_main_hide}
                <span class="ob-badge">{t("onboarding.sets.followBadge")}</span>
              {/if}
              <span class="ob-spacer"></span>
              <span class="ex-meta">{ruleSummary(set)}</span>
            </li>
          {/each}
        </ul>
        {#if !adding}
          <div>
            <button type="button" class="ob-btn subtle add-another" onclick={() => (adding = true)}>
              <IconPlus width="14" height="14" />
              {t("onboarding.sets.addAnother")}
            </button>
          </div>
        {/if}
      </div>
    {/if}

    {#if showForm}
      <div class="section">
        <div class="form-row">
          <IconBlocks width="16" height="16" class="accent-ic" />
          <span class="cap">{t("onboarding.sets.newSet")}</span>
          <TextBox
            bind:value={name}
            placeholder={placeholderName}
            ariaLabel={t("onboarding.sets.nameAria")}
            maxlength={40}
            width="140px"
          />
          <div class="chips">
            {#each chips as chip (chip.id)}
              <span class="ob-chip chip" title={chip.label}>
                <span class="chip-ic">{@render winIcon(chip.path)}</span>
                <span class="chip-label">{chip.label}</span>
                <button
                  type="button"
                  class="chip-x"
                  aria-label={t("onboarding.sets.removeChip", { name: chip.label })}
                  onclick={() => removeChip(chip)}><IconX width="11" height="11" /></button
                >
              </span>
            {/each}
            <button
              type="button"
              class="chip-add"
              class:wide={!hasPicks}
              aria-label={t("onboarding.sets.addWindowsAria")}
              title={t("onboarding.sets.addWindows")}
              onclick={openPicker}
            >
              <IconPlus width="12" height="12" />
              {#if !hasPicks}<span>{t("onboarding.sets.addWindows")}</span>{/if}
            </button>
          </div>
        </div>
        {#if nudge}
          <p class="nudge" role="alert">{t("onboarding.sets.pickFirst")}</p>
        {/if}

        <div class="opts">
          <HotkeyRecorder
            bind:value={hotkey}
            icon={IconKeyboard}
            label={t("onboarding.sets.hotkey")}
            description={t("onboarding.sets.hotkeyDesc")}
            switches={false}
          />
          <SettingsCard label={t("onboarding.sets.follow")} description={t("onboarding.sets.followDesc")}>
            {#snippet control()}
              <ToggleSwitch bind:checked={follow} ariaLabel={t("onboarding.sets.follow")} />
            {/snippet}
          </SettingsCard>
        </div>
      </div>
    {/if}
  </div>

  {#snippet footer()}
    <button type="button" class="ob-btn secondary" onclick={back}>{t("onboarding.common.back")}</button>
    <span class="ob-spacer"></span>
    {#if showForm}
      <button type="button" class="ob-btn subtle" onclick={next}>{t("onboarding.sets.skip")}</button>
      <button type="button" class="ob-btn primary" aria-disabled={!hasPicks} onclick={create}>
        {t("onboarding.sets.create")}
      </button>
    {:else}
      <button type="button" class="ob-btn primary" onclick={next}>{t("onboarding.common.next")}</button>
    {/if}
  {/snippet}
</StepFrame>

<ContentDialog bind:open={pickOpen} title={t("onboarding.sets.pickTitle")}>
  <p class="hint pick-hint">{t("onboarding.sets.pickHint")}</p>
  <div class="picker">
    <WindowList
      title={t("onboarding.sets.windowsTitle")}
      windows={shownAvailable}
      bind:selected={pickWindows}
      bind:programs={pickPrograms}
      bind:search={app.search}
      bind:showBackground={app.showBackground}
      bind:showUntitled={app.showUntitled}
      onrefresh={refreshPicker}
    />
  </div>
  {#snippet footer()}
    <button type="button" class="btn primary" onclick={() => (pickOpen = false)}>{t("onboarding.sets.pickDone")}</button>
  {/snippet}
</ContentDialog>

<style>
  /* ---- 两栏对比 ---- */
  .compare {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 28px;
    padding: 0 20px;
  }
  .term {
    display: flex;
    align-items: flex-start;
    gap: 12px;
  }
  .term-ic {
    flex: none;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 6px 8px;
    border-radius: 10px;
    background: var(--ob-chip);
    box-shadow: 0 0 0 1px var(--ob-chip-ring);
  }
  .dot {
    width: 12px;
    height: 12px;
    box-sizing: border-box;
    border-radius: 50%;
    border: 1.5px solid var(--text-3);
  }
  .dot.on {
    border: 4px solid var(--accent);
  }
  .mini-switch {
    position: relative;
    width: 28px;
    height: 14px;
    border-radius: 7px;
    background: var(--accent);
  }
  .mini-switch span {
    position: absolute;
    right: 3px;
    top: 3px;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--ob-primary-ink);
  }
  .term-desc {
    margin: 2px 0 0;
    font-size: 13px;
    line-height: 20px;
    color: var(--text-2);
  }

  /* ---- 卡片：外观同 .ob-card，但不带 backdrop-filter（见文件头注释） ---- */
  .card {
    box-sizing: border-box;
    padding: 16px 18px 18px;
    border-radius: 20px;
    background: var(--ob-surface);
    box-shadow:
      0 0 0 1px var(--ob-surface-ring),
      var(--ob-surface-shadow);
    display: flex;
    flex-direction: column;
  }

  .cap {
    flex: none;
    font-size: 12px;
    color: var(--text-2);
    white-space: nowrap;
  }
  .hint {
    margin: 0;
    font-size: 12px;
    line-height: 16px;
    color: var(--text-2);
  }
  .card :global(.accent-ic) {
    flex: none;
    color: var(--accent);
  }

  .demo-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 10px;
    min-height: 34px;
  }
  .tabs {
    display: flex;
    padding: 2px;
    border-radius: 9px;
    background: color-mix(in srgb, var(--text) 5%, transparent);
  }
  .tab {
    height: 28px;
    max-width: 160px;
    padding: 0 14px;
    border-radius: 7px;
    font-size: 13px;
    font-weight: 600;
    color: var(--text-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    transition:
      background var(--dur-fast) var(--ease-standard),
      color var(--dur-fast) var(--ease-standard);
  }
  .tab.on {
    background: var(--ob-chip);
    color: var(--accent);
    box-shadow:
      0 1px 3px rgba(0, 0, 0, 0.12),
      0 0 0 1px var(--ob-chip-ring);
  }
  .tab:not(.on):hover {
    color: var(--text);
  }

  .demo-switch {
    height: 32px;
    padding: 0 10px 0 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    border-radius: 9px;
    background: var(--ob-chip);
    box-shadow: 0 0 0 1px var(--ob-chip-ring);
  }
  .ds-name {
    max-width: 120px;
    font-size: 13px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ds-track {
    position: relative;
    flex: none;
    width: 32px;
    height: 16px;
    border-radius: 8px;
    box-shadow: inset 0 0 0 1px var(--text-3);
    transition: background var(--dur-fast) var(--ease-standard);
  }
  .ds-knob {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--text-2);
    transition:
      left var(--dur-fast) var(--ease-standard),
      background var(--dur-fast) var(--ease-standard);
  }
  .demo-switch.on .ds-track {
    background: var(--accent);
    box-shadow: none;
  }
  .demo-switch.on .ds-knob {
    left: 19px;
    background: var(--ob-primary-ink);
  }
  .ds-state {
    min-width: 40px;
    font-size: 12px;
    color: var(--text-2);
    text-align: start;
    white-space: nowrap;
  }

  /* ---- 迷你桌面 ---- */
  .stage {
    position: relative;
    flex: none;
    margin-top: 12px;
    height: 120px;
    border-radius: 12px;
    overflow: hidden;
    background: radial-gradient(
      120% 140% at 85% 0%,
      color-mix(in srgb, var(--accent) 5%, var(--solid-bg)) 0%,
      color-mix(in srgb, var(--accent) 12%, var(--solid-bg)) 55%,
      color-mix(in srgb, var(--accent) 18%, var(--solid-bg)) 100%
    );
    box-shadow: inset 0 0 0 1px var(--ob-surface-ring);
  }
  .desk {
    position: absolute;
    inset: 0 0 24px;
  }
  /* 迷你窗口是叶子节点，里头没有弹窗，可以用 transform 做进出场 */
  .mw {
    position: absolute;
    box-sizing: border-box;
    border-radius: 8px;
    overflow: hidden;
    background: var(--solid-bg);
    box-shadow:
      0 0 0 1px var(--ob-chip-ring),
      0 12px 22px -12px rgba(0, 0, 0, 0.4);
    transition:
      opacity 0.3s var(--ease-standard),
      transform 0.3s var(--ease-standard);
  }
  .mw.set {
    box-shadow:
      0 0 0 1.5px color-mix(in srgb, var(--accent) 45%, transparent),
      0 12px 22px -12px rgba(0, 0, 0, 0.4);
  }
  .mw.off {
    opacity: 0;
    transform: translateY(10px) scale(0.94);
  }
  .mw-bar {
    height: 22px;
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 0 6px 0 8px;
    border-bottom: 1px solid var(--divider);
  }
  .mw-ic {
    flex: none;
    width: 14px;
    height: 14px;
    border-radius: 4px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: color-mix(in srgb, var(--text) 8%, transparent);
    color: var(--text-2);
  }
  .mw.set .mw-ic {
    background: var(--ob-tint);
    color: var(--accent);
  }
  .mw-ic img {
    width: 12px;
    height: 12px;
  }
  .mw-title {
    flex: 1;
    min-width: 0;
    font-size: 10px;
    line-height: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .mw-tag {
    flex: none;
    max-width: 48px;
    height: 14px;
    padding: 0 5px;
    border-radius: 7px;
    background: var(--ob-tint);
    color: var(--accent);
    font-size: 9px;
    line-height: 14px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .mw-body {
    padding: 7px 8px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .mw-hero {
    display: block;
    height: 32px;
    border-radius: 4px;
    background: color-mix(in srgb, var(--text) 7%, transparent);
  }
  .mw.set .mw-hero {
    background: var(--ob-tint);
  }
  .mw-line {
    display: block;
    height: 5px;
    border-radius: 3px;
    background: color-mix(in srgb, var(--text) 7%, transparent);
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
    background: color-mix(in srgb, var(--solid-bg) 80%, transparent);
    border-top: 1px solid var(--divider);
  }
  .tb-text {
    position: absolute;
    left: 10px;
    right: calc(50% + 32px);
    font-size: 11px;
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tb-ic {
    width: 12px;
    height: 12px;
    border-radius: 3px;
    background: color-mix(in srgb, var(--text) 10%, transparent);
  }
  .tb-ic.strong {
    background: color-mix(in srgb, var(--text) 16%, transparent);
  }

  /* ---- 下半：已有程序集 / 新建表单 ---- */
  .section {
    margin-top: 10px;
    padding-top: 10px;
    border-top: 1px solid var(--divider);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .section + .section {
    margin-top: 4px;
  }
  .section-head {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .existing {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .ex-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 10px;
  }
  .ex-meta {
    font-size: 12px;
    color: var(--text-2);
  }
  .add-another {
    height: 32px;
    padding: 0 10px;
    margin-left: -10px;
    color: var(--accent);
  }

  .form-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    min-height: 30px;
  }
  .chips {
    flex: 1 1 200px;
    min-width: 0;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin-left: 6px;
  }
  .chip {
    max-width: 200px;
    padding-right: 4px;
  }
  .chip-ic {
    flex: none;
    width: 18px;
    height: 18px;
    border-radius: 5px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--ob-tint);
    color: var(--accent);
  }
  .chip-ic img {
    width: 14px;
    height: 14px;
  }
  .chip-label {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chip-x {
    flex: none;
    width: 18px;
    height: 18px;
    border-radius: 9px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-2);
  }
  .chip-x:hover {
    background: var(--subtle-hover);
    color: var(--text);
  }
  .chip-add {
    flex: none;
    min-width: 26px;
    height: 26px;
    padding: 0;
    box-sizing: border-box;
    border-radius: 13px;
    border: 1px dashed var(--text-3);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    color: var(--text-2);
    font-size: 12px;
  }
  .chip-add.wide {
    padding: 0 10px 0 8px;
  }
  .chip-add:hover {
    border-color: var(--accent);
    color: var(--accent);
  }
  .nudge {
    margin: -4px 0 0 24px;
    font-size: 12px;
    line-height: 16px;
    color: var(--warn);
    font-weight: 600;
  }

  /* 热键与「跟随隐藏」两张设置卡：宽窗口并排，默认窗口尺寸下整步一屏放下。 */
  .opts {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 10px;
  }
  @media (min-width: 900px) {
    .opts {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      align-items: stretch;
    }
  }

  /* ---- 选窗口的对话框 ---- */
  .pick-hint {
    margin-bottom: 10px;
  }
  .picker {
    height: min(52vh, 400px);
    display: flex;
    flex-direction: column;
  }

  @media (max-width: 760px) {
    .compare {
      gap: 16px;
      padding: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .mw,
    .tab,
    .ds-track,
    .ds-knob {
      transition: none;
    }
    .mw.off {
      transform: none;
    }
  }
</style>
