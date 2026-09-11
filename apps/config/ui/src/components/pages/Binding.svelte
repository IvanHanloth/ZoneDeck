<script>
  import { t } from "../../lib/stores/i18n.svelte.js";
  import WindowList from "../widgets/WindowList.svelte";
  import WindowRuleList from "../widgets/WindowRuleList.svelte";
  import ProcessRuleList from "../widgets/ProcessRuleList.svelte";
  import {
    addProcessRules,
    addWindowRules,
    applyListFilters,
    hasProcessIdentity,
    newProcessRegexRule,
    newWindowRegexRule,
  } from "../../lib/domain/grouping.js";
  import {app} from "../../lib/stores/app.svelte.js";
import {toast} from "../../lib/stores/toast.svelte.js";
import {captureIntoRules, refreshWindows} from "../../lib/stores/windows.svelte.js";

  // 编辑哪个工作区的规则由外部指定；不传则回落顶层（当前启用工作区的映像）。
  let {deck = null} = $props();
  const rules = $derived(deck ?? app.config);

  let selectedAvail = $state([]);
  /** 拾取进行中：期间按钮禁用，避免叠开第二个高亮层。 */
  let picking = $state(false);

  /** 在屏幕上指一个窗口，按 kind 落到窗口规则或进程规则。 */
  async function capture(kind) {
    picking = true;
    try {
        await captureIntoRules(kind, rules);
    } finally {
      picking = false;
    }
  }

  const shownAvailable = $derived(
    applyListFilters(app.available, {
      showBackground: app.showBackground,
      showUntitled: app.showUntitled,
      search: app.search,
    }),
  );

  function pickedWindows() {
    return app.available.filter((w) => selectedAvail.includes(w.hwnd));
  }

  function addWindows() {
    const picked = pickedWindows();
    if (picked.length === 0) return toast(t("binding.pickWindowsFirst"), true);
      rules.window_rules = addWindowRules(rules.window_rules, picked);
    selectedAvail = [];
  }

  function addProcesses() {
    const picked = pickedWindows();
    if (picked.length === 0) return toast(t("binding.pickProcessesFirst"), true);
    const unknown = picked.filter((w) => !hasProcessIdentity(w)).length;
      rules.process_rules = addProcessRules(rules.process_rules, picked);
    selectedAvail = [];
    if (unknown) toast(t("binding.processUnidentified", { count: unknown }), true);
  }

  // 新正则规则预填一条「包含式」正则，种子取自选中窗口。
  function addWindowRegex() {
    const seed = pickedWindows()[0];
      rules.window_rules = [
          ...rules.window_rules,
      newWindowRegexRule(seed?.title),
    ];
    selectedAvail = [];
  }

  function addProcessRegex() {
    const seed = pickedWindows()[0];
      rules.process_rules = [
          ...rules.process_rules,
      newProcessRegexRule(seed?.process),
    ];
    selectedAvail = [];
  }

  async function refresh() {
    await refreshWindows();
    selectedAvail = [];
    toast(t("binding.windowsRefreshed"));
  }
</script>

<div class="binding">
  <div class="grid">
    <div class="avail">
      <WindowList
        title={t("binding.availableWindows")}
        windows={shownAvailable}
        bind:selected={selectedAvail}
        bind:search={app.search}
        bind:showBackground={app.showBackground}
        bind:showUntitled={app.showUntitled}
        onrefresh={refresh}
      />
    </div>

    <div class="rules">
      <WindowRuleList
              bind:rules={rules.window_rules}
        onadd={addWindows}
        onaddregex={addWindowRegex}
        onpick={() => capture("window")}
        {picking}
      />
      <ProcessRuleList
              bind:rules={rules.process_rules}
        onadd={addProcesses}
        onaddregex={addProcessRegex}
        onpick={() => capture("process")}
        {picking}
      />
    </div>
  </div>
</div>

<style>
  /* 容器查询而非媒体查询：左侧导航会吃掉窗口宽度，按整窗算断点会切错 */
  .binding {
    container-type: inline-size;
    display: flex;
    flex-direction: column;
    gap: 10px;
    height: 100%;
    min-height: 0;
  }
  .grid {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
    align-items: stretch;
  }

  .avail {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-height: 0;
    min-width: 0;
  }
  .rules {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
    min-width: 0;
  }

  @container (max-width: 520px) {
    .grid {
      grid-template-columns: 1fr;
      grid-template-rows: 1fr 1fr;
    }
  }
</style>
