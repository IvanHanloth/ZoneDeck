<script>
  // 标题栏样式对齐 WindowRuleList。
  import IconAppWindow from "~icons/lucide/app-window";
  import IconSearch from "~icons/lucide/search";
  import IconPlus from "~icons/lucide/plus";
  import IconX from "~icons/lucide/x";
  import IconRefresh from "~icons/lucide/refresh-cw";
  import IconChevronDown from "~icons/lucide/chevron-down";
  import { tick } from "svelte";
  import CheckBox from "../fluent/CheckBox.svelte";
  import Flyout from "../fluent/Flyout.svelte";
  import { groupByProcess, splitByVisibility } from "../../lib/domain/grouping.js";
  import { t } from "../../lib/stores/i18n.svelte.js";
  import { NO_TITLE, hasProcessIdentity } from "../../lib/domain/grouping.js";
  import { programKey } from "../../lib/domain/bindings.js";
  import {app} from "../../lib/stores/app.svelte.js";

  let {
    title,
    windows,
    selected = $bindable([]),
    search = $bindable(""),
    showBackground = $bindable(false),
    showUntitled = $bindable(false),
    // 传数组时程序那一行也能勾，勾上表示整个程序（含以后新开的窗口）；为 null 时只能勾窗口。
    programs = $bindable(null),
    onrefresh,
    // 传了就能在列表里直接添加：行尾悬停出现「＋」，有勾选时底部出现「添加」。
    // 单行添加时带上 `{windows}` 或 `{programs}`（各为样本窗口），不带参数表示添加勾选的。
    onadd = null,
    pickedCount = 0,
    /** 这个程序已整个绑上时，程序行不再可勾。 */
    programLocked = () => false,
    emptyText = "",
    /** 只按程序选：窗口只列出来供辨认，不带勾选框。 */
    programsOnly = false,
    addTitle = t("binding.addTitle"),
    addProgramTitle = (name) => t("binding.addProgramOne", { name }),
  } = $props();

  let body = $state(null);

  /** 添加后那一行（或底栏）会消失；焦点还给列表，键盘用户不至于从头再来。 */
  async function add(pick) {
    onadd?.(pick);
    await tick();
    if (!document.activeElement || document.activeElement === document.body) body?.focus();
  }

  function clearPicks() {
    selected = [];
    if (programs) programs = [];
  }

  function toggleProgram(key) {
    programs = programs.includes(key) ? programs.filter((k) => k !== key) : [...programs, key];
  }

  let searchOpen = $state(false);
  let menuOpen = $state(false);
  let menuBtn = $state(null);

  const parts = $derived(splitByVisibility(windows));

  function toggleSearch() {
    searchOpen = !searchOpen;
    if (!searchOpen) search = "";
  }
</script>

<div class="list-box">
  <div class="list-title">
    <span class="title-text"><IconAppWindow width="15" height="15" /> {title}</span>
    <span class="count">{windows.length}</span>
    <div class="tools">
      <button class="mini icon" title={t("windowList.refresh")} aria-label={t("windowList.refresh")} onclick={() => onrefresh?.()}>
        <IconRefresh width="14" height="14" />
      </button>
      <button
        class="mini icon"
        class:active={searchOpen}
        title={t("common.search")}
        aria-label={t("common.search")}
        aria-expanded={searchOpen}
        onclick={toggleSearch}
      >
        <IconSearch width="14" height="14" />
      </button>
      <button
        bind:this={menuBtn}
        class="mini icon"
        class:active={menuOpen}
        aria-haspopup="true"
        aria-expanded={menuOpen}
        title={t("windowList.moreOptions")}
        aria-label={t("windowList.moreOptions")}
        onclick={() => (menuOpen = !menuOpen)}
      >
        <IconChevronDown width="14" height="14" />
      </button>
      <Flyout bind:open={menuOpen} anchor={menuBtn} align="end" minWidth={180}>
        <div class="menu">
          <div class="menu-item"><CheckBox block bind:checked={showBackground} label={t("windowList.backgroundProcesses")} /></div>
          <div class="menu-item"><CheckBox block bind:checked={showUntitled} label={t("windowList.untitledWindows")} /></div>
        </div>
      </Flyout>
    </div>
  </div>

  {#if searchOpen}
    <div class="search">
      <IconSearch width="14" height="14" />
      <!-- svelte-ignore a11y_autofocus -->
      <input
        type="text"
        placeholder={t("windowList.searchPlaceholder", { title })}
        aria-label={t("windowList.searchPlaceholder", { title })}
        bind:value={search}
        spellcheck="false"
        autofocus
      />
      {#if search}
        <button class="clear" title={t("common.clear")} aria-label={t("common.clear")} onclick={() => (search = "")}>
          <IconX width="13" height="13" />
        </button>
      {/if}
    </div>
  {/if}

  <div class="lv-body" role="group" aria-label={title} tabindex="-1" bind:this={body}>
    {#if windows.length === 0}
      <p class="hint lv-empty">{emptyText || t("windowList.empty")}</p>
    {:else}
      {@render section(parts.visible, null)}
      {#if parts.hidden.length}
        {@render section(parts.hidden, t("windowList.hiddenSection"))}
      {/if}
    {/if}
  </div>

  {#if onadd && pickedCount > 0}
    <div class="pick-bar" role="group" aria-label={t("selection.aria")}>
      <span class="picked" aria-live="polite">{t("selection.count", { n: pickedCount })}</span>
      <button class="mini icon" title={t("selection.clear")} aria-label={t("selection.clear")} onclick={clearPicks}>
        <IconX width="14" height="14" />
      </button>
      <button class="mini primary" title={addTitle} onclick={() => add()}>
        <IconPlus width="14" height="14" /> {t("binding.add")}
      </button>
    </div>
  {/if}
</div>

{#snippet addOne(label, pick)}
  {#if onadd}
    <button class="mini icon add-one" title={label} aria-label={label} onclick={() => add(pick)}>
      <IconPlus width="14" height="14" />
    </button>
  {/if}
{/snippet}

{#snippet procHead(group)}
  {#if app.icons[group.path]}
    <img class="proc-icon" src={app.icons[group.path]} alt="" />
  {:else}
    <span class="proc-icon fallback"><IconAppWindow width="14" height="14" /></span>
  {/if}
  <span class="name">{group.process}</span>
{/snippet}

{#snippet winLine(w)}
  <span class="wtitle">{w.title === NO_TITLE ? t("common.noTitleWindow") : w.title}</span>
{/snippet}

{#snippet section(list, label)}
  {#if list.length}
    {#if label}
      <div class="section-label">{label}<span>{list.length}</span></div>
    {/if}
    {#each groupByProcess(list) as group (group.process)}
      {@const key = programKey(group.windows[0])}
      {@const pickable = programs !== null && hasProcessIdentity(group.windows[0]) && !programLocked(group.windows[0])}
      {@const whole = pickable && programs.includes(key)}
      <div class="proc-group">
        {#if pickable}
          <div class="lv-row proc-name pickable">
            <CheckBox block small checked={whole} onchange={() => toggleProgram(key)} title={group.path}>
              {@render procHead(group)}
              {#if !programsOnly}<span class="whole">{t("binding.wholeProgram")}</span>{/if}
            </CheckBox>
            {@render addOne(addProgramTitle(group.process), { programs: [group.windows[0]] })}
          </div>
        {:else}
          <div class="proc-name">{@render procHead(group)}</div>
        {/if}
        {#each group.windows as w (w.hwnd + "-" + w.process)}
          {#if programsOnly}
            <div class="win-plain" title={w.path}>{@render winLine(w)}</div>
          {:else}
            <div class="lv-row win-item">
              {#if whole}
                <!-- 整个程序已选上，单个窗口跟着算进去 -->
                <CheckBox block small checked disabled title={w.path}>
                  {@render winLine(w)}
                </CheckBox>
              {:else}
                <CheckBox block small bind:group={selected} value={w.hwnd} title={w.path}>
                  {@render winLine(w)}
                </CheckBox>
                {@render addOne(t("binding.addWindowOne"), { windows: [w] })}
              {/if}
            </div>
          {/if}
        {/each}
      </div>
    {/each}
  {/if}
{/snippet}

<style>
  .tools {
    flex-wrap: wrap;
    justify-content: flex-end;
  }
  .lv-body {
    overflow-x: hidden;
  }
  .menu {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .menu-item {
    display: flex;
    padding: 7px 10px;
    border-radius: var(--r-control);
    font-size: 12px;
    transition: background var(--dur-fast) var(--ease-standard);
  }
  .menu-item:hover {
    background: var(--subtle-hover);
  }

  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 12px;
    border-bottom: 1px solid var(--divider);
    color: var(--text-2);
    flex: none;
    transition:
      background var(--dur-fast) var(--ease-standard),
      box-shadow var(--dur-normal) var(--ease-standard);
  }
  /* 聚焦提示放在整条搜索栏上，与 TextBox 同款：底色变实 + 2px accent 底边 */
  .search:has(input:focus) {
    background: var(--control-focus);
    box-shadow: inset 0 -2px 0 var(--accent);
  }
  .search input {
    flex: 1;
    min-width: 0;
    border: none;
    background: none;
    padding: 0;
    font: inherit;
    color: var(--text);
    user-select: text;
    cursor: text;
  }
  .search input::placeholder {
    color: var(--text-3);
  }
  /* 全局 :focus-visible 还带一圈 1px 内环阴影，一并去掉，焦点由上面的底边表达 */
  .search input:focus {
    outline: none;
    box-shadow: none;
  }
  .clear {
    display: inline-flex;
    flex: none;
    border-radius: var(--r-control);
    color: var(--text-2);
  }
  .clear:hover {
    color: var(--text);
  }

  .lv-body:focus {
    outline: none;
    box-shadow: none;
  }

  /* 有勾选时出现在列表底部：就在刚勾的内容旁边，也不挤掉标题栏里的搜索 */
  .pick-bar {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 8px 8px 8px 14px;
    border-top: 1px solid var(--divider);
  }
  .picked {
    flex: 1;
    min-width: 0;
    color: var(--text-2);
    font-size: 12px;
  }

  /* 行尾的「＋」：高度压进行高以内，出现时不撑高这一行 */
  .add-one {
    flex: none;
    display: none;
    width: 24px;
    min-height: 24px;
    padding: 0;
  }
  .lv-row:hover > .add-one,
  .lv-row:focus-within > .add-one {
    display: inline-flex;
  }

  .section-label {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 8px 6px 4px;
    padding-top: 8px;
    border-top: 1px solid var(--divider);
    font-size: 12px;
    line-height: 16px;
    font-weight: 600;
    color: var(--text-2);
    text-transform: uppercase;
    letter-spacing: 0.03em;
  }
  .section-label span {
    font-weight: 500;
    background: var(--control-alt);
    border-radius: 99px;
    padding: 0 6px;
  }

  .proc-group {
    margin-bottom: 6px;
  }
  .proc-name {
    display: flex;
    align-items: center;
    gap: 8px;
    font-weight: 600;
    color: var(--text-2);
    padding: 4px 8px;
    font-size: 12px;
  }
  /* 可勾的程序行：与窗口行同高，勾选框对齐窗口行 */
  .proc-name.pickable {
    padding: 0;
    font-size: 13px;
    color: var(--text);
  }
  .proc-name.pickable .name {
    flex: 1 1 0;
    min-width: 0;
  }
  /* 「整个程序」只在指向或勾上时出现，免得每一行都重复一遍 */
  .whole {
    flex: none;
    color: var(--text-2);
    font-size: 12px;
    font-weight: 400;
    visibility: hidden;
  }
  .pickable:hover .whole,
  .pickable:focus-within .whole,
  .pickable:has(:global(input:checked)) .whole {
    visibility: visible;
  }
  .proc-icon {
    width: 16px;
    height: 16px;
    flex: none;
  }
  .proc-icon.fallback {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    opacity: 0.55;
  }
  .proc-name .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .win-item {
    margin-left: 14px;
  }
  /* 只供辨认的窗口标题：与程序名左对齐（勾选框 + 图标 + 两个间距） */
  .win-plain {
    display: flex;
    padding: 2px 10px 4px 49px;
    font-size: 12px;
    line-height: 18px;
    color: var(--text-2);
  }
  .wtitle {
    flex: 1 1 0;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
