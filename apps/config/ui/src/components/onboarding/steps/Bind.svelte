<script>
  // 引导第 1 步：从正在打开的窗口里勾出要管理的，加进当前工作区。
  // 「下一步」才把勾选写进规则（与绑定页的「添加」同一套 addSelection）；
  // 「捕获」则像绑定页一样，指中的窗口立即落进当前工作区。
  import { onMount } from "svelte";
  import IconCrosshair from "~icons/lucide/crosshair";
  import IconInfo from "~icons/lucide/info";
  import StepFrame from "../StepFrame.svelte";
  import ToggleSwitch from "../../fluent/ToggleSwitch.svelte";
  import WindowList from "../../widgets/WindowList.svelte";
  import { back, go, next } from "../../../lib/stores/onboarding.svelte.js";
  import { t } from "../../../lib/stores/i18n.svelte.js";
  import { app } from "../../../lib/stores/app.svelte.js";
  import { toast } from "../../../lib/stores/toast.svelte.js";
  import { scheduleSave } from "../../../lib/stores/save.svelte.js";
  import { activeDeckId, deckById, globalScope, setGlobalField } from "../../../lib/stores/decks.svelte.js";
  import { captureIntoRules, refreshWindows } from "../../../lib/stores/windows.svelte.js";
  import { applyListFilters } from "../../../lib/domain/grouping.js";
  import { addSelection } from "../../../lib/domain/bindings.js";
  import { boundCount, pickedSelection, selectionCount } from "../../../lib/domain/onboardingBind.js";

  /** 规则写进当前工作区；万一还没有工作区（预览 mock 之类）就写顶层。 */
  const target = $derived(deckById(activeDeckId()) ?? app.config);

  /** 单独勾的窗口（hwnd）与整个勾上的程序（programKey）。 */
  let selected = $state([]);
  let programs = $state([]);
  // 列表的筛选只在这一步里用，不动主界面绑定页的那几个开关。
  let search = $state("");
  let showBackground = $state(false);
  let showUntitled = $state(false);
  /** 捕获进行中：期间按钮禁用，避免叠开第二个高亮层。 */
  let picking = $state(false);
  /** 什么都没选就点了「下一步」：底栏换成提示。 */
  let nudge = $state(false);

  const shown = $derived(applyListFilters(app.available ?? [], { showBackground, showUntitled, search }));
  const count = $derived(selectionCount(app.available ?? [], selected, programs));
  const bound = $derived(boundCount(target));
  /** 没勾新的、工作区里也还没有绑定时，「下一步」只给提示不前进。 */
  const canNext = $derived(count > 0 || bound > 0);

  $effect(() => {
    if (count > 0 || bound > 0) nudge = false;
  });

  onMount(() => {
    // 进这一步时列表可能是旧的；静默刷新，失败就沿用已有的。
    refreshWindows().catch(() => {});
  });

  async function refresh() {
    await refreshWindows().catch(() => {});
    selected = [];
    programs = [];
    toast(t("onboarding.bind.refreshed"));
  }

  async function capture() {
    if (picking || !target) return;
    picking = true;
    try {
      // 捕获直接写进规则：立即落盘，下一步「试一试」时核心已拿到新配置。
      if (await captureIntoRules("window", target)) scheduleSave(0);
    } finally {
      picking = false;
    }
  }

  function proceed() {
    if (!canNext) {
      nudge = true;
      return;
    }
    // 立即落盘而非等 600 ms 防抖：下一步马上要按热键，核心得先读到规则与「一并隐藏」的开关。
    scheduleSave(0);
    if (count > 0 && target) {
      const pick = pickedSelection(app.available ?? [], selected, programs);
      const result = addSelection(target, { ...pick, live: app.available ?? [] });
      target.window_rules = result.window_rules;
      target.process_rules = result.process_rules;
      selected = [];
      programs = [];
      if (result.skipped) toast(t("onboarding.bind.unidentified", { count: result.skipped }), true);
    }
    next();
  }
</script>

<StepFrame title={t("onboarding.bind.title")} lead={t("onboarding.bind.lead")}>
  <div class="bind-card">
    <div class="list">
      <WindowList
        title={t("onboarding.bind.listTitle")}
        windows={shown}
        bind:selected
        bind:programs
        bind:search
        bind:showBackground
        bind:showUntitled
        onrefresh={refresh}
      />
    </div>

    <div class="strip" class:nudge>
      <span class="strip-icon"><IconInfo width="16" height="16" /></span>
      <p class="strip-text" role="status">
        {nudge ? t("onboarding.bind.nudge") : t("onboarding.bind.hint")}
      </p>
      {#if count > 0}
        <span class="strip-count">{t("onboarding.bind.selected", { count })}</span>
      {:else if bound > 0}
        <span class="strip-count">{t("onboarding.bind.alreadyBound", { count: bound })}</span>
      {/if}
      <button
        type="button"
        class="mini"
        class:active={picking}
        disabled={picking}
        title={t("onboarding.bind.captureTitle")}
        onclick={capture}
      >
        <IconCrosshair width="14" height="14" />
        {t("onboarding.bind.capture")}
      </button>
    </div>

    <div class="strip self">
      <div class="self-text">
        <p class="self-name">{t("hide.hideConfig")}</p>
        <p class="self-desc">{t("onboarding.bind.hideConfigDesc")}</p>
      </div>
      <ToggleSwitch
        bind:checked={
          () => !!globalScope().hide_config_after_hide,
          (v) => setGlobalField("hide_config_after_hide", v)
        }
        ariaLabel={t("hide.hideConfig")}
      />
    </div>
  </div>

  {#snippet footer()}
    <button type="button" class="ob-btn secondary" onclick={back}>{t("onboarding.common.back")}</button>
    <span class="ob-spacer"></span>
    <button type="button" class="ob-btn subtle" onclick={() => go("workspaces")}>{t("onboarding.common.skipStep")}</button>
    <button
      type="button"
      class="ob-btn primary"
      aria-disabled={canNext ? undefined : "true"}
      onclick={proceed}
    >
      {t("onboarding.common.next")}
    </button>
  {/snippet}
</StepFrame>

<style>
  /* 毛玻璃底放在伪元素上：backdrop-filter 会让元素成为 fixed 子孙的包含块，
     WindowList 里的下拉（Flyout）是 position:fixed，挂在它下面会错位。 */
  .bind-card {
    position: relative;
    isolation: isolate;
    display: flex;
    flex-direction: column;
    /* 默认窗口（760 高）下约 440px，矮窗口时保底 260px，由外层内容区滚动 */
    height: max(260px, calc(100vh - 320px));
    border-radius: 20px;
  }
  .bind-card::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    border-radius: inherit;
    background: var(--ob-surface);
    -webkit-backdrop-filter: blur(22px) saturate(1.4);
    backdrop-filter: blur(22px) saturate(1.4);
    box-shadow:
      0 0 0 1px var(--ob-surface-ring),
      var(--ob-surface-shadow);
  }

  .list {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  /* 列表自带的外壳让给卡片：去掉底色、描边与圆角，标题条加高对齐设计 */
  .list :global(.list-box) {
    background: transparent;
    border: none;
    border-radius: 20px 20px 0 0;
  }
  .list :global(.list-title) {
    min-height: 52px;
    padding: 8px 12px 8px 18px;
  }

  .strip {
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 12px 12px 18px;
    border-top: 1px solid var(--divider);
  }
  .strip.self {
    padding-right: 18px;
  }
  .self-text {
    flex: 1;
    min-width: 0;
  }
  .self-name,
  .self-desc {
    margin: 0;
  }
  .self-name {
    font-size: 13px;
    line-height: 20px;
    font-weight: 600;
  }
  .self-desc {
    font-size: 12px;
    line-height: 18px;
    color: var(--text-2);
  }
  .strip-icon {
    flex: none;
    display: inline-flex;
    color: var(--accent);
  }
  .strip-text {
    flex: 1;
    min-width: 0;
    margin: 0;
    font-size: 12px;
    line-height: 18px;
    color: var(--text-2);
  }
  .strip.nudge .strip-icon,
  .strip.nudge .strip-text {
    color: var(--warn);
  }
  .strip.nudge .strip-text {
    font-weight: 600;
  }
  .strip-count {
    flex: none;
    font-size: 13px;
    font-weight: 600;
    color: var(--accent);
    white-space: nowrap;
  }
  .strip .mini {
    flex: none;
    height: 32px;
    padding: 0 12px;
    font-size: 13px;
    font-weight: 600;
  }
</style>
