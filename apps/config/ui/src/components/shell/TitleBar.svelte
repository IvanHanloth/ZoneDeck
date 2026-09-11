<script>
  import { tick } from "svelte";
  import IconSearch from "~icons/lucide/search";
  import { t } from "../../lib/stores/i18n.svelte.js";
  import { win } from "../../lib/ipc/index.js";
  import {app} from "../../lib/stores/app.svelte.js";
  import SearchBox from "../widgets/SearchBox.svelte";

  /** 窄窗口下搜索框收成图标按钮，点开才展开。 */
  let searching = $state(false);
  let searchEl = $state(null);
  let searchBtn = $state(null);

  async function openSearch() {
    searching = true;
    await tick();
    searchEl?.querySelector("input")?.focus();
  }

  // 焦点离开搜索区即收起；等焦点落定再判断。
  function onSearchFocusOut() {
    setTimeout(() => {
      if (!searchEl?.contains(document.activeElement)) searching = false;
    });
  }

  // 按 Esc 收起时焦点还给搜索按钮。
  async function onSearchEscape() {
    if (!searching) return;
    searching = false;
    await tick();
    searchBtn?.focus();
  }
</script>

<header
  class="titlebar"
  class:searching
  data-tauri-drag-region
  role="presentation"
  ondblclick={() => win.toggleMaximize()}
>
  <div class="brand" data-tauri-drag-region>
    <img class="logo" src="/logo.svg" alt="" data-tauri-drag-region />
    <span class="name" data-tauri-drag-region>ZoneDeck</span>
  </div>

  <div class="search" bind:this={searchEl} onfocusout={onSearchFocusOut}>
    <SearchBox onescape={onSearchEscape} />
  </div>

  <button
    bind:this={searchBtn}
    class="btn ghost icon search-btn"
    title={t("search.placeholder")}
    aria-label={t("search.placeholder")}
    onclick={openSearch}
  >
    <IconSearch width="16" height="16" />
  </button>

  <div class="controls">
    <button
      class="tb-btn"
      title={t("titlebar.minimize")}
      aria-label={t("titlebar.minimize")}
      onclick={() => win.minimize()}
    >
      <svg width="10" height="10" viewBox="0 0 10 10">
        <path d="M0 5h10" stroke="currentColor" stroke-width="1" />
      </svg>
    </button>
    <button
      class="tb-btn"
      title={app.maximized ? t("titlebar.restore") : t("titlebar.maximize")}
      aria-label={app.maximized ? t("titlebar.restore") : t("titlebar.maximize")}
      onclick={() => win.toggleMaximize()}
    >
      {#if app.maximized}
        <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1">
          <rect x="0.5" y="2.5" width="7" height="7" />
          <path d="M2.5 2.5V0.5h7v7h-2" />
        </svg>
      {:else}
        <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1">
          <rect x="0.5" y="0.5" width="9" height="9" />
        </svg>
      {/if}
    </button>
    <button
      class="tb-btn close"
      title={t("titlebar.close")}
      aria-label={t("titlebar.close")}
      onclick={() => win.close()}
    >
      <svg width="10" height="10" viewBox="0 0 10 10">
        <path d="M0 0l10 10M10 0L0 10" stroke="currentColor" stroke-width="1" />
      </svg>
    </button>
  </div>
</header>

<style>
  .titlebar {
    --tb-btn-w: 46px;
    position: relative;
    height: var(--titlebar-h);
    display: flex;
    align-items: stretch;
    justify-content: space-between;
    flex: none;
  }

  /* 搜索框对齐窗口中线；居中不能用 transform，否则它成为弹层的包含块而错位 */
  .search {
    position: absolute;
    left: 0;
    right: 0;
    top: 8px;
    bottom: 8px;
    margin: 0 auto;
    width: min(480px, 42%);
  }
  .search-btn {
    display: none;
  }
  /* 窗口窄到搜索框会顶到品牌区或窗控时，收成图标按钮；展开后占住品牌区、让开窗控 */
  @media (max-width: 600px) {
    .search {
      display: none;
      left: 8px;
      right: calc(var(--tb-btn-w) * 3 + 8px);
      width: auto;
    }
    .searching .search {
      display: block;
    }
    .searching .brand {
      visibility: hidden;
    }
    .search-btn {
      display: inline-flex;
      align-self: center;
      margin: 0 4px 0 auto;
    }
    .searching .search-btn {
      display: none;
    }
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding-left: 16px;
  }
  .logo {
    width: 16px;
    height: 16px;
    flex: none;
  }
  .name {
    font-size: 12px;
    line-height: 16px;
  }

  .controls {
    display: flex;
    flex: none;
  }
  /* Win11 规格：46 宽、满标题栏高、10px 图标 */
  .tb-btn {
    width: var(--tb-btn-w);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--text);
    transition:
      background var(--dur-fast) var(--ease-standard),
      color var(--dur-fast) var(--ease-standard);
  }
  .tb-btn:hover {
    background: var(--subtle-hover);
  }
  .tb-btn:active {
    background: var(--subtle-pressed);
    color: var(--text-2);
  }
  /* 关闭键的红是 Windows 外壳的固定规范色，不走主题令牌 */
  .tb-btn.close:hover {
    background: #c42b1c;
    color: #fff;
  }
  .tb-btn.close:active {
    background: #b2271a;
    color: rgba(255, 255, 255, 0.7);
  }
  .tb-btn:focus-visible {
    outline-offset: -3px;
  }
</style>
