<script>
  // 欢迎页（全新安装的第一屏）：大 logo、一句话说清 ZoneDeck 做什么、开始设置 / 跳过引导。
  // 语言切换在外壳标题栏里，这里不再放。不用 StepFrame：这一屏自己排版，只在窗口太矮时滚动。
  import { finishOnboarding, next } from "../../../lib/stores/onboarding.svelte.js";
  import { t } from "../../../lib/stores/i18n.svelte.js";
</script>

<div class="welcome">
  <div class="hero">
    <img class="logo" src="/logo.svg" alt="" width="96" height="96" />
    <p class="brand">ZoneDeck</p>
    <h1 class="ob-hero-title" tabindex="-1">{t("onboarding.welcome.title")}</h1>
    <p class="lead">{t("onboarding.welcome.lead")}</p>
    <div class="actions">
      <button type="button" class="ob-btn primary lg" onclick={next}>{t("onboarding.welcome.start")}</button>
      <button type="button" class="ob-btn subtle lg skip" onclick={finishOnboarding}>{t("onboarding.shell.skip")}</button>
    </div>
    <p class="ob-foot foot">{t("onboarding.common.reopenHint")}</p>
  </div>
</div>

<style>
  .welcome {
    height: 100%;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
  }
  /* 设计稿里内容顶在标题栏下 72px；窗口矮时按比例收紧，再矮就滚动。 */
  .hero {
    margin: 0 auto;
    padding: clamp(16px, 9.5vh, 72px) 24px 32px;
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
  }
  .logo {
    width: 96px;
    height: 96px;
    /* 叶子节点上的 drop-shadow，不影响任何弹层的包含块。 */
    filter: drop-shadow(0 16px 22px rgba(4, 120, 87, 0.22));
  }
  :global(:root[data-theme="dark"]) .logo {
    filter: drop-shadow(0 16px 28px rgba(16, 185, 129, 0.35));
  }
  .brand {
    margin: 14px 0 0;
    font-family: var(--font-display);
    font-size: 18px;
    line-height: 24px;
    font-weight: 600;
    letter-spacing: 0.02em;
    color: var(--text-2);
  }
  .welcome :global(.ob-hero-title) {
    margin-top: 26px;
  }
  .lead {
    margin: 16px 0 0;
    max-width: 640px;
    font-size: 16px;
    line-height: 26px;
    color: var(--text-2);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    align-items: center;
    gap: 12px;
    margin-top: 36px;
  }
  .actions .skip {
    padding: 0 18px;
  }
  /* 外壳的 .onboarding .ob-foot 会把 margin 清零，这里多带一个类压过它。 */
  .hero .foot.ob-foot {
    margin-top: 32px;
  }
</style>
