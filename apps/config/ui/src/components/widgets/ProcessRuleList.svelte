<script module>
  // 每个实例一个 id 前缀，供正则输入框的 aria-describedby 指向说明文字。
  let seq = 0;
</script>

<script>
  // 「进程隐藏」规则：按可执行文件路径隐藏该程序的所有窗口。
  import IconPlus from "~icons/lucide/plus";
  import IconTrash from "~icons/lucide/trash-2";
  import IconRegex from "~icons/lucide/regex";
  import IconCrosshair from "~icons/lucide/crosshair";
  import IconBox from "~icons/lucide/box";
  import IconAlert from "~icons/lucide/triangle-alert";
  import ScopeSelect from "./ScopeSelect.svelte";
  import CheckBox from "../fluent/CheckBox.svelte";
  import ComboBox from "../fluent/ComboBox.svelte";
  import { isRegexRule } from "../../lib/domain/grouping.js";
  import { t } from "../../lib/stores/i18n.svelte.js";
  import {app} from "../../lib/stores/app.svelte.js";

  let { rules = $bindable([]), onadd, onaddregex, onpick, picking = false } = $props();
  let selected = $state([]);
  const uid = `pr-${++seq}`;

  // 行内的正则输入框、匹配方式与范围下拉自己处理点击，不参与选中
  const CONTROLS = "input, select, button, textarea, label, a, [role='group']";

  const byOptions = $derived([
    { value: false, label: t("processRules.byPath") },
    { value: true, label: t("processRules.byName") },
  ]);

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
    <span class="title-text"><IconBox width="15" height="15" /> {t("processRules.title")}</span>
    <span class="count">{rules.length}</span>
    <div class="tools">
      <!-- 不用 primary：同一页的主操作只留给上方「窗口隐藏」的添加按钮 -->
      <button class="mini" title={t("processRules.addTitle")} onclick={() => onadd?.()}>
        <IconPlus width="14" height="14" /> {t("processRules.add")}
      </button>
      {#if onpick}
        <button
          class="mini"
          class:active={picking}
          disabled={picking}
          title={t("processRules.pickTitle")}
          onclick={() => onpick?.()}
        >
          <IconCrosshair width="14" height="14" /> {t("common.capture")}
        </button>
      {/if}
      <button class="mini" title={t("processRules.addRegexTitle")} onclick={() => onaddregex?.()}>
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
    aria-label={t("processRules.aria")}
  >
    {#if rules.length === 0}
      <p class="hint lv-empty">{t("processRules.empty")}</p>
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
            {@const tag = t(rule.by_name ? "processRules.nameRegexTag" : "processRules.pathRegexTag")}
            <span class="regex-tag" title={tag}>
              <IconRegex width="12" height="12" />
              <span class="tag-text">{tag}</span>
            </span>
            <input
              class="input mono regex-input"
              aria-label={tag}
              aria-invalid={broad ? "true" : undefined}
              aria-describedby={broad ? `${uid}-broad-${i}` : undefined}
              placeholder={t(
                rule.by_name
                  ? "processRules.nameRegexPlaceholder"
                  : "processRules.pathRegexPlaceholder",
              )}
              bind:value={rule.regex}
              spellcheck="false"
            />
            {#if broad}
              <span class="broad-mark" title={t("broadRegex.inputTitle")}>
                <IconAlert width="14" height="14" aria-hidden="true" />
                <span class="sr-only" id="{uid}-broad-{i}">{t("broadRegex.inputTitle")}</span>
              </span>
            {/if}
          {:else}
            {#if app.icons[rule.path]}
              <img class="ic" src={app.icons[rule.path]} alt="" />
            {:else}
              <span class="ic fallback"><IconBox width="14" height="14" /></span>
            {/if}
            {@const rpath = rule.by_name ? t("processRules.anyDirectory") : rule.path}
            <!-- 窄到路径被收掉时，完整路径仍能从名称的 title 里看到 -->
            <span class="rproc" title={rpath}>{rule.process || t("common.unknownProcess")}</span>
            <span class="rpath" class:ltr={rule.by_name} title={rpath}>{rpath}</span>
          {/if}

          <span class="by">
            <ComboBox
              compact
              bind:value={rule.by_name}
              options={byOptions}
              title={t("processRules.byTitle")}
              ariaLabel={t("processRules.byAria")}
            />
          </span>
          <ScopeSelect
            bind:includeUntitled={rule.include_untitled}
            bind:includeBackground={rule.include_background}
          />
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
  /* 名称优先：它只在路径已经让完之后才开始省略 */
  .rproc {
    flex: 0 1 auto;
    min-width: 0;
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* 匹配方式下拉定宽，不随「文件名 / 路径」变宽，也不会被挤成一个字 */
  .by {
    display: inline-flex;
    flex: none;
    width: 88px;
  }
  .by :global(.trigger) {
    width: 100%;
  }
  /* 路径从右往左省略：末段的文件名比盘符更值钱 */
  .rpath {
    flex: 1 1 0;
    min-width: 0;
    color: var(--text-2);
    font-size: 12px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    direction: rtl;
    text-align: left;
  }
  /* 「任意同名进程」不是路径，按正常方向排版 */
  .rpath.ltr {
    direction: ltr;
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

  /* 正则行先一步把标签收成图标，宽度留给输入框（title 与输入框的 aria-label 仍是全文） */
  @container (max-width: 520px) {
    .tag-text {
      display: none;
    }
  }

  /* 窄列表：路径与标签文字让位给名称和行尾控件 */
  @container (max-width: 440px) {
    .rpath,
    .tag-text {
      display: none;
    }
    .rproc {
      flex: 1 1 0;
    }
  }
</style>
