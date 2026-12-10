<script>
  import { t } from "../../lib/stores/i18n.svelte.js";
  import IconFilter from "~icons/lucide/list-filter";
  import IconChevron from "~icons/lucide/chevron-down";
  import CheckBox from "../fluent/CheckBox.svelte";
  import Flyout from "../fluent/Flyout.svelte";

  let {
    includeUntitled = $bindable(false),
    includeBackground = $bindable(false),
  } = $props();

  let open = $state(false);
  let trigger = $state(null);

  // 四种组合各有一句完整的话，不再拼「含 + 片段」：拼出来的「含无标题」没头没尾。
  // 文案键须为字面量，供 scripts/i18n-check.ps1 静态检查。
  const summary = $derived.by(() => {
    if (includeUntitled && includeBackground) return t("scope.all");
    if (includeUntitled) return t("scope.withUntitled");
    if (includeBackground) return t("scope.withBackground");
    return t("scope.visibleOnly");
  });
  // 胶囊可能被行宽挤到省略，完整的当前值放进 title / aria-label
  const label = $derived(t("scope.label", { summary }));
</script>

<button
  bind:this={trigger}
  class="trigger"
  class:on={includeUntitled || includeBackground}
  title={label}
  aria-label={label}
  aria-haspopup="true"
  aria-expanded={open}
  onclick={(e) => {
    e.preventDefault();
    open = !open;
  }}
>
  <IconFilter width="12" height="12" />
  <span class="txt">{summary}</span>
  <IconChevron width="11" height="11" />
</button>

<Flyout bind:open anchor={trigger} align="end" minWidth={230} ariaLabel={t("scope.aria")}>
  <div class="opts">
    <div class="opt"><CheckBox block bind:checked={includeUntitled} label={t("scope.matchUntitled")} /></div>
    <div class="opt"><CheckBox block bind:checked={includeBackground} label={t("scope.matchBackground")} /></div>
  </div>
</Flyout>

<style>
  .trigger {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    /* 行里地方不够时它先让：收缩系数高于名称，完整内容在 title 里 */
    flex: 0 4 auto;
    min-width: 64px;
    max-width: 200px;
    min-height: 26px;
    padding: 2px 8px;
    border-radius: var(--r-control);
    border: 1px solid var(--stroke);
    border-bottom-color: var(--stroke-strong);
    background: var(--control);
    color: var(--text-2);
    font-size: 12px;
    white-space: nowrap;
    transition: background var(--dur-fast) var(--ease-standard);
  }
  .trigger:hover {
    background: var(--control-hover);
    color: var(--text);
  }
  .trigger.on {
    color: var(--accent);
  }
  .trigger :global(svg) {
    flex: none;
  }
  .txt {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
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
    line-height: 18px;
    transition: background var(--dur-fast) var(--ease-standard);
  }
  .opt:hover {
    background: var(--subtle-hover);
  }
</style>
