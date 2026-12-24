<script>
  // 工作区首页：堆叠卡片轮播，每次聚焦一个工作区；它的状态与「配置 / 启用」放在卡片页脚里。
  import { onMount, tick } from "svelte";
  import IconChevronLeft from "~icons/lucide/chevron-left";
  import IconChevronRight from "~icons/lucide/chevron-right";
  import IconChevronDown from "~icons/lucide/chevron-down";
  import IconPlus from "~icons/lucide/plus";
  import IconKeyboard from "~icons/lucide/keyboard";
  import IconAppWindow from "~icons/lucide/app-window";
  import IconCheck from "~icons/lucide/check";
  import IconSettings2 from "~icons/lucide/settings-2";
  import IconSlidersHorizontal from "~icons/lucide/sliders-horizontal";
  import IconEyeOff from "~icons/lucide/eye-off";
  import IconHourglass from "~icons/lucide/hourglass";
  import IconPin from "~icons/lucide/pin";
  import DeckManagerDialog from "../modals/DeckManager.svelte";
  import PinnedWindowsDialog from "../modals/PinnedWindows.svelte";
  import DeckPreview from "../widgets/DeckPreview.svelte";
  import GuardMark from "../widgets/GuardMark.svelte";
  import ContentDialog from "../fluent/ContentDialog.svelte";
  import InfoBar from "../fluent/InfoBar.svelte";
  import Flyout from "../fluent/Flyout.svelte";
  import TextBox from "../fluent/TextBox.svelte";
  import HotkeyRecorder from "../widgets/HotkeyRecorder.svelte";
  import {app, enterDeck} from "../../lib/stores/app.svelte.js";
  import {comboText} from "../../lib/stores/keylabels.svelte.js";
  import {toast} from "../../lib/stores/toast.svelte.js";
  import { t } from "../../lib/stores/i18n.svelte.js";
  import {
    activeDeckId,
    addDeck,
    addDeckFromWindows,
    deckById,
    deckName,
    deckRules,
    decks,
    effectiveScope,
    ensureDecks,
    rulesCoveredByHiddenSets,
    sets,
    switchDeck,
  } from "../../lib/stores/decks.svelte.js";
  import {setEditingDeck} from "../../lib/stores/editing.svelte.js";
  import {refreshWindows} from "../../lib/stores/windows.svelte.js";
  import {pinnedWindows, refreshTemporary, temporaryOf} from "../../lib/stores/temporary.svelte.js";
  import {capturable, mainHideUnbound, nextDeckName} from "../../lib/domain/decks.js";
  import {overriddenCount} from "../../lib/domain/scopeView.js";
  import {moveActive} from "../../lib/ui/listbox.js";
  import {closeOnFocusOut} from "../../lib/ui/modal.js";

  /** 轮播中聚焦的工作区下标。 */
  let selected = $state(0);

  /** 新建对话框：名称与直达热键。 */
  let createOpen = $state(false);
  let newName = $state("");
  let newHotkey = $state("");
  /** 工作区管理弹窗：排序与删除都在里面。 */
  let manageOpen = $state(false);
  /** 常驻窗口弹窗。 */
  let pinnedOpen = $state(false);
  const pinnedCount = $derived(pinnedWindows().length);

  /** 「新建工作区 ▾」菜单。 */
  let menuOpen = $state(false);
  let menuBtn = $state(null);
  let menu = $state(null);

  /** 卡片舞台；启用后靠它找回当前卡的「配置」按钮。 */
  let viewport = $state(null);

  const list = $derived(decks());
  const count = $derived(list.length);
  const current = $derived(list[selected] ?? null);

  /** 启用的工作区；按隐藏热键藏不到任何窗口时要提醒去绑定。 */
  const active = $derived(deckById(activeDeckId()));
  const unbound = $derived(mainHideUnbound(active, effectiveScope(active), sets()));

  // 列表缩短（删除）后聚焦位置回夹到合法范围。
  $effect(() => {
    if (count > 0 && selected >= count) selected = count - 1;
  });

  onMount(() => {
    // 真实环境由后端归一播种；浏览器预览的 mock 配置在此兜底。
    ensureDecks();
    const i = list.findIndex((d) => d.id === activeDeckId());
    if (i >= 0) selected = i;
    refreshTemporary();
  });

  function prev() {
    if (count > 1) selected = (selected - 1 + count) % count;
  }
  function next() {
    if (count > 1) selected = (selected + 1) % count;
  }

  /** 方向键切换；输入框内或弹窗、菜单打开时不抢键。 */
  function onKey(e) {
    if (app.tab !== "home" || createOpen || manageOpen || pinnedOpen || menuOpen) return;
    if (e.target.closest?.("input, textarea, [contenteditable]")) return;
    if (e.key === "ArrowLeft") prev();
    else if (e.key === "ArrowRight") next();
  }

  /** 启用后「启用」按钮随即卸载，焦点移到同一张卡的「配置」上；在等访问密码时还没切换，焦点不动。 */
  async function activate(deck) {
    if (!switchDeck(deck.id)) return;
    await tick();
    viewport?.querySelector(".deck-card.front .configure")?.focus();
  }

  /** 打开这个工作区的配置页，不启用它。 */
  function openDeck(deck = current, tab = undefined) {
    if (!deck) return;
    setEditingDeck(deck.id);
    enterDeck(tab);
  }

  // --- 新建菜单 ---

  function toggleMenu() {
    menuOpen = !menuOpen;
    if (menuOpen) focusItem(0);
  }

  /** 菜单挂上后聚焦第 i 项，-1 为末项。 */
  async function focusItem(i) {
    await tick();
    const items = menu?.querySelectorAll("[role=menuitem]") ?? [];
    items[i < 0 ? items.length - 1 : i]?.focus();
  }

  /** 触发按钮上按 ↓ / ↑ 展开，并聚焦首项 / 末项。 */
  function onMenuBtnKey(e) {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    menuOpen = true;
    focusItem(e.key === "ArrowDown" ? 0 : -1);
  }

  /** 菜单里 ↑↓ / Home / End 移动焦点。 */
  function onMenuKey(e) {
    const items = [...menu.querySelectorAll("[role=menuitem]")];
    const to = moveActive(e.key, items.indexOf(document.activeElement), items.length);
    if (to === null) return;
    e.preventDefault();
    items[to].focus();
  }

  function pick(action) {
    menuOpen = false;
    action();
  }

  // --- 新建 ---

  function openCreate() {
    newName = "";
    newHotkey = "";
    createOpen = true;
  }

  /** 建好、聚焦过去，并直接进它的配置页。不启用它。 */
  function confirmCreate() {
    const id = addDeck(newName.trim(), newHotkey);
    if (!id) return;
    createOpen = false;
    selected = decks().length - 1;
    openDeck(deckById(id));
  }

  /** 用当前窗口新建工作区，并在轮播里聚焦它。 */
  async function createFromWindows() {
    await refreshWindows().catch(() => {});
    const id = addDeckFromWindows(capturable(app.available, app.config.whitelist));
    if (!id) return toast(t("home.captureNone"), true);
    selected = decks().length - 1;
    toast(t("home.capturedInto", { name: deckName(deckById(id)) }));
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="home">
  <div class="toolbar">
    <span class="menu-root" onfocusout={closeOnFocusOut(() => (menuOpen = false))}>
      <button
        bind:this={menuBtn}
        class="mini"
        aria-haspopup="menu"
        aria-expanded={menuOpen}
        onclick={toggleMenu}
        onkeydown={onMenuBtnKey}
      >
        <IconPlus width="14" height="14" />
        {t("home.add")}
        <IconChevronDown width="12" height="12" />
      </button>
      <Flyout bind:open={menuOpen} anchor={menuBtn} align="end" minWidth={160} role="presentation">
        <div
          bind:this={menu}
          class="menu"
          role="menu"
          tabindex="-1"
          aria-label={t("home.add")}
          onkeydown={onMenuKey}
        >
          <button class="item" role="menuitem" tabindex="-1" onclick={() => pick(openCreate)}>
            {t("home.newBlank")}
          </button>
          <button class="item" role="menuitem" tabindex="-1" onclick={() => pick(createFromWindows)}>
            {t("home.newFromWindows")}
          </button>
        </div>
      </Flyout>
    </span>
    <button class="mini" aria-haspopup="dialog" onclick={() => (pinnedOpen = true)}>
      <IconPin width="14" height="14" />
      {t("pinned.title")}
      {#if pinnedCount > 0}<span class="mini-count">{pinnedCount}</span>{/if}
    </button>
    <button class="mini" onclick={() => (manageOpen = true)}>
      <IconSettings2 width="14" height="14" />
      {t("home.manage")}
    </button>
  </div>

  {#if unbound}
    <div class="unbound">
      <InfoBar severity="warning" title={t("home.unboundTitle")}>
        <div class="unbound-row">
          <span>{t("home.unboundDesc", { name: deckName(active) })}</span>
          <button class="mini" onclick={() => openDeck(active, "binding")}>{t("home.unboundAction")}</button>
        </div>
      </InfoBar>
    </div>
  {/if}

  <section aria-label={t("home.deckAria")} class="stage">
    <button
      class="arrow left"
      title={t("home.prev")}
      aria-label={t("home.prev")}
      disabled={count < 2}
      onclick={prev}
    >
      <IconChevronLeft width="20" height="20" />
    </button>

    <div bind:this={viewport} class="viewport">
      {#each list as deck, i (deck.id)}
        {@const k = i - selected}
        {@const ak = Math.abs(k)}
        {@const active = deck.id === activeDeckId()}
        {@const rules = deckRules(deck)}
        {@const overrideTotal = overriddenCount(effectiveScope(deck), deck.overrides, t)}
        {@const covered = rulesCoveredByHiddenSets(deck)}
        {@const temps = temporaryOf(deck.id).length}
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
            <GuardMark group={deck} />
          </header>

          <div class="preview-slot">
            <DeckPreview {deck} onbind={k === 0 ? () => openDeck(deck, "binding") : null} />
          </div>

          <!-- 状态与主操作跟着卡片走；非当前卡的页脚看不见，inert 让它也不进 Tab 序列 -->
          <footer class="deck-foot" inert={k !== 0}>
            <div class="badges">
              {#if active}
                <span class="chip on"><IconCheck width="12" height="12" />{t("home.active")}</span>
              {/if}
              <span class="chip" title={t("home.deckHotkey")}>
                <IconKeyboard width="12" height="12" />
                {comboText(deck.hotkey) || t("home.hotkeyUnset")}
              </span>
              <span class="chip">
                <IconAppWindow width="12" height="12" />
                {t("deckHome.counts", { w: rules.windows.length, p: rules.processes.length })}
              </span>
              {#if covered > 0}
                <!-- 这些窗口属于这个工作区，但所在的窗口组隐藏着，切过来也不会出现 -->
                <button class="chip link" onclick={() => (app.tab = "sets")} title={t("home.coveredBySetsTitle")}>
                  <IconEyeOff width="12" height="12" />
                  {t("home.coveredBySets", { n: covered })}
                </button>
              {/if}
              {#if temps > 0}
                <!-- 启用期间新开、还没绑定的窗口；在概览里逐个决定去留 -->
                <button class="chip link" onclick={() => openDeck(deck)}>
                  <IconHourglass width="12" height="12" />
                  {t("home.temporaryCount", { n: temps })}
                </button>
              {/if}
              {#if overrideTotal > 0}
                <span class="chip">
                  <IconSlidersHorizontal width="12" height="12" />
                  {t("home.overriddenCount", { n: overrideTotal })}
                </span>
              {/if}
            </div>
            <div class="actions">
              <button class="btn configure" class:primary={active} onclick={() => openDeck(deck)}>
                {t("home.configure")}
              </button>
              {#if !active}
                <button class="btn primary" onclick={() => activate(deck)}>{t("deck.activate")}</button>
              {/if}
            </div>
          </footer>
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
        aria-label={deckName(deck)}
        title={deckName(deck)}
        onclick={() => (selected = i)}
      ></button>
    {/each}
  </div>
</div>

<DeckManagerDialog bind:open={manageOpen}/>
<PinnedWindowsDialog bind:open={pinnedOpen}/>

<ContentDialog bind:open={createOpen} title={t("home.createTitle")}>
  <div class="create">
    <label class="name-row">
      <span>{t("home.name")}</span>
      <TextBox bind:value={newName} placeholder={nextDeckName(list, t)} width="240px"/>
    </label>
    <HotkeyRecorder
      bind:value={newHotkey}
      description={t("home.deckHotkeyDesc")}
      icon={IconKeyboard}
      label={t("home.deckHotkey")}
      switches={false}
    />
  </div>
  {#snippet footer()}
    <button class="btn" onclick={() => (createOpen = false)}>{t("common.cancel")}</button>
    <button class="btn primary" onclick={confirmCreate}>{t("home.create")}</button>
  {/snippet}
</ContentDialog>

<style>
  .home {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .toolbar {
    flex: none;
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }

  .unbound {
    flex: none;
    margin-top: 12px;
  }
  .unbound-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .unbound-row .mini {
    flex: none;
  }

  .menu {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .item {
    min-height: 32px;
    padding: 6px 12px;
    border-radius: var(--r-control);
    text-align: start;
    white-space: nowrap;
    transition: background var(--dur-fast) var(--ease-standard);
  }
  .item:hover,
  .item:focus-visible {
    background: var(--subtle-hover);
  }
  .item:active {
    background: var(--subtle-pressed);
    color: var(--text-2);
  }

  /* 卡片舞台吃掉工具条与指示点之外的全部高度 */
  .stage {
    flex: 1 1 0;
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
    height: 90%;
    display: flex;
    flex-direction: column;
    /* 底色必须不透明：--card 是半透明的，叠在一起时后面卡片的投影会透过前面的卡面，
       深色下糊成一团黑。用 --solid-bg 垫底，再罩一层 --card 保留卡片的色调。 */
    background:
      linear-gradient(var(--card), var(--card)),
      var(--solid-bg);
    border: 1px solid var(--stroke);
    border-radius: var(--r-overlay);
    /* 后排卡片只给贴身的浅投影，重的那一档留给当前卡 */
    box-shadow: var(--shadow-card);
    transform: translateX(calc(var(--k) * 60px)) scale(calc(1 - var(--ak) * 0.07));
    transition:
      transform var(--dur-slow) var(--ease-standard),
      opacity var(--dur-slow) var(--ease-standard);
    cursor: pointer;
    overflow: hidden;
  }
  .deck-card.front {
    cursor: default;
    box-shadow: var(--shadow-flyout);
  }
  /* 只有当前卡露出内容，否则最外侧漏出的会是隔位卡片的标题 */
  .deck-card:not(.front) .deck-head,
  .deck-card:not(.front) .preview-slot,
  .deck-card:not(.front) .deck-foot {
    opacity: 0;
  }
  .deck-head,
  .preview-slot,
  .deck-foot {
    transition: opacity var(--dur-slow) var(--ease-standard);
  }

  /* 预览区在卡片里的位置，画什么由 DeckPreview 决定 */
  .preview-slot {
    flex: 1;
    display: flex;
    min-height: 0;
    margin: 0 18px 12px;
  }

  /* 卡片页脚：状态徽章在左，「配置 / 启用」在右；窄了就各自换行，按钮始终靠右 */
  .deck-foot {
    flex: none;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 8px 12px;
    padding: 10px 18px 12px;
    border-top: 1px solid var(--divider);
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
    z-index: var(--z-raised);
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

  /* 指示点：按钮本身是 24px 的点击区，看得见的 8px 圆点由 ::before 画 */
  .dots {
    flex: none;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    padding: 4px 0 0;
  }
  .dot {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    color: var(--text-3);
  }
  .dot::before {
    content: "";
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: currentColor;
    transition:
      background var(--dur-fast) var(--ease-standard),
      scale var(--dur-fast) var(--ease-standard);
  }
  .dot:hover {
    color: var(--text-2);
  }
  .dot.sel {
    color: var(--accent);
  }
  .dot.sel::before {
    scale: 1.25;
  }

  .badges {
    flex: 1 1 200px;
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
  .chip.link {
    border-style: dashed;
    border-color: var(--stroke-control-strong);
    cursor: pointer;
  }
  .chip.link:hover {
    background: var(--subtle-hover);
    color: var(--text);
  }
  .mini-count {
    padding: 0 6px;
    border-radius: 99px;
    background: var(--control-alt);
    color: var(--text-2);
    font-size: 11px;
    line-height: 16px;
  }
  .chip.on {
    border-color: transparent;
    background: var(--accent);
    color: var(--on-accent);
  }
  .actions {
    flex: none;
    display: flex;
    gap: 8px;
  }

  .create {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .name-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
</style>
