<script>
  // Win11 ContentDialog：遮罩 + 居中对话框，底部按钮区自成一条。
  // 打开时焦点移入（优先 data-autofocus 标记的元素），Tab 在框内循环，关闭后焦点还给打开前的元素。
  import { t } from "../../lib/stores/i18n.svelte.js";
  import { focusables, openLayer, tabTarget } from "../../lib/ui/modal.js";
  import IconX from "~icons/lucide/x";

  let {
    title = "",
    open = $bindable(false),
    /** 是否显示右上角 ×。 */
    closable = true,
    /** Esc 与点遮罩是否等于取消。 */
    dismissible = true,
    /** 放宽到 960px，给表格、日志一类的宽内容。 */
    wide = false,
    children,
    footer,
  } = $props();

  /** 按下落在遮罩本身；从框内拖到遮罩上松手不算点遮罩。 */
  let pressedOverlay = false;

  function close() {
    open = false;
  }

  function onOverlayDown(e) {
    pressedOverlay = e.target === e.currentTarget;
    // 点遮罩不让焦点跑出对话框。
    if (pressedOverlay) e.preventDefault();
  }

  function onOverlayClick(e) {
    if (dismissible && pressedOverlay && e.target === e.currentTarget) close();
  }

  /** 挂上即入栈并移入焦点；卸下时出栈，把焦点还给打开前的元素。 */
  function modal(node) {
    const opener = document.activeElement;
    const layer = openLayer();
    const head = node.querySelector(":scope > header");
    const first =
      node.querySelector("[data-autofocus]") ?? focusables(node).find((el) => !head.contains(el));
    (first ?? node).focus();

    // Esc 只归最上层（框内展开的下拉也算一层）；Tab 循环归最上层的对话框。
    function onKeydown(e) {
      if (e.defaultPrevented || e.isComposing) return;
      if (e.key === "Escape") {
        if (!layer.top() || !dismissible || e.repeat) return;
        e.preventDefault();
        close();
      } else if (e.key === "Tab") {
        if (!layer.topModal()) return;
        const items = focusables(node);
        const target = items.length ? tabTarget(items, document.activeElement, e.shiftKey) : node;
        if (!target) return;
        e.preventDefault();
        target.focus();
      }
    }

    window.addEventListener("keydown", onKeydown);
    return {
      destroy() {
        window.removeEventListener("keydown", onKeydown);
        layer.close();
        if (opener?.isConnected && opener !== document.body) opener.focus();
      },
    };
  }
</script>

{#if open}
  <div class="overlay" role="presentation" onmousedown={onOverlayDown} onclick={onOverlayClick}>
    <div class="dialog" class:wide role="dialog" aria-modal="true" aria-label={title} tabindex="-1" use:modal>
      <header class="head">
        <h3 class="type-subtitle">{title}</h3>
        {#if closable}
          <button
            class="x"
            title={t("common.close")}
            aria-label={t("common.close")}
            onclick={close}
          >
            <IconX width="14" height="14" />
          </button>
        {/if}
      </header>
      <div class="body">{@render children?.()}</div>
      {#if footer}
        <footer class="foot">{@render footer()}</footer>
      {/if}
    </div>
  </div>
{/if}

<style>
  .overlay {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.3);
    display: flex;
    align-items: center;
    justify-content: center;
    /* fixed + z-index 自成层叠上下文：框内展开的 Flyout 是它的后代，
       只在这一层里比高低，所以 --z-flyout 小于 --z-dialog 也照样盖在对话框上 */
    z-index: var(--z-dialog);
    padding: 24px;
    animation: fade var(--dur-normal) var(--ease-standard);
  }
  /* 底色必须不透明，半透明的层次色会透出下层页面 */
  .dialog {
    width: min(640px, 100%);
    max-height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--solid-bg);
    border: 1px solid var(--stroke);
    border-radius: var(--r-overlay);
    box-shadow: var(--shadow-dialog);
    overflow: hidden;
    animation: dialog-in var(--dur-slow) var(--ease-standard);
  }
  .dialog.wide {
    width: min(960px, 100%);
  }

  .head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    padding: 24px 24px 12px;
    flex: none;
  }
  .head h3 {
    min-width: 0;
  }
  .x {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    margin: -4px -8px 0 0;
    border-radius: var(--r-control);
    color: var(--text-2);
    transition: background var(--dur-fast) var(--ease-standard);
  }
  .x:hover {
    background: var(--subtle-hover);
    color: var(--text);
  }
  .x:active {
    background: var(--subtle-pressed);
  }

  /* 对话框正文统一走 body 档（14 / 20），各弹框不再各写一套字号行高 */
  .body {
    padding: 0 24px 24px;
    overflow-y: auto;
    min-height: 0;
    font-size: 14px;
    line-height: 20px;
  }

  .foot {
    display: flex;
    justify-content: flex-end;
    /* 放不下就折行，不让 overflow:hidden 把主按钮裁掉（英文文案更长） */
    flex-wrap: wrap;
    gap: 8px;
    padding: 24px;
    border-top: 1px solid var(--divider);
    background: var(--card-2);
    flex: none;
  }
  /* 只设最小宽度：按钮文案长短不一，等宽在英文下放不下 */
  .foot :global(.btn) {
    min-width: 100px;
  }

  @keyframes fade {
    from {
      opacity: 0;
    }
  }
  @keyframes dialog-in {
    from {
      opacity: 0;
      scale: 1.05;
    }
  }
</style>
