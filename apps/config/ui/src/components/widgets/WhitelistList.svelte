<script module>
  // 每个实例一个 id 前缀，供正则输入框的 aria-describedby 指向说明文字。
  let seq = 0;
</script>

<script>
  // 「白名单」：按进程声明在哪些模式下跳过；行尾是隐藏 / 冻结 / 静音三个开关。
  import IconPlus from "~icons/lucide/plus";
  import IconTrash from "~icons/lucide/trash-2";
  import IconRegex from "~icons/lucide/regex";
  import IconShieldCheck from "~icons/lucide/shield-check";
  import IconBox from "~icons/lucide/box";
  import IconLock from "~icons/lucide/lock";
  import IconEyeOff from "~icons/lucide/eye-off";
  import IconSnowflake from "~icons/lucide/snowflake";
  import IconVolumeOff from "~icons/lucide/volume-off";
  import IconAlert from "~icons/lucide/triangle-alert";
  import CheckBox from "../fluent/CheckBox.svelte";
  import ComboBox from "../fluent/ComboBox.svelte";
  import { isRegexRule } from "../../lib/domain/grouping.js";
  import { t } from "../../lib/stores/i18n.svelte.js";
  import {app} from "../../lib/stores/app.svelte.js";

  let { rules = $bindable([]), onadd, onaddregex } = $props();
  let selected = $state([]);
  const uid = `wl-${++seq}`;

  // 行内的正则输入框、匹配方式下拉与三个模式开关自己处理点击，不参与选中
  const CONTROLS = "input, select, button, textarea, label, a, [role='group']";

  // 三个模式开关。文案键须为字面量，供 scripts/i18n-check.ps1 静态检查。
  const MODES = [
    { field: "ignore_hide", icon: IconEyeOff, label: "whitelist.ignoreHide", short: "whitelist.colHide" },
    { field: "ignore_freeze", icon: IconSnowflake, label: "whitelist.ignoreFreeze", short: "whitelist.colFreeze" },
    { field: "ignore_mute", icon: IconVolumeOff, label: "whitelist.ignoreMute", short: "whitelist.colMute" },
  ];

  const byOptions = $derived([
    { value: false, label: t("processRules.byPath") },
    { value: true, label: t("processRules.byName") },
  ]);

  // 三个开关相互独立，互不联动。
  function setMode(rule, field, on) {
    rule[field] = on;
  }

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
    <span class="title-text"><IconShieldCheck width="15" height="15" /> {t("whitelist.title")}</span>
    <span class="count">{rules.length + app.whitelistBuiltins.length}</span>
    <div class="tools">
      <button class="mini primary" title={t("whitelist.addTitle")} onclick={() => onadd?.()}>
        <IconPlus width="14" height="14" /> {t("whitelist.add")}
      </button>
      <button class="mini" title={t("whitelist.addRegexTitle")} onclick={() => onaddregex?.()}>
        <IconRegex width="14" height="14" /> {t("windowRules.regex")}
      </button>
      <button class="mini" title={t("windowRules.removeTitle")} onclick={remove} disabled={!selected.length}>
        <IconTrash width="14" height="14" /> {t("windowRules.remove")}
      </button>
    </div>
  </div>

  <!-- 列头只给看的人用：每个开关自带完整的 aria-label，读屏不需要再念一遍。 -->
  <div class="col-head" aria-hidden="true">
    <span class="h-name">{t("whitelist.colProgram")}</span>
    <span class="h-skip">{t("whitelist.colSkip")}</span>
    <div class="modes">
      {#each MODES as mode (mode.field)}
        <span class="mode-cell h-mode" title={t(mode.label)}>
          <mode.icon width="12" height="12" />
          <span class="h-text">{t(mode.short)}</span>
        </span>
      {/each}
    </div>
  </div>

  <div
    class="lv-body"
    role="listbox"
    aria-multiselectable="true"
    aria-label={t("whitelist.aria")}
  >
    <!-- 内置项排在最前，不可编辑、不可删除。 -->
    {#each app.whitelistBuiltins as builtin (builtin.key)}
      {@const names = builtin.names.join(t("common.listSep"))}
      <div class="lv-row rule-row builtin">
        <span class="lock" title={t("whitelist.builtinLocked")}>
          <IconLock width="13" height="13" />
        </span>
        <span class="ic fallback"><IconShieldCheck width="14" height="14" /></span>
        <!-- 标签可能被省略，title 里要带上全名；这一行没有下拉，不留 88px 的空位，名称和映像名直接排到开关列 -->
        <span class="rproc" title="{t('whitelist.builtinCore')} · {names}">{t("whitelist.builtinCore")}</span>
        <span class="rpath ltr" title={names}>{names}</span>
        <div class="modes">
          {#each MODES as mode (mode.field)}
            {@const on = mode.field === "ignore_freeze"}
            <span class="mode-cell">
              <span
                class="mode"
                class:on
                title={t(on ? "whitelist.builtinLocked" : mode.label)}
              >
                <mode.icon width="13" height="13" />
              </span>
            </span>
          {/each}
        </div>
      </div>
    {/each}

    {#if rules.length === 0}
      <p class="hint lv-empty">{t("whitelist.empty")}</p>
    {/if}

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
        <div class="modes">
          {#each MODES as mode (mode.field)}
            <span class="mode-cell">
              <label class="mode" class:on={rule[mode.field]} title={t(mode.label)}>
                <input
                  type="checkbox"
                  checked={rule[mode.field]}
                  aria-label={t(mode.label)}
                  onchange={(e) => setMode(rule, mode.field, e.currentTarget.checked)}
                />
                <mode.icon width="13" height="13" />
              </label>
            </span>
          {/each}
        </div>
      </div>
    {/each}
  </div>
</div>

<style>
  /* 按列表自身宽度收放行内元素：双栏时它只有内容区的一部分，按整窗算会切错 */
  .list-box {
    container-type: inline-size;
    /* 三个开关列的列宽，列头与每一行共用同一个值才能对齐 */
    --mode-w: 40px;
    --by-w: 88px;
  }
  .tools {
    flex-wrap: wrap;
    justify-content: flex-end;
  }
  /* 始终留出滚动条槽：否则条目一多，行尾开关整体左移，就和列头错开了 */
  .lv-body {
    scrollbar-gutter: stable;
    overflow-x: hidden;
  }

  /* 列头：左右留白 = lv-body 的 6px + lv-row 的 10px，右侧再加滚动条槽 */
  .col-head {
    display: flex;
    align-items: flex-end;
    gap: 10px;
    flex: none;
    padding: 6px calc(16px + var(--scrollbar-w)) 4px 16px;
    border-bottom: 1px solid var(--divider);
    color: var(--text-2);
    font-size: 12px;
    line-height: 16px;
  }
  .h-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* 「跳过」紧贴三列左侧，连起来读作「跳过：隐藏 / 冻结 / 静音」 */
  .h-skip {
    flex: none;
  }
  .h-mode {
    flex-direction: column;
    align-items: center;
    gap: 2px;
    white-space: nowrap;
  }

  .rule-row {
    cursor: default;
  }
  .rule-row:focus-visible {
    outline: 2px solid var(--focus-outer);
    outline-offset: -2px;
  }
  .rule-row.builtin {
    color: var(--text-2);
  }
  .lock {
    display: inline-flex;
    flex: none;
    width: 13px;
    color: var(--text-3);
  }
  /* 匹配方式下拉定宽：各行的开关列才能对齐 */
  .by {
    display: inline-flex;
    flex: none;
    width: var(--by-w);
  }
  .by :global(.trigger) {
    width: 100%;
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
  /* 非路径的次文本（映像名列表、任意目录说明）按正常方向排版 */
  .rpath.ltr {
    direction: ltr;
  }
  .regex-tag {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    /* 行里其余项都不收缩：标签文字得能让位，否则行尾的开关会被顶出去裁掉 */
    flex: 0 1 auto;
    min-width: 12px;
    overflow: hidden;
    font-size: 12px;
    color: var(--accent);
  }
  .regex-tag :global(svg) {
    flex: none;
  }
  .tag-text {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* 外观走全局 .input；这里只把高度压进 34px 的列表行 */
  .regex-input {
    flex: 1 1 120px;
    min-width: 60px;
    min-height: 26px;
    padding: 2px 8px;
  }
  /* 保存时判定为「可能过宽」，见 BroadRegexModal */
  .broad-mark {
    display: inline-flex;
    flex: none;
    color: var(--danger);
  }

  .modes {
    flex: none;
    display: flex;
  }
  .mode-cell {
    display: inline-flex;
    justify-content: center;
    flex: none;
    width: var(--mode-w);
  }
  /* 开着的开关只上一层 accent 淡染：每行三个实心色块会把整页的重点抢光，
     实心 accent 留给「添加」这类主操作 */
  .mode {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 24px;
    border-radius: var(--r-control);
    border: 1px solid var(--stroke);
    border-bottom-color: var(--stroke-strong);
    background: var(--control);
    color: var(--text-3);
    transition:
      background var(--dur-fast) var(--ease-standard),
      border-color var(--dur-fast) var(--ease-standard),
      color var(--dur-fast) var(--ease-standard);
  }
  .mode:hover:not(.on) {
    background: var(--control-hover);
    color: var(--text);
  }
  .mode.on {
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    border-color: var(--accent);
  }
  /* 开 / 关不能只靠色相分辨：实色描边之外再加一道底部短条，色弱时也看得出形状差别 */
  .mode.on::after {
    content: "";
    position: absolute;
    left: 50%;
    bottom: 1px;
    width: 12px;
    height: 2px;
    margin-left: -6px;
    border-radius: 1px;
    background: var(--accent);
  }
  .mode.on:hover {
    background: color-mix(in srgb, var(--accent) 22%, transparent);
  }
  /* 勾选态由外层 label 的配色表达 */
  .mode input[type="checkbox"] {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
    pointer-events: none;
  }
  .mode:has(input:focus-visible) {
    outline: 2px solid var(--focus-outer);
    outline-offset: 2px;
    box-shadow: 0 0 0 1px var(--focus-inner);
  }
  /* 内置行的开关是只读展示 */
  .rule-row.builtin .mode {
    cursor: not-allowed;
  }
  .rule-row.builtin .mode:hover:not(.on) {
    background: var(--control);
    color: var(--text-3);
  }
  .rule-row.builtin .mode.on:hover {
    background: color-mix(in srgb, var(--accent) 14%, transparent);
  }

  /* 正则行的固定项比普通行多，标签文字先一步收成图标（title 与输入框的 aria-label 仍是全文） */
  @container (max-width: 520px) {
    .tag-text {
      display: none;
    }
  }
  /* 窄列表：路径与标签文字让位，开关列收成只剩图标的宽度 */
  @container (max-width: 440px) {
    /* 容器查不到自己，变量得改在它的子元素上 */
    .col-head,
    .lv-body {
      --mode-w: 30px;
    }
    .rpath,
    .tag-text,
    .h-text {
      display: none;
    }
    /* 路径收掉后由名称吃掉剩余宽度，把下拉和开关顶到行尾 */
    .rproc {
      flex: 1 1 0;
    }
  }
</style>
