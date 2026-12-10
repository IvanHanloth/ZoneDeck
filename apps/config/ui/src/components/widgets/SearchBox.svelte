<script>
  // 顶部设置搜索：输入即列结果，选中后切到对应页并高亮那一条。
  import { tick } from "svelte";
  import IconSearch from "~icons/lucide/search";
  import IconX from "~icons/lucide/x";
  import Flyout from "../fluent/Flyout.svelte";
  import { levelOf, navItem } from "../../lib/ui/nav.js";
  import { routeHit, routeLabel, search } from "../../lib/domain/search.js";
  import {app, goTab} from "../../lib/stores/app.svelte.js";
  import {activeDeckId, deckById, deckName} from "../../lib/stores/decks.svelte.js";
  import {editingDeck, setEditingDeck} from "../../lib/stores/editing.svelte.js";
  import { t } from "../../lib/stores/i18n.svelte.js";

  /** 按 Esc 收起搜索后调用。 */
  let { onescape } = $props();

  let query = $state("");
  let anchor = $state(null);
  let input = $state(null);
  let active = $state(0);
  // 交给 Flyout 双向持有：它自己负责点外面、按 Esc、滚动时收起。
  let open = $state(false);

  const hits = $derived(search(query));
  /** 结果落到工作区层时的目标：根层为启用的工作区，工作区层为正在编辑的那个。 */
  const targetName = $derived(
    deckName(app.level === "root" ? deckById(activeDeckId()) : editingDeck()),
  );

  // 有输入就展开，清空则收起；换关键字后高亮回到第一条。
  $effect(() => {
    open = query.trim().length > 0;
    active = 0;
  });

  /** 高亮停留时长，与 app.css 的 search-hit 动画一致。 */
  const HIT_MS = 1600;
  /** 换页后等正文浮入到看得见再定位。 */
  const SETTLE_MS = 160;
  /** 展开器撑开的时长，同 --dur-slow。 */
  const EXPAND_MS = 350;

  let hitEl = null;
  let hitTimer = null;

  const wait = (ms) => new Promise((r) => setTimeout(r, ms));

  // 高亮走内联 animation 而不是加 class：卡片的 class 属性由 Svelte 托管，重渲染会整条重写。
  function clearFlash(el) {
    if (!el) return;
    el.style.animation = "";
    el.style.borderRadius = "";
  }

  function flash(el) {
    clearTimeout(hitTimer);
    clearFlash(hitEl);
    // 断掉再重排，连着跳到同一元素时动画才会重播。
    el.style.animation = "none";
    void el.offsetWidth;
    el.style.borderRadius = "var(--r-card)";
    el.style.animation = `search-hit ${HIT_MS}ms var(--ease-standard)`;
    hitEl = el;
    hitTimer = setTimeout(() => {
      clearFlash(el);
      hitEl = null;
    }, HIT_MS);
  }

  /** 没有行锚点时的落点：页标题，与跨层跳转一致。 */
  function focusTitle() {
    document.querySelector(".head h1")?.focus();
  }

  async function go(hit) {
    query = "";
    input?.blur();
    const {tab, section} = routeHit(hit, app.level);
    const switched = app.tab !== tab || (!!section && section !== app.globalSection);
    if (app.level === "root" && levelOf(tab) === "deck") setEditingDeck(activeDeckId());
    goTab(tab, {section});
    if (hit.kind === "page") {
      await tick();
      return focusTitle();
    }

    // 等页面换完再找锚点；标题即锚点，不用逐项登记 id。
    await tick();
    if (switched) await wait(SETTLE_MS);

    const attr = hit.kind === "group" ? "data-group" : "data-setting";
    const el = [...document.querySelectorAll(`[${attr}]`)].find(
      (n) => n.getAttribute(attr) === hit.label,
    );
    if (!el) return focusTitle();

    // 目标落在收起的展开器里时先撑开。
    const holder = el.closest(".expander");
    if (holder && !holder.classList.contains("open")) {
      holder.querySelector(".hit")?.click();
      await wait(EXPAND_MS);
    }

    el.scrollIntoView({ block: "center", behavior: "smooth" });
    // 焦点落在命中的那一行，接着 Tab 就进它的控件。
    el.tabIndex = -1;
    el.focus({ preventScroll: true });
    flash(el);
  }

  function onKey(e) {
    if (e.key === "Escape") {
      // 先清空文字与结果，焦点留在输入框；已经是空的再按才收起搜索。
      if (query) {
        query = "";
        return;
      }
      input?.blur();
      onescape?.();
      return;
    }
    if (!open || !hits.length) return;
    if (e.key === "ArrowDown") {
      e.preventDefault();
      active = (active + 1) % hits.length;
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      active = (active - 1 + hits.length) % hits.length;
    } else if (e.key === "Enter") {
      e.preventDefault();
      go(hits[active]);
    }
  }
</script>

<!-- 标题栏整条是拖拽区且双击最大化，搜索框里的双击选词不能捅到上面去 -->
<div
  class="box elev"
  class:open
  bind:this={anchor}
  ondblclick={(e) => e.stopPropagation()}
  role="presentation"
>
  <IconSearch width="14" height="14" />
  <input
    bind:this={input}
    bind:value={query}
    type="text"
    spellcheck="false"
    placeholder={t("search.placeholder")}
    aria-label={t("search.placeholder")}
    onfocus={() => (open = query.trim().length > 0)}
    onkeydown={onKey}
  />
  {#if query}
    <button
      class="x"
      title={t("common.clear")}
      aria-label={t("common.clear")}
      onclick={() => {
        query = "";
        input?.focus();
      }}
    >
      <IconX width="12" height="12" />
    </button>
  {/if}
</div>

<Flyout
  bind:open
  {anchor}
  matchWidth
  role="listbox"
  ariaLabel={t("search.resultsAria")}
>
  {#if hits.length}
    {#each hits as hit, i (hit.labelKey)}
      {@const Icon = navItem(hit.tab).icon}
      {@const route = routeLabel(routeHit(hit, app.level), targetName)}
      <button
        class="res"
        class:active={i === active}
        role="option"
        aria-selected={i === active}
        onpointerenter={() => (active = i)}
        onclick={() => go(hit)}
      >
        <span class="res-icon" aria-hidden="true">
          <Icon width="16" height="16" />
        </span>
        <span class="res-text">
          <span class="res-label">{hit.label}</span>
          {#if hit.desc}<span class="res-desc">{hit.desc}</span>{/if}
        </span>
        {#if route.prefix || route.page !== hit.label}
          <span class="res-page">
            {#if route.prefix}<span>{route.prefix} ›</span>{/if}
            <span>{route.page}</span>
          </span>
        {/if}
      </button>
    {/each}
  {:else}
    <p class="empty hint">{t("search.noResults")}</p>
  {/if}
</Flyout>

<style>
  .box {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 100%;
    padding: 0 8px 0 10px;
    border-radius: var(--r-control);
    background: var(--control);
    color: var(--text-3);
    transition:
      background var(--dur-fast) var(--ease-standard),
      box-shadow var(--dur-normal) var(--ease-standard);
  }
  .box:hover {
    background: var(--control-hover);
  }
  /* 聚焦提示与 TextBox / 列表搜索栏同款：底色变实 + 2px accent 底边 */
  .box:focus-within {
    background: var(--control-focus);
    color: var(--text-2);
    box-shadow: inset 0 -2px 0 var(--accent);
  }
  /* 结果展开时压平下缘，和弹层连成一体 */
  .box.open {
    border-bottom-left-radius: 0;
    border-bottom-right-radius: 0;
  }

  input {
    flex: 1;
    min-width: 0;
    font: inherit;
    color: var(--text);
    background: none;
    border: none;
    user-select: text;
    cursor: text;
  }
  /* 全局 :focus-visible 还带一圈 1px 内环阴影，一并去掉，焦点由外框的底边表达 */
  input:focus {
    outline: none;
    box-shadow: none;
  }
  input::placeholder {
    color: var(--text-2);
  }

  .x {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 22px;
    height: 22px;
    border-radius: var(--r-control);
    color: var(--text-2);
    transition: background var(--dur-fast) var(--ease-standard);
  }
  .x:hover {
    background: var(--subtle-hover);
    color: var(--text);
  }
  .x:active {
    background: var(--subtle-pressed);
  }

  .res {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 7px 10px;
    border-radius: var(--r-control);
    text-align: start;
  }
  .res.active {
    background: var(--subtle-hover);
  }
  .res:active {
    background: var(--subtle-pressed);
  }

  /* 同 Win11 搜索：图标取自条目所属页面 */
  .res-icon {
    flex: none;
    display: inline-flex;
    width: 16px;
    color: var(--text-2);
  }
  .res.active .res-icon {
    color: var(--text);
  }

  .res-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  /* 标题正是要找的内容，放不下时折行显示 */
  .res-label {
    overflow-wrap: anywhere;
  }
  .res-desc,
  .res-page > span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .res-desc {
    font-size: 12px;
    line-height: 16px;
    color: var(--text-2);
  }
  /* 层级前缀在上、页名在下，列宽取两行中较长的一行 */
  .res-page {
    flex: none;
    max-width: 45%;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    font-size: 12px;
    line-height: 16px;
    color: var(--text-2);
  }
  .res-page > span {
    max-width: 100%;
  }

  .empty {
    padding: 10px;
    text-align: center;
  }
</style>
