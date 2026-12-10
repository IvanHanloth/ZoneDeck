<script module>
  // 每个实例一个 id 前缀，供 aria-activedescendant 指向高亮项。
  let seq = 0;
</script>

<script>
  // Fluent ComboBox：替代原生 <select>，展开层走 ListboxFlyout。
  import IconChevronDown from "~icons/lucide/chevron-down";
  import ListboxFlyout from "./ListboxFlyout.svelte";

  let {
    value = $bindable(),
    options = [],
    disabled = false,
    compact = false,
    title = "",
    ariaLabel = "",
  } = $props();

  const uid = `cbx-${++seq}`;

  let trigger = $state(null);
  let listbox = $state(null);
  let open = $state(false);
  let active = $state(-1);

  const selectedIndex = $derived(options.findIndex((o) => o.value === value));
  const selectedLabel = $derived(options[selectedIndex]?.label ?? "");

  function toggle() {
    if (!disabled) listbox.toggle();
  }

  function onKey(e) {
    if (!disabled) listbox.onkey(e);
  }

  function pick(i) {
    const opt = options[i];
    if (!opt) return;
    value = opt.value;
    open = false;
    trigger?.focus();
  }
</script>

<button
  bind:this={trigger}
  class="trigger elev"
  class:open
  class:compact
  {title}
  {disabled}
  role="combobox"
  aria-label={ariaLabel || null}
  aria-controls="{uid}-list"
  aria-haspopup="listbox"
  aria-expanded={open}
  aria-activedescendant={open && active >= 0 ? `${uid}-${active}` : null}
  onclick={toggle}
  onkeydown={onKey}
>
  <span class="val">{selectedLabel}</span>
  <IconChevronDown width="12" height="12" />
</button>

<ListboxFlyout
  bind:this={listbox}
  bind:open
  bind:active
  anchor={trigger}
  {options}
  selected={selectedIndex}
  id={uid}
  ariaLabel={ariaLabel || title}
  matchWidth
  minWidth={120}
  onpick={pick}
/>

<style>
  /* 下拉在一页里齐宽，不跟着选项文字长短伸缩；超过 160px 才撑开 */
  .trigger {
    display: inline-flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-width: 160px;
    min-height: 32px;
    padding: 5px 11px;
    border-radius: var(--r-control);
    background: var(--control);
    color: var(--text);
    transition: background var(--dur-fast) var(--ease-standard);
  }
  .trigger:hover:not(:disabled) {
    background: var(--control-hover);
  }
  .trigger.open,
  .trigger:active:not(:disabled) {
    background: var(--control-pressed);
    color: var(--text-2);
  }
  .trigger:disabled {
    background: var(--control-pressed);
    color: var(--text-disabled);
    border-bottom-color: var(--stroke);
    cursor: not-allowed;
  }
  .val {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* 行内紧凑档：塞进 34px 高的列表行里 */
  .trigger.compact {
    min-width: 0;
    min-height: 26px;
    padding: 2px 8px;
    gap: 5px;
    font-size: 12px;
    line-height: 16px;
    color: var(--text-2);
  }
  .trigger.compact:hover:not(:disabled) {
    color: var(--text);
  }
</style>
