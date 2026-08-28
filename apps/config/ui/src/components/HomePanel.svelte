<script>
  // 工作区首页：上 5/6 为堆叠卡片轮播（每次聚焦一个工作区，左右切换），
  // 卡片内以线框图 + 图标展示其窗口/进程的堆叠关系；下 1/6 左侧为配置徽章，
  // 右侧为「查看完整配置」与「修改其他配置」两个入口。
  import { onMount } from "svelte";
  import IconChevronLeft from "~icons/lucide/chevron-left";
  import IconChevronRight from "~icons/lucide/chevron-right";
  import IconPlus from "~icons/lucide/plus";
  import IconTrash from "~icons/lucide/trash-2";
  import IconKeyboard from "~icons/lucide/keyboard";
  import IconAppWindow from "~icons/lucide/app-window";
  import IconBoxes from "~icons/lucide/boxes";
  import IconRegex from "~icons/lucide/regex";
  import IconMouse from "~icons/lucide/mouse";
  import IconTimer from "~icons/lucide/timer";
  import IconCheck from "~icons/lucide/check";
  import IconSnowflake from "~icons/lucide/snowflake";
  import ContentDialog from "./fluent/ContentDialog.svelte";
  import TextBox from "./fluent/TextBox.svelte";
  import HotkeyRecorder from "./HotkeyRecorder.svelte";
  import { app } from "../lib/state.svelte.js";
  import { t } from "../lib/i18n.svelte.js";
  import {
    activeDeckId,
    addDeck,
    deckName,
    deckRules,
    deckScope,
    decks,
    ensureDecks,
    removeDeck,
    switchDeck,
  } from "../lib/decks.svelte.js";
  import {
    cascadeStyle,
    DEFAULT_DECK_ID,
    itemLabel,
    mouseEnabled,
    previewItems,
  } from "../lib/decks.js";

  /** 轮播中聚焦的工作区下标。 */
  let selected = $state(0);
  let configOpen = $state(false);
  let deleteOpen = $state(false);
  // 直达热键暂只存组合本身；钩子/吞键开关等核心支持时再入配置。
  let hotkeyHook = $state(false);
  let hotkeyIntercept = $state(false);

  const list = $derived(decks());
  const count = $derived(list.length);
  const current = $derived(list[selected] ?? null);
  const isActive = $derived(!!current && current.id === activeDeckId());
  const rules = $derived(current ? deckRules(current) : { windows: [], processes: [] });
  // 徽章反映所看那个工作区的设置，未启用的读它自己存下的那份。
  const scope = $derived(current ? deckScope(current) : {});

  // 列表缩短（删除）后聚焦位置回夹到合法范围。
  $effect(() => {
    if (count > 0 && selected >= count) selected = count - 1;
  });

  onMount(() => {
    // 真实环境由后端归一播种；浏览器预览的 mock 配置在此兜底。
    ensureDecks();
    const i = list.findIndex((d) => d.id === activeDeckId());
    if (i >= 0) selected = i;
  });

  function prev() {
    if (count > 1) selected = (selected - 1 + count) % count;
  }
  function next() {
    if (count > 1) selected = (selected + 1) % count;
  }

  /** 方向键切换；输入框内或弹窗打开时不抢键。 */
  function onKey(e) {
    if (app.tab !== "home" || configOpen || deleteOpen) return;
    if (e.target.closest?.("input, textarea, [contenteditable]")) return;
    if (e.key === "ArrowLeft") prev();
    else if (e.key === "ArrowRight") next();
  }

  function activate() {
    if (current) switchDeck(current.id);
  }

  /** 修改其他配置：启用该工作区后跳到绑定页（顶层配置即其配置）。 */
  function editConfig() {
    if (!current) return;
    if (!isActive) switchDeck(current.id);
    app.tab = "binding";
  }

  function addNew() {
    if (!addDeck()) return;
    selected = decks().length - 1;
    configOpen = true;
  }

  function confirmDelete() {
    if (current && removeDeck(current.id)) {
      deleteOpen = false;
      configOpen = false;
    }
  }

  const previewOf = (deck) => previewItems(deckRules(deck));

  const mouseOn = $derived(mouseEnabled(scope));
</script>

<svelte:window onkeydown={onKey} />

<div class="home">
  <section class="stage" aria-label={t("home.deckAria")}>
    <button
      class="arrow left"
      title={t("home.prev")}
      aria-label={t("home.prev")}
      disabled={count < 2}
      onclick={prev}
    >
      <IconChevronLeft width="20" height="20" />
    </button>

    <div class="viewport">
      {#each list as deck, i (deck.id)}
        {@const k = i - selected}
        {@const ak = Math.abs(k)}
        {@const p = previewOf(deck)}
        <article
          class="deck-card"
          class:front={k === 0}
          style="--k: {k}; --ak: {ak}; z-index: {20 - ak}; opacity: {ak > 2 ? 0 : 1 - ak * 0.28};"
          style:pointer-events={ak > 2 ? "none" : "auto"}
          aria-hidden={k !== 0}
          onclick={() => (selected = i)}
        >
          <header class="deck-head">
            <span class="deck-index type-caption">{i + 1}</span>
            <h2 class="type-body-strong deck-name">{deckName(deck)}</h2>
            {#if deck.id === activeDeckId()}
              <span class="chip on"><IconCheck width="12" height="12" />{t("home.active")}</span>
            {/if}
          </header>

          <div class="preview">
            {#if p.shown.length === 0}
              <div class="empty">
                <p class="hint">{t("home.empty")}</p>
                {#if k === 0}
                  <button class="btn" onclick={editConfig}>{t("home.goBind")}</button>
                {/if}
              </div>
            {:else}
              {#each p.shown as item, j}
                <div
                  class="mini-win"
                  class:process={item.kind === "process"}
                  style={cascadeStyle(j, p.shown.length)}
                >
                  <div class="mw-bar">
                    {#if app.icons[item.rule.path]}
                      <img class="mw-ico" src={app.icons[item.rule.path]} alt="" />
                    {:else if item.rule.regex != null}
                      <IconRegex width="12" height="12" />
                    {:else if item.kind === "process"}
                      <IconBoxes width="12" height="12" />
                    {:else}
                      <IconAppWindow width="12" height="12" />
                    {/if}
                    <span class="mw-title">{itemLabel(item)}</span>
                    <span class="mw-dots" aria-hidden="true"><i></i><i></i><i></i></span>
                  </div>
                  <div class="mw-body">
                    <span class="sk w-60"></span>
                    <span class="sk w-40"></span>
                  </div>
                </div>
              {/each}
              {#if p.extra > 0}
                <span class="chip extra">+{p.extra}</span>
              {/if}
            {/if}
          </div>
        </article>
      {/each}
    </div>

    <button
      class="arrow right"
      title={t("home.next")}
      aria-label={t("home.next")}
      disabled={count < 2}
      onclick={next}
    >
      <IconChevronRight width="20" height="20" />
    </button>
  </section>

  <div class="dots" role="tablist" aria-label={t("home.deckAria")}>
    {#each list as deck, i (deck.id)}
      <button
        class="dot"
        class:sel={i === selected}
        role="tab"
        aria-selected={i === selected}
        title={deckName(deck)}
        onclick={() => (selected = i)}
      ></button>
    {/each}
    <button class="add" title={t("home.add")} aria-label={t("home.add")} onclick={addNew}>
      <IconPlus width="14" height="14" />
    </button>
  </div>

  {#if current}
    <footer class="bar">
      <div class="badges">
        {#if isActive}
          <span class="chip on"><IconCheck width="12" height="12" />{t("home.active")}</span>
        {:else}
          <button class="chip act" onclick={activate}>{t("home.activate")}</button>
        {/if}
        <span class="chip" title={t("home.deckHotkey")}>
          <IconKeyboard width="12" height="12" />
          {current.hotkey || t("home.hotkeyUnset")}
        </span>
        <span class="chip">
          <IconAppWindow width="12" height="12" />
          {t("home.windowCount", { n: rules.windows.length })}
        </span>
        <span class="chip">
          <IconBoxes width="12" height="12" />
          {t("home.processCount", { n: rules.processes.length })}
        </span>
        <span class="chip" class:off={!scope.hide_hotkey}>
          <IconKeyboard width="12" height="12" />
          {t("home.hideHotkeyBadge", { key: scope.hide_hotkey || t("common.empty") })}
        </span>
        <span class="chip" class:off={!scope.freeze_after_hide}>
          <IconSnowflake width="12" height="12" />
          {t("home.freezeBadge")}
          {t(scope.freeze_after_hide ? "common.on" : "common.off")}
        </span>
        <span class="chip" class:off={!mouseOn}>
          <IconMouse width="12" height="12" />
          {t("home.mouseBadge")} {t(mouseOn ? "common.on" : "common.off")}
        </span>
        <span class="chip" class:off={!scope.auto_hide_enabled}>
          <IconTimer width="12" height="12" />
          {t("home.autoHideBadge")}
          {scope.auto_hide_enabled
            ? t("home.autoHideMinutes", { n: scope.auto_hide_time })
            : t("common.off")}
        </span>
      </div>
      <div class="actions">
        <button class="btn" onclick={() => (configOpen = true)}>{t("home.viewConfig")}</button>
        <button class="btn primary" onclick={editConfig}>{t("home.editConfig")}</button>
      </div>
    </footer>
  {/if}
</div>

{#if current}
  <ContentDialog title={t("home.configTitle")} bind:open={configOpen}>
    <div class="cfg">
      <label class="cfg-row">
        <span class="cfg-label">{t("home.name")}</span>
        <TextBox
          bind:value={current.name}
          placeholder={t(current.id === DEFAULT_DECK_ID ? "home.defaultDeck" : "home.unnamed")}
          width="240px"
        />
      </label>

      <HotkeyRecorder
        icon={IconKeyboard}
        label={t("home.deckHotkey")}
        bind:value={current.hotkey}
        bind:hook={hotkeyHook}
        bind:intercept={hotkeyIntercept}
      />
      <p class="hint">{t("home.futureHint")}</p>
      <p class="hint">{t("home.scopeHint")}</p>

      <h4 class="type-body-strong cfg-title">
        {t("home.windowRules")}
        <span class="muted">{rules.windows.length}</span>
      </h4>
      {#if rules.windows.length === 0}
        <p class="hint">{t("common.empty")}</p>
      {:else}
        <ul class="rule-list">
          {#each rules.windows as r}
            <li>
              {#if r.regex != null}<IconRegex width="12" height="12" />{:else}<IconAppWindow width="12" height="12" />{/if}
              <span>{r.regex ?? (r.title || r.process)}</span>
            </li>
          {/each}
        </ul>
      {/if}

      <h4 class="type-body-strong cfg-title">
        {t("home.processRules")}
        <span class="muted">{rules.processes.length}</span>
      </h4>
      {#if rules.processes.length === 0}
        <p class="hint">{t("common.empty")}</p>
      {:else}
        <ul class="rule-list">
          {#each rules.processes as r}
            <li>
              {#if r.regex != null}<IconRegex width="12" height="12" />{:else}<IconBoxes width="12" height="12" />{/if}
              <span>{r.regex ?? (r.process || r.path)}</span>
            </li>
          {/each}
        </ul>
      {/if}
    </div>

    {#snippet footer()}
      {#if count > 1}
        <button class="btn danger" onclick={() => (deleteOpen = true)}>
          <IconTrash width="14" height="14" />
          {t("home.delete")}
        </button>
      {/if}
      <button class="btn" onclick={editConfig}>{t("home.editInBinding")}</button>
      <button class="btn primary" onclick={() => (configOpen = false)}>{t("common.close")}</button>
    {/snippet}
  </ContentDialog>

  <ContentDialog title={t("home.deleteTitle")} bind:open={deleteOpen}>
    <p>{t("home.deleteConfirm", { name: deckName(current) })}</p>
    {#snippet footer()}
      <button class="btn danger" onclick={confirmDelete}>{t("home.delete")}</button>
      <button class="btn primary" onclick={() => (deleteOpen = false)}>{t("common.cancel")}</button>
    {/snippet}
  </ContentDialog>
{/if}

<style>
  .home {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  /* 上 5/6：卡片舞台。可压缩，把空间让给徽章换行后变高的底栏。 */
  .stage {
    flex: 5 1 0;
    min-height: 0;
    position: relative;
    display: flex;
    align-items: stretch;
  }

  .viewport {
    flex: 1;
    position: relative;
    display: grid;
    place-items: center;
    min-width: 0;
    overflow: hidden;
  }

  .deck-card {
    position: absolute;
    width: min(620px, 78%);
    height: 86%;
    display: flex;
    flex-direction: column;
    background: var(--card);
    border: 1px solid var(--stroke);
    border-radius: var(--r-overlay);
    box-shadow: var(--shadow-flyout);
    transform: translateX(calc(var(--k) * 60px)) scale(calc(1 - var(--ak) * 0.07));
    transition:
      transform var(--dur-slow) var(--ease-standard),
      opacity var(--dur-slow) var(--ease-standard);
    cursor: pointer;
    overflow: hidden;
  }
  .deck-card.front {
    cursor: default;
    background: var(--solid-bg);
  }
  /* 只有当前卡露出内容，邻卡一律只留一片轮廓。
     位移按层数递增，隔两位的卡片反而比近邻更靠外，
     内容不藏起来的话，最外侧漏出的标题会是隔位工作区的。 */
  .deck-card:not(.front) .deck-head,
  .deck-card:not(.front) .preview {
    opacity: 0;
  }
  .deck-head,
  .preview {
    transition: opacity var(--dur-slow) var(--ease-standard);
  }

  .deck-head {
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 14px 18px 10px;
  }
  .deck-index {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: var(--subtle-hover);
    color: var(--text-2);
  }
  .deck-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* 线框预览区 */
  .preview {
    flex: 1;
    position: relative;
    margin: 0 18px 16px;
    border: 1px dashed var(--stroke);
    border-radius: var(--r-control);
    background: var(--card-2);
    min-height: 0;
    overflow: hidden;
  }

  .empty {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
  }

  .mini-win {
    position: absolute;
    width: 46%;
    height: 55%;
    display: flex;
    flex-direction: column;
    background: var(--solid-bg);
    border: 1px solid var(--stroke);
    border-radius: 6px;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.12);
  }
  .mw-bar {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    border-bottom: 1px solid var(--divider);
    color: var(--text-2);
    font-size: 11px;
    line-height: 16px;
  }
  /* 进程规则：标题栏斜纹提示「整组进程」而非单个窗口 */
  .mini-win.process .mw-bar {
    background: repeating-linear-gradient(
      -45deg,
      transparent 0 6px,
      var(--subtle-hover) 6px 12px
    );
  }
  .mw-ico {
    width: 14px;
    height: 14px;
  }
  .mw-title {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text);
  }
  .mw-dots {
    margin-left: auto;
    display: inline-flex;
    gap: 3px;
  }
  .mw-dots i {
    width: 4px;
    height: 4px;
    border-radius: 50%;
    background: var(--stroke);
  }
  .mw-body {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px;
  }
  .sk {
    height: 6px;
    border-radius: 3px;
    background: var(--subtle-hover);
  }
  .sk.w-60 {
    width: 60%;
  }
  .sk.w-40 {
    width: 40%;
  }

  .chip.extra {
    position: absolute;
    right: 10px;
    bottom: 10px;
    z-index: 30;
  }

  /* 左右切换键 */
  .arrow {
    flex: none;
    align-self: center;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 40px;
    height: 40px;
    margin: 0 2px;
    border-radius: 50%;
    color: var(--text-2);
    transition: background var(--dur-fast) var(--ease-standard);
    z-index: 30;
  }
  .arrow:hover:not(:disabled) {
    background: var(--subtle-hover);
    color: var(--text);
  }
  .arrow:active:not(:disabled) {
    background: var(--subtle-pressed);
  }
  .arrow:disabled {
    opacity: 0.35;
  }

  /* 指示点 + 新建 */
  .dots {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 8px 0;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--stroke);
    transition:
      background var(--dur-fast) var(--ease-standard),
      scale var(--dur-fast) var(--ease-standard);
  }
  .dot:hover {
    background: var(--text-2);
  }
  .dot.sel {
    background: var(--accent);
    scale: 1.25;
  }
  .add {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    margin-left: 4px;
    border-radius: 50%;
    border: 1px dashed var(--stroke);
    color: var(--text-2);
    transition: background var(--dur-fast) var(--ease-standard);
  }
  .add:hover {
    background: var(--subtle-hover);
    color: var(--text);
  }

  /* 下 1/6：徽章 + 操作。与 .stage 同取 0 基准，5:1 才精确成立；
     basis 若取内容高，剩余空间会按比例再分一次，底栏被撑出一片空洞。
     窄窗口下徽章换行超过 1/6 时由 min-content 顶开，不会压住指示点那一行。 */
  .bar {
    flex: 1 1 0;
    min-height: min-content;
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: 8px 16px;
    padding: 8px 4px 4px;
  }
  .badges {
    flex: 1 1 320px;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 10px;
    border-radius: 999px;
    border: 1px solid var(--stroke);
    background: var(--card);
    color: var(--text-2);
    font-size: 12px;
    line-height: 18px;
    white-space: nowrap;
  }
  .chip.on {
    border-color: transparent;
    background: var(--accent);
    color: var(--on-accent);
  }
  .chip.off {
    opacity: 0.6;
  }
  .chip.act {
    cursor: pointer;
    border-color: var(--accent);
    color: var(--accent);
    transition: background var(--dur-fast) var(--ease-standard);
  }
  .chip.act:hover {
    background: var(--subtle-hover);
  }
  .actions {
    flex: none;
    display: flex;
    gap: 8px;
  }

  /* 完整配置弹窗 */
  .cfg {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .cfg-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .cfg-title {
    display: flex;
    align-items: baseline;
    gap: 8px;
    margin-top: 8px;
  }
  .rule-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .rule-list li {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    border: 1px solid var(--divider);
    border-radius: var(--r-control);
    background: var(--card);
    color: var(--text);
  }
  .rule-list li span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .btn.danger {
    color: #d13438;
    border-color: currentColor;
    margin-right: auto;
  }
</style>
