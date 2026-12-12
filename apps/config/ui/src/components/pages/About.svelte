<script>
  import IconMegaphone from "~icons/lucide/megaphone";
  import IconRefreshCw from "~icons/lucide/refresh-cw";
  import IconFlask from "~icons/lucide/flask-conical";
  import IconFileText from "~icons/lucide/file-text";
  import IconMessageSquare from "~icons/lucide/message-square-text";
  import IconScale from "~icons/lucide/scale";
  import IconChevronRight from "~icons/lucide/chevron-right";
  import SettingsGroup from "../fluent/SettingsGroup.svelte";
  import SettingsCard from "../fluent/SettingsCard.svelte";
  import ToggleSwitch from "../fluent/ToggleSwitch.svelte";
  import ChangelogModal from "../modals/Changelog.svelte";
  import AnnouncementListModal from "../modals/AnnouncementList.svelte";
  import FeedbackModal from "../modals/Feedback.svelte";
  import LicenseModal from "../modals/License.svelte";
  import { app } from "../../lib/stores/app.svelte.js";
  import { checkForUpdate, loadAnnouncements } from "../../lib/stores/updates.svelte.js";
  import { openExternalOrToast } from "../../lib/services/verhub.js";
  import { openPrivacy } from "../../lib/services/links.js";
  import { t } from "../../lib/stores/i18n.svelte.js";

  const info = $derived(app.info);
  const v = $derived(app.config.verhub);
  const year = new Date().getFullYear();

  // 链接以 Verhub 项目信息为准，拉不到时退回内置地址。
  const links = $derived(app.project);
  const homepageUrl = $derived(links?.website_url || "https://zonedeck.ivan-hanloth.cn/");
  const repoUrl = $derived(links?.repo_url || info?.website || "https://github.com/IvanHanloth/ZoneDeck");
  const docsUrl = $derived(links?.docs_url || "https://zonedeck.ivan-hanloth.cn/guide/");
  const authorUrl = $derived(links?.author_homepage_url || info?.blog || "https://www.ivan-hanloth.cn/");
  const authorName = $derived(links?.author || info?.author || "Ivan Hanloth");

  let changelogOpen = $state(false);
  let announcementsOpen = $state(false);
  let feedbackOpen = $state(false);
  let licenseOpen = $state(false);

  // 进「关于」页拉取公告列表。
  $effect(() => {
    if (app.announcements.length === 0) loadAnnouncements();
  });

  // 公告卡的副标题露出最该先看的一条：置顶优先，否则最新。
  const headline = $derived(app.announcements.find((a) => a.is_pinned) ?? app.announcements[0]);

  const updateText = $derived.by(() => {
    if (app.updateChecking) return t("about.checking");
    if (!app.update) return "";
    if (!app.update.should_update) return t("about.upToDate");
    const found = t("about.updateFound", { version: app.update.target_version?.version ?? "" });
    return app.update.required ? found + t("about.updateForcedSuffix") : found;
  });
</script>

<div class="hero">
  <img class="logo" src="/logo.svg" alt="" />
  <h2 class="type-title">{info?.name ?? "ZoneDeck"}</h2>
  <p class="version">{t("about.version", { version: info?.version ?? "…" })}</p>
  <p class="tagline">{t("about.tagline")}</p>
  <p class="links">
    <button class="link" onclick={() => openExternalOrToast(homepageUrl)}>{t("about.homepage")}</button>
    <span class="sep">·</span>
    <button class="link" onclick={() => openExternalOrToast(repoUrl)}>{t("about.repository")}</button>
    <span class="sep">·</span>
    <button class="link" onclick={() => openExternalOrToast(docsUrl)}>{t("about.docs")}</button>
  </p>
  <p class="copyright">
    Copyright © 2022-{year}
    <button class="link" onclick={() => openExternalOrToast(authorUrl)}>{authorName}</button>
    All Rights Reserved.
  </p>
</div>

<SettingsGroup>
  <SettingsCard icon={IconRefreshCw} label={t("about.checkUpdate")} description={updateText}>
    {#snippet control()}
      <button class="btn" onclick={() => (changelogOpen = true)}>
        {t("about.changelog")}
      </button>
      <button class="btn" onclick={() => checkForUpdate(true)} disabled={app.updateChecking}>
        <IconRefreshCw width="14" height="14" />
        {t("about.checkUpdate")}
      </button>
      {#if app.update?.should_update}
        <button class="btn primary" onclick={() => (app.updateOpen = true)}>
          {t("about.viewDetails")}
        </button>
      {/if}
    {/snippet}
  </SettingsCard>

  <SettingsCard icon={IconFlask} label={t("about.includePreview")} description={t("about.includePreviewDesc")}>
    {#snippet control()}<ToggleSwitch bind:checked={v.include_preview} />{/snippet}
  </SettingsCard>

  <SettingsCard
    icon={IconMegaphone}
    label={t("about.announceCard")}
    count={app.announcements.length || null}
    description={headline?.title ?? t("about.noAnnouncements")}
    onclick={() => (announcementsOpen = true)}
  >
    {#snippet control()}<span class="go" aria-hidden="true"><IconChevronRight width="16" height="16" /></span>{/snippet}
  </SettingsCard>

  <SettingsCard
    icon={IconMessageSquare}
    label={t("about.feedbackCard")}
    description={t("about.feedbackDesc")}
    onclick={() => (feedbackOpen = true)}
  >
    {#snippet control()}<span class="go" aria-hidden="true"><IconChevronRight width="16" height="16" /></span>{/snippet}
  </SettingsCard>

  <SettingsCard
    icon={IconScale}
    label={t("about.licenseCard")}
    description={t("about.licenseDesc")}
    onclick={() => (licenseOpen = true)}
  >
    {#snippet control()}<span class="go" aria-hidden="true"><IconChevronRight width="16" height="16" /></span>{/snippet}
  </SettingsCard>
</SettingsGroup>

<SettingsGroup>
  <div class="support">
    <button class="support-link" onclick={openPrivacy} type="button">
      <IconFileText width="16" height="16" />
      <span class="label">{t("options.privacyPolicy")}</span>
    </button>
  </div>
</SettingsGroup>

<ChangelogModal bind:open={changelogOpen} />
<AnnouncementListModal bind:open={announcementsOpen} />
<FeedbackModal bind:open={feedbackOpen} />
<LicenseModal bind:open={licenseOpen} />

<style>
  /* 页首不套卡面：图标、名称、版权居中排成一列，其余内容在它之后 */
  .hero {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 4px;
    padding: 24px 16px 20px;
  }
  .hero .logo {
    width: 112px;
    height: 112px;
    margin-bottom: 12px;
  }
  .hero p {
    font-size: 12px;
    line-height: 16px;
  }
  .version,
  .copyright {
    color: var(--text-2);
  }
  .hero .tagline {
    font-size: 14px;
    line-height: 20px;
    margin-top: 4px;
  }
  .links {
    margin-top: 8px;
  }
  .copyright {
    margin-top: 8px;
  }
  .sep {
    color: var(--text-3);
    margin: 0 4px;
  }

  .link {
    color: var(--accent);
    font: inherit;
    padding: 0;
  }
  .link:hover {
    text-decoration: underline;
  }

  /* 整卡可点的行尾箭头：只是示意，点击穿透回卡片热区 */
  .go {
    display: inline-flex;
    color: var(--text-2);
    pointer-events: none;
  }

  /* 同「隐藏设置 → 相关支持」的外链：左缘对齐分组标题，hover 只给文字加下划线 */
  .support {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 10px;
    padding: 2px 1px;
  }

  .support-link {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 0;
    color: var(--accent);
  }

  .support-link:hover .label {
    text-decoration: underline;
  }

  .support-link:active {
    color: var(--accent-pressed);
  }
</style>
