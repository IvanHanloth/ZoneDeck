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
  import {app} from "../../lib/stores/app.svelte.js";
  import { t } from "../../lib/stores/i18n.svelte.js";

  // 全局配置页传入 global_scope，工作区页传入摊开的生效配置。
  let {setting = null} = $props();

  const s = $derived(setting ?? app.config.setting);
  // 没暂停过就没有可续播的。
  const pauseOff = $derived(!s.send_before_hide);
  // 展开态由 SettingsExpander 的 autoExpand 负责联动，这里只存状态。
  let pauseExpanded = $state(false);
</script>

<SettingsGroup title={t("hide.generalCard")}>
    <SettingsCard
            description={t("hide.muteAfterHideDesc")} field="mute_after_hide" icon={IconVolumeOff}
            label={t("hide.muteAfterHide")}>
    {#snippet control()}<ToggleSwitch bind:checked={s.mute_after_hide} />{/snippet}
  </SettingsCard>
    <SettingsCard
            description={t("hide.hideCurrentDesc")} field="hide_current" icon={IconAppWindow}
            label={t("hide.hideCurrent")}>
    {#snippet control()}<ToggleSwitch bind:checked={s.hide_current} />{/snippet}
  </SettingsCard>
  <SettingsExpander
          field="send_before_hide"
    bind:open={pauseExpanded}
    autoExpand={s.send_before_hide}
    icon={IconPause}
    label={t("hide.sendPause")}
    description={t("hide.sendPauseDesc")}
  >
    {#snippet control()}<ToggleSwitch bind:checked={s.send_before_hide} />{/snippet}

    <SettingsCard
            field="resume_media_after_show"
      variant="sub"
      icon={IconPlay}
      label={t("hide.resumeMedia")}
      description={t("hide.resumeMediaDesc")}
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
</SettingsGroup>
