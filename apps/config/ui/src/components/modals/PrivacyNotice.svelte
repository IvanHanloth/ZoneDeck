<script>
  // 隐私声明更新后提示一次。正在参与匿名统计的可以当场退出，其余照旧。
  import ContentDialog from "../fluent/ContentDialog.svelte";
  import { app } from "../../lib/stores/app.svelte.js";
  import {
    markPrivacySeen,
    privacyNoticeDue,
    setAnalyticsConsent,
  } from "../../lib/stores/telemetry.svelte.js";
  import { openPrivacy } from "../../lib/services/links.js";
  import { t } from "../../lib/stores/i18n.svelte.js";

  const open = $derived(privacyNoticeDue());

  function optOut() {
    markPrivacySeen();
    setAnalyticsConsent(false, "privacy_notice");
  }
</script>

{#if app.config}
  <ContentDialog
    title={t("privacyNotice.title")}
    closable={false}
    dismissible={false}
    bind:open={() => open, () => {}}
  >
    <p>{t("privacyNotice.body")}</p>
    <p>
      <button class="link" onclick={openPrivacy}>{t("consent.policy")}</button>
    </p>

    {#snippet footer()}
      {#if app.config.verhub.analytics}
        <button class="btn" onclick={optOut}>{t("privacyNotice.optOut")}</button>
      {/if}
      <button class="btn primary" onclick={markPrivacySeen}>{t("privacyNotice.gotIt")}</button>
    {/snippet}
  </ContentDialog>
{/if}

<style>
  .link {
    margin-top: 8px;
    padding: 0;
    color: var(--accent);
    font: inherit;
  }

  .link:hover {
    text-decoration: underline;
  }
</style>
