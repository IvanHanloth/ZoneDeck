<script>
  // 升级欢迎（从 v3.2.0 升级）：说明新的工作区与窗口组，展示旧绑定迁移成的窗口组，
  // 名称可就地改（留空则显示「原隐藏列表」）。主按钮进入工作区一步，次按钮跳过引导。
  import { onDestroy, untrack } from "svelte";
  import IconAppWindow from "~icons/lucide/app-window";
  import IconBlocks from "~icons/lucide/blocks";
  import IconBoxes from "~icons/lucide/boxes";
  import IconCheck from "~icons/lucide/check";
  import IconRegex from "~icons/lucide/regex";
  import StepFrame from "../StepFrame.svelte";
  import { finishOnboarding, next } from "../../../lib/stores/onboarding.svelte.js";
  import { t } from "../../../lib/stores/i18n.svelte.js";
  import { app } from "../../../lib/stores/app.svelte.js";
  import { deckById, deckRules, updateDeck } from "../../../lib/stores/decks.svelte.js";
  import { loadIcons } from "../../../lib/stores/windows.svelte.js";
  import { itemLabel, LEGACY_SET_ID, previewItems } from "../../../lib/domain/decks.js";

  /** 卡片里最多摆几个窗口 / 程序标签，其余只记数量。 */
  const CHIP_MAX = 8;

  const legacy = $derived(deckById(LEGACY_SET_ID));
  const rules = $derived(deckRules(legacy));
  const chips = $derived(previewItems(rules, CHIP_MAX));
  const ruleCount = $derived(rules.windows.length + rules.processes.length);

  // 旧规则的程序图标：首页的图标预取只管工作区，这里自己补一次。
  $effect(() => {
    const list = [...rules.windows, ...rules.processes];
    if (list.length) untrack(() => loadIcons(list)).catch(() => {});
  });

  /** 改名草稿：失焦或回车落定。留空就存空名，显示回退为「原隐藏列表」。 */
  let draft = $state(deckById(LEGACY_SET_ID)?.name ?? "");

  function commitName() {
    const set = deckById(LEGACY_SET_ID);
    if (!set) return;
    const name = draft.trim();
    draft = name;
    if (name !== (set.name ?? "")) updateDeck(set, { name });
  }

  function onNameKey(e) {
    if (e.key === "Enter") {
      e.preventDefault();
      commitName();
      e.currentTarget.blur();
    } else if (e.key === "Escape") {
      draft = deckById(LEGACY_SET_ID)?.name ?? "";
      e.currentTarget.blur();
    }
  }

  // 直接点按钮离开时，失焦已先落定；卸载时再兜一次底。
  onDestroy(commitName);

  function chipLabel(item) {
    const label = itemLabel(item);
    return item.kind === "process" && item.rule.regex == null
      ? t("onboarding.upgrade.wholeProgram", { name: label })
      : label;
  }
</script>

<StepFrame center width={600}>
  <div class="hero">
    <img class="logo" src="/logo.svg" alt="" width="68" height="68" />
    <h1 class="title" tabindex="-1">{t("onboarding.upgrade.title")}</h1>
    <p class="lead">
      {t("onboarding.upgrade.lead")}<br />{t("onboarding.upgrade.leadAsk")}
    </p>

    {#if legacy}
      <div class="ob-card legacy">
        <div class="head">
          <span class="ob-icon-tile" aria-hidden="true"><IconBlocks width="16" height="16" /></span>
          <label class="kind" for="ob-legacy-name">{t("onboarding.upgrade.setLabel")}</label>
          <input
            id="ob-legacy-name"
            class="name"
            type="text"
            spellcheck="false"
            maxlength="64"
            bind:value={draft}
            placeholder={t("sets.legacyName")}
            onblur={commitName}
            onkeydown={onNameKey}
          />
          <span class="ob-spacer"></span>
          {#if legacy.follow_main_hide}
            <span class="ob-badge"><IconCheck width="11" height="11" />{t("onboarding.upgrade.followsHide")}</span>
          {/if}
        </div>

        {#if chips.shown.length}
          <ul class="chips">
            {#each chips.shown as item}
              <li class="ob-chip">
                <span class="chip-ico" aria-hidden="true">
                  {#if app.icons?.[item.rule.path]}
                    <img src={app.icons[item.rule.path]} alt="" width="14" height="14" />
                  {:else if item.rule.regex != null}
                    <IconRegex width="11" height="11" />
                  {:else if item.kind === "process"}
                    <IconBoxes width="11" height="11" />
                  {:else}
                    <IconAppWindow width="11" height="11" />
                  {/if}
                </span>
                <span class="chip-label">{chipLabel(item)}</span>
              </li>
            {/each}
            {#if chips.extra > 0}
              <li class="ob-chip extra">+{chips.extra}</li>
            {/if}
          </ul>
        {/if}

        {#if ruleCount > 0}
          <p class="count">
            {t("onboarding.upgrade.ruleCount", { windows: rules.windows.length, processes: rules.processes.length })}
          </p>
        {/if}
      </div>
    {/if}

    <div class="actions">
      <button type="button" class="ob-btn primary lg" onclick={next}>{t("onboarding.upgrade.start")}</button>
      <button type="button" class="ob-btn subtle lg" onclick={finishOnboarding}>{t("onboarding.shell.skip")}</button>
    </div>
    <p class="ob-foot reopen">{t("onboarding.common.reopenHint")}</p>
  </div>
</StepFrame>

<style>
  .hero {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    padding-bottom: 24px;
  }
  .logo {
    width: 68px;
    height: 68px;
    filter: drop-shadow(0 12px 18px rgba(4, 120, 87, 0.22));
  }
  .title {
    margin: 24px 0 0;
    font-family: var(--font-display);
    font-size: 40px;
    line-height: 48px;
    font-weight: 600;
    letter-spacing: 0.02em;
    outline: none;
  }
  .lead {
    margin: 12px 0 0;
    font-size: 16px;
    line-height: 26px;
    color: var(--text-2);
  }

  .hero .legacy {
    margin-top: 26px;
    width: 100%;
    padding: 16px 18px;
    border-radius: 18px;
    text-align: left;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 30px;
  }
  .kind {
    flex: none;
    font-size: 13px;
    color: var(--text-2);
  }
  .name {
    width: 180px;
    min-width: 0;
    height: 28px;
    padding: 0 4px;
    box-sizing: border-box;
    border: 0;
    border-bottom: 1px dashed var(--text-3);
    border-radius: 0;
    background: transparent;
    font: inherit;
    font-size: 15px;
    font-weight: 600;
    color: var(--text);
    transition: border-color var(--dur-fast) var(--ease-standard);
  }
  .name::placeholder {
    color: var(--text);
    opacity: 1;
  }
  .name:hover {
    border-bottom-color: var(--text-2);
  }
  .name:focus {
    outline: none;
    border-bottom: 1px solid var(--accent);
    box-shadow: 0 1px 0 var(--accent);
  }
  .name:focus::placeholder {
    color: var(--text-3);
  }

  .chips {
    list-style: none;
    margin: 12px 0 0;
    padding: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chip-ico {
    width: 18px;
    height: 18px;
    flex: none;
    border-radius: 5px;
    background: var(--ob-tint);
    color: var(--accent);
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
  .chip-ico img {
    width: 14px;
    height: 14px;
  }
  .chip-label {
    max-width: 220px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chips .extra {
    padding: 0 9px;
    color: var(--text-2);
  }
  .count {
    margin: 12px 0 0;
    font-size: 12px;
    line-height: 18px;
    color: var(--text-2);
  }

  .actions {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 28px;
  }
  .reopen {
    margin-top: 20px;
  }

  @media (max-height: 600px) {
    .title {
      margin-top: 14px;
      font-size: 32px;
      line-height: 40px;
    }
    .hero .legacy {
      margin-top: 18px;
    }
    .actions {
      margin-top: 20px;
    }
  }
</style>
