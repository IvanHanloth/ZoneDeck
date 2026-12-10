<script>
  import { t } from "../../lib/stores/i18n.svelte.js";
  import WindowList from "../widgets/WindowList.svelte";
  import WhitelistList from "../widgets/WhitelistList.svelte";
  import {
    addWhitelistRules,
    applyListFilters,
    hasProcessIdentity,
    newWhitelistRegexRule,
  } from "../../lib/domain/grouping.js";
  import {app} from "../../lib/stores/app.svelte.js";
import {toast} from "../../lib/stores/toast.svelte.js";
import {refreshWindows} from "../../lib/stores/windows.svelte.js";

  let selectedAvail = $state([]);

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

  function addProcesses() {
    const picked = pickedWindows();
    if (picked.length === 0) return toast(t("whitelist.pickFirst"), true);
    const unknown = picked.filter((w) => !hasProcessIdentity(w)).length;
    app.config.whitelist = addWhitelistRules(app.config.whitelist, picked);
    selectedAvail = [];
    if (unknown) toast(t("binding.processUnidentified", { count: unknown }), true);
  }

  function addRegex() {
    const seed = pickedWindows()[0];
    app.config.whitelist = [...app.config.whitelist, newWhitelistRegexRule(seed?.process)];
    selectedAvail = [];
  }

  async function refresh() {
    await refreshWindows();
    selectedAvail = [];
    toast(t("binding.windowsRefreshed"));
  }
</script>

<div class="whitelist">
  <p class="intro">{t("whitelist.intro")}</p>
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
      <WhitelistList
        bind:rules={app.config.whitelist}
        onadd={addProcesses}
        onaddregex={addRegex}
      />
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
  .intro {
    flex: none;
    font-size: 12px;
    line-height: 16px;
    color: var(--text-2);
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
