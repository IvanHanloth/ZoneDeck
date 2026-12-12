<script>
  // 全部公告；启动时弹出的未读那一条在 Announcement.svelte。
  import IconMegaphone from "~icons/lucide/megaphone";
  import ContentDialog from "../fluent/ContentDialog.svelte";
  import Markdown from "../widgets/Markdown.svelte";
  import { app } from "../../lib/stores/app.svelte.js";
  import { formatTime } from "../../lib/services/verhub.js";
  import { t } from "../../lib/stores/i18n.svelte.js";

  let { open = $bindable(false) } = $props();
</script>

<ContentDialog title={t("about.announceCard")} bind:open>
  {#if app.announcements.length === 0}
    <p class="hint">{t("about.noAnnouncements")}</p>
  {:else}
    <ul class="anns">
      {#each app.announcements as a (a.id)}
        <li>
          <div class="ahead">
            <IconMegaphone width="14" height="14" />
            <span class="atitle">{a.title}</span>
            {#if a.is_pinned}<span class="pin">{t("about.pinned")}</span>{/if}
            <span class="adate">
              {#if a.author}{a.author} ·{/if}
              {formatTime(a.published_at)}
            </span>
          </div>
          <div class="acontent"><Markdown source={a.content} /></div>
        </li>
      {/each}
    </ul>
  {/if}

  {#snippet footer()}
    <button class="btn primary" type="button" data-autofocus onclick={() => (open = false)}>
      {t("common.close")}
    </button>
  {/snippet}
</ContentDialog>

<style>
  .anns {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .anns li {
    padding: 12px 14px;
    background: var(--card-2);
    border: 1px solid var(--stroke);
    border-radius: var(--r-card);
  }
  .ahead {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .atitle {
    font-weight: 600;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .pin {
    flex: none;
    padding: 1px 7px;
    border-radius: 999px;
    background: var(--accent);
    color: var(--on-accent);
    font-size: 12px;
    line-height: 16px;
    font-weight: 600;
  }
  .adate {
    margin-left: auto;
    flex: none;
    font-size: 12px;
    line-height: 16px;
    color: var(--text-2);
  }
  .acontent {
    margin-top: 8px;
    color: var(--text-2);
  }
</style>
