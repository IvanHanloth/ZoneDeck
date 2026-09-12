<script>
  // 分组：小标题排在卡片外（Win11 设置的分组样式），下接一摞卡片。
  // fields 用于只能整组覆盖的项，「单独设置」标记挂在标题旁。
  import OverrideBadge from "../widgets/OverrideBadge.svelte";
  import OverriddenBy from "../widgets/OverriddenBy.svelte";
  import OverrideRevert from "../widgets/OverrideRevert.svelte";

  let { title = "", fields = [], children } = $props();
</script>

<section class="group" data-group={title || null}>
  {#if title}
    <h3 class="type-body-strong">
      {title}
      <OverrideBadge {fields} />
      <OverriddenBy {fields} />
      <OverrideRevert {fields} label={title} />
    </h3>
  {/if}
  <div class="stack">{@render children?.()}</div>
</section>

<style>
  .group {
    display: flex;
    flex-direction: column;
  }
  h3 {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 8px;
    padding: 0 1px 8px;
    font-size: 14px;
    line-height: 20px;
    font-weight: 600;
  }
  /* 悬停或标题行有焦点时浮出「改回全局」 */
  h3:is(:hover, :focus-within) {
    --override-reveal: 1;
  }
  .stack {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
</style>
