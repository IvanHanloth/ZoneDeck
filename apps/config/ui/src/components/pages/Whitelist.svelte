<script>
  import { t } from "../../lib/stores/i18n.svelte.js";
  import WindowList from "../widgets/WindowList.svelte";
  import WhitelistList from "../widgets/WhitelistList.svelte";
  import {
    addWhitelistRules,
    applyListFilters,
    newWhitelistRegexRule,
  } from "../../lib/domain/grouping.js";
  import { programKey, windowsOutsideWhitelist } from "../../lib/domain/bindings.js";
  import { pickedSelection } from "../../lib/domain/onboardingBind.js";
  import { app } from "../../lib/stores/app.svelte.js";
  import { toast } from "../../lib/stores/toast.svelte.js";
  import { refreshWindows } from "../../lib/stores/windows.svelte.js";

  /** 左侧勾上的程序（programKey）。白名单按程序生效，不单独勾窗口。 */
  let selectedPrograms = $state([]);

  /** 左侧只列不在白名单里的程序，与右侧互斥；从右侧删掉就回到左侧。 */
  const outside = $derived(windowsOutsideWhitelist(app.config.whitelist, app.available));
  const picked = $derived(pickedSelection(outside, [], selectedPrograms).programs);

  const shownAvailable = $derived(
    applyListFilters(outside, {
      showBackground: app.showBackground,
      showUntitled: app.showUntitled,
      search: app.search,
    }),
  );

  /** 左侧空着是因为符合筛选的都在白名单里了，而不是没有窗口。 */
  const allListed = $derived(
    !app.search
      && shownAvailable.length === 0
      && applyListFilters(app.available, {
        showBackground: app.showBackground,
        showUntitled: app.showUntitled,
      }).length > 0,
  );

  /** 加进白名单：带参数时只加那一行，其余勾选保留；不带时加全部勾选的。 */
  function add(pick) {
    const programs = pick?.programs ?? picked;
    if (!programs.length) return;
    const keys = programs.map(programKey);
    app.config.whitelist = addWhitelistRules(app.config.whitelist, programs);
    selectedPrograms = pick ? selectedPrograms.filter((key) => !keys.includes(key)) : [];
  }

  function addRegex() {
    app.config.whitelist = [...app.config.whitelist, newWhitelistRegexRule(picked[0]?.process)];
    selectedPrograms = [];
  }

  async function refresh() {
    await refreshWindows();
    selectedPrograms = [];
    toast(t("binding.windowsRefreshed"));
  }
</script>

<div class="whitelist">
  <div class="grid">
    <div class="avail">
      <WindowList
        title={t("binding.availableWindows")}
        windows={shownAvailable}
        bind:programs={selectedPrograms}
        bind:search={app.search}
        bind:showBackground={app.showBackground}
        bind:showUntitled={app.showUntitled}
        onrefresh={refresh}
        onadd={add}
        pickedCount={picked.length}
        programsOnly
        addTitle={t("whitelist.addTitle")}
        addProgramTitle={(name) => t("whitelist.addProgramOne", { name })}
        emptyText={allListed ? t("whitelist.allListed") : ""}
      />
    </div>

    <div class="rules">
      <WhitelistList bind:rules={app.config.whitelist} onaddregex={addRegex} />
    </div>
  </div>
</div>

<style>
  /* 按内容宽度算断点：左侧导航会吃掉窗口宽度 */
  .whitelist {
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
      grid-template-rows: minmax(220px, 1fr) minmax(220px, 1fr);
      overflow-y: auto;
    }
  }
</style>
