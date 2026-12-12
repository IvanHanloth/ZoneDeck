<script>
  import { t } from "../../lib/stores/i18n.svelte.js";
  import WindowList from "../widgets/WindowList.svelte";
  import BoundList from "../widgets/BoundList.svelte";
  import {
    applyListFilters,
    newProcessRegexRule,
    newWindowRegexRule,
  } from "../../lib/domain/grouping.js";
  import { addSelection, programBound, programKey, unboundWindows } from "../../lib/domain/bindings.js";
  import { pickedSelection, selectionCount } from "../../lib/domain/onboardingBind.js";
  import {app} from "../../lib/stores/app.svelte.js";
  import {toast} from "../../lib/stores/toast.svelte.js";
  import {captureIntoRules, refreshWindows} from "../../lib/stores/windows.svelte.js";

  // 编辑哪个工作区的规则由外部指定；不传则回落顶层（当前启用工作区的映像）。
  let {deck = null} = $props();
  const rules = $derived(deck ?? app.config);

  /** 左侧单独勾的窗口（hwnd）与整个勾上的程序（programKey）。 */
  let selectedAvail = $state([]);
  let selectedPrograms = $state([]);
  /** 捕获进行中：期间按钮禁用，避免叠开第二个高亮层。 */
  let picking = $state(false);

  /** 在屏幕上指一个窗口，绑上它；要整个程序时在右侧把它改成整个程序。 */
  async function capture() {
    picking = true;
    try {
      await captureIntoRules("window", rules);
    } finally {
      picking = false;
    }
  }

  /** 左侧只列还没绑上的窗口，与右侧互斥；从右侧删掉就回到左侧。 */
  const unbound = $derived(unboundWindows(rules, app.available));
  const pickedCount = $derived(selectionCount(unbound, selectedAvail, selectedPrograms));

  const shownAvailable = $derived(
    applyListFilters(unbound, {
      showBackground: app.showBackground,
      showUntitled: app.showUntitled,
      search: app.search,
    }),
  );

  /** 左侧空着是因为符合筛选的都绑上了，而不是没有窗口。 */
  const allBound = $derived(
    !app.search
      && shownAvailable.length === 0
      && applyListFilters(app.available, {
        showBackground: app.showBackground,
        showUntitled: app.showUntitled,
      }).length > 0,
  );

  function clearPicks() {
    selectedAvail = [];
    selectedPrograms = [];
  }

  /** 加进右侧：带参数时只加那一行，其余勾选保留；不带时加全部勾选的。 */
  function add(pick) {
    const { windows = [], programs = [] } =
      pick ?? pickedSelection(unbound, selectedAvail, selectedPrograms);
    if (!windows.length && !programs.length) return;
    const next = addSelection(rules, { programs, windows, live: app.available });
    rules.window_rules = next.window_rules;
    rules.process_rules = next.process_rules;
    if (pick) {
      // 加进去的不再算勾选，免得以后从右侧删掉、回到左侧时还勾着
      const keys = programs.map(programKey);
      const left = new Set(unboundWindows(next, app.available).map((w) => w.hwnd));
      selectedAvail = selectedAvail.filter((hwnd) => left.has(hwnd));
      selectedPrograms = selectedPrograms.filter((key) => !keys.includes(key));
    } else {
      clearPicks();
    }
    if (next.skipped) toast(t("binding.processUnidentified", { count: next.skipped }), true);
  }

  /** 种子取左侧勾的第一个窗口。 */
  function seedWindow() {
    return unbound.find((w) => selectedAvail.includes(w.hwnd))
      ?? unbound.find((w) => selectedPrograms.includes(programKey(w)));
  }

  function addTitlePattern() {
    rules.window_rules = [...rules.window_rules, newWindowRegexRule(seedWindow()?.title)];
    clearPicks();
  }

  function addProcessPattern() {
    rules.process_rules = [...rules.process_rules, newProcessRegexRule(seedWindow()?.process)];
    clearPicks();
  }

  async function refresh() {
    await refreshWindows();
    clearPicks();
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
        bind:programs={selectedPrograms}
        bind:search={app.search}
        bind:showBackground={app.showBackground}
        bind:showUntitled={app.showUntitled}
        onrefresh={refresh}
        onadd={add}
        {pickedCount}
        programLocked={(sample) => programBound(rules.process_rules, sample)}
        emptyText={allBound ? t("binding.allBound") : ""}
      />
    </div>

    <div class="rules">
      <BoundList
        target={rules}
        onaddtitle={addTitlePattern}
        onaddprocess={addProcessPattern}
        onpick={capture}
        {picking}
        selfId={deck?.id ?? ""}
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
    /* 右栏的行里有下拉、范围和开关，比左栏的「标题 + PID」吃宽度，多分它一份 */
    grid-template-columns: minmax(0, 2fr) minmax(0, 3fr);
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

  /* 两栏各自放不下一整行时改为上下叠放。每个列表保一个最小高度，
     放不下就由 .grid 自己滚动，免得几个列表平分一屏、每个只露出两行 */
  @container (max-width: 720px) {
    .grid {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: minmax(220px, 1fr) minmax(260px, 1fr);
      overflow-y: auto;
    }
  }
</style>
