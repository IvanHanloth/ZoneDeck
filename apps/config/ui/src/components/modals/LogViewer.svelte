<script>
  // 日志阅读器：按日期读取，按类别与关键字筛选；从旧到新排列，打开时停在最新一条。
  import { tick, untrack } from "svelte";
  import IconRefreshCw from "~icons/lucide/refresh-cw";
  import IconFolderOpen from "~icons/lucide/folder-open";
  import IconCopy from "~icons/lucide/copy";
  import ContentDialog from "../fluent/ContentDialog.svelte";
  import ComboBox from "../fluent/ComboBox.svelte";
  import InfoBar from "../fluent/InfoBar.svelte";
  import TextBox from "../fluent/TextBox.svelte";
  import { app } from "../../lib/stores/app.svelte.js";
  import { t } from "../../lib/stores/i18n.svelte.js";
  import { toast } from "../../lib/stores/toast.svelte.js";
  import { invoke } from "../../lib/ipc/index.js";
  import {
    countKinds,
    filterKinds,
    formatEntry,
    highlight,
    kindOf,
    LOG_KINDS,
    searchLog,
  } from "../../lib/domain/logview.js";

  /** 日期下拉里「全部日期」的取值。 */
  const ALL = "";
  /** 每次多渲染的条数；调试等级一天可达数万条，不一次铺开。 */
  const CHUNK = 500;

  // 文案键须为字面量，供 scripts/i18n-check.ps1 静态检查。
  const KIND_LABEL = $derived({
    error: t("options.logLevel.error"),
    warn: t("options.logLevel.warn"),
    info: t("options.logLevel.info"),
    debug: t("options.logLevel.debug"),
    session: t("logs.session"),
  });

  let dates = $state([]);
  let date = $state(ALL);
  let kinds = $state([]);
  let query = $state("");
  let entries = $state.raw([]);
  let truncated = $state(false);
  let loading = $state(false);
  let error = $state("");
  let limit = $state(CHUNK);
  let listEl = $state(null);

  const dateOptions = $derived([
    ...dates.map((d, i) => ({ value: d, label: i === 0 ? t("logs.latest", { date: d }) : d })),
    { value: ALL, label: t("logs.allDates") },
  ]);
  const found = $derived(searchLog(entries, query));
  const counts = $derived(countKinds(found));
  const matched = $derived(filterKinds(found, kinds));
  const shown = $derived(matched.slice(-limit));

  /** 只认最后一次请求的结果，连着切日期时不会被先发后到的覆盖。 */
  let seq = 0;

  async function load({ reset = false } = {}) {
    const mine = ++seq;
    loading = true;
    error = "";
    try {
      const list = (await invoke("log_dates")) ?? [];
      if (mine !== seq) return;
      dates = list;
      // 选中的日期可能刚被清理掉，退回最新一天。
      if (reset || (date !== ALL && !list.includes(date))) date = list[0] ?? ALL;
      const page = await invoke("read_log", { date: date || null });
      if (mine !== seq) return;
      entries = page?.entries ?? [];
      truncated = !!page?.truncated;
      await toLatest();
    } catch (err) {
      if (mine === seq) error = String(err);
    } finally {
      if (mine === seq) loading = false;
    }
  }

  /** 收回到末尾一段并滚到最新一条。 */
  async function toLatest() {
    limit = CHUNK;
    await tick();
    listEl?.scrollTo({ top: listEl.scrollHeight });
  }

  /** 往前多铺一段，保持正在看的那一行不动。 */
  async function showEarlier() {
    const fromBottom = listEl.scrollHeight - listEl.scrollTop;
    limit += CHUNK;
    await tick();
    listEl.scrollTop = listEl.scrollHeight - fromBottom;
  }

  function pickDate(value) {
    date = value;
    load();
  }

  function toggleKind(kind) {
    kinds = kinds.includes(kind) ? kinds.filter((k) => k !== kind) : [...kinds, kind];
    toLatest();
  }

  async function copy() {
    try {
      await navigator.clipboard.writeText(matched.map(formatEntry).join("\n"));
      toast(t("logs.copied", { n: matched.length }));
    } catch (err) {
      toast(t("logs.copyFailed", { err }), true);
    }
  }

  async function openDir() {
    try {
      await invoke("open_log_dir");
    } catch (err) {
      toast(t("status.openLogFailed", { err }), true);
    }
  }

  // 每次打开都从最新一天、不带筛选开始；关闭后放掉内容。
  $effect(() => {
    const open = app.logOpen;
    untrack(() => {
      kinds = [];
      query = "";
      if (open) {
        load({ reset: true });
      } else {
        seq++;
        entries = [];
      }
    });
  });
</script>

<ContentDialog title={t("logs.title")} bind:open={app.logOpen} wide>
  <div class="viewer">
    <div class="bar">
      <ComboBox bind:value={() => date, pickDate} options={dateOptions} ariaLabel={t("logs.date")} />
      <div class="grow">
        <TextBox
          bind:value={query}
          placeholder={t("logs.search")}
          ariaLabel={t("logs.search")}
          width="100%"
          autofocus
          oninput={toLatest}
        />
      </div>
      <button
        class="btn icon"
        title={t("logs.refresh")}
        aria-label={t("logs.refresh")}
        disabled={loading}
        onclick={() => load()}
      >
        <IconRefreshCw width="14" height="14" />
      </button>
    </div>

    <div class="bar" role="group" aria-label={t("logs.kinds")}>
      {#each LOG_KINDS as kind (kind)}
        <button
          class="chip {kind}"
          class:on={kinds.includes(kind)}
          aria-pressed={kinds.includes(kind)}
          onclick={() => toggleKind(kind)}
        >
          <i class="dot" aria-hidden="true"></i>
          {KIND_LABEL[kind]}
          <span class="n">{counts[kind]}</span>
        </button>
      {/each}
      <span class="hint total" role="status">{t("logs.total", { n: matched.length })}</span>
    </div>

    {#if truncated}
      <InfoBar severity="informational">{t("logs.truncated")}</InfoBar>
    {/if}

    <!-- 可滚动区域要能用键盘聚焦并滚动 -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="list surface" bind:this={listEl} tabindex="0" role="region" aria-label={t("logs.title")}>
      {#if error}
        <p class="empty hint">{t("logs.failed", { err: error })}</p>
      {:else if loading && entries.length === 0}
        <p class="empty hint">{t("logs.loading")}</p>
      {:else if entries.length === 0}
        <p class="empty hint">
          {app.config?.setting?.log_retention_days === 0 ? t("logs.disabled") : t("logs.empty")}
        </p>
      {:else if matched.length === 0}
        <p class="empty hint">{t("logs.noMatch")}</p>
      {:else}
        {#if matched.length > shown.length}
          <button class="btn ghost earlier" onclick={showEarlier}>
            {t("logs.earlier", { n: matched.length - shown.length })}
          </button>
        {/if}
        {#each shown as e, i}
          {#if date === ALL && e.date !== shown[i - 1]?.date}
            <div class="day">{e.date}</div>
          {/if}
          <div class="row {kindOf(e)}">
            <span class="time">{e.time}</span>
            <span class="tag">{e.tag}</span>
            <span class="msg"
              >{#each highlight(e.message, query) as p}{#if p.hit}<mark>{p.text}</mark>{:else}{p.text}{/if}{/each}</span
            >
          </div>
        {/each}
      {/if}
    </div>
  </div>

  {#snippet footer()}
    <button class="btn" onclick={openDir}>
      <IconFolderOpen width="14" height="14" />
      {t("status.openLogDir")}
    </button>
    <button class="btn" disabled={matched.length === 0} onclick={copy}>
      <IconCopy width="14" height="14" />
      {t("logs.copy")}
    </button>
    <button class="btn primary" onclick={() => (app.logOpen = false)}>{t("common.close")}</button>
  {/snippet}
</ContentDialog>

<style>
  .viewer {
    display: flex;
    flex-direction: column;
    gap: 10px;
    /* 高度固定，筛选结果多少变化时对话框不跳动；扣掉的是标题、页脚与遮罩留白 */
    height: min(620px, calc(100vh - 220px));
  }
  .bar {
    flex: none;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .grow {
    flex: 1;
    min-width: 160px;
  }

  .row,
  .chip {
    --kind: var(--text-2);
  }
  .error {
    --kind: var(--danger);
  }
  .warn {
    --kind: var(--warn);
  }
  .info {
    --kind: var(--info);
  }
  .session {
    --kind: var(--accent);
  }

  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: 26px;
    padding: 2px 10px;
    border: 1px solid var(--stroke);
    border-radius: 999px;
    font-size: 12px;
    line-height: 16px;
    color: var(--text-2);
    transition: background var(--dur-fast) var(--ease-standard);
  }
  .chip:hover {
    background: var(--subtle-hover);
  }
  .chip:active {
    background: var(--subtle-pressed);
  }
  .chip.on {
    border-color: var(--kind);
    background: var(--subtle-hover);
    color: var(--text);
  }
  .chip.on:hover {
    background: var(--subtle-selected-hover);
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--kind);
  }
  .n {
    font-variant-numeric: tabular-nums;
  }
  .total {
    margin-left: auto;
  }

  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 6px 0;
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 18px;
    user-select: text;
    cursor: text;
  }
  .list:focus-visible {
    outline-offset: -2px;
  }
  .row {
    display: grid;
    grid-template-columns: 8ch 5ch minmax(0, 1fr);
    gap: 12px;
    padding: 2px 12px;
  }
  .row:hover {
    background: var(--subtle-hover);
  }
  .time {
    color: var(--text-2);
  }
  .tag {
    color: var(--kind);
    font-weight: 600;
  }
  .msg {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  /* 一次运行的开头与上一次隔开 */
  .row.session {
    background: var(--subtle-hover);
  }
  mark {
    border-radius: 2px;
    background: var(--accent);
    color: var(--on-accent);
  }
  .day {
    position: sticky;
    top: -6px;
    padding: 4px 12px;
    background: var(--flyout-solid);
    border-bottom: 1px solid var(--divider);
    font-weight: 600;
  }
  .earlier {
    display: flex;
    margin: 0 auto 4px;
    font-family: var(--font-ui);
    font-size: 12px;
  }
  .empty {
    padding: 48px 16px;
    font-family: var(--font-ui);
    text-align: center;
  }
</style>
