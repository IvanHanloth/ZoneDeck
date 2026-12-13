<script>
  // 首次启动征求匿名使用统计的授权。必须由用户明确选择，关不掉也点不出去；
  // 在做出选择之前后端一个字节都不会采集或写入。
  import IconChartNoAxesColumn from "~icons/lucide/chart-no-axes-column";
  import ContentDialog from "../fluent/ContentDialog.svelte";
  import {app} from "../../lib/stores/app.svelte.js";
import {analyticsUnanswered, setAnalyticsConsent} from "../../lib/stores/telemetry.svelte.js";
  import {openPrivacy} from "../../lib/services/links.js";
  import { t } from "../../lib/stores/i18n.svelte.js";

  const open = $derived(analyticsUnanswered());
  let deciding = $state(false);

  async function decide(granted) {
    if (deciding) return;
    deciding = true;
    try {
      await setAnalyticsConsent(granted, "first_run");
    } finally {
      deciding = false;
    }
  }
</script>

{#if app.config}
  <ContentDialog
    title={t("consent.title")}
    closable={false}
    dismissible={false}
    bind:open={() => open, () => {}}
  >
    <div class="body">
      <h4>
        <IconChartNoAxesColumn width="15" height="15" />
        {t("consent.heading")}
      </h4>
      <p>{t("consent.intro")}</p>
      <p>
        <button class="link" onclick={openPrivacy}>{t("consent.policy")}</button>
      </p>
    </div>

    {#snippet footer()}
      <button class="btn" disabled={deciding} onclick={() => decide(false)}>
        {t("consent.decline")}
      </button>
      <button class="btn primary" disabled={deciding} onclick={() => decide(true)}>
        {t("consent.agree")}
      </button>
    {/snippet}
  </ContentDialog>
{/if}

<style>
  .body {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  h4 {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 14px;
    line-height: 20px;
    font-weight: 600;
  }

  .link {
    color: var(--accent);
    font: inherit;
    padding: 0;
  }

  .link:hover {
    text-decoration: underline;
  }
</style>
