<script>
  import SettingsGroup from "../fluent/SettingsGroup.svelte";
  import SettingsCard from "../fluent/SettingsCard.svelte";
  import SettingsExpander from "../fluent/SettingsExpander.svelte";
  import ToggleSwitch from "../fluent/ToggleSwitch.svelte";
  import IconVolumeOff from "~icons/lucide/volume-off";
  import IconAppWindow from "~icons/lucide/app-window";
  import IconPause from "~icons/lucide/pause";
  import IconPlay from "~icons/lucide/play";
  import IconMinimize from "~icons/lucide/minimize-2";
  import IconEyeOff from "~icons/lucide/eye-off";
  import IconLayoutGrid from "~icons/lucide/layout-grid";
  import IconSlidersHorizontal from "~icons/lucide/sliders-horizontal";
  import IconCircleHelp from "~icons/lucide/circle-help";
  import IconPanelBottom from "~icons/lucide/panel-bottom";
  import { t } from "../../lib/stores/i18n.svelte.js";
  import {app} from "../../lib/stores/app.svelte.js";
  import {openExternalOrToast} from "../../lib/services/verhub.js";

  // 全局配置页传入 global_scope，工作区页传入摊开的生效配置。
  // 窗口组只管自己绑定的窗口，没有「同时隐藏前台窗口」这一项；托盘图标与配置窗口随主隐藏走，
  // 窗口组也没有这两项。
  let {setting: s, kind = "workspace"} = $props();

  const pauseOff = $derived(!s.send_before_hide);
  // 展开态由 SettingsExpander 的 autoExpand 负责联动，这里只存状态。
  let pauseExpanded = $state(false);

  // 托盘图标开关是全局的（通用设置），关着时「同时隐藏托盘图标」无从谈起。
  const trayOff = $derived(!app.config.setting.tray_enabled);

  // 系统设置的「任务栏」页，其他程序的托盘图标在那里逐个开关。
  const TASKBAR_SETTINGS_URI = "ms-settings:taskbar";
</script>

<SettingsGroup title={t("hide.generalCard")}>
    <SettingsCard
            description={t("hide.muteAfterHideDesc")} field="mute_after_hide" icon={IconVolumeOff}
            label={t("hide.muteAfterHide")}>
    {#snippet control()}<ToggleSwitch bind:checked={s.mute_after_hide} />{/snippet}
  </SettingsCard>
  {#if kind !== "set"}
    <SettingsCard
            description={t("hide.hideCurrentDesc")} field="hide_current" icon={IconAppWindow}
            label={t("hide.hideCurrent")}>
    {#snippet control()}<ToggleSwitch bind:checked={s.hide_current} />{/snippet}
  </SettingsCard>
  {/if}
  <SettingsExpander
          field="send_before_hide"
    bind:open={pauseExpanded}
    autoExpand={s.send_before_hide}
    icon={IconPause}
    label={t("hide.sendPause")}
  >
    {#snippet control()}<ToggleSwitch bind:checked={s.send_before_hide} />{/snippet}

    <SettingsCard
            field="resume_media_after_show"
      variant="sub"
      icon={IconPlay}
      label={t("hide.resumeMedia")}
      disabled={pauseOff}
    >
      {#snippet control()}
        <ToggleSwitch
          bind:checked={s.resume_media_after_show}
          disabled={pauseOff}
          title={pauseOff ? t("hide.needPauseFirst") : ""}
        />
      {/snippet}
    </SettingsCard>
  </SettingsExpander>
  <SettingsCard
          field="minimize_before_hide"
    icon={IconMinimize}
    label={t("hide.minimizeBeforeHide")}
    description={t("hide.minimizeBeforeHideDesc")}
  >
    {#snippet control()}<ToggleSwitch bind:checked={s.minimize_before_hide} />{/snippet}
  </SettingsCard>
  <SettingsCard
          field="hide_app_tray_icons"
    icon={IconLayoutGrid}
    label={t("hide.hideAppIcons")}
    description={t("hide.hideAppIconsDesc")}
  >
    {#snippet control()}<ToggleSwitch bind:checked={s.hide_app_tray_icons} />{/snippet}
  </SettingsCard>
</SettingsGroup>

{#if kind !== "set"}
<SettingsGroup title={t("hide.zoneDeckCard")}>
  <SettingsCard
          field="hide_icon_after_hide"
    icon={IconEyeOff}
    label={t("hide.hideIcon")}
    description={t("hide.hideIconDesc")}
    disabled={trayOff}
  >
    {#snippet control()}
      <ToggleSwitch
        bind:checked={s.hide_icon_after_hide}
        disabled={trayOff}
        title={trayOff ? t("hide.needTrayFirst") : ""}
      />
    {/snippet}
  </SettingsCard>
  <SettingsCard
          field="hide_config_after_hide"
    icon={IconSlidersHorizontal}
    label={t("hide.hideConfig")}
    description={t("hide.hideConfigDesc")}
  >
    {#snippet control()}<ToggleSwitch bind:checked={s.hide_config_after_hide} />{/snippet}
  </SettingsCard>
  <div class="links">
    <button class="link" type="button" onclick={() => openExternalOrToast(t("hide.helpOtherIconsUrl"))}>
      <IconCircleHelp width="16" height="16" />
      <span class="label">{t("hide.helpOtherIcons")}</span>
    </button>
    <button class="link" type="button" onclick={() => openExternalOrToast(TASKBAR_SETTINGS_URI)}>
      <IconPanelBottom width="16" height="16" />
      <span class="label">{t("hide.taskbarSettings")}</span>
    </button>
  </div>
</SettingsGroup>
{/if}

<style>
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
