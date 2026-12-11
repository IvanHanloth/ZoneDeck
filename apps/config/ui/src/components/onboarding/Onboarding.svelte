<script>
  // 新手引导外壳：开着时替换主界面（标题栏、导航、正文、状态栏），弹窗、Toast 与缩放热区留在外面。
  // 自带标题栏（跳过引导 / 最小化 / 关闭）、logo 与进度条、底部光晕与半色调圆点。
  //
  // 换步动画只动 left 与 opacity，任何一层祖先都不能带 transform：
  // 步骤里的 ContentDialog、HotkeyRecorder 是 position:fixed，会以带 transform 的祖先为包含块而错位。
  import { onMount, tick } from "svelte";
  import ComboBox from "../fluent/ComboBox.svelte";
  import Welcome from "./steps/Welcome.svelte";
  import Upgrade from "./steps/Upgrade.svelte";
  import Bind from "./steps/Bind.svelte";
  import Try from "./steps/Try.svelte";
  import Workspaces from "./steps/Workspaces.svelte";
  import Sets from "./steps/Sets.svelte";
  import Scope from "./steps/Scope.svelte";
  import Done from "./steps/Done.svelte";
  import { win } from "../../lib/ipc/index.js";
  import { app } from "../../lib/stores/app.svelte.js";
  import { LANGS, LANG_AUTO, LANG_NAMES, t } from "../../lib/stores/i18n.svelte.js";
  import { finishOnboarding, onboarding } from "../../lib/stores/onboarding.svelte.js";
  import { progress } from "../../lib/domain/onboarding.js";

  const STEP_VIEWS = { welcome: Welcome, upgrade: Upgrade, bind: Bind, try: Try, workspaces: Workspaces, sets: Sets, scope: Scope, done: Done };
  const View = $derived(STEP_VIEWS[onboarding.step] ?? Welcome);

  const prog = $derived(progress(onboarding.variant, onboarding.step));
  /** 开场页（欢迎 / 升级欢迎）不出 logo 与进度条，内容自带大 logo。 */
  const intro = $derived(prog.index === 0);
  const finished = $derived(prog.index > prog.total);
  /** 标题栏的「跳过引导」只在中间各步出现：开场页有自己的跳过按钮，完成页没得跳。 */
  const skippable = $derived(!intro && !finished);
  const segments = $derived(
    Array.from({ length: prog.total }, (_, i) => {
      const n = i + 1;
      return n === prog.index ? "current" : n < prog.index ? "done" : "todo";
    }),
  );
  const progressLabel = $derived(
    finished
      ? t("onboarding.shell.progressDone")
      : t("onboarding.shell.progress", { step: prog.index, total: prog.total }),
  );

  const langOptions = $derived([
    { value: LANG_AUTO, label: t("options.languageAuto") },
    ...LANGS.map((tag) => ({ value: tag, label: LANG_NAMES[tag] })),
  ]);

  // 半色调圆点：12 行、间距 18px，自上而下由小到大、由浅到深；亮暗两套颜色由 CSS 按主题选。
  const LIGHT = [[209, 250, 229], [110, 231, 183], [52, 211, 153]];
  const DARK = [[6, 95, 70], [16, 185, 129], [110, 231, 183]];
  const mix = (a, b, k) => a.map((v, i) => Math.round(v + (b[i] - v) * k));
  const tone = (pal, k) => (k < 0.5 ? mix(pal[0], pal[1], k / 0.5) : mix(pal[1], pal[2], (k - 0.5) / 0.5));
  const DOT_ROWS = Array.from({ length: 12 }, (_, i) => {
    const k = i / 11;
    const r = 0.55 + k * 2.6;
    return {
      light: `rgba(${tone(LIGHT, k).join(",")},${(0.12 + k * 0.5).toFixed(2)})`,
      dark: `rgba(${tone(DARK, k).join(",")},${(0.14 + k * 0.66).toFixed(2)})`,
      r: `${r.toFixed(2)}px`,
      r2: `${(r + 0.7).toFixed(2)}px`,
      // 自下而上逐行亮起。
      delay: `${(11 - i) * 55}ms`,
    };
  });

  // 换步后把焦点交给新一步的标题，读屏与键盘用户都从页首开始。
  let stageEl = $state(null);
  let focusedStep = onboarding.step;
  $effect(() => {
    const step = onboarding.step;
    if (step === focusedStep) return;
    focusedStep = step;
    tick().then(() => stageEl?.querySelector("h1")?.focus({ preventScroll: true }));
  });
  // 打开时触发的按钮（关于页之类）随主界面卸下，焦点会掉到 body：交给第一步的标题。
  onMount(() => {
    tick().then(() => stageEl?.querySelector("h1")?.focus({ preventScroll: true }));
  });
</script>

<section class="onboarding" aria-label={t("onboarding.shell.regionAria")}>
  <div class="glow" aria-hidden="true"></div>
  <div class="dots" aria-hidden="true">
    {#each DOT_ROWS as row}
      <div
        class="dot-row"
        style:--dot-light={row.light}
        style:--dot-dark={row.dark}
        style:--dot-r={row.r}
        style:--dot-r2={row.r2}
        style:animation-delay={row.delay}
      ></div>
    {/each}
  </div>

  <header class="ob-bar" data-tauri-drag-region role="presentation" ondblclick={() => win.toggleMaximize()}>
    <div class="bar-start" data-tauri-drag-region>
      {#if intro && app.config?.setting}
        <div class="lang">
          <ComboBox
            compact
            bind:value={app.config.setting.language}
            options={langOptions}
            ariaLabel={t("onboarding.shell.language")}
            title={t("onboarding.shell.language")}
          />
        </div>
      {/if}
    </div>
    <div class="bar-end">
      {#if skippable}
        <button type="button" class="skip" onclick={finishOnboarding}>{t("onboarding.shell.skip")}</button>
      {/if}
      <button
        type="button"
        class="tb-btn"
        title={t("titlebar.minimize")}
        aria-label={t("titlebar.minimize")}
        onclick={() => win.minimize()}
      >
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
          <path d="M0 5h10" stroke="currentColor" stroke-width="1" />
        </svg>
      </button>
      <button
        type="button"
        class="tb-btn"
        title={app.maximized ? t("titlebar.restore") : t("titlebar.maximize")}
        aria-label={app.maximized ? t("titlebar.restore") : t("titlebar.maximize")}
        onclick={() => win.toggleMaximize()}
      >
        {#if app.maximized}
          <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1" aria-hidden="true">
            <rect x="0.5" y="2.5" width="7" height="7" />
            <path d="M2.5 2.5V0.5h7v7h-2" />
          </svg>
        {:else}
          <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1" aria-hidden="true">
            <rect x="0.5" y="0.5" width="9" height="9" />
          </svg>
        {/if}
      </button>
      <button
        type="button"
        class="tb-btn close"
        title={t("titlebar.close")}
        aria-label={t("titlebar.close")}
        onclick={() => win.close()}
      >
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
          <path d="M0.5 0.5l9 9M9.5 0.5l-9 9" stroke="currentColor" stroke-width="1" />
        </svg>
      </button>
    </div>
  </header>

  {#if !intro}
    <div class="ob-head" data-tauri-drag-region>
      <div class="brand" data-tauri-drag-region>
        <img src="/logo.svg" alt="" width="30" height="30" data-tauri-drag-region />
        <span data-tauri-drag-region>ZoneDeck</span>
      </div>
      <div class="segments" role="img" aria-label={progressLabel}>
        {#each segments as seg}
          <span class="seg {seg}"></span>
        {/each}
      </div>
    </div>
  {/if}

  <div class="stage" bind:this={stageEl}>
    {#key onboarding.step}
      <div class="ob-step" class:back={onboarding.dir < 0}>
        <View />
      </div>
    {/key}
  </div>
</section>

<style>
  /* ---- 外壳 ---- */
  .onboarding {
    --ob-bg: #f5f7f6;
    --ob-glow: radial-gradient(
      closest-side,
      rgba(16, 185, 129, 0.34),
      rgba(52, 211, 153, 0.22) 40%,
      rgba(167, 243, 208, 0.12) 68%,
      rgba(209, 250, 229, 0) 100%
    );
    --ob-seg-done: #047857;
    --ob-seg-todo: rgba(0, 0, 0, 0.12);
    --ob-surface: rgba(255, 255, 255, 0.78);
    --ob-surface-ring: rgba(0, 0, 0, 0.06);
    --ob-surface-shadow: 0 30px 60px -28px rgba(4, 120, 87, 0.4);
    --ob-secondary: #ffffff;
    --ob-secondary-ring: rgba(0, 0, 0, 0.1);
    --ob-primary-ink: #ffffff;
    --ob-primary-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.22), 0 10px 24px -10px rgba(4, 120, 87, 0.7);
    --ob-tint: rgba(4, 120, 87, 0.1);
    --ob-chip: #ffffff;
    --ob-chip-ring: rgba(0, 0, 0, 0.09);
    /* 脚注小字：浅色底上 --text-3 只有约 3.3:1，按设计稿加深到约 4.6:1。 */
    --ob-foot-ink: rgba(0, 0, 0, 0.56);

    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    /* clip 而非 hidden：hidden 仍是可滚动容器，焦点移动或 scrollIntoView 会把整块外壳卷走。 */
    overflow: hidden;
    overflow: clip;
    background: var(--ob-bg);
    color: var(--text);
    /* 低于 ContentDialog 等弹层，高于普通内容。 */
    z-index: 0;
  }
  :global(:root[data-theme="dark"]) .onboarding {
    --ob-bg: #0f1412;
    --ob-glow: radial-gradient(
      closest-side,
      rgba(16, 185, 129, 0.5),
      rgba(16, 185, 129, 0.24) 42%,
      rgba(4, 120, 87, 0.1) 70%,
      rgba(4, 120, 87, 0) 100%
    );
    --ob-seg-done: #34d399;
    --ob-seg-todo: rgba(255, 255, 255, 0.16);
    --ob-surface: rgba(255, 255, 255, 0.06);
    --ob-surface-ring: rgba(255, 255, 255, 0.08);
    --ob-surface-shadow: 0 30px 60px -28px rgba(0, 0, 0, 0.6);
    --ob-secondary: #252b29;
    --ob-secondary-ring: rgba(255, 255, 255, 0.12);
    --ob-primary-ink: #022c22;
    --ob-primary-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.22), 0 10px 24px -12px rgba(52, 211, 153, 0.55);
    --ob-tint: rgba(52, 211, 153, 0.14);
    --ob-chip: rgba(255, 255, 255, 0.07);
    --ob-chip-ring: rgba(255, 255, 255, 0.1);
    --ob-foot-ink: var(--text-3);
  }

  /* ---- 底部光晕与半色调圆点：打开时光晕升起、圆点自下而上逐行亮起 ---- */
  .glow {
    position: absolute;
    left: 50%;
    bottom: -250px;
    width: 1900px;
    height: 470px;
    margin-left: -950px;
    border-radius: 50%;
    background: var(--ob-glow);
    pointer-events: none;
    z-index: -1;
    animation: glow-rise 900ms var(--ease-out) both;
  }
  .dots {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    display: flex;
    flex-direction: column;
    pointer-events: none;
    z-index: -1;
    -webkit-mask-image: radial-gradient(64% 120% at 50% 100%, #000 38%, rgba(0, 0, 0, 0.55) 62%, transparent 100%);
    mask-image: radial-gradient(64% 120% at 50% 100%, #000 38%, rgba(0, 0, 0, 0.55) 62%, transparent 100%);
  }
  .dot-row {
    --dot: var(--dot-light);
    height: 18px;
    background-image: radial-gradient(circle at center, var(--dot) var(--dot-r), transparent var(--dot-r2));
    background-size: 18px 18px;
    background-position: center;
    animation: dot-on 360ms var(--ease-standard) both;
  }
  :global(:root[data-theme="dark"]) .dot-row {
    --dot: var(--dot-dark);
  }
  @keyframes glow-rise {
    from {
      bottom: -380px;
      opacity: 0;
    }
  }
  @keyframes dot-on {
    from {
      opacity: 0;
    }
  }

  /* ---- 标题栏 ---- */
  .ob-bar {
    flex: none;
    height: 40px;
    display: flex;
    align-items: stretch;
    justify-content: space-between;
  }
  .bar-start {
    flex: 1;
    display: flex;
    align-items: center;
    padding-left: 8px;
  }
  .lang {
    width: 168px;
  }
  .bar-end {
    display: flex;
    align-items: stretch;
  }
  .skip {
    align-self: center;
    height: 32px;
    padding: 0 12px;
    margin-right: 6px;
    border-radius: 6px;
    color: var(--text-2);
    font-size: 13px;
    transition: background var(--dur-fast) var(--ease-standard);
  }
  .skip:hover {
    background: var(--subtle-hover);
    color: var(--text);
  }
  .tb-btn {
    width: 46px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--text-2);
    transition:
      background var(--dur-fast) var(--ease-standard),
      color var(--dur-fast) var(--ease-standard);
  }
  .tb-btn:hover {
    background: var(--subtle-hover);
    color: var(--text);
  }
  .tb-btn.close:hover {
    background: #c42b1c;
    color: #fff;
  }
  .tb-btn:focus-visible {
    outline-offset: -3px;
  }

  /* ---- logo 与进度条 ---- */
  .ob-head {
    flex: none;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 16px;
    padding-top: 4px;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    font-family: var(--font-display);
    font-size: 17px;
    line-height: 22px;
    font-weight: 600;
    letter-spacing: 0.01em;
  }
  .brand img {
    width: 30px;
    height: 30px;
  }
  .segments {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .seg {
    display: block;
    width: 24px;
    height: 4px;
    border-radius: 2px;
    background: var(--ob-seg-todo);
    transition:
      width var(--dur-slow) var(--ease-out),
      background var(--dur-slow) var(--ease-standard);
  }
  .seg.done {
    background: var(--ob-seg-done);
  }
  .seg.current {
    width: 40px;
    background: linear-gradient(90deg, #6ee7b7, #10b981);
  }

  /* ---- 步骤舞台：换步时整块从一侧滑入（left + opacity，不用 transform） ---- */
  .stage {
    position: relative;
    flex: 1;
    min-height: 0;
  }
  .ob-step {
    position: absolute;
    top: 0;
    left: 0;
    width: 100%;
    height: 100%;
    animation: step-in var(--dur-slow) var(--ease-out) both;
  }
  .ob-step.back {
    animation-name: step-in-back;
  }
  @keyframes step-in {
    from {
      left: 48px;
      opacity: 0;
    }
  }
  @keyframes step-in-back {
    from {
      left: -48px;
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .glow,
    .dot-row,
    .ob-step,
    .seg {
      animation: none;
      transition: none;
    }
  }

  /* ---- 步骤内容共用的类：各步直接用，不必自己再写一遍 ---- */
  .onboarding :global(.ob-hero-title) {
    margin: 0;
    font-family: var(--font-display);
    font-size: 46px;
    line-height: 56px;
    font-weight: 600;
    letter-spacing: 0.02em;
  }
  .onboarding :global(.ob-title) {
    margin: 0;
    font-family: var(--font-display);
    font-size: 30px;
    line-height: 38px;
    font-weight: 600;
    letter-spacing: 0.02em;
    outline: none;
  }
  .onboarding :global(.ob-hero-title:focus-visible),
  .onboarding :global(.ob-title:focus-visible) {
    outline: none;
  }
  .onboarding :global(.ob-lead) {
    margin: 8px 0 0;
    font-size: 15px;
    line-height: 24px;
    color: var(--text-2);
  }
  .onboarding :global(.ob-foot) {
    margin: 0;
    font-size: 12px;
    line-height: 16px;
    color: var(--ob-foot-ink);
  }
  .onboarding :global(.ob-section-title) {
    margin: 0;
    font-size: 14px;
    line-height: 20px;
    font-weight: 600;
  }

  /* 毛玻璃放在伪元素上：backdrop-filter 会让元素成为 position:fixed 子孙的包含块，
     卡片里的 HotkeyRecorder、ContentDialog、下拉 Flyout 就会错位。isolation 让伪元素的 -1 层留在卡片内。 */
  .onboarding :global(.ob-card) {
    position: relative;
    isolation: isolate;
    box-sizing: border-box;
    padding: 18px;
    border-radius: 20px;
    box-shadow:
      0 0 0 1px var(--ob-surface-ring),
      var(--ob-surface-shadow);
  }
  .onboarding :global(.ob-card)::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    border-radius: inherit;
    background: var(--ob-surface);
    -webkit-backdrop-filter: blur(22px) saturate(1.4);
    backdrop-filter: blur(22px) saturate(1.4);
    pointer-events: none;
  }

  .onboarding :global(.ob-btn) {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    height: 40px;
    padding: 0 20px;
    border-radius: 10px;
    font: inherit;
    font-size: 14px;
    font-weight: 600;
    white-space: nowrap;
    color: var(--text);
    transition:
      background var(--dur-fast) var(--ease-standard),
      box-shadow var(--dur-fast) var(--ease-standard),
      color var(--dur-fast) var(--ease-standard);
  }
  .onboarding :global(.ob-btn.lg) {
    height: 44px;
    padding: 0 30px;
    font-size: 15px;
  }
  .onboarding :global(.ob-btn.primary) {
    padding: 0 26px;
    background: var(--accent);
    color: var(--ob-primary-ink);
    box-shadow: var(--ob-primary-shadow);
  }
  .onboarding :global(.ob-btn.lg.primary) {
    padding: 0 30px;
  }
  .onboarding :global(.ob-btn.primary:hover) {
    background: var(--accent-hover);
  }
  .onboarding :global(.ob-btn.primary:active) {
    background: var(--accent-pressed);
  }
  .onboarding :global(.ob-btn.secondary) {
    background: var(--ob-secondary);
    box-shadow:
      0 0 0 1px var(--ob-secondary-ring),
      0 6px 16px -6px rgba(0, 0, 0, 0.35);
  }
  .onboarding :global(.ob-btn.secondary:hover) {
    background: color-mix(in srgb, var(--ob-secondary) 92%, var(--text));
  }
  .onboarding :global(.ob-btn.subtle) {
    padding: 0 16px;
    background: transparent;
    color: var(--text-2);
  }
  .onboarding :global(.ob-btn.subtle:hover) {
    background: var(--subtle-hover);
    color: var(--text);
  }
  .onboarding :global(.ob-btn:disabled),
  .onboarding :global(.ob-btn[aria-disabled="true"]) {
    background: var(--accent-disabled);
    color: var(--text-disabled);
    box-shadow: none;
    cursor: not-allowed;
  }
  .onboarding :global(.ob-btn.subtle:disabled) {
    background: transparent;
  }

  .onboarding :global(.ob-spacer) {
    flex: 1;
  }

  .onboarding :global(.ob-badge) {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 24px;
    padding: 0 10px;
    border-radius: 12px;
    background: var(--ob-tint);
    color: var(--accent);
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
  }
  .onboarding :global(.ob-chip) {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 26px;
    padding: 0 9px 0 4px;
    box-sizing: border-box;
    border-radius: 13px;
    background: var(--ob-chip);
    box-shadow: 0 0 0 1px var(--ob-chip-ring);
    font-size: 12px;
  }
  .onboarding :global(.ob-kbd) {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 28px;
    height: 28px;
    padding: 0 8px;
    box-sizing: border-box;
    border-radius: 6px;
    background: var(--ob-chip);
    box-shadow:
      0 0 0 1px var(--ob-chip-ring),
      0 2px 0 var(--ob-chip-ring);
    font-family: var(--font-ui);
    font-size: 13px;
    font-weight: 600;
  }
  .onboarding :global(.ob-icon-tile) {
    width: 28px;
    height: 28px;
    flex: none;
    border-radius: 8px;
    background: var(--ob-tint);
    color: var(--accent);
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
</style>
