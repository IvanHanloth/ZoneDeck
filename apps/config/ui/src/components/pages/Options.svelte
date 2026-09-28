<script>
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
  import IconFileText from "~icons/lucide/file-text";
  import IconEyeOff from "~icons/lucide/eye-off";
  import IconSlidersHorizontal from "~icons/lucide/sliders-horizontal";
  import IconCircleHelp from "~icons/lucide/circle-help";
  import IconPanelBottom from "~icons/lucide/panel-bottom";
  import IconSunMoon from "~icons/lucide/sun-moon";
  import {app, openRestoreTool} from "../../lib/stores/app.svelte.js";
import {restartCore, setAutostart, startCore} from "../../lib/stores/core.svelte.js";
import {setAnalyticsConsent} from "../../lib/stores/telemetry.svelte.js";
import {openInspector} from "../../lib/stores/windows.svelte.js";
  import { openExternalOrToast } from "../../lib/services/verhub.js";
  import {openPrivacy} from "../../lib/services/links.js";
  import { LANGS, LANG_AUTO, LANG_NAMES, t } from "../../lib/stores/i18n.svelte.js";
  import { applyTheme, loadPreference, savePreference, themeOptions } from "../../lib/ui/theme.js";

  let elevating = $state(false);

  async function elevate() {
    elevating = true;
    try {
      if (app.status.running) await restartCore(true);
      else await startCore(true);
    } finally {
      elevating = false;
    }
  }

  const s = $derived(app.config.setting);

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

  // 权限开关变更后，若自启已开则按新权限重注册。
  async function onAutostartAdminChange(admin) {
    if (app.autostart) await setAutostart(true, admin);
  }

  // 「以管理员身份自启」需先开启开机自启。
  const autostartOff = $derived(!app.autostart);

  const trayOff = $derived(!s.tray_enabled);

  // 系统设置的「任务栏」页，其他程序的托盘图标在那里逐个开关。
  const TASKBAR_SETTINGS_URI = "ms-settings:taskbar";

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
        onchange={(e) => setAutostart(e.target.checked, s.autostart_admin)}
      />
    {/snippet}

    <SettingsCard
      variant="sub"
      icon={IconShield}
      label={t("options.autostartAdmin")}
      disabled={autostartOff}
      description={t("options.autostartAdminDesc")}
    >
      {#snippet control()}
        <ToggleSwitch
          bind:checked={s.autostart_admin}
          disabled={autostartOff}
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
          ? t("status.detecting")
          : !app.status.running
            ? t("status.coreStopped")
            : t(app.status.elevated ? "options.privilegeAdmin" : "options.privilegeUser")}
      </strong>
      <button
        class="btn"
        onclick={elevate}
        disabled={elevating || (app.status.running === true && app.status.elevated)}
      >
        {t(app.status.running ? "options.restartAsAdmin" : "options.startAsAdmin")}
      </button>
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

<SettingsGroup title={t("options.appearanceCard")}>
  <SettingsCard icon={IconSunMoon} label={t("options.appearance")}>
    {#snippet control()}
      <ComboBox bind:value={() => theme, setTheme} options={themeChoices} ariaLabel={t("options.appearance")} />
    {/snippet}
  </SettingsCard>
</SettingsGroup>

<TrayPanel />

<SettingsGroup title={t("options.hidingCard")}>
  <SettingsCard
    icon={IconEyeOff}
    label={t("options.hideIcon")}
    description={t("options.hideIconDesc")}
    disabled={trayOff}
  >
    {#snippet control()}
      <ToggleSwitch
        bind:checked={s.hide_icon_after_hide}
        disabled={trayOff}
        title={trayOff ? t("options.needTrayFirst") : ""}
      />
    {/snippet}
  </SettingsCard>
  <SettingsCard
    icon={IconSlidersHorizontal}
    label={t("options.hideConfig")}
    description={t("options.hideConfigDesc")}
  >
    {#snippet control()}<ToggleSwitch bind:checked={s.hide_config_after_hide} />{/snippet}
  </SettingsCard>
  <div class="links">
    <button class="link" type="button" onclick={() => openExternalOrToast(t("options.helpOtherIconsUrl"))}>
      <IconCircleHelp width="16" height="16" />
      <span class="label">{t("options.helpOtherIcons")}</span>
    </button>
    <button class="link" type="button" onclick={() => openExternalOrToast(TASKBAR_SETTINGS_URI)}>
      <IconPanelBottom width="16" height="16" />
      <span class="label">{t("options.taskbarSettings")}</span>
    </button>
  </div>
</SettingsGroup>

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
    description={t("options.privacyPolicyDesc")}
    external
    onclick={openPrivacy}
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

  /* 左缘对齐分组标题 */
  .links {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 10px;
    padding: 8px 1px 2px;
  }
  .link {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 0;
    color: var(--accent);
  }
  .link:hover .label {
    text-decoration: underline;
  }
  .link:active {
    color: var(--accent-pressed);
  }
</style>
