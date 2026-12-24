<script>
  // 开源协议全文。
  import ContentDialog from "../fluent/ContentDialog.svelte";
  // 直接取仓库根目录的 LICENSE，避免两份正文各自漂移。
  import LICENSE_TEXT from "../../../../../../LICENSE?raw";
  import { t } from "../../lib/stores/i18n.svelte.js";

  let { open = $bindable(false) } = $props();
</script>

<ContentDialog title={t("about.licenseCard")} bind:open>
  <p class="hint">{t("about.licenseHint")}</p>
  <pre class="license">{LICENSE_TEXT}</pre>

  {#snippet footer()}
    <button class="btn primary" type="button" data-autofocus onclick={() => (open = false)}>
      {t("common.close")}
    </button>
  {/snippet}
</ContentDialog>

<style>
  .license {
    margin: 12px 0 0;
    padding: 12px 14px;
    background: var(--card-2);
    border: 1px solid var(--stroke);
    border-radius: var(--r-card);
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 1.6;
    white-space: pre-wrap;
    word-break: break-word;
    color: var(--text-2);
    user-select: text;
  }
</style>
