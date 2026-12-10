<script module>
  // 每个实例一个 id 前缀，供正则输入框的 aria-describedby 指向说明文字。
  let seq = 0;
</script>

<script>
  // 「窗口隐藏」规则：精确规则显示标题 + 进程 + 追溯状态。
  import IconPlus from "~icons/lucide/plus";
  import IconTrash from "~icons/lucide/trash-2";
  import IconRegex from "~icons/lucide/regex";
  import IconCrosshair from "~icons/lucide/crosshair";
  import IconAppWindow from "~icons/lucide/app-window";
  import IconAlert from "~icons/lucide/triangle-alert";
  import ScopeSelect from "./ScopeSelect.svelte";
  import CheckBox from "../fluent/CheckBox.svelte";
  import { NO_TITLE, isRegexRule, traceWindowRule } from "../../lib/domain/grouping.js";
  import { t } from "../../lib/stores/i18n.svelte.js";
  import {app} from "../../lib/stores/app.svelte.js";

  let { rules = $bindable([]), onadd, onaddregex, onpick, picking = false } = $props();
  let selected = $state([]);
  const uid = `wr-${++seq}`;

  // 行内的正则输入框、范围下拉自己处理点击，不参与选中
  const CONTROLS = "input, select, button, textarea, label, a, [role='group']";

  const STATUS = {
    reacquired: { key: "windowRules.statusReacquired", cls: "warn" },
    missing: { key: "windowRules.statusMissing", cls: "danger" },
  };

  function toggle(i) {
    selected = selected.includes(i) ? selected.filter((x) => x !== i) : [...selected, i];
  }

  function onRowClick(e, i) {
    if (e.target.closest(CONTROLS)) return;
    toggle(i);
  }

  function onRowKey(e, i) {
    if (e.target !== e.currentTarget) return;
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      toggle(i);
    }
  }

  function remove() {
    if (!selected.length) return;
    rules = rules.filter((_, i) => !selected.includes(i));
    selected = [];
  }
</script>

<div class="list-box">
  <div class="list-title">
    <span class="title-text"><IconAppWindow width="15" height="15" /> {t("windowRules.title")}</span>
    <span class="count">{rules.length}</span>
    <div class="tools">
      <button class="mini primary" title={t("windowRules.addTitle")} onclick={() => onadd?.()}>
        <IconPlus width="14" height="14" /> {t("windowRules.add")}
      </button>
      {#if onpick}
        <button
          class="mini"
          class:active={picking}
          disabled={picking}
          title={t("windowRules.pickTitle")}
          onclick={() => onpick?.()}
        >
          <IconCrosshair width="14" height="14" /> {t("common.capture")}
        </button>
      {/if}
      <button class="mini" title={t("windowRules.addRegexTitle")} onclick={() => onaddregex?.()}>
        <IconRegex width="14" height="14" /> {t("windowRules.regex")}
      </button>
      <button class="mini" title={t("windowRules.removeTitle")} onclick={remove} disabled={!selected.length}>
        <IconTrash width="14" height="14" /> {t("windowRules.remove")}
      </button>
    </div>
  </div>

  <div
    class="lv-body"
    role="listbox"
    aria-multiselectable="true"
    aria-label={t("windowRules.aria")}
  >
    {#if rules.length === 0}
      <p class="hint lv-empty">{t("windowRules.empty")}</p>
    {:else}
      {#each rules as rule, i (i)}
        <div
          class="lv-row rule-row"
          class:sel={selected.includes(i)}
          role="option"
          aria-selected={selected.includes(i)}
          tabindex="0"
          onclick={(e) => onRowClick(e, i)}
          onkeydown={(e) => onRowKey(e, i)}
        >
          <CheckBox
            small
            checked={selected.includes(i)}
            onchange={() => toggle(i)}
            ariaLabel={t("windowRules.selectRule")}
          />
          {#if isRegexRule(rule)}
            {@const broad = app.broadPatterns.has(rule.regex)}
            <span class="regex-tag" title={t("windowRules.titleRegexTag")}>
              <IconRegex width="12" height="12" />
              <span class="tag-text">{t("windowRules.titleRegexTag")}</span>
            </span>
            <input
              class="input mono regex-input"
              aria-label={t("windowRules.titleRegexTag")}
              aria-invalid={broad ? "true" : undefined}
              aria-describedby={broad ? `${uid}-broad-${i}` : undefined}
              placeholder={t("windowRules.titleRegexPlaceholder")}
              bind:value={rule.regex}
              spellcheck="false"
            />
            {#if broad}
              <span class="broad-mark" title={t("broadRegex.inputTitle")}>
                <IconAlert width="14" height="14" aria-hidden="true" />
                <span class="sr-only" id="{uid}-broad-{i}">{t("broadRegex.inputTitle")}</span>
              </span>
            {/if}
            <ScopeSelect
              bind:includeUntitled={rule.include_untitled}
              bind:includeBackground={rule.include_background}
            />
          {:else}
            {@const st = traceWindowRule(rule, app.available)}
            {#if app.icons[rule.path]}
              <img class="ic" src={app.icons[rule.path]} alt="" />
            {:else}
              <span class="ic fallback"><IconAppWindow width="14" height="14" /></span>
            {/if}
            <span class="rtitle" title={rule.path}>{rule.title === NO_TITLE ? t("common.noTitleWindow") : rule.title}</span>
            <span class="rproc">{rule.process}</span>
            {#if STATUS[st]}
              <span class="badge {STATUS[st].cls}">{t(STATUS[st].key)}</span>
            {:else}
              <span class="dot live" role="img" aria-label={t("windowRules.live")} title={t("windowRules.live")}></span>
            {/if}
          {/if}
        </div>
      {/each}
    {/if}
  </div>
</div>

<style>
  /* 按列表自身宽度收放行内元素：双栏时它只有内容区的一部分，按整窗算会切错 */
  .list-box {
    container-type: inline-size;
  }
  .tools {
    flex-wrap: wrap;
    justify-content: flex-end;
  }
  .lv-body {
    overflow-x: hidden;
  }
  .rule-row {
    cursor: default;
  }
  .rule-row:focus-visible {
    outline: 2px solid var(--focus-outer);
    outline-offset: -2px;
  }
  .ic {
    width: 16px;
    height: 16px;
    flex: none;
  }
  .ic.fallback {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    opacity: 0.55;
  }
  .rtitle {
    flex: 1 1 0;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .rproc {
    color: var(--text-2);
    font-size: 12px;
    flex: 0 1 auto;
    min-width: 0;
    max-width: 40%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .regex-tag {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex: none;
    font-size: 12px;
    color: var(--accent);
  }
  /* 外观走全局 .input；这里只把高度压进 34px 的列表行 */
  /* 基准和下限都比范围胶囊（ScopeSelect，收缩系数 4）硬：挤的时候先让胶囊省略，正则得看得见 */
  .regex-input {
    flex: 1 1 120px;
    min-width: 96px;
    min-height: 26px;
    padding: 2px 8px;
  }
  /* 保存时判定为「可能过宽」，见 BroadRegexModal */
  .broad-mark {
    display: inline-flex;
    flex: none;
    color: var(--danger);
  }
  .badge {
    flex: none;
    font-size: 12px;
    line-height: 16px;
    padding: 1px 8px;
    white-space: nowrap;
    border-radius: 99px;
  }
  .badge.warn {
    color: var(--warn);
    background: color-mix(in srgb, var(--warn) 16%, transparent);
  }
  .badge.danger {
    color: var(--danger);
    background: color-mix(in srgb, var(--danger) 16%, transparent);
  }
  .dot.live {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ok);
  }

  /* 正则行先一步把标签收成图标，宽度留给输入框（title 与输入框的 aria-label 仍是全文） */
  @container (max-width: 520px) {
    .tag-text {
      display: none;
    }
  }
  /* 窄列表：进程名与标签文字让位给标题和行尾控件 */
  @container (max-width: 440px) {
    .rproc,
    .tag-text {
      display: none;
    }
  }
</style>
