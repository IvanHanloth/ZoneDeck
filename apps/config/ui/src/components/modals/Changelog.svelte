<script>
  // 更新日志：当前版本的更新内容在上，历史版本逐条折叠在下。
  import IconChevronDown from "~icons/lucide/chevron-down";
  import ContentDialog from "../fluent/ContentDialog.svelte";
  import InfoBar from "../fluent/InfoBar.svelte";
  import Markdown from "../widgets/Markdown.svelte";
  import { app } from "../../lib/stores/app.svelte.js";
  import { changelogOf, formatTime, versions } from "../../lib/services/verhub.js";
  import { lang, t } from "../../lib/stores/i18n.svelte.js";

  let { open = $bindable(false) } = $props();

  let list = $state([]);
  let loading = $state(false);
  let error = $state("");
  /** 已拉到的列表对应的语言；换了语言再打开时重取。 */
  let loadedFor = "";
  /** 展开着的历史版本 id。 */
  let expanded = $state({});

  const currentVersion = $derived(app.info?.version ?? "");
  const shown = $derived(
    changelogOf(list, currentVersion, app.config?.verhub?.include_preview ?? false),
  );
  const current = $derived(shown.find((v) => v.version === currentVersion) ?? null);
  const history = $derived(shown.filter((v) => v !== current));

  async function load() {
    loading = true;
    error = "";
    const locale = lang();
    try {
      list = await versions(50);
      loadedFor = locale;
    } catch (err) {
      error = String(err);
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    if (open && !loading && loadedFor !== lang()) load();
  });
</script>

<ContentDialog title={t("changelog.title")} bind:open>
  {#if error && list.length === 0}
    <InfoBar severity="error">{t("changelog.failed", { err: error })}</InfoBar>
  {:else if loading && list.length === 0}
    <p class="hint">{t("changelog.loading")}</p>
  {:else if shown.length === 0}
    <p class="hint">{t("changelog.empty")}</p>
  {:else}
    <div class="log">
      {#if current}
        <section class="cur">
          <div class="head">
            <span class="tag">{current.version}</span>
            <span class="tag soft">{t("changelog.current")}</span>
            {#if current.is_preview}<span class="tag preview">{t("update.preview")}</span>{/if}
            <span class="date">{formatTime(current.published_at)}</span>
          </div>
          {#if current.title}<p class="type-body-strong">{current.title}</p>{/if}
          {#if current.content}
            <Markdown source={current.content} />
          {:else}
            <p class="hint">{t("changelog.noNotes")}</p>
          {/if}
        </section>
      {/if}

      {#if history.length}
        {#if current}<h4 class="type-body-strong">{t("changelog.history")}</h4>{/if}
        <ul class="hist">
          {#each history as v (v.id)}
            {@const isOpen = !!expanded[v.id]}
            <li class:open={isOpen}>
              <button
                type="button"
                class="row"
                aria-expanded={isOpen}
                onclick={() => (expanded[v.id] = !isOpen)}
              >
                <span class="ver">{v.version}</span>
                {#if v.is_preview}<span class="tag preview">{t("update.preview")}</span>{/if}
                {#if v.title}<span class="title">{v.title}</span>{/if}
                <span class="date">{formatTime(v.published_at)}</span>
                <span class="chev" aria-hidden="true"><IconChevronDown width="14" height="14" /></span>
              </button>
              {#if isOpen}
                <div class="notes">
                  {#if v.content}
                    <Markdown source={v.content} />
                  {:else}
                    <p class="hint">{t("changelog.noNotes")}</p>
                  {/if}
                </div>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  {/if}

  {#snippet footer()}
    {#if error && list.length === 0}
      <button class="btn" type="button" onclick={load} disabled={loading}>{t("changelog.retry")}</button>
    {/if}
    <button class="btn primary" type="button" data-autofocus onclick={() => (open = false)}>
      {t("common.close")}
    </button>
  {/snippet}
</ContentDialog>

<style>
  .log {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .cur {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px 14px;
    background: var(--card-2);
    border: 1px solid var(--stroke);
    border-radius: var(--r-card);
  }
  .head {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .tag {
    flex: none;
    padding: 2px 9px;
    border-radius: 999px;
    background: var(--accent);
    color: var(--on-accent);
    font-size: 12px;
    line-height: 16px;
    font-weight: 600;
  }
  .tag.soft {
    background: var(--subtle-hover);
    color: var(--text-2);
  }
  .tag.preview {
    background: var(--warn);
    color: var(--solid-bg);
  }
  .date {
    margin-left: auto;
    flex: none;
    font-size: 12px;
    line-height: 16px;
    color: var(--text-2);
  }
  h4 {
    margin-top: 4px;
  }

  .hist {
    list-style: none;
    padding: 0;
    margin: 0;
    border: 1px solid var(--stroke);
    border-radius: var(--r-card);
    overflow: hidden;
  }
  .hist li + li {
    border-top: 1px solid var(--divider);
  }
  .row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px;
    text-align: left;
    transition: background var(--dur-fast) var(--ease-standard);
  }
  .row:hover {
    background: var(--subtle-hover);
  }
  .row:active {
    background: var(--subtle-pressed);
  }
  .row:focus-visible {
    outline-offset: -2px;
  }
  .ver {
    flex: none;
    font-weight: 600;
  }
  .title {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-2);
  }
  .chev {
    flex: none;
    display: inline-flex;
    color: var(--text-2);
    transition: rotate var(--dur-fast) var(--ease-standard);
  }
  li.open .chev {
    rotate: 180deg;
  }
  .notes {
    padding: 4px 12px 12px;
  }
</style>
