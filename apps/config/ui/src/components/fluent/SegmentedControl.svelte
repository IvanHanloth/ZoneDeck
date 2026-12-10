<script>
  // Fluent 分段控件：一组互斥的页签，左右方向键切换。
  // radio：用来选一个值（而非切换面板）时按单选组播报，读屏器不会念成「标签页」。
  let {
    value = $bindable(),
    options = [],
    ariaLabel = "",
    controls = null,
    radio = false,
  } = $props();

  const selected = $derived(options.findIndex((o) => o.value === value));
  /** 可被 Tab 聚焦的那一项：选中项，没有选中时取第一项。 */
  const focusable = $derived(Math.max(selected, 0));

  function onKey(e) {
    const last = options.length - 1;
    const next = {
      ArrowRight: focusable === last ? 0 : focusable + 1,
      ArrowLeft: focusable === 0 ? last : focusable - 1,
      Home: 0,
      End: last,
    }[e.key];
    if (next === undefined) return;
    e.preventDefault();
    value = options[next].value;
    e.currentTarget.parentElement.children[next]?.focus();
  }
</script>

<div class="seg" role={radio ? "radiogroup" : "tablist"} aria-label={ariaLabel || null}>
  {#each options as opt, i (opt.value)}
    <button
      class="item"
      class:sel={i === selected}
      role={radio ? "radio" : "tab"}
      aria-selected={radio ? null : i === selected}
      aria-checked={radio ? i === selected : null}
      aria-controls={radio ? null : controls}
      tabindex={i === focusable ? 0 : -1}
      onclick={() => (value = opt.value)}
      onkeydown={onKey}
    >
      {opt.label}
    </button>
  {/each}
</div>

<style>
  .seg {
    display: inline-flex;
    width: fit-content;
    max-width: 100%;
    gap: 2px;
    padding: 2px;
    border-radius: var(--r-control);
    border: 1px solid var(--stroke);
    background: var(--control-alt);
  }

  .item {
    position: relative;
    min-width: 0;
    min-height: 28px;
    padding: 3px 14px;
    border: 1px solid transparent;
    border-radius: var(--r-control);
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    transition:
      background var(--dur-fast) var(--ease-standard),
      color var(--dur-fast) var(--ease-standard);
  }
  .item:hover {
    background: var(--subtle-hover);
    color: var(--text);
  }
  .item:active {
    background: var(--subtle-pressed);
    color: var(--text-2);
  }

  .item.sel {
    background: var(--control);
    border-color: var(--stroke);
    border-bottom-color: var(--stroke-strong);
    color: var(--text);
  }
  .item.sel:hover {
    background: var(--control-hover);
  }
  .item.sel:active {
    background: var(--control-pressed);
    color: var(--text-2);
  }

  /* 选中指示：底部居中的 accent 短条，同 NavView */
  .item.sel::after {
    content: "";
    position: absolute;
    left: 50%;
    bottom: 1px;
    width: 16px;
    height: 3px;
    border-radius: 2px;
    background: var(--accent);
    translate: -50% 0;
  }
</style>
