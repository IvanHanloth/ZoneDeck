<script>
  // Win11 SettingsExpander：头部同 SettingsCard，展开区收纳依赖于本项的子设置。
  // 展开动画走 grid-template-rows 0fr→1fr，不必预先知道内容高度。
  import IconChevronDown from "~icons/lucide/chevron-down";
  import OverrideBadge from "../widgets/OverrideBadge.svelte";
  import OverriddenBy from "../widgets/OverriddenBy.svelte";
  import OverrideRevert from "../widgets/OverrideRevert.svelte";
  import { t } from "../../lib/stores/i18n.svelte.js";
  import {collectRows, useOverrides} from "../../lib/stores/override.svelte.js";
  import {countOverriddenRows} from "../../lib/domain/scope.js";
  import {provideRowLabel} from "../../lib/ui/rowLabel.js";

  let {
    icon: Icon = null,
    iconColor = "",
    label,
    /** 头部自身对应的工作区级字段，用于「单独设置」标记。 */
    field = "",
    /** 头部这一行由多个字段组成时（如开关与它管着的绑定）传这个，取代 `field`。 */
    fields = null,
    description = "",
    control,
    children,
    open = $bindable(false),
    autoExpand = undefined,
    disabled = false,
  } = $props();

  const row = $derived(fields ?? (field ? [field] : []));

  // 行内控件（如开关）的读屏名取本行标题。
  provideRowLabel(() => label);

  // 收起时汇总子行里有几项单独设置，交给头部的标记一并显示。
  const api = useOverrides();
  const childRows = collectRows();
  const inside = $derived(api && !open ? countOverriddenRows(childRows, api.isOverridden) : 0);

  // 主开关一开，把它管着的子设置露出来；关掉时不自动收起，子项置灰留在原地。
  // prevAuto 首轮是 undefined，初始就为 true 时不会强行展开。
  let prevAuto;
  $effect(() => {
    const on = autoExpand;
    if (on && prevAuto === false) open = true;
    prevAuto = on;
  });
</script>

<div class="expander" class:open data-setting={label}>
  <div class="head" class:disabled>
    <!-- 整条头部都是展开热区：正文 pointer-events:none，正文里的可点元素须单独豁免 -->
    <button
      class="hit"
      aria-expanded={open}
      aria-label={t(open ? "common.collapse" : "common.expand")}
      onclick={() => (open = !open)}
    ></button>
    <div class="main">
      {#if Icon}
        <span class="icon" style:color={iconColor || null} aria-hidden="true">
          <Icon width="20" height="20" />
        </span>
      {/if}
      <div class="text">
          <div class="label">
              {label}
              <OverrideBadge fields={row} {inside}/>
          </div>
        {#if description}<div class="desc">{description}</div>{/if}
      </div>
    </div>
    <div class="control">
      <OverriddenBy fields={row}/>
      <OverrideRevert fields={row} {label}/>
      {#if control}{@render control()}{/if}
    </div>
    <span class="chev" aria-hidden="true">
      <IconChevronDown width="14" height="14" />
    </span>
  </div>

  <!-- 内容容器报一次标题，读屏进组时听得出子项属于哪一行 -->
  <div class="wrap" inert={!open}>
    <div class="body" role="group" aria-label={label}>{@render children?.()}</div>
  </div>
</div>

<style>
  .expander {
    background: var(--card);
    border: 1px solid var(--stroke);
    border-radius: var(--r-card);
    overflow: hidden;
  }

  .head {
    position: relative;
    display: flex;
    align-items: center;
    gap: 20px;
    min-height: 52px;
    padding: 10px 10px 10px 16px;
  }
  .head:has(.desc) {
    min-height: 68px;
  }
  /* 悬停或头部有焦点时浮出「改回全局」 */
  .head:is(:hover, :focus-within) {
    --override-reveal: 1;
  }
  .head.disabled .icon,
  .head.disabled .label,
  .head.disabled .desc {
    color: var(--text-disabled);
  }

  .hit {
    position: absolute;
    inset: 0;
    transition: background var(--dur-fast) var(--ease-standard);
  }
  .head:hover .hit {
    background: var(--subtle-hover);
  }
  .hit:active {
    background: var(--subtle-pressed);
  }
  .hit:focus-visible {
    outline-offset: -3px;
  }

  /* 垫在 .hit 之上只为盖住它的底色，点击一律穿透回 .hit */
  .main,
  .chev {
    position: relative;
    pointer-events: none;
  }

  .main {
    display: flex;
    align-items: center;
    gap: 20px;
    flex: 1;
    min-width: 0;
  }
  .icon {
    flex: none;
    display: inline-flex;
    width: 20px;
    color: var(--text-2);
  }
  .text {
    min-width: 0;
  }
  /* 标记排不下时换到下一行，不挤压标题 */
  .label {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 8px;
    line-height: 20px;
  }
  .desc {
    margin-top: 2px;
    font-size: 12px;
    line-height: 16px;
    color: var(--text-2);
  }
  .control {
    position: relative;
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .chev {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    color: var(--text);
    transition: rotate var(--dur-slow) var(--ease-standard);
  }
  .expander.open .chev {
    rotate: 180deg;
  }

  .wrap {
    display: grid;
    grid-template-rows: 0fr;
    transition: grid-template-rows var(--dur-slow) var(--ease-standard);
  }
  .expander.open .wrap {
    grid-template-rows: 1fr;
  }
  .body {
    overflow: hidden;
    background: var(--card-2);
  }
  /* 展开区里非卡片的内容（如 InfoBar）跟着子项一起缩进 */
  .body > :global(:not(.card)) {
    margin: 12px var(--sub-pad-end) 12px var(--sub-pad-start);
  }
</style>
