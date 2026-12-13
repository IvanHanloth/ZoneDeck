<script>
  // 按键序列的录制区：独占键盘，把依次按下的键记成一串。挂上即开始，卸下即归还键盘。
  // 按 Esc 结束录制，键盘随之还给对话框，这样不用鼠标也能按到「下一步」。
  import { onDestroy, onMount } from "svelte";
  import { startCapture } from "../../lib/domain/capture.js";
  import {
    MAX_KEYS,
    dependsOnNumLock,
    initSequence,
    recordingCheck,
    stepSequence,
  } from "../../lib/domain/guard.js";
  import { collectHotkeys } from "../../lib/domain/hotkey.js";
  import { app } from "../../lib/stores/app.svelte.js";
  import { resumeMonitoring, suspendMonitoring } from "../../lib/stores/core.svelte.js";
  import { keyLabel, sidesOn } from "../../lib/stores/keylabels.svelte.js";
  import { t } from "../../lib/stores/i18n.svelte.js";

  let {
    /** 已录下的按键名。 */
    keys = $bindable([]),
    /** 校验已有序列而非录新的：只显示个数，不显示按了什么，也不挑键。 */
    verifying = false,
    /** 按 Esc 结束录制之后调用。 */
    onended = undefined,
  } = $props();

  // 独立理由，与热键录制互不撤销。
  const REASON = "guard";

  let seq = $state(initSequence());
  let capturing = $state(false);
  /** 窗口失焦，后端中断了录制。 */
  let lost = $state(false);
  /** 没能独占键盘，按键仍会漏给其他程序。 */
  let degraded = $state(false);
  let box = $state(null);
  let stop = null;
  /** 录新序列时对按键的限制，每轮开始时取一次。 */
  let check = null;

  function onState(snapshot) {
    seq = stepSequence(seq, snapshot, check);
    keys = seq.keys;
    if (!seq.ended) return;
    release();
    onended?.();
  }

  function release() {
    stop?.();
    stop = null;
    capturing = false;
    resumeMonitoring(REASON);
  }

  /** 清空并重新录；录制已结束时重新占住键盘。 */
  export function restart() {
    // 手上还按着的键不能算进新的一轮。
    seq = { ...initSequence(), held: capturing ? seq.held : [] };
    keys = [];
    lost = false;
    if (capturing) return;
    const sided = sidesOn();
    check = verifying ? null : recordingCheck(collectHotkeys(app.config, t), sided);
    capturing = true;
    suspendMonitoring(REASON);
    stop = startCapture({
      onState,
      onLost: () => {
        release();
        lost = true;
      },
      onDegraded: () => (degraded = true),
      sided,
    });
  }

  // 按键多了滚到最后一个。
  $effect(() => {
    if (seq.keys.length && box) box.scrollTop = box.scrollHeight;
  });

  onMount(restart);
  onDestroy(release);
</script>

<div class="stage" class:live={capturing}>
  <div bind:this={box} class="keys" aria-hidden="true">
    {#each seq.keys as k, i (i)}
      {#if verifying}<i class="dot"></i>{:else}<kbd class="key">{keyLabel(k)}</kbd>{/if}
    {:else}
      <span class="waiting">{t(capturing ? "recorder.waiting" : "guard.stopped")}</span>
    {/each}
  </div>
</div>
<p class="note" role="status">
  {#if lost}
    {t("guard.lost")}
  {:else if seq.refused?.reason === "combo"}
    {t("guard.noCombo")}
  {:else if seq.refused?.reason === "hotkey"}
    {t("guard.hotkeyUsed", { name: seq.refused.name })}
  {:else if seq.refused}
    {t("guard.badKey")}
  {:else if seq.keys.length >= MAX_KEYS}
    {t("guard.full", { max: MAX_KEYS })}
  {:else}
    {t("guard.count", { n: seq.keys.length })}
  {/if}
</p>
{#if !verifying && dependsOnNumLock(seq.keys)}<p class="note">{t("guard.numLock")}</p>{/if}
{#if degraded}<p class="note">{t("recorder.captureFailed")}</p>{/if}

<style>
  .stage {
    padding: 16px;
    border-radius: var(--r-card);
    background: var(--card-2);
    border: 1px solid var(--stroke);
    transition: border-color var(--dur-fast) var(--ease-standard);
  }
  /* 正在听键盘时描边点亮，同热键录制 */
  .stage.live {
    border-color: var(--accent);
  }
  .keys {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-height: 64px;
    max-height: 132px;
    overflow-y: auto;
  }
  .key {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 32px;
    height: 32px;
    padding: 0 9px;
    border: 1px solid var(--stroke);
    border-bottom-color: var(--stroke-strong);
    border-radius: var(--r-control);
    background: var(--control);
    color: var(--text);
    font-family: inherit;
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
  }
  .dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--text-2);
  }
  .waiting {
    color: var(--text-2);
  }
  .note {
    margin-top: 8px;
    font-size: 12px;
    line-height: 16px;
    color: var(--text-2);
    text-align: center;
  }
</style>
