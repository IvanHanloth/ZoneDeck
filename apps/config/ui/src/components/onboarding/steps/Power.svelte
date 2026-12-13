<script>
  // 引导第 5 步「能效」：隐藏窗口时顺手省电、让出内存。
  // 三个都是真开关，写进全局配置（global_scope），当前工作区的生效值同步到顶层 setting；
  // 增强冻结、作用范围等细项留在「能效控制」页。
  // 最后一行是「始终以管理员身份运行」：授权一次并把后台服务重启为管理员。
  import { onMount } from "svelte";
  import IconLeaf from "~icons/lucide/leaf";
  import IconSnowflake from "~icons/lucide/snowflake";
  import IconMemoryStick from "~icons/lucide/memory-stick";
  import IconShield from "~icons/lucide/shield";
  import StepFrame from "../StepFrame.svelte";
  import ToggleSwitch from "../../fluent/ToggleSwitch.svelte";
  import { back, next } from "../../../lib/stores/onboarding.svelte.js";
  import { t } from "../../../lib/stores/i18n.svelte.js";
  import { app } from "../../../lib/stores/app.svelte.js";
  import { refreshAlwaysAdmin, setAlwaysAdmin } from "../../../lib/stores/core.svelte.js";
  import { activeDeckId, deckById, effectiveScope, globalScope } from "../../../lib/stores/decks.svelte.js";

  const g = $derived(globalScope());
  const freezeOff = $derived(!g.freeze_after_hide);
  const portable = $derived(app.dataLocation && app.dataLocation.kind !== "installed");

  const ROWS = $derived([
    {
      field: "efficiency_after_hide",
      icon: IconLeaf,
      name: t("onboarding.power.efficiency"),
      desc: t("onboarding.power.efficiencyDesc"),
    },
    {
      field: "freeze_after_hide",
      icon: IconSnowflake,
      name: t("onboarding.power.freeze"),
      desc: t("onboarding.power.freezeDesc"),
    },
    {
      field: "trim_memory_after_freeze",
      icon: IconMemoryStick,
      name: t("power.trimMemory"),
      desc: t("onboarding.power.trimDesc"),
      sub: true,
    },
  ]);

  /** 写全局配置；顶层 setting 是当前工作区生效配置的映像，后台服务只读它。 */
  function setGlobal(field, value) {
    const cfg = app.config;
    if (!cfg) return;
    cfg.global_scope ??= {};
    cfg.global_scope[field] = value;
    const active = deckById(activeDeckId());
    if (cfg.setting && active) {
      Object.assign(cfg.setting, structuredClone($state.snapshot(effectiveScope(active))));
    }
  }

  // 提权任务的状态不随后台服务状态轮询，进这一步时查一次。
  onMount(refreshAlwaysAdmin);

  let authorizing = $state(false);
  async function toggleAdmin(enabled) {
    authorizing = true;
    try {
      await setAlwaysAdmin(enabled);
    } finally {
      authorizing = false;
    }
  }
</script>

<StepFrame title={t("onboarding.power.title")} lead={t("onboarding.power.lead")} width={640} center>
  <section class="ob-card power">
    <ul class="rows">
      {#each ROWS as row (row.field)}
        {@const disabled = row.sub && freezeOff}
        <li class="row" class:sub={row.sub} class:disabled>
          <span class="ob-icon-tile" aria-hidden="true"><row.icon width="16" height="16" /></span>
          <div class="text">
            <p class="name">{row.name}</p>
            <p class="desc">{row.desc}</p>
          </div>
          <ToggleSwitch
            bind:checked={() => !!g[row.field], (v) => setGlobal(row.field, v)}
            {disabled}
            title={disabled ? t("power.needFreezeFirst") : ""}
            ariaLabel={row.name}
          />
        </li>
      {/each}

      <li class="row admin">
        <span class="ob-icon-tile" aria-hidden="true"><IconShield width="16" height="16" /></span>
        <div class="text">
          <p class="name">{t("options.alwaysAdmin")}</p>
          <p class="desc">
            {t("onboarding.power.adminDesc")}{portable ? ` ${t("options.alwaysAdminPortable")}` : ""}
          </p>
        </div>
        <ToggleSwitch
          bind:checked={() => !!app.config?.setting?.always_admin, toggleAdmin}
          disabled={authorizing}
          ariaLabel={t("options.alwaysAdmin")}
        />
      </li>
    </ul>
  </section>

  <p class="ob-foot note">{t("onboarding.power.note")}</p>

  {#snippet footer()}
    <button type="button" class="ob-btn secondary" onclick={back}>{t("onboarding.common.back")}</button>
    <span class="ob-spacer"></span>
    <button type="button" class="ob-btn primary" onclick={next}>{t("onboarding.common.next")}</button>
  {/snippet}
</StepFrame>

<style>
  .power {
    padding: 6px 18px;
  }
  .rows {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 0;
  }
  .row + .row {
    border-top: 1px solid var(--divider);
  }
  /* 「降低内存占用」依附于冻结：缩进一格，不再画分隔线。 */
  .row.sub {
    padding: 0 0 12px 40px;
    border-top: 0;
  }
  .row.sub .ob-icon-tile {
    background: transparent;
    color: var(--text-2);
  }
  .row.disabled .text {
    opacity: 0.5;
  }
  .text {
    flex: 1;
    min-width: 0;
  }
  .name {
    margin: 0;
    font-size: 14px;
    line-height: 20px;
    font-weight: 600;
  }
  .desc {
    margin: 2px 0 0;
    font-size: 12px;
    line-height: 18px;
    color: var(--text-2);
  }
  .note {
    text-align: center;
  }
</style>
