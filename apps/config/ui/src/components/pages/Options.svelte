<script>
  import { onMount } from "svelte";
  import SettingsGroup from "../fluent/SettingsGroup.svelte";
  import SettingsCard from "../fluent/SettingsCard.svelte";
  import IconCrosshair from "~icons/lucide/crosshair";
  import SettingsExpander from "../fluent/SettingsExpander.svelte";
  import TrayPanel from "../sections/Tray.svelte";
  import ToggleSwitch from "../fluent/ToggleSwitch.svelte";
  import ComboBox from "../fluent/ComboBox.svelte";
  import IconPower from "~icons/lucide/power";
  import IconShield from "~icons/lucide/shield";
  import IconKeyRound from "~icons/lucide/key-round";
  import IconLanguages from "~icons/lucide/languages";
  import IconCalendarClock from "~icons/lucide/calendar-clock";
  import IconGauge from "~icons/lucide/gauge";
  import IconLifeBuoy from "~icons/lucide/life-buoy";
  import IconChartNoAxesColumn from "~icons/lucide/chart-no-axes-column";
  import IconScrollText from "~icons/lucide/scroll-text";
  import IconFileText from "~icons/lucide/file-text";
  import IconSunMoon from "~icons/lucide/sun-moon";
  import IconKeyboard from "~icons/lucide/keyboard";
  import IconBlend from "~icons/lucide/blend";
  import IconGraduationCap from "~icons/lucide/graduation-cap";
  import {openOnboarding} from "../../lib/stores/onboarding.svelte.js";
  import {app, openLogViewer, openRestoreTool} from "../../lib/stores/app.svelte.js";
import {
  autostartNeedsApproval,
  refreshAlwaysAdmin,
  restartCore,
  setAlwaysAdmin,
  setAutostart,
  startCore,
} from "../../lib/stores/core.svelte.js";
import {setAnalyticsConsent} from "../../lib/stores/telemetry.svelte.js";
import {openInspector} from "../../lib/stores/windows.svelte.js";
  import {openPrivacy} from "../../lib/services/links.js";
  import { LANGS, LANG_AUTO, LANG_NAMES, t } from "../../lib/stores/i18n.svelte.js";
  import { applyTheme, loadPreference, savePreference, themeOptions } from "../../lib/ui/theme.js";
  import { backdropState, setMica } from "../../lib/stores/backdrop.svelte.js";

  let elevating = $state(false);

  async function elevate() {
    elevating = true;
    try {
      if (app.status.running || app.status.unresponsive) await restartCore(true);
      else await startCore(true);
    } finally {
      elevating = false;
    }
  }

  const s = $derived(app.config.setting);

  // 提权任务的状态不随核心状态轮询（每次都要起一个 schtasks），进页面时查一次。
  onMount(refreshAlwaysAdmin);

  let authorizing = $state(false);

  async function toggleAlwaysAdmin(enabled) {
    authorizing = true;
    try {
      await setAlwaysAdmin(enabled);
    } finally {
      authorizing = false;
    }
  }

  // 开关开着，任务却不在或指向别处：程序挪过位置，或任务被删了。
  const alwaysAdminStale = $derived(
    s.always_admin && app.alwaysAdmin !== null && app.alwaysAdmin !== "ready",
  );
  const alwaysAdminDesc = $derived(
    alwaysAdminStale
      ? t("options.alwaysAdminStale")
      : app.dataLocation && app.dataLocation.kind !== "installed"
        ? `${t("options.alwaysAdminDesc")} ${t("options.alwaysAdminPortable")}`
        : t("options.alwaysAdminDesc"),
  );

  // 日志输出等级，由低到高；value 与核心 Setting::log_level 的取值一致。
  // 文案键须为字面量，供 scripts/i18n-check.ps1 静态检查。
  const LOG_LEVELS = [
    { value: "debug", label: "options.logLevel.debug" },
    { value: "info", label: "options.logLevel.info" },
    { value: "warn", label: "options.logLevel.warn" },
    { value: "error", label: "options.logLevel.error" },
  ];
  const logDisabled = $derived(s.log_retention_days === 0);

  const logLevelOptions = $derived(
    LOG_LEVELS.map((l) => ({ value: l.value, label: t(l.label) })),
  );
  const logRetentionOptions = $derived([
    { value: 0, label: t("options.logOff") },
    ...[3, 7, 14, 30].map((n) => ({ value: n, label: t("options.logDays", { n }) })),
  ]);
  const langOptions = $derived([
    { value: LANG_AUTO, label: t("options.languageAuto") },
    ...LANGS.map((tag) => ({ value: tag, label: LANG_NAMES[tag] })),
  ]);

  // 外观存本机 localStorage，不写入配置。
  let theme = $state(loadPreference());
  const themeChoices = $derived(themeOptions());

  function setTheme(preference) {
    theme = preference;
    savePreference(preference);
    applyTheme(preference);
  }

  // 自启注册方式的标注；仅在已开启自启时显示。
  const autostartMethodText = $derived(
    !app.autostart
      ? ""
      : app.autostartMethod === "task"
        ? t("options.methodTask")
        : app.autostartMethod === "registry"
          ? t("options.methodRegistry")
          : "",
  );

  // 权限开关变更后，若自启已开则按新权限重注册；没注册成就把开关拨回去。
  async function onAutostartAdminChange(admin) {
    if (app.autostart && !(await changeAutostart(true, admin))) s.autostart_admin = !admin;
  }

  // 改动自启可能要等用户确认 UAC，期间不接受新的改动。
  let changingAutostart = $state(false);

  async function changeAutostart(enabled, admin) {
    changingAutostart = true;
    try {
      return await setAutostart(enabled, admin);
    } finally {
      changingAutostart = false;
    }
  }

  const autostartStale = $derived(!changingAutostart && autostartNeedsApproval());

  // 「以管理员身份自启」需先开启开机自启。
  const autostartOff = $derived(!app.autostart);

  /** 检查器运行期间按钮置灰，避免叠开第二个覆盖层。 */
  let inspecting = $state(false);

  async function runInspector() {
    inspecting = true;
    try {
      await openInspector();
    } finally {
      inspecting = false;
    }
  }
</script>

<SettingsGroup title={t("options.startupCard")}>
  <SettingsExpander
    icon={IconPower}
    label={t("options.autostart")}
    description={t("options.autostartDesc")}
    autoExpand={app.autostart}
  >
    {#snippet control()}
      {#if autostartMethodText}
        <span class="method">{t("options.autostartMethod", { method: autostartMethodText })}</span>
      {/if}
      <ToggleSwitch
        bind:checked={app.autostart}
        disabled={changingAutostart}
        onchange={(e) => changeAutostart(e.target.checked, s.autostart_admin)}
      />
    {/snippet}

    <SettingsCard
      variant="sub"
      icon={IconShield}
      label={t("options.autostartAdmin")}
      disabled={autostartOff}
      description={t(autostartStale ? "options.autostartAdminStale" : "options.autostartAdminDesc")}
    >
      {#snippet control()}
        {#if autostartStale}
          <button class="btn" onclick={() => changeAutostart(true, true)}>
            {t("options.reauthorize")}
          </button>
        {/if}
        <ToggleSwitch
          bind:checked={s.autostart_admin}
          disabled={autostartOff || changingAutostart}
          title={autostartOff ? t("options.needAutostartFirst") : ""}
          onchange={(e) => onAutostartAdminChange(e.target.checked)}
        />
      {/snippet}
    </SettingsCard>
  </SettingsExpander>

  <SettingsCard icon={IconKeyRound} label={t("options.corePrivilege")} description={t("options.corePrivilegeDesc")}>
    {#snippet control()}
      <strong>
        {app.status.running === null
          ? t(app.status.unresponsive ? "status.coreUnresponsive" : "status.detecting")
          : !app.status.running
            ? t("status.coreStopped")
            : t(app.status.elevated ? "options.privilegeAdmin" : "options.privilegeUser")}
      </strong>
      <button
        class="btn"
        onclick={elevate}
        disabled={elevating || (app.status.running === true && app.status.elevated)}
      >
        {t(app.status.running || app.status.unresponsive ? "options.restartAsAdmin" : "options.startAsAdmin")}
      </button>
    {/snippet}
  </SettingsCard>

  <SettingsCard icon={IconShield} label={t("options.alwaysAdmin")} description={alwaysAdminDesc}>
    {#snippet control()}
      {#if alwaysAdminStale}
        <button class="btn" disabled={authorizing} onclick={() => toggleAlwaysAdmin(true)}>
          {t("options.reauthorize")}
        </button>
      {/if}
      <ToggleSwitch
        bind:checked={() => s.always_admin, toggleAlwaysAdmin}
        disabled={authorizing}
      />
    {/snippet}
  </SettingsCard>
</SettingsGroup>

<SettingsGroup title={t("options.languageCard")}>
  <SettingsCard icon={IconLanguages} label={t("options.language")} description={t("options.languageDesc")}>
    {#snippet control()}
      <ComboBox bind:value={s.language} options={langOptions} ariaLabel={t("options.language")} />
    {/snippet}
  </SettingsCard>
</SettingsGroup>

<SettingsGroup title={t("options.keysCard")}>
  <SettingsCard icon={IconKeyboard} label={t("options.modifierSides")} description={t("options.modifierSidesDesc")}>
    {#snippet control()}
      <ToggleSwitch bind:checked={s.distinguish_modifier_sides} />
    {/snippet}
  </SettingsCard>
</SettingsGroup>

<SettingsGroup title={t("options.appearanceCard")}>
  <SettingsCard icon={IconSunMoon} label={t("options.appearance")}>
    {#snippet control()}
      <ComboBox bind:value={() => theme, setTheme} options={themeChoices} ariaLabel={t("options.appearance")} />
    {/snippet}
  </SettingsCard>
  <SettingsCard
    icon={IconBlend}
    label={t("options.mica")}
    description={backdropState.support === "solid" ? t("options.micaUnsupported") : t("options.micaDesc")}
    disabled={backdropState.support === "solid"}
  >
    {#snippet control()}
      <ToggleSwitch
        bind:checked={() => backdropState.mica && backdropState.support !== "solid", setMica}
        disabled={backdropState.support === "solid"}
      />
    {/snippet}
  </SettingsCard>
</SettingsGroup>

<TrayPanel />

<SettingsGroup title={t("options.logCard")}>
  <SettingsCard icon={IconCalendarClock} label={t("options.logRetention")} description={t("options.logRetentionDesc")}>
    {#snippet control()}
      <ComboBox
        bind:value={s.log_retention_days}
        options={logRetentionOptions}
        ariaLabel={t("options.logRetention")}
      />
    {/snippet}
  </SettingsCard>
  <SettingsCard
    icon={IconGauge}
    label={t("options.logLevel")}
    description={t("options.logLevelDesc")}
    disabled={logDisabled}
  >
    {#snippet control()}
      <ComboBox
        bind:value={s.log_level}
        options={logLevelOptions}
        disabled={logDisabled}
        ariaLabel={t("options.logLevel")}
      />
    {/snippet}
  </SettingsCard>
  <SettingsCard icon={IconScrollText} label={t("options.logView")} description={t("options.logViewDesc")}>
    {#snippet control()}
      <button class="btn" onclick={openLogViewer}>{t("common.open")}</button>
    {/snippet}
  </SettingsCard>
</SettingsGroup>

<SettingsGroup title={t("options.privacyCard")}>
  <SettingsCard
    icon={IconChartNoAxesColumn}
    label={t("options.analytics")}
    description={t("options.analyticsDesc")}
  >
    {#snippet control()}
      <ToggleSwitch
        bind:checked={
          () => app.config.verhub?.analytics === true,
          (v) => setAnalyticsConsent(v, "settings")
        }
      />
    {/snippet}
  </SettingsCard>
  <SettingsCard
    icon={IconFileText}
    label={t("options.privacyPolicy")}
    external
    onclick={openPrivacy}
  />
</SettingsGroup>

<SettingsGroup title={t("options.onboardingCard")}>
  <SettingsCard
    icon={IconGraduationCap}
    label={t("options.onboarding")}
    description={t("options.onboardingDesc")}
    onclick={() => openOnboarding("fresh")}
  />
</SettingsGroup>

<SettingsGroup title={t("options.toolsCard")}>
  <SettingsCard icon={IconLifeBuoy} label={t("options.restoreTool")} description={t("options.restoreToolDesc")}>
    {#snippet control()}
      <button class="btn" onclick={openRestoreTool}>{t("common.open")}</button>
    {/snippet}
  </SettingsCard>
  <SettingsCard
    icon={IconCrosshair}
    label={t("options.inspector")}
    description={t("options.inspectorDesc")}
  >
    {#snippet control()}
      <button class="btn" disabled={inspecting} onclick={runInspector}>
        {t(inspecting ? "options.inspectorRunning" : "common.open")}
      </button>
    {/snippet}
  </SettingsCard>
</SettingsGroup>

<style>
  .method {
    font-size: 12px;
    color: var(--text-2);
    white-space: nowrap;
  }
</style>
