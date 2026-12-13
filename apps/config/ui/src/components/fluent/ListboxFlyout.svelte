<script>
  // 下拉列表：Flyout 里的 listbox，ComboBox 与页头的工作区下拉共用。
  // 触发器把点击与按键转交 toggle / onkey。
  import Flyout from "./Flyout.svelte";
  import { moveActive } from "../../lib/ui/listbox.js";

  let {
    open = $bindable(false),
    /** 键盘高亮项的下标。 */
    active = $bindable(-1),
    anchor = null,
    /** 选项 `{value, label, hint?, icon?, iconLabel?}`；icon 跟在名称后面，hint 显示在选项右侧。 */
    options = [],
    /** 选中项的下标。 */
    selected = -1,
    /** 元素 id 前缀：列表为 `{id}-list`，选项为 `{id}-{下标}`。 */
    id,
    ariaLabel = "",
    matchWidth = false,
    minWidth = 0,
    /** 选中第 i 项。 */
    onpick,
  } = $props();

  let list = $state(null);

  /** 展开时高亮选中项。 */
  export function toggle() {
    open = !open;
    if (open) active = selected >= 0 ? selected : 0;
  }

  /** 触发器上的按键：↑↓ 展开或移动高亮，Enter / 空格展开或选中，Esc 收起，Tab 收起并放行。 */
  export function onkey(e) {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      if (open) onpick(active);
      else toggle();
    } else if (e.key === "Escape") {
      if (!open) return;
      e.preventDefault();
      open = false;
    } else if (e.key === "Tab") {
      open = false;
    } else if (!open) {
      if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
      e.preventDefault();
      toggle();
    } else {
      const next = moveActive(e.key, active, options.length);
      if (next === null) return;
      e.preventDefault();
      active = next;
    }
  }

  // 键盘移动高亮时把选项滚进视野。
  $effect(() => {
    if (!open || active < 0 || !list) return;
    list.children[active]?.scrollIntoView({ block: "nearest" });
  });
</script>

<Flyout bind:open {anchor} {matchWidth} {minWidth} role="presentation">
  <div bind:this={list} id="{id}-list" class="list" role="listbox" aria-label={ariaLabel || null}>
    {#each options as opt, i (opt.value)}
      <!-- 键盘选择统一在触发器上处理（↑↓ / Enter / Esc），选项本身只接鼠标 -->
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div
        id="{id}-{i}"
        class="opt"
        class:sel={i === selected}
        class:active={i === active}
        role="option"
        tabindex="-1"
        aria-selected={i === selected}
        onclick={() => onpick(i)}
        onpointerenter={() => (active = i)}
      >
        <span class="ind" aria-hidden="true"></span>
        <span class="opt-label">{opt.label}</span>
        {#if opt.icon}
          <span class="opt-icon" role="img" aria-label={opt.iconLabel}><opt.icon width="12" height="12" /></span>
        {/if}
        {#if opt.hint}<span class="hint">{opt.hint}</span>{/if}
      </div>
    {/each}
  </div>
</Flyout>

<style>
  .list {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .opt {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 32px;
    padding: 6px 11px 6px 8px;
    border-radius: var(--r-control);
    color: var(--text);
  }
  .opt.active {
    background: var(--subtle-hover);
  }
  .opt:active {
    background: var(--subtle-pressed);
    color: var(--text-2);
  }
  /* 选中项左侧的 accent 竖条 */
  .ind {
    flex: none;
    width: 3px;
    height: 16px;
    border-radius: 2px;
    background: transparent;
  }
  .opt.sel .ind {
    background: var(--accent);
  }
  .opt.sel {
    background: var(--subtle-hover);
  }
  .opt.sel.active {
    background: var(--subtle-selected-hover);
  }
  .opt.sel:active {
    background: var(--subtle-pressed);
    color: var(--text-2);
  }
  .opt-icon {
    flex: none;
    display: inline-flex;
    color: var(--text-2);
  }
  .opt-label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
