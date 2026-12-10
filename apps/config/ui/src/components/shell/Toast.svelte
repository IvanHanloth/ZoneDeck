<script>
  import { tick } from "svelte";
  import IconInfo from "~icons/lucide/info";
  import IconError from "~icons/lucide/circle-x";
  import {hideToast, runToastAction, toastState} from "../../lib/stores/toast.svelte.js";

  let el = $state(null);
  let actionBtn = $state(null);
  /** 焦点移进提示条之前所在的元素，提示收起时还给它。 */
  let returnTo = null;
  /** 已经记过焦点的那条提示，每条提示只记一次。 */
  let noted = null;

  // 带动作的提示记下打开前的焦点；要焦点的再把焦点移到动作按钮上。
  // 提示收起或被顶掉时，焦点若还在里面就交还回去。
  $effect.pre(() => {
    if (toastState.visible && toastState.action) {
      if (noted === toastState.action) return;
      noted = toastState.action;
      if (!el?.contains(document.activeElement)) returnTo = document.activeElement;
      if (toastState.focus) tick().then(() => actionBtn?.focus());
      return;
    }
    noted = null;
    if (el?.contains(document.activeElement) && returnTo?.isConnected) returnTo.focus();
    returnTo = null;
  });

  function onActionKey(e) {
    if (e.key !== "Escape") return;
    e.preventDefault();
    hideToast();
  }
</script>

<div
  bind:this={el}
  class="toast"
  class:show={toastState.visible}
  class:error={toastState.error}
  class:actionable={!!toastState.action}
  role={toastState.error ? "alert" : "status"}
  aria-live={toastState.error ? "assertive" : "polite"}
>
  <span class="icon" aria-hidden="true">
    {#if toastState.error}
      <IconError width="16" height="16" />
    {:else}
      <IconInfo width="16" height="16" />
    {/if}
  </span>
  <span class="msg">{toastState.message}</span>
  {#if toastState.action}
    <button bind:this={actionBtn} class="action" onclick={runToastAction} onkeydown={onActionKey}>
      {toastState.action.label}
    </button>
  {/if}
</div>

<style>
  .toast {
    position: fixed;
    left: 50%;
    bottom: 56px;
    display: flex;
    align-items: center;
    gap: 10px;
    max-width: min(80vw, 480px);
    padding: 10px 16px;
    border-radius: var(--r-overlay);
    border: 1px solid var(--stroke);
    background: color-mix(in srgb, var(--tint) 12%, var(--flyout-solid));
    box-shadow: var(--shadow-flyout);
    color: var(--text);
    font-size: 14px;
    line-height: 20px;
    opacity: 0;
    pointer-events: none;
    translate: -50% 12px;
    transition:
      opacity var(--dur-normal) var(--ease-standard),
      translate var(--dur-normal) var(--ease-out);
    /* 高于对话框遮罩：对话框里的操作报错也得看得见 */
    z-index: var(--z-toast);
    --tint: var(--accent);
  }
  .toast.show {
    opacity: 1;
    translate: -50% 0;
  }
  .toast.show.actionable {
    padding-block: 6px;
    padding-inline-end: 8px;
    pointer-events: auto;
  }
  .toast.error {
    --tint: var(--danger);
  }

  .icon {
    flex: none;
    display: inline-flex;
    color: var(--tint);
  }
  .msg {
    min-width: 0;
  }
  /* 底色带 accent 染色，文字取更深一档才够 4.5:1 */
  .action {
    flex: none;
    min-height: 28px;
    padding: 3px 10px;
    border-radius: var(--r-control);
    color: var(--accent-hover);
    font-weight: 600;
    white-space: nowrap;
    transition: background var(--dur-fast) var(--ease-standard);
  }
  .action:hover {
    background: var(--subtle-hover);
  }
  .action:active {
    background: var(--subtle-pressed);
  }
</style>
