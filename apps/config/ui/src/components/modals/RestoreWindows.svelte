<script>
  import ContentDialog from "../fluent/ContentDialog.svelte";
  import WindowList from "../widgets/WindowList.svelte";
  import { invoke } from "../../lib/ipc/index.js";
  import { track } from "../../lib/services/analytics.js";
  import {app} from "../../lib/stores/app.svelte.js";
  import {activeDeckId, deckById, effectiveScope} from "../../lib/stores/decks.svelte.js";
  import {toast} from "../../lib/stores/toast.svelte.js";
  import { applyListFilters } from "../../lib/domain/grouping.js";
  import { t } from "../../lib/stores/i18n.svelte.js";
  import {awaitAuth} from "../../lib/stores/core.svelte.js";
  import {AUTH_REQUIRED} from "../../lib/domain/guard.js";

  let { open = $bindable(false) } = $props();

  let windows = $state([]);
  let selected = $state([]);
  let search = $state("");
  let showBackground = $state(true); // 恢复工具默认显示后台/已隐藏窗口，便于找回。
  let showUntitled = $state(false);
  let busy = $state(false);

  // 过滤在父层完成后再交给 WindowList。
  const shown = $derived(
    applyListFilters(windows, { showBackground, showUntitled, search }),
  );

  async function load() {
    windows = await invoke("list_windows");
  }

  $effect(() => {
    if (open) {
      selected = [];
      load();
    }
  });

  /** 选中的句柄映射到去重后的 PID。 */
  function selectedPids() {
    const pids = windows
      .filter((w) => selected.includes(w.hwnd))
      .map((w) => w.PID)
      .filter((pid) => pid);
    return [...new Set(pids)];
  }

  // 冻结 / 解冻跟随启用工作区的能效控制设置。
  const scope = $derived(effectiveScope(deckById(activeDeckId())));
  const freezeArgs = $derived({
    enhanced: !!(scope.enhanced_freeze && app.pssuspend),
    scope: scope.power_scope ?? "self",
  });

  async function run(label, fn) {
    if (busy) return;
    busy = true;
    try {
      await fn();
      await load();
    } catch (err) {
      toast(t("restore.actionFailed", { action: label, err }), true);
    } finally {
      busy = false;
    }
  }

  function showSel() {
    if (selected.length === 0) return toast(t("restore.pickFirst"), true);
    run(t("restore.showWindows"), async () => {
      const outcome = await invoke("show_windows", { hwnds: selected });
      track("restore_tool_action", { action: "show", count: selected.length });
      if (outcome === AUTH_REQUIRED) return awaitAuth();
      toast(t("restore.shown"));
    });
  }

  function hideSel() {
    if (selected.length === 0) return toast(t("restore.pickFirst"), true);
    run(t("restore.hideWindows"), async () => {
      await invoke("hide_windows", { hwnds: selected });
      track("restore_tool_action", { action: "hide", count: selected.length });
      toast(t("restore.hidden"));
    });
  }

  function freezeSel() {
    const pids = selectedPids();
    if (pids.length === 0) return toast(t("restore.pickFirst"), true);
    run(t("restore.freezeProcesses"), async () => {
      await invoke("freeze_pids", { pids, ...freezeArgs });
      track("restore_tool_action", { action: "freeze", count: pids.length });
      toast(t("restore.frozen", { n: pids.length }));
    });
  }

  function resumeSel() {
    const pids = selectedPids();
    if (pids.length === 0) return toast(t("restore.pickFirst"), true);
    run(t("restore.resumeProcesses"), async () => {
      await invoke("resume_pids", { pids, ...freezeArgs });
      track("restore_tool_action", { action: "resume", count: pids.length });
      toast(t("restore.resumed", { n: pids.length }));
    });
  }
</script>

<ContentDialog title={t("restore.title")} bind:open>
  <p class="hint">{t("restore.hint")}</p>
  <div class="list-wrap">
    <WindowList
      title={t("restore.allWindows")}
      windows={shown}
      bind:selected
      bind:search
      bind:showBackground
      bind:showUntitled
      onrefresh={load}
    />
  </div>
  <!-- 次要动作跟着列表走；底栏只留「关闭」和主动作，文案再长也挤不掉主按钮 -->
  <div class="actions">
    <span class="count type-caption" aria-live="polite">{t("restore.selectedCount", { n: selected.length })}</span>
    <button class="mini" disabled={busy} onclick={hideSel}>{t("restore.hideWindows")}</button>
    <button class="mini" disabled={busy} onclick={freezeSel}>{t("restore.freezeProcesses")}</button>
    <button class="mini" disabled={busy} onclick={resumeSel}>{t("restore.resumeProcesses")}</button>
  </div>

  {#snippet footer()}
    <button class="btn" onclick={() => (open = false)}>{t("common.close")}</button>
    <button class="btn primary" disabled={busy} onclick={showSel}>{t("restore.showWindows")}</button>
  {/snippet}
</ContentDialog>

<style>
  .hint {
    margin-bottom: 10px;
  }
  /* 跟着窗口高度收缩：最小窗口（520 高）下列表与动作行仍能同屏，不必滚动对话框 */
  .list-wrap {
    height: clamp(180px, calc(100vh - 330px), 340px);
    display: flex;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 8px;
  }
  .count {
    margin-right: auto;
    color: var(--text-2);
  }
</style>
