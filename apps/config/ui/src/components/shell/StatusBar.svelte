<script>
  import { t } from "../../lib/stores/i18n.svelte.js";
  import IconShield from "~icons/lucide/shield";
  import IconCheck from "~icons/lucide/check";
  import IconScrollText from "~icons/lucide/scroll-text";
  import IconRotateCw from "~icons/lucide/rotate-cw";
  import IconPower from "~icons/lucide/power";
  import IconPlay from "~icons/lucide/play";
  import {app, openLogViewer} from "../../lib/stores/app.svelte.js";
import {quitCore, restartCore, startCore} from "../../lib/stores/core.svelte.js";

  const running = $derived(app.status.running);
  // 核心在运行但问不出状态：如实说明，仍留着重启与退出。
  const unresponsive = $derived(!!app.status.unresponsive);

  // 显示核心回报的真实监控状态。
  const monitoring = $derived(app.status.monitoring);
  const monitorText = $derived(
    app.monitorPending
      ? t("status.monitorSwitching")
      : t(monitoring ? "status.monitorOn" : "status.monitorOff"),
  );
  const monitorTitle = $derived(
    t(monitoring ? "status.monitorOnTitle" : "status.monitorOffTitle"),
  );

  const statusText = $derived(
    unresponsive
      ? t("status.coreUnresponsive")
      : running === null
        ? t("status.detecting")
        : t(running ? "status.coreRunning" : "status.coreStopped"),
  );
  const statusClass = $derived(
    unresponsive ? "unresponsive" : running === null ? "pending" : running ? "online" : "offline",
  );
</script>

<footer class="statusbar">
  <div class="left">
    <span class="status {statusClass}">
      {#if running && app.status.elevated}
        <IconShield width="11" height="11" />
      {:else}
        <i class="dot"></i>
      {/if}
      <span class="txt">{statusText}</span>
    </span>

    {#if running === false}
      <button
        class="act ok"
        onclick={() => startCore(false)}
        title={t("status.startCore")}
        aria-label={t("status.startCore")}
      >
        <IconPlay width="14" height="14" />
      </button>
      <button
        class="act info"
        onclick={() => startCore(true)}
        title={t("status.startAdmin")}
        aria-label={t("status.startAdmin")}
      >
        <IconShield width="14" height="14" />
      </button>
    {:else if running || unresponsive}
      {#if !app.status.elevated}
        <button
          class="act info"
          onclick={() => restartCore(true)}
          title={t("status.restartAdmin")}
          aria-label={t("status.restartAdmin")}
        >
          <IconShield width="14" height="14" />
        </button>
      {/if}
      <button
        class="act warn"
        onclick={() => restartCore(app.status.elevated)}
        title={t("status.restartCore")}
        aria-label={t("status.restartCore")}
      >
        <IconRotateCw width="14" height="14" />
      </button>
      <button
        class="act quit"
        onclick={quitCore}
        title={t("status.quitCore")}
        aria-label={t("status.quitCore")}
      >
        <IconPower width="14" height="14" />
      </button>
    {/if}
  </div>

  <div class="right">
    <button
      class="act"
      onclick={openLogViewer}
      title={t("status.viewLog")}
      aria-label={t("status.viewLog")}
    >
      <IconScrollText width="14" height="14" />
    </button>

    {#if running}
      <span class="monitor" class:paused={!monitoring} title={monitorTitle}>
        <i class="dot"></i>
        <span class="txt">{monitorText}</span>
      </span>
    {/if}
    <span class="save" class:saving={app.saving}>
      {#if app.saving}
        <span class="txt">{t("status.saving")}</span>
      {:else}
        <IconCheck width="12" height="12" /> <span class="txt">{t("status.saved")}</span>
      {/if}
    </span>
  </div>
</footer>

<style>
  .statusbar {
    height: var(--statusbar-h);
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 0 8px 0 16px;
    background: var(--card);
    border-top: 1px solid var(--divider);
    font-size: 12px;
    line-height: 16px;
  }
  .left,
  .right {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
  }
  /* 右侧是次要信息：窄窗口下先让它收缩省略，左侧的核心状态尽量留全 */
  .left {
    flex: 0 1 auto;
    gap: 8px;
  }
  .right {
    flex: 0 10 auto;
  }
  /* 省略号只能加在文字自己的盒子上，inline-flex 容器里的裸文本截不出省略号 */
  .txt {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .status {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--text-2);
    white-space: nowrap;
    min-width: 0;
  }
  .dot {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--text-3);
  }
  .status.online {
    color: var(--ok);
  }
  .status.online .dot {
    background: var(--ok);
  }
  .status.unresponsive {
    color: var(--warn);
  }
  .status.unresponsive .dot {
    background: var(--warn);
  }
  .status.offline {
    color: var(--danger);
  }
  .status.offline .dot {
    background: var(--danger);
  }

  /* 状态栏按钮一律无底色，hover 才浮出，避免把细条塞满边框 */
  .act {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 24px;
    border-radius: var(--r-control);
    color: var(--text-2);
    transition:
      background var(--dur-fast) var(--ease-standard),
      color var(--dur-fast) var(--ease-standard);
  }
  .act:hover {
    background: var(--subtle-hover);
    color: var(--text);
  }
  .act:active {
    background: var(--subtle-pressed);
  }

  /* hover 底色由 currentColor 派生：手写 rgba 换主题时会与令牌脱钩 */
  .act.ok {
    color: var(--ok);
  }
  .act.info {
    color: var(--info);
  }
  .act.warn {
    color: var(--warn);
  }
  /* 这里不能再写 color：color 属性上的 currentColor 等于 inherit，会把语义色冲掉 */
  .act.ok:hover,
  .act.info:hover,
  .act.warn:hover {
    background: color-mix(in srgb, currentColor 12%, transparent);
  }
  /* 退出核心是常驻按钮，静止时保持中性，指上去或聚焦才亮出危险色 */
  .act.quit:hover,
  .act.quit:focus-visible {
    color: var(--danger);
    background: color-mix(in srgb, currentColor 12%, transparent);
  }

  .monitor {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    margin-left: 4px;
    color: var(--text-2);
    white-space: nowrap;
    min-width: 0;
  }
  .monitor .dot {
    background: var(--ok);
  }
  .monitor.paused {
    color: var(--warn);
  }
  .monitor.paused .dot {
    background: var(--warn);
    /* 循环的呼吸灯而非过渡：周期要慢到不抢眼，时长令牌都是一次性过渡用的，不套用 */
    animation: blink 1.2s ease-in-out infinite;
  }
  @keyframes blink {
    50% {
      opacity: 0.3;
    }
  }

  .save {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-left: 4px;
    color: var(--text-2);
    white-space: nowrap;
    min-width: 0;
  }
  .save :global(svg) {
    flex: none;
  }
  .save.saving {
    color: var(--accent);
  }
</style>
