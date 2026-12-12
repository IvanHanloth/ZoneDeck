<script>
  // 鼠标按键选择器；各按键区域为独立可点击的 path。
  import ModifierRecorder from "./ModifierRecorder.svelte";
  import SegmentedControl from "../fluent/SegmentedControl.svelte";
  import { MOUSE_PARTS, describeTrigger } from "../../lib/ui/pointer.js";
  import { t } from "../../lib/stores/i18n.svelte.js";

  let { mouse = $bindable() } = $props();

  // 分段里用短写法（单击 / Single）：组名已经说明是点击次数，英文全称三段在窄窗口里排不下。
  const CLICK_KEYS = ["mouse.clicks1", "mouse.clicks2", "mouse.clicks3"];
  const clickOptions = $derived(CLICK_KEYS.map((key, i) => ({ value: i + 1, label: t(key) })));

  function toggle(key) {
    mouse[key].enabled = !mouse[key].enabled;
  }

  // 示意图只接鼠标，键盘与读屏走右侧列表里的同名按钮。
  function onPartClick(e) {
    const key = e.target.closest("[data-part]")?.dataset.part;
    if (key) toggle(key);
  }
</script>

<div class="picker">
  <svg
    class="mouse"
    viewBox="0 0 607 924"
    xmlns="http://www.w3.org/2000/svg"
    aria-hidden="true"
    onclick={onPartClick}
  >
    <rect class="shell" x="16" y="16" width="575" height="892" rx="287.5" ry="287.5" />

    <g class="part" class:on={mouse.left.enabled} data-part="left">
      <path d="M 16 418 L 16 303.5 A 287.5 287.5 0 0 1 303.5 16 L 303.5 418 Z" />
    </g>

    <g class="part" class:on={mouse.right.enabled} data-part="right">
      <path d="M 591 418 L 591 303.5 A 287.5 287.5 0 0 0 303.5 16 L 303.5 418 Z" />
    </g>

    <!-- 透明矩形扩大侧键点击区 -->
    <g class="part" class:on={mouse.side1.enabled} data-part="side1">
      <rect class="hit" x="-46" y="345" width="126" height="165" />
      <path d="M 16 355 C 64 355, 64 355, 64 400 L 64 510 L 16 510 Z" />
    </g>

    <g class="part" class:on={mouse.side2.enabled} data-part="side2">
      <rect class="hit" x="-46" y="510" width="126" height="165" />
      <path d="M 16 510 L 64 510 L 64 615 C 64 665, 64 665, 16 665 Z" />
    </g>

    <!-- 中键，画在左右键之上 -->
    <g class="part" class:on={mouse.middle.enabled} data-part="middle">
      <rect x="256" y="128" width="95" height="200" rx="47.5" ry="47.5" />
    </g>
  </svg>

  <ul class="list">
    {#each MOUSE_PARTS as part (part.key)}
      {@const btn = mouse[part.key]}
      <li class="row" class:on={btn.enabled}>
        <button
          type="button"
          class="name"
          aria-pressed={btn.enabled}
          onclick={() => toggle(part.key)}
        >
          <span class="dot"></span>
          <span class="text">{t(part.labelKey)}</span>
          <span class="state">{describeTrigger(btn)}</span>
        </button>

        {#if btn.enabled}
          <div class="cfg">
            <SegmentedControl
              radio
              bind:value={btn.clicks}
              options={clickOptions}
              ariaLabel={t("mouse.clicksAria", { part: t(part.labelKey) })}
            />
            <ModifierRecorder bind:value={btn.modifiers} />
          </div>
        {/if}
      </li>
    {/each}
  </ul>
</div>

<style>
  .picker {
    display: flex;
    align-items: flex-start;
    gap: 24px;

    /* 示意图走「浅色线稿」：轮廓是淡灰线，选中态是主色淡染 + 主色描边，
       避免整块深绿压在面板上。状态在右侧列表里还有圆点与文字重复表达。 */
    --line: var(--illustration-line);
    --face: var(--illustration);
    --face-hover: color-mix(in srgb, var(--illustration-line) 14%, var(--illustration));
    --face-on: color-mix(in srgb, var(--accent) 22%, var(--illustration));
    --face-on-hover: color-mix(in srgb, var(--accent) 34%, var(--illustration));
    --line-on: color-mix(in srgb, var(--accent) 60%, var(--illustration));
  }

  .mouse {
    flex: none;
    width: 132px;
    height: auto;
    overflow: visible;
  }

  .shell {
    fill: color-mix(in srgb, var(--illustration-edge) 45%, var(--illustration));
    stroke: var(--line);
    stroke-width: 18;
  }

  .hit {
    fill: transparent;
    stroke: none;
    pointer-events: all;
  }
  .part :is(rect, path):not(.hit) {
    fill: var(--face);
    stroke: var(--line);
    stroke-width: 18;
    stroke-linejoin: round;
    transition:
      fill var(--dur-fast) var(--ease-standard),
      stroke var(--dur-fast) var(--ease-standard);
  }
  .part:hover :is(rect, path):not(.hit) {
    fill: var(--face-hover);
  }
  .part.on :is(rect, path):not(.hit) {
    fill: var(--face-on);
    stroke: var(--line-on);
  }
  .part.on:hover :is(rect, path):not(.hit) {
    fill: var(--face-on-hover);
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1;
    min-width: 0;
  }

  /* 同 Win11 列表项：没有边框，选中只靠淡填充 + 主色圆点与文字，
     选中项的次数与修饰键跟在同一块淡填充里，不另起卡片。 */
  .row {
    border-radius: var(--r-control);
    transition: background var(--dur-fast) var(--ease-standard);
  }
  .row.on {
    background: var(--subtle-hover);
  }

  .name {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 36px;
    padding: 6px 10px;
    border-radius: var(--r-control);
    text-align: left;
    transition: background var(--dur-fast) var(--ease-standard);
  }
  .name:hover {
    background: var(--subtle-hover);
  }
  .name:active {
    background: var(--subtle-pressed);
  }
  .name:focus-visible {
    outline-offset: -2px;
  }
  .dot {
    flex: none;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    box-shadow: inset 0 0 0 1.5px var(--text-3);
    transition:
      background var(--dur-fast) var(--ease-standard),
      box-shadow var(--dur-fast) var(--ease-standard);
  }
  .row.on .dot {
    background: var(--accent);
    box-shadow: none;
  }
  .text {
    flex: 1;
    min-width: 0;
  }
  .state {
    flex: none;
    font-size: 12px;
    color: var(--text-2);
  }
  .row.on .state {
    color: var(--accent);
  }

  /* 缩进对齐按键名称的文字 */
  .cfg {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    padding: 2px 10px 10px 29px;
  }

  @media (max-width: 560px) {
    .picker {
      flex-direction: column;
      align-items: stretch;
    }
    .mouse {
      align-self: center;
    }
  }
</style>
