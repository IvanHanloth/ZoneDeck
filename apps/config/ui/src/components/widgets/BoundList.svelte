<script module>
  // 每个实例一个 id 前缀，供正则输入框的 aria-describedby 指向说明文字。
  let seq = 0;
</script>

<script>
  // 「已绑定」：按程序列出这个组绑着的东西。程序整行绑上 = 整个程序（含以后新开的窗口），
  // 程序下面列出的是单独绑上的窗口；按名称匹配的正则规则另列在最后。
  // 底下仍是 window_rules / process_rules 两张表，这里只换一种读写方式。
  import IconRegex from "~icons/lucide/regex";
  import IconCrosshair from "~icons/lucide/crosshair";
  import IconAppWindow from "~icons/lucide/app-window";
  import IconLink from "~icons/lucide/link";
  import IconChevronDown from "~icons/lucide/chevron-down";
  import IconAlert from "~icons/lucide/triangle-alert";
  import IconSliders from "~icons/lucide/sliders-horizontal";
  import ScopeSelect from "./ScopeSelect.svelte";
  import AlsoBoundIn from "./AlsoBoundIn.svelte";
  import ProgramOptions from "./ProgramOptions.svelte";
  import SelectionTools from "./SelectionTools.svelte";
  import CheckBox from "../fluent/CheckBox.svelte";
  import ComboBox from "../fluent/ComboBox.svelte";
  import Flyout from "../fluent/Flyout.svelte";
  import { NO_TITLE, traceWindowRule } from "../../lib/domain/grouping.js";
  import {
    boundTree,
    liveWindowCount,
    processRuleId,
    promotableKeys,
    promotePrograms,
    removeRules,
    windowRuleId,
  } from "../../lib/domain/bindings.js";
  import { t } from "../../lib/stores/i18n.svelte.js";
  import { app } from "../../lib/stores/app.svelte.js";

  /**
   * `target` 为持有 window_rules / process_rules 的对象（工作区、窗口组或顶层配置），直接改它。
   * `selfId` 为正在编辑的组，用来标出规则还绑在哪些别的组上。
   */
  let { target, onaddtitle, onaddprocess, onpick, picking = false, selfId = "" } = $props();
  let selected = $state([]);
  let moreOpen = $state(false);
  let moreBtn = $state(null);
  const uid = `bl-${++seq}`;

  const tree = $derived(boundTree(target.window_rules, target.process_rules));

  // 选中项按位置记 id；配置从磁盘读回、换了一份对象时位置可能全变，旧选择作废。
  $effect.pre(() => {
    void target;
    selected = [];
  });
  const total = $derived(target.window_rules.length + target.process_rules.length);

  // 行内的输入框、下拉、按钮自己处理点击，不参与选中
  const CONTROLS = "input, select, button, textarea, label, a, [role='group']";

  const STATUS = {
    reacquired: { key: "windowRules.statusReacquired", cls: "warn" },
    missing: { key: "windowRules.statusMissing", cls: "danger" },
  };

  const byOptions = $derived([
    { value: false, label: t("processRules.byPath") },
    { value: true, label: t("processRules.byName") },
  ]);

  function toggle(id) {
    selected = selected.includes(id) ? selected.filter((x) => x !== id) : [...selected, id];
  }

  /** 程序下所有可选的 id：整个程序那条 + 单独绑上的窗口。 */
  function idsOf(program) {
    return [
      ...program.processRules.map((r) => processRuleId(r.index)),
      ...program.windows.map((w) => windowRuleId(w.index)),
    ];
  }

  /** 程序那一行的勾选：一次勾上或取消它名下的全部规则。 */
  function toggleProgram(program) {
    const ids = idsOf(program);
    const all = ids.every((id) => selected.includes(id));
    selected = all ? selected.filter((id) => !ids.includes(id)) : [...new Set([...selected, ...ids])];
  }

  // 只看行内的控件：列表外层也带 role="group"，不限定在行内会把整行点击全挡掉。
  function onRowClick(e, fn) {
    const hit = e.target.closest(CONTROLS);
    if (hit && hit !== e.currentTarget && e.currentTarget.contains(hit)) return;
    fn();
  }

  // ---- 批量管理：把选中规则的匹配选项一次改齐 ----
  let manageOpen = $state(false);
  let manageBtn = $state(null);

  /** 选中项里各类可调的规则：整程序规则可调目录与范围，按名称匹配的窗口规则只调范围。 */
  const picked = $derived.by(() => {
    const process = [];
    const scoped = [];
    for (const id of selected) {
      const [kind, raw] = id.split(":");
      const rule = kind === "p" ? target.process_rules[+raw] : target.window_rules[+raw];
      if (!rule) continue;
      if (kind === "p") {
        process.push(rule);
        scoped.push(rule);
      } else if (rule.regex) {
        scoped.push(rule);
      }
    }
    return { process, scoped, named: process.filter((r) => r.path) };
  });

  /** 三态：全开 true、全关 false、混杂 null。 */
  function stateOf(rules, key) {
    if (!rules.length) return false;
    const on = rules.filter((r) => r[key]).length;
    return on === rules.length ? true : on === 0 ? false : null;
  }

  function setAll(rules, key) {
    const next = stateOf(rules, key) !== true;
    for (const r of rules) r[key] = next;
  }

  /** 选中的单个窗口所属、可以改为「整个程序」的程序。 */
  const promotable = $derived(promotableKeys(target, selected));
  const manageable = $derived(picked.scoped.length > 0 || promotable.length > 0);

  $effect(() => {
    if (!manageable) manageOpen = false;
  });

  /** 改完接着选中那几个程序，匹配选项可以在同一个弹层里继续改。 */
  function makeSelectedWhole() {
    const next = promotePrograms(target, promotable, app.available);
    const kept = [];
    // 没动到的选中项换成新位置的 id：窗口规则可能被并掉，下标会变
    for (const id of selected) {
      if (id.startsWith("p:")) kept.push(id);
      else {
        const at = next.window_rules.indexOf(target.window_rules[+id.slice(2)]);
        if (at >= 0) kept.push(windowRuleId(at));
      }
    }
    target.window_rules = next.window_rules;
    target.process_rules = next.process_rules;
    selected = [...new Set([...kept, ...next.ids])];
  }

  function remove() {
    if (!selected.length) return;
    const next = removeRules(target, selected);
    target.window_rules = next.window_rules;
    target.process_rules = next.process_rules;
    selected = [];
  }

  function makeWhole(program) {
    const next = promotePrograms(target, [program.key], app.available);
    target.window_rules = next.window_rules;
    target.process_rules = next.process_rules;
    selected = [];
  }

  function addPattern(fn) {
    moreOpen = false;
    selected = [];
    fn?.();
  }

  function windowTitle(rule) {
    return rule.title === NO_TITLE ? t("common.noTitleWindow") : rule.title;
  }
</script>

<div class="list-box">
  <div class="list-title">
    <span class="title-text"><IconLink width="15" height="15" /> {t("binding.boundTitle")}</span>
    <span class="count">{total}</span>
    {#if selected.length}
      <SelectionTools count={selected.length} onremove={remove} onclear={() => (selected = [])}>
        {#snippet actions()}
          <button
            bind:this={manageBtn}
            class="mini"
            class:active={manageOpen}
            disabled={!manageable}
            title={manageable ? t("binding.manageTitle") : t("binding.manageNothing")}
            aria-haspopup="true"
            aria-expanded={manageOpen}
            onclick={() => (manageOpen = !manageOpen)}
          >
            <IconSliders width="14" height="14" /> {t("binding.manage")}
          </button>
          <Flyout bind:open={manageOpen} anchor={manageBtn} align="end" minWidth={260} ariaLabel={t("binding.manageTitle")}>
            {@const byName = stateOf(picked.named, "by_name")}
            {@const untitled = stateOf(picked.scoped, "include_untitled")}
            {@const background = stateOf(picked.scoped, "include_background")}
            {@const noScope = !picked.scoped.length}
            <div class="opts">
              {#if promotable.length}
                <button class="menu-item" title={t("binding.makeWholeTitle")} onclick={makeSelectedWhole}>
                  {t("binding.makeWhole")}
                </button>
                <div class="opt-divider"></div>
              {/if}
              <div class="opt">
                <CheckBox
                  block
                  checked={byName === true}
                  indeterminate={byName === null}
                  disabled={!picked.named.length}
                  onchange={() => setAll(picked.named, "by_name")}
                  label={t("binding.anyDirectory")}
                />
              </div>
              <div class="opt">
                <CheckBox
                  block
                  checked={untitled === true}
                  indeterminate={untitled === null}
                  disabled={noScope}
                  onchange={() => setAll(picked.scoped, "include_untitled")}
                  label={t("scope.matchUntitled")}
                />
              </div>
              <div class="opt">
                <CheckBox
                  block
                  checked={background === true}
                  indeterminate={background === null}
                  disabled={noScope}
                  onchange={() => setAll(picked.scoped, "include_background")}
                  label={t("scope.matchBackground")}
                />
              </div>
            </div>
          </Flyout>
        {/snippet}
      </SelectionTools>
    {:else}
      <div class="tools">
        {#if onpick}
          <button
            class="mini"
            class:active={picking}
            disabled={picking}
            title={t("binding.captureTitle")}
            onclick={() => onpick?.()}
          >
            <IconCrosshair width="14" height="14" /> {t("common.capture")}
          </button>
        {/if}
        <button
          bind:this={moreBtn}
          class="mini"
          class:active={moreOpen}
          aria-haspopup="true"
          aria-expanded={moreOpen}
          onclick={() => (moreOpen = !moreOpen)}
        >
          <IconRegex width="14" height="14" /> {t("binding.byPattern")}
          <IconChevronDown width="12" height="12" />
        </button>
        <Flyout bind:open={moreOpen} anchor={moreBtn} align="end" minWidth={220} role="menu">
          <div class="menu">
            <button class="menu-item" role="menuitem" onclick={() => addPattern(onaddtitle)}>
              {t("binding.addTitlePattern")}
            </button>
            <button class="menu-item" role="menuitem" onclick={() => addPattern(onaddprocess)}>
              {t("binding.addProcessPattern")}
            </button>
          </div>
        </Flyout>
      </div>
    {/if}
  </div>

  <!-- 行本身不是控件：读屏和键盘走行里的勾选框与按钮，点行空白处只是鼠标的便利 -->
  <div class="lv-body" role="group" aria-label={t("binding.boundTitle")}>
    {#if total === 0}
      <p class="hint lv-empty">{t("binding.empty")}</p>
    {:else}
      {#each tree.programs as program (program.key)}
        {@render programBlock(program)}
      {/each}
      {#if tree.patterns.length}
        <div class="section-label">{t("binding.patternsSection")}<span>{tree.patterns.length}</span></div>
        {#each tree.patterns as p (p.kind + p.index)}
          {@render patternRow(p)}
        {/each}
      {/if}
    {/if}
  </div>
</div>

<!-- 放宽了匹配范围时写在文字里：行尾按钮平时不显示，靠它点亮看不出来 -->
{#snippet scopeNote(rule)}
  {#if rule.include_untitled || rule.include_background}
    {t(rule.include_untitled && rule.include_background ? "scope.all" : rule.include_untitled ? "scope.withUntitled" : "scope.withBackground")}
  {/if}
{/snippet}

{#snippet programBlock(program)}
  {@const ids = idsOf(program)}
  {@const picked = ids.filter((id) => selected.includes(id)).length}
  {@const wholes = program.processRules}
  {@const live = liveWindowCount(program.key, app.available)}
  {@const toggleRow = () => toggleProgram(program)}
  <div class="program">
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="lv-row prog-row" class:sel={picked > 0 && picked === ids.length} onclick={(e) => onRowClick(e, toggleRow)}>
      <CheckBox
        small
        checked={picked > 0 && picked === ids.length}
        indeterminate={picked > 0 && picked < ids.length}
        onchange={toggleRow}
        ariaLabel={t("binding.selectProgram", { name: program.process || t("common.unknownProcess") })}
      />
      {#if app.icons[program.path]}
        <img class="ic" src={app.icons[program.path]} alt="" />
      {:else}
        <span class="ic fallback"><IconAppWindow width="14" height="14" /></span>
      {/if}
      <span class="pname" title={program.path}>{program.process || t("common.unknownProcess")}</span>
      {#if wholes.length}
        <span class="extent">
          <span class="whole">{t("binding.wholeProgram")}</span>
          {#if wholes.length === 1}{@render scopeNote(wholes[0].rule)}{/if}
        </span>
        <AlsoBoundIn kind="process" rule={wholes[0].rule} {selfId} />
        <span class="tail">
          <span class="status">
            {#if live > 0}
              <span class="dot live" role="img" aria-label={t("windowRules.live")} title={t("windowRules.live")}></span>
            {:else}
              <span class="badge">{t("binding.notRunning")}</span>
            {/if}
          </span>
          {#if wholes.length === 1}
            <span class="trail"><ProgramOptions rule={wholes[0].rule} /></span>
          {/if}
        </span>
      {:else}
        <span class="extent">
          {live > program.windows.length
            ? t("binding.someWindows", { m: program.windows.length, n: live })
            : t("binding.windowCount", { n: program.windows.length })}
        </span>
        {#if program.key}
          <span class="trail">
            <button class="mini make-whole" title={t("binding.makeWholeTitle")} onclick={() => makeWhole(program)}>
              {t("binding.makeWhole")}
            </button>
          </span>
        {/if}
      {/if}
    </div>
    {#if wholes.length > 1}
      <!-- 旧配置里同一程序按不同路径各绑了一条：逐条列出，各自可改可删 -->
      {#each wholes as whole (whole.index)}
        {@const id = processRuleId(whole.index)}
        {@const where = whole.rule.by_name ? t("processRules.anyDirectory") : whole.rule.path}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div class="lv-row win-row" class:sel={selected.includes(id)} onclick={(e) => onRowClick(e, () => toggle(id))}>
          <CheckBox small checked={selected.includes(id)} onchange={() => toggle(id)} ariaLabel={t("binding.selectRule", { name: where })} />
          <span class="wtitle where" title={where}>{where}</span>
          <span class="scope">{@render scopeNote(whole.rule)}</span>
          <span class="tail">
            <span class="trail"><ProgramOptions rule={whole.rule} /></span>
          </span>
        </div>
      {/each}
    {/if}
    {#each program.windows as w (w.index)}
      {@const id = windowRuleId(w.index)}
      {@const st = traceWindowRule(w.rule, app.available)}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div
        class="lv-row win-row"
        class:sel={selected.includes(id)}
        class:covered={wholes.length > 0}
        onclick={(e) => onRowClick(e, () => toggle(id))}
      >
        <CheckBox small checked={selected.includes(id)} onchange={() => toggle(id)} ariaLabel={t("binding.selectRule", { name: windowTitle(w.rule) })} />
        <span class="wtitle" title={w.rule.path}>{windowTitle(w.rule)}</span>
        <AlsoBoundIn kind="window" rule={w.rule} {selfId} />
        <span class="tail">
          <span class="status">
            {#if wholes.length}
              <span class="badge">{t("binding.included")}</span>
            {:else if STATUS[st]}
              <span class="badge {STATUS[st].cls}">{t(STATUS[st].key)}</span>
            {:else}
              <span class="dot live" role="img" aria-label={t("windowRules.live")} title={t("windowRules.live")}></span>
            {/if}
          </span>
        </span>
      </div>
    {/each}
  </div>
{/snippet}

{#snippet patternRow(p)}
  {@const id = p.kind === "window" ? windowRuleId(p.index) : processRuleId(p.index)}
  {@const rule = p.rule}
  {@const broad = app.broadPatterns.has(rule.regex)}
  {@const tag = t(
    p.kind === "window"
      ? "windowRules.titleRegexTag"
      : rule.by_name
        ? "processRules.nameRegexTag"
        : "processRules.pathRegexTag",
  )}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="lv-row pat-row" class:sel={selected.includes(id)} onclick={(e) => onRowClick(e, () => toggle(id))}>
    <CheckBox small checked={selected.includes(id)} onchange={() => toggle(id)} ariaLabel={t("binding.selectRule", { name: rule.regex || tag })} />
    <span class="regex-tag" title={tag}>
      <IconRegex width="12" height="12" />
      <span class="tag-text">{tag}</span>
    </span>
    <input
      class="input mono regex-input"
      aria-label={tag}
      aria-invalid={broad ? "true" : undefined}
      aria-describedby={broad ? `${uid}-broad-${id}` : undefined}
      placeholder={t(
        p.kind === "window"
          ? "windowRules.titleRegexPlaceholder"
          : rule.by_name
            ? "processRules.nameRegexPlaceholder"
            : "processRules.pathRegexPlaceholder",
      )}
      bind:value={rule.regex}
      spellcheck="false"
    />
    {#if broad}
      <span class="broad-mark" title={t("broadRegex.inputTitle")}>
        <IconAlert width="14" height="14" aria-hidden="true" />
        <span class="sr-only" id="{uid}-broad-{id}">{t("broadRegex.inputTitle")}</span>
      </span>
    {/if}
    {#if p.kind === "process"}
      <span class="by">
        <ComboBox
          compact
          bind:value={rule.by_name}
          options={byOptions}
          title={t("processRules.byTitle")}
          ariaLabel={t("processRules.byAria")}
        />
      </span>
    {/if}
    <ScopeSelect bind:includeUntitled={rule.include_untitled} bind:includeBackground={rule.include_background} />
  </div>
{/snippet}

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
  .lv-row {
    cursor: default;
  }

  /* 行尾一格：状态靠右对齐，各行的状态点落在同一条竖线上；按钮叠在同一格里，
     出现时盖住状态，两者互不占位。 */
  .tail {
    display: inline-grid;
    flex: none;
    align-items: center;
    justify-items: end;
    min-width: 28px;
  }
  .tail > * {
    grid-area: 1 / 1;
  }
  .status {
    display: inline-flex;
    align-items: center;
  }
  .lv-row:hover .tail:has(.trail) .status,
  .lv-row:focus-within .tail:has(.trail) .status,
  .tail:has(:global([aria-expanded="true"])) .status {
    opacity: 0;
  }

  /* 行尾按钮平时收起，指针悬停、键盘焦点在行内或弹层开着时才出现。
     用透明度而非 display，出现时不挤动行内文字。 */
  .trail {
    display: inline-flex;
    flex: none;
    opacity: 0;
    transition: opacity var(--dur-fast, 0.1s) var(--ease-standard, ease);
  }
  .lv-row:hover .trail,
  .lv-row:focus-within .trail,
  .trail:has(:global([aria-expanded="true"])) {
    opacity: 1;
  }
  @media (prefers-reduced-motion: reduce) {
    .trail {
      transition: none;
    }
  }

  .opts {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .opt {
    display: flex;
    padding: 7px 10px;
    border-radius: var(--r-control);
    font-size: 12px;
  }
  .opt:hover {
    background: var(--subtle-hover);
  }
  .opt-divider {
    height: 1px;
    margin: 2px 0;
    background: var(--divider);
  }
  .scope {
    flex: none;
    color: var(--text-2);
    font-size: 12px;
  }
  .where {
    color: var(--text-2);
    font-size: 12px;
    direction: rtl;
    text-align: left;
  }

  .menu {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .menu-item {
    text-align: left;
    padding: 7px 10px;
    border-radius: var(--r-control);
    font-size: 12px;
    color: var(--text);
  }
  .menu-item:hover {
    background: var(--subtle-hover);
  }

  .program + .program {
    margin-top: 2px;
  }
  .prog-row {
    font-weight: 500;
  }
  .win-row {
    padding-left: 34px;
  }
  /* 整个程序已绑上时，单独那几条窗口规则多余，淡一点 */
  .win-row.covered .wtitle {
    color: var(--text-2);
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
  .pname {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .extent {
    flex: 1 1 0;
    min-width: 0;
    color: var(--text-2);
    font-size: 12px;
    font-weight: 400;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .extent .whole {
    margin-right: 6px;
    color: var(--accent);
  }
  .make-whole {
    flex: none;
  }
  .wtitle {
    flex: 1 1 0;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .badge {
    flex: none;
    font-size: 12px;
    line-height: 16px;
    padding: 1px 8px;
    white-space: nowrap;
    border-radius: 99px;
    color: var(--text-2);
    background: var(--control-alt);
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

  .section-label {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 8px 6px 4px;
    padding-top: 8px;
    border-top: 1px solid var(--divider);
    font-size: 12px;
    line-height: 16px;
    font-weight: 600;
    color: var(--text-2);
  }
  .section-label span {
    font-weight: 500;
    background: var(--control-alt);
    border-radius: 99px;
    padding: 0 6px;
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
  .regex-input {
    flex: 1 1 120px;
    min-width: 96px;
    min-height: 26px;
    padding: 2px 8px;
  }
  .broad-mark {
    display: inline-flex;
    flex: none;
    color: var(--danger);
  }
  .by {
    display: inline-flex;
    flex: none;
    width: 88px;
  }
  .by :global(.trigger) {
    width: 100%;
  }

  @container (max-width: 520px) {
    .tag-text {
      display: none;
    }
  }
  @container (max-width: 400px) {
    .extent {
      display: none;
    }
    .pname {
      flex: 1 1 0;
    }
  }
</style>
